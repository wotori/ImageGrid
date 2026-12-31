use imagegrid_storage::project::{Access, Error, Project};
use serde_json::Value;
use std::{ffi::OsString, path::Path};

pub fn run(args: &[OsString]) -> Result<Value, Error> {
    let invalid = || {
        Error::InvalidInput(
            "Expected export DIR SELECTION RIBBON DEST [--originals] [--presentation] or portable DIR DEST".into(),
        )
    };
    match args {
        [op, dir, dest] if op == "portable" => {
            Project::open(Path::new(dir), Access::ReadOnly)?.portable(Path::new(dest))
        }
        [op, dir, sel, ribbon, dest, rest @ ..]
            if op == "export"
                && rest
                    .iter()
                    .all(|f| f == "--originals" || f == "--presentation")
                && rest.iter().collect::<std::collections::HashSet<_>>().len() == rest.len() =>
        {
            Project::open(Path::new(dir), Access::ReadOnly)?.export_ordered(
                sel.to_str().ok_or_else(invalid)?,
                ribbon.to_str().ok_or_else(invalid)?,
                Path::new(dest),
                rest.iter().any(|f| f == "--originals"),
                rest.iter().any(|f| f == "--presentation"),
            )
        }
        _ => Err(invalid()),
    }
}
