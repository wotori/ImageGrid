use crate::{
    blobs,
    creative::invalid,
    project::{Error, Project, advance, metadata},
    runs::{Run, load},
};
use imagegrid_providers::{External, JobId, ResultId, mock};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

#[derive(Debug)]
pub enum Event {
    ClaimDemo,
    Accepted(External<JobId>),
    Running,
    Download(External<ResultId>),
    Declined,
    Unknown,
    Stop,
    Failed,
}
pub(crate) fn active(tx: &Connection, id: &str) -> Result<Run, Error> {
    let run = load(tx, id)?;
    if run.historical
        || !tx
            .prepare("SELECT 1 FROM runs WHERE id=?1 AND owner=?2")?
            .exists(params![id, metadata(tx)?.id])?
    {
        return Err(Error::ReadOnly);
    }
    Ok(run)
}
pub(crate) fn record(tx: &Connection, id: &str, n: u8, state: &str) -> Result<(), Error> {
    tx.execute(
        "INSERT INTO run_events(run,number,state) VALUES(?1,?2,?3)",
        params![id, n, state],
    )?;
    Ok(())
}
impl Project {
    /// Only the explicit, zero-cost local adapter may bypass a remote quote and grant.
    /// A partial unique claim is never implicitly retried after process exit.
    pub fn transition(&mut self, id: &str, n: u8, event: Event) -> Result<bool, Error> {
        if matches!(event, Event::ClaimDemo) {
            let run = self.run(id)?;
            if run.historical {
                return Err(Error::ReadOnly);
            }
            for (r, expected) in run
                .snapshot
                .draft
                .refs
                .iter()
                .zip(&run.snapshot.attachments)
            {
                let hash = self
                    .attachment(r)?
                    .map(|png| blobs::hex(&Sha256::digest(png)));
                if &hash != expected {
                    return Err(Error::DamagedBlob);
                }
            }
        }
        let tx = self.write_tx()?;
        let run = active(&tx, id)?;
        if !run.snapshot.valid_demo() {
            return Err(Error::ReadOnly);
        }
        let s = run
            .slots
            .iter()
            .find(|s| s.number == n)
            .ok_or(Error::Missing)?;
        let mut job = s.job.clone();
        let mut result = s.result.clone();
        let mut attempt = s.attempt;
        let state = match (s.state.as_str(), event) {
            ("draft", Event::ClaimDemo)
                if run.snapshot.valid_demo() && mock::model().credits == Some(0) =>
            {
                record(&tx, id, n, "quoted")?;
                record(&tx, id, n, "confirmed")?;
                attempt += 1;
                "sending"
            }
            (_, Event::ClaimDemo) => return Ok(false),
            ("sending", Event::Accepted(j))
                if j.scope == mock::scope() && j.id.0 == mock::job_id(id, n) =>
            {
                job = Some(j.id.0);
                "accepted"
            }
            ("sending", Event::Unknown) => "unknown",
            ("sending", Event::Declined) => "declined",
            ("accepted", Event::Running) => "running",
            ("running" | "downloading" | "ready", Event::Running) => return Ok(false),
            ("running" | "accepted", Event::Download(r))
                if r.scope == mock::scope() && job.as_ref() == Some(&r.id.0) =>
            {
                result = Some(r.id.0);
                "downloading"
            }
            ("accepted" | "running", Event::Failed) => "failed",
            ("draft" | "accepted" | "running" | "downloading", Event::Stop) => "stopped",
            _ => return Err(invalid()),
        };
        tx.execute(
            "UPDATE slots SET state=?3,attempt=?4,job=?5,result=?6 WHERE run=?1 AND number=?2",
            params![id, n, state, attempt, job, result],
        )?;
        record(&tx, id, n, state)?;
        advance(&tx)?;
        tx.commit()?;
        Ok(true)
    }
}
