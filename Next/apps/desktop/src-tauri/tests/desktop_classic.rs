use imagegrid_desktop::classic::Classic;
use std::{fs, path::Path};

fn copy(dir: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &path)
        } else {
            fs::copy(entry.path(), path).unwrap();
        }
    }
}
const DATE: &str = "20261231080000102";
fn ticket(c: &Classic, path: &Path) -> (String, String) {
    let k = c.pick(path).unwrap()["key"].as_str().unwrap().to_string();
    let t = c.preview(&k, DATE).unwrap()["ticket"]
        .as_str()
        .unwrap()
        .to_string();
    (k, t)
}
#[test]
fn bind_to_snapshot_and_destination_outside_classic() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let root = dir.join("shoot");
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/fixtures/classic31/Trip.ImageGrid backup"),
        &root,
    );
    let c = Classic::default();
    let dest = dir.join("new");
    let index = root.join(".ImageGrid");
    let (k, t) = ticket(&c, &root);
    c.cancel(&k);
    assert!(c.commit(&k, &t, &dest).is_err());
    let (k, t) = ticket(&c, &index);
    assert!(c.commit(&k, &t, &root.join("bad")).is_err());
    assert!(!root.join("bad").exists());
    #[cfg(unix)]
    {
        let alias = dir.join("alias");
        std::os::unix::fs::symlink(&root, &alias).unwrap();
        let (k, t) = ticket(&c, &root);
        assert!(c.commit(&k, &t, &alias.join(".ImageGrid/bad")).is_err());
        assert!(!index.join("bad").exists());
    }
    let (k, t) = ticket(&c, &root);
    fs::write(
        index.join(format!("{DATE}-data-diff.json")),
        br#"{"current":"D"}"#,
    )
    .unwrap();
    assert!(c.commit(&k, &t, &dest).unwrap_err().contains("устарел"));
    assert!(!dest.exists());
    let (k, t) = ticket(&c, &root);
    let moved = dir.join("other");
    fs::rename(&root, &moved).unwrap();
    assert!(c.commit(&k, &t, &moved.join("new")).is_err());
    assert!(!moved.join("new").exists());
    let (k, t) = ticket(&c, &moved);
    c.commit(&k, &t, &dest).unwrap();
    assert!(c.commit(&k, &t, &dir.join("again")).is_err());
}
