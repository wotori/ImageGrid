//! Development-only subprocess for the offline acceptance runner. Nothing from
//! this entry point is registered as a command in the shipped application.
use imagegrid_desktop::{
    delivery::{Job, Target},
    session::Workspace,
};
use imagegrid_storage::export::Format;
use serde_json::{Value, json};
use std::path::Path;

fn run(args: &[String]) -> Result<Value, String> {
    let [project, action, rest @ ..] = args else {
        return Err("Expected project and action".into());
    };
    let argument = || {
        rest.first()
            .ok_or_else(|| "Missing action argument".to_string())
    };
    let ws = Workspace::default();
    let project = Path::new(project);
    let action = action.as_str();
    let first = ws.open(project, action == "create")?;
    let key = &first.session;
    let session = ws.get(key)?;
    match action {
        "create" => Ok(json!(first)),
        "import" => {
            let plan = session.preview(vec![argument()?.into()], session.media.generation())?;
            Ok(json!(session.import(&plan.token)?))
        }
        "request" => {
            let mut req: Value = serde_json::from_str(argument()?).map_err(|_| "Bad test input")?;
            req["session"] = json!(key);
            let reply =
                ws.request(serde_json::from_value(req).map_err(|_| "Invalid test action")?)?;
            if reply.conflict {
                return Err("Unexpected stale edit".into());
            }
            Ok(json!(reply))
        }
        "snapshot" => {
            let mut views = serde_json::Map::new();
            for s in &first.view.selections {
                let r = ws.request(
                    serde_json::from_value(
                        json!({"session":key,"offset":0,"selection":s.id,"action":{"op":"state"}}),
                    )
                    .unwrap(),
                )?;
                views.insert(s.id.clone(), json!(r.view));
            }
            Ok(json!({"active":first.view.selection,"views":views}))
        }
        "export" => {
            let job = Job::begin(session, "s1".into(), first.view.revision)?;
            let preview = job.preview(Some("main"))?;
            if preview.missing != 0 {
                return Err("Missing source".into());
            }
            job.write(
                Path::new(argument()?),
                Target::Final {
                    selection: "main".into(),
                    format: Format::Png,
                    presentation: false,
                },
            )?;
            Ok(json!(preview))
        }
        _ => Err("Unknown probe action".into()),
    }
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    println!("{}", run(&args)?);
    Ok(())
}
