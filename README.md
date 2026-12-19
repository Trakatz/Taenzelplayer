# ⛧ Tänzelplayer

Musikplayer in Rust für Tänzelcore, Kellersynth und alles, was du von YouTube dazupackst.
Normales Fenster, innen ein TUI wie in [KavIDE](https://github.com/Trakatz/KavIDE): Tastatur zuerst, Maus geht auch.

`Taenzelplayer.exe` starten → Projekt aussuchen → Album oder Titel → Enter.

## Herunterladen

1. `Taenzelplayer-vX.Y.Z-windows-x64.zip` von [Releases](https://github.com/Trakatz/Taenzelplayer/releases/latest) laden.
2. Irgendwohin entpacken, zum Beispiel auf den Desktop. Nicht nach `C:\Programme`, der Player legt Musik und Einstellungen neben sich ab.
3. `Taenzelplayer.exe` starten. Sagt Windows „Der Computer wurde durch Windows geschützt“: *Weitere Informationen* → *Trotzdem ausführen*.

Keine Installation, keine Adminrechte. Zum Entfernen den Ordner löschen.
Beim Start sieht der Player nach, ob es eine neue Version gibt, und fragt dann. Ohne deinen Klick wird nichts installiert. `I` sucht von Hand.

## Neu in v0.4.0

* **YouTube-Suche:** `Y` drücken, Suchwort eintippen, Enter. Enter spielt einen Treffer sofort, `D` nimmt ihn dauerhaft auf. `Tab` wechselt zwischen YouTube und der eigenen Bibliothek.
* **Updates:** Gibt es eine neue Version, fragt der Player und tauscht sich selbst aus. Musik und Einstellungen bleiben.

## Quellen

`U` öffnet die Quellen. Fest dabei sind:

- **North Brabant Tänzelcorpse** (YouTube), neue Alben erscheinen von selbst
- das öffentliche [Sigfrid68686-Archiv](https://sigfrid68686.neocities.org/) (Google Drive)

Eigene Musik: dort einen YouTube-Link mit `Strg+V` einfügen und Enter. Es gehen Videos, Playlists und Kanäle (höchstens 300 Videos).
Ein Link auf ein Video nimmt nur dieses Video, auch wenn es in einer Playlist läuft. Private Videos und solche mit Altersbeschränkung gehen nicht.
`Enter` schaltet eine Quelle an oder aus, `X` entfernt einen eigenen Link.

Für YouTube holt der Player beim ersten Mal [yt-dlp](https://github.com/yt-dlp/yt-dlp) und [Deno](https://github.com/denoland/deno) nach `data\tools` (rund 70 MB Download, 125 MB auf der Platte) und hält yt-dlp aktuell.

## Gut zu wissen

- Lädt Ordner, Titel und Logos im Hintergrund nach `Musik\` (neben der .exe). Was du abspielst, kommt zuerst dran.
- Danach läuft alles offline. Beim Start wird nachgesehen, ob es bei den Quellen Neues gibt.
- 17 Themes (`T`), Standard ist **Tänzelcore**. Im selben Stil: Mond & Sonne (neongrün, mit dreibeiniger Sonne), Moos & Efeu, Hexennacht, Gelbes Tape, Karlo Bonkel, Brabant, Kopierer.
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
| `/` | Suche in der Bibliothek |
| `Y` | Suche auf YouTube |
| `V` | läuft gerade, mit Spektrum |
| `U` | Quellen, eigene YouTube-Links |
| `G` | Downloads (Enter hält an) |
| `T` `C` `L` | Theme, Cover verpixeln, LSD |
| `X`, `Umschalt+X` | ausblenden (wird dann auch nicht geladen), Ausgeblendetes zeigen |
| `I` | nach Updates suchen |
| `O`, `F11`, `H`, `Q` | Musikordner, Vollbild, Hilfe, beenden |

Maus: Klick wählt, Doppelklick spielt, Mausrad blättert, Fortschritt und Lautstärke lassen sich ziehen.

## Bauen

```powershell
.\build.ps1
```

Braucht rustup (`stable-x86_64-pc-windows-gnu`) und MinGW (`scoop install mingw`).

Die Fraktur ist [UnifrakturMaguntia](https://github.com/google/fonts/tree/main/ofl/unifrakturmaguntia) (SIL OFL, siehe `assets/`).
Die Musik gehört den jeweiligen Künstlern und liegt nicht in diesem Repo. Lade nur, was du laden darfst.
