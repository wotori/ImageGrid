//! Keep the selection index in Rust. Project at most twenty rows per ribbon,
//! including both neighbors of the focused card even across large source gaps.
use crate::{
    project::{Error, Project, metadata},
    window::{Card, Window},
};
use imagegrid_core::selection::Annotation;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayOptions {
    pub tag: String,
    pub presentation: bool,
}
fn decode<T: serde::de::DeserializeOwned>(data: Vec<u8>) -> Result<T, Error> {
    serde_json::from_slice(&data).map_err(|_| Error::InvalidProject)
}

const BUFFER: usize = 20;
#[derive(Default)]
pub struct Index {
    key: Option<(String, u64, Option<String>)>,
    options: DisplayOptions,
    ids: Vec<String>,
    positions: HashMap<String, usize>,
    lanes: Vec<(String, Vec<usize>)>,
}
#[derive(Debug, Serialize)]
pub struct Lane {
    pub ribbon: String,
    pub total: usize,
    pub offset: usize,
    pub ids: Vec<String>,
    pub first: Option<String>,
    pub last: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Board {
    pub lanes: Vec<Lane>,
    pub source: [Option<String>; 2],
    pub position: Option<usize>,
}
impl Index {
    fn load(
        &mut self,
        db: &rusqlite::Connection,
        key: (String, u64, Option<String>),
        options: &DisplayOptions,
    ) -> Result<(), Error> {
        if self.key.as_ref() == Some(&key) && &self.options == options {
            return Ok(());
        }
        let mut next = Self::default();
        for r in ["material", "candidates", "final"] {
            next.lanes.push((r.into(), Vec::new()));
        }
        let mut stmt = db.prepare(
            "SELECT q.item_id, CASE WHEN ?1 IS NULL THEN 'material' ELSE p.ribbon_id END
          FROM sequence_items q LEFT JOIN placements p ON p.selection_id=?1 AND p.item_id=q.item_id
          WHERE q.sequence_id=COALESCE((SELECT sequence_id FROM selections WHERE id=?1),'main') ORDER BY q.ordinal",
        )?;
        let mut rows = stmt.query([&key.2])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let ribbon: String = row.get(1)?;
            let i = next.ids.len();
            next.positions.insert(id.clone(), i);
            next.ids.push(id);
            next.lanes
                .iter_mut()
                .find(|(r, _)| *r == ribbon)
                .ok_or(Error::InvalidProject)?
                .1
                .push(i);
        }
        if options.presentation && metadata(db)?.schema >= 6 {
            let mut query =
                db.prepare("SELECT ribbon_id,items FROM presentation WHERE selection_id=?1")?;
            let mut curs = query.query([&key.2])?;
            while let Some(row) = curs.next()? {
                let ribbon: String = row.get(0)?;
                let prefix: Vec<String> = decode(row.get(1)?)?;
                let (_, positions) = next
                    .lanes
                    .iter_mut()
                    .find(|(r, _)| r == &ribbon)
                    .ok_or(Error::InvalidProject)?;
                let mut unseen: HashSet<_> = positions.iter().copied().collect();
                let mut order = Vec::with_capacity(positions.len());
                for id in prefix {
                    let pos = *next.positions.get(&id).ok_or(Error::InvalidProject)?;
                    if !unseen.remove(&pos) {
                        return Err(Error::InvalidProject);
                    }
                    order.push(pos);
                }
                order.extend(positions.iter().filter(|pos| unseen.contains(pos)));
                *positions = order;
            }
        }
        if !options.tag.is_empty() {
            let mut matches = HashSet::new();
            let mut q =
                db.prepare("SELECT item_id,value FROM annotations WHERE selection_id=?1")?;
            let mut cur = q.query([&key.2])?;
            while let Some(row) = cur.next()? {
                if decode::<Annotation>(row.get(1)?)?
                    .tags
                    .contains(&options.tag)
                {
                    matches.insert(row.get::<_, String>(0)?);
                }
            }
            for (_, positions) in &mut next.lanes {
                positions.retain(|i| matches.contains(&next.ids[*i]));
            }
        }
        next.options = options.clone();
        next.key = Some(key);
        *self = next;
        Ok(())
    }
}
impl Project {
    pub fn board(&self, index: &mut Index, selection: Option<&str>) -> Result<Window, Error> {
        self.display(index, selection, &DisplayOptions::default())
    }
    pub fn display(
        &self,
        index: &mut Index,
        selection: Option<&str>,
        options: &DisplayOptions,
    ) -> Result<Window, Error> {
        let tx = self.db.unchecked_transaction()?;
        let meta = metadata(&tx)?;
        let selections = self.selections()?;
        let active = match selection {
            Some(id) => Some(
                selections
                    .iter()
                    .find(|s| s.id == id)
                    .ok_or(Error::Missing)?,
            ),
            None => selections
                .iter()
                .find(|s| s.active)
                .or_else(|| selections.first()),
        };
        let selection = active.map(|s| s.id.clone());
        index.load(
            &tx,
            (meta.id.clone(), meta.revision, selection.clone()),
            options,
        )?;
        let mut focus = active
            .and_then(|s| s.focus.clone())
            .or_else(|| index.ids.first().cloned());
        if !options.tag.is_empty()
            && !index
                .lanes
                .iter()
                .flat_map(|(_, p)| p)
                .any(|&pos| Some(&index.ids[pos]) == focus.as_ref())
        {
            focus = index
                .lanes
                .iter()
                .flat_map(|(_, p)| p)
                .min()
                .map(|&i| index.ids[i].clone());
        }
        let anchor = focus
            .as_ref()
            .and_then(|id| index.positions.get(id))
            .copied()
            .unwrap_or(0);
        let mut lanes = Vec::new();
        let mut cards = Vec::new();
        {
            let mut query = tx.prepare(
                "SELECT substr(d.title,1,512),substr(d.body,1,2048),i.start_ms,i.end_ms,a.value
                FROM items i JOIN item_details d ON d.item_id=i.id LEFT JOIN annotations a ON a.selection_id=?2 AND a.item_id=i.id WHERE i.id=?1",
            )?;
            for (ribbon, positions) in &index.lanes {
                let target = if options.presentation {
                    positions.iter().position(|p| *p == anchor).unwrap_or(0)
                } else {
                    positions.partition_point(|p| *p < anchor)
                };
                let offset = target
                    .saturating_sub(BUFFER / 2)
                    .min(positions.len().saturating_sub(BUFFER));
                let mut ids = Vec::new();
                for &pos in positions.iter().skip(offset).take(BUFFER) {
                    let id = &index.ids[pos];
                    ids.push(id.clone());
                    let mut rows = query.query(rusqlite::params![id, selection])?;
                    let row = rows.next()?.ok_or(Error::InvalidProject)?;
                    let card = Card {
                        note: row.get::<_, Option<Vec<u8>>>(4)?.map(decode).transpose()?,
                        id: id.clone(),
                        ribbon: ribbon.clone(),
                        title: row.get(0)?,
                        text: row.get(1)?,
                        start_ms: row.get(2)?,
                        end_ms: row.get(3)?,
                    };
                    cards.push((pos, card));
                }
                lanes.push(Lane {
                    ribbon: ribbon.clone(),
                    total: positions.len(),
                    offset,
                    ids,
                    first: positions.first().map(|&i| index.ids[i].clone()),
                    last: positions.last().map(|&i| index.ids[i].clone()),
                });
            }
        }
        cards.sort_by_key(|c| c.0);
        let board = Board {
            lanes,
            position: focus.as_ref().map(|_| anchor + 1),
            source: [
                anchor.checked_sub(1).map(|p| index.ids[p].clone()),
                index.ids.get(anchor + 1).cloned(),
            ],
        };
        tx.commit()?;
        Ok(Window {
            project: meta.id,
            title: meta.title,
            revision: meta.revision,
            selection,
            selections,
            focus,
            offset: 0,
            count: index.ids.len() as i64,
            cards: cards.into_iter().map(|c| c.1).collect(),
            board: Some(board),
        })
    }
}
