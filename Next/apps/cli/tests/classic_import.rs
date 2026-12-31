use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/classic31/Trip.ImageGrid backup")
}
fn run(args: &[&str], ok: bool) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_imagegrid-next"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(
        out.status.success(),
        ok,
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    if ok {
        serde_json::from_slice(&out.stdout).unwrap()
    } else {
        Value::Null
    }
}
const DATE: &str = "20261231080000102";
#[test]
fn import_then_reopen_preserves_layout_and_independent_collections() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("new");
    let dst = dir.to_str().unwrap();
    let root = root();
    let shoot = root.to_str().unwrap();
    let preview = run(&["classic", "preview", shoot, DATE], true);
    let imported = run(&["classic", "import", shoot, DATE, dst], true);
    assert_eq!(imported["preview"], preview);
    let source = run(&["classic", "source", dst], true);
    let ids = &source["ids"];
    let key = |v: &str| ids[v].as_str().unwrap();
    let expected: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/classic31/expected.json"
    ))
    .unwrap();
    for sel in ["main", "p1", "p2"] {
        let mut v = source["source"]["views"][sel].clone();
        if sel != "main" {
            v.as_object_mut().unwrap().remove("groups");
        }
        assert_eq!(v, expected[DATE]["views"][sel]);
        let active = source["selections"][sel].as_str().unwrap();
        let show = run(&["show", dst, active], true);
        assert_eq!(show["focus"], key(v["current"].as_str().unwrap()));
    }
    assert_eq!(source["source"]["images"]["B"]["orientation"], 90);
    let show = run(&["show", dst, "main"], true);
    assert_eq!(show["annotations"][key("B")]["tags"], json!(["blue"]));
    assert_eq!(show["annotations"][key("D")]["tags"], json!(["marked"]));
    assert_eq!(show["annotations"][key("E")]["bookmarked"], true);
    let coll = run(&["show", dst, "classic-p1"], true);
    assert_eq!(coll["ribbons"]["material"], json!([key("D"), key("C")]));
    run(&["move", dst, "classic-p1", "final", key("C")], true);
    assert_eq!(
        run(&["show", dst, "main"], true)["ribbons"],
        show["ribbons"]
    );
    let copy = tmp.path().join("other");
    let second = run(
        &["classic", "import", shoot, DATE, copy.to_str().unwrap()],
        true,
    );
    assert_ne!(ids["A"], second["ids"]["A"]);
    assert_eq!(run(&["verify", dst], true)["verified"], 5);
}
#[test]
fn no_write_inside_shoot_and_no_implicit_repair() {
    let tmp = tempfile::tempdir().unwrap();
    let shoot = tmp.path().join("shoot");
    let index = shoot.join(".ImageGrid");
    fs::create_dir_all(&index).unwrap();
    fs::write(index.join("data.json"),r#"{"version":"3.1","order":["A"],"current":"A","base":"r","ribbon_order":["r"],"ribbons":{"r":["A"]}}"#).unwrap();
    let marker = tmp.path().join("marker");
    fs::copy(root().join("A.png"), &marker).unwrap();
    let file = index.join("images.json");
    fs::write(&file, r#"{"A":{"path":"../marker"}}"#).unwrap();
    let source = shoot.to_str().unwrap();
    let dest = tmp.path().join("new");
    let to = dest.to_str().unwrap();
    let import = |dst: &Path, ok| {
        run(
            &["classic", "import", source, "root", dst.to_str().unwrap()],
            ok,
        )
    };
    import(&shoot, false);
    import(&shoot.join("inner"), false);
    #[cfg(unix)]
    {
        let link = tmp.path().join("alias");
        std::os::unix::fs::symlink(&shoot, &link).unwrap();
        import(&link.join(".ImageGrid/new"), false);
    }
    let report = import(&dest, true);
    assert_eq!(report["preview"]["missing"], json!(["A"]));
    assert_eq!(run(&["verify", to], true)["verified"], 0);
    assert!(!dest.join("objects").exists());
    assert_eq!(fs::read_dir(&index).unwrap().count(), 2);
    assert_eq!(fs::read_dir(&shoot).unwrap().count(), 1);
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        r#"{"A":{"path":"../marker"}}"#
    );
}
