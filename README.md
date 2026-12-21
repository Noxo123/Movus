# Movus

Movus is a Windows-first Minecraft: Java Edition launcher built with Rust, Tauri 2, React and TypeScript.

## Status
Initial scaffold. The desktop shell and UI are implemented; Minecraft installation, Microsoft authentication and process launching are staged as subsequent milestones and are not falsely presented as working yet.

## Requirements
- Windows 10/11, Rust stable (MSVC), Node.js 22+, npm, WebView2 Runtime and Visual Studio C++ Build Tools.

## Run
```powershell
cd apps/desktop
npm install
npm run tauri:dev
```

## Build
```powershell
cd apps/desktop
npm run tauri:build
```

## Roadmap
1. Official Minecraft version manifest and metadata parser.
2. Safe download manager: bounded concurrency, cancellation, SHA-1 validation and cache.
3. Java runtime detection/management, libraries and assets.
4. Version-specific JVM/game argument resolution and process lifecycle.
5. Microsoft OAuth authorization-code + PKCE, Xbox/XSTS/Minecraft Services and secure token storage.
6. Fabric, Forge, NeoForge and Quilt profiles.
7. Repair, logs, crash reports, signed updates and Windows packaging.

Movus is independent and is not affiliated with Mojang or Microsoft. It does not distribute proprietary Minecraft files. Users must own Minecraft and authenticate through official services. Never collect Microsoft passwords or store tokens in plaintext.
