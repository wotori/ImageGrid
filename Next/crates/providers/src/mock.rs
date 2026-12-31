//! Explicit offline simulator. Time, order and failures are controlled by the caller.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
pub const MODEL: &str = "poster-test-v1";
pub fn scope() -> Scope {
    Scope {
        provider: ProviderId("mock".into()),
        workspace: WorkspaceId("offline".into()),
    }
}
pub fn model() -> Model {
    Model {
        id: MODEL.into(),
        aspects: vec!["2:3".into()],
        roles: ["основа", "палитра", "композиция", "свет", "стиль"]
            .map(String::from)
            .to_vec(),
        max_refs: 2,
        max_count: 4,
        credits: Some(0),
        seed: None,
    }
}
#[derive(Debug, Default)]
pub struct MockProvider {
    pub now: u64,
    pub calls: Vec<(Call, String)>,
    pub lost: Option<u8>,
    pub failed: Option<u8>,
    pub broken: Option<u8>,
    accepted: BTreeMap<String, u8>,
    ready: BTreeSet<String>,
}
impl MockProvider {
    pub fn accepted(&self) -> usize {
        self.accepted.len()
    }
    pub fn complete(&mut self, job: &External<JobId>) -> Result<(), Error> {
        if job.scope != scope() || !self.accepted.contains_key(&job.id.0) {
            return Err(Error::Invalid);
        }
        self.ready.insert(job.id.0.clone());
        Ok(())
    }
    pub fn bytes(slot: u8) -> Result<Vec<u8>, Error> {
        if !(1..=4).contains(&slot) {
            return Err(Error::Invalid);
        }
        imagegrid_media::poster::sample(slot).map_err(|_| Error::Unavailable)
    }
}
impl GenerationProvider for MockProvider {
    fn catalog(&self) -> Vec<Model> {
        vec![model()]
    }
    fn estimate(&mut self, req: &Request) -> Result<Quote, Error> {
        self.check(req)?;
        self.calls.push((Call::Estimate, req.model.clone()));
        Ok(Quote {
            credits: Some(0),
            expires: self.now.saturating_add(60),
        })
    }
    fn submit(
        &mut self,
        req: &Request,
        quote: &Quote,
        attempt: &str,
        slot: u8,
    ) -> Result<External<JobId>, Error> {
        self.check(req)?;
        if self.now >= quote.expires {
            return Err(Error::Expired);
        }
        if !(1..=req.params.count).contains(&slot) || quote.credits != Some(0) || attempt.is_empty()
        {
            return Err(Error::Invalid);
        }
        let id = job_id(attempt, slot);
        self.calls.push((Call::Submit, id.clone()));
        self.accepted.insert(id.clone(), slot);
        if self.lost == Some(slot) {
            return Err(Error::UnknownSubmission);
        }
        Ok(External {
            scope: scope(),
            id: JobId(id),
        })
    }
    fn status(&mut self, job: &External<JobId>) -> Result<Status, Error> {
        if job.scope != scope() {
            return Err(Error::Invalid);
        }
        let n = *self.accepted.get(&job.id.0).ok_or(Error::Invalid)?;
        self.calls.push((Call::Status, job.id.0.clone()));
        Ok(if self.failed == Some(n) {
            Status::Failed
        } else if self.ready.contains(&job.id.0) {
            Status::Ready(External {
                scope: scope(),
                id: ResultId(job.id.0.clone()),
            })
        } else {
            Status::Running
        })
    }
    fn download(&mut self, id: &External<ResultId>) -> Result<Vec<u8>, Error> {
        if id.scope != scope() {
            return Err(Error::Invalid);
        }
        let slot = *self.accepted.get(&id.id.0).ok_or(Error::Invalid)?;
        self.calls.push((Call::Download, id.id.0.clone()));
        if !self.ready.contains(&id.id.0) || self.failed == Some(slot) || self.broken == Some(slot)
        {
            return Err(Error::Unavailable);
        }
        Self::bytes(slot)
    }
}
pub fn job_id(attempt: &str, slot: u8) -> String {
    format!("demo-{attempt}-{slot}")
}
impl MockProvider {
    /// Rehydrate a known local job without sending it again.
    pub fn resume(&mut self, attempt: &str, n: u8) {
        self.accepted.insert(job_id(attempt, n), n);
    }
}
