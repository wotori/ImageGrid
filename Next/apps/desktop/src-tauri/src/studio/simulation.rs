//! One native gate per open project. No transport arguments, URLs, credentials,
//! receipt values or externally supplied job IDs cross this boundary.
use imagegrid_jobs::{consent::Gate, dispatch::dispatch, recovery};
use imagegrid_providers::simulation::{Scenario, Simulator};
use imagegrid_storage::project::{Error, Project};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Read { id: Option<String> },
    Connect { enabled: bool },
    Review { scenario: Scenario },
    Quote { ticket: String },
    Reserve { id: String },
    Send { id: String },
    Poll { id: String },
    Stop { id: String },
    Download { id: String, number: u8 },
    Cancel { id: String, number: u8 },
    Check { id: String, number: u8 },
}
#[derive(Default)]
pub(crate) struct Control {
    gate: Gate,
    enabled: bool,
    service: Simulator,
}
impl Control {
    pub fn handle(&mut self, p: &mut Project, action: Action) -> Result<Value, Error> {
        use Action::*;
        let s = &mut self.service;
        s.now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::InvalidProject)?
            .as_secs();
        let mut view = json!({});
        if !matches!(action, Quote { .. } | Reserve { .. }) {
            self.gate.discard();
        }
        if let Connect { enabled } = &action {
            self.enabled = *enabled;
        }
        s.disconnected = !self.enabled;
        let mut selected = None;
        match &action {
            Read { id } => selected = id.clone(),
            Connect { .. } => {}
            Review { scenario } => {
                s.scenario = *scenario;
                view["review"] = json!(self.gate.review(p, s)?)
            }
            Quote { ticket } => view["offer"] = json!(self.gate.estimate(p, ticket, s)?),
            Reserve { id } => {
                self.gate.approve(p, id, s)?;
                selected = Some(id.clone());
            }
            Send { id }
            | Poll { id }
            | Stop { id }
            | Download { id, .. }
            | Cancel { id, .. }
            | Check { id, .. } => {
                s.scenario = p.accounting(id)?.offer.scenario;
                match action {
                    Send { .. } => {
                        if dispatch(p, s, id)? == 0 {
                            view["note"] =
                                json!("Нет свободного места. Проверьте уже принятые задания.")
                        }
                    }
                    Poll { .. } => recovery::poll(p, s, id)?,
                    Stop { .. } => {
                        p.stop_waiting(id)?;
                    }
                    Download { number, .. } => recovery::download(p, s, id, number)?,
                    Cancel { number, .. } => recovery::cancel(p, s, id, number)?,
                    Check { number, .. } => {
                        if !recovery::reconcile(p, s, id, number)? {
                            view["note"] = json!(
                                "Нет подтверждённого ID. Резерв сохранён, повторной отправки не будет."
                            )
                        }
                    }
                    _ => unreachable!(),
                }
                selected = Some(id.clone());
            }
        }
        let ids = p.simulated_runs()?;
        if let Some(id) = selected.as_ref().or(ids.first()) {
            let bill = p.accounting(id)?;
            let run = p.run(id)?;
            let slots = run
                .slots
                .iter()
                .map(|slot| {
                    json!({
                        "number":slot.number, "state":slot.state, "item":slot.item
                    })
                })
                .collect::<Vec<_>>();
            view["run"] = json!({"id":run.id,"label":run.label,"historical":run.historical,"model":run.snapshot.request.model,"slots":slots});
            view["accounting"] = json!(bill);
        }
        view["ids"] = json!(ids);
        view["connected"] = json!(self.enabled);
        view["budget"] = json!(p.budget()?);
        view["revision"] = json!(p.metadata()?.revision);
        Ok(view)
    }
}
