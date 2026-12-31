//! Expand user choices once, in explicit order and sorted depth-first directory order.
use super::{Error, Problem};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const MAX_ENTRIES: usize = 100_000;
pub struct Plan {
    pub files: Vec<PathBuf>,
    pub skipped: usize,
    pub unsupported: Vec<String>,
}

#[derive(Default)]
struct Walk {
    visited: HashSet<PathBuf>,
    files: Vec<PathBuf>,
    skipped: usize,
    entries: usize,
    issues: Vec<Problem>,
    unsupported: Vec<String>,
}

pub(super) fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

impl Plan {
    pub fn scan(paths: &[PathBuf]) -> Result<Self, Error> {
        Self::walk(paths, false, &|| false)
    }
    pub(super) fn walk(
        paths: &[PathBuf],
        preview: bool,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self, Error> {
        if paths.is_empty() {
            return Err(Error::InvalidInput("Select a file or directory".into()));
        }
        let mut walk = Walk::default();
        for path in paths {
            walk.collect(path, 0, preview, cancelled)?;
        }
        if !walk.issues.is_empty() {
            return Err(Error::Import(walk.issues));
        }
        Ok(Plan {
            files: walk.files,
            skipped: walk.skipped,
            unsupported: walk.unsupported,
        })
    }
}

impl Walk {
    fn collect(
        &mut self,
        path: &Path,
        depth: usize,
        preview: bool,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), Error> {
        super::checkpoint(cancelled)?;
        self.entries += 1;
        if self.entries > MAX_ENTRIES || depth > 64 {
            return Err(Error::InvalidInput("Import tree too large or deep".into()));
        }
        let stat = match fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) => {
                self.issues.push(Problem::new(
                    path,
                    format!("Cannot inspect file ({:?})", e.kind()),
                ));
                return Ok(());
            }
        };
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if stat.is_symlink()
            || (depth > 0 && name.starts_with('.'))
            || (stat.is_dir()
                && (matches!(
                    name.as_str(),
                    "node_modules" | ".git" | ".imagegrid" | ".trash" | "target" | "__macosx"
                ) || path.join(crate::project::DATABASE).try_exists()?))
        {
            self.skipped += 1;
            return Ok(());
        }
        let full = path.canonicalize()?;
        if !self.visited.insert(full.clone()) {
            self.skipped += 1;
            return Ok(());
        }
        if stat.is_dir() {
            if full.parent().is_none() {
                return Err(Error::InvalidInput(
                    "Select a folder below the filesystem root".into(),
                ));
            }
            let mut children = fs::read_dir(path)?
                .take(MAX_ENTRIES + 1)
                .map(|d| d.map(|e| e.path()))
                .collect::<Result<Vec<_>, _>>()?;
            if children.len() > MAX_ENTRIES - self.entries {
                return Err(Error::InvalidInput("Too many files".into()));
            }
            children.sort();
            for entry in children {
                self.collect(&entry, depth + 1, preview, cancelled)?;
            }
        } else if stat.is_file()
            && matches!(extension(path).as_str(), "png" | "jpg" | "jpeg" | "json")
        {
            self.files.push(full);
        } else if depth == 0 && !preview {
            self.issues.push(Problem::new(
                path,
                "Expected JPEG, PNG or a JSON transcript",
            ));
        } else {
            self.unsupported.push(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            );
            self.skipped += 1;
        }
        Ok(())
    }
}
