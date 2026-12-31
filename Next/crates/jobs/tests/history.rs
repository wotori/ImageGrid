mod common;
use imagegrid_jobs::process;
use imagegrid_providers::mock::MockProvider;
use imagegrid_storage::project::*;
use std::fs;

#[test]
fn validate_history_and_never_follow_manifest_paths() {
    let (tmp, mut p, id) = common::setup();
    process(&mut p, &mut MockProvider::default(), &id, 1).unwrap();
    let item = p.items().unwrap().pop().unwrap().id;
    let archive = tmp.path().join("archive");
    let dest = tmp.path().join("restored");
    let marker = tmp.path().join("marker");
    fs::write(&marker, b"outside").unwrap();
    let manifest = p
        .history_checked(&archive, &item, &Default::default())
        .unwrap();
    assert!(Project::open(&archive, Access::ReadWrite).is_err());
    let file = archive.join("manifest.json");
    for bad in ["../marker", marker.to_str().unwrap()] {
        let mut m = manifest.clone();
        m["objects"][0]["file"] = bad.into();
        fs::write(&file, m.to_string()).unwrap();
        assert!(Project::restore_history(&archive, &dest).is_err());
        assert!(!dest.exists());
    }
    fs::write(&file, manifest.to_string()).unwrap();
    let path = manifest["objects"][0]["file"].as_str().unwrap();
    for name in [path, "catalog.ig", "history.json", "history.txt"] {
        let f = archive.join(name);
        let old = fs::read(&f).unwrap();
        fs::write(&f, b"broken").unwrap();
        assert!(Project::restore_history(&archive, &dest).is_err());
        assert!(!dest.exists());
        fs::write(&f, old).unwrap();
        #[cfg(unix)]
        {
            let backup = tmp.path().join("original");
            fs::rename(&f, &backup).unwrap();
            std::os::unix::fs::symlink(&backup, &f).unwrap();
            assert!(Project::restore_history(&archive, &dest).is_err());
            assert!(!dest.exists());
            fs::rename(&backup, &f).unwrap();
        }
    }
    Project::restore_history(&archive, &dest).unwrap();
    let restored = Project::open(&dest, Access::ReadWrite).unwrap();
    assert_ne!(p.metadata().unwrap().id, restored.metadata().unwrap().id);
    assert_eq!(
        p.run(&id).unwrap().snapshot,
        restored.run(&id).unwrap().snapshot
    );
    assert_eq!(
        restored.prepare_run().unwrap().draft.refs[0].project,
        restored.metadata().unwrap().id
    );
    let next = tmp.path().join("second");
    restored
        .history_checked(&next, &item, &Default::default())
        .unwrap();
    assert!(Project::restore_history(&next, &dest).is_err());
    assert_eq!(fs::read(&marker).unwrap(), b"outside");
}

#[test]
fn reject_pasted_credentials_before_publishing_a_private_copy() {
    let (tmp, mut p, _) = common::setup();
    let mut studio = p.studio().unwrap();
    let dest = tmp.path().join("archive");
    for sensitive in [
        "Bearer dummy",
        "https://example.invalid/?X-Amz-Signature=demo",
        "file:///tmp/marker",
    ] {
        studio.book.drafts[0].keep = sensitive.into();
        studio.revision = p.save_book(studio.revision, &studio.book).unwrap();
        assert!(
            p.history_checked(&dest, &p.items().unwrap()[0].id, &Default::default())
                .is_err()
        );
        assert!(!dest.exists());
    }
}
