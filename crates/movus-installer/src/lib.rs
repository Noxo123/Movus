use futures_util::stream::{FuturesUnordered, StreamExt};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::{path::{Path, PathBuf}, sync::Arc};
use tokio::{fs, io::AsyncWriteExt, sync::Semaphore};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub time: Option<String>,
    #[serde(rename = "releaseTime")]
    pub release_time: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VersionManifest { versions: Vec<VersionSummary> }

#[derive(Debug, Deserialize, Serialize)]
struct VersionMetadata {
    id: String,
    downloads: Option<Downloads>,
    libraries: Option<Vec<Library>>,
    #[serde(rename = "assetIndex")]
    asset_index: Option<AssetIndex>,
    assets: Option<String>,
    #[serde(rename = "mainClass")]
    main_class: Option<String>,
    #[serde(default)]
    arguments: Arguments,
    #[serde(rename = "minecraftArguments")]
    minecraft_arguments: Option<String>,
    #[serde(rename = "javaVersion")]
    java_version: Option<JavaVersion>,
    logging: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Downloads { client: Option<Artifact> }
#[derive(Debug, Deserialize, Serialize, Clone)]
struct Artifact { url: String, sha1: Option<String>, size: Option<u64> }
#[derive(Debug, Deserialize, Serialize)]
struct Library { name: Option<String>, url: Option<String>, downloads: Option<LibraryDownloads>, rules: Option<Vec<Rule>>, natives: Option<std::collections::HashMap<String, String>> }
#[derive(Debug, Deserialize, Serialize)]
struct LibraryDownloads { artifact: Option<LibraryArtifact>, classifiers: Option<std::collections::HashMap<String, LibraryArtifact>> }
#[derive(Debug, Deserialize, Serialize)]
struct LibraryArtifact { path: String, url: String, sha1: Option<String>, size: Option<u64> }
#[derive(Debug, Deserialize, Serialize)]
struct AssetIndex { id: String, url: String, sha1: Option<String> }
#[derive(Debug, Deserialize, Serialize, Default)]
struct Arguments { jvm: Option<Vec<serde_json::Value>>, game: Option<Vec<serde_json::Value>> }
#[derive(Debug, Deserialize, Serialize)]
struct JavaVersion { #[serde(rename = "majorVersion")] major_version: u32 }
#[derive(Debug, Deserialize, Serialize)]
struct Rule { action: String, os: Option<RuleOs> }
#[derive(Debug, Deserialize, Serialize)]
struct RuleOs { name: Option<String>, arch: Option<String> }

#[derive(Debug, Clone, Serialize)]
pub struct InstallResult {
    pub version_id: String,
    pub game_dir: String,
    pub client_jar: String,
    pub libraries_downloaded: usize,
    pub assets_downloaded: usize,
    pub java_major: Option<u32>,
}

#[derive(Debug, thiserror::Error)]
pub enum InstallerError {
    #[error("Réseau : {0}")] Network(#[from] reqwest::Error),
    #[error("Fichier : {0}")] Io(#[from] std::io::Error),
    #[error("JSON : {0}")] Json(#[from] serde_json::Error),
    #[error("Version inconnue : {0}")] UnknownVersion(String),
    #[error("Le manifeste ne contient pas de client pour cette version")] MissingClient,
    #[error("Téléchargement invalide : {0}")] Integrity(String),
    #[error("Métadonnées invalides : {0}")] Invalid(String),
}

pub async fn list_versions() -> Result<Vec<VersionSummary>, InstallerError> {
    let client = reqwest::Client::builder().user_agent("MovusLauncher/0.2.0").build()?;
    let manifest: VersionManifest = client.get(MANIFEST_URL).send().await?.error_for_status()?.json().await?;
    Ok(manifest.versions)
}

pub async fn install_vanilla(version_id: &str, root: &Path) -> Result<InstallResult, InstallerError> {
    let versions = list_versions().await?;
    let version = versions.iter().find(|v| v.id == version_id)
        .ok_or_else(|| InstallerError::UnknownVersion(version_id.to_owned()))?;
    let client = reqwest::Client::builder().user_agent("MovusLauncher/0.2.0").build()?;
    let metadata: VersionMetadata = client.get(&version.url).send().await?.error_for_status()?.json().await?;
    if metadata.id != version_id { return Err(InstallerError::Invalid("L'identifiant des métadonnées ne correspond pas.".into())); }
    let base = root.join("versions").join(version_id);
    fs::create_dir_all(&base).await?;
    let client_artifact = metadata.downloads.as_ref().and_then(|d| d.client.as_ref()).ok_or(InstallerError::MissingClient)?;
    let jar_path = base.join(format!("{version_id}.jar"));
    download_checked(&client, &client_artifact.url, &jar_path, client_artifact.sha1.as_deref()).await?;
    let json_path = base.join(format!("{version_id}.json"));
    fs::write(&json_path, serde_json::to_vec_pretty(&metadata)?).await?;
    if let Some(logging_file) = metadata.logging.as_ref().and_then(|logging| logging.pointer("/client/file")) {
        if let (Some(url), Some(id)) = (logging_file.get("url").and_then(|v| v.as_str()), logging_file.get("id").and_then(|v| v.as_str())) {
            let path = root.join("assets").join("log_configs").join(id);
            let hash = logging_file.get("sha1").and_then(|v| v.as_str());
            download_checked(&client, url, &path, hash).await?;
        }
    }

    let libraries_dir = root.join("libraries");
    let semaphore = Arc::new(Semaphore::new(8));
    let mut tasks = FuturesUnordered::new();
    if let Some(libraries) = &metadata.libraries {
        for lib in libraries {
            if !allowed_on_windows(lib.rules.as_deref()) { continue; }
            if lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()).is_none() {
                if let Some(name) = &lib.name {
                    let parts: Vec<&str> = name.split(':').collect();
                    if parts.len() >= 3 {
                        let group = parts[0].replace('.', "/");
                        let artifact = parts[1];
                        let version = parts[2];
                        let classifier = parts.get(3).map(|s| format!("-{s}")).unwrap_or_default();
                        let relative = format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.jar");
                        let base_url = lib.url.as_deref().unwrap_or("https://libraries.minecraft.net/");
                        let url = format!("{}{relative}", if base_url.ends_with('/') { base_url.to_owned() } else { format!("{base_url}/") });
                        let path = libraries_dir.join(&relative);
                        let client = client.clone();
                        let sem = semaphore.clone();
                        tasks.push(tokio::spawn(async move {
                            let _permit = sem.acquire_owned().await.map_err(|e| InstallerError::Invalid(e.to_string()))?;
                            download_checked(&client, &url, &path, None).await
                        }));
                    }
                }
            }
            if let Some(downloads) = &lib.downloads {
                if let Some(a) = &downloads.artifact {
                    let path = libraries_dir.join(&a.path);
                    let url = a.url.clone();
                    let hash = a.sha1.clone();
                    let client = client.clone();
                    let sem = semaphore.clone();
                    tasks.push(tokio::spawn(async move {
                        let _permit = sem.acquire_owned().await.map_err(|e| InstallerError::Invalid(e.to_string()))?;
                        download_checked(&client, &url, &path, hash.as_deref()).await
                    }));
                }
                if let (Some(natives), Some(classifiers)) = (&lib.natives, &downloads.classifiers) {
                    if let Some(native_key) = natives.get("windows") {
                        let native_key = native_key.replace("${arch}", "64");
                        if let Some(native) = classifiers.get(&native_key) {
                            let path = libraries_dir.join(&native.path);
                            let url = native.url.clone();
                            let hash = native.sha1.clone();
                            let client = client.clone();
                            let sem = semaphore.clone();
                            tasks.push(tokio::spawn(async move {
                                let _permit = sem.acquire_owned().await.map_err(|e| InstallerError::Invalid(e.to_string()))?;
                                download_checked(&client, &url, &path, hash.as_deref()).await
                            }));
                        }
                    }
                }
            }
        }
    }
    let mut libraries_downloaded = 0;
    while let Some(result) = tasks.next().await {
        result.map_err(|e| InstallerError::Invalid(e.to_string()))??;
        libraries_downloaded += 1;
    }

