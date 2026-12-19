//! Hintergrund-Downloads: vier Arbeiter, einer davon nur für das, was gleich gespielt werden soll.

use crate::drive;
use crate::settings::music_dir;
use crate::youtube::{self, YtFail};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum St {
    Missing,
    Queued,
    Loading(u64, u64),
    Done,
    Error(String),
}

#[derive(Clone)]
pub struct Job {
    pub id: String,
    pub path: PathBuf,
    /// Nur das eingebettete Cover aus den ID3-Tags holen.
    pub embedded: bool,
    /// Bild (klein): wird auch bei angehaltenen Downloads geholt.
    pub art: bool,
    /// Ersatz-IDs, falls in der ersten Datei kein Cover steckt.
    pub alts: Vec<String>,
}

impl Job {
    fn key(&self) -> String {
        if self.embedded {
            format!("cover:{}", self.id)
        } else {
            self.id.clone()
        }
    }
}

#[derive(Default)]
struct Q {
    prio: VecDeque<Job>,
    bulk: VecDeque<Job>,
    st: HashMap<String, St>,
    paused: bool,
    /// Google bremst: bis dahin keine Hintergrund-Downloads.
    cooldown: Option<Instant>,
    /// dasselbe für YouTube
    yt_cooldown: Option<Instant>,
    /// Im Hintergrund immer nur ein Video auf einmal, sonst sperrt YouTube.
    yt_busy: bool,
}

#[derive(Default)]
struct Inner {
    q: Mutex<Q>,
    cv: Condvar,
    bytes: AtomicU64,
}

#[derive(Clone)]
pub struct Downloader(Arc<Inner>);

#[derive(Default, Clone)]
pub struct Counts {
    pub done: usize,
    pub loading: usize,
    pub queued: usize,
    pub errors: usize,
    pub total: usize,
}

impl Downloader {
    pub fn new(paused: bool) -> Downloader {
        let d = Downloader(Arc::new(Inner::default()));
        d.0.q.lock().unwrap().paused = paused;
        for i in 0..4 {
            let inner = d.0.clone();
            std::thread::spawn(move || worker(inner, i == 0));
        }
        d
    }

    /// Dateien bekannt machen: schon vorhandene sind fertig, der Rest wandert in die Warteschlange.
    pub fn add_all(&self, jobs: Vec<Job>) {
        let have: Vec<bool> = jobs.iter().map(|j| music_dir().join(&j.path).exists()).collect();
        let mut q = self.0.q.lock().unwrap();
        q.bulk.clear();
        let prio: Vec<String> = q.prio.iter().map(Job::key).collect();
        for (k, s) in q.st.iter_mut() {
            if *s == St::Queued && !prio.contains(k) {
                *s = St::Missing;
            }
        }
        let mut seen = HashSet::new();
        for (j, have) in jobs.into_iter().zip(have) {
            let k = j.key();
            if !seen.insert(k.clone()) || matches!(q.st.get(&k), Some(St::Loading(..))) || prio.contains(&k) {
                continue;
            }
            if have {
                q.st.insert(k, St::Done);
            } else {
                q.st.insert(k, St::Queued);
                q.bulk.push_back(j);
            }
        }
        drop(q);
        self.0.cv.notify_all();
    }

    pub fn status(&self, id: &str) -> St {
        self.0.q.lock().unwrap().st.get(id).cloned().unwrap_or(St::Missing)
    }

    /// Diese Datei jetzt laden (vor allen anderen).
    pub fn ensure(&self, id: &str, path: &Path) {
        let mut q = self.0.q.lock().unwrap();
        match q.st.get(id) {
            Some(St::Loading(..)) => return,
            Some(St::Done) if music_dir().join(path).exists() => return,
            _ => {}
        }
        q.prio.retain(|j| j.id != id);
        q.bulk.retain(|j| j.embedded || j.id != id);
        q.st.insert(id.to_string(), St::Queued);
        q.prio.push_front(Job { id: id.into(), path: path.into(), embedded: false, art: false, alts: Vec::new() });
        drop(q);
        self.0.cv.notify_all();
    }

