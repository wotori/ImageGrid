//! An ordered batch becomes visible in one SQLite commit. Files may precede
//! the transaction and are discoverable via the unreferenced object inventory.
pub mod external;
mod input;
mod plan;
pub use plan::Plan;

use crate::{
    blobs::{self, Blob},
    project::{Error, Project, advance, metadata},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct Problem {
    pub file: String,
    pub message: String,
}
impl Problem {
    fn new(path: &Path, message: impl Into<String>) -> Self {
        Self {
            file: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            message: message.into(),
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    pub operation: String,
    pub revision: u64,
    pub added: Vec<String>,
    pub skipped_files: usize,
    pub replayed: bool,
}
struct Card {
    id: Option<String>,
    title: String,
    text: Option<String>,
    range: Option<(i64, i64)>,
}
struct Content {
    label: String,
    duration: Option<i64>,
    size: Option<(u32, u32)>,
    cards: Vec<Card>,
}
pub struct Batch {
    project: String,
    fingerprint: String,
    prepared: Vec<Prepared>,
    skipped: usize,
    pub summary: Summary,
}
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub new_items: usize,
    pub repeated: usize,
    pub skipped: usize,
    pub unsupported: usize,
    pub unsupported_names: Vec<String>,
    pub files: Vec<String>,
}
fn checkpoint(cancelled: &dyn Fn() -> bool) -> Result<(), Error> {
    if cancelled() {
        return Err(Error::Io(std::io::ErrorKind::Interrupted.into()));
    }
    Ok(())
}

struct Prepared {
    path: PathBuf,
    source: String,
    name: String,
    blob: Blob,
    content: Content,
}

#[derive(Debug, Serialize)]
pub struct ItemInfo {
    pub id: String,
    pub source: String,
    pub label: String,
    pub title: String,
    pub text: Option<String>,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl Project {
    /// Source order is append-only. A later selection never changes this order.
    pub fn items(&self) -> Result<Vec<ItemInfo>, Error> {
        let mut stmt = self.db.prepare(
            "SELECT i.id,i.source_id,COALESCE(s.label,d.title),d.title,d.body,i.start_ms,i.end_ms,s.width,s.height
          FROM sequence_items q JOIN items i ON i.id=q.item_id
          JOIN item_details d ON d.item_id=i.id LEFT JOIN imported_sources s ON s.source_id=i.source_id
          WHERE q.sequence_id='main' ORDER BY q.ordinal",
        )?;
        Ok(stmt
            .query_map([], |r| {
                Ok(ItemInfo {
                    id: r.get(0)?,
                    source: r.get(1)?,
                    label: r.get(2)?,
                    title: r.get(3)?,
                    text: r.get(4)?,
                    start_ms: r.get(5)?,
                    end_ms: r.get(6)?,
                    width: r.get(7)?,
                    height: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?)
    }

    pub fn import(&mut self, operation: &str, paths: &[PathBuf]) -> Result<Report, Error> {
        self.writable()?;
        if operation.trim().is_empty() {
            return Err(Error::InvalidInput("Import ID is required".into()));
        }
        let batch = self.prepare_import(Plan::scan(paths)?, &|| false)?;
        self.commit_import(operation, batch, &|| false)
    }

    pub fn preview_import(
        &self,
        paths: &[PathBuf],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Batch, Error> {
        self.prepare_import(Plan::walk(paths, true, cancelled)?, cancelled)
    }

    fn prepare_import(&self, plan: Plan, cancelled: &dyn Fn() -> bool) -> Result<Batch, Error> {
        let mut prepared = Vec::new();
        let mut issues = Vec::new();
        let mut remaining = 32 * 1024 * 1024;
        let mut fingerprint = Sha256::new();
        let mut total = 0;
        for path in plan.files {
            checkpoint(cancelled)?;
            let (bytes, content) = match input::parse(&path, &mut remaining) {
                Ok(input) => input,
                Err(problem) => {
                    issues.push(Problem::new(&path, problem));
                    continue;
                }
            };
            total += content.cards.len();
            if total > 100_000 {
                return Err(Error::InvalidInput("Batch exceeds 100000 items".into()));
            }
            let blob = Blob {
                digest: blobs::hex(&Sha256::digest(&bytes)),
                bytes: bytes.len() as u64,
            };
            // Use an opaque origin key. Two files with identical bytes are two
            // sources. A changed file produces new cards without rewriting decisions.
            let mut hash = Sha256::new();
            hash.update(path.as_os_str().as_encoded_bytes());
            hash.update(blob.digest.as_bytes());
            let source = blobs::hex(&hash.finalize());
            fingerprint.update(source.as_bytes());
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            prepared.push(Prepared {
                path,
                source,
                name,
                blob,
                content,
            });
        }
        if !issues.is_empty() {
            return Err(Error::Import(issues));
        }
        let fingerprint = blobs::hex(&fingerprint.finalize());
        let mut existing = self
            .db
            .prepare("SELECT 1 FROM imported_sources WHERE source_id=?1")?;
        let mut repeated = 0;
        let mut files = Vec::new();
        for file in &prepared {
            checkpoint(cancelled)?;
            if existing.exists([&file.source])? {
                repeated += file.content.cards.len();
            }
            if files.len() < 32 {
                let folder = file
                    .path
                    .parent()
                    .and_then(Path::file_name)
                    .unwrap_or_default()
                    .to_string_lossy();
                files.push(format!("{folder}/{}", file.name));
            }
        }
        let summary = Summary {
            new_items: total - repeated,
            repeated,
            skipped: plan.skipped - plan.unsupported.len(),
            unsupported: plan.unsupported.len(),
            unsupported_names: plan.unsupported.into_iter().take(32).collect(),
            files,
        };
        Ok(Batch {
            project: self.metadata()?.id,
            prepared,
            fingerprint,
            skipped: plan.skipped,
            summary,
        })
    }

    pub fn commit_import(
        &mut self,
        operation: &str,
        batch: Batch,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Report, Error> {
        self.writable()?;
        if batch.project != self.metadata()?.id || operation.trim().is_empty() {
            return Err(Error::InvalidInput("Invalid import context".into()));
        }
        let Batch {
            prepared,
            fingerprint,
            skipped,
            ..
        } = batch;
        checkpoint(cancelled)?;
        // Detect a reused operation before publishing even one file. Check
        // again under the write lock in case another process won the race.
        let prior: Option<String> = self
            .db
            .query_row(
                "SELECT fingerprint FROM imports WHERE operation_id=?1",
                [operation],
                |r| r.get(0),
            )
            .optional()?;
        if prior.as_ref().is_some_and(|key| key != &fingerprint) {
            return Err(Error::CommandConflict);
        }
        self.publish_batch(&prepared, cancelled)?;
        checkpoint(cancelled)?;
        let tx = self.write_tx()?;
        let existing: Option<(String, Vec<u8>)> = tx
            .query_row(
                "SELECT fingerprint,report FROM imports WHERE operation_id=?1",
                [operation],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((key, receipt)) = existing {
            if key != fingerprint {
                return Err(Error::CommandConflict);
            }
            let mut report: Report =
                serde_json::from_slice(&receipt).map_err(|_| Error::InvalidProject)?;
            if report.operation != operation || report.revision > metadata(&tx)?.revision {
                return Err(Error::InvalidProject);
            }
            report.replayed = true;
            return Ok(report);
        }
        let mut report = Report {
            operation: operation.into(),
            added: Vec::new(),
            revision: metadata(&tx)?.revision,
            skipped_files: skipped,
            replayed: false,
        };
        let mut ordinal = crate::runs::next_ordinal(&tx)? - 1;
        for file in prepared {
            checkpoint(cancelled)?;
            let digest: Option<String> = tx
                .query_row(
                    "SELECT digest FROM originals JOIN imported_sources USING(source_id)
                 WHERE source_id=?1",
                    [&file.source],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(digest) = digest {
                if digest != file.blob.digest {
                    return Err(Error::InvalidProject);
                }
                report.skipped_files += 1;
                continue;
            }
            append(&tx, file, &mut report, &mut ordinal)?;
        }
        checkpoint(cancelled)?;
        if !report.added.is_empty() {
            report.revision = advance(&tx)?;
        }
        let data = serde_json::to_vec(&report).map_err(|_| Error::InvalidProject)?;
        tx.execute(
            "INSERT INTO imports VALUES(?1,?2,?3)",
            params![operation, fingerprint, data],
        )?;
        tx.commit()?;
        Ok(report)
    }

    fn publish_batch(&self, files: &[Prepared], cancelled: &dyn Fn() -> bool) -> Result<(), Error> {
        let mut verified = std::collections::HashSet::new();
        let mut known = self.db.prepare("SELECT 1 FROM blobs WHERE digest=?1")?;
        for file in files {
            checkpoint(cancelled)?;
            let expected = &file.blob;
            if !verified.insert(&expected.digest) {
                continue;
            }
            if known.exists([&expected.digest])? {
                blobs::verified(&self.root, expected)?;
                continue;
            }
            // Keep at most one file resident between validation and publication.
            // If the source changed, never associate the new bytes with old cards.
            let bytes = input::read_file(&file.path, expected.bytes as usize)
                .map_err(|message| Error::Import(vec![Problem::new(&file.path, message)]))?;
            if blobs::hex(&Sha256::digest(&bytes)) != expected.digest {
                return Err(Error::Import(vec![Problem::new(
                    &file.path,
                    "File changed during import",
                )]));
            }
            if self.publish(bytes.as_ref())? != *expected {
                return Err(Error::DamagedBlob);
            }
        }
        Ok(())
    }
}

fn append(
    db: &Connection,
    file: Prepared,
    report: &mut Report,
    ordinal: &mut i64,
) -> Result<(), Error> {
    let Prepared {
        path: _,
        source,
        name,
        blob,
        content,
    } = file;
    db.execute(
        "INSERT INTO sources VALUES(?1,?2)",
        params![source, content.duration],
    )?;
    blobs::register(db, &source, &name, &blob)?;
    db.execute(
        "INSERT INTO imported_sources VALUES(?1,?2,?3,?4,?5)",
        params![
            source,
            report.operation,
            content.label,
            content.size.map(|s| s.0),
            content.size.map(|s| s.1)
        ],
    )?;
    for (index, card) in content.cards.into_iter().enumerate() {
        let mut id = card.id.unwrap_or_else(|| format!("photo-{source}"));
        let mut exists = db.prepare("SELECT 1 FROM items WHERE id=?1")?;
        if exists.exists([&id])? {
            id = format!("{source}-{index}");
            let mut n = 0;
            while exists.exists([&id])? {
                n += 1;
                id = format!("{source}-{index}-{n}");
            }
        }
        *ordinal = ordinal.checked_add(1).ok_or(Error::InvalidProject)?;
        db.execute(
            "INSERT INTO items VALUES(?1,?2,?3,?4)",
            params![id, source, card.range.map(|r| r.0), card.range.map(|r| r.1)],
        )?;
        db.execute(
            "INSERT INTO item_details VALUES(?1,?2,?3)",
            params![id, card.title, card.text],
        )?;
        db.execute(
            "INSERT INTO sequence_items VALUES('main',?1,?2)",
            params![id, *ordinal],
        )?;
        db.execute("INSERT INTO placements SELECT id,'main',?1,'material' FROM selections WHERE sequence_id='main'",[&id])?;
        db.execute(
            "UPDATE selections SET focus_id=?1 WHERE sequence_id='main' AND focus_id IS NULL",
            [&id],
        )?;
        report.added.push(id);
    }
    Ok(())
}

impl Project {
    pub fn item_blob(&self, item: &str) -> Result<Blob, Error> {
        let (digest,bytes):(String,i64)=self.db.query_row(
            "SELECT digest,bytes FROM items JOIN originals USING(source_id) JOIN blobs USING(digest)
             WHERE items.id=?1",[item],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(Error::Missing)?;
        Ok(Blob {
            digest,
            bytes: bytes.try_into().map_err(|_| Error::InvalidProject)?,
        })
    }

    pub fn photo_bytes(&self, item: &str) -> Result<Vec<u8>, Error> {
        use std::io::Read;
        let expected = self.item_blob(item)?;
        if expected.bytes > imagegrid_media::decode::MAX_BYTES as u64 {
            return Err(Error::DamagedBlob);
        }
        let mut data = Vec::new();
        blobs::verified(&self.root, &expected)?
            .take(expected.bytes + 1)
            .read_to_end(&mut data)?;
        if blobs::hex(&Sha256::digest(&data)) != expected.digest {
            return Err(Error::DamagedBlob);
        }
        Ok(data)
    }

    /// Relinking may fill a missing digest but never replace an existing object.
    pub fn relink(&self, item: &str, path: &Path) -> Result<(), Error> {
        self.writable()?;
        let expected = self.item_blob(item)?;
        if expected.bytes > imagegrid_media::decode::MAX_BYTES as u64 {
            return Err(Error::DamagedBlob);
        }
        if !path.symlink_metadata()?.is_file() {
            return Err(Error::UnsafePath);
        }
        let data = input::read_file(&path.canonicalize()?, expected.bytes as usize)
            .map_err(|_| Error::DamagedBlob)?;
        if blobs::hex(&Sha256::digest(&data)) != expected.digest
            || self.publish(data.as_ref())? != expected
        {
            return Err(Error::DamagedBlob);
        }
        Ok(())
    }
}

impl Project {
    fn validated_image(&self, data: &[u8]) -> Result<(Blob, Content, &'static str), Error> {
        use std::io::Write;
        if data.is_empty() || data.len() > imagegrid_media::decode::MAX_BYTES {
            return Err(Error::DamagedBlob);
        }
        let suffix = match imagegrid_media::decode::format(data).map_err(|_| Error::DamagedBlob)? {
            imagegrid_media::decode::Format::Jpeg => ".jpg",
            imagegrid_media::decode::Format::Png => ".png",
        };
        let mut temp = tempfile::Builder::new()
            .suffix(suffix)
            .tempfile_in(std::env::temp_dir().canonicalize()?)?;
        temp.write_all(data)?;
        temp.flush()?;
        let (bytes, content) = input::parse(temp.path(), &mut 0).map_err(|_| Error::DamagedBlob)?;
        if &*bytes != data {
            return Err(Error::DamagedBlob);
        }
        let blob = self.publish(bytes.as_ref())?;
        Ok((blob, content, suffix))
    }
    /// Validate a staged result with the regular importer. Other runs can point
    /// at the same object but retain independent IDs, selections and lineage.
    pub fn ingest_result(
        &mut self,
        run: &str,
        n: u8,
        result: &imagegrid_providers::External<imagegrid_providers::ResultId>,
        data: &[u8],
    ) -> Result<String, Error> {
        use crate::{
            creative::encode,
            queue::{active, record},
        };
        use imagegrid_providers::mock;
        let valid = |state: &crate::runs::Run| -> Result<Option<String>, Error> {
            if state.snapshot.valid_guarded() {
                if result != &imagegrid_providers::simulation::result(run, n) {
                    return Err(Error::Missing);
                }
            } else if result.scope != mock::scope() || result.id.0 != mock::job_id(run, n) {
                return Err(Error::Missing);
            }
            let slot = state
                .slots
                .iter()
                .find(|s| s.number == n)
                .ok_or(Error::Missing)?;
            if slot.result.as_ref() != Some(&result.id.0) {
                return Err(Error::CommandConflict);
            }
            match slot.state.as_str() {
                "ready" => Ok(Some(slot.item.clone().ok_or(Error::InvalidProject)?)),
                "downloading" => Ok(None),
                _ => Err(Error::CommandConflict),
            }
        };
        if let Some(item) = valid(&active(&self.db, run)?)? {
            return Ok(item);
        }
        let (blob, mut content, suffix) = self.validated_image(data)?;
        let tx = self.write_tx()?;
        let series = active(&tx, run)?;
        if let Some(item) = valid(&series)? {
            return Ok(item);
        }
        let slot = series
            .slots
            .iter()
            .find(|s| s.number == n)
            .ok_or(Error::Missing)?;
        let label = format!("{}{n}", series.label);
        let source = result.id.0.clone();
        content.label = label.clone();
        content.cards[0].title = label.clone();
        content.cards[0].id = Some(source.clone());
        let mut report = Report {
            operation: source.clone(),
            revision: advance(&tx)?,
            added: vec![],
            skipped_files: 0,
            replayed: false,
        };
        let digest = blob.digest.clone();
        let mut ordinal = slot.ordinal - 1;
        append(
            &tx,
            Prepared {
                path: PathBuf::new(),
                source,
                name: format!("{label}{suffix}"),
                blob,
                content,
            },
            &mut report,
            &mut ordinal,
        )?;
        tx.execute(
            "INSERT INTO imports VALUES(?1,?2,?3)",
            params![report.operation, digest, encode(&report)?],
        )?;
        let item = report.added.remove(0);
        let actual = if series.snapshot.valid_guarded() {
            let bill = crate::billing::receipt(&tx, &series)?;
            let info = slot.actual.clone().ok_or(Error::InvalidProject)?;
            if info.credits.is_none()
                || info.credits != bill.charges[usize::from(n) - 1].spent.map(u64::from)
            {
                return Err(Error::InvalidProject);
            }
            info
        } else {
            imagegrid_creative::run::Actual {
                model: Some(series.snapshot.request.model),
                credits: Some(0),
                seed: None,
                adjusted_prompt: None,
            }
        };
        tx.execute(
            "UPDATE slots SET state='ready',item=?3,actual=?4 WHERE run=?1 AND number=?2",
            params![run, n, item, encode(&actual)?],
        )?;
        record(&tx, run, n, "ready")?;
        tx.commit()?;
        Ok(item)
    }
}
