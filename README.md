# Movus

Movus is a Windows-first Minecraft: Java Edition launcher built with Rust, Tauri 2, React and TypeScript.

## Current preview (0.2.0)
- Responsive desktop/tablet/mobile navigation and layout.
- Local offline profile creation, selection and deletion (saved in the WebView local storage).
- Persistent UI preferences for RAM allocation and background animation.
- Custom animated background slot.
- Microsoft account connection is not yet activated; no Microsoft password is collected.
- Minecraft installation, Java management and game launching are still under development. The Play button remains disabled until the real engine is implemented.

## Custom animated background
Place your own **MP4** video at:

```
apps/desktop/public/backgrounds/launcher.mp4
```

The launcher automatically uses this file as a muted, looping background. If the file is absent, Movus displays its animated Minecraft-inspired CSS background instead. Keep videos optimized (H.264 MP4, 1080p or lower, reasonable bitrate) so the launcher starts quickly. Do not commit copyrighted videos unless you have permission to redistribute them.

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

## Authentication policy
- **Official Microsoft account:** planned OAuth Authorization Code + PKCE flow, followed by Xbox/XSTS and Minecraft Services entitlement/profile checks. Requires a registered Microsoft application and secure token storage.
- **Local offline profile:** a local player identity only. It does not authenticate with Microsoft, grant ownership, provide official skins/services, or bypass online server authentication. Use only where offline play is permitted.
- Never ask users to enter or store their Microsoft password in Movus.

## Remaining engine milestones
1. Mojang version manifest and metadata parsing.
2. Safe downloader with bounded concurrency, cancellation, SHA-1 validation and cache.
3. Java runtime detection/management, libraries and assets.
4. Version-specific JVM/game argument resolution and process lifecycle.
5. Microsoft OAuth + Xbox/XSTS + Minecraft Services and secure Windows credential storage.
6. Fabric, Forge, NeoForge and Quilt profiles.
7. Repair, logs, crash reports, signed updates and Windows packaging.

Movus is independent and is not affiliated with Mojang or Microsoft. It does not distribute proprietary Minecraft files. Users must own Minecraft and authenticate through official services for online features.
