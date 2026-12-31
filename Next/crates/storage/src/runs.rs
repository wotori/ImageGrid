//! The desktop may choose a draft, never supply the model's output or a path.
use crate::{
    blobs,
    creative::{decode, encode, invalid, read},
    project::{Error, Project, advance, metadata},
    session::check_revision,
};
use imagegrid_creative::{
    Reference,
    run::{Actual, RunSnapshot},
};
use imagegrid_media::decode as media;
use imagegrid_providers::mock;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize)]
pub struct Asset {
    pub project: String,
    pub item: String,
    pub title: String,
    pub version: String,
    pub available: bool,
    pub image: bool,
    pub run: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Link {
    pub parent: String,
    pub child: String,
    pub role: String,
    pub position: u8,
}
#[derive(Debug, Default, Serialize)]
pub struct Graph {
    pub nodes: Vec<Asset>,
    pub links: Vec<Link>,
    pub more: bool,
}
#[derive(Debug, Serialize)]
pub struct Slot {
    pub number: u8,
    pub ordinal: i64,
    pub state: String,
    pub attempt: u32,
    pub job: Option<String>,
    pub result: Option<String>,
    pub item: Option<String>,
    pub actual: Option<Actual>,
}
#[derive(Debug, Serialize)]
pub struct Run {
    pub id: String,
    pub label: String,
    pub historical: bool,
    pub fingerprint: String,
    pub snapshot: RunSnapshot,
    pub slots: Vec<Slot>,
}
pub fn label(mut seq: u64) -> String {
    let mut s = String::new();
    while seq > 0 {
        seq -= 1;
        s.insert(0, (b'A' + (seq % 26) as u8) as char);
        seq /= 26
    }
    s
}
pub(crate) fn load(db: &Connection, id: &str) -> Result<Run, Error> {
    let mut q = db.prepare("SELECT seq,historical,fingerprint,snapshot FROM runs WHERE id=?1")?;
    let mut rows = q.query([id])?;
    let r = rows.next()?.ok_or(Error::Missing)?;
    let snapshot: RunSnapshot = decode(r.get(3)?)?;
    let fingerprint: String = r.get(2)?;
    if snapshot.fingerprint() != fingerprint || !(snapshot.valid_demo() || snapshot.valid_guarded())
    {
        return Err(Error::InvalidProject);
    }
    let mut run = Run {
        id: id.to_owned(),
        label: label(r.get::<_, i64>(0)? as u64),
        historical: r.get(1)?,
        fingerprint,
        snapshot,
        slots: vec![],
    };
    let mut q=db.prepare("SELECT number,ordinal,state,attempt,job,result,item,actual FROM slots WHERE run=?1 ORDER BY number")?;
    let mut rows = q.query([id])?;
    while let Some(r) = rows.next()? {
        run.slots.push(Slot {
            number: r.get(0)?,
            ordinal: r.get(1)?,
            state: r.get(2)?,
            attempt: r.get(3)?,
            job: r.get(4)?,
            result: r.get(5)?,
            item: r.get(6)?,
            actual: r.get::<_, Option<Vec<u8>>>(7)?.map(decode).transpose()?,
        })
    }
    if run.slots.len() != run.snapshot.request.params.count as usize {
        return Err(Error::InvalidProject);
    }
    Ok(run)
}
pub(crate) fn next_ordinal(db: &Connection) -> Result<i64, Error> {
    let last:i64=db.query_row("SELECT max(coalesce((SELECT max(ordinal) FROM sequence_items WHERE sequence_id='main'),-1),coalesce((SELECT max(ordinal) FROM slots),-1))",[],|r|r.get(0))?;
    last.checked_add(1).ok_or(Error::InvalidProject)
}
impl Project {
    pub fn asset(&self, item: &str) -> Result<Asset, Error> {
        let (title,image,run):(String,bool,Option<String>)=self.db.query_row("SELECT substr(d.title,1,512),i.start_ms IS NULL,s.run FROM items i JOIN item_details d ON d.item_id=i.id LEFT JOIN slots s ON s.item=i.id WHERE i.id=?1",[item],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?.ok_or(Error::Missing)?;
        let blob = self.item_blob(item)?;
        Ok(Asset {
            project: self.metadata()?.id,
            item: item.to_owned(),
            title,
            available: blobs::verified(&self.root, &blob).is_ok(),
            version: blob.digest,
            image,
            run,
        })
    }
    pub fn lineage(&self, item: &str, depth: usize, limit: usize) -> Result<Graph, Error> {
        let tx = self.db.unchecked_transaction()?;
        let mut graph = Graph::default();
        let limit = limit.clamp(1, 64);
        let mut seen = std::collections::HashSet::from([item.to_owned()]);
        let mut keys = std::collections::HashSet::new();
        let mut todo = std::collections::VecDeque::from([(item.to_owned(), 0)]);
        while let Some((id, d)) = todo.pop_front() {
            graph.nodes.push(self.asset(&id)?);
            if d >= depth.min(8) {
                continue;
            }
            let mut q=tx.prepare("SELECT r.item,s.item,r.role,r.position FROM slots s JOIN run_refs r ON r.run=s.run WHERE s.item=?1
 UNION ALL SELECT r.item,s.item,r.role,r.position FROM run_refs r JOIN slots s ON r.run=s.run WHERE r.item=?1 AND s.item IS NOT NULL LIMIT ?2")?;
            let mut rows = q.query(params![id, limit as i64 + 1])?;
            while let Some(r) = rows.next()? {
                let parent: String = r.get(0)?;
                let child: String = r.get(1)?;
                let position: u8 = r.get(3)?;
                let other = if parent == id { &child } else { &parent };
                if !seen.contains(other) {
                    if seen.len() >= limit {
                        graph.more = true;
                        continue;
                    }
                    seen.insert(other.clone());
                    todo.push_back((other.clone(), d + 1))
                }
                if keys.insert((child.clone(), position)) {
                    graph.links.push(Link {
                        parent,
                        child,
                        role: r.get(2)?,
                        position,
                    })
                }
            }
        }
        Ok(graph)
    }
    pub fn run(&self, id: &str) -> Result<Run, Error> {
        let tx = self.db.unchecked_transaction()?;
        load(&tx, id)
    }
    pub fn runs_page(&self, before: Option<i64>) -> Result<Vec<(i64, String)>, Error> {
        Ok(self
            .db
            .prepare("SELECT seq,id FROM runs WHERE seq<?1 ORDER BY seq DESC LIMIT 20")?
            .query_map([before.unwrap_or(i64::MAX)], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    }
    pub fn attachment(&self, r: &Reference) -> Result<Option<Vec<u8>>, Error> {
        let asset = self.asset(&r.item)?;
        if asset.version != r.version || asset.project != r.project {
            return Err(invalid());
        }
        if !r.attach {
            return Ok(None);
        }
        if !asset.image || !asset.available {
            return Err(Error::DamagedBlob);
        }
        let bytes = self.photo_bytes(&r.item)?;
        let format = media::format(&bytes).map_err(|_| Error::DamagedBlob)?;
        let (decoded, _) = media::with_rotation(bytes.into(), format, self.rotation(&r.item)?)
            .map_err(|_| Error::DamagedBlob)?;
        Ok(Some(media::png(&decoded).map_err(|_| Error::DamagedBlob)?))
    }
    pub fn checked_attachment(&self, r: &Reference, digest: &str) -> Result<Vec<u8>, Error> {
        let data = self.attachment(r)?.ok_or(Error::DamagedBlob)?;
        if blobs::hex(&Sha256::digest(&data)) != digest {
            return Err(Error::DamagedBlob);
        }
        Ok(data)
    }
    pub fn prepare_run(&self) -> Result<RunSnapshot, Error> {
        let tx = self.db.unchecked_transaction()?;
        let studio = read(&tx)?;
        let draft = studio.book.current().ok_or_else(invalid)?.clone();
        let brief = studio
            .briefs
            .into_iter()
            .find(|b| Some(b.id) == draft.brief)
            .ok_or_else(invalid)?;
        let attachments = draft
            .refs
            .iter()
            .map(|r| {
                self.attachment(r)
                    .map(|o| o.map(|bytes| blobs::hex(&Sha256::digest(bytes))))
            })
            .collect::<Result<_, _>>()?;
        let snapshot = RunSnapshot {
            schema: 1,
            scope: mock::scope(),
            request: draft.compose(&brief.value),
            draft,
            brief,
            attachments,
        };
        if !snapshot.valid_demo() {
            return Err(invalid());
        }
        Ok(snapshot)
    }
    pub fn reserve_demo(
        &mut self,
        expected: u64,
        id: &str,
        fingerprint: &str,
    ) -> Result<(), Error> {
        if uuid::Uuid::parse_str(id).is_err() {
            return Err(invalid());
        }
        if self
            .db
            .prepare("SELECT 1 FROM runs WHERE id=?1")?
            .exists([id])?
        {
            let run = self.run(id)?;
            return if !run.historical && run.snapshot.valid_demo() && run.fingerprint == fingerprint
            {
                Ok(())
            } else {
                Err(Error::CommandConflict)
            };
        }
        let snapshot = self.prepare_run()?;
        if snapshot.fingerprint() != fingerprint {
            return Err(invalid());
        }
        let tx = self.write_tx()?;
        check_revision(&tx, expected)?;
        insert_run(&tx, id, &snapshot)?;
        advance(&tx)?;
        tx.commit()?;
        Ok(())
    }
}

#[derive(Serialize)]
pub struct Tile {
    pub item: String,
    pub title: String,
    pub ribbon: String,
    pub run: Option<String>,
}
impl Project {
    /// Keep the studio strip bounded regardless of collection or graph size.
    pub fn gallery(&self, selection: &str, filter: &str, offset: u32) -> Result<Vec<Tile>, Error> {
        let mut q = self.db.prepare(
            "SELECT i.id,substr(d.title,1,160),p.ribbon_id,s.run
 FROM sequence_items q JOIN items i ON i.id=q.item_id
 JOIN item_details d ON d.item_id=i.id JOIN placements p ON p.item_id=i.id AND p.selection_id=?1
 LEFT JOIN slots s ON s.item=i.id
 WHERE q.sequence_id=p.sequence_id AND i.start_ms IS NULL AND
 (?2='all' OR (?2='results' AND s.run IS NOT NULL) OR (?2='sources' AND s.run IS NULL) OR s.run=?2)
 ORDER BY q.ordinal LIMIT 25 OFFSET ?3",
        )?;
        Ok(q.query_map(params![selection, filter, offset], |r| {
            Ok(Tile {
                item: r.get(0)?,
                title: r.get(1)?,
                ribbon: r.get(2)?,
                run: r.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?)
    }
}

pub(crate) fn insert_run(tx: &Connection, id: &str, snapshot: &RunSnapshot) -> Result<(), Error> {
    let fingerprint = snapshot.fingerprint();
    let meta = metadata(tx)?;
    let first = next_ordinal(tx)?;
    tx.execute("INSERT INTO runs(id,owner,first_ordinal,fingerprint,snapshot,historical) VALUES(?1,?2,?3,?4,?5,0)",params![id,meta.id,first,fingerprint,encode(snapshot)?])?;
    for (i, r) in snapshot.draft.refs.iter().enumerate() {
        tx.execute(
            "INSERT INTO run_refs VALUES(?1,?2,?3,?4,?5)",
            params![id, i as i64, r.item, r.role, r.version],
        )?;
    }
    for n in 1..=snapshot.request.params.count {
        let ordinal = first
            .checked_add(i64::from(n) - 1)
            .ok_or(Error::InvalidProject)?;
        tx.execute(
            "INSERT INTO slots(run,number,ordinal,state) VALUES(?1,?2,?3,'draft')",
            params![id, n, ordinal],
        )?;
        tx.execute(
            "INSERT INTO run_events(run,number,state) VALUES(?1,?2,'draft')",
            params![id, n],
        )?;
    }
    Ok(())
}
