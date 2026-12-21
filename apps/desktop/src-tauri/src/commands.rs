use serde::Serialize;
#[derive(Serialize)]
pub struct AppInfo { name: &'static str, version: &'static str, platform: &'static str }
#[tauri::command]
pub fn get_app_info() -> AppInfo {
 AppInfo { name: "Movus", version: env!("CARGO_PKG_VERSION"), platform: "windows" }
}
