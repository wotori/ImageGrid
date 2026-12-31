//! Data consent and spending approval are different, short-lived native capabilities.
//! Neither capability is serialized, restored from the project or provided by JS.
use imagegrid_creative::run::RunSnapshot;
use imagegrid_providers::{
    GenerationProvider, Request,
    simulation::{Offer, Scenario, Simulator, Terms, scope},
};
use imagegrid_storage::project::{Error, Project};
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize, Debug)]
pub struct File {
    pub item: String,
    pub role: String,
    pub digest: String,
    pub bytes: usize,
}
#[derive(Serialize, Debug)]
pub struct Review {
    pub ticket: String,
    pub terms: Terms,
    pub project: String,
    pub request: Request,
    pub files: Vec<File>,
    pub scenario: Scenario,
}
struct Pending {
    view: Review,
    fingerprint: String,
    revision: u64,
}
#[derive(Default)]
pub struct Gate {
    review: Option<Pending>,
    pub(crate) offer: Option<(Offer, u64)>,
}
pub(crate) fn stale() -> Error {
    Error::InvalidInput("Review required".into())
}
pub(crate) fn frozen(p: &Project) -> Result<RunSnapshot, Error> {
    let mut snap = p.prepare_run()?;
    snap.scope = scope();
    snap.schema = 2;
    if !snap.valid_guarded() {
        return Err(stale());
    }
    Ok(snap)
}
type Attachments = Vec<(String, Vec<u8>)>;
fn payload(p: &Project, s: &RunSnapshot) -> Result<(Vec<File>, Attachments), Error> {
    let mut files = vec![];
    let mut data = vec![];
    for (r, hash) in s.draft.refs.iter().zip(&s.attachments) {
        if let Some(digest) = hash {
            let bytes = p.checked_attachment(r, digest)?;
            files.push(File {
                item: r.item.clone(),
                role: r.role.clone(),
                digest: digest.clone(),
                bytes: bytes.len(),
            });
            data.push((r.role.clone(), bytes));
        }
    }
    Ok((files, data))
}
impl Gate {
    pub fn discard(&mut self) {
        *self = Self::default()
    }
    pub fn review(&mut self, p: &Project, server: &Simulator) -> Result<&Review, Error> {
        self.discard();
        let meta = p.metadata()?;
        let snap = frozen(p)?;
        server
            .terms
            .total(snap.request.params.count)
            .map_err(|_| stale())?;
        let (files, _) = payload(p, &snap)?;
        let fingerprint = snap.fingerprint();
        let view = Review {
            ticket: Uuid::new_v4().to_string(),
            project: meta.id,
            request: snap.request,
            files,
            terms: server.terms.clone(),
            scenario: server.scenario,
        };
        Ok(&self
            .review
            .insert(Pending {
                view,
                fingerprint,
                revision: meta.revision,
            })
            .view)
    }
    pub fn estimate(
        &mut self,
        p: &Project,
        ticket: &str,
        server: &mut Simulator,
    ) -> Result<&Offer, Error> {
        let pending = self.review.take().ok_or_else(stale)?;
        let v = pending.view;
        if !server.supported(imagegrid_providers::Call::Estimate)
            || !server.supported(imagegrid_providers::Call::Attach)
            || ticket != v.ticket
            || v.terms != server.terms
            || server.scenario != v.scenario
            || v.project != p.metadata()?.id
        {
            return Err(stale());
        }
        let snapshot = frozen(p)?;
        if snapshot.fingerprint() != pending.fingerprint {
            return Err(stale());
        }
        let (_, files) = payload(p, &snapshot)?;
        if p.metadata()?.revision != pending.revision {
            return Err(stale());
        }
        for (role, bytes) in files {
            server.attach(&role, &bytes).map_err(|_| stale())?;
        }
        server.media = snapshot.attachments.iter().flatten().cloned().collect();
        let quote = server.estimate(&snapshot.request).map_err(|_| stale())?;
        let offer = Offer {
            id: Uuid::new_v4().to_string(),
            project: v.project,
            fingerprint: pending.fingerprint,
            terms: v.terms,
            issued: server.now,
            expires: quote.expires,
            total: quote.credits.ok_or_else(stale)?,
            scenario: v.scenario,
        };
        if !offer.valid(&server.terms, snapshot.request.params.count, server.now) {
            return Err(stale());
        }
        Ok(&self.offer.insert((offer, pending.revision)).0)
    }
}
