//! One local directory per project, with explicit creation and read-only access.
use cap_std::fs::Dir;
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DATABASE: &str = "project.sqlite3";
const APPLICATION_ID: i64 = 0x49474E58;
const MIGRATIONS: &[(&str, &[&str])] = &[
    (
        include_str!("../migrations/001_project.sql"),
        &["project", "sources", "items", "sequences", "sequence_items"],
    ),
    (
        include_str!("../migrations/002_selections.sql"),
        &[
            "selections",
            "ribbons",
            "placements",
            "command_receipts",
            "selection_history",
        ],
    ),
    (
        include_str!("../migrations/003_originals.sql"),
        &["blobs", "originals"],
    ),
    (
        include_str!("../migrations/004_session.sql"),
        &["annotations", "active_view"],
    ),
    (
        include_str!("../migrations/005_import.sql"),
        &["imports", "imported_sources", "item_details"],
    ),
    (
        include_str!("../migrations/006_presentation.sql"),
        &["presentation"],
    ),
    (
        include_str!("../migrations/007_briefs.sql"),
        &["briefs", "notebook"],
    ),
    (
        include_str!("../migrations/008_runs.sql"),
        &["runs", "run_refs", "slots", "run_events"],
    ),
    (
        include_str!("../migrations/009_provenance.sql"),
        &[
            "classic_import",
            "classic_images",
            "external_works",
            "external_placements",
        ],
    ),
    (
        include_str!("../migrations/010_approvals.sql"),
        &["approvals", "charges"],
    ),
    (
        include_str!("../migrations/011_canvases.sql"),
        &["canvases"],
    ),
];
pub const SCHEMA: i64 = MIGRATIONS.len() as i64;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    ReadWrite,
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Sql(rusqlite::Error),
    InvalidProject,
    UnsupportedSchema(i64),
    InvalidBackup,
    UnsafePath,
    DamagedBlob,
    CommandConflict,
    Import(Vec<crate::import::Problem>),
    InvalidInput(String),
    Missing,
    ReadOnly,
    Conflict { current: u64 },
    RevisionExhausted,
}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
impl From<rusqlite::Error> for Error {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sql(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub id: String,
    pub title: String,
    pub revision: u64,
    pub schema: i64,
}

#[derive(Debug)]
pub struct Project {
    pub(crate) db: Connection,
    pub(crate) root: Dir,
    access: Access,
    backup: Option<PathBuf>,
}

fn connect(path: &Path, access: Access) -> Result<Connection, Error> {
    // No URI interpretation, implicit creation or symlinked SQLite files.
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut file = path.as_os_str().to_owned();
        file.push(suffix);
        match fs::symlink_metadata(&file) {
            Ok(meta) if !meta.is_file() => return Err(Error::UnsafePath),
            Err(err) if !suffix.is_empty() && err.kind() == std::io::ErrorKind::NotFound => (),
            Err(err) => return Err(err.into()),
            _ => (),
        }
    }
    let flags = match access {
        Access::ReadOnly => OpenFlags::SQLITE_OPEN_READ_ONLY,
        Access::ReadWrite => OpenFlags::SQLITE_OPEN_READ_WRITE,
    };
    let db = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NOFOLLOW)?;
    if access == Access::ReadWrite && db.is_readonly(rusqlite::MAIN_DB)? {
        return Err(Error::ReadOnly);
    }
    db.busy_timeout(Duration::from_secs(3))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA trusted_schema=OFF;")?;
    if access == Access::ReadOnly {
        db.execute_batch("PRAGMA query_only=ON;")?;
    }
    Ok(db)
}

pub(crate) fn metadata(db: &Connection) -> Result<Metadata, Error> {
    let app: i64 = db.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if app != APPLICATION_ID {
        return Err(Error::InvalidProject);
    }
    let schema = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if !(1..=SCHEMA).contains(&schema) {
        return Err(Error::UnsupportedSchema(schema));
    }
    let (id, title, raw): (String, String, i64) = db.query_row(
        "SELECT id, title, revision FROM project WHERE singleton=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if id.is_empty() || !(0..(1 << 53)).contains(&raw) {
        return Err(Error::InvalidProject);
    }
    Ok(Metadata {
        id,
        title,
        revision: raw as u64,
        schema,
    })
}

fn inspect(db: &Connection) -> Result<Metadata, Error> {
    let data = metadata(db)?;
    for (_, tables) in &MIGRATIONS[..data.schema as usize] {
        for table in *tables {
            if !db.table_exists(Some("main"), *table)? {
                return Err(Error::InvalidProject);
            }
        }
    }
    Ok(data)
}

fn migrate(db: &Connection, from: i64) -> Result<(), Error> {
    for (sql, _) in &MIGRATIONS[from as usize..] {
        db.execute_batch(sql)?;
    }
    Ok(())
}

pub(crate) fn advance(db: &Connection) -> Result<u64, Error> {
    if db.execute(
        "UPDATE project SET revision=revision+1 WHERE singleton=1 AND revision<9007199254740991",
        [],
    )? != 1
    {
        return Err(Error::RevisionExhausted);
    }
    Ok(metadata(db)?.revision)
}

pub(crate) fn verify(db: &Connection) -> Result<(), Error> {
    let integrity: String = db.query_row("PRAGMA integrity_check(1)", [], |r| r.get(0))?;
    if integrity != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(Error::InvalidProject);
    }
    Ok(())
}

