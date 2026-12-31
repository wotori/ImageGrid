use imagegrid_desktop::{media::Preview, session::Workspace};
use serde::Deserialize;
use tauri::{State, async_runtime::spawn_blocking};

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Files,
    Folder,
    Drop,
}

#[tauri::command]
pub async fn choose_inputs(
    state: State<'_, Workspace>,
    session: String,
    choice: Choice,
) -> Result<Option<Preview>, String> {
    let s = state.get(&session)?;
    let generation = s.media.generation();
    let paths = match choice {
        Choice::Drop => s.media.take_drop(),
        Choice::Files => rfd::AsyncFileDialog::new()
            .pick_files()
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|d| d.path().to_owned())
            .collect(),
        Choice::Folder => rfd::AsyncFileDialog::new()
            .pick_folder()
            .await
            .into_iter()
            .map(|d| d.path().to_owned())
            .collect(),
    };
    if paths.is_empty() {
        return Ok(None);
    }
    spawn_blocking(move || s.preview(paths, generation).map(Some))
        .await
        .map_err(|_| "Проверка прервана.")?
}
#[tauri::command]
pub async fn confirm_import(
    state: State<'_, Workspace>,
    session: String,
    token: String,
) -> Result<usize, String> {
    let s = state.get(&session)?;
    spawn_blocking(move || s.import(&token))
        .await
        .map_err(|_| "Импорт прерван.")?
}
#[tauri::command]
pub fn cancel_import(state: State<'_, Workspace>, session: String) -> Result<(), String> {
    state.get(&session)?.media.cancel();
    Ok(())
}
#[tauri::command]
pub async fn thumbnail(
    state: State<'_, Workspace>,
    session: String,
    item: String,
    side: u32,
) -> Result<tauri::ipc::Response, String> {
    let s = state.get(&session)?;
    spawn_blocking(move || s.preview_png(&item, side).map(tauri::ipc::Response::new))
        .await
        .map_err(|_| "Чтение прервано.")?
}
#[tauri::command]
pub async fn relink(
    state: State<'_, Workspace>,
    session: String,
    item: String,
) -> Result<bool, String> {
    let s = state.get(&session)?;
    let Some(choice) = rfd::AsyncFileDialog::new().pick_file().await else {
        return Ok(false);
    };
    let path = choice.path().to_owned();
    spawn_blocking(move || s.relink(&item, &path).map(|_| true))
        .await
        .map_err(|_| "Восстановление прервано.")?
}

#[tauri::command]
pub fn watch_drop(
    state: State<'_, Workspace>,
    session: String,
    ready: tauri::ipc::Channel<()>,
) -> Result<(), String> {
    state.get(&session)?.media.watch(ready)
}
