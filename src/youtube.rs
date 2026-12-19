//! YouTube: Listen und Ton holen. Die Arbeit macht yt-dlp (mit Deno), beides holt der Player selbst nach data\tools.

use crate::drive::{agent, RawFile, RawFolder};
use crate::settings::data_dir;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, SystemTime};

/// Höchstens so viele Videos pro Kanal oder Playlist.
const MAX: usize = 300;
pub const SINGLES: &str = "Einzelne Videos";

const YTDLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/";
const DENO: &str = "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";

// ------------------------------------------------------------------ Links

fn ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Bringt einen YouTube-Link auf eine feste Form (Video, Playlist oder Kanal).
pub fn normalize(input: &str) -> Result<String, String> {
    let s = input.trim();
    let s = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")).unwrap_or(s);
    let (host, rest) = s.split_once('/').unwrap_or((s, ""));
    let host = host.to_lowercase();
    let rest = rest.split('#').next().unwrap_or("");
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let param = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));
    let seg: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let video = |id: &str| if ident(id) && id.len() == 11 { Ok(format!("https://www.youtube.com/watch?v={id}")) } else { Err("In dem Link steckt kein gültiges Video".to_string()) };
    match host.as_str() {
        "youtu.be" => return video(seg.first().unwrap_or(&"")),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => {}
        _ => return Err("Das ist kein YouTube-Link".into()),
    }
    match seg.as_slice() {
        ["watch"] => video(param("v").unwrap_or("")),
        ["shorts" | "live" | "embed", id, ..] => video(id),
        ["playlist"] => match param("list") {
            Some("WL" | "LL") => Err("Diese Playlist ist privat, die kann nur dein Konto sehen".into()),
            Some(l) if l.starts_with("RD") => Err("Automatische Mixe gehen nicht, nimm ein Video oder eine Playlist".into()),
            Some(l) if ident(l) => Ok(format!("https://www.youtube.com/playlist?list={l}")),
            _ => Err("In dem Link steckt keine Playlist".into()),
        },
        ["channel", id, ..] if ident(id) => Ok(format!("https://www.youtube.com/channel/{id}")),
        [kind @ ("c" | "user"), n, ..] => Ok(format!("https://www.youtube.com/{kind}/{n}")),
        [h, ..] if h.len() > 1 && h.starts_with('@') => Ok(format!("https://www.youtube.com/{h}")),
        _ => Err("Den Link verstehe ich nicht – es geht Video, Playlist oder Kanal".into()),
    }
}

// ------------------------------------------------------------------ Werkzeuge

static STATUS: Mutex<String> = Mutex::new(String::new());
/// Lesend, solange yt-dlp läuft; schreibend beim Austauschen der Programme.
static TOOLS: RwLock<()> = RwLock::new(());

/// Was gerade eingerichtet wird (leer: nichts).
pub fn status() -> String {
    STATUS.lock().unwrap().clone()
}

fn dir() -> PathBuf {
    data_dir().join("tools")
}

fn older_than(p: &Path, days: u64) -> bool {
    std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).map(|d| d > Duration::from_secs(days * 86400)).unwrap_or(false)
}

fn fetch_tool(url: &str, what: &str, sum: &str) -> Result<Vec<u8>, String> {
    let r = fetch_checked(url, &format!("richte YouTube ein: {what}"), sum);
    r.map_err(|e| e.replace("richte YouTube ein: ", ""))
}

/// Herunterladen mit Fortschritt in `status()`, dann die SHA-256-Summe prüfen.
pub fn fetch_checked(url: &str, what: &str, sum: &str) -> Result<Vec<u8>, String> {
    let r = load_checked(url, what, sum);
    STATUS.lock().unwrap().clear();
    r
}

