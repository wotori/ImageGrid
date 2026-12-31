// Two synthetic 1x1 RGB pixels with distinct red channels.
const RED: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 207, 37, 2, 0, 3, 41,
    1, 30, 25, 255, 144, 111, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
const DARK: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 16, 225, 18, 1, 0, 0, 104,
    0, 51, 160, 148, 15, 167, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];
use imagegrid_core::{commands::*, model::*};
use imagegrid_storage::{import::Plan, project::*};
use std::{fs, io::Read, path::PathBuf};
const DEMO: &str = include_str!("../../../tests/fixtures/transcript/demo.json");

fn setup() -> (tempfile::TempDir, Project, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let p = Project::create(&tmp.path().join("project"), "p", "title").unwrap();
    let dir = tmp.path().join("in");
    fs::create_dir(&dir).unwrap();
    (tmp, p, dir)
}
fn take() -> Command {
    Command {
        project: ProjectId::new("p").unwrap(),
        selection: SelectionId::new("teaser").unwrap(),
        expected_revision: 2,
        id: CommandId::new("pick").unwrap(),
        operation: Operation::Move {
            items: vec![ItemId::new("06").unwrap()],
            target: RibbonId::new("final").unwrap(),
        },
    }
}

#[test]
fn same_interview_retry_and_later_import_preserve_decisions_and_history() {
    let (tmp, mut p, dir) = setup();
    fs::write(dir.join("demo.json"), DEMO).unwrap();
    p.create_selection(0, "teaser", "Teaser").unwrap();
    let first = p.import("one", std::slice::from_ref(&dir)).unwrap();
    assert_eq!(first.added.len(), 12);
    assert_eq!(first.added[5], "06");
    let items = p.items().unwrap();
    assert!(
        items
            .iter()
            .all(|i| i.source == items[0].source && i.label == "interview-01")
    );
    for (card, src) in items.iter().zip(
        serde_json::from_str::<serde_json::Value>(DEMO).unwrap()["items"]
            .as_array()
            .unwrap(),
    ) {
        assert_eq!(card.start_ms, src["startMs"].as_i64());
        assert_eq!(card.end_ms, src["endMs"].as_i64());
        assert_eq!(card.text.as_deref(), src["text"].as_str());
    }
    p.execute(take()).unwrap();
    assert!(
        p.import("one", std::slice::from_ref(&dir))
            .unwrap()
            .replayed
    );
    let repeat = p.import("two", std::slice::from_ref(&dir)).unwrap();
    assert!(repeat.added.is_empty());
    assert_eq!((repeat.skipped_files, repeat.revision), (1, 3));
    fs::write(dir.join("other.json"), DEMO).unwrap();
    assert!(matches!(
        p.import("one", std::slice::from_ref(&dir)),
        Err(Error::CommandConflict)
    ));
    assert_eq!(p.items().unwrap().len(), 12);
    let more = p.import("more", &[dir]).unwrap();
    assert_eq!(more.added.len(), 12);
    assert_ne!(more.added[5], "06");
    drop(p);
    let mut p = Project::open(&tmp.path().join("project"), Access::ReadWrite).unwrap();
    let s = p.snapshot("teaser").unwrap().selection;
    assert_eq!(s.sequence().order().len(), 24);
    assert_eq!(
        s.placement(&ItemId::new("06").unwrap()).unwrap().as_str(),
        "final"
    );
    p.execute(Command {
        id: CommandId::new("undo").unwrap(),
        expected_revision: 4,
        operation: Operation::Undo,
        ..take()
    })
    .unwrap();
    assert_eq!(
        p.snapshot("teaser")
            .unwrap()
            .selection
            .placement(&ItemId::new("06").unwrap())
            .unwrap()
            .as_str(),
        "material"
    );
}