    pub fn paused(&self) -> bool {
        self.0.q.lock().unwrap().paused
    }

    pub fn set_paused(&self, p: bool) {
        self.0.q.lock().unwrap().paused = p;
        self.0.cv.notify_all();
    }

    pub fn cooling(&self) -> bool {
        let q = self.0.q.lock().unwrap();
        waiting(q.cooldown) || waiting(q.yt_cooldown)
    }

    pub fn bytes(&self) -> u64 {
        self.0.bytes.load(Ordering::Relaxed)
    }

    pub fn counts<'a>(&self, ids: impl Iterator<Item = &'a str>) -> Counts {
        let q = self.0.q.lock().unwrap();
        let mut c = Counts::default();
        for id in ids {
            c.total += 1;
            match q.st.get(id) {
                Some(St::Done) => c.done += 1,
                Some(St::Loading(..)) => c.loading += 1,
                Some(St::Error(_)) => c.errors += 1,
                Some(St::Queued) => c.queued += 1,
                _ => {}
            }
        }
        c
    }
}

fn waiting(c: Option<Instant>) -> bool {
    c.map(|c| c > Instant::now()).unwrap_or(false)
}

/// Ton von YouTube (Vorschaubilder sind harmlos).
fn is_video(j: &Job) -> bool {
    j.id.starts_with("yt:")
}

enum Fail {
    /// Drosselung: später nochmal
    Limit,
    /// Datei ohne Cover: nochmal versuchen bringt nichts
    NoPicture,
    Other(String),
}

fn worker(inner: Arc<Inner>, only_prio: bool) {
    loop {
        let mut slot = false;
        let job = {
            let mut q = inner.q.lock().unwrap();
            loop {
                if let Some(j) = q.prio.pop_front() {
                    q.st.insert(j.key(), St::Loading(0, 0));
                    break j;
                }
                if !only_prio {
                    let (paused, drive, yt) = (q.paused, !waiting(q.cooldown), !waiting(q.yt_cooldown) && !q.yt_busy);
                    let free = |j: &Job| (!paused || j.art) && if is_video(j) { yt } else { drive || j.id.starts_with("yt") };
                    // Bilder stehen immer vorn in der Schlange
                    if let Some(j) = q.bulk.iter().position(free).and_then(|i| q.bulk.remove(i)) {
                        slot = is_video(&j);
                        q.yt_busy |= slot;
                        q.st.insert(j.key(), St::Loading(0, 0));
                        break j;
                    }
                }
                q = inner.cv.wait_timeout(q, Duration::from_secs(2)).unwrap().0;
            }
        };
        let key = job.key();
        let mut res = Err(Fail::Other(String::new()));
        for attempt in 0..3u64 {
            if attempt > 0 {
                std::thread::sleep(Duration::from_secs(attempt * 2));
            }
            res = if job.embedded { fetch_embedded(&job) } else { fetch(&inner, &job, &key) };
            if matches!(res, Ok(()) | Err(Fail::Limit | Fail::NoPicture)) {
                break;
            }
        }
        let mut q = inner.q.lock().unwrap();
        if slot {
            q.yt_busy = false;
        }
        let st = match res {
            Ok(()) => St::Done,
            Err(Fail::Limit) if is_video(&job) => {
                q.yt_cooldown = Some(Instant::now() + Duration::from_secs(600));
                St::Error("YouTube drosselt gerade - später nochmal".into())
            }
            Err(Fail::Limit) => {
                q.cooldown = Some(Instant::now() + Duration::from_secs(90));
                St::Error("Google Drive drosselt gerade - später nochmal".into())
            }
            Err(Fail::NoPicture) => St::Error("kein Cover in den Tags".into()),
            Err(Fail::Other(e)) => St::Error(e),
        };
        q.st.insert(key, st);
    }
}