fn load_checked(url: &str, what: &str, sum: &str) -> Result<Vec<u8>, String> {
    let fail = |_| format!("{what} lässt sich nicht herunterladen");
    let r = agent().get(url).call().map_err(|_| format!("{what} lässt sich nicht herunterladen"))?;
    let total: usize = r.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut rd = r.into_reader().take(200 << 20);
    let (mut v, mut buf) = (Vec::with_capacity(total), vec![0u8; 256 * 1024]);
    loop {
        let n = rd.read(&mut buf).map_err(fail)?;
        if n == 0 {
            break;
        }
        v.extend_from_slice(&buf[..n]);
        *STATUS.lock().unwrap() = format!("{what} {}%", v.len() * 100 / total.max(v.len()));
    }
    let hash: String = Sha256::digest(&v).iter().map(|b| format!("{b:02x}")).collect();
    if hash != sum {
        return Err(format!("{what}: die Prüfsumme stimmt nicht"));
    }
    Ok(v)
}

fn text(url: &str) -> Result<String, String> {
    agent().get(url).call().ok().and_then(|r| r.into_string().ok()).ok_or_else(|| "keine Verbindung zu GitHub".to_string())
}

/// Die erste SHA-256-Summe in einem Text.
fn find_sum(s: &str) -> Option<String> {
    s.split_whitespace().find(|w| w.len() == 64 && w.chars().all(|c| c.is_ascii_hexdigit())).map(|w| w.to_lowercase())
}

fn replace(dst: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = dst.with_extension("neu");
    std::fs::write(&tmp, data).and_then(|_| std::fs::rename(&tmp, dst)).map_err(|e| e.to_string())
}

fn get_ytdlp(dst: &Path) -> Result<(), String> {
    let sums = text(&format!("{YTDLP}SHA2-256SUMS"))?;
    let sum = sums.lines().find(|l| l.ends_with(" yt-dlp.exe")).and_then(find_sum).ok_or("yt-dlp: keine Prüfsumme gefunden")?;
    replace(dst, &fetch_tool(&format!("{YTDLP}yt-dlp.exe"), "yt-dlp", &sum)?)
}

fn get_deno(d: &Path) -> Result<(), String> {
    let sum = find_sum(&text(&format!("{DENO}.sha256sum"))?).ok_or("Deno: keine Prüfsumme gefunden")?;
    let zip = d.join("deno.zip");
    std::fs::write(&zip, fetch_tool(DENO, "Deno", &sum)?).map_err(|e| e.to_string())?;
    unzip(d, "deno.zip", Some("deno.exe"))
}

/// Entpackt `zip` im Ordner `d` (alles oder nur eine Datei) und löscht es.
pub fn unzip(d: &Path, zip: &str, only: Option<&str>) -> Result<(), String> {
    // tar.exe gehört zu Windows und kann auch ZIP
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join("tar.exe");
    let ok = quiet(Command::new(tar).arg("-xf").arg(zip).args(only).current_dir(d)).status().map(|s| s.success()).unwrap_or(false);
    let _ = std::fs::remove_file(d.join(zip));
    if ok { Ok(()) } else { Err(format!("{zip} lässt sich nicht entpacken")) }
}

/// yt-dlp und Deno holen, falls sie fehlen. YouTube ändert sich oft, deshalb wird yt-dlp wöchentlich erneuert.
fn setup() -> Result<(), String> {
    let d = dir();
    let (y, n) = (d.join("yt-dlp.exe"), d.join("deno.exe"));
    let fresh = || y.exists() && n.exists() && !older_than(&y, 7);
    if fresh() {
        return Ok(());
    }
    let _w = TOOLS.write().unwrap_or_else(|e| e.into_inner());
    if fresh() {
        return Ok(());
    }
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut r = Ok(());
    if !n.exists() {
        r = get_deno(&d);
    }
    if r.is_ok() && (!y.exists() || older_than(&y, 7)) {
        r = get_ytdlp(&y);
        if r.is_err() && y.exists() {
            // Erneuern ging nicht: mit der alten Fassung weiter, morgen wieder versuchen
            if let Ok(f) = std::fs::File::options().write(true).open(&y) {
                let _ = f.set_modified(SystemTime::now() - Duration::from_secs(6 * 86400));
            }
            r = Ok(());
        }
    }
    STATUS.lock().unwrap().clear();
    r
}