/// The caller holds an IMMEDIATE transaction, preventing a concurrent writer
/// from changing this snapshot between verification and the migration.
fn backup(path: &Path, before: &Metadata) -> Result<PathBuf, Error> {
    let source = connect(path, Access::ReadOnly)?;
    let dest = path.with_file_name(format!(
        "before-v{}-r{}.sqlite3",
        before.schema, before.revision
    ));
    // Preserve any earlier recovery copy. Never replace a file after failure.
    File::create_new(&dest)?;
    let mut copy = connect(&dest, Access::ReadWrite)?;
    if !matches!(Backup::new(&source, &mut copy)?.step(-1)?, StepResult::Done) {
        return Err(Error::InvalidBackup);
    }
    copy.close().map_err(|(_, err)| err)?;
    let check = connect(&dest, Access::ReadOnly)?;
    verify(&check)?;
    if inspect(&check)? != *before {
        return Err(Error::InvalidBackup);
    }
    Ok(dest)
}

impl Project {
    /// The caller supplies a new directory and a stable, opaque project ID.
    pub fn create(root: &Path, id: &str, title: &str) -> Result<Self, Error> {
        if id.is_empty() || id.contains('\0') {
            return Err(Error::InvalidProject);
        }
        fs::create_dir(root)?;
        let path = fs::canonicalize(root)?.join(DATABASE);
        let root = Dir::open_ambient_dir(
            path.parent().ok_or(Error::UnsafePath)?,
            cap_std::ambient_authority(),
        )?;
        File::create_new(&path)?;
        let mut db = connect(&path, Access::ReadWrite)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        migrate(&tx, 0)?;
        tx.execute(
            "INSERT INTO project (singleton,id,title,revision) VALUES(1,?1,?2,0)",
            params![id, title],
        )?;
        verify(&tx)?;
        tx.commit()?;
        Ok(Self {
            root,
            db,
            access: Access::ReadWrite,
            backup: None,
        })
    }

    pub fn open(root: &Path, access: Access) -> Result<Self, Error> {
        if !fs::symlink_metadata(root)?.is_dir() {
            return Err(Error::UnsafePath);
        }
        let path = fs::canonicalize(root)?.join(DATABASE);
        let root = Dir::open_ambient_dir(
            path.parent().ok_or(Error::UnsafePath)?,
            cap_std::ambient_authority(),
        )?;
        // Probe through a read-only handle first, including on an upgrade request.
        let probe = connect(&path, Access::ReadOnly)?;
        match inspect(&probe) {
            // A killed writer may leave a hot journal. Only an explicit writable
            // open may let SQLite roll it back, then inspect the recovered DB.
            Err(Error::Sql(rusqlite::Error::SqliteFailure(code, _)))
                if access == Access::ReadWrite
                    && code.extended_code.get() == rusqlite::ffi::SQLITE_READONLY_ROLLBACK => {}
            result => {
                result?;
            }
        }
        if access == Access::ReadOnly {
            return Ok(Self {
                root,
                db: probe,
                access,
                backup: None,
            });
        }
        drop(probe);
        let mut db = connect(&path, access)?;
        let mut copy = None;
        if inspect(&db)?.schema < SCHEMA {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let before = metadata(&tx)?;
            if before.schema < SCHEMA {
                copy = Some(backup(&path, &before)?);
                migrate(&tx, before.schema)?;
                verify(&tx)?;
                if inspect(&tx)?.schema != SCHEMA {
                    return Err(Error::InvalidProject);
                }
            }
            tx.commit()?;
        }
        Ok(Self {
            root,
            db,
            access,
            backup: copy,
        })
    }

    pub(crate) fn writable(&self) -> Result<(), Error> {
        if self.access == Access::ReadOnly {
            return Err(Error::ReadOnly);
        }
        Ok(())
    }

    pub(crate) fn write_tx(&mut self) -> Result<rusqlite::Transaction<'_>, Error> {
        self.writable()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if metadata(&tx)?.schema != SCHEMA {
            return Err(Error::InvalidProject);
        }
        Ok(tx)
    }

    /// Check database integrity and hash each referenced object once.
    pub fn verify_originals(&self) -> Result<usize, Error> {
        let tx = self.db.unchecked_transaction()?;
        verify(&tx)?;
        let mut count = 0;
        {
            let mut stmt =
                tx.prepare("SELECT DISTINCT digest,bytes FROM originals JOIN blobs USING(digest)")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                crate::blobs::verified(
                    &self.root,
                    &crate::blobs::Blob {
                        digest: row.get(0)?,
                        bytes: row
                            .get::<_, i64>(1)?
                            .try_into()
                            .map_err(|_| Error::DamagedBlob)?,
                    },
                )?;
                count += 1;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn metadata(&self) -> Result<Metadata, Error> {
        metadata(&self.db)
    }

    pub fn backup_path(&self) -> Option<&Path> {
        self.backup.as_deref()
    }

    /// Minimal optimistic write. The comparison and update share a writer lock.
    pub fn rename(&mut self, expected: u64, title: &str) -> Result<Metadata, Error> {
        if self.access == Access::ReadOnly {
            return Err(Error::ReadOnly);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut result = metadata(&tx)?;
        let current = result.revision;
        if current != expected {
            return Err(Error::Conflict { current });
        }
        if result.title != title {
            if current == (1 << 53) - 1 {
                return Err(Error::RevisionExhausted);
            }
            tx.execute(
                "UPDATE project SET title=?1, revision=revision+1 WHERE singleton=1",
                [title],
            )?;
            result = metadata(&tx)?;
        }
        tx.commit()?;
        Ok(result)
    }
}
