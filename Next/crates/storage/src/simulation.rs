//! The only transitions for a costed simulation. No external work inside write transactions.
use crate::{
    billing::receipt,
    project::{Error, Project, advance},
    queue::{active, record},
    session::check_revision,
};
use imagegrid_providers::{
    External, JobId,
    simulation::{Terms, job},
};
use rusqlite::params;

impl Project {
    pub fn claim_simulation(
        &mut self,
        id: &str,
        number: u8,
        expected: u64,
        terms: &Terms,
        now: u64,
    ) -> Result<bool, Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        let bill = receipt(&tx, &run)?;
        if !bill
            .offer
            .valid(terms, run.snapshot.request.params.count, now)
        {
            return Err(Error::InvalidInput("Quote expired or changed".into()));
        }
        let slot = run
            .slots
            .iter()
            .find(|s| s.number == number)
            .ok_or(Error::Missing)?;
        if slot.state != "confirmed" {
            return Ok(false);
        }
        check_revision(&tx, expected)?;
        let sql = "SELECT count(*) FROM slots s JOIN approvals a ON a.run=s.run
            JOIN runs r ON r.id=s.run WHERE historical=0
            AND state IN ('sending','accepted','running','unknown')";
        let busy: u32 = tx.query_row(sql, [], |row| row.get(0))?;
        if busy >= u32::from(terms.parallel) {
            return Ok(false);
        }
        if bill.charges[usize::from(number) - 1].spent.is_some() {
            return Err(Error::InvalidProject);
        }
        let sql = "UPDATE slots SET state='sending',attempt=1 WHERE run=? AND number=? AND state='confirmed' AND attempt=0";
        if tx.execute(sql, params![id, number])? != 1 {
            return Err(Error::InvalidProject);
        }
        record(&tx, id, number, "sending")?;
        advance(&tx)?;
        tx.commit()?;
        Ok(true)
    }
    pub fn acknowledge(
        &mut self,
        id: &str,
        n: u8,
        response: Option<External<JobId>>,
    ) -> Result<(), Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        receipt(&tx, &run)?;
        let external = response.filter(|j| j == &job(id, n)).map(|j| j.id.0);
        let state = if external.is_some() {
            "accepted"
        } else {
            "unknown"
        };
        let sql = "UPDATE slots SET state=?,job=? WHERE run=? AND number=? AND state IN ('sending','unknown') AND attempt=1";
        if tx.execute(sql, params![state, external, id, n])? != 1 {
            return Err(Error::CommandConflict);
        }
        record(&tx, id, n, state)?;
        advance(&tx)?;
        tx.commit()?;
        Ok(())
    }
}

use crate::creative::encode;
use imagegrid_creative::run::Actual;
use imagegrid_providers::simulation::{Reply, result};

impl Project {
    pub fn simulated_runs(&self) -> Result<Vec<String>, Error> {
        Ok(self
            .db
            .prepare("SELECT r.id FROM runs r JOIN approvals a ON r.id=a.run ORDER BY r.seq DESC")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?)
    }

    /// Lease just one read. Keep the deadline on disk even when a window exits.
    pub fn lease_read(
        &mut self,
        id: &str,
        n: u8,
        download: bool,
        now: i64,
    ) -> Result<Option<bool>, Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        let bill = receipt(&tx, &run)?;
        let (s, c) = run
            .slots
            .iter()
            .zip(&bill.charges)
            .find(|(s, _)| s.number == n)
            .ok_or(Error::Missing)?;
        let expected = if download {
            s.state == "downloading"
        } else {
            matches!(s.state.as_str(), "accepted" | "running")
        };
        if !expected || c.poll_after > now {
            return Ok(None);
        }
        let next = now.checked_add(5).ok_or(Error::InvalidProject)?;
        tx.execute(
            "UPDATE charges SET poll_after=? WHERE run=? AND number=?",
            params![next, id, n],
        )?;
        tx.commit()?;
        Ok(Some(c.poll_after == 0))
    }
    pub fn settle(&mut self, id: &str, n: u8, reply: Reply, now: i64) -> Result<(), Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        let bill = receipt(&tx, &run)?;
        let (s, c) = run
            .slots
            .iter()
            .zip(&bill.charges)
            .find(|(s, _)| s.number == n)
            .ok_or(Error::Missing)?;
        if !matches!(s.state.as_str(), "accepted" | "running") || c.spent.is_some() {
            return Err(Error::CommandConflict);
        }
        let (state, cost, key, actual) = match reply {
            Reply::Limited { retry_in } => {
                let until = now
                    .checked_add(i64::from(retry_in))
                    .ok_or(Error::InvalidProject)?;
                tx.execute(
                    "UPDATE charges SET poll_after=max(?,poll_after) WHERE run=? AND number=?",
                    params![until, id, n],
                )?;
                tx.commit()?;
                return Ok(());
            }
            Reply::RejectedWithoutCharge => ("declined", 0, None, None),
            Reply::Complete {
                output,
                model,
                cost,
            } => {
                if output != result(id, n) || cost > u64::from(c.ceiling) {
                    return Err(Error::InvalidProject);
                }
                let info = Actual {
                    model: Some(model),
                    credits: Some(cost),
                    adjusted_prompt: None,
                    seed: None,
                };
                (
                    "downloading",
                    cost as u32,
                    Some(output.id.0),
                    Some(encode(&info)?),
                )
            }
        };
        tx.execute(
            "UPDATE charges SET poll_after=0,spent=? WHERE run=? AND number=?",
            params![cost, id, n],
        )?;
        tx.execute(
            "UPDATE slots SET state=?,result=?,actual=? WHERE run=? AND number=?",
            params![state, key, actual, id, n],
        )?;
        record(&tx, id, n, state)?;
        advance(&tx)?;
        tx.commit()?;
        Ok(())
    }
    pub fn request_cancel(&mut self, id: &str, n: u8) -> Result<bool, Error> {
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        receipt(&tx, &run)?;
        if !run
            .slots
            .iter()
            .any(|s| s.number == n && matches!(s.state.as_str(), "accepted" | "running"))
        {
            return Err(Error::CommandConflict);
        }
        let changed = tx.execute(
            "UPDATE charges SET cancellation=1 WHERE run=? AND number=? AND cancellation=0",
            params![id, n],
        )?;
        if changed > 0 {
            advance(&tx)?;
            tx.commit()?
        }
        Ok(changed > 0)
    }
}
