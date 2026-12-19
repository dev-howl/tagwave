# Run in PowerShell from the repo root. Prereqs: Node 18+, Rust (rustup), VS Build Tools (C++), WebView2.
param([ValidateSet("x64","arm64")]$Arch="x64")
npm install
if(!(Test-Path src-tauri/icons/icon.ico)){npx tauri icon app-icon.png}
$t=if($Arch -eq "arm64"){"aarch64-pc-windows-msvc"}else{"x86_64-pc-windows-msvc"}
rustup target add $t
npx tauri build --target $t
Write-Host "Installer: src-tauri/target/$t/release/bundle/nsis"
