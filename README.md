# Movus — Minecraft Java Launcher

Movus is a Windows launcher built with Rust, Tauri 2, React and TypeScript.

## Implemented in the current development build

- Mojang version manifest: Release and Snapshot catalogue.
- Vanilla installer: version metadata, client JAR, allowed Windows libraries, Windows native classifiers and asset index/objects.
- SHA-1 validation and re-download of missing/corrupt files; the Repair action reruns this verification.
- Java runtime installer: isolated Eclipse Temurin JREs (8, 17, 21 or 25) stored under Movus app data.
- Java selection based on the Java major version declared by Minecraft version metadata.
- Microsoft device-code sign-in: Microsoft account → Xbox Live → XSTS → Minecraft Services profile.
- Access and refresh tokens stored in Windows Credential Manager; refresh before authenticated launch.
- Local offline profiles, limited to offline sessions and servers that explicitly allow offline authentication.
- Vanilla launch argument resolution, library classpath, inherited version metadata and Windows native extraction.
- Fabric profile installation from Fabric Meta; official Forge and NeoForge installer JAR execution.
- Repair action, responsive UI, reduced-motion support and custom animated MP4 background slot.

## Important prerequisites

### Microsoft application registration
Movus is a public desktop client and does not contain a client secret. Register an application in Microsoft Entra, allow personal Microsoft accounts, enable public-client/device-code flow and configure its Application (client) ID.

Set the ID in PowerShell (replace the placeholder):

    [Environment]::SetEnvironmentVariable("MOVUS_MICROSOFT_CLIENT_ID", "YOUR_CLIENT_ID", "User")

Close and reopen the terminal before starting Movus. Never commit a client secret or access token. The device-code login opens Microsoft's own sign-in page; Movus never asks for the Microsoft password.

The Microsoft account must have a Minecraft Java profile/entitlement. A successful Microsoft sign-in alone is not proof of game ownership.

### Run locally

    cd apps/desktop
    npm install
    npm run tauri:dev

### Build

    cd apps/desktop
    npm run tauri:build

Requirements: Rust stable MSVC, Visual Studio C++ Build Tools and Windows SDK, Node.js 22+, WebView2. The Tauri build script generates a minimal Movus icon automatically when no custom apps/desktop/src-tauri/icons/icon.ico is present.

## Game data locations

Movus stores Minecraft files in the Tauri application data directory under minecraft/, managed Java runtimes under runtimes/, and credentials in Windows Credential Manager.

## Custom animated background

Add your own licensed MP4 here:

    apps/desktop/public/backgrounds/launcher.mp4

The video is muted and looped. Without it, the built-in animated CSS background is shown.

## Current limitations / next engineering tasks

- Test every supported Minecraft release and snapshot against the real Windows runtime.
- Add installer progress/cancellation, structured logs and crash reports.
- Add a dedicated Java-runtime compatibility matrix and repair UI for modded versions.
- Improve Microsoft token expiry/error handling and account removal.
- Forge/NeoForge installers depend on their upstream CLI behavior and must be validated per loader/Minecraft version.
- Fabric/Forge/NeoForge compatibility varies by Minecraft release; only compatible version pairs will install.
- Quilt, modpack import/export, per-installation profiles and automatic game updates are not implemented yet.
- Verify native extraction rules and all Mojang OS/architecture rules on Windows ARM64 and x64.

Movus is independent and is not affiliated with Mojang or Microsoft. It does not distribute Minecraft game files; it downloads official files for the user's own installation. Local offline profiles do not authenticate with Microsoft and cannot access servers requiring online-mode authentication.
