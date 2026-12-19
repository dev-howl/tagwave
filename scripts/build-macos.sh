#!/usr/bin/env bash
# Run on a Mac from the repo root. Prereqs: Node 18+, Rust (rustup), Xcode command line tools.
set -e
npm install
[ -f src-tauri/icons/icon.icns ] || npx tauri icon app-icon.png
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npx tauri build --target universal-apple-darwin
lipo -info src-tauri/target/universal-apple-darwin/release/bundle/macos/Tagwave.app/Contents/MacOS/tagwave
echo "DMG: src-tauri/target/universal-apple-darwin/release/bundle/dmg"
