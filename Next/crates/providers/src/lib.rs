//! Transport-independent contract. No credentials, account lookup or implicit fallback.
use serde::{Deserialize, Serialize};
pub mod higgsfield;
pub mod mock;
pub mod simulation;
macro_rules! id {
 ($($name:ident),*)=>{$(
 #[derive(Debug,Clone,Hash,PartialEq,Eq,Serialize,Deserialize)]
 pub struct $name(pub String);
 )*}
}
id!(ProviderId, WorkspaceId, JobId, ResultId, PlacementId);
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Scope {
    pub provider: ProviderId,
    pub workspace: WorkspaceId,
}
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct External<T> {
    pub scope: Scope,
    pub id: T,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Read,
    Transfer,
    Spend,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Catalog,
    Import,
    Attach,
    Estimate,
    Submit,
    Status,
    Download,
    Cancel,
}
impl Call {
    pub fn effect(self) -> Effect {
        match self {
            Self::Catalog | Self::Import | Self::Status | Self::Download => Effect::Read,
            Self::Cancel | Self::Estimate | Self::Attach => Effect::Transfer,
            Self::Submit => Effect::Spend,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Unsupported(Call),
    Invalid,
    Expired,
    Rejected,
    UnknownSubmission,
    Unavailable,
}
impl Error {
    pub fn definitely_not_submitted(&self) -> bool {
        !matches!(self, Self::UnknownSubmission | Self::Unavailable)
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameters {
    pub aspect: String,
    pub count: u8,
    pub seed: Option<u32>,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            aspect: "2:3".into(),
            count: 4,
            seed: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub aspects: Vec<String>,
    pub roles: Vec<String>,
    pub max_refs: u8,
    pub max_count: u8,
    pub seed: Option<bool>,
    pub credits: Option<u64>,
}
impl Model {
    pub fn validate(&self, req: &Request) -> Result<(), Error> {
        if req.model != self.id
            || !self.aspects.contains(&req.params.aspect)
            || !(1..=self.max_count).contains(&req.params.count)
            || (req.params.seed.is_some() && self.seed != Some(true))
            || req.roles.len() > self.max_refs as usize
            || req.roles.iter().any(|r| !self.roles.contains(r))
            || req.prompt.trim().is_empty()
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub model: String,
    pub params: Parameters,
    pub prompt: String,
    pub roles: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub credits: Option<u64>,
    pub expires: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Running,
    Ready(External<ResultId>),
    Failed,
}
#[derive(Debug, Clone)]
pub struct Imported {
    pub result: External<ResultId>,
    pub placement: External<PlacementId>,
    pub prompt: Option<String>,
    pub params: Option<Parameters>,
}
pub trait GenerationProvider {
    fn catalog(&self) -> Vec<Model>;
    fn check(&self, request: &Request) -> Result<(), Error> {
        self.catalog()
            .iter()
            .find(|m| m.id == request.model)
            .ok_or(Error::Unsupported(Call::Submit))?
            .validate(request)
    }
    fn import(&mut self) -> Result<Vec<Imported>, Error> {
        Err(Error::Unsupported(Call::Import))
    }
    fn attach(&mut self, _role: &str, _png: &[u8]) -> Result<(), Error> {
        Err(Error::Unsupported(Call::Attach))
    }
    fn estimate(&mut self, _req: &Request) -> Result<Quote, Error> {
        Err(Error::Unsupported(Call::Estimate))
    }
    fn submit(
        &mut self,
        _req: &Request,
        _quote: &Quote,
        _attempt: &str,
        _slot: u8,
    ) -> Result<External<JobId>, Error> {
        Err(Error::Unsupported(Call::Submit))
    }
    fn status(&mut self, _job: &External<JobId>) -> Result<Status, Error> {
        Err(Error::Unsupported(Call::Status))
    }
    fn download(&mut self, _id: &External<ResultId>) -> Result<Vec<u8>, Error> {
        Err(Error::Unsupported(Call::Download))
    }
}
