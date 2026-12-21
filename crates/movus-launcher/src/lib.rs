use serde::Serialize;
use std::{fs, io::Cursor, path::{Path, PathBuf}, process::Stdio};
use tokio::process::{Child, Command};
use zip::ZipArchive;

#[derive(Debug, Clone, Serialize)]
pub struct JavaInfo { pub executable: String, pub major: Option<u32> }

pub fn detect_java() -> Option<JavaInfo> {
    let path_env = std::env::var_os("PATH").unwrap_or_default();
    let candidates = std::env::var_os("JAVA_HOME").map(|v| PathBuf::from(v).join("bin").join("java.exe"))
        .into_iter().chain(std::env::split_paths(&path_env).map(|p| p.join("java.exe")));
    for path in candidates {
        if path.is_file() {
            let Ok(output) = std::process::Command::new(&path).arg("-version").output() else { continue; };
            let text = String::from_utf8_lossy(&output.stderr);
            let major = parse_java_major(&text);
            return Some(JavaInfo { executable: path.to_string_lossy().to_string(), major });
        }
    }
    None
}

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("Installation introuvable : {0}")] Missing(String),
    #[error("Impossible de démarrer Java : {0}")] Io(#[from] std::io::Error),
    #[error("Téléchargement Java : {0}")] Network(#[from] reqwest::Error),
    #[error("Métadonnées invalides : {0}")] Json(#[from] serde_json::Error),
    #[error("Archive native invalide : {0}")] Zip(#[from] zip::result::ZipError),
}

