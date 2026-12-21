use serde::Serialize;
use std::{path::{Path, PathBuf}, process::Stdio};
use tokio::process::{Child, Command};

#[derive(Debug, Clone, Serialize)]
pub struct JavaInfo { pub executable: String, pub major: Option<u32> }

pub fn detect_java() -> Option<JavaInfo> {
    let candidates = std::env::var_os("JAVA_HOME").map(|v| PathBuf::from(v).join("bin").join("java.exe"))
        .into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|p| p.join("java.exe")));
    for path in candidates {
        if path.is_file() {
            let Ok(output) = std::process::Command::new(&path).arg("-version").output() else { continue; };
            let text = String::from_utf8_lossy(&output.stderr);
            let major = text.split('"').nth(1).and_then(|s| s.split('.').next()).and_then(|s| s.parse().ok());
            return Some(JavaInfo { executable: path.to_string_lossy().to_string(), major });
        }
    }
    None
}

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("Installation introuvable : {0}")] Missing(String),
    #[error("Impossible de démarrer Java : {0}")] Io(#[from] std::io::Error),
}

pub async fn launch_client(java: &Path, version_dir: &Path, version_id: &str, username: &str, uuid: &str, access_token: &str, memory_gb: u32) -> Result<Child, LaunchError> {
    let jar = version_dir.join(format!("{version_id}.jar"));
    let json = version_dir.join(format!("{version_id}.json"));
    if !jar.is_file() || !json.is_file() { return Err(LaunchError::Missing(version_id.into())); }
    let metadata: serde_json::Value = serde_json::from_slice(&tokio::fs::read(json).await?)
        .map_err(|e| LaunchError::Missing(e.to_string()))?;
    let main_class = metadata.get("mainClass").and_then(|v| v.as_str()).unwrap_or("net.minecraft.client.main.Main");
    let mut command = Command::new(java);
    command.arg(format!("-Xms{}M", (memory_gb.max(2) * 512)))
        .arg(format!("-Xmx{}G", memory_gb.max(2)))
        .arg("-cp").arg(jar)
        .arg(main_class)
        .arg("--username").arg(username)
        .arg("--version").arg(version_id)
        .arg("--gameDir").arg(version_dir.parent().unwrap_or(version_dir))
        .arg("--assetsDir").arg(version_dir.parent().unwrap_or(version_dir).join("assets"))
        .arg("--assetIndex").arg(metadata.get("assets").and_then(|v| v.as_str()).unwrap_or("legacy"))
        .arg("--uuid").arg(uuid)
        .arg("--accessToken").arg(access_token)
        .arg("--userType").arg("msa")
        .arg("--versionType").arg("Movus");
    command.current_dir(version_dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Ok(command.spawn()?)
}
