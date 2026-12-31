use crate::consent::{Gate, frozen, stale};
use imagegrid_providers::simulation::Simulator;
use imagegrid_storage::project::{Error, Project};
impl Gate {
    /// A second explicit action consumes the exact quote shown to this window.
    pub fn approve(&mut self, p: &mut Project, id: &str, server: &Simulator) -> Result<(), Error> {
        let (offer, rev) = self.offer.take().ok_or_else(stale)?;
        if !server.can_submit() {
            return Err(Error::InvalidInput("Provider changed".into()));
        }
        if id != offer.id || offer.scenario != server.scenario || p.metadata()?.id != offer.project
        {
            return Err(stale());
        }
        let snapshot = frozen(p)?;
        if snapshot.fingerprint() != offer.fingerprint
            || !offer.valid(&server.terms, snapshot.request.params.count, server.now)
        {
            return Err(stale());
        }
        p.reserve_simulation(rev, &snapshot, &offer, &server.terms, server.now)
    }
}
