//! A delivery is public, a portable project is private. Both are published
//! only after a consistent read, complete verification and a no-replace rename.
use crate::{
    blobs,
    project::{Access, DATABASE, Error, Project, SCHEMA, metadata},
    session,
};
use imagegrid_core::model::RibbonId;
use imagegrid_media::decode;
use rusqlite::{Connection, params_from_iter, types::Value as Field};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};
use uuid::Uuid;

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn publish(src: &Path, dest: &Path) -> Result<(), Error> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, src, CWD, dest, RenameFlags::NOREPLACE).map_err(io::Error::from)?;
    Ok(())
}
#[cfg(windows)]
fn publish(src: &Path, dest: &Path) -> Result<(), Error> {
    // Windows directory moves fail if the target already exists.
    fs::rename(src, dest)?;
    Ok(())
}
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn publish(_src: &Path, _dest: &Path) -> Result<(), Error> {
    Err(Error::InvalidInput(
        "Exclusive directory publication unavailable".into(),
    ))
}

pub(crate) fn write_verified(path: &Path, data: &[u8]) -> Result<String, Error> {
    let mut file = File::create_new(path)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    let digest = blobs::hex(&Sha256::digest(data));
    if blobs::copy(File::open(path)?, io::sink())?.digest != digest {
        return Err(Error::DamagedBlob);
    }
    Ok(digest)
}

/// A single, exclusive publication point follows all verification and staging.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Writing,
    Publish,
}
pub struct Guard<'a> {
    pub revision: Option<u64>,
    pub proceed: &'a dyn Fn(Step) -> bool,
}
impl Default for Guard<'_> {
    fn default() -> Self {
        Self {
            revision: None,
            proceed: &|_| true,
        }
    }
}
impl Guard<'_> {
    fn check(&self, step: Step) -> Result<(), Error> {
        if !(self.proceed)(step) {
            return Err(io::Error::from(io::ErrorKind::Interrupted).into());
        }
        Ok(())
    }
    fn start(&self, current: u64) -> Result<(), Error> {
        if self.revision.is_some_and(|r| r != current) {
            return Err(Error::Conflict { current });
        }
        self.check(Step::Writing)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    List,
    Png,
    Originals,
}

#[derive(serde::Serialize, Debug)]
pub struct Preview {
    pub count: i64,
    pub missing: usize,
    pub photos: i64,
}

