//! Wiedergabe in einem eigenen Thread: läuft auch weiter, wenn das Fenster minimiert ist.

use crate::download::{Downloader, St};
use crate::settings::music_dir;
use rodio::{OutputStream, Sink, Source};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::probe::Hint;
use symphonia::core::units::{Time, TimeBase};

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub path: PathBuf,
}

pub enum Cmd {
    Play { queue: Vec<Item>, at: usize, pos: f64, paused: bool },
    JumpTo(usize),
    Toggle,
    Next,
    Prev,
    SeekBy(f64),
    SeekTo(f64),
    Volume(f32),
    Shuffle(bool),
    Repeat(u8),
    /// Ausgeblendete Titel aus der Warteschlange werfen.
    Remove(Vec<String>),
}

#[derive(Clone, Default)]
pub struct State {
    pub queue: Arc<Vec<Item>>,
    /// Abspielreihenfolge (Indizes in `queue`) und die Stelle darin.
    pub order: Arc<Vec<usize>>,
    pub at: usize,
    pub playing: bool,
    pub loading: bool,
    pub pos: f64,
    pub dur: f64,
    pub error: Option<String>,
}

impl State {
    pub fn current(&self) -> Option<&Item> {
        self.order.get(self.at).and_then(|i| self.queue.get(*i))
    }
}

pub const RING: usize = 8192;

/// Was der Audio-Thread nach außen meldet (ohne Sperren).
pub struct Tap {
    pub ring: Vec<AtomicU32>,
    pub head: AtomicUsize,
    pos_ms: AtomicU64,
    seek_ms: AtomicI64,
    done: AtomicBool,
}

impl Tap {
    fn new() -> Tap {
        Tap { ring: (0..RING).map(|_| AtomicU32::new(0)).collect(), head: AtomicUsize::new(0), pos_ms: AtomicU64::new(0), seek_ms: AtomicI64::new(-1), done: AtomicBool::new(false) }
    }
}

pub struct Player {
    tx: Sender<Cmd>,
    state: Arc<Mutex<State>>,
    pub tap: Arc<Tap>,
}

impl Player {
    pub fn new(dl: Downloader, volume: f32, shuffle: bool, repeat: u8) -> Player {
        let (tx, rx) = channel();
        let state = Arc::new(Mutex::new(State::default()));
        let tap = Arc::new(Tap::new());
        let (s, t) = (state.clone(), tap.clone());
        std::thread::spawn(move || Engine { dl, rx, st: s, tap: t, out: None, volume, shuffle, repeat, fails: 0, stall: (0, Instant::now()), rng: seed() }.run());
        Player { tx, state, tap }
    }

    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }
}

fn seed() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1
}

struct Engine {
    dl: Downloader,
    rx: Receiver<Cmd>,
    st: Arc<Mutex<State>>,
    tap: Arc<Tap>,
    out: Option<(OutputStream, Sink)>,
    volume: f32,
    shuffle: bool,
    repeat: u8,
    fails: usize,
    /// Zuletzt gesehener Sample-Zähler: steht er still, ist das Ausgabegerät weg.
    stall: (usize, Instant),
    rng: u64,
}

impl Engine {
    fn run(mut self) {
        loop {
            match self.rx.recv_timeout(Duration::from_millis(30)) {
                Ok(c) => self.command(c),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.tick();
        }
    }

    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        f(&mut self.st.lock().unwrap())
    }

    /// Reihenfolge neu bestimmen; der Titel mit Index `cur` bleibt der aktuelle.
    fn reorder(&mut self, cur: usize) {
        let n = self.with(|s| s.queue.len());
        let mut o: Vec<usize> = (0..n).collect();
        let mut at = cur;
        if self.shuffle && n > 0 {
            o.swap(0, cur);
            for i in (2..n).rev() {
                self.rng ^= self.rng << 13;
                self.rng ^= self.rng >> 7;
                self.rng ^= self.rng << 17;
                o.swap(i, 1 + (self.rng % i as u64) as usize);
            }
            at = 0;
        }
        self.with(|s| {
            s.order = Arc::new(o);
            s.at = at;
        });
    }

