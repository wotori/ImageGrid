use imagegrid_creative::Notebook;
use imagegrid_storage::project::{Access, Error, Project};
#[test]
fn two_editors_reopen_and_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("p");
    let mut first = Project::create(&path, "p", "Test").unwrap();
    let mut second = Project::open(&path, Access::ReadWrite).unwrap();
    let mut book = Notebook::default();
    book.working
        .fields
        .insert("task".into(), Some("Афиша".into()));
    book.drafts[0].keep = "оставить свет".into();
    first.save_book(0, &book).unwrap();
    assert!(matches!(
        second.save_book(0, &book),
        Err(Error::Conflict { .. })
    ));
    first.publish_brief(1, None).unwrap();
    book.drafts[0].brief = Some(1);
    book.working
        .fields
        .insert("task".into(), Some("Ночная афиша".into()));
    first.save_book(2, &book).unwrap();
    first.publish_brief(3, None).unwrap();
    first.publish_brief(4, Some(1)).unwrap();
    drop(first);
    let state = Project::open(&path, Access::ReadOnly)
        .unwrap()
        .studio()
        .unwrap();
    assert_eq!(state.briefs.len(), 3);
    assert_eq!(state.briefs[2].parent, Some(2));
    assert_eq!(state.briefs[2].restored_from, Some(1));
    assert_eq!(state.brief(1).unwrap(), state.brief(3).unwrap());
    assert_ne!(state.brief(2).unwrap(), state.brief(3).unwrap());
    assert_eq!(state.brief(1).unwrap().fields.len(), 1);
    assert_eq!(state.book.current().unwrap().brief, Some(1));
    assert_eq!(state.book.current().unwrap().keep, "оставить свет");
}
#[test]
fn unlocking_requires_a_separate_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("p");
    let mut p = Project::create(&path, "p", "t").unwrap();
    let mut book = Notebook::default();
    book.working.pins.insert("palette".into());
    book.drafts[0].pins.insert("light".into());
    p.save_book(0, &book).unwrap();
    let mut next = book.clone();
    next.drafts[0].pins.clear();
    next.drafts[0].blocks.insert("light".into(), None);
    assert!(p.save_book(1, &next).is_err());
    book.drafts[0].pins.clear();
    p.save_book(1, &book).unwrap();
    p.save_book(2, &next).unwrap();
    next.working
        .fields
        .insert("palette".into(), Some("".into()));
    assert!(p.save_book(3, &next).is_err());
}

#[test]
fn restoring_an_earlier_brief_cannot_unlock_a_pinned_field() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(&tmp.path().join("p"), "p", "t").unwrap();
    let mut book = Notebook::default();
    book.working
        .fields
        .insert("palette".into(), Some("blue".into()));
    p.save_book(0, &book).unwrap();
    p.publish_brief(1, None).unwrap();
    book.working
        .fields
        .insert("palette".into(), Some("red".into()));
    book.working.pins.insert("palette".into());
    book.drafts[0].brief = Some(1);
    book.drafts[0].pins.insert("brief".into());
    p.save_book(2, &book).unwrap();
    assert!(p.publish_brief(3, Some(1)).is_err());
    let mut bypass = book.clone();
    bypass.drafts[0].exclude.insert("palette".into());
    assert!(p.save_book(3, &bypass).is_err());
    assert_eq!(p.studio().unwrap().book, book);
    book.working.pins.clear();
    p.save_book(3, &book).unwrap();
    p.publish_brief(4, Some(1)).unwrap();
}
