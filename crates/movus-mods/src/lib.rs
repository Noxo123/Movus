use serde_json::Value;
use std::{path::Path, process::Command};
use tokio::fs;

#[derive(Debug, thiserror::Error)]
pub enum ModError {
    #[error("Réseau : {0}")] Network(#[from] reqwest::Error),
    #[error("Fichier : {0}")] Io(#[from] std::io::Error),
    #[error("JSON : {0}")] Json(#[from] serde_json::Error),
    #[error("Version de Minecraft requise introuvable. Installe d'abord la version vanilla.")]
    MissingBase,
    #[error("Installateur du loader : {0}")] Installer(String),
    #[error("Coordonnée Maven invalide : {0}")] Coordinate(String),
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ModInstallResult {
    pub loader: String,
    pub version_id: String,
    pub message: String,
    pub java_major: Option<u32>,
}

pub async fn install_fabric(mc: &str, loader: &str, root: &Path) -> Result<ModInstallResult, ModError> {
    validate_component(mc)?; validate_component(loader)?;
    let base_install = movus_installer::install_vanilla(mc, root).await.map_err(|e| ModError::Installer(e.to_string()))?;
    let client = reqwest::Client::builder().user_agent("MovusLauncher/0.2.0").build()?;
    let loader_version = if loader == "latest" {
        let available: Value = client.get(format!("https://meta.fabricmc.net/v2/versions/loader/{mc}"))
            .send().await?.error_for_status()?.json().await?;
        available.as_array().and_then(|items| items.first())
            .and_then(|item| item.pointer("/loader/version")).and_then(Value::as_str)
            .ok_or_else(|| ModError::Installer("Aucune version Fabric disponible pour cette version de Minecraft.".into()))?.to_owned()
    } else { loader.to_owned() };
    let endpoint = format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{loader_version}/profile/json");
    let profile: Value = client.get(endpoint).send().await?.error_for_status()?.json().await?;
    let id = profile.get("id").and_then(Value::as_str).ok_or_else(|| ModError::Installer("ID du profil Fabric absent".into()))?.to_owned();
    let base_path = root.join("versions").join(mc).join(format!("{mc}.json"));
    let base: Value = serde_json::from_slice(&fs::read(base_path).await?)?;
    let mut merged = base.clone();
    merged["id"] = Value::String(id.clone());
    if let Some(main) = profile.get("mainClass") { merged["mainClass"] = main.clone(); }
    let mut libraries = base.get("libraries").and_then(Value::as_array).cloned().unwrap_or_default();
    let fabric_libraries = profile.get("libraries").and_then(Value::as_array).cloned().unwrap_or_default();
    for lib in &fabric_libraries {
        if let Some(name) = lib.get("name").and_then(Value::as_str) {
            let url = lib.get("url").and_then(Value::as_str).unwrap_or("https://maven.fabricmc.net/");
            let (relative, file_name) = maven_path(name)?;
            let full_url = format!("{}{}", url.trim_end_matches('/').to_owned() + "/", relative.replace('\\', "/"));
            let destination = root.join("libraries").join(&relative);
            if let Some(parent) = destination.parent() { fs::create_dir_all(parent).await?; }
            if !destination.exists() {
                let bytes = client.get(&full_url).send().await?.error_for_status()?.bytes().await?;
                fs::write(&destination, bytes).await?;
            }
            libraries.push(serde_json::json!({"name": name, "url": url, "downloads": {"artifact": {"path": relative, "url": full_url, "size": fs::metadata(&destination).await?.len()}}}));
            let _ = file_name;
        }
    }
    merged["libraries"] = Value::Array(libraries);
    let version_dir = root.join("versions").join(&id);
    fs::create_dir_all(&version_dir).await?;
    let base_jar = root.join("versions").join(mc).join(format!("{mc}.jar"));
    fs::copy(base_jar, version_dir.join(format!("{id}.jar"))).await?;
    fs::write(version_dir.join(format!("{id}.json")), serde_json::to_vec_pretty(&merged)?).await?;
    Ok(ModInstallResult { loader: "Fabric".into(), version_id: id, message: "Profil Fabric créé avec les bibliothèques officielles du loader.".into(), java_major: base_install.java_major })
}

fn maven_path(coordinate: &str) -> Result<(String, String), ModError> {
    let parts: Vec<&str> = coordinate.split(':').collect();
    if parts.len() < 3 { return Err(ModError::Coordinate(coordinate.into())); }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).map(|s| format!("-{s}")).unwrap_or_default();
    let file = format!("{artifact}-{version}{classifier}.jar");
    Ok((format!("{group}/{artifact}/{version}/{file}"), file))
}

pub async fn install_forge(mc: &str, forge: &str, root: &Path, java: &Path) -> Result<ModInstallResult, ModError> {
    validate_component(mc)?; validate_component(forge)?;
    let base_install = movus_installer::install_vanilla(mc, root).await.map_err(|e| ModError::Installer(e.to_string()))?;
    let version = format!("{mc}-{forge}");
    let file = format!("forge-{version}-installer.jar");
    let url = format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{version}/{file}");
    run_official_installer("Forge", &url, &file, mc, root, java, base_install.java_major).await
}

pub async fn install_neoforge(mc: &str, neo: &str, root: &Path, java: &Path) -> Result<ModInstallResult, ModError> {
    validate_component(mc)?; validate_component(neo)?;
    let base_install = movus_installer::install_vanilla(mc, root).await.map_err(|e| ModError::Installer(e.to_string()))?;
    let file = format!("neoforge-{neo}-installer.jar");
    let url = format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{neo}/{file}");
    run_official_installer("NeoForge", &url, &file, mc, root, java, base_install.java_major).await
}

async fn run_official_installer(loader: &str, url: &str, file: &str, mc: &str, root: &Path, java: &Path, java_major: Option<u32>) -> Result<ModInstallResult, ModError> {
    let client = reqwest::Client::builder().user_agent("MovusLauncher/0.2.0").build()?;
    let bytes = client.get(url).send().await?.error_for_status()?.bytes().await?;
    let temp = root.join("installers");
    fs::create_dir_all(&temp).await?;
    let installer = temp.join(file);
    fs::write(&installer, bytes).await?;
    let output = Command::new(java).arg("-jar").arg(&installer).arg("--installClient").arg(root).output()
        .map_err(|e| ModError::Installer(e.to_string()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let output_text = if stderr.is_empty() { stdout } else { stderr };
        return Err(ModError::Installer(format!("{loader} : {}", output_text.chars().take(1800).collect::<String>())));
    }
    let version_id = find_installed_loader(root, loader, mc).await.unwrap_or_else(|| format!("{loader}-{mc}"));
    Ok(ModInstallResult { loader: loader.into(), version_id, message: format!("Installateur officiel {loader} exécuté. Vérifie le profil dans les installations."), java_major })
}

async fn find_installed_loader(root: &Path, loader: &str, mc: &str) -> Option<String> {
    let versions = root.join("versions");
    let mut entries = fs::read_dir(versions).await.ok()?;
    while let Some(entry) = entries.next_entry().await.ok()? {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.to_lowercase().contains(&loader.to_lowercase()) && name.contains(mc) { return Some(name); }
    }
    None
}

fn validate_component(value: &str) -> Result<(), ModError> {
    if value.is_empty() || value.len() > 80 || !value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+')) {
        return Err(ModError::Installer("Identifiant de version invalide.".into()));
    }
    Ok(())
}