/// Ohne aufblitzendes Konsolenfenster.
fn quiet(c: &mut Command) -> &mut Command {
    c.creation_flags(0x0800_0000).stdin(Stdio::null())
}

fn ytdlp() -> Command {
    let d = dir();
    let mut c = Command::new(d.join("yt-dlp.exe"));
    quiet(&mut c).env("PYTHONIOENCODING", "utf-8").env("DENO_DIR", d.join("cache").join("deno"));
    c.args(["--ignore-config", "--no-update", "--socket-timeout", "20", "--encoding", "utf-8", "--js-runtimes"]);
    c.arg(format!("deno:{}", d.join("deno.exe").display()));
    c.arg("--cache-dir").arg(d.join("cache"));
    c
}

#[derive(Debug)]
pub enum YtFail {
    /// YouTube bremst: später nochmal
    Limit,
    Other(String),
}

/// Die Fehlermeldung von yt-dlp, verständlich gemacht.
fn explain(stderr: &str) -> YtFail {
    let e = stderr.lines().rev().find(|l| l.starts_with("ERROR")).unwrap_or(stderr).trim();
    let l = e.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| l.contains(w));
    if has(&["not a bot", "http error 429", "too many requests", "rate-limited"]) {
        return YtFail::Limit;
    }
    YtFail::Other(if has(&["private video", "video is private", "playlist is private"]) {
        "ist privat".into()
    } else if has(&["confirm your age", "age-restricted", "inappropriate"]) {
        "hat eine Altersbeschränkung und geht nur mit Anmeldung".into()
    } else if has(&["getaddrinfo", "unable to download webpage", "unable to download api page", "timed out"]) && !has(&["404"]) {
        "keine Verbindung zu YouTube".into()
    } else if has(&["not available", "unavailable", "does not exist", "been removed", "404"]) {
        "gibt es auf YouTube nicht (mehr) oder ist hier gesperrt".into()
    } else if e.is_empty() {
        "yt-dlp ist ohne Meldung gescheitert".into()
    } else {
        e.trim_start_matches("ERROR:").trim().chars().take(160).collect()
    })
}

// ------------------------------------------------------------------ Listen

fn json(url: &str) -> Result<Value, String> {
    let _r = TOOLS.read().unwrap_or_else(|e| e.into_inner());
    let o = ytdlp().args(["--flat-playlist", "--no-playlist", "-J", "--playlist-end", &MAX.to_string(), "--", url]).output().map_err(|e| format!("yt-dlp startet nicht: {e}"))?;
    match serde_json::from_slice::<Value>(&o.stdout) {
        Ok(v) if v.is_object() => Ok(v),
        _ => Err(match explain(&String::from_utf8_lossy(&o.stderr)) {
            YtFail::Limit => "YouTube drosselt gerade – später nochmal".into(),
            YtFail::Other(s) => s,
        }),
    }
}

fn st<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}

/// "Band - Topic" heißen die automatisch erzeugten Kanäle.
fn artist(s: &str) -> (&str, bool) {
    match s.strip_suffix(" - Topic") {
        Some(a) => (a.trim(), true),
        None => (s, false),
    }
}

/// Videos einer Liste; bei Kanälen stecken sie in Reitern (Videos, Live, Shorts).
fn videos<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    for e in v["entries"].as_array().into_iter().flatten() {
        if e["entries"].is_array() {
            if !st(e, "title").ends_with(" - Shorts") {
                videos(e, out);
            }
        } else if ident(st(e, "id")) && !matches!(st(e, "title"), "" | "[Private video]" | "[Deleted video]") {
            out.push(e);
        }
    }
}

fn folder(project: &str, album: &str, list: &[&Value], square: bool) -> RawFolder {
    let mut files: Vec<RawFile> = Vec::new();
    for v in list {
        let id = format!("yt:{}", st(v, "id"));
        if !files.iter().any(|f| f.id == id) {
            files.push(RawFile { id, name: st(v, "title").into(), mime: "audio/mp4".into() });
        }
    }
    if let Some(v) = list.first() {
        let id = st(v, "id");
        files.push(RawFile { id: format!("{}:{id}", if square { "ytsq" } else { "ytimg" }), name: format!("cover-{id}.jpg"), mime: "image/jpeg".into() });
    }
    RawFolder { path: vec!["YouTube".into(), project.into(), album.into()], files, project: Some(project.into()), source: String::new() }
}

