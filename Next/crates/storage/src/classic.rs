//! Create an independent project. The snapshot is source evidence, never an
//! editable project state. The live selections use their own ordered sequences.
use crate::{
    blobs,
    creative::{decode, encode},
    export::{Guard, stage},
    project::{Access, Error, Project, advance},
};
pub use imagegrid_compat::classic31::{Index, Snapshot};
use imagegrid_core::selection::Annotation;
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};
use std::{collections::BTreeMap as Map, path::Path};
use uuid::Uuid;

pub fn preview(s: &Snapshot) -> Value {
    json!({"date":s.date,"items":s.images.len(),"collections":s.views.len()-1,
        "ribbons":s.views["main"].ribbon_order.len(),"groups":s.views["main"].groups.len(),
        "missing":s.missing,"warnings":s.warnings,"fingerprint":s.fingerprint(),
        "folded":s.views.values().any(|v|v.ribbon_order.len()>3)})
}
fn lane(i: usize, count: usize) -> &'static str {
    if i + 1 == count {
        "material"
    } else if i == 0 {
        "final"
    } else {
        "candidates"
    }
}

impl Project {
    pub fn rotation(&self, item: &str) -> Result<Option<u16>, Error> {
        if self.metadata()?.schema < 9 {
            return Ok(None);
        }
        Ok(self
            .db
            .query_row(
                "SELECT rotation FROM classic_images WHERE item=?1",
                [item],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }
    pub fn classic_snapshot(&self) -> Result<Value, Error> {
        let row = self
            .db
            .query_row("SELECT snapshot FROM classic_import", [], |r| r.get(0))
            .optional()?
            .ok_or(Error::Missing)?;
        decode(row)
    }
    pub fn import_classic(
        index: &Index,
        date: &str,
        expected: Option<&str>,
        dest: &Path,
    ) -> Result<Value, Error> {
        let parent = dest
            .parent()
            .filter(|v| !v.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let parent = parent.canonicalize()?;
        if parent.starts_with(index.root()) || dest.symlink_metadata().is_ok() {
            return Err(Error::UnsafePath);
        }
        let s = index.read(date).map_err(Error::InvalidInput)?;
        let fingerprint = s.fingerprint();
        if expected.is_some_and(|expected| expected != fingerprint) {
            return Err(Error::InvalidInput("Classic changed after preview".into()));
        }
        let project = Uuid::new_v4().to_string();
        let title = index
            .root()
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Classic");
        stage(dest, &Guard::default(), |folder| {
            let mut p = Self::create(folder, &project, title)?;
            let mut ids = Map::new();
            let mut files = Map::new();
            for (gid, photo) in &s.images {
                let item = Uuid::new_v4().to_string();
                if let Some(expected) = &photo.digest {
                    let bytes = index.original(photo).map_err(Error::InvalidInput)?;
                    let blob = p.publish(bytes.as_slice())?;
                    if &blob.digest != expected {
                        return Err(Error::DamagedBlob);
                    }
                    files.insert(gid, blob);
                }
                ids.insert(gid, item);
            }
            let selections = s
                .views
                .keys()
                .map(|key| {
                    (
                        key,
                        if key == "main" {
                            "main".to_owned()
                        } else {
                            format!("classic-{key}")
                        },
                    )
                })
                .collect::<Map<_, _>>();
            let record =
                json!({"source":s,"ids":ids,"selections":selections,"fingerprint":fingerprint});
            let tx = p.write_tx()?;
            tx.execute(
                "INSERT INTO classic_import VALUES(1,?1)",
                [encode(&record)?],
            )?;
            for (gid, photo) in &s.images {
                let id = &ids[gid];
                tx.execute("INSERT INTO sources(id) VALUES(?1)", [id])?;
                if let Some(blob) = files.get(gid) {
                    blobs::register(&tx, id, gid, blob)?;
                }
                tx.execute("INSERT INTO items(id,source_id) VALUES(?1,?1)", [id])?;
                tx.execute(
                    "INSERT INTO item_details VALUES(?1,?2,NULL)",
                    params![
                        id,
                        if photo.digest.is_some() {
                            gid.clone()
                        } else {
                            format!("{gid} · нет оригинала")
                        }
                    ],
                )?;
                tx.execute(
                    "INSERT INTO classic_images VALUES(?1,?2,?3)",
                    params![id, gid, photo.orientation],
                )?;
            }
            for (key, v) in &s.views {
                let sel = &selections[key];
                if key != "main" {
                    tx.execute("INSERT INTO sequences VALUES(?1)", [sel])?;
                }
                let mut placement = Map::new();
                let mut base = "material";
                for (i, r) in v.ribbon_order.iter().enumerate() {
                    let lane = lane(i, v.ribbon_order.len());
                    if v.base.as_ref() == Some(r) {
                        base = lane
                    }
                    for gid in &v.ribbons[r] {
                        placement.insert(gid, lane);
                    }
                }
                let focus = v.current.as_ref().map(|gid| &ids[gid]);
                tx.execute(
                    "INSERT INTO selections VALUES(?1,?1,?2,?3,?4)",
                    params![sel, s.titles[key], base, focus],
                )?;
                for (i, r) in ["material", "candidates", "final"].iter().enumerate() {
                    tx.execute(
                        "INSERT INTO ribbons VALUES(?1,?2,?2,?3)",
                        params![sel, r, i as i64],
                    )?;
                }
                let mut notes = Map::<&String, Annotation>::new();
                for (tag, gids) in s.tags["main"].iter().chain(&s.tags[key]) {
                    for gid in gids {
                        let note = notes.entry(gid).or_default();
                        if tag == "bookmark" {
                            note.bookmarked = true;
                        } else {
                            note.tags.insert(tag.clone());
                        }
                    }
                }
                for (i, gid) in v.order.iter().enumerate() {
                    let id = &ids[gid];
                    tx.execute(
                        "INSERT INTO sequence_items VALUES(?1,?2,?3)",
                        params![sel, id, i as i64],
                    )?;
                    tx.execute(
                        "INSERT INTO placements VALUES(?1,?1,?2,?3)",
                        params![sel, id, placement.get(gid).unwrap_or(&"material")],
                    )?;
                    if let Some(note) = notes.get(gid) {
                        tx.execute(
                            "INSERT INTO annotations VALUES(?1,?2,?3)",
                            params![sel, id, encode(note)?],
                        )?;
                    }
                }
            }
            tx.execute("INSERT INTO active_view VALUES(1,'main')", [])?;
            advance(&tx)?;
            tx.commit()?;
            drop(p);
            let restored = Project::open(folder, Access::ReadOnly)?;
            restored.verify_originals()?;
            for sel in selections.values() {
                restored.snapshot(sel)?;
            }
            if restored.classic_snapshot()? != record {
                return Err(Error::InvalidProject);
            }
            Ok(
                json!({"kind":"classic","project":project,"preview":preview(&s),"ids":ids,"selections":selections}),
            )
        })
    }
}
