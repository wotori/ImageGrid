use imagegrid_compat::classic31::Index;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/classic31/Trip.ImageGrid backup")
}
fn temp() -> tempfile::TempDir {
    fn copy(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).unwrap();
        for f in fs::read_dir(src).unwrap() {
            let f = f.unwrap();
            let path = dst.join(f.file_name());
            if f.path().is_dir() {
                copy(&f.path(), &path)
            } else {
                fs::copy(f.path(), path).unwrap();
            }
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    copy(&fixture(), tmp.path());
    tmp
}
const END: &str = "20261231080000102";
#[test]
fn matches_pinned_reader_on_both_paths() {
    let expected: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/classic31/expected.json"
    ))
    .unwrap();
    for dir in [fixture(), fixture().join(".ImageGrid")] {
        let index = Index::open(&dir).unwrap();
        assert_eq!(index.revisions().unwrap().len(), 3);
        for (at, want) in expected.as_object().unwrap() {
            let snapshot = index.read(at).unwrap();
            assert!(snapshot.missing.is_empty());
            for (id, v) in &snapshot.views {
                let mut actual = json!(v);
                if v.groups.is_empty() {
                    actual.as_object_mut().unwrap().remove("groups");
                }
                assert_eq!(actual, want["views"][id]);
            }
            let tags = &snapshot.tags["main"];
            assert_eq!(json!(tags["blue"]), want["tags"]["blue"]);
            assert_eq!(json!(tags["marked"]), want["marked"]);
            assert_eq!(json!(tags["bookmark"]), want["bookmarks"]);
            for (k, image) in snapshot.images {
                assert_eq!(json!(image.orientation), want["images"][k]["orientation"]);
            }
        }
    }
}
#[test]
fn interrupted_save_and_invalid_delta_keep_older_revisions() {
    let tmp = temp();
    let dir = tmp.path().join(".ImageGrid");
    let index = Index::open(&dir).unwrap();
    let marker = dir.join(format!(".saving-{END}"));
    fs::create_dir(dir.join(".saving-20261231080000100")).unwrap();
    index.read(END).unwrap();
    fs::create_dir(&marker).unwrap();
    assert!(index.read(END).unwrap_err().contains("Unfinished"));
    fs::remove_dir(marker).unwrap();
    let delta = dir.join(format!("{END}-data-diff.json"));
    for (input, cause) in [
        ("{", "Invalid JSON"),
        ("[]", "Expected object"),
        ("{\"version\":\"9\"}", "Unsupported"),
    ] {
        fs::write(&delta, input).unwrap();
        assert!(index.read(END).unwrap_err().contains(cause));
    }
    fs::write(&delta, "{}").unwrap();
    fs::write(dir.join(format!("{END}-other-diff.json")), "{}").unwrap();
    assert!(index.read(END).unwrap_err().contains("Missing base"));
    assert_eq!(
        index.read("20261231080000101").unwrap().views["main"]
            .current
            .as_deref(),
        Some("D")
    );
}
#[test]
fn never_follows_external_paths() {
    let tmp = temp();
    let target = tmp
        .path()
        .join(".ImageGrid")
        .join(format!("{END}-images-diff.json"));
    let marker = fixture().join("A.png");
    let mut files = vec![
        marker.to_string_lossy().to_string(),
        format!("../{}", marker.display()),
        "C:\\outside.png".into(),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&marker, tmp.path().join("link")).unwrap();
        files.push("link".into());
    }
    for path in files {
        fs::write(&target, json!({"B":{"id":"B","path":path}}).to_string()).unwrap();
        let idx = Index::open(tmp.path()).unwrap();
        let s = idx.read(END).unwrap();
        assert_eq!(s.missing, ["B"]);
        assert!(idx.original(&s.images["B"]).is_err());
    }
}

#[test]
fn malformed_bookmarks_are_recoverable_without_panicking() {
    let tmp = temp();
    let dir = tmp.path().join(".ImageGrid");
    let index = Index::open(&dir).unwrap();
    for bad in ["[]", "null", "{}", "[false]"] {
        fs::write(dir.join(format!("{END}-bookmarked.json")), bad).unwrap();
        assert!(index.read(END).is_err());
        assert_eq!(
            index.read("20261231080000101").unwrap().tags["main"]["bookmark"],
            ["E"]
        );
    }
}
