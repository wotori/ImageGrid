use imagegrid_storage::project::DATABASE;
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn cli(cwd: &Path, words: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_imagegrid-next"))
        .current_dir(cwd)
        .args(words.split_whitespace())
        .output()
        .unwrap()
}
fn run(cwd: &Path, words: &str) -> Value {
    let out = cli(cwd, words);
    assert!(
        out.status.success(),
        "{words}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stderr.is_empty());
    serde_json::from_slice(&out.stdout).unwrap()
}
fn error(cwd: &Path, words: &str, code: i32) -> Value {
    let out = cli(cwd, words);
    assert_eq!(out.status.code(), Some(code), "{words}");
    assert!(out.stdout.is_empty());
    serde_json::from_slice(&out.stderr).unwrap()
}
fn setup() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    assert!(cli(d, "--help").status.success());
    error(d, "--json project info new", 1);
    assert_eq!(fs::read_dir(d).unwrap().count(), 0);
    fs::write(
        d.join("demo.json"),
        include_bytes!("../../../tests/fixtures/transcript/demo.json"),
    )
    .unwrap();
    assert_eq!(run(d, "--json project create p city Город")["revision"], 0);
    assert_eq!(
        run(d, "import p first demo.json")["added"]
            .as_array()
            .unwrap()
            .len(),
        12
    );
    assert_eq!(run(d, "selection create p teaser Тизер")["revision"], 2);
    assert_eq!(run(d, "selection create p film Фильм")["revision"], 3);
    dir
}

#[test]
fn separate_processes_reproduce_the_interview_and_recover_after_restart() {
    let dir = setup();
    let d = dir.path();
    let items = run(d, "items p");
    assert_eq!(items["items"][5]["start_ms"], 26000);
    assert_eq!(items["items"][5]["end_ms"], 32000);
    run(d, "move p teaser final 02 09");
    run(d, "move p teaser candidates 06");
    run(d, "focus p teaser 06");
    let edit = "--id promote --revision 5 move p teaser final 06";
    let moved = run(d, edit);
    assert_eq!(moved["receipt"]["revision"], 6);
    assert_eq!(moved["receipt"]["affected"], json!(["06"]));
    let nearby = run(d, "neighbors p teaser 06");
    assert_eq!(nearby["source"], json!(["05", "07"]));
    assert_eq!(nearby["ribbon"], json!(["02", "09"]));
    assert_eq!(
        run(d, "show p teaser")["ribbons"]["final"],
        json!(["02", "06", "09"])
    );
    run(d, "focus p film");
    assert_eq!(run(d, "selection list p")["selections"][0]["active"], true);
    assert_eq!(run(d, "show p film")["ribbons"]["material"][5], "06");
    assert_eq!(
        run(d, "undo p teaser")["receipt"]["affected"],
        json!(["06"])
    );
    assert_eq!(run(d, edit)["replayed"], true);
    let undone = run(d, "show p teaser");
    assert_eq!(undone["ribbons"]["candidates"], json!(["06"]));
    assert_eq!(undone["ribbons"]["final"], json!(["02", "09"]));
    assert_eq!(undone["focus"], "06");
    assert_eq!(
        run(d, "redo p teaser")["receipt"]["affected"],
        json!(["06"])
    );
    assert_eq!(
        run(d, "show p teaser")["ribbons"]["final"],
        json!(["02", "06", "09"])
    );
    assert_eq!(run(d, "verify p"), json!({"verified":1,"unreferenced":[]}));
}