fn get(id: &str, range: Option<(u64, u64)>) -> Result<ureq::Response, Fail> {
    let mut r = drive::agent().get(&drive::file_url(id));
    if let Some((a, b)) = range {
        r = r.set("Range", &format!("bytes={a}-{b}"));
    }
    match r.call() {
        // eine HTML-Seite statt der Datei ist die "zu viele Downloads"-Meldung
        Ok(r) if r.content_type().starts_with("text/html") => Err(Fail::Limit),
        Ok(r) => Ok(r),
        Err(ureq::Error::Status(429 | 403, _)) => Err(Fail::Limit),
        Err(ureq::Error::Status(404, _)) => Err(Fail::Other("Datei gibt es auf Drive nicht mehr".into())),
        Err(ureq::Error::Status(c, _)) => Err(Fail::Other(format!("Google Drive antwortet mit {c}"))),
        Err(_) => Err(Fail::Other("keine Verbindung zu Google Drive".into())),
    }
}

fn io(e: std::io::Error) -> Fail {
    Fail::Other(e.to_string())
}

fn fetch(inner: &Inner, job: &Job, key: &str) -> Result<(), Fail> {
    let dst = music_dir().join(&job.path);
    if dst.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(dst.parent().unwrap_or(Path::new("."))).map_err(io)?;
    if let Some(id) = job.id.strip_prefix("yt:") {
        let last = std::cell::Cell::new(0);
        let step = |got: u64, total: u64| {
            inner.bytes.fetch_add(got.saturating_sub(last.replace(got)), Ordering::Relaxed);
            inner.q.lock().unwrap().st.insert(key.to_string(), St::Loading(got, total));
        };
        return youtube::download(id, &dst, step).map_err(|e| match e {
            YtFail::Limit => Fail::Limit,
            YtFail::Other(s) => Fail::Other(s),
        });
    }
    if let Some((kind, id)) = job.id.split_once(':').filter(|k| k.0.starts_with("yt")) {
        return youtube::thumbnail(id, kind == "ytsq", &dst).map_err(Fail::Other);
    }
    let resp = get(&job.id, None)?;
    let total: u64 = resp.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    let part = dst.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(io)?;
    let mut rd = resp.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut got = 0u64;
    loop {
        let n = match rd.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => return Err(Fail::Other("Verbindung abgebrochen".into())),
        };
        file.write_all(&buf[..n]).map_err(io)?;
        got += n as u64;
        inner.bytes.fetch_add(n as u64, Ordering::Relaxed);
        inner.q.lock().unwrap().st.insert(key.to_string(), St::Loading(got, total));
    }
    drop(file);
    if got == 0 || (total > 0 && got != total) {
        let _ = std::fs::remove_file(&part);
        return Err(Fail::Other("Download unvollständig".into()));
    }
    std::fs::rename(&part, &dst).map_err(io)
}

fn read_all(r: ureq::Response, max: u64) -> Result<Vec<u8>, Fail> {
    let mut v = Vec::new();
    r.into_reader().take(max).read_to_end(&mut v).map_err(io)?;
    Ok(v)
}

/// Nur die ID3-Tags am Dateianfang laden und das Bild darin speichern.
fn fetch_embedded(job: &Job) -> Result<(), Fail> {
    let dst = music_dir().join(&job.path);
    if dst.exists() {
        return Ok(());
    }
    let mut pic = None;
    for id in std::iter::once(&job.id).chain(&job.alts) {
        let head = read_all(get(id, Some((0, 9)))?, 10)?;
        if head.len() < 10 || &head[..3] != b"ID3" {
            continue;
        }
        let len = syncsafe(&head[6..10]) as u64 + 10;
        if len > 24 << 20 {
            continue;
        }
        pic = id3_picture(&read_all(get(id, Some((0, len - 1)))?, len)?);
        if pic.is_some() {
            break;
        }
    }
    let pic = pic.ok_or(Fail::NoPicture)?;
    std::fs::create_dir_all(dst.parent().unwrap_or(Path::new("."))).map_err(io)?;
    let part = dst.with_extension("part");
    std::fs::write(&part, pic).map_err(io)?;
    std::fs::rename(&part, &dst).map_err(io)
}

