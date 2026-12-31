//! Offline Playwright fixture. A single disposable project per process.
//! The production WebView has no stdin bridge or configurable project root.
use imagegrid_desktop::{
    delivery::{Job, folder_name},
    session::Workspace,
};
use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn main() -> Result<(), String> {
    let dir = std::env::args_os().nth(1).ok_or("Missing test directory")?;
    let path = std::path::Path::new(&dir);
    let ws = Workspace::default();
    let account = imagegrid_desktop::account::Account::default();
    let reader = imagegrid_desktop::classic::Classic::default();
    let mut out = std::io::stdout().lock();
    for input in std::io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&input.unwrap()).unwrap();
        let args = &v["args"];
        let session = args["session"].as_str().unwrap_or_default();
        let call = || -> Result<Value, String> {
            match v["cmd"].as_str().unwrap() {
                "sources" => ws.get(session)?.sources(
                    serde_json::from_value(args["action"].clone()).map_err(|e| e.to_string())?,
                ),
                "account" => account.handle(
                    serde_json::from_value(args["action"].clone()).map_err(|e| e.to_string())?,
                ),
                "classic" => {
                    let a = &args["action"];
                    let key = a["key"].as_str().unwrap_or_default();
                    match a["op"].as_str().unwrap() {
                        "pick" => reader.pick(&path.parent().unwrap().join("shoot")),
                        "preview" => reader.preview(key, a["date"].as_str().unwrap()),
                        "cancel" => {
                            reader.cancel(key);
                            Ok(Value::Null)
                        }
                        "commit" => {
                            reader.commit(key, a["ticket"].as_str().unwrap(), path)?;
                            Ok(json!(ws.open(path, false)?))
                        }
                        _ => Err("Unknown test operation".into()),
                    }
                }
                "open_project" if args["restore"] == true => {
                    let parent = path.parent().unwrap();
                    let dest = parent.join("restored");
                    imagegrid_storage::project::Project::restore_history(
                        &parent.join("ImageGrid History"),
                        &dest,
                    )
                    .map_err(|e| format!("{e:?}"))?;
                    Ok(json!(ws.open(&dest, false)?))
                }
                "open_project" => Ok(json!(ws.open(path, false)?)),
                "export_preview" | "export_project" => {
                    let job = Job::begin(
                        ws.get(session)?,
                        args["token"].as_str().unwrap().into(),
                        args["revision"].as_u64().unwrap(),
                    )?;
                    if v["cmd"] == "export_preview" {
                        return Ok(json!(job.preview(args["selection"].as_str())?));
                    }
                    let name = args["name"].as_str().unwrap();
                    if !folder_name(name) {
                        return Err("Invalid name".into());
                    }
                    job.write(
                        &path.parent().unwrap().join(name),
                        serde_json::from_value(args["target"].clone())
                            .map_err(|e| e.to_string())?,
                    )?;
                    Ok(json!(true))
                }
                "close_project" => {
                    ws.close(session);
                    Ok(Value::Null)
                }
                "request" => Ok(json!(ws.request(
                    serde_json::from_value(args["request"].clone()).map_err(|e| e.to_string())?
                )?)),
                "studio" => ws.get(session)?.studio(
                    serde_json::from_value(args["action"].clone()).map_err(|e| e.to_string())?,
                ),
                "thumbnail" => Ok(json!(ws.get(session)?.preview_png(
                    args["item"].as_str().unwrap(),
                    serde_json::from_value(args["side"].clone()).map_err(|e| e.to_string())?
                )?)),
                "watch_drop" | "recent_project" => Ok(Value::Null),
                _ => Err("Unknown test command".into()),
            }
        };
        writeln!(
            out,
            "{}",
            match call() {
                Ok(value) => json!({"ok":value}),
                Err(error) => json!({"error":error}),
            }
        )
        .unwrap();
        out.flush().unwrap();
    }
    Ok(())
}