#[test]
fn same_name_distinct_images_remain_readable_without_original_directory() {
    let (tmp, mut p, dir) = setup();
    for (sub, data) in [("a", RED), ("b", DARK), ("c", RED)] {
        fs::create_dir(dir.join(sub)).unwrap();
        fs::write(dir.join(sub).join("Один кадр % #.png"), data).unwrap();
    }
    fs::create_dir(dir.join(".ImageGrid")).unwrap();
    fs::write(dir.join(".ImageGrid/index.json"), "invalid").unwrap();
    fs::write(dir.join("readme.txt"), "skip").unwrap();
    let _nested = Project::create(&dir.join("nested"), "n", "nested").unwrap();
    fs::write(dir.join("nested/skip.png"), "invalid").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&dir, dir.join("loop")).unwrap();
    let plan = Plan::scan(std::slice::from_ref(&dir)).unwrap();
    assert_eq!(plan.files.len(), 3);
    assert!(plan.files[0].ends_with("a/Один кадр % #.png"));
    let report = p.import("files", &[dir.join("b"), dir.clone()]).unwrap();
    assert_eq!(report.added.len(), 3);
    assert!(report.skipped_files >= 4);
    drop(_nested);
    fs::rename(dir, tmp.path().join("offline")).unwrap();
    let items = p.items().unwrap();
    assert_ne!(items[1].source, items[2].source);
    for (item, expected) in items.iter().zip([DARK, RED, RED]) {
        assert_eq!((item.width, item.height), (Some(1), Some(1)));
        let mut bytes = Vec::new();
        p.original(&item.source)
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        assert_eq!(bytes, expected);
    }
    let db = rusqlite::Connection::open(tmp.path().join("project").join(DATABASE)).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM blobs", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn invalid_batch_reports_files_and_lines_without_publishing_a_partial_sequence() {
    let (_tmp, mut p, dir) = setup();
    fs::write(dir.join("a.png"), RED).unwrap();
    fs::write(
        dir.join("b.json"),
        DEMO.replacen("\"startMs\": 0", "\"startMs\": -1", 1),
    )
    .unwrap();
    fs::write(dir.join("bad.json"), [0xff]).unwrap();
    fs::write(dir.join("short.png"), &RED[..40]).unwrap();
    fs::write(
        dir.join("dup.json"),
        DEMO.replace("\"id\": \"02\"", "\"id\": \"01\""),
    )
    .unwrap();
    let Error::Import(errors) = p.import("attempt", std::slice::from_ref(&dir)).unwrap_err() else {
        panic!()
    };
    assert_eq!(errors.len(), 4);
    assert!(errors[0].message.contains("Item 1"));
    assert!(errors[1].message.contains("line 1"));
    assert!(errors[2].message.contains("Item 2"));
    assert_eq!(errors[3].file, "short.png");
    assert_eq!(p.metadata().unwrap().revision, 0);
    assert!(p.items().unwrap().is_empty());
    assert!(p.unreferenced().unwrap().is_empty());
    assert_eq!(
        p.import("attempt", &[dir.join("a.png")])
            .unwrap()
            .added
            .len(),
        1
    );
    assert!(p.unreferenced().unwrap().is_empty());
}

#[test]
fn base_change_in_empty_selection_remains_reversible_after_first_import() {
    let (_tmp, mut p, dir) = setup();
    p.create_selection(0, "teaser", "Teaser").unwrap();
    p.execute(Command {
        expected_revision: 1,
        operation: Operation::SetBase(RibbonId::new("final").unwrap()),
        ..take()
    })
    .unwrap();
    fs::write(dir.join("demo.json"), DEMO).unwrap();
    p.import("first", &[dir]).unwrap();
    p.execute(Command {
        id: CommandId::new("undo").unwrap(),
        expected_revision: 3,
        operation: Operation::Undo,
        ..take()
    })
    .unwrap();
    let s = p.snapshot("teaser").unwrap().selection;
    assert_eq!(s.base().as_str(), "material");
    assert_eq!(s.focus().unwrap().as_str(), "01");
    p.execute(Command {
        id: CommandId::new("redo").unwrap(),
        expected_revision: 4,
        operation: Operation::Redo,
        ..take()
    })
    .unwrap();
    assert_eq!(
        p.snapshot("teaser").unwrap().selection.base().as_str(),
        "final"
    );
}

#[test]
fn reusing_a_batch_id_for_changed_content_does_not_publish_a_stray_copy() {
    let (_tmp, mut p, dir) = setup();
    let path = dir.join("photo.png");
    fs::write(&path, RED).unwrap();
    p.import("first", std::slice::from_ref(&path)).unwrap();
    let original = p.items().unwrap().remove(0);
    fs::write(&path, DARK).unwrap();
    assert!(matches!(
        p.import("first", std::slice::from_ref(&path)),
        Err(Error::CommandConflict)
    ));
    assert!(p.unreferenced().unwrap().is_empty());
    assert_eq!(p.items().unwrap().len(), 1);
    p.import("changed", &[path]).unwrap();
    assert_eq!(p.items().unwrap().len(), 2);
    let mut bytes = Vec::new();
    p.original(&original.source)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes, RED);
}
