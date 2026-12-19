//! Zustand, Tastatur und Maus. Gezeichnet wird in `draw`.

mod draw;

use crate::art::Arts;
use crate::covers::Covers;
use crate::download::{Downloader, Job};
use crate::drive::RawFolder;
use crate::grid::{Area, Grid, Paint};
use crate::library::{self, fold, Library};
use crate::player::{Cmd, Item, Player, State};
use crate::script::{Script, Step};
use crate::settings::{data_dir, music_dir, write_atomic, Settings};
use crate::sources::{self, Source};
use crate::theme::{mix, themes, Theme};
use crate::update::{self, Release};
use crate::viz::Viz;
use crate::youtube::{self, Video};
use egui::{Color32, Event, FontId, Id, Key, Modifiers, Pos2, Sense, TextureHandle, TextureOptions, ViewportCommand};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Home,
    Project,
    Now,
    Search,
    Downloads,
    Sources,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum K {
    Ch(char),
    Esc,
    Enter,
    Bs,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PgUp,
    PgDn,
    /// Umschalt/Strg + links/rechts
    Seek(i8),
    Zoom(i8),
    F(u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Menu(usize),
    Project(usize),
    Album(usize),
    Track(usize),
    Result(usize),
    /// Suchtreffer von YouTube und sein "+"
    Video(usize),
    Add(usize),
    /// Suche umschalten: Bibliothek / YouTube
    Scope(bool),
    Queue(usize),
    Theme(usize),
    Source(usize),
    /// Eingabefeld für einen Link
    Link,
    Seek,
    Vol,
    Toggle,
    Next,
    Prev,
    Shuffle,
    Repeat,
    Back,
    Now,
    Cover,
    ClosePopup,
    /// Knopf im Update-Popup, steht für eine Taste
    Press(K),
    Popup,
}

#[derive(Clone, Copy, PartialEq)]
enum Found {
    Album(usize),
    Track(usize),
}

/// Nachricht zu einer Quelle (Kennung, Inhalt).
enum Net {
    Progress(String, String),
    Done(String, Result<Vec<RawFolder>, String>),
    /// Treffer zu einer YouTube-Suche
    Videos(String, Result<Vec<Video>, String>),
    /// Ergebnis der Update-Suche; true = der Nutzer hat danach gefragt
    Update(Result<Option<Release>, String>, bool),
    Installed(Result<(), String>),
}

/// Zustand einer Quelle.
#[derive(Clone)]
enum Src {
    Busy(String),
    Ok,
    Err(String),
}

/// Wie weit ein Update ist.
#[derive(Clone, PartialEq)]
enum Up {
    Ask,
    Loading,
    Ready,
    Failed(String),
}

enum Popup {
    Update(Release, Up),
    /// Auswahl und das Theme von vorher (für Esc)
    Theme(usize, String),
    Help,
}

/// Auswahl und Scrollstand einer Liste.
#[derive(Default, Clone, Copy)]
struct List {
    sel: usize,
    top: usize,
}

impl List {
    fn key(&mut self, k: K, n: usize) -> bool {
        let last = n.saturating_sub(1);
        self.sel = match k {
            K::Up | K::Ch('w') | K::Ch('k') => if self.sel == 0 { last } else { self.sel - 1 },
            K::Down | K::Ch('s') | K::Ch('j') => if self.sel >= last { 0 } else { self.sel + 1 },
            K::PgUp => self.sel.saturating_sub(10),
            K::PgDn => (self.sel + 10).min(last),
            K::Home => 0,
            K::End => last,
            _ => return false,
        };
        true
    }

    /// An `n` Einträge und `room` sichtbare Zeilen anpassen.
    fn fit(&mut self, n: usize, room: usize) {
        let room = room.max(1);
        self.sel = self.sel.min(n.saturating_sub(1));
        self.top = self.top.min(n.saturating_sub(room)).min(self.sel).max((self.sel + 1).saturating_sub(room));
    }
}

const MENU: [(&str, char); 10] = [("Weiterhören", ' '), ("Alles zufällig", 'z'), ("Suche", '/'), ("YouTube-Suche", 'y'), ("Läuft gerade", 'v'), ("Quellen / YouTube", 'u'), ("Downloads", 'g'), ("Themes", 't'), ("Hilfe", 'h'), ("Beenden", 'q')];

pub struct App {
    set: Settings,
    saved: String,
    th: Theme,
    lib: Arc<Library>,
    /// Alles Gelesene, auch von abgeschalteten Quellen
    raw: Vec<RawFolder>,
    /// ID → Titel
    by_id: HashMap<String, usize>,
    ctx: egui::Context,
    tx: Sender<Net>,
    net: Receiver<Net>,
    src: HashMap<String, Src>,
    sources: List,
    /// Der Link, der gerade eingetippt wird
    link: String,
    dl: Downloader,
    player: Player,
    st: State,
    covers: Covers,
    viz: Viz,
    screen: Screen,
    back: Vec<Screen>,
    popup: Option<Popup>,
    menu_focus: bool,
    menu: List,
    projects: List,
    albums: List,
    tracks: List,
    queue: List,
    queue_at: usize,
    /// Nach ←/→: rechts (Titel) oder links (Alben)
    track_focus: bool,
    results: List,
    query: String,
    typing: bool,
    found: Vec<Found>,
    /// Suche auf YouTube statt in der Bibliothek
    online: bool,
    videos: Vec<Video>,
    video: List,
    /// Wonach zuletzt gesucht wurde, und wie es steht
    asked: String,
    asking: Src,
    show_hidden: bool,
    muted: Option<f32>,
    lsd: bool,
    msg: Option<(String, bool, Instant)>,
    last_err: Option<String>,
    hits: Vec<(Area, Hit)>,
    drag: Option<Hit>,
    seek_preview: Option<f32>,
    hover: Option<(usize, usize)>,
    last_mouse: Option<Pos2>,
    now: f64,
    fit: HashMap<char, f32>,
    fit_size: f32,
    tile: TextureHandle,
    arts: Arts,
    theme_sent: Option<bool>,
    speed: (Instant, u64, f64),
    script: Option<Script>,
    injected: Vec<K>,
    click: Option<(usize, usize)>,
    resumed: bool,
    closing: bool,
}

/// Hintergrundkachel in den Farben des Themes: gewebte Struktur, bei Mond und Sonne mit Sternen.
fn tile(ctx: &egui::Context, th: &Theme) -> TextureHandle {
    let n = 64;
    let mut s: u32 = 0x68686;
    let px = (0..n * n)
        .map(|i| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let weave = if (i % n / 2 + i / n / 2) % 2 == 0 { 0.03 } else { 0.0 };
            let star = if th.sky && (s >> 8) % 700 == 0 { 0.35 } else { 0.0 };
            mix(th.bg, if star > 0.0 { th.accent } else { th.border_glow() }, (s % 26) as f32 / 26.0 * 0.08 + weave + star)
        })
        .collect();
    ctx.load_texture("tile", egui::ColorImage { size: [n, n], pixels: px }, TextureOptions::NEAREST_REPEAT)
}

