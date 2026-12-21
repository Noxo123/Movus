# Movus architecture

## Boundaries
- `apps/desktop/src`: React presentation only.
- `apps/desktop/src-tauri`: Tauri IPC boundary and desktop integration.
- `crates/movus-core`: shared domain types, paths and errors.
- `crates/movus-auth`: Microsoft/Xbox/Minecraft authentication.
- `crates/movus-installer`: manifests, version metadata, libraries, assets and verification.
- `crates/movus-launcher`: Java selection, argument resolution and child-process lifecycle.
- `crates/movus-mods`: mod-loader and mod-platform integrations.

## Installation pipeline
1. Fetch Mojang's official `version_manifest_v2.json` over HTTPS.
2. Fetch selected version metadata.
3. Validate every destination path; reject traversal.
4. Resolve libraries using OS rules and artifact metadata.
5. Download with bounded concurrency, cancellation and atomic writes.
6. Verify SHA-1 when supplied; retry failed artifacts.
7. Select/install the Java runtime required by that version.
8. Build JVM/game arguments from version metadata, including modern argument rules.
9. Launch as a child process and capture stdout/stderr.

## Authentication
Use Microsoft OAuth authorization-code + PKCE in the system browser. Complete Microsoft, Xbox Live, XSTS and Minecraft Services exchanges as required. Store refresh credentials using Windows Credential Manager or DPAPI-backed secure storage. Never collect passwords or embed a client secret.

## Performance
Bounded async downloads, verified artifact cache, atomic file replacement, reuse between instances, SQLite for metadata, progress events and cancellation. Launcher optimizations improve launcher/install behavior; they do not guarantee higher in-game FPS.

## Storage
Configuration/database: `%APPDATA%\\Movus`. Logs/cache/runtime: `%LOCALAPPDATA%\\Movus`. Keep game instances isolated.

## SQLite model (planned)
- profiles(id, name, game_dir, version_id, loader, java_path, jvm_args, game_args, created_at, updated_at)
- accounts(id, provider, display_name, uuid, secure_credential_ref, created_at)
- settings(key, value_json, updated_at)
- downloads(id, profile_id, artifact, state, bytes_done, bytes_total, updated_at)