fn from_playlist(v: &Value) -> Result<RawFolder, String> {
    let mut list = Vec::new();
    videos(v, &mut list);
    let first = list.first().ok_or("da sind keine Videos drin")?;
    let title = st(v, "title");
    let ch = st(first, "channel");
    // alles von einem Kanal: der ist das Projekt. Gemischte Playlists stehen für sich.
    let same = !ch.is_empty() && list.iter().all(|e| st(e, "channel") == ch);
    let (a, topic) = artist(ch);
    Ok(folder(if same { a } else { title }, title, &list, same && topic))
}

/// Alben eines automatischen Kanals; yt-dlp findet sie nicht, sie stehen aber auf der Kanalseite.
fn releases(html: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in html.split("\"OLAK5uy_").skip(1) {
        let id = format!("OLAK5uy_{}", c.split('"').next().unwrap_or(""));
        if ident(&id) && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Liest ein Video, eine Playlist oder einen Kanal (`url` aus `normalize`).
pub fn crawl(url: &str, progress: impl Fn(String)) -> Result<Vec<RawFolder>, String> {
    setup()?;
    // eine Quelle nach der anderen, auch wenn es viele sind
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    progress("lese YouTube".into());
    let v = json(url)?;
    if v["entries"].is_null() {
        let name = [st(&v, "artist"), st(&v, "channel"), st(&v, "uploader")].into_iter().find(|s| !s.is_empty()).unwrap_or("YouTube");
        let (a, _) = artist(name);
        let square = artist(st(&v, "channel")).1;
        let album = Some(st(&v, "album")).filter(|s| !s.is_empty()).unwrap_or(SINGLES);
        return Ok(vec![folder(a, album, &[&v], square)]);
    }
    if url.contains("/playlist?") {
        return Ok(vec![from_playlist(&v)?]);
    }
    let title = st(&v, "title");
    let title = title.strip_suffix(" - Videos").unwrap_or(title);
    let mut list = Vec::new();
    videos(&v, &mut list);
    if !list.is_empty() {
        return Ok(vec![folder(artist(title).0, "Videos", &list, false)]);
    }
    let html = agent().get(&format!("{url}/releases?hl=en")).set("Cookie", "SOCS=CAI").call().ok().and_then(|r| r.into_string().ok()).ok_or("keine Verbindung zu YouTube")?;
    let ids = releases(&html);
    if ids.is_empty() {
        return Err("auf dem Kanal sind keine Videos oder Alben".into());
    }
    let mut out = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        progress(format!("lese Album {}/{}", i + 1, ids.len()));
        let mut f = from_playlist(&json(&format!("https://www.youtube.com/playlist?list={id}"))?)?;
        // Gastmusiker sollen kein eigenes Projekt aufmachen
        let name = artist(title).0.to_string();
        f.path[1] = name.clone();
        f.project = Some(name);
        out.push(f);
    }
    Ok(out)
}

// ------------------------------------------------------------------ Suche

#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub secs: f64,
    pub views: u64,
}

impl Video {
    pub fn url(&self) -> String {
        format!("https://www.youtube.com/watch?v={}", self.id)
    }

    pub fn key(&self) -> String {
        format!("yt:{}", self.id)
    }

    /// Als Ordner für die Bibliothek, ohne dass der Link eine Quelle wird.
    pub fn folder(&self) -> RawFolder {
        let (a, topic) = artist(&self.channel);
        let v = serde_json::json!({ "id": self.id, "title": self.title });
        let mut f = folder(if a.is_empty() { "YouTube" } else { a }, SINGLES, &[&v], topic);
        f.project = Some(crate::sources::SEARCH_NAME.into());
        f.source = crate::sources::SEARCH.into();
        f
    }
}

