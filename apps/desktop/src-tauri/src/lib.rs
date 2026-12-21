mod commands;
mod state;

pub fn run() {
    tauri::Builder::default()
        .manage(state::AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::begin_microsoft_login,
            commands::complete_microsoft_login,
            commands::list_minecraft_versions,
            commands::install_minecraft_version,
            commands::detect_java_runtime,
            commands::launch_minecraft,
            commands::install_java_runtime
        ])
        .run(tauri::generate_context!())
        .expect("error while running Movus");
}
