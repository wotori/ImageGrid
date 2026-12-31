use imagegrid_desktop::{classic::Classic, session::Workspace};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{Manager, State, async_runtime::spawn_blocking};
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Pick,
    Preview { key: String, date: String },
    Commit { key: String, ticket: String },
    Cancel { key: String },
}
#[tauri::command]
pub async fn classic(
    app: tauri::AppHandle,
    reader: State<'_, Classic>,
    state: State<'_, Workspace>,
    action: Command,
) -> Result<Value, String> {
    let reader = reader.inner().clone();
    let ws = state.inner().clone();
    let config = app.path().app_config_dir().ok();
    let choice = match &action {
        Command::Pick => Some("Съёмка Classic или .ImageGrid"),
        Command::Commit { .. } => Some("Где создать новую папку проекта Next?"),
        _ => None,
    };
    let dir = if let Some(title) = choice {
        let Some(dir) = rfd::AsyncFileDialog::new()
            .set_title(title)
            .pick_folder()
            .await
        else {
            return Ok(Value::Null);
        };
        Some(dir.path().to_owned())
    } else {
        None
    };
    spawn_blocking(move || match action {
        Command::Pick => reader.pick(&dir.ok_or("Нет папки")?),
        Command::Preview { key, date } => reader.preview(&key, &date),
        Command::Cancel { key } => {
            reader.cancel(&key);
            Ok(Value::Null)
        }
        Command::Commit { key, ticket } => {
            let dest = dir.ok_or("Нет папки")?.join(format!(
                "ImageGrid Classic {}",
                &uuid::Uuid::new_v4().simple().to_string()[..10]
            ));
            reader.commit(&key, &ticket, &dest)?;
            let reply = ws.open(&dest, false)?;
            if let Some(path) = config {
                let _ = crate::recent::remember(
                    &path,
                    &dest,
                    reply.view.project.clone(),
                    reply.view.title.clone(),
                );
            }
            Ok(json!(reply))
        }
    })
    .await
    .map_err(|_| "Чтение архива прервано.")?
}
