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
            commands::install_java_runtime,
            commands::repair_minecraft_version,
            commands::install_fabric_loader,
            commands::install_forge_loader,
            commands::install_neoforge_loader
        ])
        .run(tauri::generate_context!())
        .expect("error while running Movus");
}
