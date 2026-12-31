#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use imagegrid_storage::project::{Access, Project};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

#[derive(Default)]
struct Workspace(Mutex<Option<(String, Project)>>);
#[derive(Serialize)]
struct Info {
    session: String,
    title: String,
    revision: u64,
    count: usize,
}

#[tauri::command]
async fn open_project(state: tauri::State<'_, Workspace>) -> Result<Option<Info>, String> {
    let Some(dir) = rfd::AsyncFileDialog::new().pick_folder().await else {
        return Ok(None);
    };
    let path = dir.path().to_owned();
    let (project, info) = tauri::async_runtime::spawn_blocking(move || {
        let project = Project::open(&path, Access::ReadOnly)
            .map_err(|_| "Не удалось открыть проект ImageGrid.")?;
        let meta = project
            .metadata()
            .map_err(|_| "Не удалось прочитать проект.")?;
        let count = project
            .items()
            .map_err(|_| "Проверьте версию проекта.")?
            .len();
        Ok::<_, String>((
            project,
            Info {
                session: Uuid::new_v4().to_string(),
                title: meta.title,
                revision: meta.revision,
                count,
            },
        ))
    })
    .await
    .map_err(|_| "Открытие прервано.")??;
    *state.0.lock().map_err(|_| "Сеанс занят.")? = Some((info.session.clone(), project));
    Ok(Some(info))
}

#[tauri::command]
fn close_project(state: tauri::State<'_, Workspace>, session: String) {
    if let Ok(mut open) = state.0.lock()
        && open.as_ref().is_some_and(|(key, _)| key == &session)
    {
        *open = None;
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Workspace::default())
        .invoke_handler(tauri::generate_handler![open_project, close_project])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("ImageGrid Next")
                .inner_size(1180., 790.)
                .min_inner_size(760., 560.)
                .on_navigation(|url| {
                    let local = matches!(
                        (url.scheme(), url.host_str()),
                        ("tauri", Some("localhost")) | ("http", Some("tauri.localhost"))
                    );
                    let dev = cfg!(debug_assertions)
                        && url.scheme() == "http"
                        && url.host_str() == Some("127.0.0.1")
                        && url.port() == Some(1420);
                    local || dev
                })
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("desktop runtime failed");
}