pub async fn launch_client(
    java: &Path, version_dir: &Path, version_id: &str, username: &str, uuid: &str,
    access_token: &str, memory_gb: u32, offline: bool,
) -> Result<Child, LaunchError> {
    let json = version_dir.join(format!("{version_id}.json"));
    if !json.is_file() { return Err(LaunchError::Missing(version_id.into())); }
    let mut metadata: serde_json::Value = serde_json::from_slice(&tokio::fs::read(&json).await?)?;
    let root = version_dir.parent().unwrap_or(version_dir);
    if let Some(parent_id) = metadata.get("inheritsFrom").and_then(|v| v.as_str()) {
        let parent_json = root.join("versions").join(parent_id).join(format!("{parent_id}.json"));
        if parent_json.is_file() {
            let parent: serde_json::Value = serde_json::from_slice(&tokio::fs::read(parent_json).await?)?;
            let mut libraries = parent.get("libraries").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            libraries.extend(metadata.get("libraries").and_then(|v| v.as_array()).cloned().unwrap_or_default());
            metadata["libraries"] = serde_json::Value::Array(libraries);
            for key in ["assets", "assetIndex", "minecraftArguments", "javaVersion", "logging", "mainClass"] {
                if metadata.get(key).is_none() { if let Some(value) = parent.get(key) { metadata[key] = value.clone(); } }
            }
            if let Some(parent_args) = parent.get("arguments").and_then(|v| v.as_object()) {
                let mut merged_args = parent_args.clone();
                if let Some(child_args) = metadata.get("arguments").and_then(|v| v.as_object()) {
                    for key in ["jvm", "game"] {
                        let mut values = parent_args.get(key).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                        values.extend(child_args.get(key).and_then(|v| v.as_array()).cloned().unwrap_or_default());
                        if !values.is_empty() { merged_args.insert(key.to_owned(), serde_json::Value::Array(values)); }
                    }
                }
                metadata["arguments"] = serde_json::Value::Object(merged_args);
            }
        }
    }
    let mut jar = version_dir.join(format!("{version_id}.jar"));
    if !jar.is_file() {
        if let Some(parent_id) = metadata.get("inheritsFrom").and_then(|v| v.as_str()) {
            jar = root.join("versions").join(parent_id).join(format!("{parent_id}.jar"));
        }
    }
    if !jar.is_file() { return Err(LaunchError::Missing(format!("client JAR pour {version_id}"))); }
    let libraries_dir = root.join("libraries");
    let assets_dir = root.join("assets");
    let natives_dir = version_dir.join("natives");
    tokio::fs::create_dir_all(&natives_dir).await?;

    let mut classpath = Vec::<String>::new();
    if let Some(libraries) = metadata.get("libraries").and_then(|v| v.as_array()) {
        for library in libraries {
            if !allowed_library(library) { continue; }
            if let Some(path) = library.pointer("/downloads/artifact/path").and_then(|v| v.as_str()) {
                let full = libraries_dir.join(path);
                if full.is_file() { classpath.push(full.to_string_lossy().to_string()); }
            }
            if let Some(classifiers) = library.pointer("/downloads/classifiers").and_then(|v| v.as_object()) {
                if let Some(native) = classifiers.get("natives-windows-64").or_else(|| classifiers.get("natives-windows")) {
                    if let Some(path) = native.get("path").and_then(|v| v.as_str()) {
                        let native_jar = libraries_dir.join(path);
                        if native_jar.is_file() { extract_natives(&native_jar, &natives_dir)?; }
                    }
                }
            } else if let Some(name) = library.get("name").and_then(|v| v.as_str()) {
                if let Some(relative) = legacy_maven_path(name) {
                    let legacy_jar = libraries_dir.join(relative);
                    if legacy_jar.is_file() {
                        if name.contains("natives-windows") { extract_natives(&legacy_jar, &natives_dir)?; }
                        else if !library.pointer("/downloads/artifact/path").is_some() { classpath.push(legacy_jar.to_string_lossy().to_string()); }
                    }
                }
            }
        }
    }
    classpath.push(jar.to_string_lossy().to_string());
    let cp = classpath.join(";");
    let main_class = metadata.get("mainClass").and_then(|v| v.as_str()).unwrap_or("net.minecraft.client.main.Main");
    let assets_index = metadata.get("assets").and_then(|v| v.as_str()).unwrap_or("legacy");
    let log_config = metadata.pointer("/logging/client/file/id").and_then(|v| v.as_str()).map(|id| assets_dir.join("log_configs").join(id).to_string_lossy().to_string()).unwrap_or_default();
    let replacements = [
        ("${natives_directory}", natives_dir.to_string_lossy().to_string()),
        ("${launcher_name}", "Movus".into()),
        ("${launcher_version}", env!("CARGO_PKG_VERSION").into()),
        ("${classpath}", cp.clone()),
        ("${classpath_separator}", ";".into()),
        ("${library_directory}", libraries_dir.to_string_lossy().to_string()),
        ("${auth_player_name}", username.into()),
        ("${version_name}", version_id.into()),
        ("${game_directory}", root.to_string_lossy().to_string()),
        ("${assets_root}", assets_dir.to_string_lossy().to_string()),
        ("${assets_index_name}", assets_index.into()),
        ("${auth_uuid}", uuid.into()),
        ("${auth_access_token}", access_token.into()),
        ("${auth_session}", format!("token:{access_token}:{uuid}")),
        ("${user_properties}", "{}".into()),
        ("${user_type}", if offline { "legacy".into() } else { "msa".into() }),
        ("${version_type}", "Movus".into()),
        ("${clientid}", "".into()),
        ("${auth_xuid}", "".into()),
        ("${path}", log_config),
    ];

    let mut command = Command::new(java);
    command.arg(format!("-Xms{}M", memory_gb.max(2) * 512))
        .arg(format!("-Xmx{}G", memory_gb.max(2)))
        .arg(format!("-Djava.library.path={}", natives_dir.to_string_lossy()));

    let mut has_classpath = false;
    if let Some(jvm) = metadata.pointer("/arguments/jvm").and_then(|v| v.as_array()) {
        for value in jvm {
            for arg in argument_values(value) {
                if arg == "-cp" || arg == "-classpath" { has_classpath = true; }
                command.arg(substitute(&arg, &replacements));
            }
        }
    }
    if !has_classpath { command.arg("-cp").arg(&cp); }
    command.arg(main_class);

    if let Some(game) = metadata.pointer("/arguments/game").and_then(|v| v.as_array()) {
        for value in game {
            for arg in argument_values(value) { command.arg(substitute(&arg, &replacements)); }
        }
    } else if let Some(legacy) = metadata.get("minecraftArguments").and_then(|v| v.as_str()) {
        for arg in legacy.split_whitespace() { command.arg(substitute(arg, &replacements)); }
    } else {
        command.arg("--username").arg(username)
            .arg("--version").arg(version_id)
            .arg("--gameDir").arg(root)
            .arg("--assetsDir").arg(&assets_dir)
            .arg("--assetIndex").arg(assets_index)
            .arg("--uuid").arg(uuid)
            .arg("--accessToken").arg(access_token)
            .arg("--userType").arg(if offline { "legacy" } else { "msa" })
            .arg("--versionType").arg("Movus");
    }
    command.current_dir(root).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Ok(command.spawn()?)
}

fn allowed_library(library: &serde_json::Value) -> bool {
    let Some(rules) = library.get("rules").and_then(|v| v.as_array()) else { return true; };
    let mut allowed = false;
    for rule in rules {
        let os = rule.pointer("/os/name").and_then(|v| v.as_str());
        if os.map(|name| name == "windows").unwrap_or(true) {
            allowed = rule.get("action").and_then(|v| v.as_str()) == Some("allow");
        }
    }
    allowed
}

