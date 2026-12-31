//! A history archive is never opened as a live database. Only fixed sidecar
//! names and digest-addressed objects can be read from its directory.
use crate::{
    blobs::{self, Blob},
    export::write_verified,
    project::{self, Access, DATABASE, Error, Project, SCHEMA},
    runs::Run,
};
use cap_std::fs::Dir;
use imagegrid_providers::mock;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashSet, VecDeque},
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

pub(crate) const CATALOG: &str = "catalog.ig";
const INDEX: &str = "history.json";
const TRACE: &str = "history.txt";

// M2 has no account, delivery URLs or grants. Also refuse obvious pasted
// credentials in free text instead of silently editing a frozen prompt.
pub(crate) fn check_text(bytes: &[u8]) -> Result<(), Error> {
    let s = String::from_utf8_lossy(bytes).to_ascii_lowercase();
    if [
        "bearer ",
        "authorization:",
        "x-amz-",
        "x-goog-",
        "signature=",
        "sig=",
        "token=",
        "api_key=",
        "apikey=",
        "api-key=",
        "access_token\"",
        "refresh_token\"",
        "api_key\"",
        "file://",
    ]
    .iter()
    .any(|needle| s.contains(needle))
    {
        return Err(Error::InvalidInput(
            "Remove credentials or signed links before export".into(),
        ));
    }
    Ok(())
}

fn ensure(ok: bool) -> Result<(), Error> {
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidBackup)
    }
}
fn check_run(p: &Project, run: &Run, owner: &str) -> Result<(), Error> {
    let snap = &run.snapshot;
    let billing = snap
        .valid_guarded()
        .then(|| crate::billing::receipt(&p.db, run))
        .transpose()?;
    ensure(run.historical && uuid::Uuid::parse_str(&run.id).is_ok())?;
    let mut q = p.db.prepare(
        "SELECT position,item,role,version FROM run_refs WHERE run=?1 ORDER BY position",
    )?;
    let mut refs = q.query([&run.id])?;
    for (i, r) in snap.draft.refs.iter().enumerate() {
        let row = refs.next()?.ok_or(Error::InvalidBackup)?;
        ensure(
            row.get::<_, i64>(0)? == i as i64
                && row.get::<_, String>(1)? == r.item
                && row.get::<_, String>(2)? == r.role
                && row.get::<_, String>(3)? == r.version
                && r.project == owner,
        )?;
        let mut local = r.clone();
        local.project = p.metadata()?.id;
        let digest = p
            .attachment(&local)?
            .map(|png| blobs::hex(&Sha256::digest(png)));
        ensure(snap.attachments[i] == digest)?;
    }
    ensure(refs.next()?.is_none())?;
    for (i, s) in run.slots.iter().enumerate() {
        let (id, result) = if snap.valid_guarded() {
            use imagegrid_providers::simulation::{job, result};
            (job(&run.id, s.number).id.0, result(&run.id, s.number).id.0)
        } else {
            let id = mock::job_id(&run.id, s.number);
            (id.clone(), id)
        };
        let ready = s.state == "ready";
        ensure(
            i + 1 == s.number as usize
                && s.attempt <= 1
                && s.item.is_some() == ready
                && s.actual.is_some() == (ready || billing.is_some() && s.state == "downloading")
                && s.job.as_ref().is_none_or(|v| v == &id)
                && s.result
                    .as_ref()
                    .is_none_or(|v| v == &result && s.job.is_some())
                && matches!(
                    s.state.as_str(),
                    "draft"
                        | "confirmed"
                        | "sending"
                        | "unknown"
                        | "declined"
                        | "accepted"
                        | "running"
                        | "downloading"
                        | "failed"
                        | "stopped"
                        | "ready"
                ),
        )?;
        if let Some(actual) = &s.actual {
            ensure(
                s.result.is_some()
                    && if let Some(b) = &billing {
                        actual.credits.is_some()
                            && actual.credits == b.charges[i].spent.map(u64::from)
                    } else {
                        actual.credits == Some(0)
                            && actual.model.as_ref() == Some(&snap.request.model)
                            && actual.seed.is_none()
                            && actual.adjusted_prompt.is_none()
                    },
            )?;
        }
    }
    Ok(())
}

