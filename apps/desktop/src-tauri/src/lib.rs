mod commands;
mod state;
pub fn run() {
 tauri::Builder::default()
  .manage(state::AppState::default())
  .invoke_handler(tauri::generate_handler![commands::get_app_info])
  .run(tauri::generate_context!())
  .expect("error while running Movus");
}
