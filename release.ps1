# Baut dist\Taenzelplayer-vX.Y.Z-windows-x64.zip. Mit -Publish wird daraus ein GitHub-Release.
param([switch]$Publish)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
$v = "v" + [regex]::Match([IO.File]::ReadAllText("$PSScriptRoot\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
$readme = [IO.File]::ReadAllText("$PSScriptRoot\README.md") -replace "`r", ""
$m = [regex]::Match($readme, "(?s)## Neu in " + [regex]::Escape($v) + "\n(.*?)\n## ")
if (-not $m.Success) { throw "In der README fehlt der Abschnitt 'Neu in $v'" }
if ($Publish) {
    if (git status --porcelain) { throw "Erst alles committen" }
    git fetch -q
    if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { throw "Erst pushen" }
}

& "$PSScriptRoot\build.ps1"
if ($LASTEXITCODE) { exit $LASTEXITCODE }

$name = "Taenzelplayer-$v-windows-x64"
$dir = "$PSScriptRoot\dist\$name"
if (Test-Path $dir) { Remove-Item $dir -Recurse -Force }
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item Taenzelplayer.exe, README.md, assets\UnifrakturMaguntia-OFL.txt $dir
& "$env:SystemRoot\System32\tar.exe" -a -cf "dist\$name.zip" -C dist $name
if ($LASTEXITCODE) { throw "Zip fehlgeschlagen" }
Remove-Item $dir -Recurse -Force

$notes = "## Neu in $v`n" + $m.Groups[1].Value.TrimEnd() + @"


## Download

``$name.zip`` entpacken und ``Taenzelplayer.exe`` starten. Windows 10/11, keine Installation.
Warnt Windows: *Weitere Informationen* → *Trotzdem ausführen*.
"@
[IO.File]::WriteAllText("$PSScriptRoot\dist\notizen.md", $notes)
Write-Host "Fertig: dist\$name.zip"
if ($Publish) {
    gh release create $v "dist\$name.zip" --title "Tänzelplayer $v" --notes-file dist\notizen.md --latest --target main
}