fn report(p: &Project, focus: &str) -> Result<(Vec<u8>, Vec<u8>), Error> {
    project::verify(&p.db)?;
    let studio = p.studio()?;
    ensure(studio.book.valid_after(&studio.book))?;
    let meta = p.metadata()?;
    for (i, b) in studio.briefs.iter().enumerate() {
        ensure(
            b.id as usize == i + 1
                && b.parent == (i > 0).then_some(i as u32)
                && b.restored_from.is_none_or(|v| v > 0 && v < b.id),
        )?;
    }
    for d in studio.book.drafts.iter().chain(&studio.book.templates) {
        if let Some(id) = d.brief {
            studio.brief(id)?;
        }
        for r in &d.refs {
            ensure(r.project == meta.id && p.item_blob(&r.item)?.digest == r.version)?;
        }
    }
    let mut runs = Vec::new();
    let mut stmt = p.db.prepare("SELECT id,owner FROM runs ORDER BY seq")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let run = p.run(&row.get::<_, String>(0)?)?;
        check_run(p, &run, &row.get::<_, String>(1)?)?;
        let b = &run.snapshot.brief;
        ensure(studio.briefs.iter().any(|v| v == b))?;
        runs.push(run);
    }
    let events =
        p.db.prepare("SELECT run,number,state FROM run_events ORDER BY seq")?
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, u8>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
    let mut last = std::collections::HashMap::new();
    for (id, n, state) in &events {
        last.insert((id, *n), state);
    }
    for run in &runs {
        for slot in &run.slots {
            ensure(last.get(&(&run.id, slot.number)).copied() == Some(&slot.state))?;
        }
    }
    let payment = if runs.iter().any(|r| r.snapshot.valid_guarded()) {
        "без реальных списаний"
    } else {
        "0 кредитов"
    };
    let mut text = format!(
        "ImageGrid Next · {} · Личная история проекта\nСимуляция · {payment}. Внешних данных нет. Модель и стоимость указаны симулятором. Seed неизвестен.\n",
        meta.title
    );
    let mut todo = VecDeque::from([focus.to_string()]);
    let mut seen = HashSet::new();
    while let Some(item) = todo.pop_front() {
        if !seen.insert(item.clone()) {
            continue;
        }
        let a = p.asset(&item)?;
        ensure(a.available)?;
        text.push_str(&format!(
            "\n{} · {} · SHA-256 {}\n",
            a.title, item, a.version
        ));
        let Some(id) = a.run else {
            text.push_str("Исходник\n");
            continue;
        };
        let run = p.run(&id)?;
        let s = &run.snapshot;
        text.push_str(&format!(
            "Серия {} · B{} · {} · {} × {}\nБриф\n",
            run.label, s.brief.id, s.request.model, s.request.params.aspect, s.request.params.count
        ));
        for (k, v) in &s.brief.value.fields {
            text.push_str(&format!("{} · {}\n", k, v.as_deref().unwrap_or("—")));
        }
        text.push_str(&format!(
            "Точный промпт\n{}\nЧто сохранить · {}\n",
            s.request.prompt, s.draft.keep
        ));
        for r in &s.draft.refs {
            let parent = p.asset(&r.item)?;
            text.push_str(&format!(
                "← {} · {} · {} · {}\n",
                parent.title, r.role, r.item, r.note
            ));
            todo.push_back(r.item.clone());
        }
    }
    let mut index = json!({"version":1,"simulated":true,"externalFields":[],"focus":focus,"studio":studio,"runs":runs,"events":events});
    let mut ledger = Vec::new();
    for run in runs.iter().filter(|r| r.snapshot.valid_guarded()) {
        ledger.push(crate::billing::receipt(&p.db, run)?);
    }
    if !ledger.is_empty() {
        text.push_str("\nУчебный бюджет · test-credit. Реальных списаний нет.\n");
        for entry in &ledger {
            for c in &entry.charges {
                text.push_str(&format!(
                    "{} · {} · {}\n",
                    entry.offer.id,
                    c.number,
                    c.spent.map_or_else(
                        || format!("резерв {}", c.ceiling),
                        |v| format!("расход {v}")
                    )
                ));
            }
        }
        index["simulatedBudget"] = json!(ledger);
    }
    let data = serde_json::to_vec_pretty(&index).map_err(|_| Error::InvalidBackup)?;
    check_text(&data)?;
    Ok((data, text.into_bytes()))
}

