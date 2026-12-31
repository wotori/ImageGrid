fn main() {
    let app = tauri_build::AppManifest::new().commands(&["open_project", "close_project"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(app)).unwrap();
}
