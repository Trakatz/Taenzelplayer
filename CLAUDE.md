# Tänzelplayer – Anleitung für Claude

Musikplayer in Rust (egui) mit mehreren Quellen: North Brabant Tänzelcorpse (YouTube) und das Sigfrid68686-Archiv (Google Drive) sind fest dabei, dazu kommen eigene YouTube-Links. Bedienung und Tasten stehen in der `README.md`.

## Was gewünscht ist

- Starten → Projekt wählen → Album oder Song wählen → abspielen.
- Normales Fenster, innen TUI. Tastatur zuerst, Maus geht auch.
- Vorlage für das TUI ist KavIDE (github.com/Trakatz/KavIDE, dort `src/tui.rs`): Zellenraster, W/S/A/D, Hinweiszeile unten, Theme-Popup.
- Themes; Standard ist "Tänzelcore", angelehnt an sigfrid68686.neocities.org.
- Nicht auf Sigfrid zugeschnitten: North Brabant Tänzelcorpse ist die Grundausstattung (steht in der Projektliste oben), das Archiv ist nur eine Quelle von mehreren, Nutzer fügen eigene YouTube-Links hinzu.
- Der Player lädt Listen, Titel und Cover selbst.
- Oberfläche, Kommentare und Antworten auf Deutsch.

## Einrichten und bauen

1. rustup mit `stable-x86_64-pc-windows-gnu`, dazu MinGW (`scoop install mingw`).
2. `.\build.ps1` baut und legt `Taenzelplayer.exe` in den Projektordner.

**Nicht direkt `cargo build` benutzen, wenn der Ordnerpfad einen Umlaut enthält** (z. B. `Tänzelplayer`): Der MinGW-Linker findet dann seine Dateien nicht. `build.ps1` setzt deshalb `CARGO_TARGET_DIR` auf `%USERPROFILE%\.cargo\target-taenzelplayer`. Für die Tests genauso:

```powershell
$env:Path = "$env:USERPROFILE\scoop\apps\mingw\current\bin;$env:Path"; $env:CARGO_TARGET_DIR = "$env:USERPROFILE\.cargo\target-taenzelplayer"; cargo test --release
```