fn manifest(
    p: &Project,
    item: &str,
    objects: Vec<Value>,
    db: Blob,
    index: &str,
    text: &str,
) -> Result<Value, Error> {
    let meta = p.metadata()?;
    Ok(
        json!({"kind":"history","version":1,"schema":meta.schema,"id":meta.id,"revision":meta.revision,
        "simulated":true,"focus":item,"database":CATALOG,"sha256":db.digest,"bytes":db.bytes,
        "objects":objects,"reports":{(INDEX):index,(TRACE):text}}),
    )
}
pub(crate) fn seal(
    p: Project,
    dir: &Path,
    item: &str,
    objects: Vec<Value>,
    db: Blob,
) -> Result<Value, Error> {
    let (index, text) = report(&p, item)?;
    let json_hash = write_verified(&dir.join(INDEX), &index)?;
    let text_hash = write_verified(&dir.join(TRACE), &text)?;
    let result = manifest(&p, item, objects, db, &json_hash, &text_hash)?;
    drop(p);
    fs::rename(dir.join(DATABASE), dir.join(CATALOG))?;
    Ok(result)
}
fn fixed(dir: &Dir, name: &str) -> Result<File, Error> {
    ensure(dir.symlink_metadata(name)?.is_file())?;
    Ok(dir.open(name)?.into_std())
}
impl Project {
    pub fn restore_history(src: &Path, dest: &Path) -> Result<Value, Error> {
        ensure(src.symlink_metadata()?.is_dir())?;
        let root = Dir::open_ambient_dir(src, cap_std::ambient_authority())?;
        let file = fixed(&root, "manifest.json")?;
        ensure(file.metadata()?.len() <= 64 * 1024 * 1024)?;
        let supplied: Value = serde_json::from_reader(file.take(64 * 1024 * 1024))
            .map_err(|_| Error::InvalidBackup)?;
        ensure(
            supplied["kind"] == "history"
                && matches!(supplied["schema"].as_i64(), Some(8..=SCHEMA))
                && supplied["database"] == CATALOG,
        )?;
        let focus = supplied["focus"].as_str().ok_or(Error::InvalidBackup)?;
        // Isolate SQLite from all user-supplied journals, WALs and sidecars.
        let tmp = tempfile::tempdir()?;
        let db = blobs::copy(
            fixed(&root, CATALOG)?,
            File::create_new(tmp.path().join(DATABASE))?,
        )?;
        ensure(supplied["sha256"] == db.digest && supplied["bytes"] == db.bytes)?;
        let mut p = Project::open(tmp.path(), Access::ReadOnly)?;
        ensure(supplied["schema"] == p.metadata()?.schema)?;
        p.root = root;
        let mut q =
            p.db.prepare("SELECT digest,bytes FROM blobs ORDER BY digest")?;
        let mut rows = q.query([])?;
        let mut objects = vec![];
        while let Some(row) = rows.next()? {
            let digest: String = row.get(0)?;
            let bytes: i64 = row.get(1)?;
            objects.push(json!({"file":format!("objects/{digest}"),"sha256":digest,"bytes":bytes}));
        }
        let hash = |name| -> Result<String, Error> {
            Ok(blobs::copy(fixed(&p.root, name)?, io::sink())?.digest)
        };
        let index = hash(INDEX)?;
        let text = hash(TRACE)?;
        ensure(supplied == manifest(&p, focus, objects, db, &index, &text)?)?;
        let (data, trace) = report(&p, focus)?;
        ensure(
            index == blobs::hex(&Sha256::digest(data))
                && text == blobs::hex(&Sha256::digest(trace)),
        )?;
        // Copy through the current schema, rechecking object hashes, graph
        // constraints and selection state before the only publish operation.
        if p.metadata()?.schema < SCHEMA {
            drop(rows);
            drop(q);
            let mut upgraded = Project::open(tmp.path(), Access::ReadWrite)?;
            upgraded.root = p.root;
            return upgraded.portable(dest);
        }
        p.portable(dest)
    }
}
