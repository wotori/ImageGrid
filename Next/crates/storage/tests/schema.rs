use imagegrid_storage::project::*;
use rusqlite::Connection;
use std::fs;
use std::path::PathBuf;
use std::sync::{
    Arc, Barrier,
    atomic::{AtomicU64, Ordering},
};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "ig-next-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn root(&self) -> PathBuf {
        self.0.join("Город # 100%")
    }

    fn v1(&self) -> Connection {
        fs::create_dir(self.root()).unwrap();
        let db = Connection::open(self.root().join(DATABASE)).unwrap();
        db.execute_batch(include_str!("../migrations/001_project.sql"))
            .unwrap();
        db.execute("INSERT INTO project VALUES(1,'id','old',7)", [])
            .unwrap();
        db
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn explicit_creation_reopen_read_only_and_no_overwrite() {
    let dir = Temp::new();
    let root = dir.root();
    for access in [Access::ReadOnly, Access::ReadWrite] {
        assert!(Project::open(&root, access).is_err());
    }
    assert!(!root.exists());
    let mut created = Project::create(&root, "p-01", "Город").unwrap();
    let first = created.metadata().unwrap();
    assert_eq!(
        first,
        Metadata {
            id: "p-01".into(),
            title: "Город".into(),
            revision: 0,
            schema: SCHEMA
        }
    );
    assert_eq!(created.rename(0, "Город").unwrap(), first);
    drop(created);
    assert!(Project::create(&root, "p-02", "new").is_err());
    let mut reader = Project::open(&root, Access::ReadOnly).unwrap();
    assert_eq!(reader.metadata().unwrap(), first);
    assert!(matches!(
        reader.rename(0, "overwrite"),
        Err(Error::ReadOnly)
    ));
    assert_eq!(reader.metadata().unwrap(), first);
    let another = dir.0.join("empty");
    fs::create_dir(&another).unwrap();
    assert!(Project::open(&another, Access::ReadWrite).is_err());
    assert_eq!(fs::read_dir(another).unwrap().count(), 0);
}

#[test]
fn concurrent_writers_cannot_silently_replace_a_title() {
    let dir = Temp::new();
    let root = dir.root();
    Project::create(&root, "p", "start").unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let handles = ["A", "B"].map(|title| {
        let barrier = barrier.clone();
        let mut db = Project::open(&root, Access::ReadWrite).unwrap();
        std::thread::spawn(move || {
            barrier.wait();
            db.rename(0, title)
        })
    });
    let results = handles.map(|h| h.join().unwrap());
    assert_eq!(
        results
            .iter()
            .filter(|r| matches!(r, Err(Error::Conflict { current: 1 })))
            .count(),
        1
    );
    let winner = results.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(winner.revision, 1);
    assert_eq!(
        Project::open(&root, Access::ReadOnly)
            .unwrap()
            .metadata()
            .unwrap(),
        winner
    );
}

#[test]
fn read_only_preserves_v1_and_upgrade_verifies_a_recovery_copy() {
    let dir = Temp::new();
    drop(dir.v1());
    let root = dir.root();
    let first = Project::open(&root, Access::ReadOnly)
        .unwrap()
        .metadata()
        .unwrap();
    assert_eq!(first.schema, 1);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    let next = Project::open(&root, Access::ReadWrite).unwrap();
    let backup = Connection::open(next.backup_path().unwrap()).unwrap();
    let row: (i64, String, i64) = backup
        .query_row(
            "SELECT user_version,id,revision FROM pragma_user_version,project",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(row, (1, first.id.clone(), first.revision as i64));
    assert_eq!(
        next.metadata().unwrap(),
        Metadata {
            schema: SCHEMA,
            ..first
        }
    );
    assert!(
        Project::open(&root, Access::ReadWrite)
            .unwrap()
            .backup_path()
            .is_none()
    );
}

#[test]
fn midway_failure_rolls_back_the_previous_ddl_and_preserves_backup() {
    let dir = Temp::new();
    dir.v1()
        .execute_batch("CREATE TABLE selection_history(bad_column TEXT);")
        .unwrap();
    let root = dir.root();
    assert!(matches!(
        Project::open(&root, Access::ReadWrite),
        Err(Error::Sql(_))
    ));
    assert_eq!(
        Project::open(&root, Access::ReadOnly)
            .unwrap()
            .metadata()
            .unwrap()
            .schema,
        1
    );
    let db = Connection::open(root.join(DATABASE)).unwrap();
    assert!(!db.table_exists(None, "ribbons").unwrap());
    let copy = root.join("before-v1-r7.sqlite3");
    let bytes = fs::read(&copy).unwrap();
    assert!(Project::open(&root, Access::ReadWrite).is_err());
    assert_eq!(fs::read(copy).unwrap(), bytes);
}

#[test]
fn future_and_unrelated_databases_are_untouched() {
    for (app, version) in [(0x49474E58, 888), (0, 1)] {
        let dir = Temp::new();
        dir.v1()
            .execute_batch(&format!(
                "PRAGMA user_version={version}; PRAGMA application_id={app};"
            ))
            .unwrap();
        let root = dir.root();
        let file = root.join(DATABASE);
        let bytes = fs::read(&file).unwrap();
        for access in [Access::ReadOnly, Access::ReadWrite] {
            let error = Project::open(&root, access).unwrap_err();
            if app == 0 {
                assert!(matches!(error, Error::InvalidProject));
            } else {
                assert!(matches!(error, Error::UnsupportedSchema(888)));
            }
        }
        assert_eq!(fs::read(file).unwrap(), bytes);
        assert_eq!(fs::read_dir(root).unwrap().count(), 1);
    }
}

#[test]
fn placement_references_the_correct_sequence_and_ribbon() {
    let dir = Temp::new();
    Project::create(&dir.root(), "test", "title").unwrap();
    let db = Connection::open(dir.root().join(DATABASE)).unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=ON;
      INSERT INTO sources VALUES('src',100);
      INSERT INTO items VALUES('A','src',0,50),('B','src',50,100);
      INSERT INTO sequences VALUES('s'),('t');
      INSERT INTO sequence_items VALUES('s','A',0),('t','B',0);
      BEGIN;
      INSERT INTO selections VALUES('edit','s','Edit','base','A');
      INSERT INTO ribbons VALUES('edit','base','Base',0);
      INSERT INTO placements VALUES('edit','s','A','base');
      COMMIT;",
    )
    .unwrap();
    for sql in [
        "INSERT INTO placements VALUES('edit','t','B','base')",
        "INSERT INTO placements VALUES('edit','s','B','base')",
        "UPDATE placements SET ribbon_id='missing'",
        "INSERT INTO items VALUES('C','src',5,5)",
        "INSERT INTO sequence_items VALUES('s','B',0)",
        "DELETE FROM placements",
    ] {
        assert!(db.execute(sql, []).is_err(), "{sql}");
    }
}

#[cfg(unix)]
#[test]
fn linked_files_are_rejected_without_writing_to_the_target() {
    let dir = Temp::new();
    let root = dir.root();
    let marker = dir.0.join("marker");
    fs::write(&marker, b"keep").unwrap();
    fs::create_dir(&root).unwrap();
    std::os::unix::fs::symlink(&marker, root.join(DATABASE)).unwrap();
    assert!(matches!(
        Project::open(&root, Access::ReadWrite),
        Err(Error::UnsafePath)
    ));
    assert_eq!(fs::read(marker).unwrap(), b"keep");
}

#[test]
fn incomplete_schema_is_not_treated_as_an_empty_project() {
    let dir = Temp::new();
    let db = dir.v1();
    db.execute_batch("PRAGMA user_version=2;").unwrap();
    drop(db);
    for mode in [Access::ReadOnly, Access::ReadWrite] {
        assert!(matches!(
            Project::open(&dir.root(), mode),
            Err(Error::InvalidProject)
        ));
    }
}

#[test]
fn occupied_backup_destination_prevents_upgrade_and_is_preserved() {
    let dir = Temp::new();
    drop(dir.v1());
    let root = dir.root();
    let dest = root.join("before-v1-r7.sqlite3");
    fs::write(&dest, b"previous backup").unwrap();
    let before = fs::read(root.join(DATABASE)).unwrap();
    assert!(Project::open(&root, Access::ReadWrite).is_err());
    assert_eq!(fs::read(&dest).unwrap(), b"previous backup");
    assert_eq!(fs::read(root.join(DATABASE)).unwrap(), before);
}

#[test]
fn legacy_notes_and_selection_survive_the_presentation_upgrade() {
    let dir = Temp::new();
    let db = dir.v1();
    for sql in [
        include_str!("../migrations/002_selections.sql"),
        include_str!("../migrations/003_originals.sql"),
        include_str!("../migrations/004_session.sql"),
        include_str!("../migrations/005_import.sql"),
    ] {
        db.execute_batch(sql).unwrap();
    }
    db.execute_batch(
        "BEGIN; INSERT INTO selections VALUES('a','main','A','material',NULL);
    INSERT INTO ribbons VALUES('a','material','Material',0); COMMIT;",
    )
    .unwrap();
    drop(db);
    let read = Project::open(&dir.root(), Access::ReadOnly).unwrap();
    assert!(read.snapshot("a").is_ok());
    assert_eq!(read.metadata().unwrap().schema, 5);
    drop(read);
    let upgraded = Project::open(&dir.root(), Access::ReadWrite).unwrap();
    assert_eq!(upgraded.metadata().unwrap().schema, SCHEMA);
    assert!(upgraded.backup_path().unwrap().is_file());
    assert!(upgraded.snapshot("a").is_ok());
    let note: imagegrid_core::selection::Annotation =
        serde_json::from_str(r#"{"comment":"old","bookmarked":true,"tags":[]}"#).unwrap();
    assert_eq!(note.comment, "old");
    assert_eq!(note.reference, "");
}
