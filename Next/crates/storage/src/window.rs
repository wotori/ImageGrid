//! Project a bounded piece of source order directly from SQLite. No full
//! selection model or paths cross the webview boundary during navigation.
use crate::{
    project::{Error, Project, metadata},
    session::SelectionInfo,
};
use rusqlite::params;
use serde::Serialize;

pub const PAGE: i64 = 60;
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<imagegrid_core::selection::Annotation>,
    pub id: String,
    pub ribbon: String,
    pub title: String,
    pub text: Option<String>,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
}
#[derive(Debug, Serialize)]
pub struct Window {
    pub project: String,
    pub title: String,
    pub revision: u64,
    pub selection: Option<String>,
    pub selections: Vec<SelectionInfo>,
    pub focus: Option<String>,
    pub offset: i64,
    pub count: i64,
    pub cards: Vec<Card>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub board: Option<crate::board::Board>,
}

impl Project {
    pub fn window(&self, selection: Option<&str>, offset: i64) -> Result<Window, Error> {
        self.read_window(selection, Some(offset))
    }

    pub fn focused_window(&self, selection: Option<&str>) -> Result<Window, Error> {
        self.read_window(selection, None)
    }

    fn read_window(&self, selection: Option<&str>, offset: Option<i64>) -> Result<Window, Error> {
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
        let focus = active.and_then(|s| s.focus.clone());
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM sequence_items WHERE sequence_id=COALESCE((SELECT sequence_id FROM selections WHERE id=?1),'main')",
            [&selection],
            |r| r.get(0),
        )?;
        let offset = match (offset, focus.as_deref()) {
            (Some(start), _) => start.clamp(0, ((count - 1) / PAGE) * PAGE),
            (None, Some(id)) => {
                let before: i64 = tx.query_row(
                    "SELECT count(*) FROM sequence_items
                    WHERE sequence_id=(SELECT sequence_id FROM selections WHERE id=?2) AND ordinal < (SELECT ordinal FROM sequence_items
                    WHERE sequence_id=(SELECT sequence_id FROM selections WHERE id=?2) AND item_id=?1)",
                    params![id,selection],
                    |r| r.get(0),
                )?;
                before / PAGE * PAGE
            }
            (None, None) => 0,
        };
        let cards = {
            let mut query = tx.prepare(
                "SELECT q.item_id, CASE WHEN ?1 IS NULL THEN 'material' ELSE p.ribbon_id END,
                 substr(d.title,1,512),substr(d.body,1,2048),i.start_ms,i.end_ms
                 FROM sequence_items q JOIN items i ON i.id=q.item_id
                 LEFT JOIN item_details d ON d.item_id=q.item_id
                 LEFT JOIN placements p ON p.selection_id=?1 AND p.item_id=q.item_id
                 WHERE q.sequence_id=COALESCE((SELECT sequence_id FROM selections WHERE id=?1),'main') ORDER BY q.ordinal LIMIT ?2 OFFSET ?3",
            )?;
            query
                .query_map(params![selection, PAGE, offset], |r| {
                    Ok(Card {
                        note: None,
                        id: r.get(0)?,
                        ribbon: r.get(1)?,
                        title: r.get(2)?,
                        text: r.get(3)?,
                        start_ms: r.get(4)?,
                        end_ms: r.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?
        };
        tx.commit()?;
        Ok(Window {
            project: meta.id,
            title: meta.title,
            revision: meta.revision,
            selection,
            selections,
            focus,
            offset,
            count,
            cards,
            board: None,
        })
    }
}