pub(crate) fn stage(
    dest: &Path,
    guard: &Guard<'_>,
    build: impl FnOnce(&Path) -> Result<Value, Error>,
) -> Result<Value, Error> {
    let name = dest.file_name().ok_or(Error::UnsafePath)?;
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.symlink_metadata()?.is_dir() {
        return Err(Error::UnsafePath);
    }
    let parent = parent.canonicalize()?;
    for ancestor in parent.ancestors() {
        // Check at the point of staging as well as during Classic preview.
        // A selected source may have moved or been reached via an alias.
        if ancestor.join(".ImageGrid").try_exists()?
            || ancestor.join(DATABASE).try_exists()?
            || ancestor.join(crate::archive::CATALOG).try_exists()?
        {
            return Err(Error::UnsafePath);
        }
    }
    let dest = parent.join(name);
    match dest.symlink_metadata() {
        Ok(_) => return Err(io::Error::from(io::ErrorKind::AlreadyExists).into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    let temp = tempfile::Builder::new()
        .prefix(".ig-export-")
        .tempdir_in(&parent)?;
    let payload = temp.path().join("payload");
    let manifest = build(&payload)?;
    let data = serde_json::to_vec_pretty(&manifest).map_err(|_| Error::InvalidProject)?;
    crate::archive::check_text(&data)?;
    write_verified(&payload.join("manifest.json"), &data)?;
    #[cfg(unix)]
    File::open(&payload)?.sync_all()?;
    guard.check(Step::Publish)?;
    publish(&payload, &dest)?;
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    Ok(manifest)
}

impl Project {
    /// None selects the complete private project. Count missing *sources*
    /// once, even when several selected quotes belong to one transcript.
    pub fn export_preview(
        &self,
        selection: Option<&str>,
        guard: &Guard<'_>,
    ) -> Result<Preview, Error> {
        let tx = self.db.unchecked_transaction()?;
        guard.start(metadata(&tx)?.revision)?;
        if let Some(id) = selection
            && !tx
                .prepare("SELECT 1 FROM selections WHERE id=?1")?
                .exists([id])?
        {
            return Err(Error::Missing);
        }
        let mut query = tx.prepare(
            "SELECT s.id,count(i.id),count(i.id)-count(i.start_ms)
            FROM sources s LEFT JOIN items i ON i.source_id=s.id
            LEFT JOIN placements p ON p.item_id=i.id AND p.selection_id=?1
            WHERE ?1 IS NULL OR p.ribbon_id='final' GROUP BY s.id",
        )?;
        let mut rows = query.query([selection])?;
        let mut result = Preview {
            count: 0,
            missing: 0,
            photos: 0,
        };
        while let Some(row) = rows.next()? {
            guard.check(Step::Writing)?;
            result.count += row.get::<_, i64>(1)?;
            result.photos += row.get::<_, i64>(2)?;
            match self.original(&row.get::<_, String>(0)?) {
                Ok(_) => {}
                Err(Error::Missing | Error::DamagedBlob | Error::UnsafePath | Error::Io(_)) => {
                    result.missing += 1
                }
                Err(err) => return Err(err),
            }
        }
        Ok(result)
    }

    pub fn export_ribbon(
        &self,
        selection: &str,
        ribbon: &str,
        dest: &Path,
        originals: bool,
    ) -> Result<Value, Error> {
        self.deliver(
            selection,
            ribbon,
            dest,
            if originals {
                Format::Originals
            } else {
                Format::Png
            },
            false,
            &Guard::default(),
        )
    }
    pub fn deliver(
        &self,
        selection: &str,
        ribbon: &str,
        dest: &Path,
        format: Format,
        presentation: bool,
        guard: &Guard<'_>,
    ) -> Result<Value, Error> {
        let tx = self.db.unchecked_transaction()?;
        let meta = metadata(&tx)?;
        guard.start(meta.revision)?;
        let originals = format == Format::Originals;
        let s = session::load(&tx, &meta.id, selection)?;
        let ribbon = RibbonId::new(ribbon)?;
        let members = if presentation {
            s.presentation(&ribbon)?
        } else {
            s.items(&ribbon)?.cloned().collect()
        };
        if members.is_empty() {
            return Err(Error::InvalidInput("Ribbon is empty".into()));
        }
        stage(dest, guard, |folder| {
            fs::create_dir(folder)?;
            let mut rows = Vec::new();
            let mut checked = HashSet::new();
            let mut details = tx.prepare(
                "SELECT i.source_id,i.start_ms,i.end_ms,d.title,d.body
                FROM items i JOIN item_details d ON d.item_id=i.id WHERE i.id=?1",
            )?;
            for item in &members {
                guard.check(Step::Writing)?;
                let pos = s.sequence().position(item).ok_or(Error::InvalidProject)? + 1;
                let mut query = details.query([item.as_str()])?;
                let row = query.next()?.ok_or(Error::InvalidProject)?;
                let source: String = row.get(0)?;
                let mut entry = json!({"id":item,"position":pos});
                if let Some(start) = row.get::<_, Option<i64>>(1)? {
                    if checked.insert(source.clone()) {
                        self.original(&source)?;
                    }
                    entry["startMs"] = json!(start);
                    entry["endMs"] = json!(row.get::<_, i64>(2)?);
                    entry["title"] = json!(row.get::<_, String>(3)?);
                    entry["text"] = json!(row.get::<_, String>(4)?);
                } else if format == Format::List {
                    if checked.insert(source.clone()) {
                        self.original(&source)?;
                    }
                } else {
                    let mut data = Vec::new();
                    self.original(&source)?
                        .take(decode::MAX_BYTES as u64 + 1)
                        .read_to_end(&mut data)?;
                    if data.len() > decode::MAX_BYTES {
                        return Err(Error::DamagedBlob);
                    }
                    let format = decode::format(&data).map_err(|_| Error::DamagedBlob)?;
                    let ext = if originals && format == decode::Format::Jpeg {
                        "jpg"
                    } else {
                        "png"
                    };
                    if !originals {
                        let image = decode::with_rotation(
                            data.into(),
                            format,
                            self.rotation(item.as_str())?,
                        )
                        .map(|pair| pair.0)
                        .map_err(|_| Error::DamagedBlob)?;
                        data = decode::png(&image).map_err(|_| Error::DamagedBlob)?;
                    }
                    let name = format!("frame-{pos:06}.{ext}");
                    entry["sha256"] = json!(write_verified(&folder.join(&name), &data)?);
                    entry["file"] = json!(name);
                }
                rows.push(entry);
            }
            Ok(json!({"kind":"delivery","schema":1,"revision":meta.revision,"items":rows}))
        })
    }

    /// Build a fresh instance using a positive list of domain tables. This
    /// excludes caches, unknown tables, SQLite free pages and sidecar files.
    pub fn portable(&self, dest: &Path) -> Result<Value, Error> {
        self.portable_checked(dest, &Guard::default())
    }
    pub fn portable_checked(&self, dest: &Path, guard: &Guard<'_>) -> Result<Value, Error> {
        self.private_copy(dest, guard, None)
    }
    pub fn history_checked(
        &self,
        dest: &Path,
        focus: &str,
        guard: &Guard<'_>,
    ) -> Result<Value, Error> {
        self.private_copy(dest, guard, Some(focus))
    }
    fn private_copy(
        &self,
        dest: &Path,
        guard: &Guard<'_>,
        focus: Option<&str>,
    ) -> Result<Value, Error> {
        let tx = self.db.unchecked_transaction()?;
        let meta = metadata(&tx)?;
        guard.start(meta.revision)?;
        crate::archive::check_text(meta.title.as_bytes())?;
        if meta.schema != SCHEMA {
            return Err(Error::UnsupportedSchema(meta.schema));
        }
        // A catalog row can survive without an original relation in a
        // partially recovered project. A private copy must be self-contained.
        if tx
            .prepare(
                "SELECT 1 FROM sources s LEFT JOIN originals o ON o.source_id=s.id
          WHERE o.source_id IS NULL",
            )?
            .exists([])?
        {
            return Err(Error::DamagedBlob);
        }
        let id = Uuid::new_v4().to_string();
        stage(dest, guard, |folder| {
            let mut target = Project::create(folder, &id, &meta.title)?;
            let mut objects = tx.prepare("SELECT digest,bytes FROM blobs ORDER BY digest")?;
            let mut rows = objects.query([])?;
            let mut files = Vec::new();
            while let Some(row) = rows.next()? {
                guard.check(Step::Writing)?;
                let blob = blobs::Blob {
                    digest: row.get(0)?,
                    bytes: row
                        .get::<_, i64>(1)?
                        .try_into()
                        .map_err(|_| Error::DamagedBlob)?,
                };
                if target.publish(blobs::verified(&self.root, &blob)?)? != blob {
                    return Err(Error::DamagedBlob);
                }
                files.push(json!({"file":format!("objects/{}",blob.digest),"sha256":blob.digest,"bytes":blob.bytes}));
            }
            let copy = target.write_tx()?;
            copy.execute("DELETE FROM sequences WHERE id='main'", [])?;
            for table in [
                "sources",
                "items",
                "sequences",
                "sequence_items",
                "selections",
                "ribbons",
                "placements",
                "annotations",
                "presentation",
                "canvases",
                "briefs",
                "notebook",
                "active_view",
                "command_receipts",
                "selection_history",
                "blobs",
                "originals",
                "imports",
                "imported_sources",
                "item_details",
                "runs",
                "run_refs",
                "slots",
                "run_events",
                "approvals",
                "charges",
                "classic_import",
                "classic_images",
                "external_works",
                "external_placements",
            ] {
                copy_rows(&tx, &copy, table, guard)?;
            }
            copy.execute("UPDATE project SET revision=?1", [meta.revision as i64])?;
            copy.execute("UPDATE runs SET historical=1", [])?;
            crate::creative::rebind(&copy, &id)?;
            crate::canvas::validate_copy(&copy)?;
            copy.commit()?;
            drop(target);
            let restored = Project::open(folder, Access::ReadOnly)?;
            if restored.verify_originals()? != files.len() {
                return Err(Error::InvalidProject);
            }
            for sel in restored.selections()? {
                guard.check(Step::Writing)?;
                restored.snapshot(&sel.id)?;
            }
            let database = blobs::copy(File::open(folder.join(DATABASE))?, io::sink())?;
            if let Some(item) = focus {
                return crate::archive::seal(restored, folder, item, files, database);
            }
            Ok(
                json!({"kind":"portable","schema":meta.schema,"revision":meta.revision,
                "origin":meta.id,"id":id,"database":DATABASE,"sha256":database.digest,"objects":files}),
            )
        })
    }
}

// Both databases have the same schema. SQL identifiers come only from the
// static allowlist above. Old command receipts retain their origin project ID,
// so a delayed retry from the original instance cannot edit the restored one.
fn copy_rows(
    from: &Connection,
    to: &Connection,
    table: &str,
    guard: &Guard<'_>,
) -> Result<(), Error> {
    let mut query = from.prepare(&format!("SELECT * FROM {table}"))?;
    let count = query.column_count();
    let marks = vec!["?"; count].join(",");
    let mut insert = to.prepare(&format!("INSERT INTO {table} VALUES({marks})"))?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        guard.check(Step::Writing)?;
        let fields = (0..count)
            .map(|i| row.get::<_, Field>(i))
            .collect::<Result<Vec<_>, _>>()?;
        for value in &fields {
            match value {
                Field::Text(t) => crate::archive::check_text(t.as_bytes())?,
                Field::Blob(raw) => crate::archive::check_text(raw)?,
                _ => {}
            }
        }
        insert.execute(params_from_iter(fields))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn collision_after_staging_never_replaces_even_an_empty_folder() {
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join("taken");
        let err = stage(&dest, &Guard::default(), |payload| {
            fs::create_dir(payload)?;
            fs::create_dir(&dest)?;
            Ok(json!({}))
        });
        assert!(err.is_err());
        assert_eq!(fs::read_dir(dest).unwrap().count(), 0);
    }
    #[test]
    fn cannot_claim_a_portable_copy_for_a_source_without_an_object() {
        let root = tempfile::tempdir().unwrap();
        let db = Project::create(&root.path().join("p"), "p", "test").unwrap();
        db.db
            .execute("INSERT INTO sources(id) VALUES('missing')", [])
            .unwrap();
        let dest = root.path().join("copy");
        assert!(matches!(db.portable(&dest), Err(Error::DamagedBlob)));
        assert!(!dest.exists());
    }
    #[test]
    fn full_disk_during_build_does_not_publish() {
        let root = tempfile::tempdir().unwrap();
        assert!(
            stage(&root.path().join("out"), &Guard::default(), |folder| {
                fs::create_dir(folder)?;
                fs::write(folder.join("partial"), b"partial")?;
                Err(io::Error::from(io::ErrorKind::StorageFull).into())
            })
            .is_err()
        );
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }
}