fn argument_values(value: &serde_json::Value) -> Vec<String> {
    if let Some(text) = value.as_str() { return vec![text.to_owned()]; }
    if let Some(object) = value.as_object() {
        let allowed = object.get("rules").and_then(|v| v.as_array()).map(|rules| {
            let mut allow = false;
            for rule in rules {
                let os = rule.pointer("/os/name").and_then(|v| v.as_str());
                if os.map(|name| name == "windows").unwrap_or(true) {
                    allow = rule.get("action").and_then(|v| v.as_str()) == Some("allow");
                }
            }
            allow
        }).unwrap_or(true);
        if !allowed { return Vec::new(); }
        let v = &object["value"];
        if let Some(s) = v.as_str() { return vec![s.to_owned()]; }
        if let Some(a) = v.as_array() { return a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect(); }
    }
    Vec::new()
}

fn substitute(input: &str, replacements: &[(&str, String)]) -> String {
    let mut output = input.to_owned();
    for (key, value) in replacements { output = output.replace(key, value); }
    output
}

fn extract_natives(jar: &Path, target: &Path) -> Result<(), LaunchError> {
    let mut archive = ZipArchive::new(Cursor::new(fs::read(jar)?))?;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let name = file.name().to_owned();
        if name.starts_with("META-INF/") || name.ends_with('/') { continue; }
        let Some(base) = Path::new(&name).file_name() else { continue; };
        let destination = target.join(base);
        let mut output = fs::File::create(destination)?;
        std::io::copy(&mut file, &mut output)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeInstallResult { pub major: u32, pub executable: String }

pub async fn install_java_runtime(root: &Path, major: u32) -> Result<RuntimeInstallResult, LaunchError> {
    let destination = root.join(format!("temurin-{major}"));
    if let Some(java) = find_java(&destination) {
        return Ok(RuntimeInstallResult { major, executable: java.to_string_lossy().to_string() });
    }
    tokio::fs::create_dir_all(&destination).await?;
    let url = format!("https://api.adoptium.net/v3/binary/latest/{major}/ga/windows/x64/jre/hotspot/normal/eclipse?project=jdk");
    let bytes = reqwest::Client::builder().user_agent("MovusLauncher/0.2.0").build()?
        .get(url).send().await?.error_for_status()?.bytes().await?.to_vec();
    let target = destination.clone();
    tokio::task::spawn_blocking(move || -> Result<(), LaunchError> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let Some(relative) = file.enclosed_name() else { continue; };
            let output = target.join(relative);
            if file.is_dir() {
                fs::create_dir_all(&output)?;
            } else {
                if let Some(parent) = output.parent() { fs::create_dir_all(parent)?; }
                let mut out = fs::File::create(output)?;
                std::io::copy(&mut file, &mut out)?;
            }
        }
        Ok(())
    }).await.map_err(|e| LaunchError::Missing(e.to_string()))??;
    let java = find_java(&destination).ok_or_else(|| LaunchError::Missing("Java a été extrait mais java.exe est introuvable.".into()))?;
    Ok(RuntimeInstallResult { major, executable: java.to_string_lossy().to_string() })
}

fn find_java(root: &Path) -> Option<PathBuf> {
    if !root.exists() { return None; }
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() { pending.push(path); }
            else if path.file_name().and_then(|n| n.to_str()) == Some("java.exe") { return Some(path); }
        }
    }
    None
}

pub fn detect_java_in(root: &Path) -> Option<JavaInfo> {
    let path = find_java(root)?;
    let output = std::process::Command::new(&path).arg("-version").output().ok()?;
    let text = String::from_utf8_lossy(&output.stderr);
    let major = parse_java_major(&text);
    Some(JavaInfo { executable: path.to_string_lossy().to_string(), major })
}

fn parse_java_major(text: &str) -> Option<u32> {
    let version = text.split('"').nth(1)?;
    let mut parts = version.split('.');
    let first = parts.next()?.parse::<u32>().ok()?;
    if first == 1 { parts.next()?.parse().ok() } else { Some(first) }
}

fn legacy_maven_path(coordinate: &str) -> Option<String> {
    let parts: Vec<&str> = coordinate.split(':').collect();
    if parts.len() < 3 { return None; }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).map(|s| format!("-{s}")).unwrap_or_default();
    Some(format!("{group}/{artifact}/{version}/{artifact}-{version}{classifier}.jar"))
}
