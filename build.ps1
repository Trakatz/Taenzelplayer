# Baut den Tänzelplayer und legt Taenzelplayer.exe in diesen Ordner.
# Braucht rustup (stable-x86_64-pc-windows-gnu) und MinGW (scoop install mingw).
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\scoop\apps\mingw\current\bin;$env:Path"
# Der MinGW-Linker kommt mit dem Umlaut im Ordnernamen nicht klar: Build-Dateien woanders ablegen.
$env:CARGO_TARGET_DIR = "$env:USERPROFILE\.cargo\target-taenzelplayer"
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Copy-Item "$env:CARGO_TARGET_DIR\release\taenzelplayer.exe" Taenzelplayer.exe -Force
Write-Host "Fertig: Taenzelplayer.exe"
