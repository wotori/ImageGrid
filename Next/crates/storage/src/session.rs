//! SQLite owns the durable state. The same Rust session used for interactive
//! review validates edits. Only the touched selection and stack head are loaded.
use crate::project::{Error, Project, advance, metadata};
use imagegrid_core::{commands::*, model::*, selection::*};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::sync::Arc;

fn encode<T: Serialize>(v: &T) -> Result<Vec<u8>, Error> {
    serde_json::to_vec(v).map_err(|_| Error::InvalidProject)
}
fn decode<T: DeserializeOwned>(data: &[u8]) -> Result<T, Error> {
    serde_json::from_slice(data).map_err(|_| Error::InvalidProject)
}
impl From<ModelError> for Error {
    fn from(_: ModelError) -> Self {
        Error::InvalidProject
    }
}
impl From<SelectionError> for Error {
    fn from(_: SelectionError) -> Self {
        Error::InvalidProject
    }
}
impl From<CommandError> for Error {
    fn from(err: CommandError) -> Self {
        match err {
            CommandError::RevisionConflict { current } => Error::Conflict { current },
            CommandError::RevisionExhausted => Error::RevisionExhausted,
            CommandError::CommandIdConflict => Error::CommandConflict,
            CommandError::InvalidSelection(SelectionError::InvalidOrder) => {
                Error::InvalidInput("Expected a complete ribbon order".into())
            }
            CommandError::WrongContext | CommandError::InvalidSelection(_) => Error::Missing,
            CommandError::DuplicateItem(_) | CommandError::DuplicateSelection(_) => {
                Error::InvalidInput("Repeated ID".into())
            }
            CommandError::InvalidHistory => Error::InvalidProject,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SelectionInfo {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub focus: Option<String>,
    pub items: i64,
}

pub struct Snapshot {
    pub revision: u64,
    pub selection: Selection,
}

fn current(db: &Connection, id: &str) -> Result<(), Error> {
    if db.execute("INSERT INTO active_view VALUES(1,?1) ON CONFLICT(singleton) DO UPDATE SET selection_id=excluded.selection_id",[id])?!=1 {
        return Err(Error::InvalidProject);
    }
    Ok(())
}

impl Project {
    pub fn selections(&self) -> Result<Vec<SelectionInfo>, Error> {
        let mut stmt = self.db.prepare(
            "SELECT s.id,s.name,v.selection_id IS NOT NULL,s.focus_id,
            (SELECT count(*) FROM placements WHERE selection_id=s.id)
            FROM selections s LEFT JOIN active_view v ON v.selection_id=s.id ORDER BY s.id",
        )?;
        Ok(stmt
            .query_map([], |r| {
                Ok(SelectionInfo {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    active: r.get(2)?,
                    focus: r.get(3)?,
                    items: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?)
    }

    pub fn create_selection(&mut self, expected: u64, id: &str, name: &str) -> Result<u64, Error> {
        if id.trim().is_empty() || name.trim().is_empty() {
            return Err(Error::InvalidInput("An ID and name are required".into()));
        }
        let tx = self.write_tx()?;
        check_revision(&tx, expected)?;
        if tx
            .prepare("SELECT 1 FROM selections WHERE id=?1")?
            .exists([id])?
        {
            return Err(Error::InvalidInput("Selection already exists".into()));
        }
        tx.execute("INSERT INTO selections(id,sequence_id,name,base_id,focus_id)
            VALUES(?1,'main',?2,'material',(SELECT item_id FROM sequence_items WHERE sequence_id='main' ORDER BY ordinal LIMIT 1))",params![id,name])?;
        for (i, ribbon) in ["material", "candidates", "final"].iter().enumerate() {
            tx.execute(
                "INSERT INTO ribbons VALUES(?1,?2,?2,?3)",
                params![id, ribbon, i as i64],
            )?;
        }
        tx.execute("INSERT INTO placements SELECT ?1,sequence_id,item_id,'material' FROM sequence_items WHERE sequence_id='main'",[id])?;
        current(&tx, id)?;
        let rev = advance(&tx)?;
        tx.commit()?;
        Ok(rev)
    }

    pub fn rename_selection(&mut self, expected: u64, id: &str, name: &str) -> Result<u64, Error> {
        if name.trim().is_empty() {
            return Err(Error::InvalidInput("A name is required".into()));
        }
        let tx = self.write_tx()?;
        check_revision(&tx, expected)?;
        let old: String = tx
            .query_row("SELECT name FROM selections WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(Error::Missing)?;
        let rev = if old != name {
            tx.execute(
                "UPDATE selections SET name=?2 WHERE id=?1",
                params![id, name],
            )?;
            advance(&tx)?
        } else {
            expected
        };
        tx.commit()?;
        Ok(rev)
    }

    /// View changes are durable but are not content edits or undo steps.
    pub fn focus(&mut self, expected: u64, id: &str, item: Option<&str>) -> Result<(), Error> {
        let tx = self.write_tx()?;
        check_revision(&tx, expected)?;
        if !tx
            .prepare("SELECT 1 FROM selections WHERE id=?1")?
            .exists([id])?
        {
            return Err(Error::Missing);
        }
        if let Some(item) = item
            && tx.execute(
                "UPDATE selections SET focus_id=?2 WHERE id=?1 AND EXISTS
                (SELECT 1 FROM placements WHERE selection_id=?1 AND item_id=?2)",
                params![id, item],
            )? != 1
        {
            return Err(Error::Missing);
        }
        current(&tx, id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn snapshot(&self, id: &str) -> Result<Snapshot, Error> {
        let tx = self.db.unchecked_transaction()?;
        let meta = metadata(&tx)?;
        let selection = load(&tx, &meta.id, id)?;
        tx.commit()?;
        Ok(Snapshot {
            revision: meta.revision,
            selection,
        })
    }

    pub fn execute(&mut self, command: Command) -> Result<Outcome, Error> {
        let tx = self.write_tx()?;
        let outcome = apply(&tx, command)?;
        tx.commit()?;
        Ok(outcome)
    }
}

pub(crate) fn check_revision(db: &Connection, expected: u64) -> Result<(), Error> {
    let current = metadata(db)?.revision;
    if current != expected {
        return Err(Error::Conflict { current });
    }
    Ok(())
}

pub(crate) fn load(db: &Connection, project: &str, id: &str) -> Result<Selection, Error> {
    let (seq, base, focus): (String, String, Option<String>) = db
        .query_row(
            "SELECT sequence_id,base_id,focus_id FROM selections WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::Missing)?;
    let mut ribbons = Vec::new();
    let mut stmt =
        db.prepare("SELECT id,name FROM ribbons WHERE selection_id=?1 ORDER BY ordinal")?;
    let mut rows = stmt.query([id])?;
    while let Some(row) = rows.next()? {
        ribbons.push(Ribbon {
            id: RibbonId::new(
                row.get_ref(0)?
                    .as_str()
                    .map_err(|_| Error::InvalidProject)?,
            )?,
            name: row.get(1)?,
        });
    }
    let mut stmt=db.prepare("SELECT si.item_id, i.source_id, src.duration_ms, i.start_ms, i.end_ms, p.ribbon_id, a.value
        FROM sequence_items si
        LEFT JOIN items i ON i.id=si.item_id
        LEFT JOIN sources src ON src.id=i.source_id
        LEFT JOIN placements p ON p.selection_id=?1 AND p.item_id=si.item_id AND p.sequence_id=si.sequence_id
        LEFT JOIN annotations a ON a.selection_id=?1 AND a.item_id=si.item_id
        WHERE si.sequence_id=?2 ORDER BY si.ordinal")?;
    let mut rows = stmt.query(params![id, seq])?;
    let mut sources = HashMap::new();
    let mut items = Vec::new();
    let mut placements = Vec::new();
    while let Some(row) = rows.next()? {
        let item = ItemId::new(&row.get::<_, String>(0)?)?;
        let source = SourceId::new(&row.get::<_, String>(1)?)?;
        let duration_ms = row.get(2)?;
        sources.entry(source.clone()).or_insert(Source {
            id: source.clone(),
            duration_ms,
        });
        let interval = match (row.get::<_, Option<i64>>(3)?, row.get::<_, Option<i64>>(4)?) {
            (Some(start), Some(end)) => Some(Interval::new(start, end)?),
            (None, None) => None,
            _ => return Err(Error::InvalidProject),
        };
        items.push(Item {
            id: item.clone(),
            source,
            interval,
        });
        placements.push((
            item,
            RibbonId::new(&row.get::<_, String>(5)?)?,
            row.get::<_, Option<Vec<u8>>>(6)?,
        ));
    }
    let catalog = Catalog::new(ProjectId::new(project)?, sources.into_values(), items)?;
    let order = placements.iter().map(|(item, _, _)| item.clone()).collect();
    let sequence = Arc::new(catalog.sequence(SequenceId::new(&seq)?, order)?);
    let mut s = Selection::new(
        SelectionId::new(id)?,
        sequence,
        ribbons,
        &RibbonId::new(&base)?,
    )?;
    for (item, ribbon, note) in placements {
        s.move_to(&item, &ribbon)?;
        if let Some(bytes) = note {
            s.set_annotation(&item, decode(&bytes)?)?;
        }
    }
    if metadata(db)?.schema >= 6 {
        let mut orders =
            db.prepare("SELECT ribbon_id,items FROM presentation WHERE selection_id=?1")?;
        let mut rows = orders.query([id])?;
        while let Some(row) = rows.next()? {
            s.restore_order(
                RibbonId::new(&row.get::<_, String>(0)?)?,
                decode(&row.get::<_, Vec<u8>>(1)?)?,
            )?;
        }
    }
    if let Some(focus) = focus {
        s.focus_on(&ItemId::new(&focus)?)?;
    }
    Ok(s)
}

fn apply(tx: &Transaction<'_>, cmd: Command) -> Result<Outcome, Error> {
    let meta = metadata(tx)?;
    let id = cmd.selection.as_str();
    if meta.id != cmd.project.as_str() {
        return Err(Error::Missing);
    }
    let previous: Option<(Vec<u8>, Vec<u8>)> = tx
        .query_row(
            "SELECT request,response FROM command_receipts WHERE command_id=?1",
            [cmd.id.as_str()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((request, response)) = previous {
        if decode::<Command>(&request)? != cmd {
            return Err(Error::CommandConflict);
        }
        let receipt: Receipt = decode(&response)?;
        if receipt.project != cmd.project
            || receipt.id != cmd.id
            || receipt.selection != cmd.selection
            || receipt.revision > meta.revision
            || !receipt.acknowledges(&cmd, cmd.expected_revision)
        {
            return Err(Error::InvalidProject);
        }
        return Ok(Outcome {
            receipt,
            changes: vec![],
            replayed: true,
        });
    }
    if meta.revision != cmd.expected_revision {
        return Err(Error::Conflict {
            current: meta.revision,
        });
    }
    let selection = load(tx, &meta.id, id)?;
    let mut session = Session::new(cmd.project.clone(), meta.revision, [selection])?;
    let pop = match cmd.operation {
        Operation::Undo => Some("undo"),
        Operation::Redo => Some("redo"),
        _ => None,
    };
    if let Some(stack) = pop {
        let head: Option<Vec<u8>> = tx
            .query_row(
                "SELECT delta FROM selection_history
            WHERE selection_id=?1 AND stack=?2 ORDER BY ordinal DESC LIMIT 1",
                params![id, stack],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(data) = head {
            session
                .restore_top(&cmd.selection, stack == "redo", decode(&data)?)
                .map_err(|_| Error::InvalidProject)?;
        }
    }
    let outcome = session.execute(cmd.clone())?;
    let receipt = &outcome.receipt;
    tx.execute(
        "INSERT INTO command_receipts(command_id,selection_id,revision,request,response)
        VALUES(?1,?2,?3,?4,?5)",
        params![
            cmd.id.as_str(),
            id,
            receipt.revision as i64,
            encode(&cmd)?,
            encode(receipt)?
        ],
    )?;
    if outcome.changes.is_empty() {
        return Ok(outcome);
    }
    for change in &outcome.changes {
        match change {
            Change::Placement { item, after, .. } => {
                if tx.execute(
                    "UPDATE placements SET ribbon_id=?3 WHERE selection_id=?1 AND item_id=?2",
                    params![id, item.as_str(), after.as_str()],
                )? != 1
                {
                    return Err(Error::InvalidProject);
                }
            }
            Change::Order { ribbon, after, .. } => {
                tx.execute(
                    "DELETE FROM presentation WHERE selection_id=?1 AND ribbon_id=?2",
                    params![id, ribbon.as_str()],
                )?;
                if let Some(order) = after {
                    tx.execute(
                        "INSERT INTO presentation VALUES(?1,?2,?3)",
                        params![id, ribbon.as_str(), encode(order)?],
                    )?;
                }
            }
            Change::Note { item, after, .. } => {
                tx.execute(
                    "INSERT INTO annotations VALUES(?1,?2,?3)
                    ON CONFLICT(selection_id,item_id) DO UPDATE SET value=excluded.value",
                    params![id, item.as_str(), encode(after)?],
                )?;
            }
            Change::Base { after, .. } => {
                tx.execute(
                    "UPDATE selections SET base_id=?2 WHERE id=?1",
                    params![id, after.as_str()],
                )?;
            }
        }
    }
    if let Some(stack) = pop {
        tx.execute(
            "DELETE FROM selection_history WHERE selection_id=?1 AND stack=?2 AND ordinal=
          (SELECT max(ordinal) FROM selection_history WHERE selection_id=?1 AND stack=?2)",
            params![id, stack],
        )?;
    } else {
        tx.execute(
            "DELETE FROM selection_history WHERE selection_id=?1 AND stack='redo'",
            [id],
        )?;
    }
    let redo = matches!(cmd.operation, Operation::Undo);
    let inverse = session
        .history_top(&cmd.selection, redo)
        .ok_or(Error::InvalidProject)?;
    tx.execute(
        "INSERT INTO selection_history(selection_id,stack,ordinal,command_id,delta)
        VALUES(?1,?2,?3,?4,?5)",
        params![
            id,
            if redo { "redo" } else { "undo" },
            receipt.revision as i64,
            cmd.id.as_str(),
            encode(inverse)?
        ],
    )?;
    tx.execute(
        "UPDATE selections SET focus_id=?2 WHERE id=?1",
        params![id, receipt.focus.as_ref().map(ItemId::as_str)],
    )?;
    current(tx, id)?;
    if advance(tx)? != receipt.revision {
        return Err(Error::InvalidProject);
    }
    Ok(outcome)
}

#[cfg(test)]
mod crash {
    use super::*;
    use crate::project::Access;
    use std::{
        io::{self, BufRead, Write},
        path::Path,
        process::{self, Stdio},
    };

    fn movement() -> Command {
        Command {
            project: ProjectId::new("p").unwrap(),
            selection: SelectionId::new("film").unwrap(),
            id: CommandId::new("group").unwrap(),
            expected_revision: 1,
            operation: Operation::Move {
                items: ["A", "B"].map(|i| ItemId::new(i).unwrap()).into(),
                target: RibbonId::new("final").unwrap(),
            },
        }
    }

    // A pipe holds the child at the commit boundary. No production fault hooks.
    #[test]
    fn kill_writer() {
        const ROOT: &str = "IG_TEST_CRASH_ROOT";
        if let Some(path) = std::env::var_os(ROOT) {
            let mut p = Project::open(Path::new(&path), Access::ReadWrite).unwrap();
            p.db.execute_batch("PRAGMA cache_size=1; PRAGMA cache_spill=1;")
                .unwrap();
            let tx = p.write_tx().unwrap();
            apply(&tx, movement()).unwrap();
            if std::env::var("IG_TEST_COMMIT").unwrap() == "true" {
                tx.commit().unwrap();
            }
            println!("\nBARRIER");
            io::stdout().flush().unwrap();
            io::stdin().read_line(&mut String::new()).unwrap();
            return;
        }
        for committed in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join("p");
            let mut p = Project::create(&path, "p", "film").unwrap();
            p.db.execute_batch(
                "INSERT INTO sources VALUES('s',NULL);
                INSERT INTO items VALUES('A','s',NULL,NULL),('B','s',NULL,NULL);
                INSERT INTO sequence_items VALUES('main','A',0),('main','B',1);",
            )
            .unwrap();
            p.create_selection(0, "film", "Film").unwrap();
            drop(p);
            let mut child = process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "session::crash::kill_writer", "--nocapture"])
                .env(ROOT, &path)
                .env("IG_TEST_COMMIT", committed.to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let reached = io::BufReader::new(child.stdout.take().unwrap())
                .lines()
                .any(|line| line.unwrap() == "BARRIER");
            if reached {
                child.kill().unwrap();
            }
            let status = child.wait().unwrap();
            assert!(reached && !status.success());
            let mut p = Project::open(&path, Access::ReadWrite).unwrap();
            let snap = p.snapshot("film").unwrap();
            assert_eq!(snap.revision, 1 + u64::from(committed));
            for id in ["A", "B"] {
                assert_eq!(
                    snap.selection
                        .placement(&ItemId::new(id).unwrap())
                        .unwrap()
                        .as_str(),
                    if committed { "final" } else { "material" }
                );
            }
            assert_eq!(p.execute(movement()).unwrap().replayed, committed);
            assert!(p.execute(movement()).unwrap().replayed);
            assert_eq!(
                p.db.query_row("SELECT count(*) FROM selection_history", [], |row| row
                    .get::<_, i64>(0))
                    .unwrap(),
                1
            );
            let result = p
                .execute(Command {
                    id: CommandId::new("undo").unwrap(),
                    expected_revision: 2,
                    operation: Operation::Undo,
                    ..movement()
                })
                .unwrap();
            assert_eq!(result.changes.len(), 2);
        }
    }
}