#[test]
fn rejected_edits_and_reads_do_not_change_a_single_database_byte() {
    let dir = setup();
    let d = dir.path();
    let db = d.join("p").join(DATABASE);
    let before = fs::read(&db).unwrap();
    error(d, "move p teaser final 06 absent", 4);
    error(d, "move p teaser absent 06", 4);
    error(d, "focus p teaser absent", 4);
    error(d, "neighbors p teaser absent", 4);
    error(d, "show p missing", 4);
    error(d, "undo p unknown", 4);
    error(d, "--id stale --revision 0 move p teaser final 06", 3);
    error(d, "--id stale --revision 3 import p other demo.json", 2);
    assert_eq!(
        run(d, "neighbors p teaser 01")["source"],
        json!([null, "02"])
    );
    for cmd in [
        "show p teaser",
        "items p",
        "verify p",
        "selection list p",
        "--json project info p",
    ] {
        run(d, cmd);
    }
    assert_eq!(before, fs::read(&db).unwrap());
    assert_eq!(fs::read_dir(d.join("p")).unwrap().count(), 2);
}

#[test]
fn parse_and_integrity_failures_are_distinct_from_syntax_errors() {
    let dir = setup();
    let d = dir.path();
    fs::write(d.join("bad.json"), "{").unwrap();
    assert_eq!(
        error(d, "import p other bad.json", 5)["issues"][0]["file"],
        "bad.json"
    );
    error(d, "import p other", 2);
    let path = fs::read_dir(d.join("p/objects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(path, "corrupt").unwrap();
    assert_eq!(error(d, "verify p", 1)["error"], "damaged_original");
    error(d, "import p first demo.json", 1);
}

#[test]
fn concurrent_edits_at_one_revision_cannot_both_win() {
    let dir = setup();
    let d = dir.path();
    let mut codes = std::thread::scope(|scope| {
        let first = scope.spawn(|| cli(d, "--id one --revision 3 move p teaser final 06"));
        let second = scope.spawn(|| cli(d, "--id two --revision 3 move p teaser candidates 06"));
        [first, second].map(|h| h.join().unwrap().status.code().unwrap())
    });
    codes.sort();
    assert_eq!(codes, [0, 3]);
    assert_eq!(
        run(d, "undo p teaser")["receipt"]["affected"],
        json!(["06"])
    );
    assert_eq!(run(d, "undo p teaser")["receipt"]["affected"], json!([]));
}

#[test]
fn annotations_presentation_and_private_copy_have_independent_history() {
    let tmp = setup();
    let d = tmp.path();
    run(d, "move p teaser final 02 06 09");
    run(d, "focus p teaser 06");
    error(d, "order p teaser final 02 06 06", 2);
    error(d, "order p teaser final 02 06 08", 2);
    run(d, "order p teaser final 09 02 06");
    run(
        d,
        r#"annotate p teaser 06 {"tags":["secret"],"comment":"private","reference":"draft","bookmarked":true}"#,
    );
    assert_eq!(run(d, "filter p film secret")["annotations"], json!({}));
    assert_eq!(
        run(d, "filter p teaser secret")["ribbons"]["final"],
        json!(["06"])
    );
    run(d, "undo p teaser");
    assert_eq!(run(d, "show p teaser")["annotations"], json!({}));
    run(d, "redo p teaser");
    assert_eq!(
        run(d, "show p teaser")["annotations"]["06"]["reference"],
        "draft"
    );
    run(d, "move p teaser final 01");
    assert_eq!(
        run(d, "show p teaser")["presentation"]["final"],
        json!(["09", "02", "06", "01"])
    );
    run(d, "move p teaser material 09");
    run(d, "undo p teaser");
    run(d, "undo p teaser");
    assert_eq!(
        run(d, "neighbors p teaser 06")["source"],
        json!(["05", "07"])
    );
    for (cmd, first) in [
        ("export p teaser final default", "02"),
        ("export p teaser final sorted --presentation", "09"),
    ] {
        let result = run(d, cmd);
        assert_eq!(result["items"][0]["id"], first);
        for private in ["secret", "private", "draft"] {
            assert!(!result.to_string().contains(private))
        }
    }
    run(d, "portable p copy");
    assert_eq!(run(d, "show copy teaser"), run(d, "show p teaser"));
    run(d, "redo copy teaser");
    assert_eq!(
        run(d, "show copy teaser")["presentation"]["final"],
        json!(["09", "02", "06", "01"])
    );
}
