use imagegrid_storage::{
    classic::{Index, preview},
    project::{Access, Error, Project},
};
use serde_json::{Value, json};
use std::{ffi::OsString, path::Path};
pub fn run(args: &[OsString]) -> Result<Value, Error> {
    let usage = || Error::InvalidInput("Expected classic revisions|preview|import|source".into());
    let [op, path, rest @ ..] = args else {
        return Err(usage());
    };
    let path = Path::new(path);
    if op == "source" && rest.is_empty() {
        return Project::open(path, Access::ReadOnly)?.classic_snapshot();
    }
    let index = Index::open(path).map_err(Error::InvalidInput)?;
    match rest {
        [] if op == "revisions" => {
            Ok(json!({"revisions":index.revisions().map_err(Error::InvalidInput)?}))
        }
        [date] if op == "preview" => Ok(preview(
            &index
                .read(date.to_str().ok_or_else(usage)?)
                .map_err(Error::InvalidInput)?,
        )),
        [date, dest] if op == "import" => Project::import_classic(
            &index,
            date.to_str().ok_or_else(usage)?,
            None,
            Path::new(dest),
        ),
        _ => Err(usage()),
    }
}
