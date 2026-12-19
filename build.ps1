# Baut den Tänzelplayer und legt Taenzelplayer.exe in diesen Ordner.
# Braucht rustup (stable-x86_64-pc-windows-gnu) und MinGW (scoop install mingw).
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\scoop\apps\mingw\current\bin;$env:Path"
# Der MinGW-Linker kommt mit dem Umlaut im Ordnernamen nicht klar: Build-Dateien woanders ablegen.
$env:CARGO_TARGET_DIR = "$env:USERPROFILE\.cargo\target-taenzelplayer"
# Keine Pfade mit dem Benutzernamen in der .exe
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
# Läuft der Player gerade, lässt sich die .exe nicht überschreiben, aber umbenennen.
Remove-Item Taenzelplayer.alt -Force -ErrorAction SilentlyContinue
if (Test-Path Taenzelplayer.exe) { Move-Item Taenzelplayer.exe Taenzelplayer.alt -Force }
Copy-Item "$env:CARGO_TARGET_DIR\release\taenzelplayer.exe" Taenzelplayer.exe -Force
Remove-Item Taenzelplayer.alt -Force -ErrorAction SilentlyContinue
Write-Host "Fertig: Taenzelplayer.exe"
