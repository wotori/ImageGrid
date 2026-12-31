use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
fn run(dir: &Path, cmd: &str, success: bool) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_imagegrid-next"))
        .current_dir(dir)
        .arg("--json")
        .args(cmd.split_whitespace())
        .output()
        .unwrap();
    assert_eq!(
        out.status.success(),
        success,
        "{cmd} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(if success { &out.stdout } else { &out.stderr }).unwrap()
}
fn setup() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    fs::write(
        d.join("demo.json"),
        include_bytes!("../../../tests/fixtures/transcript/demo.json"),
    )
    .unwrap();
    for cmd in [
        "project create p city City",
        "import p clips demo.json",
        "selection create p teaser",
        "move p teaser final 09 02 06",
    ] {
        run(d, cmd, true);
    }
    tmp
}
#[test]
fn public_bundle_contains_only_selected_clips_in_sequence_order() {
    let tmp = setup();
    let d = tmp.path();
    let m = run(d, "export p teaser final out", true);
    let rows = m["items"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows.iter().map(|r| &r["id"]).collect::<Vec<_>>(),
        ["02", "06", "09"]
    );
    assert_eq!(rows[1]["position"], 6);
    assert_eq!(rows[1]["startMs"], 26000);
    assert_eq!(rows[1]["endMs"], 32000);
    assert_eq!(fs::read_dir(d.join("out")).unwrap().count(), 1);
    let raw = fs::read_to_string(d.join("out/manifest.json")).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), m);
    assert!(!raw.contains("Первую камеру") && !raw.contains("зарплаты"));
    assert!(!raw.contains("demo.json") && !raw.contains("teaser"));
    run(d, "export p teaser final out", false);
    assert_eq!(
        fs::read_to_string(d.join("out/manifest.json")).unwrap(),
        raw
    );
}

#[test]
fn portable_has_a_fresh_identity_and_preserves_history_without_the_source() {
    let tmp = setup();
    let d = tmp.path();
    fs::write(d.join("p/private.txt"), "do not copy").unwrap();
    let m = run(d, "portable p copy", true);
    assert_eq!(m["origin"], "city");
    assert_ne!(m["id"], "city");
    assert!(!d.join("copy/private.txt").exists());
    fs::rename(d.join("p"), d.join("offline")).unwrap();
    fs::rename(d.join("demo.json"), d.join("offline.json")).unwrap();
    assert_eq!(run(d, "project info copy", true)["id"], m["id"]);
    assert_eq!(run(d, "verify copy", true)["verified"], 1);
    assert_eq!(
        run(d, "show copy teaser", true)["ribbons"]["final"],
        json!(["02", "06", "09"])
    );
    run(d, "undo copy teaser", true);
    assert_eq!(
        run(d, "show copy teaser", true)["ribbons"]["final"],
        json!([])
    );
    run(d, "redo copy teaser", true);
    assert_eq!(
        run(d, "show copy teaser", true)["ribbons"]["final"],
        json!(["02", "06", "09"])
    );
}

