use imagegrid_storage::export::{Format, Guard};
use imagegrid_storage::project::{Access, Error, Project};
use serde_json::Value;
use std::{ffi::OsString, path::Path};

pub fn run(args: &[OsString]) -> Result<Value, Error> {
    let invalid = || {
        Error::InvalidInput(
            "Expected export DIR SELECTION RIBBON DEST [--originals | --list] [--presentation] or portable DIR DEST or history DIR ITEM DEST or restore-history ARCHIVE DEST".into(),
        )
    };
    match args {
        [op, dir, item, dest] if op == "history" => {
            Project::open(Path::new(dir), Access::ReadOnly)?.history_checked(
                Path::new(dest),
                item.to_str().ok_or_else(invalid)?,
                &Guard::default(),
            )
        }
        [op, dir, dest] if op == "restore-history" => {
            Project::restore_history(Path::new(dir), Path::new(dest))
        }
        [op, dir, dest] if op == "portable" => {
            Project::open(Path::new(dir), Access::ReadOnly)?.portable(Path::new(dest))
        }
        [op, dir, sel, ribbon, dest, rest @ ..]
            if op == "export"
                && rest
                    .iter()
                    .all(|f| f == "--originals" || f == "--list" || f == "--presentation")
                && rest.iter().collect::<std::collections::HashSet<_>>().len() == rest.len() =>
        {
            let mode = match (
                rest.iter().any(|f| f == "--list"),
                rest.iter().any(|f| f == "--originals"),
            ) {
                (true, true) => return Err(invalid()),
                (true, false) => Format::List,
                (false, true) => Format::Originals,
                _ => Format::Png,
            };
            Project::open(Path::new(dir), Access::ReadOnly)?.deliver(
                sel.to_str().ok_or_else(invalid)?,
                ribbon.to_str().ok_or_else(invalid)?,
                Path::new(dest),
                mode,
                rest.iter().any(|f| f == "--presentation"),
                &Guard::default(),
            )
        }
        _ => Err(invalid()),
    }
}