    let mut assets_downloaded = 0;
    if let Some(index) = &metadata.asset_index {
        let indexes = root.join("assets").join("indexes");
        fs::create_dir_all(&indexes).await?;
        let index_path = indexes.join(format!("{}.json", index.id));
        download_checked(&client, &index.url, &index_path, index.sha1.as_deref()).await?;
        #[derive(Deserialize)]
        struct AssetIndexFile { objects: std::collections::HashMap<String, AssetObject> }
        #[derive(Deserialize)]
        struct AssetObject { hash: String, size: Option<u64> }
        let index_data: AssetIndexFile = serde_json::from_slice(&fs::read(index_path).await?)?;
        let objects = Arc::new(index_data.objects.into_values().collect::<Vec<_>>());
        let mut asset_tasks = FuturesUnordered::new();
        for object in objects.iter() {
            if object.hash.len() < 2 { continue; }
            let relative = format!("{}/{}", &object.hash[..2], object.hash);
            let path = root.join("assets").join("objects").join(&relative);
            let url = format!("https://resources.download.minecraft.net/{relative}");
            let hash = object.hash.clone();
            let client = client.clone();
            let sem = semaphore.clone();
            asset_tasks.push(tokio::spawn(async move {
                let _permit = sem.acquire_owned().await.map_err(|e| InstallerError::Invalid(e.to_string()))?;
                download_checked(&client, &url, &path, Some(&hash)).await
            }));
        }
        while let Some(result) = asset_tasks.next().await {
            result.map_err(|e| InstallerError::Invalid(e.to_string()))??;
            assets_downloaded += 1;
        }
    }

