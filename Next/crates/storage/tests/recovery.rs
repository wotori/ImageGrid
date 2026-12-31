use imagegrid_core::{commands::*, model::*, selection::Annotation};
use imagegrid_storage::project::*;
use rusqlite::Connection;
use std::path::Path;

fn init() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(&dir.path().join("p"), "p", "project").unwrap();
    raw(dir.path())
        .execute_batch(
            "INSERT INTO sources VALUES('s',NULL);
        INSERT INTO items VALUES('02','s',NULL,NULL),('06','s',NULL,NULL),('09','s',NULL,NULL);
        INSERT INTO sequence_items VALUES('main','02',0),('main','06',1),('main','09',2);",
        )
        .unwrap();
    p.create_selection(0, "teaser", "Teaser").unwrap();
    p.create_selection(1, "film", "Film").unwrap();
    dir
}

fn raw(dir: &Path) -> Connection {
    Connection::open(dir.join("p").join(DATABASE)).unwrap()
}
fn open(dir: &Path) -> Project {
    Project::open(&dir.join("p"), Access::ReadWrite).unwrap()
}
fn item(id: &str) -> ItemId {
    ItemId::new(id).unwrap()
}
fn cmd(revision: u64, id: &str, operation: Operation) -> Command {
    Command {
        project: ProjectId::new("p").unwrap(),
        selection: SelectionId::new("teaser").unwrap(),
        id: CommandId::new(id).unwrap(),
        expected_revision: revision,
        operation,
    }
}
fn movement(target: &str) -> Operation {
    Operation::Move {
        items: vec![item("06"), item("09")],
        target: RibbonId::new(target).unwrap(),
    }
}

#[test]
fn independent_stacks_restore_focus_notes_and_group_positions() {
    let tmp = init();
    let path = tmp.path();
    open(path).focus(2, "teaser", Some("06")).unwrap();
    open(path)
        .execute(cmd(2, "pick", movement("final")))
        .unwrap();
    open(path).focus(3, "teaser", Some("09")).unwrap();
    let note = Annotation {
        comment: "Keep".into(),
        bookmarked: true,
        ..Default::default()
    };
    let mut other = cmd(
        3,
        "note",
        Operation::Annotate {
            item: item("06"),
            value: note.clone(),
        },
    );
    other.selection = SelectionId::new("film").unwrap();
    open(path).execute(other).unwrap();
    assert_eq!(
        open(path)
            .selections()
            .unwrap()
            .iter()
            .find(|s| s.active)
            .unwrap()
            .id,
        "film"
    );
    open(path).execute(cmd(4, "undo", Operation::Undo)).unwrap();
    let s = open(path).snapshot("teaser").unwrap().selection;
    assert_eq!(s.focus(), Some(&item("06")));
    assert_eq!(s.placement(&item("06")).unwrap().as_str(), "material");
    assert_eq!(s.annotation(&item("06")).unwrap(), None);
    assert!(
        open(path)
            .execute(cmd(5, "noop", movement("material")))
            .unwrap()
            .changes
            .is_empty()
    );
    let outcome = open(path).execute(cmd(5, "redo", Operation::Redo)).unwrap();
    assert_eq!(outcome.receipt.affected, [item("06"), item("09")]);
    let s = open(path).snapshot("teaser").unwrap().selection;
    assert_eq!(s.focus(), Some(&item("09")));
    assert_eq!(s.placement(&item("09")).unwrap().as_str(), "final");
    let film = open(path).snapshot("film").unwrap().selection;
    assert_eq!(film.annotation(&item("06")).unwrap(), Some(&note));
    assert_eq!(film.placement(&item("06")).unwrap().as_str(), "material");
}

#[test]
fn retries_are_exact_and_late_receipts_cannot_settle_other_requests() {
    let tmp = init();
    let mut p = open(tmp.path());
    let c = cmd(2, "a", movement("final"));
    let receipt = p.execute(c.clone()).unwrap().receipt;
    assert!(receipt.acknowledges(&c, 2));
    assert!(!receipt.acknowledges(&c, 3));
    let mut foreign = c.clone();
    foreign.project = ProjectId::new("other").unwrap();
    assert!(!receipt.acknowledges(&foreign, 2));
    assert!(matches!(p.execute(foreign), Err(Error::Missing)));
    assert!(matches!(
        p.execute(cmd(2, "a", movement("candidates"))),
        Err(Error::CommandConflict)
    ));
    assert!(matches!(
        p.execute(cmd(2, "b", Operation::Undo)),
        Err(Error::Conflict { current: 3 })
    ));
    p.execute(cmd(3, "undo", Operation::Undo)).unwrap();
    p.execute(cmd(4, "different", movement("candidates")))
        .unwrap();
    assert!(
        p.execute(cmd(5, "redo", Operation::Redo))
            .unwrap()
            .changes
            .is_empty()
    );
    let retry = open(tmp.path()).execute(c).unwrap();
    assert!(retry.replayed && retry.changes.is_empty());
    assert_eq!(retry.receipt, receipt);
    assert_eq!(p.metadata().unwrap().revision, 5);
}

#[test]
fn history_failure_rolls_back_placements_and_receipt_then_allows_retry() {
    let tmp = init();
    let db = raw(tmp.path());
    db.execute_batch("CREATE TRIGGER fail_history BEFORE INSERT ON selection_history BEGIN SELECT RAISE(ABORT,'disk error'); END;").unwrap();
    let c = cmd(2, "a", movement("final"));
    assert!(open(tmp.path()).execute(c.clone()).is_err());
    let s = open(tmp.path()).snapshot("teaser").unwrap();
    assert_eq!(s.revision, 2);
    assert_eq!(
        s.selection.placement(&item("06")).unwrap().as_str(),
        "material"
    );
    db.execute_batch("DROP TRIGGER fail_history").unwrap();
    assert!(!open(tmp.path()).execute(c).unwrap().replayed);
    db.execute_batch("UPDATE placements SET ribbon_id='material' WHERE item_id='06'")
        .unwrap();
    assert!(matches!(
        open(tmp.path()).execute(cmd(3, "undo", Operation::Undo)),
        Err(Error::InvalidProject)
    ));
    assert_eq!(open(tmp.path()).metadata().unwrap().revision, 3);
}
