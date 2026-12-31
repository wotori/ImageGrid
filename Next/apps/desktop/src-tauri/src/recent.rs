use imagegrid_storage::project::{Access, Project};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Serialize)]
struct Recent {
    path: PathBuf,
    project: String,
    title: String,
}

fn read(dir: &Path) -> Option<Recent> {
    serde_json::from_slice(&std::fs::read(dir.join("recent.json")).ok()?).ok()
}

pub fn title(dir: &Path) -> Option<String> {
    read(dir).map(|r| r.title)
}

pub fn resolve(dir: &Path) -> Option<PathBuf> {
    let recent = read(dir)?;
    if recent.path.canonicalize().ok()? != recent.path {
        return None;
    }
    let p = Project::open(&recent.path, Access::ReadOnly).ok()?;
    (p.metadata().ok()?.id == recent.project).then_some(recent.path)
}

pub fn remember(dir: &Path, path: &Path, project: String, title: String) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(
        &mut tmp,
        &Recent {
            path: path.canonicalize()?,
            project,
            title,
        },
    )?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join("recent.json"))?;
    Ok(())
}

#[test]
fn remembered_project_must_match() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join("project");
    drop(Project::create(&path, "a", "Title").unwrap());
    remember(dir, &path, "a".into(), "Title".into()).unwrap();
    assert_eq!(title(dir).as_deref(), Some("Title"));
    assert_eq!(resolve(dir), Some(path.canonicalize().unwrap()));
    std::fs::rename(&path, dir.join("moved")).unwrap();
    drop(Project::create(&path, "b", "Other").unwrap());
    assert!(resolve(dir).is_none());
}
