# Tagwave

A lightweight desktop app for editing audio metadata. Tagwave uses Tauri 2, Rust, and a plain HTML interface.

Supported formats include MP3, FLAC, WAV, M4A/AAC, OGG/Opus, AIFF, APE, and WavPack. WMA is not supported.

## Build

Install Node.js 20 or later and Rust with `rustup`. On Windows, install Visual Studio Build Tools with the C++ workload and WebView2. Then run:

```sh
npm ci
npx tauri dev
```

To create a production bundle, run `npx tauri build`. The GitHub Actions workflow builds Windows x64, Windows ARM64, and a universal macOS app. Pushing a version tag such as `v0.1.1` builds the installers and publishes a GitHub release.

The Windows helper script is `scripts/build-windows.ps1`; use `-Arch arm64` for ARM64. The macOS helper script is `scripts/build-macos.sh`.
Good looking and easy-to-use tool to edit metadata of audio files