fn hits(v: &Value) -> Vec<Video> {
    let mut list = Vec::new();
    videos(v, &mut list);
    list.into_iter()
        .filter(|v| !matches!(st(v, "live_status"), "is_live" | "is_upcoming"))
        .map(|v| Video { id: st(v, "id").into(), title: st(v, "title").into(), channel: st(v, "channel").into(), secs: v["duration"].as_f64().unwrap_or(0.0), views: v["view_count"].as_u64().unwrap_or(0) })
        .collect()
}

pub fn search(query: &str) -> Result<Vec<Video>, String> {
    setup()?;
    Ok(hits(&json(&format!("ytsearch30:{}", query.trim()))?))
}

// ------------------------------------------------------------------ Dateien

/// Den Ton eines Videos als m4a nach `dst` laden.
pub fn download(id: &str, dst: &Path, progress: impl Fn(u64, u64)) -> Result<(), YtFail> {
    let other = |e: std::io::Error| YtFail::Other(e.to_string());
    setup().map_err(YtFail::Other)?;
    let _r = TOOLS.read().unwrap_or_else(|e| e.into_inner());
    let tmp = data_dir().join("tmp");
    std::fs::create_dir_all(&tmp).map_err(other)?;
    let mut child = ytdlp()
        .args(["--no-playlist", "--fixup", "never", "--no-mtime", "--force-overwrites", "-q", "--progress", "--newline"])
        // AAC, das kann unser Dekoder; Opus nicht
        .args(["-f", "140/bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]", "--progress-template", "download:%(progress.downloaded_bytes)s %(progress.total_bytes)s"])
        .arg("-P")
        .arg(&tmp)
        .args(["-o", "%(id)s.m4a", "--", &format!("https://www.youtube.com/watch?v={id}")])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(other)?;
    let err = child.stderr.take();
    let err = std::thread::spawn(move || {
        let mut v = Vec::new();
        let _ = err.map(|mut e| e.read_to_end(&mut v));
        String::from_utf8_lossy(&v).to_string()
    });
    for l in child.stdout.take().into_iter().flat_map(|o| BufReader::new(o).lines()).map_while(Result::ok) {
        let mut n = l.split_whitespace().map(|w| w.parse::<u64>().unwrap_or(0));
        if let (Some(a), Some(b)) = (n.next(), n.next()) {
            progress(a, b);
        }
    }
    let ok = child.wait().map_err(other)?.success();
    let err = err.join().unwrap_or_default();
    let file = tmp.join(format!("{id}.m4a"));
    if !ok || !file.exists() {
        return Err(explain(&err));
    }
    std::fs::rename(&file, dst).map_err(other)
}

