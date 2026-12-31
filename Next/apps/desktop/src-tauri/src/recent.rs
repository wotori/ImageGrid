use imagegrid_storage::project::{Access, Project};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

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

// The OS can block while checking access to a protected or offline
// directory. Only the read-only identity check runs in this thread. A late
// reply cannot install a session or supersede a subsequent folder choice.
fn probe(
    timeout: Duration,
    check: impl FnOnce() -> Option<PathBuf> + Send + 'static,
) -> Option<PathBuf> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("recent-project".into())
        .spawn(move || {
            let _ = tx.send(check());
        })
        .ok()?;
    rx.recv_timeout(timeout).ok().flatten()
}

pub fn resolve(dir: &Path) -> Option<PathBuf> {
    static ACTIVE: Mutex<()> = Mutex::new(());
    let dir = dir.to_owned();
    probe(Duration::from_secs(5), move || {
        // Repeated clicks must never accumulate blocked filesystem calls.
        let _guard = ACTIVE.try_lock().ok()?;
        resolve_readonly(&dir)
    })
}

fn resolve_readonly(dir: &Path) -> Option<PathBuf> {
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

#[test]
fn a_blocked_recent_probe_cannot_return_a_late_path() {
    let (allow, wait) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    let result = probe(Duration::from_millis(20), move || {
        wait.recv().unwrap();
        done.send(()).unwrap();
        Some(PathBuf::from("late"))
    });
    assert!(result.is_none());
    allow.send(()).unwrap();
    finished.recv_timeout(Duration::from_secs(5)).unwrap();
}