    fn command(&mut self, c: Cmd) {
        match c {
            Cmd::Play { queue, at, pos, paused } => {
                if queue.is_empty() {
                    return;
                }
                let at = at.min(queue.len() - 1);
                self.with(|s| s.queue = Arc::new(queue));
                self.reorder(at);
                self.fails = 0;
                self.load(pos, !paused);
            }
            Cmd::JumpTo(i) => {
                if i < self.with(|s| s.order.len()) {
                    self.fails = 0;
                    self.with(|s| s.at = i);
                    self.load(0.0, true);
                }
            }
            Cmd::Toggle => {
                let (playing, loading, has) = self.with(|s| (s.playing, s.loading, s.current().is_some()));
                if !has {
                    return;
                }
                self.with(|s| s.playing = !playing);
                match &self.out {
                    Some((_, sink)) if !loading => {
                        if playing {
                            sink.pause()
                        } else {
                            sink.play()
                        }
                        self.stall.1 = Instant::now();
                    }
                    // gestoppt (Ende oder Fehler): den Titel neu starten
                    None if !loading && !playing => {
                        self.fails = 0;
                        self.load(0.0, true);
                    }
                    _ => {}
                }
            }
            Cmd::Next => {
                self.fails = 0;
                self.step(false);
            }
            Cmd::Prev => {
                self.fails = 0;
                let (pos, at, playing) = self.with(|s| (s.pos, s.at, s.playing));
                if pos < 3.0 && at > 0 {
                    self.with(|s| s.at -= 1);
                }
                self.load(0.0, playing);
            }
            Cmd::SeekBy(d) => {
                let p = self.with(|s| s.pos) + d;
                self.seek(p);
            }
            Cmd::SeekTo(p) => self.seek(p),
            Cmd::Volume(v) => {
                self.volume = v;
                if let Some((_, s)) = &self.out {
                    s.set_volume(v * v);
                }
            }
            Cmd::Shuffle(on) => {
                self.shuffle = on;
                if let Some(cur) = self.with(|s| s.order.get(s.at).copied()) {
                    self.reorder(cur);
                }
            }
            Cmd::Repeat(r) => self.repeat = r,
            Cmd::Remove(ids) => {
                let Some(cur) = self.with(|s| s.order.get(s.at).copied()) else { return };
                let gone = |t: &Item| ids.contains(&t.id);
                let (was, before, q, playing) = self.with(|s| {
                    let before = s.queue.iter().take(cur).filter(|t| gone(t)).count();
                    let q: Vec<Item> = s.queue.iter().filter(|t| !gone(t)).cloned().collect();
                    (gone(&s.queue[cur]), before, q, s.playing)
                });
                let n = q.len();
                if n == 0 {
                    self.out = None;
                    self.with(|s| *s = State::default());
                    return;
                }
                self.with(|s| s.queue = Arc::new(q));
                self.reorder((cur - before).min(n - 1));
                if was {
                    self.load(0.0, playing);
                }
            }
        }
    }

    fn seek(&mut self, p: f64) {
        let dur = self.with(|s| s.dur);
        if self.out.is_none() || dur <= 0.0 {
            return;
        }
        let p = p.clamp(0.0, (dur - 0.5).max(0.0));
        self.tap.seek_ms.store((p * 1000.0) as i64, Relaxed);
        self.stall.1 = Instant::now();
        self.with(|s| s.pos = p);
    }

    /// Den aktuellen Titel vorbereiten; gestartet wird, sobald die Datei da ist.
    fn load(&mut self, pos: f64, play: bool) {
        self.out = None;
        let found = self.with(|s| {
            let it = s.current().cloned()?;
            s.loading = true;
            s.playing = play;
            s.pos = pos;
            s.dur = 0.0;
            s.error = None;
            Some((it, s.order.get(s.at + 1).and_then(|i| s.queue.get(*i)).cloned()))
        });
        let Some((it, next)) = found else { return };
        // der zuletzt angeforderte Titel kommt zuerst dran
        if let Some(n) = next {
            self.dl.ensure(&n.id, &n.path);
        }
        self.dl.ensure(&it.id, &it.path);
    }

    fn step(&mut self, auto: bool) {
        let (at, n, playing) = self.with(|s| (s.at, s.order.len(), s.playing));
        if n == 0 {
            return;
        }
        if at + 1 < n {
            self.with(|s| s.at = at + 1);
        } else if self.repeat == 1 || !auto {
            self.with(|s| s.at = 0);
        } else {
            // Ende der Warteschlange
            self.out = None;
            self.with(|s| {
                s.playing = false;
                s.loading = false;
                s.pos = 0.0;
            });
            return;
        }
        self.load(0.0, playing);
    }

