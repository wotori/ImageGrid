#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use imagegrid_desktop::session::{Reply, Request, Workspace};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
mod compat;
use imagegrid_desktop::account::{Account, Action as AccountAction};
#[tauri::command]
fn account(
    state: tauri::State<'_, Account>,
    action: AccountAction,
) -> Result<serde_json::Value, String> {
    state.handle(action)
}
mod export;
mod files;
mod recent;

#[tauri::command]
fn recent_project(app: tauri::AppHandle) -> Option<String> {
    recent::title(&app.path().app_config_dir().ok()?)
}

#[tauri::command]
async fn open_project(
    state: tauri::State<'_, Workspace>,
    create: bool,
    resume: Option<bool>,
    restore: Option<bool>,
    app: tauri::AppHandle,
) -> Result<Option<Reply>, String> {
    let config = app.path().app_config_dir().ok();
    let ws = state.inner().clone();
    if resume == Some(true) {
        return tauri::async_runtime::spawn_blocking(move || {
            let path = config
                .and_then(|d| recent::resolve(&d))
                .ok_or("Не удалось проверить недавний проект. Нажмите «Открыть проект…» и выберите папку заново.")?;
            ws.open(&path, false).map(Some)
        })
        .await
        .map_err(|_| "Открытие прервано.")?;
    }
    let source = if restore == Some(true) {
        if create {
            return Err("Выберите архив истории.".into());
        }
        let Some(archive) = rfd::AsyncFileDialog::new()
            .set_title("Папка с историей проекта")
            .pick_folder()
            .await
        else {
            return Ok(None);
        };
        Some(archive.path().to_owned())
    } else {
        None
    };
    let dialog = rfd::AsyncFileDialog::new();
    let choice = if source.is_some() {
        dialog
            .set_title("Где создать новую папку восстановленного проекта?")
            .pick_folder()
            .await
    } else if create {
        dialog
            .set_title("Новая папка проекта")
            .set_file_name("Новый проект")
            .save_file()
            .await
    } else {
        dialog
            .set_title("Папка проекта ImageGrid")
            .pick_folder()
            .await
    };
    let Some(dir) = choice else { return Ok(None) };
    let path = dir.path().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let path=if let Some(source)=source {
            let dest=path.join(format!("ImageGrid Restored {}", &uuid::Uuid::new_v4().simple().to_string()[..10]));
            imagegrid_storage::project::Project::restore_history(&source,&dest).map_err(|_| "Не удалось восстановить историю. Проверьте целостность архива, версию и место на диске.")?;
            dest
        }else{path};
        let reply = ws.open(&path, create)?;
        if let Some(dir) = config {
            let _ = recent::remember(
                &dir,
                &path,
                reply.view.project.clone(),
                reply.view.title.clone(),
            );
        }
        Ok(Some(reply))
    })
    .await
    .map_err(|_| "Открытие прервано.")?
}
#[tauri::command]
fn close_project(state: tauri::State<'_, Workspace>, session: String) {
    state.close(&session);
}
#[tauri::command]
async fn request(state: tauri::State<'_, Workspace>, request: Request) -> Result<Reply, String> {
    let ws = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || ws.request(request))
        .await
        .map_err(|_| "Действие прервано.")?
}
#[tauri::command]
async fn studio(
    state: tauri::State<'_, Workspace>,
    session: String,
    action: imagegrid_desktop::studio::StudioCommand,
) -> Result<serde_json::Value, String> {
    let s = state.get(&session)?;
    tauri::async_runtime::spawn_blocking(move || s.studio(action))
        .await
        .map_err(|_| "Действие прервано.")?
}
#[tauri::command]
async fn sources(
    state: tauri::State<'_, Workspace>,
    session: String,
    action: imagegrid_desktop::sources::Action,
) -> Result<serde_json::Value, String> {
    let s = state.get(&session)?;
    tauri::async_runtime::spawn_blocking(move || s.sources(action))
        .await
        .map_err(|_| "Импорт прерван.")?
}
fn main() {
    tauri::Builder::default()
        .manage(Workspace::default())
        .manage(Account::default())
        .manage(imagegrid_desktop::classic::Classic::default())
        .invoke_handler(tauri::generate_handler![
            account,
            sources,
            compat::classic,
            open_project,
            recent_project,
            close_project,
            request,
            studio,
            export::export_preview,
            export::export_project,
            export::cancel_export,
            files::watch_drop,
            files::choose_inputs,
            files::confirm_import,
            files::cancel_import,
            files::thumbnail,
            files::relink
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::DragDrop(tauri::DragDropEvent::Drop { paths, .. }) = event {
                window.state::<Workspace>().drop_files(paths.clone());
            }
        })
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
