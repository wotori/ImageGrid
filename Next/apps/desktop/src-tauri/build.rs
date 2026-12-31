fn main() {
    let app = tauri_build::AppManifest::new().commands(&[
        "sources",
        "account",
        "classic",
        "open_project",
        "recent_project",
        "close_project",
        "request",
        "studio",
        "watch_drop",
        "choose_inputs",
        "confirm_import",
        "cancel_import",
        "thumbnail",
        "relink",
        "export_preview",
        "export_project",
        "cancel_export",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(app)).unwrap();
}