    fn start(&mut self, it: &Item) -> Result<(), String> {
        let (pos, playing) = self.with(|s| (s.pos, s.playing));
        let (src, dur) = Src::open(&music_dir().join(&it.path), self.tap.clone())?;
        // bei jedem Titel neu öffnen: folgt so dem Standard-Ausgabegerät von Windows
        let (stream, handle) = OutputStream::try_default().map_err(|_| "kein Audio-Ausgabegerät gefunden".to_string())?;
        let sink = Sink::try_new(&handle).map_err(|e| e.to_string())?;
        self.tap.done.store(false, Relaxed);
        self.tap.pos_ms.store((pos * 1000.0) as u64, Relaxed);
        self.tap.seek_ms.store(if pos > 0.5 { (pos * 1000.0) as i64 } else { -1 }, Relaxed);
        sink.set_volume(self.volume * self.volume);
        if !playing {
            sink.pause();
        }
        sink.append(src);
        self.out = Some((stream, sink));
        self.stall = (0, Instant::now());
        self.with(|s| {
            s.loading = false;
            s.dur = dur;
            s.error = None;
        });
        Ok(())
    }

    fn failed(&mut self, e: String) {
        self.out = None;
        self.fails += 1;
        let (n, playing) = self.with(|s| (s.order.len(), s.playing));
        // einen kaputten Titel überspringen, aber nicht endlos im Kreis
        if playing && self.fails < n.min(5) {
            self.step(true);
        } else {
            self.with(|s| {
                s.loading = false;
                s.playing = false;
            });
        }
        self.with(|s| s.error = Some(e));
    }

    fn tick(&mut self) {
        let (loading, playing, cur) = self.with(|s| (s.loading, s.playing, s.current().cloned()));
        let Some(cur) = cur else { return };
        if loading {
            match self.dl.status(&cur.id) {
                St::Done => match self.start(&cur) {
                    Ok(()) => self.fails = 0,
                    Err(e) => self.failed(e),
                },
                St::Error(e) => self.failed(e),
                St::Missing => self.dl.ensure(&cur.id, &cur.path),
                _ => {}
            }
            return;
        }
        if self.out.is_none() {
            return;
        }
        if self.tap.done.load(Relaxed) {
            if self.repeat == 2 {
                self.load(0.0, true);
            } else {
                self.step(true);
            }
            return;
        }
        let seek = self.tap.seek_ms.load(Relaxed);
        let p = if seek >= 0 { seek as u64 } else { self.tap.pos_ms.load(Relaxed) };
        self.with(|s| s.pos = p as f64 / 1000.0);
        // Ausgabegerät weg (Kopfhörer gezogen)? Dann an derselben Stelle neu öffnen.
        let head = self.tap.head.load(Relaxed);
        if !playing || head != self.stall.0 {
            self.stall = (head, Instant::now());
        } else if self.stall.1.elapsed() > Duration::from_secs(3) {
            let pos = self.with(|s| s.pos);
            self.load(pos, true);
        }
    }
}

// ====================================================================== Dekoder

struct Src {
    fmt: Box<dyn FormatReader>,
    dec: Box<dyn Decoder>,
    track: u32,
    tb: TimeBase,
    buf: Vec<f32>,
    i: usize,
    ch: u16,
    rate: u32,
    frame_ch: u16,
    mono: f32,
    tap: Arc<Tap>,
    ended: bool,
}

impl Src {
    fn open(path: &Path, tap: Arc<Tap>) -> Result<(Src, f64), String> {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mss = MediaSourceStream::new(Box::new(f), Default::default());
        // ohne Endungs-Hinweis: der Inhalt entscheidet, nicht der Dateiname
        let opts = FormatOptions { enable_gapless: true, ..Default::default() };
        let p = symphonia::default::get_probe().format(&Hint::new(), mss, &opts, &Default::default()).map_err(|_| "unbekanntes Audioformat".to_string())?;
        let fmt = p.format;
        let t = fmt.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("keine Tonspur")?;
        let cp = t.codec_params.clone();
        let track = t.id;
        let dec = symphonia::default::get_codecs().make(&cp, &DecoderOptions::default()).map_err(|_| "Codec wird nicht unterstützt".to_string())?;
        let rate = cp.sample_rate.unwrap_or(44100);
        let tb = cp.time_base.unwrap_or_else(|| TimeBase::new(1, rate));
        let dur = cp.n_frames.map(|n| tb.calc_time(n)).map(|t| t.seconds as f64 + t.frac).unwrap_or(0.0);
        let mut s = Src { fmt, dec, track, tb, buf: Vec::new(), i: 0, ch: 0, rate, frame_ch: 0, mono: 0.0, tap, ended: false };
        if !s.decode() {
            return Err("Datei lässt sich nicht dekodieren".into());
        }
        Ok((s, dur))
    }