fn syncsafe(b: &[u8]) -> usize {
    b.iter().take(4).fold(0, |a, x| (a << 7) | (*x & 0x7f) as usize)
}

/// Unsynchronisation rückgängig machen: FF 00 → FF
fn resync(d: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(d.len());
    let mut i = 0;
    while i < d.len() {
        o.push(d[i]);
        i += if d[i] == 0xff && d.get(i + 1) == Some(&0) { 2 } else { 1 };
    }
    o
}

/// Das erste Bild (APIC) aus einem ID3v2.3/2.4-Tag.
pub fn id3_picture(tag: &[u8]) -> Option<Vec<u8>> {
    if tag.len() < 10 || &tag[..3] != b"ID3" || !matches!(tag[3], 3 | 4) {
        return None;
    }
    let v4 = tag[3] == 4;
    let flags = tag[5];
    let end = (10 + syncsafe(&tag[6..10])).min(tag.len());
    // v2.3 wendet die Unsynchronisation auf den ganzen Tag an, v2.4 pro Frame
    let body = if !v4 && flags & 0x80 != 0 { resync(&tag[10..end]) } else { tag[10..end].to_vec() };
    let be = |b: &[u8]| b.iter().take(4).fold(0usize, |a, x| (a << 8) | *x as usize);
    let mut i = 0;
    if flags & 0x40 != 0 {
        i = if v4 { syncsafe(body.get(..4)?) } else { be(body.get(..4)?) + 4 };
    }
    while i + 10 <= body.len() && body[i] != 0 {
        let size = if v4 { syncsafe(&body[i + 4..i + 8]) } else { be(&body[i + 4..i + 8]) };
        let ff = body[i + 9];
        let data = body.get(i + 10..(i + 10).checked_add(size)?)?;
        if &body[i..i + 4] == b"APIC" {
            let mut d = data.to_vec();
            if v4 && ff & 0x01 != 0 {
                d.drain(..4.min(d.len()));
            }
            if v4 && (ff & 0x02 != 0 || flags & 0x80 != 0) {
                d = resync(&d);
            }
            // Das Bild beginnt nach Kodierung, MIME-Typ, Bildart und Beschreibung.
            let enc = *d.first()?;
            let mut p = 1 + d[1..].iter().position(|b| *b == 0)? + 2;
            if enc == 1 || enc == 2 {
                while d.get(p..p + 2)? != [0, 0] {
                    p += 2;
                }
                p += 2;
            } else {
                p += d.get(p..)?.iter().position(|b| *b == 0)? + 1;
            }
            let img = d.get(p..)?.to_vec();
            return (img.len() > 100).then_some(img);
        }
        i += 10 + size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_picture() {
        let img = vec![0xffu8; 200];
        let mut frame = vec![0u8];
        frame.extend(b"image/jpeg\0\x03\0");
        frame.extend(&img);
        let mut body = b"TIT2\0\0\0\x02\0\0\0A".to_vec();
        body.extend(b"APIC");
        body.extend((frame.len() as u32).to_be_bytes());
        body.extend([0, 0]);
        body.extend(&frame);
        let n = body.len();
        let mut tag = b"ID3\x03\0\0".to_vec();
        tag.extend([0, 0, (n >> 7) as u8, (n & 0x7f) as u8]);
        tag.extend(&body);
        assert_eq!(id3_picture(&tag), Some(img));
        assert_eq!(id3_picture(&tag[..40]), None);
        assert_eq!(id3_picture(b"nix"), None);
    }
}
