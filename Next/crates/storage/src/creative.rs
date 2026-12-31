use crate::{
    project::{Error, Project, advance, metadata},
    session::check_revision,
};
use imagegrid_creative::*;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

pub(crate) fn encode<T: Serialize>(v: &T) -> Result<Vec<u8>, Error> {
    serde_json::to_vec(v).map_err(|_| Error::InvalidProject)
}
pub(crate) fn decode<T: DeserializeOwned>(v: Vec<u8>) -> Result<T, Error> {
    serde_json::from_slice(&v).map_err(|_| Error::InvalidProject)
}
pub(crate) fn invalid() -> Error {
    Error::InvalidInput("Invalid creative edit".into())
}

#[derive(Debug, Serialize)]
pub struct Studio {
    pub revision: u64,
    pub book: Notebook,
    pub briefs: Vec<BriefRevision>,
}
impl Studio {
    pub fn brief(&self, id: u32) -> Result<&Brief, Error> {
        self.briefs
            .iter()
            .find(|b| b.id == id)
            .map(|b| &b.value)
            .ok_or_else(invalid)
    }
}
pub(crate) fn read(db: &Connection) -> Result<Studio, Error> {
    let meta = metadata(db)?;
    let mut studio = Studio {
        revision: meta.revision,
        book: Notebook::default(),
        briefs: Vec::new(),
    };
    if meta.schema < 7 {
        return Ok(studio);
    }
    if let Some(raw) = db
        .query_row("SELECT value FROM notebook", [], |r| r.get(0))
        .optional()?
    {
        studio.book = decode(raw)?;
    }
    let mut stmt = db.prepare("SELECT id,parent,restored_from,value FROM briefs ORDER BY id")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        studio.briefs.push(BriefRevision {
            id: row.get(0)?,
            parent: row.get(1)?,
            restored_from: row.get(2)?,
            value: decode(row.get(3)?)?,
        });
    }
    Ok(studio)
}
fn save(db: &Connection, book: &Notebook) -> Result<(), Error> {
    let bytes = encode(book)?;
    if bytes.len() > 2 * 1024 * 1024 {
        return Err(invalid());
    }
    db.execute("INSERT INTO notebook VALUES(1,?1) ON CONFLICT(singleton) DO UPDATE SET value=excluded.value",[bytes])?;
    Ok(())
}
impl Project {
    pub fn studio(&self) -> Result<Studio, Error> {
        let tx = self.db.unchecked_transaction()?;
        read(&tx)
    }
    pub fn save_book(&mut self, expected: u64, book: &Notebook) -> Result<u64, Error> {
        let tx = self.write_tx()?;
        check_revision(&tx, expected)?;
        let old = read(&tx)?;
        if &old.book == book {
            return Ok(expected);
        }
        if !book.valid_after(&old.book) {
            return Err(invalid());
        }
        let meta = metadata(&tx)?;
        for d in book.drafts.iter().chain(&book.templates) {
            if let Some(b) = d.brief {
                old.brief(b)?;
            }
            for r in &d.refs {
                if r.project!=meta.id||!tx.prepare("SELECT 1 FROM items i JOIN originals o ON o.source_id=i.source_id WHERE i.id=?1 AND o.digest=?2")?.exists(params![r.item,r.version])?{return Err(invalid())}
            }
        }
        save(&tx, book)?;
        let rev = advance(&tx)?;
        tx.commit()?;
        Ok(rev)
    }
    /// Publishing or restoring appends a row. Existing draft bindings never move implicitly.
    pub fn publish_brief(&mut self, expected: u64, restore: Option<u32>) -> Result<u64, Error> {
        let tx = self.write_tx()?;
        check_revision(&tx, expected)?;
        let mut current = read(&tx)?;
        let parent = current.briefs.last().map(|b| b.id);
        if let Some(id) = restore {
            let restored = current.brief(id)?.clone();
            let working = &current.book.working;
            if working.pins.iter().any(|k| {
                !restored.pins.contains(k) || restored.fields.get(k) != working.fields.get(k)
            }) {
                return Err(invalid());
            }
            current.book.working = restored;
        }
        let value = &current.book.working;
        if value.fields.values().flatten().all(|s| s.trim().is_empty()) {
            return Err(invalid());
        }
        let id = parent
            .unwrap_or_default()
            .checked_add(1)
            .ok_or(Error::InvalidProject)?;
        tx.execute(
            "INSERT INTO briefs VALUES(?1,?2,?3,?4)",
            params![id, parent, restore, encode(value)?],
        )?;
        save(&tx, &current.book)?;
        let rev = advance(&tx)?;
        tx.commit()?;
        Ok(rev)
    }
}
pub(crate) fn rebind(db: &Connection, id: &str) -> Result<(), Error> {
    let mut data = read(db)?.book;
    for d in data.drafts.iter_mut().chain(&mut data.templates) {
        for r in &mut d.refs {
            r.project = id.into()
        }
    }
    save(db, &data)
}
