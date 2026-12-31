use imagegrid_providers::higgsfield::import::{Example, Reader};
use imagegrid_storage::project::{Access, Error, Project};

#[test]
fn retry_only_missing_across_restart_and_keep_links_on_portable_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("project");
    let mut p = Project::create(&path, "test", "Import").unwrap();
    p.create_selection(0, "main", "Main").unwrap();
    let mut r = Example::open().unwrap();
    r.unavailable.insert("r04".into());
    let all = ["p03", "p04", "p23"].map(String::from);
    let first = p.pull(1, &mut r, "Exhibition", "Harbor", &all).unwrap();
    assert_eq!(first.local.added.len(), 1);
    assert_eq!(first.linked, 2);
    assert_eq!(first.pending, ["p04"]);
    assert_eq!(first.local.skipped_files, 1);
    let item = &first.local.added[0];
    drop(p);
    let mut p = Project::open(&path, Access::ReadWrite).unwrap();
    let mut r = Example::open().unwrap();
    let retry = p.outstanding(&r.scope(), r.project()).unwrap();
    assert_eq!(retry, ["p04"]);
    let receipt = p.pull(2, &mut r, "Exhibition", "Harbor", &retry).unwrap();
    assert!(receipt.pending.is_empty());
    assert_eq!(receipt.local.added.len(), 1);
    assert_eq!(
        r.reads
            .iter()
            .filter(|(k, _)| *k == "download")
            .collect::<Vec<_>>(),
        [&("download", "p04".to_owned())]
    );
    assert!(
        p.provenance(&receipt.local.added[0])
            .unwrap()
            .unwrap()
            .details
            .prompt
            .is_none()
    );
    r.reads.clear();
    let replay = p.pull(3, &mut r, "Exhibition", "Harbor", &all).unwrap();
    assert_eq!(replay.existing, 2);
    assert!(replay.local.replayed);
    assert_eq!(r.reads.len(), 2);
    assert_eq!(p.metadata().unwrap().revision, 3);
    let dest = tmp.path().join("portable");
    p.portable(&dest).unwrap();
    let copy = Project::open(&dest, Access::ReadOnly).unwrap();
    assert_eq!(copy.provenance(item).unwrap().unwrap().placements.len(), 2);
    assert!(
        copy.outstanding(&r.scope(), r.project())
            .unwrap()
            .is_empty()
    );
    assert_eq!(copy.verify_originals().unwrap(), 2);
}
#[test]
fn reject_changed_placement_stale_revision_and_wrong_workspace() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(&tmp.path().join("db"), "test", "Test").unwrap();
    let mut r = Example::open().unwrap();
    let one = ["p03".into()];
    assert!(p.pull(0, &mut r, "other", "Harbor", &one).is_err());
    assert!(matches!(
        p.pull(1, &mut r, "Exhibition", "Harbor", &one),
        Err(Error::Conflict { .. })
    ));
    assert!(r.reads.is_empty());
    let first = p.pull(0, &mut r, "Exhibition", "Harbor", &one).unwrap();
    let later = p
        .pull(1, &mut r, "Exhibition", "Harbor", &["p23".into()])
        .unwrap();
    assert_eq!(later.linked, 1);
    assert!(later.local.added.is_empty());
    let raw = include_str!("../../../tests/fixtures/generation/import/pages.json");
    let mut bad = Example::parse(&raw.replacen("\"r03\"", "\"r04\"", 1)).unwrap();
    assert!(matches!(
        p.pull(2, &mut bad, "Exhibition", "Harbor", &one),
        Err(Error::CommandConflict)
    ));
    assert_eq!(
        p.provenance(&first.local.added[0])
            .unwrap()
            .unwrap()
            .placements
            .len(),
        2
    );
    assert_eq!(p.metadata().unwrap().revision, 2);
}
