//! The only launch path in the offline build takes a concrete simulator.
//! A renderer cannot select an adapter, provide credentials or set the price.
pub mod budget;
pub mod consent;
pub mod dispatch;
pub mod recovery;
use imagegrid_providers::{
    External, GenerationProvider, JobId, ResultId, Status,
    mock::{self, MockProvider},
};
use imagegrid_storage::{
    project::{Error, Project},
    queue::Event,
};

pub fn process(p: &mut Project, provider: &mut MockProvider, id: &str, n: u8) -> Result<(), Error> {
    let run = p.run(id)?;
    if run.historical || !run.snapshot.valid_demo() {
        return Err(Error::ReadOnly);
    }
    let slot = run
        .slots
        .iter()
        .find(|s| s.number == n)
        .ok_or(Error::Missing)?;
    let req = &run.snapshot.request;
    let job = match slot.state.as_str() {
        "draft" => {
            let quote = provider.estimate(req).map_err(|_| Error::InvalidProject)?;
            if !p.transition(id, n, Event::ClaimDemo)? {
                return Ok(());
            }
            match provider.submit(req, &quote, id, n) {
                Ok(job) => {
                    p.transition(id, n, Event::Accepted(job.clone()))?;
                    job
                }
                Err(err) => {
                    p.transition(
                        id,
                        n,
                        if err.definitely_not_submitted() {
                            Event::Declined
                        } else {
                            Event::Unknown
                        },
                    )?;
                    return Ok(());
                }
            }
        }
        "accepted" | "running" | "downloading" => {
            let key = slot.job.clone().ok_or(Error::InvalidProject)?;
            if key != mock::job_id(id, n) {
                return Err(Error::InvalidProject);
            }
            provider.resume(id, n);
            External {
                scope: mock::scope(),
                id: JobId(key),
            }
        }
        _ => return Ok(()),
    };
    if matches!(slot.state.as_str(), "accepted" | "draft") {
        p.transition(id, n, Event::Running)?;
    }
    provider.complete(&job).map_err(|_| Error::InvalidProject)?;
    let result = if slot.state == "downloading" {
        External {
            scope: mock::scope(),
            id: ResultId(slot.result.clone().ok_or(Error::InvalidProject)?),
        }
    } else {
        match provider.status(&job).map_err(|_| Error::InvalidProject)? {
            Status::Failed => {
                p.transition(id, n, Event::Failed)?;
                return Ok(());
            }
            Status::Running => return Ok(()),
            Status::Ready(r) => {
                p.transition(id, n, Event::Download(r.clone()))?;
                r
            }
        }
    };
    let data = provider.download(&result).map_err(|_| Error::DamagedBlob)?;
    p.ingest_result(id, n, &result, &data)?;
    Ok(())
}
