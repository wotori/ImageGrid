use crate::consent::{frozen, stale};
use imagegrid_providers::{GenerationProvider, Quote, simulation::Simulator};
use imagegrid_storage::project::{Error, Project};

/// Each synthetic request has one slot. Even a partially acknowledged series
/// cannot shift later IDs into a different slot. An interrupted 'sending'
/// attempt is quarantined exactly like an explicit unknown response.
pub fn dispatch(p: &mut Project, server: &mut Simulator, id: &str) -> Result<usize, Error> {
    let run = p.run(id)?;
    if run.historical || !run.snapshot.valid_guarded() {
        return Err(Error::ReadOnly);
    }
    let offer = p.accounting(id)?.offer;
    let request = &run.snapshot.request;
    if !server.can_submit()
        || offer.scenario != server.scenario
        || !offer.valid(&server.terms, request.params.count, server.now)
    {
        return Err(stale());
    }
    server.media = run.snapshot.attachments.iter().flatten().cloned().collect();
    let quote = Quote {
        credits: Some(offer.total),
        expires: offer.expires,
    };
    let mut sent = 0;
    for slot in run.slots.iter().filter(|s| s.state == "confirmed") {
        let rev = p.metadata()?.revision;
        if frozen(p)?.fingerprint() != offer.fingerprint {
            return Err(stale());
        }
        if !p.claim_simulation(id, slot.number, rev, &server.terms, server.now)? {
            break;
        }
        // No network exception proves that the provider declined a job.
        let result = server.submit(request, &quote, id, slot.number);
        p.acknowledge(id, slot.number, result.ok())?;
        sent += 1;
    }
    Ok(sent)
}
