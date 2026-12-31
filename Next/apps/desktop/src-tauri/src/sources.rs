use crate::session::Session;
use imagegrid_providers::higgsfield::import::{Catalog, Example};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Catalog {},
    Pull {
        revision: u64,
        workspace: String,
        project: String,
        ids: Vec<String>,
    },
    Details {
        item: String,
    },
}
impl Session {
    pub fn sources(&self, action: Action) -> Result<Value, String> {
        const FAILED: &str = "Тестовый каталог недоступен.";
        match action {
            Action::Details { item } => self.with_project(|p| Ok(json!(p.provenance(&item)?))),
            Action::Catalog {} => {
                let c =
                    Catalog::read(&mut Example::open().map_err(|_| FAILED)?).map_err(|_| FAILED)?;
                let pending = self.with_project(|p| p.outstanding(&c.scope, &c.project))?;
                Ok(json!({
                    "workspace": c.scope.workspace.0,
                    "project": c.project,
                    "rows": c.rows,
                    "pending": pending
                }))
            }
            Action::Pull {
                revision,
                workspace,
                project,
                ids,
            } => {
                let mut r = Example::open().map_err(|_| FAILED)?;
                self.with_project(|p| {
                    Ok(json!(p.pull(revision, &mut r, &workspace, &project, &ids)?))
                })
            }
        }
    }
}
