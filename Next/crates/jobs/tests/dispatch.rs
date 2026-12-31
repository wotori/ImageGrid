mod common;
use imagegrid_jobs::{consent::Gate, dispatch::dispatch};
use imagegrid_providers::{
    Call,
    simulation::{Scenario, Simulator},
};
use imagegrid_storage::project::{Access, Project};

fn approved(p: &mut Project, s: &mut Simulator) -> String {
    let mut gate = Gate::default();
    let key = gate.review(p, s).unwrap().ticket.clone();
    let id = gate.estimate(p, &key, s).unwrap().id.clone();
    gate.approve(p, &id, s).unwrap();
    id
}
#[test]
fn respect_parallelism_and_never_repeat_even_after_loss() {
    let (tmp, mut p, _) = common::setup();
    let mut s = Simulator::default();
    let id = approved(&mut p, &mut s);
    assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 2);
    assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 0);
    assert_eq!(
        s.submitted.iter().map(|(_, n, _)| *n).collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(p.stop_waiting(&id).unwrap(), 2);
    assert_eq!(p.budget().unwrap().reserved, 40);
    drop(p);
    let mut p = Project::open(&tmp.path().join("city"), Access::ReadWrite).unwrap();
    assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 0);
    assert_eq!(s.calls.iter().filter(|c| **c == Call::Submit).count(), 2)
}
#[test]
fn missing_ack_holds_the_slot_after_restart() {
    let (tmp, mut p, _) = common::setup();
    let mut s = Simulator {
        scenario: Scenario::Lost,
        ..Default::default()
    };
    let mut st = p.studio().unwrap();
    st.book.drafts[0].params.count = 1;
    p.save_book(st.revision, &st.book).unwrap();
    let id = approved(&mut p, &mut s);
    assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 1);
    drop(p);
    let mut p = Project::open(&tmp.path().join("city"), Access::ReadWrite).unwrap();
    assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 0);
    assert_eq!(s.submitted.len(), 1);
    assert_eq!(p.budget().unwrap().reserved, 30);
    let slot = &p.run(&id).unwrap().slots[0];
    assert_eq!(slot.state, "unknown");
    assert!(slot.job.is_none());
}
#[test]
fn stop_on_price_drift_and_misbound_identifiers() {
    let (_tmp, mut p, _) = common::setup();
    let mut s = Simulator::default();
    let id = approved(&mut p, &mut s);
    s.terms.per_slot = Some(11);
    assert!(dispatch(&mut p, &mut s, &id).is_err());
    assert!(s.submitted.is_empty());
    s.terms.per_slot = Some(10);
    assert!(
        p.claim_simulation(&id, 1, p.metadata().unwrap().revision, &s.terms, 0)
            .unwrap()
    );
    p.acknowledge(&id, 1, Some(imagegrid_providers::simulation::job(&id, 2)))
        .unwrap();
    assert_eq!(p.run(&id).unwrap().slots[0].state, "unknown");
    assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 1);
    assert_eq!(s.submitted[0].1, 2)
}

#[test]
fn changes_after_approval_stop_before_claim() {
    let (_tmp, mut p, _) = common::setup();
    let mut s = Simulator::default();
    let id = approved(&mut p, &mut s);
    for mode in 0..6 {
        s.terms = Default::default();
        s.missing = None;
        s.disconnected = false;
        match mode {
            0 => s.missing = Some(Call::Status),
            1 => s.terms.scope.workspace.0.push_str("-other"),
            2 => s.disconnected = true,
            3 => s.terms.scope = imagegrid_providers::mock::scope(),
            4 => s.terms.schema.push('2'),
            _ => s.now = 121,
        }
        assert!(dispatch(&mut p, &mut s, &id).is_err());
    }
    assert!(s.submitted.is_empty());
    assert!(
        p.run(&id)
            .unwrap()
            .slots
            .iter()
            .all(|slot| slot.attempt == 0)
    );
}