`Musik\`, `data\` und die `.exe` sind nicht im Repo. Musik und Ordnerliste lädt der Player beim Start neu.

## Aufbau

| Datei | Aufgabe |
|---|---|
| `src/main.rs` | Start, Fenster, `--probe`, `--write-icon` |
| `src/app.rs` | Zustand, Tastatur, Maus, Aktionen |
| `src/app/draw.rs` | alle Bildschirme und Popups |
| `src/grid.rs` | Zellenraster, Rahmen- und Blockzeichen, Bilder, große Schrift, LSD-Effekt |
| `src/theme.rs` | Themes; `party()` legt eins im Tänzelcore-Stil an (Fraktur, Verläufe, Muster), `sky` darin bringt Mond und Sonne. Ein Test prüft die Lesbarkeit |
| `src/art.rs` | Mond und dreibeinige Sonne: Originalbilder des Nutzers aus `assets/mond.png` und `assets/sonne.png`, freigestellt und in Themefarbe. Nichts selbst zeichnen, der Nutzer will die Originale |
| `src/sources.rs` | feste Quellen (`BUILTIN`) und eigene Links; neue feste Quelle = eine Zeile dort |
| `src/youtube.rs` | Links prüfen, yt-dlp/Deno einrichten und aufrufen, Vorschaubilder |
| `src/drive.rs` | liest den Drive-Ordner; `ROOT` ist die Ordner-ID |
| `src/library.rs` | macht aus Ordnern (Drive und YouTube) Projekte, Alben und Titel |
| `src/download.rs` | Download-Warteschlange, Cover aus ID3-Tags |
| `src/player.rs` | Wiedergabe-Thread (rodio + symphonia) |
| `src/update.rs` | Update über GitHub-Releases, immer mit Popup |
| `src/viz.rs` | FFT für das Spektrum |
| `src/covers.rs`, `src/fonts.rs`, `src/icon.rs`, `src/settings.rs` | Cover-Texturen, Schriften, Symbol, Einstellungen und Pfade |
| `src/script.rs` | Fernsteuerung für Tests |

## Gut zu wissen

- Drive wird ohne API-Key gelesen: `drive.google.com/embeddedfolderview?id=…` für Listen, `drive.usercontent.google.com/download?id=…` für Dateien. Ändert Google das HTML, ist `parse()` in `drive.rs` die Stelle.
- Eine HTML-Antwort statt einer Datei heißt, dass Google drosselt. Dann pausieren die Hintergrund-Downloads 90 Sekunden.
- IDs: Drive-Dateien ohne Vorsatz, `yt:ID` Ton, `ytimg:ID` Vorschaubild, `ytsq:ID` quadratisches Albumcover.
- Automatische Kanäle ("Band - Topic") liefern über yt-dlp keine Einträge. Ihre Alben (`OLAK5uy_…`) liest `releases()` aus der Kanalseite.
- Ton kommt als m4a/AAC (Format 140), Opus kann unser Dekoder nicht. ffmpeg wird nicht gebraucht.
- Im Hintergrund lädt immer nur ein Video auf einmal; bremst YouTube, ist 10 Minuten Pause. yt-dlp wird wöchentlich erneuert, weil YouTube sich oft ändert.
- `data\index.json` enthält alle Quellen, auch abgeschaltete (`source` je Ordner).
- Angehörte Suchtreffer liegen in `index.json` unter der Quelle `suche` (höchstens 50) und erscheinen als Projekt "YouTube-Suche".
- Manche Alben haben kein Bild im Ordner; das Cover kommt dann aus den ID3-Tags, sonst von einem anderen Album des Projekts.
- Die Wiedergabe läuft im eigenen Thread, weil egui bei minimiertem Fenster nicht zuverlässig zeichnet.
- Ausgeblendete Titel (`X`) werden weder gezeigt noch gespielt noch geladen.

## Release

Wie bei KavIDE: ein Zip pro Version, dazu Notizen.

1. Version in `Cargo.toml` erhöhen (klein = Patch, groß = Minor).
2. In der README den einen Abschnitt `## Neu in vX.Y.Z` ersetzen, daraus werden die Release-Notizen.
3. Tests laufen lassen, committen, pushen.
4. `.\release.ps1` baut nur das Zip nach `dist\`. `.\release.ps1 -Publish` veröffentlicht es auch als neuestes Release.

Der Updater sucht ein Zip, dessen Name auf `windows-x64.zip` endet, und prüft die SHA-256-Summe, die GitHub dazu nennt. Er sieht nur öffentliche Repos.
Keine Musik, `data\` oder persönlichen Pfade ins Zip. `build.ps1` ersetzt dafür den Benutzerordner in der .exe durch `~`.
`TAENZEL_VERSION=0.0.1` täuscht eine alte Version vor, um das Popup zu testen.

## Testen

`TAENZEL_HOME` legt einen eigenen Datenordner fest, `TAENZEL_SCRIPT` steuert die App und macht Screenshots. Zum stillen Testen vorher `data\settings.json` in diesem Ordner anlegen mit `{"volume":0.0,"auto_download":false}`; mit `"sources_off":["drive:sigfrid68686"]` bleibt das große Archiv außen vor.

```powershell
$env:TAENZEL_HOME = "C:\Temp\taenzel"; $env:TAENZEL_SCRIPT = "wait 5;key Enter;wait 1;shot C:\Temp\bild.png;quit"; .\Taenzelplayer.exe
```

Schritte: `wait s`, `key Name` (nur Sondertasten wie `Enter`, `Tab`, `Escape`), `type text` (auch einzelne Buchstabentasten, z. B. `type u`), `click spalte zeile` (Doppelklick), `shot datei.png`, `quit`.
`Taenzelplayer.exe --probe datei.mp3 | Out-String` prüft den Dekoder: Länge laut Datei, dekodierte Länge, Position nach einem Sprung in die Mitte.

Noch nicht ausprobiert: Start ohne Internet, Wechsel des Ausgabegeräts während der Wiedergabe.
