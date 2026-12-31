//! Typed, session-scoped visual project operations. All launches are local.
mod simulation;
use crate::session::Session;
use imagegrid_creative::Notebook;
use imagegrid_providers::mock::{MockProvider, model};
use serde::Deserialize;
use serde_json::{Value, json};
pub(crate) use simulation::Control;
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum StudioCommand {
    Load,
    Canvas {
        selection: String,
    },
    CanvasShelf {
        selection: String,
        ribbon: String,
        offset: u32,
    },
    SaveCanvas {
        selection: String,
        revision: u64,
        nodes: Vec<imagegrid_storage::canvas::Node>,
    },
    Simulation {
        action: simulation::Action,
    },
    Save {
        revision: u64,
        book: Box<Notebook>,
    },
    Publish {
        revision: u64,
        restore: Option<u32>,
    },
    Gallery {
        selection: String,
        filter: String,
        offset: u32,
    },
    Series {
        before: Option<i64>,
    },
    Node {
        item: String,
    },
    Preview {
        revision: u64,
    },
    Launch {
        revision: u64,
        id: String,
        fingerprint: String,
    },
    Run {
        id: String,
    },
    Process {
        id: String,
        number: u8,
    },
}
impl Session {
    pub fn studio(&self, cmd: StudioCommand) -> Result<Value, String> {
        use StudioCommand::*;
        use imagegrid_storage::{project::Error, runs::label};
        self.with_project(|p| {
            let reply = match cmd {
                Simulation { action } => self
                    .simulator
                    .lock()
                    .map_err(|_| Error::InvalidProject)?
                    .handle(p, action)?,
                Canvas { selection } => json!(p.canvas(&selection)?),
                CanvasShelf {
                    selection,
                    ribbon,
                    offset,
                } => json!(p.canvas_shelf(&selection, &ribbon, offset)?),
                SaveCanvas {
                    selection,
                    revision,
                    nodes,
                } => json!(p.save_canvas(&selection, revision, &nodes)?),
                Load => json!({"state":p.studio()?,"model":model()}),
                Save { revision, book } => json!(p.save_book(revision, &book)?),
                Publish { revision, restore } => {
                    p.publish_brief(revision, restore)?;
                    json!(p.studio()?)
                }
                Gallery {
                    selection,
                    filter,
                    offset,
                } => json!(p.gallery(&selection, &filter, offset)?),
                Series { before } => {
                    let page = p
                        .runs_page(before)?
                        .into_iter()
                        .map(|(seq, id)| json!({"seq":seq,"id":id,"label":label(seq as u64)}))
                        .collect::<Vec<_>>();
                    json!(page)
                }
                Node { item } => {
                    let graph = p.lineage(&item, 1, 24)?;
                    let run = graph.nodes[0]
                        .run
                        .as_deref()
                        .map(|id| p.run(id))
                        .transpose()?;
                    json!({"graph":graph,"run":run})
                }
                Preview { revision } => {
                    let frozen = p.prepare_run()?;
                    let current = p.metadata()?.revision;
                    if revision != current {
                        return Err(Error::Conflict { current });
                    }
                    json!({"fingerprint":frozen.fingerprint(),"snapshot":frozen})
                }
                Launch {
                    revision,
                    id,
                    fingerprint,
                } => {
                    p.reserve_demo(revision, &id, &fingerprint)?;
                    json!({"state":p.studio()?,"run":p.run(&id)?})
                }
                Run { id } => json!(p.run(&id)?),
                Process { id, number } => {
                    let mut provider = MockProvider::default();
                    let outcome = imagegrid_jobs::process(p, &mut provider, &id, number);
                    let error = outcome.err().map(crate::session::explain);
                    // Never pair a newer revision with an older editable draft.
                    json!({"state":p.studio()?,"run":p.run(&id)?,"error":error})
                }
            };
            Ok(reply)
        })
    }
}