#[test]
fn no_success_or_partial_output_when_original_missing_or_destination_unsafe() {
    let tmp = setup();
    let d = tmp.path();
    run(d, "portable p p/nested", false);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(d.join("p"), d.join("link")).unwrap();
        run(d, "portable p link", false);
        run(d, "export p teaser final link/out", false);
    }
    fs::rename(d.join("p/objects"), d.join("unmounted")).unwrap();
    run(d, "portable p copy", false);
    run(d, "export p teaser final out", false);
    for f in ["copy", "out", "p/nested", "p/out"] {
        assert!(!d.join(f).exists());
    }
}
// Synthetic PNGs include a private text chunk.
const LEFT: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 15, 116, 69, 88, 116, 67, 111, 109, 109, 101, 110, 116, 0,
    112, 114, 105, 118, 97, 116, 101, 64, 236, 71, 103, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99,
    248, 207, 37, 2, 0, 3, 41, 1, 30, 25, 255, 144, 111, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
    130,
];
const RIGHT: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 15, 116, 69, 88, 116, 67, 111, 109, 109, 101, 110, 116, 0,
    112, 114, 105, 118, 97, 116, 101, 64, 236, 71, 103, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99,
    16, 225, 18, 1, 0, 0, 104, 0, 51, 160, 148, 15, 167, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
    130,
];
#[test]
fn same_name_images_are_distinct_and_metadata_is_opt_in() {
    let tmp = setup();
    let d = tmp.path();
    for (name, data) in [("a", LEFT), ("b", RIGHT)] {
        let dir = d.join(name);
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("Кадр % #.png"), data).unwrap();
    }
    let ids = run(d, "import p batch a b", true);
    let id = |i: usize| ids["added"][i].as_str().unwrap();
    run(
        d,
        &format!("move p teaser candidates {} {}", id(1), id(0)),
        true,
    );
    let m = run(d, "export p teaser candidates out", true);
    let rows = m["items"].as_array().unwrap();
    assert_ne!(rows[0]["file"], rows[1]["file"]);
    assert_ne!(rows[0]["sha256"], rows[1]["sha256"]);
    for r in rows {
        let data = fs::read(d.join("out").join(r["file"].as_str().unwrap())).unwrap();
        assert!(!data.windows(7).any(|s| s == b"private"));
    }
    let original = run(d, "export p teaser candidates original --originals", true);
    assert_eq!(
        fs::read(
            d.join("original")
                .join(original["items"][0]["file"].as_str().unwrap())
        )
        .unwrap(),
        LEFT
    );
}

#[test]
fn export_preview_pins_revision_and_cancellation_removes_staged_photos() {
    use imagegrid_storage::{
        export::{Format, Guard, Step},
        project::{Access, Error, Project},
    };
    let tmp = setup();
    let d = tmp.path();
    fs::write(d.join("a.png"), LEFT).unwrap();
    fs::write(d.join("b.png"), RIGHT).unwrap();
    let ids = run(d, "import p photos a.png b.png", true);
    let ids: Vec<_> = ids["added"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_str().unwrap())
        .collect();
    run(
        d,
        &format!("move p teaser final {} {}", ids[0], ids[1]),
        true,
    );
    let json = run(d, "export p teaser final list --list", true);
    assert_eq!(json["items"].as_array().unwrap().len(), 5);
    assert_eq!(fs::read_dir(d.join("list")).unwrap().count(), 1);
    assert!(json["items"][3].get("file").is_none());
    run(d, "export p teaser final invalid --list --originals", false);
    let p = Project::open(&d.join("p"), Access::ReadOnly).unwrap();
    let preview = p.export_preview(Some("teaser"), &Guard::default()).unwrap();
    assert_eq!((preview.count, preview.photos, preview.missing), (5, 2, 0));
    assert_eq!(p.export_preview(None, &Guard::default()).unwrap().count, 14);
    let guard = Guard {
        revision: Some(p.metadata().unwrap().revision),
        proceed: &|_| {
            !fs::read_dir(d).unwrap().flatten().any(|e| {
                e.file_name().to_string_lossy().starts_with(".ig-export-")
                    && e.path().join("payload/frame-000013.png").exists()
            })
        },
    };
    let dest = d.join("cancelled");
    assert!(
        matches!(p.deliver("teaser","final",&dest,Format::Png,false,&guard),Err(Error::Io(e)) if e.kind()==std::io::ErrorKind::Interrupted)
    );
    assert!(!dest.exists());
    assert!(
        !fs::read_dir(d)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".ig-export-"))
    );
    let before_publish = Guard {
        revision: None,
        proceed: &|step| step != Step::Publish,
    };
    assert!(
        matches!(p.portable_checked(&dest,&before_publish),Err(Error::Io(e)) if e.kind()==std::io::ErrorKind::Interrupted)
    );
    assert!(!dest.exists());
    run(d, "move p teaser material 06", true);
    assert!(matches!(
        p.deliver("teaser", "final", &dest, Format::List, false, &guard),
        Err(Error::Conflict { .. })
    ));
    assert!(!dest.exists());
    fs::rename(d.join("p/objects"), d.join("offline")).unwrap();
    assert_eq!(
        p.export_preview(Some("teaser"), &Guard::default())
            .unwrap()
            .missing,
        3
    );
}
