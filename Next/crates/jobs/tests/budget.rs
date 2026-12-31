mod common;
use imagegrid_jobs::{consent::Gate, dispatch::dispatch};
use imagegrid_providers::simulation::Simulator;
use imagegrid_storage::project::*;
fn offer(p: &Project, price: u64) -> (Gate, Simulator, String) {
    let (mut g, mut s) = (Gate::default(), Simulator::default());
    s.terms.per_slot = Some(price);
    let ticket = g.review(p, &s).unwrap().ticket.clone();
    let id = g.estimate(p, &ticket, &mut s).unwrap().id.clone();
    (g, s, id)
}
fn setup() -> (tempfile::TempDir, Project) {
    let (tmp, mut p, _) = common::setup();
    let mut st = p.studio().unwrap();
    st.book.drafts[0].params.count = 1;
    p.save_book(st.revision, &st.book).unwrap();
    (tmp, p)
}
#[test]
fn no_spend_without_a_separate_bounded_and_current_approval() {
    let (_tmp, mut p) = setup();
    for i in 0..8 {
        let (mut gate, mut s, id) = offer(&p, if i == 0 { 41 } else { 40 });
        match i {
            1 => s.terms.account.push('x'),
            2 => s.terms.unit = "other".into(),
            3 => s.terms.per_slot = Some(39),
            4 => s.now = 120,
            5 => s.terms.capped = false,
            6 => s.terms.per_slot = None,
            7 => gate.discard(),
            _ => (),
        }
        assert!(gate.approve(&mut p, &id, &s).is_err());
        assert!(p.run(&id).is_err());
        assert_eq!(p.budget().unwrap().available, 40);
    }
    let (mut gate, s, id) = offer(&p, 40);
    gate.approve(&mut p, &id, &s).unwrap();
    assert!(gate.approve(&mut p, &id, &s).is_err());
    assert_eq!(p.budget().unwrap().reserved, 60);
    assert_eq!(p.stop_waiting(&id).unwrap(), 1);
    assert_eq!(p.stop_waiting(&id).unwrap(), 0);
    assert_eq!(p.budget().unwrap().reserved, 20);
    let (mut g, mut service, key) = offer(&p, 40);
    g.approve(&mut p, &key, &service).unwrap();
    assert!(g.approve(&mut p, &key, &service).is_err());
    assert_eq!(dispatch(&mut p, &mut service, &key).unwrap(), 1);
    assert_eq!(dispatch(&mut p, &mut service, &key).unwrap(), 0);
    assert_eq!(service.submitted.len(), 1);
}
#[test]
fn race_for_last_forty_across_connections() {
    let (tmp, p) = setup();
    let b = std::sync::Arc::new(std::sync::Barrier::new(2));
    let threads = (0..2)
        .map(|_| {
            let (mut g, s, id) = offer(&p, 30);
            let barrier = b.clone();
            let mut other = Project::open(&tmp.path().join("city"), Access::ReadWrite).unwrap();
            std::thread::spawn(move || {
                barrier.wait();
                let mut service = s;
                if g.approve(&mut other, &id, &service).is_err() {
                    return false;
                }
                assert_eq!(dispatch(&mut other, &mut service, &id).unwrap(), 1);
                assert_eq!(service.submitted.len(), 1);
                true
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(
        threads
            .into_iter()
            .map(|t| t.join().unwrap())
            .filter(|v| *v)
            .count(),
        1
    );
    assert_eq!(p.budget().unwrap().available, 10)
}

#[test]
fn restored_receipts_are_inert_and_demo_cannot_claim_approved_slots() {
    let (tmp, mut p) = setup();
    let (mut gate, s, id) = offer(&p, 30);
    gate.approve(&mut p, &id, &s).unwrap();
    let mut demo = Default::default();
    assert!(imagegrid_jobs::process(&mut p, &mut demo, &id, 1).is_err());
    assert!(demo.calls.is_empty());
    let archive = tmp.path().join("archive");
    let copy = tmp.path().join("copy");
    p.history_checked(&archive, &p.items().unwrap()[0].id, &Default::default())
        .unwrap();
    Project::restore_history(&archive, &copy).unwrap();
    let mut restored = Project::open(&copy, Access::ReadWrite).unwrap();
    assert!(restored.run(&id).unwrap().historical);
    assert!(restored.stop_waiting(&id).is_err());
    assert_eq!(restored.budget().unwrap().reserved, 20);
    assert_eq!(restored.accounting(&id).unwrap().offer.total, 30);
}
