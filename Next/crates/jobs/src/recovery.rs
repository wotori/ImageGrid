//! Explicit reads only. Never infer a successful submission from an intent.
use crate::consent::stale;
use imagegrid_providers::{
    Call,
    simulation::{Simulator, result},
};
use imagegrid_storage::{
    project::{Error, Project},
    runs::Run,
};

fn connected(p: &Project, s: &Simulator, id: &str) -> Result<Run, Error> {
    let run = p.run(id)?;
    if run.historical {
        return Err(Error::ReadOnly);
    }
    let offer = p.accounting(id)?.offer;
    if s.disconnected
        || offer.terms != s.terms
        || offer.scenario != s.scenario
        || offer.project != p.metadata()?.id
    {
        return Err(stale());
    }
    Ok(run)
}
pub fn reconcile(p: &mut Project, s: &mut Simulator, id: &str, n: u8) -> Result<bool, Error> {
    let run = connected(p, s, id)?;
    if !run
        .slots
        .iter()
        .any(|a| a.number == n && matches!(a.state.as_str(), "sending" | "unknown"))
    {
        return Err(Error::CommandConflict);
    }
    if let Some(job) = s.lookup(id, n, &run.snapshot.request) {
        p.acknowledge(id, n, Some(job))?;
        return Ok(true);
    }
    Ok(false)
}
pub fn cancel(p: &mut Project, s: &mut Simulator, id: &str, n: u8) -> Result<(), Error> {
    connected(p, s, id)?;
    if p.request_cancel(id, n)? {
        s.calls.push(Call::Cancel)
    }
    Ok(())
}
pub fn download(p: &mut Project, s: &mut Simulator, id: &str, n: u8) -> Result<(), Error> {
    connected(p, s, id)?;
    let now = i64::try_from(s.now).map_err(|_| stale())?;
    if let Some(first) = p.lease_read(id, n, true, now)?
        && let Ok(data) = s.fetch(n, first)
    {
        p.ingest_result(id, n, &result(id, n), &data)?;
    }
    Ok(())
}
pub fn poll(p: &mut Project, s: &mut Simulator, id: &str) -> Result<(), Error> {
    let run = connected(p, s, id)?;
    let now = i64::try_from(s.now).map_err(|_| stale())?;
    for a in run.slots {
        let n = a.number;
        if let Some(first) = p.lease_read(id, n, false, now)? {
            let reply = s.poll(id, n, first).map_err(|_| stale())?;
            p.settle(id, n, reply, now)?;
            download(p, s, id, n)?;
        }
    }
    Ok(())
}
