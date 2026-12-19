# ⛧ Tänzelplayer

MP3-Player in Rust für das öffentliche [Sigfrid68686-Archiv](https://sigfrid68686.neocities.org/) auf Google Drive.
Normales Fenster, innen ein TUI wie in [KavIDE](https://github.com/Trakatz/KavIDE): Tastatur zuerst, Maus geht auch.

`Taenzelplayer.exe` starten → Projekt aussuchen → Album oder Titel → Enter.

- Lädt Ordner, Titel und Logos im Hintergrund nach `Musik\` (neben der .exe). Was du abspielst, kommt zuerst dran.
- Danach läuft alles offline. Beim Start wird nachgesehen, ob es auf Drive Neues gibt.
- 10 Themes (`T`), Standard ist **Tänzelcore**.
- Einstellungen und Ordnerliste liegen in `data\`. Der Ordner ist portabel.

## Tasten

| Taste | |
|---|---|
| `W`/`S`, `↑`/`↓` | bewegen |
| `A`/`D`, `←`/`→`, `Tab` | Bereich wechseln |
| `Enter` / `Esc` | öffnen, abspielen / zurück |
| `Leertaste`, `N`, `P` | Pause, nächster, voriger Titel |
| `,` `.` | 10 Sekunden zurück / vor |
| `+` `-` `M` | lauter, leiser, stumm |
| `Z` `R` | Zufall, Wiederholung |
| `/` | Suche |
| `V` | läuft gerade, mit Spektrum |
| `G` | Downloads (Enter hält an) |
| `T` `C` `L` | Theme, Cover verpixeln, LSD |
| `X`, `Umschalt+X` | ausblenden (wird dann auch nicht geladen), Ausgeblendetes zeigen |
| `O`, `F11`, `H`, `Q` | Musikordner, Vollbild, Hilfe, beenden |

Maus: Klick wählt, Doppelklick spielt, Mausrad blättert, Fortschritt und Lautstärke lassen sich ziehen.

## Bauen

```powershell
.\build.ps1
```

Braucht rustup (`stable-x86_64-pc-windows-gnu`) und MinGW (`scoop install mingw`).

Die Fraktur ist [UnifrakturMaguntia](https://github.com/google/fonts/tree/main/ofl/unifrakturmaguntia) (SIL OFL, siehe `assets/`).
Die Musik gehört Sigfrid und liegt nicht in diesem Repo.