    Ok(InstallResult {
        version_id: metadata.id,
        game_dir: root.to_string_lossy().to_string(),
        client_jar: jar_path.to_string_lossy().to_string(),
        libraries_downloaded,
        assets_downloaded,
        java_major: Some(infer_java_major(version_id, metadata.java_version.map(|j| j.major_version))),
    })
}

fn allowed_on_windows(rules: Option<&[Rule]>) -> bool {
    let Some(rules) = rules else { return true; };
    let mut allowed = false;
    for rule in rules {
        let matches = rule.os.as_ref().map(|os| os.name.as_deref().map(|n| n == "windows").unwrap_or(true)).unwrap_or(true);
        if matches { allowed = rule.action == "allow"; }
    }
    allowed
}

async fn download_checked(client: &reqwest::Client, url: &str, path: &Path, expected_sha1: Option<&str>) -> Result<(), InstallerError> {
    if let Some(parent) = path.parent() { fs::create_dir_all(parent).await?; }
    if path.exists() {
        if let Some(expected) = expected_sha1 {
            let bytes = fs::read(path).await?;
            let actual = hex::encode(Sha1::digest(&bytes));
            if actual.eq_ignore_ascii_case(expected) { return Ok(()); }
        } else { return Ok(()); }
    }
    let response = client.get(url).send().await?.error_for_status()?;
    let bytes = response.bytes().await?;
    if let Some(expected) = expected_sha1 {
        let actual = hex::encode(Sha1::digest(&bytes));
        if !actual.eq_ignore_ascii_case(expected) { return Err(InstallerError::Integrity(url.to_owned())); }
    }
    let temp = PathBuf::from(format!("{}.part", path.to_string_lossy()));
    let mut file = fs::File::create(&temp).await?;
    file.write_all(&bytes).await?;
    file.flush().await?;
    drop(file);
    if path.exists() { fs::remove_file(path).await?; }
    fs::rename(temp, path).await?;
    Ok(())
}

pub fn infer_java_major(version_id: &str, declared: Option<u32>) -> u32 {
    if let Some(major) = declared { return major; }
    let parts: Vec<&str> = version_id.split('.').collect();
    if parts.first() == Some(&"1") {
        match parts.get(1).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0) {
            17 => 16,
            18..=20 => 17,
            21..=24 => 21,
            25..=u32::MAX => 25,
            _ => 8,
        }
    } else { 21 }
}
