mod common;
use imagegrid_jobs::consent::Gate;
use imagegrid_providers::{Call, simulation::Simulator};
#[test]
fn explicit_transfer_is_one_use_and_carries_only_the_selected_png() {
    let (_tmp, p, _) = common::setup();
    let (mut gate, mut s) = (Gate::default(), Simulator::default());
    let t = gate.review(&p, &s).unwrap().ticket.clone();
    gate.discard();
    assert!(gate.estimate(&p, &t, &mut s).is_err());
    let v = gate.review(&p, &s).unwrap();
    let wire = serde_json::to_string(&v.request).unwrap();
    for marker in ["secret", "objects", "city", "project", "note", "path"] {
        assert!(!wire.contains(marker))
    }
    assert_eq!(v.files.len(), 1);
    let file = &v.files[0];
    let size = file.bytes;
    let t = v.ticket.clone();
    assert!(s.calls.is_empty());
    let quote = gate.estimate(&p, &t, &mut s).unwrap();
    assert_eq!(quote.total, 40);
    assert!(gate.estimate(&p, &t, &mut s).is_err());
    assert_eq!(s.calls, [Call::Attach, Call::Estimate]);
    assert_eq!(s.uploads, [("палитра".into(), size)]);
}
#[test]
fn invalidate_changed_destination_draft_or_original_before_first_transfer() {
    let (tmp, mut p, run) = common::setup();
    let (mut gate, mut s) = (Gate::default(), Simulator::default());
    let key = gate.review(&p, &s).unwrap().ticket.clone();
    s.terms.account.push('x');
    assert!(gate.estimate(&p, &key, &mut s).is_err());
    s.terms = Default::default();
    let key = gate.review(&p, &s).unwrap().ticket.clone();
    let mut st = p.studio().unwrap();
    st.book.drafts[0].params.count = 2;
    p.save_book(st.revision, &st.book).unwrap();
    assert!(gate.estimate(&p, &key, &mut s).is_err());
    let key = gate.review(&p, &s).unwrap().ticket.clone();
    let path = tmp
        .path()
        .join("city/objects")
        .join(&p.run(&run).unwrap().snapshot.draft.refs[0].version);
    std::fs::write(path, b"replaced").unwrap();
    assert!(gate.estimate(&p, &key, &mut s).is_err());
    assert!(s.calls.is_empty())
}

#[test]
fn changed_model_cannot_use_an_old_transfer_ticket() {
    let (_tmp, mut p, _) = common::setup();
    let (mut g, mut s) = (Gate::default(), Simulator::default());
    let ticket = g.review(&p, &s).unwrap().ticket.clone();
    let mut state = p.studio().unwrap();
    state.book.drafts[0].model = "auto".into();
    p.save_book(state.revision, &state.book).unwrap();
    assert!(g.estimate(&p, &ticket, &mut s).is_err());
    assert!(s.calls.is_empty());
}
