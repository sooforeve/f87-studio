# Build F87 Studio in release mode and copy the binary to dist\.
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
cargo build --release
New-Item -ItemType Directory -Force -Path dist | Out-Null
Copy-Item target\release\f87-studio.exe "dist\F87 Studio.exe" -Force
Write-Host "Built dist\F87 Studio.exe"