impl App {
    pub fn new(cc: &eframe::CreationContext, set: Settings) -> App {
        let ctx = &cc.egui_ctx;
        ctx.set_fonts(crate::fonts::build());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let dl = Downloader::new(!set.auto_download);
        let player = Player::new(dl.clone(), set.volume, set.shuffle, set.repeat);
        let all = themes();
        let th = all.iter().find(|t| t.name == set.theme).unwrap_or(&all[0]).clone();
        let (tx, net) = channel();
        let mut app = App {
            saved: String::new(),
            lib: Arc::default(),
            raw: Vec::new(),
            by_id: HashMap::new(),
            ctx: ctx.clone(),
            tx,
            net,
            src: HashMap::new(),
            sources: List::default(),
            link: String::new(),
            dl,
            player,
            st: State::default(),
            covers: Covers::new(),
            viz: Viz::default(),
            screen: Screen::Home,
            back: Vec::new(),
            popup: None,
            menu_focus: false,
            menu: List::default(),
            projects: List::default(),
            albums: List::default(),
            tracks: List::default(),
            queue: List::default(),
            queue_at: usize::MAX,
            track_focus: false,
            results: List::default(),
            query: String::new(),
            typing: false,
            found: Vec::new(),
            online: false,
            videos: Vec::new(),
            video: List::default(),
            asked: String::new(),
            asking: Src::Ok,
            show_hidden: false,
            muted: None,
            lsd: false,
            msg: None,
            last_err: None,
            hits: Vec::new(),
            drag: None,
            seek_preview: None,
            hover: None,
            last_mouse: None,
            now: 0.0,
            fit: HashMap::new(),
            fit_size: 0.0,
            tile: tile(ctx, &th),
            arts: Arts::load(ctx),
            th,
            theme_sent: None,
            speed: (Instant::now(), 0, 0.0),
            script: Script::from_env(),
            injected: Vec::new(),
            click: None,
            resumed: false,
            closing: false,
            set,
        };
        // die zuletzt gelesene Ordnerliste: sofort da, auch ohne Internet
        if let Some(mut raw) = std::fs::read(data_dir().join("index.json")).ok().and_then(|b| serde_json::from_slice::<Vec<RawFolder>>(&b).ok()) {
            // Listen aus Version 0.1 kannten nur das Archiv
            for f in raw.iter_mut().filter(|f| f.source.is_empty()) {
                f.source = sources::ARCHIVE.into();
            }
            app.raw = raw;
            app.rebuild();
        }
        app.sync_all();
        // bei Tests nur, wenn es gerade um Updates geht
        if app.script.is_none() || std::env::var_os("TAENZEL_VERSION").is_some() {
            app.look_for_update(false);
        }
        app
    }