/// Vorschaubild eines Videos. Bei Albumtiteln (`square`) steckt das Cover quadratisch in der Mitte.
pub fn thumbnail(id: &str, square: bool, dst: &Path) -> Result<(), String> {
    let mut data = Vec::new();
    for size in ["maxresdefault", "hqdefault"] {
        match agent().get(&format!("https://i.ytimg.com/vi/{id}/{size}.jpg")).call() {
            Ok(r) => {
                r.into_reader().take(8 << 20).read_to_end(&mut data).map_err(|e| e.to_string())?;
                break;
            }
            Err(ureq::Error::Status(..)) => {}
            Err(_) => return Err("keine Verbindung zu YouTube".into()),
        }
    }
    let mut img = image::load_from_memory(&data).map_err(|_| "kein Vorschaubild".to_string())?;
    let (w, h) = (img.width(), img.height());
    if w * 3 == h * 4 {
        // hqdefault ist 4:3 mit schwarzen Balken um ein 16:9-Bild
        img = img.crop_imm(0, h / 8, w, h * 3 / 4);
    }
    if square {
        let n = img.width().min(img.height());
        img = img.crop_imm((img.width() - n) / 2, (img.height() - n) / 2, n, n);
    }
    let mut out = std::io::Cursor::new(Vec::new());
    img.to_rgb8().write_to(&mut out, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?;
    let part = dst.with_extension("part");
    std::fs::File::create(&part).and_then(|mut f| f.write_all(out.get_ref())).and_then(|_| std::fs::rename(&part, dst)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        let v = Ok("https://www.youtube.com/watch?v=UQsQQfywg2U".to_string());
        for s in ["https://youtu.be/UQsQQfywg2U?si=abc", " youtube.com/watch?v=UQsQQfywg2U&list=RDxyz&t=3 ", "https://m.youtube.com/shorts/UQsQQfywg2U", "https://music.youtube.com/watch?v=UQsQQfywg2U"] {
            assert_eq!(normalize(s), v, "{s}");
        }
        assert_eq!(normalize("https://www.youtube.com/playlist?list=OLAK5uy_l&si=x").unwrap(), "https://www.youtube.com/playlist?list=OLAK5uy_l");
        assert_eq!(normalize("https://www.youtube.com/@tanzelcore/videos").unwrap(), "https://www.youtube.com/@tanzelcore");
        assert_eq!(normalize("https://www.youtube.com/channel/UCa/releases").unwrap(), "https://www.youtube.com/channel/UCa");
        for s in ["", "abc", "https://example.com/watch?v=UQsQQfywg2U", "https://youtube.com.evil.org/watch?v=UQsQQfywg2U", "https://www.youtube.com/", "https://www.youtube.com/playlist?list=WL", "https://youtu.be/--exec"] {
            assert!(normalize(s).is_err(), "{s}");
        }
    }

    #[test]
    fn playlists() {
        let v: Value = serde_json::from_str(r#"{"title":"Karlo Bonkel","entries":[{"id":"a","title":"Intro","channel":"NB - Topic"},{"id":"p","title":"[Private video]","channel":"NB - Topic"},{"id":"b","title":"X","channel":"NB - Topic"}]}"#).unwrap();
        let f = from_playlist(&v).unwrap();
        assert_eq!(f.project.as_deref(), Some("NB"));
        assert_eq!(f.files.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["yt:a", "yt:b", "ytsq:a"]);
        let v: Value = serde_json::from_str(r#"{"title":"Mix","entries":[{"id":"a","title":"A","channel":"X"},{"id":"b","title":"B","channel":"Y"}]}"#).unwrap();
        assert_eq!(from_playlist(&v).unwrap().project.as_deref(), Some("Mix"));
    }

    #[test]
    fn finds_releases_and_sums() {
        assert_eq!(releases(r#"{"id":"OLAK5uy_a-1","x":"OLAK5uy_b"},"OLAK5uy_a-1""#), ["OLAK5uy_a-1", "OLAK5uy_b"]);
        let h = "EFDEB5D780FABA02B4AF2DDDAAAE6B360C188F97F0E43774DF56E0240B7AEADE";
        assert_eq!(find_sum(&format!("Algorithm : SHA256\r\nHash : {h}\r\nPath : C:\\x")), Some(h.to_lowercase()));
    }

    #[test]
    fn search_hits() {
        let v: Value = serde_json::from_str(r#"{"entries":[{"id":"a","title":"A","channel":"X - Topic","duration":65,"view_count":7},{"id":"b","title":"Live","live_status":"is_live"}]}"#).unwrap();
        let h = hits(&v);
        assert_eq!(h, [Video { id: "a".into(), title: "A".into(), channel: "X - Topic".into(), secs: 65.0, views: 7 }]);
        let l = crate::library::build(&[h[0].folder()]);
        assert_eq!((l.projects[0].name.as_str(), l.albums[0].title.as_str(), l.tracks[0].id.as_str()), ("YouTube-Suche", "X", "yt:a"));
    }

    #[test]
    fn errors() {
        assert!(matches!(explain("WARNING: x\nERROR: [youtube] a: Sign in to confirm you're not a bot."), YtFail::Limit));
        assert!(matches!(explain("ERROR: [youtube] a: Video unavailable"), YtFail::Other(s) if s.contains("gibt es")));
    }
}
