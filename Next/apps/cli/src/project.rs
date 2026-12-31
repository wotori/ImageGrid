//! Keep project metadata actions distinct from the in-memory review exercise.
use imagegrid_storage::project::{Access, Error, Metadata, Project};
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

pub(super) fn action(args: &[OsString]) -> Option<Result<Metadata, Error>> {
    match args {
        [op, dir, id, title] if op == "create" => {
            let id = id.to_str()?;
            let title = title.to_str()?;
            Some(Project::create(Path::new(dir), id, title).and_then(|db| db.metadata()))
        }
        [op, dir] if op == "info" => {
            Some(Project::open(Path::new(dir), Access::ReadOnly).and_then(|db| db.metadata()))
        }
        [op, dir, rev, title] if op == "rename" => {
            let expected = rev.to_str()?.parse::<u64>().ok()?;
            let title = title.to_str()?;
            Some(
                Project::open(Path::new(dir), Access::ReadWrite).and_then(|mut db| {
                    if let Some(copy) = db.backup_path() {
                        eprintln!(
                            "Schema upgraded. Recovery copy: {:?}",
                            copy.file_name().unwrap()
                        );
                    }
                    db.rename(expected, title)
                }),
            )
        }
        _ => None,
    }
}

pub fn run(args: &[OsString]) -> ExitCode {
    match action(args) {
        None => {
            eprintln!("Expected project create DIR ID TITLE, info DIR or rename DIR REV TITLE.");
            ExitCode::from(2)
        }
        Some(Ok(info)) => {
            println!(
                "id={:?} title={:?} revision={} schema={}",
                info.id, info.title, info.revision, info.schema
            );
            ExitCode::SUCCESS
        }
        Some(Err(error)) => {
            match error {
                Error::Io(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    eprintln!("Destination already exists. Preserve it and choose a new location.")
                }
                Error::Io(e) => eprintln!("Project I/O failed ({:?}).", e.kind()),
                Error::UnsupportedSchema(v) => eprintln!("Unsupported project schema {v}."),
                Error::InvalidInput(message) => eprintln!("{message}"),
                Error::DamagedBlob => eprintln!("Original failed verification."),
                Error::CommandConflict => eprintln!("Conflicting command ID."),
                Error::Import(issues) => eprintln!("Import failed ({issues:?})."),
                Error::Missing => eprintln!("Unknown ID."),
                Error::InvalidProject => {
                    eprintln!("Expected a valid ImageGrid Next project and nonempty ID.")
                }
                Error::InvalidBackup => {
                    eprintln!("Recovery copy failed verification. Upgrade stopped.")
                }
                Error::UnsafePath => {
                    eprintln!("Project path is linked or has the wrong file type.")
                }
                Error::ReadOnly => eprintln!("Project is read-only."),
                Error::RevisionExhausted => eprintln!("Project revision limit reached."),
                Error::Sql(e) => {
                    eprintln!("SQLite operation failed ({:?}).", e.sqlite_error_code())
                }
                Error::Conflict { current } => {
                    eprintln!(
                        "Revision conflict. Current revision is {current}. Read the project before retrying."
                    );
                    return ExitCode::from(3);
                }
            }
            ExitCode::FAILURE
        }
    }
}
