use imagegrid_creative::Reference;
use imagegrid_storage::project::*;
fn reference(p: &Project, id: &str) -> Reference {
    let asset = p.asset(id).unwrap();
    Reference {
        project: asset.project,
        item: id.into(),
        role: "палитра".into(),
        version: asset.version,
        note: "private".into(),
        attach: true,
    }
}
#[test]
fn freeze_run_then_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p");
    let mut p = Project::create(&dir, "city", "City").unwrap();
    let ids = p
        .import(
            "seed",
            &[
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/import"),
            ],
        )
        .unwrap()
        .added;
    let mut book = p.studio().unwrap().book;
    book.working
        .fields
        .insert("task".into(), Some("Порт".into()));
    p.save_book(1, &book).unwrap();
    p.publish_brief(2, None).unwrap();
    book.drafts[0].brief = Some(1);
    book.drafts[0].refs = ids.iter().map(|id| reference(&p, id)).collect();
    let mut bad = book.clone();
    bad.drafts[0].refs[0].project = "wrong".into();
    assert!(p.save_book(3, &bad).is_err());
    p.save_book(3, &book).unwrap();
    let old = p.prepare_run().unwrap();
    let key = uuid::Uuid::new_v4().to_string();
    p.reserve_demo(4, &key, &old.fingerprint()).unwrap();
    let frozen = serde_json::to_vec(&old).unwrap();
    book.drafts[0].refs.reverse();
    p.save_book(5, &book).unwrap();
    assert_ne!(old.fingerprint(), p.prepare_run().unwrap().fingerprint());
    book.drafts[0].keep = "new decision".into();
    book.working.fields.clear();
    book.drafts[0].model = "unavailable".into();
    p.save_book(6, &book).unwrap();
    assert!(p.prepare_run().is_err());
    drop(p);
    let p = Project::open(&dir, Access::ReadOnly).unwrap();
    let run = p.run(&key).unwrap();
    assert_eq!(serde_json::to_vec(&run.snapshot).unwrap(), frozen);
    assert_eq!(run.slots.len(), 4);
    assert_eq!(run.snapshot.request.params.seed, None);
    std::fs::rename(dir.join("objects"), dir.join("hidden")).unwrap();
    assert!(p.attachment(&old.draft.refs[0]).is_err());
    assert!(!p.lineage(&ids[0], 1, 2).unwrap().nodes[0].available);
}

#[test]
fn lineage_dag_rejects_back_edges_and_foreign_versions() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p");
    let mut p = Project::create(&dir, "city", "City").unwrap();
    let ids = p
        .import(
            "seed",
            &[
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/import"),
            ],
        )
        .unwrap()
        .added;
    let mut book = p.studio().unwrap().book;
    book.working
        .fields
        .insert("task".into(), Some("City".into()));
    p.save_book(1, &book).unwrap();
    p.publish_brief(2, None).unwrap();
    let first = reference(&p, &ids[0]);
    let second = reference(&p, &ids[1]);
    book.drafts[0].brief = Some(1);
    book.drafts[0].refs.push(first.clone());
    p.save_book(3, &book).unwrap();
    let key = uuid::Uuid::new_v4().to_string();
    p.reserve_demo(4, &key, &p.prepare_run().unwrap().fingerprint())
        .unwrap();
    let db = rusqlite::Connection::open(dir.join(DATABASE)).unwrap();
    assert!(
        db.execute("UPDATE slots SET item=?1 WHERE number=1", [&ids[0]])
            .is_err()
    );
    assert!(
        db.execute(
            "INSERT INTO run_refs VALUES(?1,1,?2,'test',?3)",
            rusqlite::params![key, second.item, first.version]
        )
        .is_err()
    );
    assert!(
        db.execute("UPDATE run_refs SET item=?1", [second.item])
            .is_err()
    );
    assert_eq!(p.run(&key).unwrap().snapshot.draft.refs, vec![first]);
}
