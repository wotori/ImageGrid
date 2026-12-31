mod common;
use imagegrid_jobs::{consent::Gate, dispatch::dispatch, recovery::*};
use imagegrid_providers::{
    Call,
    simulation::{Scenario, Simulator},
};
use imagegrid_storage::project::{Access, Project};

fn setup(scenario: Scenario, count: u8) -> (tempfile::TempDir, Project, Simulator, String) {
    let (tmp, mut p, _) = common::setup();
    let mut st = p.studio().unwrap();
    st.book.drafts[0].params.count = count;
    p.save_book(st.revision, &st.book).unwrap();
    let mut s = Simulator {
        scenario,
        ..Default::default()
    };
    let mut g = Gate::default();
    let t = g.review(&p, &s).unwrap().ticket.clone();
    let id = g.estimate(&p, &t, &mut s).unwrap().id.clone();
    g.approve(&mut p, &id, &s).unwrap();
    (tmp, p, s, id)
}
#[test]
fn partial_settlement_is_idempotent_and_archives_are_inert() {
    let (tmp, mut p, mut s, id) = setup(Scenario::Partial, 4);
    let initial = p.items().unwrap().len();
    for _ in 0..2 {
        assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 2);
        poll(&mut p, &mut s, &id).unwrap();
    }
    let run = p.run(&id).unwrap();
    assert_eq!(
        run.slots
            .iter()
            .map(|a| a.state.as_str())
            .collect::<Vec<_>>(),
        ["ready", "ready", "declined", "unknown"]
    );
    let b = p.budget().unwrap();
    assert_eq!((b.spent, b.reserved, b.available), (60, 30, 10));
    assert_eq!(p.items().unwrap().len(), initial + 2);
    poll(&mut p, &mut s, &id).unwrap();
    download(&mut p, &mut s, &id, 1).unwrap();
    assert_eq!(s.calls.iter().filter(|c| **c == Call::Download).count(), 2);
    assert_eq!(p.budget().unwrap(), b);
    let archive = tmp.path().join("archive");
    let copy = tmp.path().join("copy");
    p.history_checked(
        &archive,
        run.slots[0].item.as_ref().unwrap(),
        &Default::default(),
    )
    .unwrap();
    Project::restore_history(&archive, &copy).unwrap();
    let mut restored = Project::open(&copy, Access::ReadWrite).unwrap();
    let before = s.calls.len();
    assert!(poll(&mut restored, &mut s, &id).is_err());
    assert!(reconcile(&mut restored, &mut s, &id, 4).is_err());
    assert_eq!(s.calls.len(), before);
    assert!(reconcile(&mut p, &mut s, &id, 4).unwrap());
    assert!(!reconcile(&mut p, &mut s, &id, 4).unwrap_or(false));
    poll(&mut p, &mut s, &id).unwrap();
    assert_eq!(p.budget().unwrap().spent, 70);
    assert_eq!(s.submitted.len(), 4);
}
#[test]
fn retry_after_survives_restart_and_cancel_is_not_a_refund() {
    let (tmp, mut p, mut s, id) = setup(Scenario::RateLimited, 1);
    dispatch(&mut p, &mut s, &id).unwrap();
    cancel(&mut p, &mut s, &id, 1).unwrap();
    cancel(&mut p, &mut s, &id, 1).unwrap();
    assert_eq!(s.calls.iter().filter(|c| **c == Call::Cancel).count(), 1);
    assert_eq!(p.budget().unwrap().reserved, 30);
    poll(&mut p, &mut s, &id).unwrap();
    assert_eq!(p.accounting(&id).unwrap().charges[0].poll_after, 30);
    drop(p);
    let mut p = Project::open(&tmp.path().join("city"), Access::ReadWrite).unwrap();
    let calls = s.calls.len();
    s.now = 29;
    poll(&mut p, &mut s, &id).unwrap();
    s.now = 150;
    s.disconnected = true;
    assert!(poll(&mut p, &mut s, &id).is_err());
    s.disconnected = false;
    s.terms.account.push('x');
    assert!(poll(&mut p, &mut s, &id).is_err());
    s.terms = Default::default();
    assert_eq!(s.calls.len(), calls);
    poll(&mut p, &mut s, &id).unwrap();
    assert_eq!(p.budget().unwrap().spent, 50);
    assert_eq!(p.run(&id).unwrap().slots[0].state, "ready");
}
#[test]
fn crash_boundaries() {
    use std::{env, process};
    if let Ok(path) = env::var("IG_S3_CHILD_TEMP") {
        let mut p = Project::open(std::path::Path::new(&path), Access::ReadWrite).unwrap();
        let id = p.simulated_runs().unwrap().remove(0);
        let mut s = Simulator {
            scenario: p.accounting(&id).unwrap().offer.scenario,
            ..Default::default()
        };
        if s.scenario == Scenario::Lost {
            assert!(
                p.claim_simulation(&id, 1, p.metadata().unwrap().revision, &s.terms, 0)
                    .unwrap()
            );
        } else {
            dispatch(&mut p, &mut s, &id).unwrap();
            if s.scenario == Scenario::Interrupted {
                poll(&mut p, &mut s, &id).unwrap()
            }
        }
        process::exit(77);
    }
    for (scenario, state) in [
        (Scenario::Lost, "sending"),
        (Scenario::Normal, "accepted"),
        (Scenario::Interrupted, "downloading"),
    ] {
        let (tmp, p, mut s, id) = setup(scenario, 1);
        let before = p.items().unwrap().len();
        let path = tmp.path().join("city");
        drop(p);
        let exit = process::Command::new(env::current_exe().unwrap())
            .args(["--exact", "crash_boundaries"])
            .env("IG_S3_CHILD_TEMP", &path)
            .status()
            .unwrap();
        assert_eq!(exit.code(), Some(77));
        s.now = 10;
        for i in 0..2 {
            let mut p = Project::open(&path, Access::ReadWrite).unwrap();
            if i == 0 {
                assert_eq!(p.run(&id).unwrap().slots[0].state, state)
            }
            assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 0);
            poll(&mut p, &mut s, &id).unwrap();
            download(&mut p, &mut s, &id, 1).unwrap();
            if scenario == Scenario::Lost {
                assert!(!reconcile(&mut p, &mut s, &id, 1).unwrap());
                assert_eq!(p.budget().unwrap().reserved, 30);
                assert_eq!(p.items().unwrap().len(), before);
            } else {
                assert_eq!(p.items().unwrap().len(), before + 1);
                assert_eq!(p.budget().unwrap().spent, 50);
                assert_eq!(s.calls.iter().filter(|c| **c == Call::Download).count(), 1);
            }
            assert!(s.submitted.is_empty());
        }
    }
}