    fn look_for_update(&self, asked: bool) {
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Net::Update(update::check(), asked));
            ctx.request_repaint();
        });
    }

    /// Enter im Update-Popup.
    fn do_update(&mut self) {
        let Some(Popup::Update(rel, up)) = &mut self.popup else { return };
        match up {
            Up::Ask | Up::Failed(_) => {
                *up = Up::Loading;
                let (rel, tx, ctx) = (rel.clone(), self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(Net::Installed(update::install(&rel)));
                    ctx.request_repaint();
                });
            }
            Up::Loading => {}
            Up::Ready => {
                if let Err(e) = { self.set.last_pos = self.st.pos; self.set.save(); update::restart() } {
                    *up = Up::Failed(e);
                } else {
                    self.quit();
                }
            }
        }
    }

    fn all_sources(&self) -> Vec<Source> {
        sources::all(&self.set)
    }

    /// Alle eingeschalteten Quellen neu lesen.
    fn sync_all(&mut self) {
        for s in self.all_sources().into_iter().filter(|s| s.on) {
            self.sync(&s.url);
        }
    }

    fn sync(&mut self, url: &str) {
        if matches!(self.src.get(url), Some(Src::Busy(_))) {
            return;
        }
        self.src.insert(url.into(), Src::Busy("wird gelesen".into()));
        let (tx, ctx, url) = (self.tx.clone(), self.ctx.clone(), url.to_string());
        std::thread::spawn(move || {
            let tx2 = std::sync::Mutex::new(tx.clone());
            let r = sources::crawl(&url, |s| {
                let _ = tx2.lock().unwrap().send(Net::Progress(url.clone(), s));
                ctx.request_repaint();
            });
            let _ = tx.send(Net::Done(url, r));
            ctx.request_repaint();
        });
    }

    /// Was gerade gelesen wird, für die Anzeige.
    fn busy(&self) -> Option<String> {
        let tool = youtube::status();
        if !tool.is_empty() {
            return Some(tool);
        }
        self.all_sources().iter().find_map(|s| match self.src.get(&s.url) {
            Some(Src::Busy(t)) => Some(t.clone()),
            _ => None,
        })
    }

    fn source_error(&self) -> Option<String> {
        self.all_sources().iter().filter(|s| s.on).find_map(|s| match self.src.get(&s.url) {
            Some(Src::Err(e)) => Some(e.clone()),
            _ => None,
        })
    }

    /// Name einer Quelle; bei eigenen Links aus dem, was darin gefunden wurde.
    fn source_name(&self, s: &Source) -> String {
        if !s.name.is_empty() {
            return s.name.into();
        }
        let Some(f) = self.raw.iter().find(|f| f.source == s.url) else { return s.url.clone() };
        let (p, a) = (f.project.clone().unwrap_or_default(), f.path.last().cloned().unwrap_or_default());
        let name = match f.files.first() {
            Some(v) if s.url.contains("/watch?") && v.name.contains(&p) => v.name.clone(),
            Some(v) if s.url.contains("/watch?") => format!("{p} – {}", v.name),
            _ if s.url.contains("/playlist?") && p != a => format!("{p} – {a}"),
            _ => p,
        };
        library::display(&name)
    }

    fn save_index(&self) {
        if let Ok(b) = serde_json::to_vec(&self.raw) {
            write_atomic(&data_dir().join("index.json"), &b);
        }
    }

    /// Den eingetippten Link als Quelle aufnehmen.
    fn add_link(&mut self) {
        match youtube::normalize(&self.link) {
            Err(e) => self.complain(e),
            Ok(url) => {
                let list = self.all_sources();
                if let Some(i) = list.iter().position(|s| s.url == url) {
                    self.sources.sel = i;
                    self.say("Den Link gibt es schon");
                } else {
                    self.sources.sel = list.len();
                    self.set.own_sources.push(url.clone());
                    self.say("Link hinzugefügt – wird gelesen");
                    self.sync(&url);
                }
                self.link.clear();
                self.typing = false;
            }
        }
    }

    fn toggle_source(&mut self) {
        let list = self.all_sources();
        let Some(s) = list.get(self.sources.sel) else { return };
        let name = self.source_name(s);
        if s.on {
            self.set.sources_off.insert(s.url.clone());
            self.say(format!("{name} ist aus"));
        } else {
            self.set.sources_off.remove(&s.url);
            self.say(format!("{name} ist an"));
            self.sync(&s.url);
        }
        self.rebuild();
    }

    /// Eigene Links entfernen; feste Quellen lassen sich nur abschalten.
    fn remove_source(&mut self) {
        let list = self.all_sources();
        let Some(s) = list.get(self.sources.sel) else { return };
        if !s.name.is_empty() {
            self.say("Feste Quelle: Enter schaltet sie aus");
            return;
        }
        let name = self.source_name(s);
        self.set.own_sources.retain(|u| *u != s.url);
        self.set.sources_off.remove(&s.url);
        self.src.remove(&s.url);
        self.raw.retain(|f| f.source != s.url);
        self.save_index();
        self.rebuild();
        self.say(format!("{name} entfernt · geladene Dateien bleiben in Musik"));
    }

    /// Bibliothek aus den eingeschalteten Quellen bauen; die Auswahl bleibt, wo sie war.
    fn rebuild(&mut self) {
        let project = self.cur_project().map(|p| self.lib.projects[p].name.clone());
        let album = self.album_rows().get(self.albums.sel).copied().flatten().map(|a| self.lib.albums[a].key.clone());
        let track = self.track_rows().get(self.tracks.sel).map(|t| self.lib.tracks[*t].id.clone());
        let on: Vec<RawFolder> = self.all_sources().iter().filter(|s| s.on).flat_map(|s| self.raw.iter().filter(|f| f.source == s.url).cloned()).chain(self.raw.iter().filter(|f| f.source == sources::SEARCH).cloned()).collect();
        self.lib = Arc::new(library::build(&on));
        let i = self.vis_projects().iter().position(|p| Some(&self.lib.projects[*p].name) == project.as_ref());
        if i.is_none() && self.screen == Screen::Project {
            self.go_back();
        }
        self.back.retain(|b| i.is_some() || *b != Screen::Project);
        self.projects.sel = i.unwrap_or(0);
        if let Some(k) = album {
            self.albums.sel = self.album_rows().iter().position(|a| a.map(|a| self.lib.albums[a].key == k).unwrap_or(false)).unwrap_or(0);
        }
        self.tracks.sel = self.track_rows().iter().position(|t| Some(&self.lib.tracks[*t].id) == track.as_ref()).unwrap_or(0);
        self.by_id = self.lib.tracks.iter().enumerate().map(|(i, t)| (t.id.clone(), i)).collect();
        self.update_search();
        self.queue_downloads();
        if !self.resumed {
            self.resumed = true;
            if let Some(t) = self.by_id.get(&self.set.last_track).copied().filter(|t| !self.hidden(*t)) {
                let list = self.visible(&self.lib.albums[self.lib.tracks[t].album].tracks);
                let at = list.iter().position(|x| *x == t).unwrap_or(0);
                self.player.send(Cmd::Play { queue: self.items(&list), at, pos: self.set.last_pos, paused: true });
            }
        }
    }

    /// Cover zuerst, dann alle sichtbaren Titel.
    fn queue_downloads(&mut self) {
        let lib = &self.lib;
        let mut jobs: Vec<Job> = lib.images.iter().map(|(id, p)| Job { id: id.clone(), path: p.clone(), embedded: false, art: true, alts: Vec::new() }).collect();
        jobs.extend(lib.albums.iter().filter_map(|a| a.cover.as_ref()).filter(|c| c.embedded).map(|c| Job { id: c.id.clone(), path: c.path.clone(), embedded: true, art: true, alts: c.alts.clone() }));
        jobs.extend(lib.tracks.iter().filter(|t| !self.set.hidden.contains(&t.id)).map(|t| Job { id: t.id.clone(), path: t.path.clone(), embedded: false, art: false, alts: Vec::new() }));
        self.dl.add_all(jobs);
    }

    fn poll_net(&mut self) {
        while let Ok(m) = self.net.try_recv() {
            match m {
                Net::Progress(url, s) => {
                    if let Some(x @ Src::Busy(_)) = self.src.get_mut(&url) {
                        *x = Src::Busy(s);
                    }
                }
                Net::Update(r, asked) => match r {
                    Ok(Some(rel)) if asked || rel.version != self.set.skip_version => {
                        // niemanden beim Tippen unterbrechen
                        if self.popup.is_none() && !self.typing {
                            self.popup = Some(Popup::Update(rel, Up::Ask));
                        } else {
                            self.say(format!("Version {} ist da · I zeigt sie", rel.version));
                        }
                    }
                    Ok(None) if asked => self.say(format!("Version {} ist die neueste", update::current())),
                    Err(e) if asked => self.complain(format!("Update-Suche: {e}")),
                    _ => {}
                },
                Net::Installed(r) => {
                    if let Some(Popup::Update(_, up)) = &mut self.popup {
                        *up = match r {
                            Ok(()) => Up::Ready,
                            Err(e) => Up::Failed(e),
                        };
                    }
                }
                Net::Videos(q, r) => {
                    if q == self.asked {
                        match r {
                            Ok(v) => {
                                self.typing &= v.is_empty() || self.query.trim() != q || self.screen != Screen::Search;
                                self.videos = v;
                                self.video = List::default();
                                self.asking = Src::Ok;
                            }
                            Err(e) => self.asking = Src::Err(e),
                        }
                    }
                }
                Net::Done(url, r) => {
                    // inzwischen entfernt?
                    let Some(s) = self.all_sources().into_iter().find(|s| s.url == url) else { continue };
                    match r {
                        Ok(new) => {
                            self.src.insert(url.clone(), Src::Ok);
                            let old: Vec<RawFolder> = self.raw.iter().filter(|f| f.source == url).cloned().collect();
                            if new != old {
                                // was jetzt eine eigene Quelle hat, muss nicht mehr unter "YouTube-Suche" stehen
                                let has = |id: &str| new.iter().flat_map(|f| &f.files).any(|f| f.id == id);
                                self.raw.retain(|f| f.source != url && !(f.source == sources::SEARCH && f.files.iter().any(|x| x.id.starts_with("yt:") && has(&x.id))));
                                self.raw.extend(new);
                                self.save_index();
                                self.rebuild();
                                let name = self.source_name(&s);
                                self.say(if old.is_empty() { format!("{name} ist da") } else { format!("Neues bei {name}") });
                            }
                        }
                        Err(e) => {
                            if s.name.is_empty() {
                                self.complain(format!("{}: {e}", self.source_name(&s)));
                            }
                            self.src.insert(url, Src::Err(e));
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ Helfer

    fn say(&mut self, s: impl Into<String>) {
        self.msg = Some((s.into(), false, Instant::now()));
    }

    fn complain(&mut self, s: impl Into<String>) {
        self.msg = Some((s.into(), true, Instant::now()));
    }

    fn hidden(&self, t: usize) -> bool {
        self.set.hidden.contains(&self.lib.tracks[t].id)
    }

    fn visible(&self, tracks: &[usize]) -> Vec<usize> {
        tracks.iter().copied().filter(|t| !self.hidden(*t)).collect()
    }

    fn listed(&self, tracks: &[usize]) -> Vec<usize> {
        if self.show_hidden { tracks.to_vec() } else { self.visible(tracks) }
    }

    fn vis_albums(&self, p: usize) -> Vec<usize> {
        self.lib.projects.get(p).map(|p| p.albums.iter().copied().filter(|a| !self.listed(&self.lib.albums[*a].tracks).is_empty()).collect()).unwrap_or_default()
    }

    fn vis_projects(&self) -> Vec<usize> {
        (0..self.lib.projects.len()).filter(|p| !self.vis_albums(*p).is_empty()).collect()
    }

    fn cur_project(&self) -> Option<usize> {
        self.vis_projects().get(self.projects.sel).copied()
    }

    /// Einträge der Albenliste; None = "Alle Titel".
    fn album_rows(&self) -> Vec<Option<usize>> {
        let a = self.cur_project().map(|p| self.vis_albums(p)).unwrap_or_default();
        let mut v: Vec<Option<usize>> = if a.len() > 1 { vec![None] } else { Vec::new() };
        v.extend(a.into_iter().map(Some));
        v
    }

    /// Titel des ausgewählten Albums (oder des ganzen Projekts).
    fn track_rows(&self) -> Vec<usize> {
        match self.album_rows().get(self.albums.sel) {
            Some(Some(a)) => self.listed(&self.lib.albums[*a].tracks),
            Some(None) => self.cur_project().map(|p| self.vis_albums(p)).unwrap_or_default().iter().flat_map(|a| self.listed(&self.lib.albums[*a].tracks)).collect(),
            None => Vec::new(),
        }
    }

    fn items(&self, tracks: &[usize]) -> Vec<Item> {
        tracks.iter().map(|t| &self.lib.tracks[*t]).map(|t| Item { id: t.id.clone(), path: t.path.clone() }).collect()
    }

    /// `tracks` als Warteschlange abspielen, ab `start` (None: vorne bzw. zufällig).
    fn play(&mut self, tracks: &[usize], start: Option<usize>) {
        let list: Vec<usize> = tracks.iter().copied().filter(|t| !self.hidden(*t) || Some(*t) == start).collect();
        if list.is_empty() {
            return;
        }
        let at = match start {
            Some(s) => list.iter().position(|t| *t == s).unwrap_or(0),
            None if self.set.shuffle => (self.now * 7919.0) as usize % list.len(),
            None => 0,
        };
        self.player.send(Cmd::Play { queue: self.items(&list), at, pos: 0.0, paused: false });
    }

    fn cur_track(&self) -> Option<usize> {
        self.st.current().and_then(|c| self.by_id.get(&c.id).copied())
    }

    fn go(&mut self, s: Screen) {
        if self.screen != s {
            self.back.retain(|b| *b != s);
            self.back.push(self.screen);
            self.screen = s;
        }
        self.typing = s == Screen::Search;
    }

    fn go_back(&mut self) {
        self.typing = false;
        self.screen = self.back.pop().unwrap_or(Screen::Home);
        if self.screen == Screen::Home {
            self.back.clear();
        }
    }

    fn open_project(&mut self, sel: usize) {
        self.projects.sel = sel;
        self.albums = List::default();
        self.tracks = List::default();
        // "Alle Titel" steht oben, ausgewählt ist aber gleich das erste Album
        self.albums.sel = usize::from(self.album_rows().len() > 1);
        self.track_focus = false;
        self.go(Screen::Project);
    }

    /// Projekt und Album eines Titels öffnen und ihn auswählen.
    fn reveal(&mut self, t: usize) {
        let tr = &self.lib.tracks[t];
        let (p, a) = (tr.project, tr.album);
        let Some(i) = self.vis_projects().iter().position(|x| *x == p) else { return };
        self.open_project(i);
        self.albums.sel = self.album_rows().iter().position(|x| *x == Some(a)).unwrap_or(0);
        self.tracks.sel = self.track_rows().iter().position(|x| *x == t).unwrap_or(0);
        self.track_focus = true;
    }

    fn set_volume(&mut self, v: f32) {
        self.set.volume = (v * 100.0).round().clamp(0.0, 100.0) / 100.0;
        self.muted = None;
        self.player.send(Cmd::Volume(self.set.volume));
    }

    fn set_theme(&mut self, name: &str) {
        if let Some(t) = themes().into_iter().find(|t| t.name == name) {
            self.set.theme = t.name.into();
            self.tile = tile(&self.ctx, &t);
            self.th = t;
        }
    }

    fn open_themes(&mut self) {
        let i = themes().iter().position(|t| t.name == self.th.name).unwrap_or(0);
        self.popup = Some(Popup::Theme(i, self.th.name.into()));
    }

    fn update_search(&mut self) {
        let q = fold(&self.query);
        let words: Vec<&str> = q.split_whitespace().collect();
        self.found.clear();
        if words.is_empty() {
            return;
        }
        let hit = |k: &str| words.iter().all(|w| k.contains(w));
        let albums: Vec<Found> = self.lib.albums.iter().enumerate().filter(|(_, a)| hit(&a.key) && !self.listed(&a.tracks).is_empty()).map(|(i, _)| Found::Album(i)).collect();
        let tracks: Vec<Found> = self.lib.tracks.iter().enumerate().filter(|(i, t)| hit(&t.key) && (self.show_hidden || !self.hidden(*i))).map(|(i, _)| Found::Track(i)).collect();
        self.found = albums.into_iter().chain(tracks).collect();
    }

    // ------------------------------------------------------------------ Aktionen

    fn menu_action(&mut self, i: usize) {
        match MENU[i].1 {
            ' ' => {
                if self.st.current().is_some() {
                    if !self.st.playing {
                        self.player.send(Cmd::Toggle);
                    }
                    self.go(Screen::Now);
                } else {
                    self.say("Noch nichts gehört – such dir rechts ein Projekt aus");
                }
            }
            'z' => {
                let all: Vec<usize> = (0..self.lib.tracks.len()).filter(|t| !self.hidden(*t)).collect();
                if !all.is_empty() {
                    self.set.shuffle = true;
                    self.player.send(Cmd::Shuffle(true));
                    self.play(&all, None);
                    self.go(Screen::Now);
                }
            }
            c => {
                self.global(K::Ch(c));
            }
        }
    }

    fn activate_album(&mut self) {
        let t = self.track_rows();
        self.play(&t, None);
        self.tracks = List::default();
        self.track_focus = true;
    }

    fn activate_track(&mut self) {
        let rows = self.track_rows();
        if let Some(t) = rows.get(self.tracks.sel) {
            self.play(&rows, Some(*t));
        }
    }

    fn activate_result(&mut self) {
        match self.found.get(self.results.sel).copied() {
            Some(Found::Album(a)) => {
                if let Some(t) = self.listed(&self.lib.albums[a].tracks).first().copied() {
                    self.reveal(t);
                    self.tracks.sel = 0;
                }
            }
            Some(Found::Track(t)) => {
                let list = self.lib.albums[self.lib.tracks[t].album].tracks.clone();
                self.play(&list, Some(t));
                self.reveal(t);
            }
            None => {}
        }
    }

    // ------------------------------------------------------------------ YouTube-Suche

    fn set_scope(&mut self, online: bool) {
        self.online = online;
        self.typing = true;
    }

    fn ask(&mut self) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        if youtube::normalize(&q).is_ok() {
            // ein Link statt eines Suchworts
            self.link = std::mem::take(&mut self.query);
            self.go(Screen::Sources);
            self.add_link();
            return;
        }
        if q == self.asked && !matches!(self.asking, Src::Err(_)) {
            self.typing &= self.videos.is_empty();
            return;
        }
        self.asked = q.clone();
        self.asking = Src::Busy("suche auf YouTube".into());
        self.videos.clear();
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let r = youtube::search(&q);
            let _ = tx.send(Net::Videos(q, r));
            ctx.request_repaint();
        });
    }

    /// Einen Treffer sofort abspielen. Er landet unter "YouTube-Suche", nicht bei den Quellen.
    fn listen(&mut self) {
        let Some(v) = self.videos.get(self.video.sel).cloned() else { return };
        if !self.by_id.contains_key(&v.key()) {
            self.raw.push(v.folder());
            // die letzten 50 reichen
            let n = self.raw.iter().filter(|f| f.source == sources::SEARCH).count();
            if let (true, Some(i)) = (n > 50, self.raw.iter().position(|f| f.source == sources::SEARCH)) {
                self.raw.remove(i);
            }
            self.save_index();
            self.rebuild();
        }
        if let Some(t) = self.by_id.get(&v.key()).copied() {
            self.play(&[t], Some(t));
        }
    }

    /// Ist das Video schon über eine Quelle dabei?
    fn has_video(&self, v: &Video) -> bool {
        self.set.own_sources.contains(&v.url()) || self.raw.iter().any(|f| f.source != sources::SEARCH && f.files.iter().any(|x| x.id == v.key()))
    }

    /// Einen Treffer dauerhaft aufnehmen.
    fn keep_video(&mut self) {
        let Some(v) = self.videos.get(self.video.sel).cloned() else { return };
        if self.has_video(&v) {
            self.say("Ist schon dabei");
            return;
        }
        self.set.own_sources.push(v.url());
        self.sync(&v.url());
        self.say(format!("\"{}\" kommt dazu", library::display(&v.title)));
    }

    /// Auswahl aus- oder wieder einblenden.
    fn toggle_hidden(&mut self) {
        let sel: Vec<usize> = match self.screen {
            Screen::Project if self.track_focus => self.track_rows().get(self.tracks.sel).copied().into_iter().collect(),
            Screen::Project => match self.album_rows().get(self.albums.sel) {
                Some(Some(a)) => self.lib.albums[*a].tracks.clone(),
                _ => Vec::new(),
            },
            Screen::Home if !self.menu_focus => self.cur_project().map(|p| self.lib.projects[p].albums.iter().flat_map(|a| self.lib.albums[*a].tracks.clone()).collect()).unwrap_or_default(),
            Screen::Now => self.cur_track().into_iter().collect(),
            _ => Vec::new(),
        };
        if sel.is_empty() {
            return;
        }
        let ids: Vec<String> = sel.iter().map(|t| self.lib.tracks[*t].id.clone()).collect();
        let what = if ids.len() == 1 { format!("\"{}\"", self.lib.tracks[sel[0]].title) } else { format!("{} Titel", ids.len()) };
        if ids.iter().all(|i| self.set.hidden.contains(i)) {
            for i in &ids {
                self.set.hidden.remove(i);
            }
            self.say(format!("{what} wieder eingeblendet"));
        } else {
            self.set.hidden.extend(ids.iter().cloned());
            self.player.send(Cmd::Remove(ids));
            self.say(format!("{what} ausgeblendet · X zeigt Ausgeblendetes"));
        }
        self.queue_downloads();
        self.update_search();
        if self.screen == Screen::Project && self.album_rows().is_empty() {
            self.go_back();
        }
    }

    // ------------------------------------------------------------------ Tastatur

    /// Tasten, die überall gelten. true = verbraucht.
    fn global(&mut self, k: K) -> bool {
        match k {
            K::Ch(' ') => self.player.send(Cmd::Toggle),
            K::Ch('n') => self.player.send(Cmd::Next),
            K::Ch('p') | K::Ch('b') => self.player.send(Cmd::Prev),
            K::Ch(',') | K::Seek(-1) => self.player.send(Cmd::SeekBy(-10.0)),
            K::Ch('.') | K::Seek(1) => self.player.send(Cmd::SeekBy(10.0)),
            K::Ch('+') | K::Ch('=') => self.set_volume(self.muted.unwrap_or(self.set.volume) + 0.05),
            K::Ch('-') => self.set_volume(self.muted.unwrap_or(self.set.volume) - 0.05),
            K::Ch('m') => match self.muted.take() {
                Some(v) => self.set_volume(v),
                None => {
                    self.muted = Some(self.set.volume);
                    self.player.send(Cmd::Volume(0.0));
                }
            },
            K::Ch('r') if !matches!(self.screen, Screen::Downloads | Screen::Sources) => {
                self.set.repeat = (self.set.repeat + 1) % 3;
                self.player.send(Cmd::Repeat(self.set.repeat));
            }
            K::Ch('z') => {
                self.set.shuffle = !self.set.shuffle;
                self.player.send(Cmd::Shuffle(self.set.shuffle));
                self.queue_at = usize::MAX;
            }
            K::Ch('/') | K::F(3) => {
                self.online = false;
                self.go(Screen::Search);
            }
            K::Ch('y') => {
                self.online = true;
                self.go(Screen::Search);
            }
            K::Ch('t') => self.open_themes(),
            K::Ch('g') => self.go(Screen::Downloads),
            K::Ch('u') => self.go(Screen::Sources),
            K::Ch('v') => if self.screen == Screen::Now { self.go_back() } else { self.go(Screen::Now) },
            K::Ch('c') => {
                self.set.pixel_cover = !self.set.pixel_cover;
                self.say(if self.set.pixel_cover { "Cover: verpixelt" } else { "Cover: scharf" });
            }
            K::Ch('l') => {
                self.lsd = !self.lsd;
                self.say(if self.lsd { "LSD im Kopf – l macht's wieder normal" } else { "wieder nüchtern" });
            }
            K::Ch('h') | K::Ch('?') | K::F(1) => self.popup = Some(Popup::Help),
            K::Ch('i') => {
                self.say("Suche nach Updates …");
                self.look_for_update(true);
            }
            K::Ch('x') => self.toggle_hidden(),
            K::Ch('X') => {
                self.show_hidden = !self.show_hidden;
                self.update_search();
                let n = self.set.hidden.len();
                self.say(if self.show_hidden { format!("Ausgeblendete Titel werden gezeigt ({n}) · x blendet sie wieder ein") } else { "Ausgeblendete Titel sind versteckt".into() });
            }
            K::Ch('o') => {
                let dir = match (self.screen, self.track_rows().first()) {
                    (Screen::Project, Some(t)) => music_dir().join(self.lib.tracks[*t].path.parent().unwrap_or(Path::new(""))),
                    _ => music_dir(),
                };
                let dir = if dir.exists() { dir } else { music_dir() };
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("explorer").arg(dir).spawn();
            }
            K::Ch('q') => self.quit(),
            K::Zoom(d) => {
                self.set.font_size = if d == 0 { 15.0 } else { (self.set.font_size + d as f32).clamp(9.0, 30.0) };
            }
            _ => return false,
        }
        true
    }

    fn quit(&mut self) {
        self.closing = true;
    }

    fn key(&mut self, k: K) {
        // Großbuchstaben (Feststelltaste) wie kleine, nur X ist etwas Eigenes
        let k = match k {
            K::Ch(c) if !self.typing && c != 'X' => K::Ch(c.to_lowercase().next().unwrap_or(c)),
            k => k,
        };
        match &mut self.popup {
            Some(Popup::Update(rel, up)) => {
                let (version, up) = (rel.version.clone(), up.clone());
                if matches!(k, K::Enter | K::Ch('e')) {
                    self.do_update();
                } else if up != Up::Loading && matches!(k, K::Esc | K::Ch('q')) {
                    self.popup = None;
                } else if up == Up::Ask && k == K::Ch('u') {
                    self.popup = None;
                    self.set.skip_version = version;
                    self.say("Diese Version wird nicht mehr angeboten · I sucht trotzdem");
                }
                return;
            }
            Some(Popup::Help) => {
                if matches!(k, K::Esc | K::Enter | K::Ch('q' | 'h' | '?' | ' ') | K::F(1)) {
                    self.popup = None;
                }
                return;
            }
            Some(Popup::Theme(i, orig)) => {
                let mut l = List { sel: *i, top: 0 };
                let names: Vec<&str> = themes().iter().map(|t| t.name).collect();
                if l.key(k, names.len()) {
                    *i = l.sel;
                    self.set_theme(names[l.sel]); // Vorschau
                } else if matches!(k, K::Esc | K::Ch('a' | 'q') | K::Left) {
                    let o = orig.clone();
                    self.popup = None;
                    self.set_theme(&o);
                } else if matches!(k, K::Enter | K::Ch('e' | 'd' | 't' | ' ') | K::Right) {
                    self.popup = None;
                }
                return;
            }
            None => {}
        }
        if self.typing && self.screen == Screen::Sources {
            match k {
                K::Ch(c) => self.link.push(c),
                K::Bs => {
                    self.link.pop();
                }
                K::Esc if !self.link.is_empty() => self.link.clear(),
                K::Enter if !self.link.trim().is_empty() => self.add_link(),
                K::Esc | K::Enter | K::Tab | K::Down => self.typing = false,
                K::Seek(_) | K::Zoom(_) | K::F(_) => {
                    self.global(k);
                }
                _ => {}
            }
            return;
        }
        if self.typing {
            match k {
                K::Ch(c) => {
                    self.query.push(c);
                    self.results = List::default();
                    self.update_search();
                }
                K::Bs => {
                    self.query.pop();
                    self.results = List::default();
                    self.update_search();
                }
                K::Esc => {
                    if self.query.is_empty() {
                        self.go_back();
                    } else {
                        self.query.clear();
                        self.update_search();
                    }
                }
                K::Tab => self.set_scope(!self.online),
                K::Enter if self.online => self.ask(),
                K::Down if self.online => self.typing = self.videos.is_empty(),
                K::Enter | K::Down if !self.found.is_empty() => self.typing = false,
                K::Seek(_) | K::Zoom(_) | K::F(_) => {
                    self.global(k);
                }
                _ => {}
            }
            return;
        }
        let select = matches!(k, K::Enter | K::Ch('e'));
        let left = matches!(k, K::Left | K::Ch('a'));
        let right = matches!(k, K::Right | K::Ch('d'));
        let back = matches!(k, K::Esc | K::Bs);
        match self.screen {
            Screen::Home => {
                if matches!(k, K::Tab) || (left && !self.menu_focus) || (right && self.menu_focus) {
                    self.menu_focus = !self.menu_focus;
                } else if self.menu_focus {
                    if select {
                        self.menu_action(self.menu.sel);
                    } else if !self.menu.key(k, MENU.len()) {
                        self.global(k);
                    }
                } else if select || right {
                    if self.cur_project().is_some() {
                        self.open_project(self.projects.sel);
                    }
                } else if !self.projects.key(k, self.vis_projects().len()) {
                    self.global(k);
                }
            }
            Screen::Project => {
                if matches!(k, K::Tab) {
                    self.track_focus = !self.track_focus;
                } else if self.track_focus {
                    if left || back {
                        self.track_focus = false;
                    } else if select {
                        self.activate_track();
                    } else if !self.tracks.key(k, self.track_rows().len()) {
                        self.global(k);
                    }
                } else if left || back {
                    self.go_back();
                } else if right {
                    self.track_focus = true;
                } else if select {
                    self.activate_album();
                } else if self.albums.key(k, self.album_rows().len()) {
                    self.tracks = List::default();
                } else {
                    self.global(k);
                }
            }
            Screen::Now => {
                if back || left {
                    self.go_back();
                } else if select {
                    self.player.send(Cmd::JumpTo(self.queue.sel));
                } else if right {
                    if let Some(t) = self.cur_track() {
                        self.reveal(t);
                    }
                } else if !self.queue.key(k, self.st.order.len()) {
                    self.global(k);
                }
            }
            Screen::Search => {
                if back || left {
                    self.go_back();
                } else if matches!(k, K::Tab) {
                    self.set_scope(!self.online);
                } else if self.online && k != K::Ch('/') && !(self.video.sel == 0 && matches!(k, K::Up | K::Ch('w' | 'k'))) {
                    if select {
                        self.listen();
                    } else if right {
                        self.keep_video();
                    } else if !self.video.key(k, self.videos.len()) {
                        self.global(k);
                    }
                } else if self.online || k == K::Ch('/') || (self.results.sel == 0 && matches!(k, K::Up | K::Ch('w' | 'k'))) {
                    self.typing = true;
                } else if select || right {
                    self.activate_result();
                } else if !self.results.key(k, self.found.len()) {
                    self.global(k);
                }
            }
            Screen::Sources => {
                let n = self.all_sources().len();
                if back || left {
                    self.go_back();
                } else if matches!(k, K::Tab | K::Ch('i')) || (self.sources.sel == 0 && matches!(k, K::Up | K::Ch('w' | 'k'))) {
                    self.typing = true;
                } else if select {
                    self.toggle_source();
                } else if matches!(k, K::Ch('x')) {
                    self.remove_source();
                } else if matches!(k, K::Ch('r')) {
                    self.sync_all();
                    self.say("Alle Quellen werden neu gelesen");
                } else if !self.sources.key(k, n) {
                    self.global(k);
                }
            }
            Screen::Downloads => match k {
                _ if back || left => self.go_back(),
                K::Enter | K::Ch('e') => {
                    let p = !self.dl.paused();
                    self.dl.set_paused(p);
                    self.set.auto_download = !p;
                }
                K::Ch('r') => {
                    self.queue_downloads();
                    self.say("Fehlgeschlagene Downloads werden wiederholt");
                }
                _ => {
                    self.global(k);
                }
            },
        }
    }

    // ------------------------------------------------------------------ Maus

    fn click_at(&mut self, hit: Hit, double: bool) {
        if self.popup.is_some() && !matches!(hit, Hit::Theme(_) | Hit::Popup | Hit::ClosePopup | Hit::Press(_)) {
            return;
        }
        match hit {
            Hit::Menu(i) => {
                self.menu_focus = true;
                self.menu.sel = i;
                self.menu_action(i);
            }
            Hit::Project(i) => {
                self.menu_focus = false;
                self.projects.sel = i;
                if double {
                    self.open_project(i);
                }
            }
            Hit::Album(i) => {
                self.track_focus = false;
                if self.albums.sel != i {
                    self.albums.sel = i;
                    self.tracks = List::default();
                }
                if double {
                    self.activate_album();
                }
            }
            Hit::Track(i) => {
                self.track_focus = true;
                self.tracks.sel = i;
                if double {
                    self.activate_track();
                }
            }
            Hit::Result(i) => {
                self.typing = false;
                self.results.sel = i;
                if double {
                    self.activate_result();
                }
            }
            Hit::Scope(online) => self.set_scope(online),
            Hit::Video(i) => {
                self.typing = false;
                self.video.sel = i;
                if double {
                    self.listen();
                }
            }
            // beim Doppelklick nicht zweimal
            Hit::Add(i) if !double => {
                self.typing = false;
                self.video.sel = i;
                self.keep_video();
            }
            Hit::Add(_) => {}
            Hit::Queue(i) => {
                self.queue.sel = i;
                if double {
                    self.player.send(Cmd::JumpTo(i));
                }
            }
            Hit::Source(i) => {
                self.typing = false;
                self.sources.sel = i;
                if double {
                    self.toggle_source();
                }
            }
            Hit::Link => self.typing = true,
            Hit::Theme(i) => {
                if let (Some(t), Some(Popup::Theme(sel, _))) = (themes().get(i), &mut self.popup) {
                    *sel = i;
                    self.set_theme(t.name);
                }
                if double {
                    self.popup = None;
                }
            }
            Hit::ClosePopup => self.key(K::Esc),
            Hit::Press(k) if !double => self.key(k),
            Hit::Press(_) => {}
            Hit::Popup | Hit::Seek | Hit::Vol => {}
            Hit::Toggle => self.player.send(Cmd::Toggle),
            Hit::Next => self.player.send(Cmd::Next),
            Hit::Prev => self.player.send(Cmd::Prev),
            Hit::Shuffle => {
                self.global(K::Ch('z'));
            }
            Hit::Repeat => {
                self.set.repeat = (self.set.repeat + 1) % 3;
                self.player.send(Cmd::Repeat(self.set.repeat));
            }
            Hit::Back => self.go_back(),
            Hit::Now => self.go(Screen::Now),
            Hit::Cover => {
                self.global(K::Ch('c'));
            }
        }
    }

    fn hit(&self, c: (usize, usize)) -> Option<(Area, Hit)> {
        self.hits.iter().rev().find(|(a, _)| a.contains(c.0, c.1)).copied()
    }

    fn mouse(&mut self, ctx: &egui::Context, resp: &egui::Response, o: Pos2, cw: f32, ch: f32) {
        let cell = |p: Pos2| (((p.x - o.x) / cw).max(0.0) as usize, ((p.y - o.y) / ch).max(0.0) as usize);
        let pos = ctx.input(|i| i.pointer.latest_pos());
        if pos != self.last_mouse {
            self.last_mouse = pos;
            self.hover = pos.map(cell);
        }
        let hit = self.hover.and_then(|c| self.hit(c));
        if matches!(hit, Some((_, h)) if h != Hit::Popup) {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let (pressed, down) = ctx.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));
        if pressed && self.popup.is_none() {
            self.drag = hit.map(|h| h.1).filter(|h| matches!(h, Hit::Seek | Hit::Vol));
        }
        if let (Some(d @ (Hit::Seek | Hit::Vol)), Some(p)) = (self.drag, pos) {
            if let Some((a, _)) = self.hits.iter().find(|(_, h)| *h == d) {
                let f = ((p.x - o.x - a.x as f32 * cw) / (a.w as f32 * cw)).clamp(0.0, 1.0);
                if d == Hit::Vol {
                    self.set_volume(f);
                } else {
                    self.seek_preview = Some(f);
                }
            }
            if !down {
                if let Some(f) = self.seek_preview.take() {
                    self.player.send(Cmd::SeekTo(f as f64 * self.st.dur));
                }
                self.drag = None;
            }
        }
        if resp.clicked() || resp.double_clicked() {
            if let Some((_, h)) = resp.interact_pointer_pos().and_then(|p| self.hit(cell(p))) {
                self.click_at(h, resp.double_clicked());
            }
        }
        if let Some((x, y)) = self.click.take() {
            if let Some((_, h)) = self.hit((x, y)) {
                self.click_at(h, false);
                self.click_at(h, true);
            }
        }
        // Mausrad: eine Zeile pro Raste
        let lines: f32 = ctx.input(|i| {
            i.events.iter().map(|e| match e {
                Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, .. } => delta.y,
                Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => delta.y / 20.0,
                _ => 0.0,
            })
            .sum()
        });
        if lines != 0.0 && self.popup.is_none() {
            if matches!(hit, Some((_, Hit::Vol))) {
                self.set_volume(self.set.volume + lines * 0.05);
                return;
            }
            let x = self.hover.map(|h| h.0).unwrap_or(0);
            let n_tracks = self.track_rows().len();
            let n_albums = self.album_rows().len();
            let n_proj = self.vis_projects().len();
            let n_src = self.all_sources().len();
            let over_tracks = self.hits.iter().filter(|(_, h)| matches!(h, Hit::Track(_))).any(|(a, _)| x >= a.x && x < a.x + a.w);
            let (list, n) = match self.screen {
                Screen::Home => (&mut self.projects, n_proj),
                Screen::Project if over_tracks => (&mut self.tracks, n_tracks),
                Screen::Project => (&mut self.albums, n_albums),
                Screen::Now => (&mut self.queue, self.st.order.len()),
                Screen::Search if self.online => (&mut self.video, self.videos.len()),
                Screen::Search => (&mut self.results, self.found.len()),
                Screen::Sources => (&mut self.sources, n_src),
                Screen::Downloads => return,
            };
            let step = lines.abs().ceil() as usize;
            list.sel = if lines > 0.0 { list.sel.saturating_sub(step) } else { (list.sel + step).min(n.saturating_sub(1)) };
        }
    }

    // ------------------------------------------------------------------ Ereignisse

    fn read_input(&mut self, ctx: &egui::Context) -> Vec<K> {
        let mut out = std::mem::take(&mut self.injected);
        // Strg+V bei den Quellen landet gleich im Eingabefeld
        if self.screen == Screen::Sources && self.popup.is_none() && ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::Paste(_)))) {
            self.typing = true;
        }
        let shots: Vec<(Arc<egui::ColorImage>, String)> = ctx.input(|i| {
            for e in &i.events {
                match e {
                    Event::Text(t) => out.extend(t.chars().map(K::Ch)),
                    Event::Paste(t) if self.typing => out.extend(t.chars().filter(|c| !c.is_control()).map(K::Ch)),
                    Event::Key { key, pressed: true, modifiers, .. } => out.extend(key_token(*key, *modifiers)),
                    _ => {}
                }
            }
            i.events
                .iter()
                .filter_map(|e| match e {
                    Event::Screenshot { image, user_data, .. } => user_data.data.as_ref().and_then(|d| d.downcast_ref::<String>()).map(|s| (image.clone(), s.clone())),
                    _ => None,
                })
                .collect()
        });
        for (img, path) in shots {
            let raw: Vec<u8> = img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
            let _ = image::save_buffer(&path, &raw, img.size[0] as u32, img.size[1] as u32, image::ExtendedColorType::Rgb8);
        }
        out
    }

    fn run_script(&mut self, ctx: &egui::Context) {
        let Some(step) = self.script.as_mut().and_then(|s| s.next()) else { return };
        match step {
            Step::Wait(_) => {}
            Step::Type(s) => self.injected.extend(s.chars().map(K::Ch)),
            Step::Key(s) => {
                if let Some(k) = Key::from_name(&s).and_then(|k| key_token(k, Modifiers::NONE)) {
                    self.injected.push(k);
                }
            }
            Step::Click(x, y) => self.click = Some((x, y)),
            Step::Shot(p) => ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::new(p))),
            Step::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    fn remember(&mut self) {
        if let Some(c) = self.st.current() {
            self.set.last_track = c.id.clone();
            self.set.last_pos = self.st.pos;
        }
    }
}

