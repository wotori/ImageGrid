//! A project-wide simulated budget. One integer tick equals one test-credit.
//! NULL spent means the full ceiling is still held, even after a timeout.
use crate::{
    creative::{decode, encode, invalid},
    project::{Error, Project, advance, metadata},
    queue::{active, record},
    runs::{Run, insert_run},
    session::check_revision,
};
use imagegrid_creative::run::RunSnapshot;
use imagegrid_providers::simulation::{Offer, Terms};
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Budget {
    pub limit: u32,
    pub spent: u32,
    pub reserved: u32,
    pub available: u32,
}
#[derive(Debug, Serialize)]
pub struct Charge {
    pub number: u8,
    pub ceiling: u32,
    pub spent: Option<u32>,
    pub poll_after: i64,
    pub cancellation: bool,
}
#[derive(Debug, Serialize)]
pub struct Accounted {
    pub offer: Offer,
    pub charges: Vec<Charge>,
}

fn totals(db: &Connection) -> Result<Budget, Error> {
    // S3 starts with 40 already spent and 20 reserved elsewhere. A historical
    // copy keeps its receipts but can neither spend nor claim a local hold.
    let sql = "SELECT 40+COALESCE(sum(spent),0),
        20+COALESCE(sum(CASE WHEN spent IS NULL THEN ceiling END),0)
        FROM charges JOIN runs ON runs.id=charges.run WHERE historical=0";
    let (spent, reserved): (u32, u32) = db.query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let limit = 100_u32;
    let available = limit
        .checked_sub(spent)
        .and_then(|v| v.checked_sub(reserved))
        .ok_or(Error::InvalidProject)?;
    Ok(Budget {
        spent,
        reserved,
        available,
        limit,
    })
}
pub(crate) fn receipt(db: &Connection, run: &Run) -> Result<Accounted, Error> {
    let offer: Offer = decode(db.query_row(
        "SELECT receipt FROM approvals WHERE run=?",
        [&run.id],
        |r| r.get(0),
    )?)?;
    let sql = "SELECT number,ceiling,spent,poll_after,cancellation FROM charges WHERE run=? ORDER BY number";
    let charges = db
        .prepare(sql)?
        .query_map([&run.id], |r| {
            Ok(Charge {
                number: r.get(0)?,
                ceiling: r.get(1)?,
                spent: r.get(2)?,
                poll_after: r.get(3)?,
                cancellation: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    if !run.snapshot.valid_guarded()
        || offer.id != run.id
        || offer.fingerprint != run.fingerprint
        || !offer.valid(
            &offer.terms,
            run.snapshot.request.params.count,
            offer.issued,
        )
        || !db
            .prepare("SELECT 1 FROM runs WHERE id=? AND owner=?")?
            .exists(params![run.id, offer.project])?
        || charges.len() != run.slots.len()
        || charges.iter().zip(&run.slots).any(|(c, s)| {
            use imagegrid_providers::simulation::{job, result};
            let finished = matches!(s.state.as_str(), "ready" | "downloading");
            let known = finished || matches!(s.state.as_str(), "accepted" | "running" | "declined");
            c.number != s.number
                || Some(u64::from(c.ceiling)) != offer.terms.per_slot
                || !matches!(
                    s.state.as_str(),
                    "confirmed"
                        | "sending"
                        | "unknown"
                        | "stopped"
                        | "declined"
                        | "accepted"
                        | "running"
                        | "ready"
                        | "downloading"
                )
                || s.attempt != u32::from(!matches!(s.state.as_str(), "confirmed" | "stopped"))
                || s.job != known.then(|| job(&run.id, s.number).id.0)
                || s.result != finished.then(|| result(&run.id, s.number).id.0)
                || (s.state == "ready") != s.item.is_some()
                || s.actual.is_some() != finished
                || (finished && s.actual.as_ref().and_then(|a| a.credits) != c.spent.map(u64::from))
                || c.spent.is_some()
                    != (finished || matches!(s.state.as_str(), "stopped" | "declined"))
                || matches!(s.state.as_str(), "stopped" | "declined") && c.spent != Some(0)
        })
    {
        return Err(Error::InvalidProject);
    }
    Ok(Accounted { offer, charges })
}
impl Project {
    pub fn budget(&self) -> Result<Budget, Error> {
        totals(&self.db)
    }
    pub fn accounting(&self, id: &str) -> Result<Accounted, Error> {
        let tx = self.db.unchecked_transaction()?;
        receipt(&tx, &crate::runs::load(&tx, id)?)
    }
    pub fn reserve_simulation(
        &mut self,
        expected: u64,
        snap: &RunSnapshot,
        offer: &Offer,
        terms: &Terms,
        now: u64,
    ) -> Result<(), Error> {
        if !snap.valid_guarded()
            || snap.fingerprint() != offer.fingerprint
            || uuid::Uuid::parse_str(&offer.id).is_err()
            || !offer.valid(terms, snap.request.params.count, now)
        {
            return Err(invalid());
        }
        let tx = self.write_tx()?;
        if metadata(&tx)?.id != offer.project {
            return Err(Error::ReadOnly);
        }
        let id = &offer.id;
        if tx.prepare("SELECT 1 FROM runs WHERE id=?")?.exists([id])? {
            let run = active(&tx, id)?;
            return if receipt(&tx, &run)?.offer == *offer {
                Ok(())
            } else {
                Err(Error::CommandConflict)
            };
        }
        // A renamed draft, edited private note or different batch size still
        // represents the same individual wire request. Do not retry it silently.
        {
            let sql="SELECT DISTINCT r.snapshot FROM runs r JOIN slots s ON r.id=s.run JOIN approvals a ON r.id=a.run
                WHERE historical=0 AND s.state IN ('sending','unknown')";
            let mut query = tx.prepare(sql)?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let prior: RunSnapshot = decode(row.get(0)?)?;
                let key = |s: &RunSnapshot| {
                    imagegrid_providers::higgsfield::generation::params(
                        &s.request,
                        &s.attachments.iter().flatten().cloned().collect::<Vec<_>>(),
                        true,
                    )
                    .map_err(|_| Error::InvalidProject)
                };
                if key(&prior)? == key(snap)? {
                    return Err(Error::InvalidInput(
                        "Resolve unknown submission first".into(),
                    ));
                }
            }
        }
        if offer.total > u64::from(totals(&tx)?.available) {
            return Err(Error::InvalidInput("Budget exhausted".into()));
        }
        check_revision(&tx, expected)?;
        insert_run(&tx, id, snap)?;
        tx.execute(
            "INSERT INTO approvals VALUES(?,?)",
            params![id, encode(offer)?],
        )?;
        for n in 1..=snap.request.params.count {
            tx.execute(
                "INSERT INTO charges(run,number,ceiling) VALUES(?,?,?)",
                params![
                    id,
                    n,
                    i64::try_from(terms.per_slot.ok_or_else(invalid)?).map_err(|_| invalid())?
                ],
            )?;
            record(&tx, id, n, "quoted")?;
            tx.execute(
                "UPDATE slots SET state='confirmed' WHERE run=? AND number=?",
                params![id, n],
            )?;
            record(&tx, id, n, "confirmed")?;
        }
        advance(&tx)?;
        tx.commit()?;
        Ok(())
    }
    /// Local cancellation only releases slots for which no intent was claimed.
    pub fn stop_waiting(&mut self, id: &str) -> Result<usize, Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        receipt(&tx, &run)?;
        let mut stopped = 0;
        for s in run.slots.iter().filter(|s| s.state == "confirmed") {
            tx.execute(
                "UPDATE slots SET state='stopped' WHERE run=? AND number=?",
                params![id, s.number],
            )?;
            tx.execute(
                "UPDATE charges SET spent=0 WHERE run=? AND number=? AND spent IS NULL",
                params![id, s.number],
            )?;
            record(&tx, id, s.number, "stopped")?;
            stopped += 1;
        }
        if stopped != 0 {
            advance(&tx)?;
            tx.commit()?
        }
        Ok(stopped)
    }
}
