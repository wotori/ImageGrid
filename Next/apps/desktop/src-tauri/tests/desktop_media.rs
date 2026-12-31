use imagegrid_desktop::session::Workspace;
use imagegrid_storage::project::{Access, Project};
use std::{fs, path::Path};

fn fixture() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/fixtures/import")
        .canonicalize()
        .unwrap()
}

#[test]
fn preview_cancel_import_repeat_and_restore_only_matching_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("test");
    let ws = Workspace::default();
    let key = ws.open(&path, true).unwrap().session;
    let s = ws.get(&key).unwrap();
    ws.drop_files(vec![fixture()]);
    let plan = s
        .preview(s.media.take_drop(), s.media.generation())
        .unwrap();
    assert_eq!((plan.summary.new_items, plan.summary.unsupported), (2, 1));
    assert_eq!(plan.summary.unsupported_names, ["notes.txt"]);
    assert_eq!(
        plan.summary.files,
        ["A/Один кадр % #.png", "B/Один кадр % #.png"]
    );
    let db = Project::open(&path, Access::ReadOnly).unwrap();
    assert!(db.items().unwrap().is_empty());
    s.media.cancel();
    assert!(s.import(&plan.token).is_err());
    let again = s.preview(vec![fixture()], s.media.generation()).unwrap();
    assert!(s.import("wrong").is_err());
    assert_eq!(s.import(&again.token).unwrap(), 2);
    assert!(s.import(&again.token).is_err());
    let repeat = s.preview(vec![fixture()], s.media.generation()).unwrap();
    assert_eq!((repeat.summary.new_items, repeat.summary.repeated), (0, 2));
    let items = db.items().unwrap();
    assert_ne!(items[0].source, items[1].source);
    let id = &items[0].id;
    let blob = db.item_blob(id).unwrap();
    let file = path.join("objects").join(blob.digest);
    let before = fs::read(&file).unwrap();
    let thumb = s.preview_png(id, 256).unwrap();
    assert_eq!(thumb, s.preview_png(id, 256).unwrap());
    assert_ne!(thumb, s.preview_png(&items[1].id, 256).unwrap());
    assert_eq!(before, fs::read(&file).unwrap());
    assert!(s.preview_png(id, 4096).is_err());
    fs::rename(&file, temp.path().join("detached")).unwrap();
    assert!(
        s.relink(id, &fixture().join("B/Один кадр % #.png"))
            .is_err()
    );
    assert!(!file.exists());
    assert_eq!(db.items().unwrap().len(), 2);
    s.relink(id, &fixture().join("A/Один кадр % #.png"))
        .unwrap();
    assert_eq!(before, fs::read(&file).unwrap());
    assert_eq!(db.verify_originals().unwrap(), 2);
    ws.close(&key);
    assert!(s.preview_png(id, 256).is_err());
}

#[test]
fn no_commit_on_interrupted_reads_or_cancel_between_files() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(&tmp.path().join("p"), "p", "test").unwrap();
    let input = fixture().join("A/Один кадр % #.png");
    let copy = tmp.path().join("interrupted.png");
    fs::copy(&input, &copy).unwrap();
    let plan = p
        .preview_import(std::slice::from_ref(&copy), &|| false)
        .unwrap();
    fs::write(&copy, b"partial").unwrap();
    assert!(p.commit_import("interrupted", plan, &|| false).is_err());
    assert!(p.items().unwrap().is_empty());
    let plan = p.preview_import(&[fixture()], &|| false).unwrap();
    let step = std::cell::Cell::new(0);
    let result = p.commit_import("cancel", plan, &|| {
        step.set(step.get() + 1);
        step.get() >= 3
    });
    assert!(result.is_err());
    assert!(p.items().unwrap().is_empty());
    assert_eq!(p.metadata().unwrap().revision, 0);
    assert_eq!(p.unreferenced().unwrap().len(), 1);
    p.import("cancel", &[fixture()]).unwrap();
    assert_eq!(p.verify_originals().unwrap(), 2);
    assert!(p.unreferenced().unwrap().is_empty());
}