fn key_token(key: Key, m: Modifiers) -> Option<K> {
    let ctrl = m.ctrl || m.command;
    if ctrl {
        match key {
            Key::Plus | Key::Equals => return Some(K::Zoom(1)),
            Key::Minus => return Some(K::Zoom(-1)),
            Key::Num0 => return Some(K::Zoom(0)),
            Key::F => return Some(K::F(3)),
            _ => {}
        }
    }
    if ctrl || m.shift {
        match key {
            Key::ArrowLeft => return Some(K::Seek(-1)),
            Key::ArrowRight => return Some(K::Seek(1)),
            _ => {}
        }
    }
    Some(match key {
        Key::Escape => K::Esc,
        Key::Enter => K::Enter,
        Key::Backspace => K::Bs,
        Key::Tab => K::Tab,
        Key::ArrowLeft => K::Left,
        Key::ArrowRight => K::Right,
        Key::ArrowUp => K::Up,
        Key::ArrowDown => K::Down,
        Key::Home => K::Home,
        Key::End => K::End,
        Key::PageUp => K::PgUp,
        Key::PageDown => K::PgDn,
        Key::F1 => K::F(1),
        Key::F3 => K::F(3),
        Key::F11 => K::F(11),
        _ => return None,
    })
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let dt = ctx.input(|i| i.stable_dt).min(0.2);
        self.now = ctx.input(|i| i.time);
        self.poll_net();
        self.covers.poll(ctx);
        self.st = self.player.state();
        if self.st.error != self.last_err {
            self.last_err = self.st.error.clone();
            if let Some(e) = self.last_err.clone() {
                self.complain(e);
            }
        }
        if self.msg.as_ref().map(|m| m.2.elapsed() > Duration::from_secs(5)).unwrap_or(false) {
            self.msg = None;
        }
        self.run_script(ctx);
        for k in self.read_input(ctx) {
            if k == K::F(11) {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!full));
                continue;
            }
            self.key(k);
        }
        if self.closing {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.st = self.player.state();

        // Titelleiste passend zum Theme
        let light = self.th.light();
        if self.theme_sent != Some(light) {
            self.theme_sent = Some(light);
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(if light { egui::SystemTheme::Light } else { egui::SystemTheme::Dark }));
        }

        // Raster
        let size = self.set.font_size;
        let font = FontId::new(size, crate::fonts::tui());
        let cw = ctx.fonts(|f| f.glyph_width(&font, 'M')).max(4.0);
        let ch = (size * crate::fonts::CELL_H).round();
        if self.fit_size != size {
            self.fit_size = size;
            self.fit.clear();
        }
        let screen = ctx.screen_rect();
        let cols = ((screen.width() - 4.0) / cw).floor().max(40.0) as usize;
        let rows = ((screen.height() - 4.0) / ch).floor().max(14.0) as usize;
        let o = Pos2::new(((screen.width() - cols as f32 * cw) / 2.0).floor(), ((screen.height() - rows as f32 * ch) / 2.0).floor());

        self.viz.update(&self.player.tap, 96, self.st.playing && !self.st.loading, dt);
        let mut g = Grid::new(cols, rows, self.th.fg, self.th.bg);
        self.hits.clear();
        self.draw(ctx, &mut g, ch / cw);

        let base = self.th.bg;
        let resp = egui::CentralPanel::default().frame(egui::Frame::NONE.fill(base)).show(ctx, |ui| {
            let mut paint = Paint { origin: o, cw, ch, font, base, tile: self.th.party.then(|| self.tile.id()), lsd: self.lsd.then_some(self.now), arts: &self.arts, fit: &mut self.fit };
            g.paint(ui.painter(), &mut paint);
            ui.interact(screen, Id::new("raster"), Sense::click())
        });
        self.mouse(ctx, &resp.inner, o, cw, ch);

        // Einstellungen speichern, sobald sich etwas geändert hat (Position nur beim Beenden)
        let key = serde_json::to_string(&Settings { last_pos: 0.0, last_track: String::new(), window: None, ..self.set.clone() }).unwrap_or_default();
        if key != self.saved {
            if !self.saved.is_empty() {
                self.remember();
                self.set.save();
            }
            self.saved = key;
        }
        let (full, max, min) = ctx.input(|i| (i.viewport().fullscreen.unwrap_or(false), i.viewport().maximized.unwrap_or(false), i.viewport().minimized.unwrap_or(false)));
        if !full && !max && !min {
            self.set.window = Some((screen.width(), screen.height()));
        }

        // nur so oft neu zeichnen wie nötig
        let moving = self.st.playing || self.lsd || self.drag.is_some();
        let ms = if min {
            500
        } else if moving {
            33
        } else if self.th.party {
            60
        } else if self.st.loading || (self.busy().is_some() || matches!(self.asking, Src::Busy(_))) || self.script.is_some() {
            80
        } else {
            400
        };
        ctx.request_repaint_after(Duration::from_millis(ms));
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.st = self.player.state();
        self.remember();
        self.set.save();
    }
}

/// Größe eines Bereichs aus Zellen, damit ein quadratisches Bild hineinpasst.
fn square_cols(rows: usize, ratio: f32) -> usize {
    (rows as f32 * ratio).round() as usize
}
