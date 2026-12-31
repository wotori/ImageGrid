//! Explicit reads, scoped to a single workspace and project. A reader cannot
//! receive a local path, project record, prompt, reference or an upload.
use super::discovery::Tools;
use crate::{Call, Error, ProviderId, Scope, WorkspaceId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap as Map, BTreeSet as Set};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub placement: String,
    pub result: String,
    pub folder: String,
}
#[derive(Deserialize, Clone)]
pub struct Page {
    pub rows: Vec<Row>,
    pub next: Option<String>,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub prompt: Option<String>,
    pub source: Option<String>,
    pub model: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct Catalog {
    pub scope: Scope,
    pub project: String,
    pub rows: Vec<Row>,
}
pub struct Work<'a> {
    pub result: &'a str,
    pub placements: Vec<&'a Row>,
}
pub trait Reader {
    fn scope(&self) -> Scope;
    fn project(&self) -> &str;
    fn tools(&self) -> Tools;
    fn page(&mut self, cursor: Option<&str>) -> Result<Page, Error>;
    fn prompt(&mut self, row: &Row) -> Result<Option<String>, Error>;
    fn source(&mut self, row: &Row) -> Result<Option<String>, Error>;
    fn model(&mut self, row: &Row) -> Result<Option<String>, Error>;
    fn download(&mut self, row: &Row) -> Result<Vec<u8>, Error>;
}
fn valid(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}
impl Catalog {
    pub fn read(r: &mut impl Reader) -> Result<Self, Error> {
        if !r.tools().supports(Call::Import) {
            return Err(Error::Unsupported(Call::Import));
        }
        let scope = r.scope();
        let project = r.project().to_owned();
        if ![&scope.provider.0, &scope.workspace.0, &project]
            .into_iter()
            .all(|v| valid(v))
        {
            return Err(Error::Invalid);
        }
        let (mut rows, mut cursor, mut seen, mut ids) =
            (vec![], None::<String>, Set::new(), Set::new());
        loop {
            let page = r.page(cursor.as_deref())?;
            if r.scope() != scope
                || r.project() != project
                || page.rows.len() + rows.len() > 100_000
            {
                return Err(Error::Invalid);
            }
            for row in page.rows {
                if !valid(&row.placement)
                    || !valid(&row.result)
                    || !valid(&row.folder)
                    || !ids.insert(row.placement.clone())
                {
                    return Err(Error::Invalid);
                }
                rows.push(row);
            }
            let Some(next) = page.next else { break };
            if next.is_empty()
                || next.len() > 4096
                || seen.len() >= 1024
                || !seen.insert(next.clone())
            {
                return Err(Error::Invalid);
            }
            cursor = Some(next);
        }
        Ok(Self {
            scope,
            project,
            rows,
        })
    }
    /// Validate every selected ID before the first detail or file read.
    pub fn choose(&self, ids: &[String]) -> Result<Vec<Work<'_>>, Error> {
        let mut wanted = ids.iter().collect::<Set<_>>();
        if wanted.len() != ids.len() || wanted.is_empty() {
            return Err(Error::Invalid);
        }
        let mut selected = Vec::<Work>::new();
        let mut index = Map::new();
        for row in &self.rows {
            if wanted.remove(&row.placement) {
                let i = *index.entry(&row.result).or_insert_with(|| {
                    selected.push(Work {
                        result: &row.result,
                        placements: vec![],
                    });
                    selected.len() - 1
                });
                selected[i].placements.push(row);
            }
        }
        if !wanted.is_empty() {
            return Err(Error::Invalid);
        }
        Ok(selected)
    }
}
fn optional(value: Result<Option<String>, Error>) -> Result<Option<String>, Error> {
    match value {
        Err(Error::Rejected | Error::Unsupported(_)) => Ok(None),
        other => other,
    }
}
impl Work<'_> {
    pub fn details(&self, r: &mut impl Reader) -> Result<Details, Error> {
        let tools = r.tools();
        let mut d = Details {
            prompt: None,
            source: None,
            model: None,
        };
        for row in &self.placements {
            if tools.prompt && d.prompt.is_none() {
                d.prompt = optional(r.prompt(row))?
            }
            if tools.source && d.source.is_none() {
                d.source = optional(r.source(row))?
            }
            if tools.details && d.model.is_none() {
                d.model = optional(r.model(row))?
            }
        }
        Ok(d)
    }
}

#[derive(Deserialize)]
struct Entry {
    slot: u8,
    #[serde(flatten)]
    details: Details,
}
/// Fixed local responses in a distinct provider namespace. A fixture result
/// can never mask a real provider result, even if all other IDs coincide.
#[derive(Deserialize)]
pub struct Example {
    workspace: String,
    project: String,
    pages: Map<String, Page>,
    works: Map<String, Entry>,
    #[serde(skip)]
    pub reads: Vec<(&'static str, String)>,
    #[serde(skip)]
    pub unavailable: Set<String>,
}
impl Example {
    pub fn open() -> Result<Self, Error> {
        Self::parse(include_str!(
            "../../../../tests/fixtures/generation/import/pages.json"
        ))
    }
    pub fn parse(json: &str) -> Result<Self, Error> {
        serde_json::from_str(json).map_err(|_| Error::Invalid)
    }
    fn entry(&mut self, op: &'static str, row: &Row) -> Result<&Entry, Error> {
        self.reads.push((op, row.placement.clone()));
        self.works.get(&row.result).ok_or(Error::Invalid)
    }
}
impl Reader for Example {
    fn scope(&self) -> Scope {
        Scope {
            provider: ProviderId("higgsfield-demo".into()),
            workspace: WorkspaceId(self.workspace.clone()),
        }
    }
    fn project(&self) -> &str {
        &self.project
    }
    fn tools(&self) -> Tools {
        Tools {
            workspaces: true,
            projects: true,
            folders: true,
            assets: true,
            prompt: true,
            source: true,
            details: true,
        }
    }
    fn page(&mut self, cursor: Option<&str>) -> Result<Page, Error> {
        let key = cursor.unwrap_or_default();
        self.reads.push(("list_project_assets", key.into()));
        self.pages.get(key).cloned().ok_or(Error::Invalid)
    }
    fn prompt(&mut self, row: &Row) -> Result<Option<String>, Error> {
        let value = self
            .entry("get_project_asset_prompt", row)?
            .details
            .prompt
            .clone();
        if value.is_none() {
            return Err(Error::Rejected);
        }
        Ok(value)
    }
    fn source(&mut self, row: &Row) -> Result<Option<String>, Error> {
        Ok(self
            .entry("get_project_asset_source", row)?
            .details
            .source
            .clone())
    }
    fn model(&mut self, row: &Row) -> Result<Option<String>, Error> {
        Ok(self
            .entry("get_project_asset_details", row)?
            .details
            .model
            .clone())
    }
    fn download(&mut self, row: &Row) -> Result<Vec<u8>, Error> {
        let unavailable = self.unavailable.contains(&row.result);
        let slot = self.entry("download", row)?.slot;
        if unavailable {
            return Err(Error::Unavailable);
        }
        imagegrid_media::poster::sample(slot).map_err(|_| Error::Invalid)
    }
}
