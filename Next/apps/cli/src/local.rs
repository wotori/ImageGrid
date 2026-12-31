//! JSON commands for persistent projects. Neither the CLI nor a future window
//! should maintain its own history, placement rules or source order.
use imagegrid_core::{
    commands::{Command, Operation},
    model::{CommandId, ItemId, ProjectId, RibbonId, SelectionId},
    navigation::{Navigator, Step},
};
use imagegrid_storage::project::{Access, Error, Project};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

fn usage() -> Error {
    Error::InvalidInput("Invalid arguments. Try imagegrid-next --help.".into())
}
fn text(s: &OsString) -> Result<&str, Error> {
    s.to_str()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(usage)
}
fn item(s: &OsString) -> Result<ItemId, Error> {
    ItemId::new(text(s)?).map_err(|_| usage())
}
fn reader(dir: &OsString) -> Result<Project, Error> {
    Project::open(Path::new(dir), Access::ReadOnly)
}
fn writer(dir: &OsString) -> Result<Project, Error> {
    Project::open(Path::new(dir), Access::ReadWrite)
}

fn neighbors(p: Project, id: &str, item: ItemId) -> Result<Value, Error> {
    let s = p.snapshot(id)?;
    let mut nav = Navigator::new(&s.selection, s.revision);
    if !nav.focus_on(&item) {
        return Err(Error::Missing);
    }
    let mut adjacent = |step| {
        nav.focus_on(&item);
        nav.step_ribbon(step).then(|| nav.focus()).flatten()
    };
    let ribbon = [adjacent(Step::Previous), adjacent(Step::Next)];
    nav.focus_on(&item);
    let source = [
        nav.source_neighbor(Step::Previous),
        nav.source_neighbor(Step::Next),
    ];
    Ok(json!({"revision":s.revision,"selection":id,"item":item,"source":source,"ribbon":ribbon}))
}

fn show(p: Project, id: &str) -> Result<Value, Error> {
    let s = p.snapshot(id)?;
    let mut ribbons = serde_json::Map::new();
    for r in s.selection.ribbons() {
        ribbons.insert(
            r.id.as_str().into(),
            json!(s.selection.items(&r.id)?.collect::<Vec<_>>()),
        );
    }
    Ok(
        json!({"revision":s.revision,"selection":id,"focus":s.selection.focus(),"base":s.selection.base(),"ribbons":ribbons}),
    )
}

fn edit(args: &[OsString], request: Option<(&str, u64)>) -> Result<Value, Error> {
    let (dir, selection, operation) = match args {
        [op, dir, s, target, ids @ ..] if op == "move" && !ids.is_empty() => (
            dir,
            text(s)?,
            Operation::Move {
                target: RibbonId::new(text(target)?)?,
                items: ids.iter().map(item).collect::<Result<Vec<_>, _>>()?,
            },
        ),
        [op, dir, s] if op == "undo" => (dir, text(s)?, Operation::Undo),
        [op, dir, s] if op == "redo" => (dir, text(s)?, Operation::Redo),
        _ => return Err(usage()),
    };
    let mut p = writer(dir)?;
    let meta = p.metadata()?;
    let (id, expected_revision) = if let Some((id, rev)) = request {
        (CommandId::new(id)?, rev)
    } else {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| usage())?
            .as_nanos();
        (
            CommandId::new(&format!("cli-{}-{now}", std::process::id()))?,
            meta.revision,
        )
    };
    let result = p.execute(Command {
        project: ProjectId::new(&meta.id)?,
        selection: SelectionId::new(selection)?,
        id,
        expected_revision,
        operation,
    })?;
    Ok(json!({"receipt":result.receipt,"replayed":result.replayed}))
}

fn dispatch(args: &[OsString]) -> Result<Value, Error> {
    match args {
        [op, ..] if op == "export" || op == "portable" => super::export::run(args),
        [op, rest @ ..] if op == "project" => {
            let m = super::project::action(rest).ok_or_else(usage)??;
            Ok(json!({"id":m.id,"title":m.title,"revision":m.revision,"schema":m.schema}))
        }
        [op, dir, operation, paths @ ..] if op == "import" && !paths.is_empty() => {
            let name = text(operation)?;
            let paths = paths.iter().map(PathBuf::from).collect::<Vec<_>>();
            Ok(json!(writer(dir)?.import(name, &paths)?))
        }
        [op, dir] if op == "items" => Ok(json!({"items":reader(dir)?.items()?})),
        [op, action, dir] if op == "selection" && action == "list" => {
            Ok(json!({"selections":reader(dir)?.selections()?}))
        }
        [op, action, dir, id, rest @ ..]
            if op == "selection" && action == "create" && rest.len() <= 1 =>
        {
            let id = text(id)?;
            let name = rest.first().map(text).transpose()?.unwrap_or(id);
            let mut p = writer(dir)?;
            let revision = p.create_selection(p.metadata()?.revision, id, name)?;
            Ok(json!({"selection":id,"revision":revision}))
        }
        [op, dir, id, rest @ ..] if op == "focus" && rest.len() <= 1 => {
            let id = text(id)?;
            let item = rest.first().map(text).transpose()?;
            let mut p = writer(dir)?;
            let revision = p.metadata()?.revision;
            p.focus(revision, id, item)?;
            Ok(json!({"selection":id,"revision":revision}))
        }
        [op, dir, id] if op == "show" => show(reader(dir)?, text(id)?),
        [op, dir, id, i] if op == "neighbors" => neighbors(reader(dir)?, text(id)?, item(i)?),
        [op, dir] if op == "verify" => {
            let p = reader(dir)?;
            Ok(json!({"verified":p.verify_originals()?,"unreferenced":p.unreferenced()?}))
        }
        [a, id, b, rev, rest @ ..] if a == "--id" && b == "--revision" => edit(
            rest,
            Some((text(id)?, text(rev)?.parse().map_err(|_| usage())?)),
        ),
        _ => edit(args, None),
    }
}

pub fn run(args: &[OsString]) -> ExitCode {
    match dispatch(args) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            let (code, detail) = match err {
                Error::Conflict { current } => {
                    (3, json!({"error":"revision_conflict","current":current}))
                }
                Error::CommandConflict => (3, json!({"error":"id_conflict"})),
                Error::Missing => (4, json!({"error":"unknown_id"})),
                Error::InvalidInput(message) => {
                    (2, json!({"error":"invalid_input","message":message}))
                }
                Error::Import(issues) => (5, json!({"error":"import_failed","issues":issues})),
                Error::Io(e) => (1, json!({"error":"io","kind":format!("{:?}",e.kind())})),
                Error::Sql(e) => (
                    1,
                    json!({"error":"sqlite","kind":format!("{:?}",e.sqlite_error_code())}),
                ),
                Error::InvalidProject => (1, json!({"error":"invalid_project"})),
                Error::InvalidBackup => (1, json!({"error":"invalid_backup"})),
                Error::DamagedBlob => (1, json!({"error":"damaged_original"})),
                Error::UnsupportedSchema(v) => {
                    (1, json!({"error":"unsupported_schema","schema":v}))
                }
                Error::UnsafePath => (1, json!({"error":"unsafe_path"})),
                Error::ReadOnly => (1, json!({"error":"read_only"})),
                Error::RevisionExhausted => (1, json!({"error":"revision_limit"})),
            };
            eprintln!("{detail}");
            ExitCode::from(code)
        }
    }
}
