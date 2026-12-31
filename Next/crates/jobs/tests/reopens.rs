mod common;
use imagegrid_jobs::{consent::Gate, dispatch::dispatch, recovery::*};
use imagegrid_providers::simulation::Scenario;
use imagegrid_storage::project::{Access, Project};

use common::guarded as setup;
#[test]
fn private_edits_do_not_bypass_unknown_attempt_and_old_approval_dies_on_restart() {
    let (tmp, mut p, mut s, id) = setup(Scenario::Lost, 1);
    dispatch(&mut p, &mut s, &id).unwrap();
    let mut st = p.studio().unwrap();
    st.book.drafts[0].refs[0].note.push_str("edited");
    p.save_book(st.revision, &st.book).unwrap();
    let mut gate = Gate::default();
    let t = gate.review(&p, &s).unwrap().ticket.clone();
    let key = gate.estimate(&p, &t, &mut s).unwrap().id.clone();
    assert!(gate.approve(&mut p, &key, &s).is_err());
    let t = gate.review(&p, &s).unwrap().ticket.clone();
    let unused = gate.estimate(&p, &t, &mut s).unwrap().id.clone();
    drop(p);
    let mut p = Project::open(&tmp.path().join("city"), Access::ReadWrite).unwrap();
    assert!(Gate::default().approve(&mut p, &unused, &s).is_err());
    assert_eq!(p.budget().unwrap().reserved, 30);
    assert_eq!(s.submitted.len(), 1);
}

#[test]
fn partial_history_and_restored_copy_are_passive_on_two_reopens() {
    let (tmp, mut p, mut s, id) = setup(Scenario::Partial, 4);
    for _ in 0..2 {
        dispatch(&mut p, &mut s, &id).unwrap();
        poll(&mut p, &mut s, &id).unwrap();
    }
    let archive = tmp.path().join("archive");
    let copy = tmp.path().join("copy");
    let original = tmp.path().join("city");
    let focus = p.run(&id).unwrap().slots[0].item.clone().unwrap();
    p.history_checked(&archive, &focus, &Default::default())
        .unwrap();
    Project::restore_history(&archive, &copy).unwrap();
    drop(p);
    let count = s.calls.len();
    for _ in 0..2 {
        let mut p = Project::open(&original, Access::ReadWrite).unwrap();
        assert_eq!(dispatch(&mut p, &mut s, &id).unwrap(), 0);
        poll(&mut p, &mut s, &id).unwrap();
        assert_eq!(p.budget().unwrap().reserved, 30);
        assert_eq!(
            p.run(&id)
                .unwrap()
                .slots
                .iter()
                .filter(|a| a.item.is_some())
                .count(),
            2
        );
        let mut inert = Project::open(&copy, Access::ReadWrite).unwrap();
        assert!(dispatch(&mut inert, &mut s, &id).is_err());
        assert!(poll(&mut inert, &mut s, &id).is_err());
        assert!(download(&mut inert, &mut s, &id, 1).is_err());
        assert!(reconcile(&mut inert, &mut s, &id, 4).is_err());
        assert_eq!(inert.budget().unwrap().available, 40);
        assert_eq!(s.calls.len(), count);
    }
}
