//! One atomic append per selection of remote placements. Verified blobs may
//! precede commit. They are never used as the identity of a remote work.
use super::*;
use crate::creative::{decode, encode};
use imagegrid_providers::{
    Scope,
    higgsfield::import::{Catalog, Details, Reader, Row},
};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize)]
pub struct Receipt {
    #[serde(flatten)]
    pub local: Report,
    pub scope: Scope,
    pub project: String,
    pub linked: usize,
    pub existing: usize,
    pub pending: Vec<String>,
}
#[derive(Debug, Serialize)]
pub struct Provenance {
    pub workspace: String,
    pub provider: String,
    pub result: String,
    pub details: Details,
    pub placements: Vec<(String, String, String)>,
}
use crate::session::check_revision;
fn linked(db: &Connection, c: &Catalog, row: &Row) -> Result<bool, Error> {
    let sql = "SELECT result,project,folder FROM external_placements
        WHERE provider=? AND workspace=? AND placement=?";
    let found: Option<(String, String, String)> = db
        .query_row(
            sql,
            params![c.scope.provider.0, c.scope.workspace.0, row.placement],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    match found {
        None => Ok(false),
        Some((id, p, f)) if id == row.result && p == c.project && f == row.folder => Ok(true),
        _ => Err(Error::CommandConflict),
    }
}
impl Project {
    pub fn provenance(&self, item: &str) -> Result<Option<Provenance>, Error> {
        let Some((provider, workspace, result, raw)) = self
            .db
            .query_row(
                "SELECT provider,workspace,result,details FROM external_works WHERE item=?",
                [item],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Vec<u8>>(3)?,
                    ))
                },
            )
            .optional()?
        else {
            return Ok(None);
        };
        let sql = "SELECT project,folder,placement FROM external_placements
            WHERE provider=? AND workspace=? AND result=? ORDER BY placement";
        let placements = self
            .db
            .prepare(sql)?
            .query_map(params![provider, workspace, result], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(Provenance {
            workspace,
            provider,
            result,
            details: decode(raw)?,
            placements,
        }))
    }
    pub fn outstanding(&self, scope: &Scope, project: &str) -> Result<Vec<String>, Error> {
        let mut q = self.db.prepare(
            "SELECT report FROM imports WHERE operation_id GLOB 'external:*'
            AND json_type(CAST(report AS TEXT),'$.scope')='object'
            ORDER BY json_extract(CAST(report AS TEXT),'$.revision') DESC",
        )?;
        for row in q.query_map([], |r| r.get::<_, Vec<u8>>(0))? {
            let receipt: Receipt = decode(row?)?;
            if scope == &receipt.scope && project == receipt.project {
                return Ok(receipt.pending);
            }
        }
        Ok(vec![])
    }
    pub fn pull(
        &mut self,
        expected: u64,
        reader: &mut impl Reader,
        workspace: &str,
        project: &str,
        ids: &[String],
    ) -> Result<Receipt, Error> {
        self.writable()?;
        check_revision(&self.db, expected)?;
        if reader.scope().workspace.0 != workspace || reader.project() != project {
            return Err(Error::CommandConflict);
        }
        let c = Catalog::read(reader).map_err(|_| Error::Missing)?;
        let chosen = c
            .choose(ids)
            .map_err(|_| Error::InvalidInput("Unknown or duplicate placement".into()))?;
        let mut pending = BTreeSet::from_iter(self.outstanding(&c.scope, project)?);
        let mut receipt = Receipt {
            local: Report {
                operation: format!("external:{}", Uuid::new_v4()),
                revision: expected,
                added: vec![],
                skipped_files: 0,
                replayed: false,
            },
            linked: 0,
            existing: 0,
            scope: c.scope.clone(),
            project: project.into(),
            pending: vec![],
        };
        let mut prepared = BTreeMap::new();
        let mut links = vec![];
        for work in &chosen {
            let mut new_links = Vec::new();
            for row in &work.placements {
                if !linked(&self.db, &c, row)? {
                    new_links.push(*row)
                }
            }
            let exists = self
                .db
                .prepare(
                    "SELECT 1 FROM external_works WHERE provider=? AND workspace=? AND result=?",
                )?
                .exists(params![c.scope.provider.0, workspace, work.result])?;
            if exists {
                receipt.existing += 1;
            } else {
                let got = work
                    .details(reader)
                    .and_then(|details| reader.download(work.placements[0]).map(|b| (details, b)));
                let checked = match got {
                    Ok((details, bytes)) => match self.validated_image(&bytes) {
                        Ok(image) => Some((details, image)),
                        Err(Error::DamagedBlob) => None,
                        Err(other) => return Err(other),
                    },
                    Err(
                        imagegrid_providers::Error::Unavailable
                        | imagegrid_providers::Error::Rejected,
                    ) => None,
                    Err(_) => return Err(Error::CommandConflict),
                };
                let Some((details, (blob, mut content, suffix))) = checked else {
                    receipt.local.skipped_files += 1;
                    pending.extend(work.placements.iter().map(|r| r.placement.clone()));
                    continue;
                };
                let raw = encode(&details)?;
                crate::archive::check_text(&raw)?;
                let label = format!("{project} · {}", work.result);
                content.label = label.clone();
                content.cards[0].title = label;
                content.cards[0].id = None;
                let file = Prepared {
                    path: PathBuf::new(),
                    source: Uuid::new_v4().to_string(),
                    name: format!("{}{suffix}", work.result),
                    blob,
                    content,
                };
                prepared.insert(work.result, (file, raw));
            }
            links.extend(new_links);
            for row in &work.placements {
                pending.remove(&row.placement);
            }
        }
        if reader.scope() != c.scope || reader.project() != project {
            return Err(Error::CommandConflict);
        }
        receipt.pending = pending.into_iter().collect();
        let tx = self.write_tx()?;
        check_revision(&tx, expected)?;
        if links.is_empty() && prepared.is_empty() && receipt.local.skipped_files == 0 {
            receipt.local.replayed = true;
            return Ok(receipt);
        }
        let mut ordinal = crate::runs::next_ordinal(&tx)? - 1;
        for work in chosen {
            if let Some((file, raw)) = prepared.remove(work.result) {
                append(&tx, file, &mut receipt.local, &mut ordinal)?;
                tx.execute(
                    "INSERT INTO external_works VALUES(?,?,?,?,?)",
                    params![
                        c.scope.provider.0,
                        workspace,
                        work.result,
                        receipt.local.added.last().ok_or(Error::InvalidProject)?,
                        raw
                    ],
                )?;
            }
        }
        for row in links {
            tx.execute(
                "INSERT INTO external_placements VALUES(?,?,?,?,?,?)",
                params![
                    c.scope.provider.0,
                    workspace,
                    row.placement,
                    row.result,
                    project,
                    row.folder
                ],
            )?;
            receipt.linked += 1;
        }
        receipt.local.revision = advance(&tx)?;
        let fp = blobs::hex(&Sha256::digest(encode(&(c.scope, project, ids))?));
        tx.execute(
            "INSERT INTO imports VALUES(?,?,?)",
            params![receipt.local.operation, fp, encode(&receipt)?],
        )?;
        tx.commit()?;
        Ok(receipt)
    }
}
