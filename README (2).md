# Tagwave
Lightweight audio tag editor. Tauri 2 (Rust, `lofty` tags, `rodio`/symphonia playback) + plain HTML UI. Light and dark themes (button, top right).

Formats: MP3, FLAC, WAV, M4A/AAC, OGG/Opus, AIFF, APE, WavPack. WMA is not supported (lofty has no ASF support).

## Build
- Windows: `powershell -ExecutionPolicy Bypass -File scripts/build-windows.ps1` (add `-Arch arm64` for ARM)
- macOS universal: `./scripts/build-macos.sh`
- Dev: `npm install && npx tauri icon app-icon.png && npx tauri dev`
- Or push to GitHub: `.github/workflows/build.yml` builds Windows x64, Windows ARM64 and macOS universal.

## Notes
Saves write to a temp copy in the same folder, then rename over the original. Cover art: click the artwork to replace (auto-resized to 1000 px) or remove, then save. Undo/Redo/Reset (Ctrl/Cmd+Z, Shift+Z) work per song. Drag folders or songs onto the window. The window is frameless and rounded with its own minimize/maximize/close buttons (macOS uses the private transparent-window API, so this build is not App Store eligible). Not included yet: real waveform, multi-select, "More tags".
