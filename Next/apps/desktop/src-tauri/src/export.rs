use imagegrid_desktop::{
    delivery::{Job, Target, folder_name},
    session::Workspace,
};
use imagegrid_storage::export::Preview;
use tauri::{State, async_runtime::spawn_blocking};

#[tauri::command]
pub async fn export_preview(
    state: State<'_, Workspace>,
    session: String,
    token: String,
    revision: u64,
    selection: Option<String>,
) -> Result<Preview, String> {
    let job = Job::begin(state.get(&session)?, token, revision)?;
    spawn_blocking(move || job.preview(selection.as_deref()))
        .await
        .map_err(|_| "Проверка прервана.")?
}
#[tauri::command]
pub fn cancel_export(
    state: State<'_, Workspace>,
    session: String,
    token: String,
) -> Result<bool, String> {
    Ok(state.get(&session)?.delivery.cancel(&token))
}
#[tauri::command]
pub async fn export_project(
    state: State<'_, Workspace>,
    session: String,
    token: String,
    revision: u64,
    name: String,
    target: Target,
) -> Result<bool, String> {
    if !folder_name(&name) {
        return Err("Укажите имя новой папки без пути.".into());
    }
    let job = Job::begin(state.get(&session)?, token, revision)?;
    let Some(parent) = rfd::AsyncFileDialog::new()
        .set_title(format!("Где создать папку «{name}»?"))
        .pick_folder()
        .await
    else {
        return Ok(false);
    };
    let dest = parent.path().join(name);
    spawn_blocking(move || job.write(&dest, target).map(|_| true))
        .await
        .map_err(|_| "Экспорт прерван.")?
}
