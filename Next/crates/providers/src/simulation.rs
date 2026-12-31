//! Synthetic remote-like service for S3. No socket, environment, key or live fallback.
use crate::higgsfield::generation::{RECORD, Replay};
use crate::*;
pub const UNIT: &str = "test-credit";
pub const ACCOUNT: &str = "sample-owner";
pub const SCHEMA: &str = "s3-fixture-v1";
pub fn scope() -> Scope {
    Scope {
        provider: ProviderId("simulated-remote".into()),
        workspace: WorkspaceId("demo-studio".into()),
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    #[default]
    Normal,
    Partial,
    Interrupted,
    Drift,
    Lost,
    RateLimited,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub scope: Scope,
    pub account: String,
    pub unit: String,
    pub schema: String,
    pub per_slot: Option<u64>,
    pub capped: bool,
    pub parallel: u8,
    pub batch: u8,
}
impl Default for Terms {
    fn default() -> Self {
        Self {
            scope: scope(),
            account: ACCOUNT.into(),
            unit: UNIT.into(),
            schema: SCHEMA.into(),
            per_slot: Some(10),
            capped: true,
            parallel: 2,
            batch: 1,
        }
    }
}
impl Terms {
    pub fn total(&self, count: u8) -> Result<u64, Error> {
        if self.scope != scope()
            || self.account != ACCOUNT
            || self.schema != SCHEMA
            || self.unit != UNIT
            || !self.capped
            || !(1..=4).contains(&count)
            || !(1..=2).contains(&self.parallel)
            || self.batch != 1
        {
            return Err(Error::Invalid);
        }
        self.per_slot
            .filter(|n| *n > 0)
            .and_then(|v| v.checked_mul(u64::from(count)))
            .filter(|n| *n <= i64::MAX as u64)
            .ok_or(Error::Invalid)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub id: String,
    pub project: String,
    pub fingerprint: String,
    pub terms: Terms,
    pub issued: u64,
    pub expires: u64,
    pub total: u64,
    pub scenario: Scenario,
}
impl Offer {
    pub fn valid(&self, terms: &Terms, count: u8, now: u64) -> bool {
        &self.terms == terms
            && terms.total(count) == Ok(self.total)
            && self.issued <= now
            && now < self.expires
            && self.expires <= self.issued.saturating_add(120)
    }
}
/// Audit entries deliberately contain no prompts, bytes or access credentials.
#[derive(Default)]
pub struct Simulator {
    pub terms: Terms,
    pub now: u64,
    pub disconnected: bool,
    pub missing: Option<Call>,
    pub media: Vec<String>,
    pub scenario: Scenario,
    pub calls: Vec<Call>,
    pub submitted: Vec<(String, u8, Request)>,
    pub uploads: Vec<(String, usize)>,
}
impl Simulator {
    pub fn supported(&self, call: Call) -> bool {
        !self.disconnected
            && self.missing != Some(call)
            && Replay::parse(RECORD).is_ok_and(|r| r.supports(call))
    }
    pub fn can_submit(&self) -> bool {
        self.scenario != Scenario::Drift
            && [
                Call::Catalog,
                Call::Attach,
                Call::Estimate,
                Call::Submit,
                Call::Status,
                Call::Download,
            ]
            .into_iter()
            .all(|c| self.supported(c))
    }
}
impl GenerationProvider for Simulator {
    fn catalog(&self) -> Vec<Model> {
        let Ok(replay) = Replay::parse(RECORD) else {
            return vec![];
        };
        if !self.supported(Call::Catalog) {
            return vec![];
        }
        vec![Model {
            credits: self.terms.per_slot,
            ..replay.model()
        }]
    }
    fn attach(&mut self, role: &str, png: &[u8]) -> Result<(), Error> {
        if !self.supported(Call::Attach)
            || !mock::model().roles.iter().any(|r| r == role)
            || !png.starts_with(b"\x89PNG\r\n\x1a\n")
        {
            return Err(Error::Invalid);
        }
        self.calls.push(Call::Attach);
        self.uploads.push((role.to_owned(), png.len()));
        Ok(())
    }
    fn estimate(&mut self, request: &Request) -> Result<Quote, Error> {
        if !self.supported(Call::Estimate) {
            return Err(Error::Unavailable);
        }
        self.check(request)?;
        let credits = Some(self.terms.total(request.params.count)?);
        higgsfield::generation::params(request, &self.media, false)?;
        self.calls.push(Call::Estimate);
        Ok(Quote {
            credits,
            expires: self.now.saturating_add(120),
        })
    }

    fn submit(
        &mut self,
        req: &Request,
        quote: &Quote,
        attempt: &str,
        n: u8,
    ) -> Result<External<JobId>, Error> {
        if !self.can_submit() {
            return Err(Error::Unavailable);
        }
        self.check(req)?;
        if !quote
            .credits
            .is_some_and(|amount| self.terms.total(req.params.count) == Ok(amount))
            || self.now >= quote.expires
            || !(1..=req.params.count).contains(&n)
        {
            return Err(Error::Rejected);
        }
        higgsfield::generation::params(req, &self.media, true)?;
        self.calls.push(Call::Submit);
        let mut single = req.clone();
        single.params.count = 1;
        self.submitted.push((attempt.to_string(), n, single));
        if self.scenario == Scenario::Lost || self.scenario == Scenario::Partial && n == 4 {
            return Err(Error::UnknownSubmission);
        }
        Ok(job(attempt, n))
    }
}
pub fn job(id: &str, n: u8) -> External<JobId> {
    External {
        scope: scope(),
        id: JobId(format!("s3-{id}-{n}")),
    }
}
pub fn result(id: &str, n: u8) -> External<ResultId> {
    External {
        scope: scope(),
        id: ResultId(format!("s3-result-{id}-{n}")),
    }
}

/// Only the fixture can attest to a final charge. A cancellation request,
/// error or missing connection alone never yields a settlement.
pub enum Reply {
    Limited {
        retry_in: u32,
    },
    RejectedWithoutCharge,
    Complete {
        output: External<ResultId>,
        model: String,
        cost: u64,
    },
}
impl Simulator {
    pub fn poll(&mut self, id: &str, n: u8, first: bool) -> Result<Reply, Error> {
        if !self.supported(Call::Status) {
            return Err(Error::Unavailable);
        }
        let replay = Replay::parse(RECORD)?;
        self.calls.push(Call::Status);
        if self.scenario == Scenario::RateLimited && first {
            return Ok(Reply::Limited {
                retry_in: replay.job.retry_after,
            });
        }
        if self.scenario == Scenario::Partial && n == 3 {
            return Ok(Reply::RejectedWithoutCharge);
        }
        Ok(Reply::Complete {
            output: result(id, n),
            model: replay.job.model,
            cost: replay.job.credits,
        })
    }
    pub fn fetch(&mut self, n: u8, first: bool) -> Result<Vec<u8>, Error> {
        if !self.supported(Call::Download) {
            return Err(Error::Unavailable);
        }
        self.calls.push(Call::Download);
        if self.scenario == Scenario::Interrupted && first {
            return Err(Error::Unavailable);
        }
        mock::MockProvider::bytes(n)
    }
    pub fn lookup(&mut self, id: &str, n: u8, req: &Request) -> Option<External<JobId>> {
        if !self.supported(Call::Status) {
            return None;
        }
        self.calls.push(Call::Status);
        let mut single = req.clone();
        single.params.count = 1;
        self.submitted
            .iter()
            .any(|(i, k, r)| i == id && *k == n && r == &single)
            .then(|| job(id, n))
    }
}