    /// Das nächste Paket dekodieren. false = Ende.
    fn decode(&mut self) -> bool {
        let mut bad = 0;
        loop {
            let pkt = match self.fmt.next_packet() {
                Ok(p) => p,
                Err(SymError::DecodeError(_)) if bad < 200 => {
                    bad += 1;
                    continue;
                }
                Err(_) => return false,
            };
            if pkt.track_id() != self.track {
                continue;
            }
            match self.dec.decode(&pkt) {
                Ok(a) if a.frames() > 0 => {
                    let spec = *a.spec();
                    let n = spec.channels.count().max(1);
                    let mut sb = SampleBuffer::<f32>::new(a.capacity() as u64, spec);
                    sb.copy_interleaved_ref(a);
                    if self.ch == 0 {
                        self.ch = n as u16;
                        self.rate = spec.rate;
                    }
                    self.buf.clear();
                    if n == self.ch as usize {
                        self.buf.extend_from_slice(sb.samples());
                    } else {
                        // Kanalzahl wechselt mitten im Stück
                        for f in sb.samples().chunks(n) {
                            self.buf.extend((0..self.ch as usize).map(|c| f[c % n]));
                        }
                    }
                    self.i = 0;
                    let t = self.tb.calc_time(pkt.ts());
                    self.tap.pos_ms.store(t.seconds * 1000 + (t.frac * 1000.0) as u64, Relaxed);
                    return true;
                }
                Ok(_) => {}
                Err(SymError::DecodeError(_)) if bad < 200 => bad += 1,
                Err(_) => return false,
            }
        }
    }
}

impl Iterator for Src {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.ended {
            return None;
        }
        // nur an Frame-Grenzen springen, sonst vertauschen sich die Kanäle
        if self.frame_ch == 0 {
            let want = self.tap.seek_ms.load(Relaxed);
            if want >= 0 {
                let time = Time::new(want as u64 / 1000, (want % 1000) as f64 / 1000.0);
                if self.fmt.seek(SeekMode::Coarse, SeekTo::Time { time, track_id: Some(self.track) }).is_ok() {
                    self.dec.reset();
                    self.i = self.buf.len();
                }
                // nur löschen, wenn inzwischen kein neuer Sprung kam
                let _ = self.tap.seek_ms.compare_exchange(want, -1, Relaxed, Relaxed);
            }
        }
        if self.i >= self.buf.len() && !self.decode() {
            self.ended = true;
            self.tap.done.store(true, Relaxed);
            return None;
        }
        let s = self.buf[self.i];
        self.i += 1;
        self.mono += s;
        self.frame_ch += 1;
        if self.frame_ch == self.ch {
            let h = self.tap.head.load(Relaxed);
            self.tap.ring[h % RING].store((self.mono / self.ch as f32).to_bits(), Relaxed);
            self.tap.head.store(h.wrapping_add(1), Relaxed);
            self.mono = 0.0;
            self.frame_ch = 0;
        }
        Some(s)
    }
}

impl Source for Src {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.ch
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Selbsttest ohne Tonausgabe: (Länge laut Datei, dekodierte Sekunden, Position nach Sprung in die Mitte)
pub fn probe(path: &Path) -> Result<(f64, f64, f64), String> {
    let tap = Arc::new(Tap::new());
    let (mut s, dur) = Src::open(path, tap.clone())?;
    let per_sec = s.rate as f64 * s.ch as f64;
    let n = s.by_ref().count();
    let (mut s, _) = Src::open(path, tap.clone())?;
    tap.seek_ms.store((dur * 500.0) as i64, Relaxed);
    s.next();
    Ok((dur, n as f64 / per_sec, tap.pos_ms.load(Relaxed) as f64 / 1000.0))
}
