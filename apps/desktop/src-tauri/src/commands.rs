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
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", "https://microsoft.com/devicelogin"]).spawn();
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
    keyring::Entry::new("Movus", "minecraft-refresh-token").map_err(|e| e.to_string())?
        .set_password(&account.refresh_token).map_err(|e| format!("Impossible de sécuriser le jeton de renouvellement : {e}"))?;
    keyring::Entry::new("Movus", "minecraft-account-id").map_err(|e| e.to_string())?
        .set_password(&account.id).map_err(|e| e.to_string())?;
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
pub fn detect_java_runtime(app: AppHandle) -> Option<movus_launcher::JavaInfo> {
    let root = app.path().app_data_dir().ok()?.join("runtimes");
    movus_launcher::detect_java_in(&root).or_else(movus_launcher::detect_java)
}

#[tauri::command]
pub async fn launch_minecraft(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
    username: String,
    account_id: Option<String>,
    memory_gb: u32,
    offline: bool,
) -> Result<u32, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?.join("minecraft");
    let version_dir = root.join("versions").join(&version_id);
    let metadata_path = version_dir.join(format!("{version_id}.json"));
    let metadata: serde_json::Value = serde_json::from_slice(&tokio::fs::read(&metadata_path).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let major = metadata.pointer("/javaVersion/majorVersion").and_then(|v| v.as_u64())
        .or_else(|| metadata.get("inheritsFrom").and_then(|v| v.as_str()).and_then(|parent| {
            let path = root.join("versions").join(parent).join(format!("{parent}.json"));
            std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .and_then(|base| base.pointer("/javaVersion/majorVersion").and_then(|v| v.as_u64()))
        })).unwrap_or_else(|| movus_installer::infer_java_major(&version_id, None) as u64) as u32;
    let runtimes = app.path().app_data_dir().map_err(|e| e.to_string())?.join("runtimes");
    let java = movus_launcher::detect_java_in(&runtimes.join(format!("temurin-{major}")))
        .or_else(|| movus_launcher::detect_java().filter(|j| j.major == Some(major)))
        .ok_or_else(|| format!("Java {major} requis. Installe le runtime depuis Paramètres > Java."))?;
    let (uuid, token) = if offline {
        let digest = format!("{:x}", md5::compute(format!("OfflinePlayer:{username}")));
        (digest, String::new())
    } else {
        let id = account_id.ok_or("Sélectionne un compte Microsoft officiel.")?;
        let stored_id = keyring::Entry::new("Movus", "minecraft-account-id")
            .map_err(|e| e.to_string())?.get_password().map_err(|_| "Compte Microsoft non enregistré dans Windows.".to_string())?;
        if stored_id != id { return Err("Le compte Microsoft sélectionné ne correspond pas au jeton sécurisé.".into()); }
        let refresh = keyring::Entry::new("Movus", "minecraft-refresh-token")
            .map_err(|e| e.to_string())?.get_password().map_err(|_| "Jeton de renouvellement absent. Reconnecte ton compte.".to_string())?;
        let client_id = std::env::var("MOVUS_MICROSOFT_CLIENT_ID").map_err(|_| "Client ID Microsoft manquant.".to_string())?;
        let renewed = movus_auth::refresh_minecraft_session(&client_id, &refresh).await.map_err(|e| e.to_string())?;
        if renewed.id != id { return Err("Microsoft a renvoyé un autre profil. Reconnecte le bon compte.".into()); }
        keyring::Entry::new("Movus", "minecraft-access-token").map_err(|e| e.to_string())?
            .set_password(&renewed.access_token).map_err(|e| e.to_string())?;
        keyring::Entry::new("Movus", "minecraft-refresh-token").map_err(|e| e.to_string())?
            .set_password(&renewed.refresh_token).map_err(|e| e.to_string())?;
        *state.microsoft_account.lock().map_err(|e| e.to_string())? = Some(renewed.clone());
        (id, renewed.access_token)
    };
    let mut child = movus_launcher::launch_client(
        std::path::Path::new(&java.executable), &version_dir, &version_id,
        &username, &uuid, &token, memory_gb, offline
    ).await.map_err(|e| e.to_string())?;
    child.id().ok_or("Java a démarré mais son identifiant de processus est indisponible.".into())
}

#[tauri::command]
pub async fn install_java_runtime(app: AppHandle, major: u32) -> Result<movus_launcher::RuntimeInstallResult, String> {
    if !matches!(major, 8 | 16 | 17 | 21 | 25) {
        return Err("Version Java non prise en charge par l'installateur Movus. Choisis 8, 17, 21 ou 25.".into());
    }
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?.join("runtimes");
    movus_launcher::install_java_runtime(&root, major).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn repair_minecraft_version(app: AppHandle, version_id: String) -> Result<movus_installer::InstallResult, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?.join("minecraft");
    movus_installer::install_vanilla(&version_id, &root).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_fabric_loader(app: AppHandle, minecraft_version: String, loader_version: String) -> Result<movus_mods::ModInstallResult, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?.join("minecraft");
    movus_mods::install_fabric(&minecraft_version, &loader_version, &root).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_forge_loader(app: AppHandle, minecraft_version: String, loader_version: String) -> Result<movus_mods::ModInstallResult, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?.join("minecraft");
    let runtimes = app.path().app_data_dir().map_err(|e| e.to_string())?.join("runtimes");
    let base_json = root.join("versions").join(&minecraft_version).join(format!("{minecraft_version}.json"));
    let base: serde_json::Value = serde_json::from_slice(&tokio::fs::read(base_json).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let major = movus_installer::infer_java_major(&minecraft_version, base.pointer("/javaVersion/majorVersion").and_then(|v| v.as_u64()).map(|v| v as u32));
    let java = movus_launcher::detect_java_in(&runtimes.join(format!("temurin-{major}")))
        .or_else(|| movus_launcher::detect_java().filter(|j| j.major == Some(major)))
        .ok_or_else(|| format!("Java {major} requis. Installe ce runtime depuis Movus."))?;
    movus_mods::install_forge(&minecraft_version, &loader_version, &root, std::path::Path::new(&java.executable)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_neoforge_loader(app: AppHandle, minecraft_version: String, loader_version: String) -> Result<movus_mods::ModInstallResult, String> {
    let root = app.path().app_data_dir().map_err(|e| e.to_string())?.join("minecraft");
    let runtimes = app.path().app_data_dir().map_err(|e| e.to_string())?.join("runtimes");
    let base_json = root.join("versions").join(&minecraft_version).join(format!("{minecraft_version}.json"));
    let base: serde_json::Value = serde_json::from_slice(&tokio::fs::read(base_json).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let major = base.pointer("/javaVersion/majorVersion").and_then(|v| v.as_u64()).unwrap_or(21) as u32;
    let java = movus_launcher::detect_java_in(&runtimes.join(format!("temurin-{major}")))
        .or_else(|| movus_launcher::detect_java().filter(|j| j.major == Some(major)))
        .ok_or_else(|| format!("Java {major} requis. Installe ce runtime depuis Movus."))?;
    movus_mods::install_neoforge(&minecraft_version, &loader_version, &root, std::path::Path::new(&java.executable)).await.map_err(|e| e.to_string())
}
