# Tänzelplayer – Anleitung für Claude

MP3-Player in Rust (egui) für das öffentliche Sigfrid68686-Archiv auf Google Drive. Bedienung und Tasten stehen in der `README.md`.

## Was gewünscht ist

- Starten → Projekt wählen → Album oder Song wählen → abspielen.
- Normales Fenster, innen TUI. Tastatur zuerst, Maus geht auch.
- Vorlage für das TUI ist KavIDE (github.com/Trakatz/KavIDE, dort `src/tui.rs`): Zellenraster, W/S/A/D, Hinweiszeile unten, Theme-Popup.
- Themes; Standard ist "Tänzelcore", angelehnt an sigfrid68686.neocities.org.
- Der Player lädt Ordner, Titel und Logos selbst von Drive.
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
| `src/theme.rs` | Themes; `party: true` schaltet Fraktur, Regenbogen und Muster ein |
| `src/drive.rs` | liest den Drive-Ordner; `ROOT` ist die Ordner-ID |
| `src/library.rs` | macht aus Ordnernamen Projekte, Alben und Titel |
| `src/download.rs` | Download-Warteschlange, Cover aus ID3-Tags |
| `src/player.rs` | Wiedergabe-Thread (rodio + symphonia) |
| `src/viz.rs` | FFT für das Spektrum |
| `src/covers.rs`, `src/fonts.rs`, `src/icon.rs`, `src/settings.rs` | Cover-Texturen, Schriften, Symbol, Einstellungen und Pfade |
| `src/script.rs` | Fernsteuerung für Tests |

## Gut zu wissen

- Drive wird ohne API-Key gelesen: `drive.google.com/embeddedfolderview?id=…` für Listen, `drive.usercontent.google.com/download?id=…` für Dateien. Ändert Google das HTML, ist `parse()` in `drive.rs` die Stelle.
- Eine HTML-Antwort statt einer Datei heißt, dass Google drosselt. Dann pausieren die Hintergrund-Downloads 90 Sekunden.
- Manche Alben haben kein Bild im Ordner; das Cover kommt dann aus den ID3-Tags, sonst von einem anderen Album des Projekts.
- Die Wiedergabe läuft im eigenen Thread, weil egui bei minimiertem Fenster nicht zuverlässig zeichnet.
- Ausgeblendete Titel (`X`) werden weder gezeigt noch gespielt noch geladen.

## Testen

`TAENZEL_HOME` legt einen eigenen Datenordner fest, `TAENZEL_SCRIPT` steuert die App und macht Screenshots. Zum stillen Testen vorher `data\settings.json` in diesem Ordner anlegen mit `{"volume":0.0,"auto_download":false}`.

```powershell
$env:TAENZEL_HOME = "C:\Temp\taenzel"; $env:TAENZEL_SCRIPT = "wait 5;key Enter;wait 1;shot C:\Temp\bild.png;quit"; .\Taenzelplayer.exe
```

Schritte: `wait s`, `key Name`, `type text`, `click spalte zeile` (Doppelklick), `shot datei.png`, `quit`.
`Taenzelplayer.exe --probe datei.mp3 | Out-String` prüft den Dekoder: Länge laut Datei, dekodierte Länge, Position nach einem Sprung in die Mitte.

Noch nicht ausprobiert: Start ohne Internet, Wechsel des Ausgabegeräts während der Wiedergabe.
