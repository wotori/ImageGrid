//! Offline Playwright fixture. A single disposable project per process.
//! The production WebView has no stdin bridge or configurable project root.
use imagegrid_desktop::session::Workspace;
use serde_json::{Value, json};
use std::io::{BufRead, Write};

fn main() -> Result<(), String> {
    let dir = std::env::args_os().nth(1).ok_or("Missing test directory")?;
    let path = std::path::Path::new(&dir);
    let ws = Workspace::default();
    let mut out = std::io::stdout().lock();
    for input in std::io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&input.unwrap()).unwrap();
        let args = &v["args"];
        let session = args["session"].as_str().unwrap_or_default();
        let call = || -> Result<Value, String> {
            match v["cmd"].as_str().unwrap() {
                "open_project" => Ok(json!(ws.open(path, false)?)),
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
                "thumbnail" => Ok(json!(
                    ws.get(session)?
                        .preview_png(args["item"].as_str().unwrap(), 384)?
                )),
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
