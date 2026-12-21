use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::state::AppState;

#[derive(Serialize)]
pub struct AppInfo { name: &'static str, version: &'static str, platform: &'static str }
#[tauri::command]
pub fn get_app_info() -> AppInfo {
    AppInfo { name: "Movus", version: env!("CARGO_PKG_VERSION"), platform: "windows" }
}

#[derive(Serialize)]
pub struct DeviceLoginInfo {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
    pub device_code: String,
}

#[tauri::command]
pub async fn begin_microsoft_login() -> Result<DeviceLoginInfo, String> {
    let client_id = std::env::var("MOVUS_MICROSOFT_CLIENT_ID").map_err(|_| "Client ID manquant. Définis MOVUS_MICROSOFT_CLIENT_ID dans ton environnement Windows.".to_string())?;
    let code = movus_auth::begin_device_login(&client_id).await.map_err(|e| e.to_string())?;
    Ok(DeviceLoginInfo {
        user_code: code.user_code,
        verification_uri: code.verification_uri,
        expires_in: code.expires_in,
        interval: code.interval,
        message: code.message,
        device_code: code.device_code,
    })
}

#[derive(Serialize)]
pub struct AccountInfo { pub id: String, pub name: String }

#[tauri::command]
pub async fn complete_microsoft_login(
    device_code: String,
    interval: u64,
    expires_in: u64,
    state: State<'_, AppState>,
) -> Result<AccountInfo, String> {
    let client_id = std::env::var("MOVUS_MICROSOFT_CLIENT_ID").map_err(|_| "Client ID Microsoft non configuré.".to_string())?;
    let device = movus_auth::DeviceCode {
        device_code, user_code: String::new(), verification_uri: String::new(),
        expires_in, interval, message: String::new(),
    };
    let account = movus_auth::finish_device_login(&client_id, &device).await.map_err(|e| e.to_string())?;
    let entry = keyring::Entry::new("Movus", "minecraft-access-token").map_err(|e| format!("Credential Manager : {e}"))?;
    entry.set_password(&account.access_token).map_err(|e| format!("Impossible de sécuriser le jeton : {e}"))?;
    let result = AccountInfo { id: account.id.clone(), name: account.name.clone() };
    *state.microsoft_account.lock().map_err(|e| e.to_string())? = Some(account);
    Ok(result)
}

#[tauri::command]
pub async fn list_minecraft_versions() -> Result<Vec<movus_installer::VersionSummary>, String> {
    movus_installer::list_versions().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_minecraft_version(app: AppHandle, version_id: String) -> Result<movus_installer::InstallResult, String> {
    if version_id.trim().is_empty() { return Err("Sélectionne une version Minecraft.".into()); }
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?.join("minecraft");
    movus_installer::install_vanilla(&version_id, &root).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn detect_java_runtime() -> Option<movus_launcher::JavaInfo> {
    movus_launcher::detect_java()
}
