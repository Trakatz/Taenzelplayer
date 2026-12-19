//! Alles, was man sieht.

use super::*;
use crate::download::St;
use crate::art::Art;
use crate::grid::{Big, Figure, Img, MOON, NEXT, PAUSE, PLAY, PREV, SUN};
use crate::theme::mix;

const LOGO: [&str; 5] = [
    "████████  █    █  ██   ██  ██████  ██████  ██    ",
    "   ██      ████   ███  ██     ██   ██      ██    ",
    "   ██     ██  ██  ██ █ ██    ██    ████    ██    ",
    "   ██     ██████  ██  ███   ██     ██      ██    ",
    "   ██     ██  ██  ██   ██  ██████  ██████  ██████",
];

const PATTERN: [char; 6] = ['▞', '▞', '▓', '▒', '░', ' '];
/// Band mit Mond und Sonne; die zwei brauchen links und rechts Platz.
const SKY: [char; 20] = ['▞', '▞', '▓', '▒', '░', ' ', ' ', MOON, ' ', ' ', '░', '▒', '▓', '▞', '▞', ' ', ' ', SUN, ' ', ' '];

fn time(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

impl App {
    pub(super) fn draw(&mut self, ctx: &egui::Context, g: &mut Grid, ratio: f32) {
        self.draw_top(g);
        let top = if self.th.party { 2 } else { 1 };
        let body = Area::new(0, top, g.cols, g.rows.saturating_sub(top + 4));
        match self.screen {
            Screen::Home => self.draw_home(ctx, g, body, ratio),
            Screen::Project => self.draw_project(ctx, g, body, ratio),
            Screen::Now => self.draw_now(ctx, g, body, ratio),
            Screen::Search => self.draw_search(g, body),
            Screen::Downloads => self.draw_downloads(g, body),
            Screen::Sources => self.draw_sources(g, body),
        }
        self.draw_bar(g);
        // Zeile unter der Maus hervorheben
        if let Some((a, h)) = self.hover.and_then(|c| self.hit(c)) {
            let ok = !matches!(h, Hit::Popup | Hit::Cover | Hit::Seek | Hit::Vol) && (self.popup.is_none() || matches!(h, Hit::Theme(_) | Hit::Press(_)));
            if ok {
                for y in a.y..(a.y + a.h).min(g.rows) {
                    for x in a.x..(a.x + a.w).min(g.cols) {
                        let c = &mut g.cells[y * g.cols + x];
                        if c.bg == self.th.bg || c.bg == self.th.panel {
                            c.bg = self.th.hover;
                        }
                    }
                }
            }
        }
        match &self.popup {
            Some(Popup::Theme(i, _)) => self.draw_themes(g, *i),
            Some(Popup::Help) => self.draw_help(g),
            Some(Popup::Update(r, up)) => self.draw_update(g, r.clone(), up.clone()),
            None => {}
        }
    }

    // ------------------------------------------------------------------ Bausteine

    /// Laufendes ▞▞▓▒░-Band (Tänzelcore-Themes), sonst eine dünne Linie.
    fn band(&self, g: &mut Grid, y: usize) {
        for x in 0..g.cols {
            if self.th.party {
                let band: &[char] = if self.th.sky { &SKY } else { &PATTERN };
                let c = band[(x as f64 + self.now * 4.0) as usize % band.len()];
                let col = if matches!(c, MOON | SUN) { self.th.accent2 } else { mix(self.th.accent, self.th.bg, 0.25) };
                g.set(x, y, c, col, None);
            } else {
                g.set(x, y, '─', self.th.border, None);
            }
        }
    }

    fn panel(&self, g: &mut Grid, a: Area, title: &str, focus: bool) {
        let th = &self.th;
        let (b, t) = if focus { (th.accent, if th.party { th.accent2 } else { th.accent }) } else { (th.border, th.dim) };
        let b = if th.party && !focus { mix(b, th.bg, 0.55) } else { b };
        g.frame(a, title, b, t, th.bg, th.party);
    }

    /// Markierte Zeile mit Balken links.
    fn row_bg(&self, g: &mut Grid, a: Area, focus: bool) {
        g.fill(a, if focus { self.th.sel } else { self.th.panel });
        for y in a.y..a.y + a.h {
            g.set(a.x, y, '▌', if focus { self.th.accent } else { self.th.dim }, None);
        }
    }

    /// Text mit Farbwelle (Tänzelcore) oder einfarbig.
    fn wavy(&self, g: &mut Grid, x: usize, y: usize, s: &str, plain: Color32, max: usize) -> usize {
        let e = g.put(x, y, s, plain, None, max);
        if self.th.party {
            for (i, xx) in (x..e).enumerate() {
                g.cells[y * g.cols + xx].fg = self.th.wave(self.now / 2.0 - i as f64 * 0.05);
            }
        }
        e
    }

    fn headline(&self, g: &mut Grid, a: Area, text: &str, center: bool) {
        if a.h < 2 {
            let x = if center { a.x + a.w.saturating_sub(text.chars().count()) / 2 } else { a.x };
            g.put(x, a.y, text, self.th.accent, None, a.x + a.w);
            return;
        }
        let colors = if self.th.party { (0..text.chars().count().max(1)).map(|i| self.th.glow(self.now / 5.0 + i as f64 * 0.02)).collect() } else { vec![self.th.accent] };
        g.bigs.push(Big { area: a, text: text.into(), colors, fraktur: self.th.party, center });
    }

    /// Cover eines Albums; bis es geladen ist, ein Muster aus dem Albumnamen.
    fn draw_cover(&mut self, ctx: &egui::Context, g: &mut Grid, a: Area, album: usize) {
        let lib = self.lib.clone();
        let al = &lib.albums[album];
        let pixel = self.set.pixel_cover;
        self.hits.push((a, Hit::Cover));
        // Album ohne eigenes Bild: ein anderes Logo desselben Projekts
        let none = al.cover.as_ref().map(|c| c.embedded && matches!(self.dl.status(&format!("cover:{}", c.id)), St::Error(_))).unwrap_or(true);
        let others = if none { lib.projects[al.project].albums.as_slice() } else { &[] };
        for i in std::iter::once(&album).chain(others) {
            if let Some(c) = lib.albums[*i].cover.as_ref().and_then(|c| self.covers.get(ctx, &music_dir().join(&c.path))) {
                let tex = if pixel { c.pixel.id() } else { c.sharp.id() };
                g.images.push(Img { area: a, tex, aspect: c.aspect, border: self.th.party.then_some(self.th.accent) });
                return;
            }
        }
        let mut h: u32 = al.title.bytes().fold(2166136261, |h, b| (h ^ b as u32).wrapping_mul(16777619)) | 1;
        for y in 0..a.h {
            for x in 0..a.w {
                h ^= h << 13;
                h ^= h >> 17;
                h ^= h << 5;
                let c = PATTERN[(h % 6) as usize];
                g.set(a.x + x, a.y + y, c, mix(self.th.accent, self.th.accent2, y as f32 / a.h as f32).gamma_multiply(0.6), Some(self.th.panel));
            }
        }
        g.put_center(a, a.y + a.h / 2, if none { " kein Logo " } else { " Logo wird geladen " }, self.th.fg);
    }

    fn vis_meta(&self, album: usize) -> String {
        let a = &self.lib.albums[album];
        let mut v = vec![count(self.listed(&a.tracks).len(), "Titel", "Titel")];
        v.extend([a.year.clone(), a.note.trim_matches(|c| c == '(' || c == ')').to_string()].into_iter().filter(|s| !s.is_empty()));
        v.join(" · ")
    }

    /// Kurzzeichen für den Ladezustand.
    fn mark(&self, t: usize) -> (String, Color32) {
        match self.dl.status(&self.lib.tracks[t].id) {
            St::Done => ("✓".into(), self.th.ok),
            St::Loading(a, b) if b > 0 => (format!("{}%", a * 100 / b), self.th.warn),
            St::Loading(..) => ("…".into(), self.th.warn),
            St::Error(_) => ("!".into(), self.th.err),
            _ => ("·".into(), self.th.dim),
        }
    }

    /// Eine Titelzeile: Nummer, Name, Ladezustand.
    fn track_row(&self, g: &mut Grid, a: Area, t: usize, nr: usize, sel: bool, focus: bool, extra: Option<String>) {
        let th = &self.th;
        if sel {
            self.row_bg(g, a, focus);
        }
        let tr = &self.lib.tracks[t];
        let current = self.cur_track() == Some(t);
        let hidden = self.hidden(t);
        let x = a.x + 1;
        if current {
            g.set(x + 2, a.y, if self.st.playing { PLAY } else { PAUSE }, th.accent, None);
        } else {
            g.put_right(x + 3, a.y, &format!("{nr}"), th.dim);
        }
        let (m, mc) = self.mark(t);
        let right = a.x + a.w - 1;
        let mx = g.put_right(right, a.y, &m, mc);
        let mut max = mx.min(right.saturating_sub(4));
        if let Some(e) = extra {
            let w = e.chars().count().min(a.w / 3);
            g.put(max.saturating_sub(w), a.y, &e, th.dim, None, max);
            max = max.saturating_sub(w + 1);
        }
        let col = if hidden { th.dim } else if current { th.accent } else { th.fg };
        let title = if hidden { format!("{} (ausgeblendet)", tr.title) } else { tr.title.clone() };
        if current && !hidden {
            self.wavy(g, x + 5, a.y, &title, col, max);
        } else {
            g.put(x + 5, a.y, &title, col, None, max);
        }
    }

    // ------------------------------------------------------------------ oben und unten

    fn draw_top(&mut self, g: &mut Grid) {
        let th = self.th.clone();
        let cols = g.cols;
        g.fill(Area::new(0, 0, cols, 1), th.panel);
        let name = match self.screen {
            Screen::Home => "START",
            Screen::Project => "PROJEKT",
            Screen::Now => "LÄUFT",
            Screen::Search => "SUCHE",
            Screen::Downloads => "DOWNLOADS",
            Screen::Sources => "QUELLEN",
        };
        let x = g.put(0, 0, &format!(" ⛧ TÄNZEL  {name} "), th.bg, Some(th.accent), cols);
        if self.screen != Screen::Home {
            self.hits.push((Area::new(0, 0, x, 1), Hit::Back));
        }
        let path = match (self.screen, self.cur_project()) {
            (Screen::Project, Some(p)) => {
                let p = &self.lib.projects[p].name;
                match self.album_rows().get(self.albums.sel) {
                    Some(Some(a)) => format!("{p} / {}", self.lib.albums[*a].title),
                    _ => p.clone(),
                }
            }
            _ => count(self.all_sources().iter().filter(|s| s.on).count(), "Quelle", "Quellen"),
        };
        // rechts: was im Hintergrund passiert
        let c = self.dl.counts(self.lib.tracks.iter().map(|t| t.id.as_str()));
        let (s, col) = if let Some(s) = self.busy().filter(|s| self.lib.tracks.is_empty() || s.starts_with("richte")) {
            (format!("{s} "), th.warn)
        } else if c.loading > 0 {
            (format!("lädt {}/{} ", c.done, c.total), th.warn)
        } else if let (Some(_), true) = (self.source_error(), self.lib.tracks.is_empty()) {
            ("offline ".to_string(), th.err)
        } else {
            (format!("{}/{} geladen ", c.done, c.total), th.dim)
        };
        let rx = g.put_right(cols, 0, &s, col);
        g.put(x + 1, 0, &path, th.dim, None, rx.saturating_sub(1));
        if th.party {
            self.band(g, 1);
        }
    }

    fn draw_bar(&mut self, g: &mut Grid) {
        let th = self.th.clone();
        let (cols, y) = (g.cols, g.rows - 4);
        self.band(g, y);
        // ---- Titelzeile
        let ty = y + 1;
        g.fill(Area::new(0, ty, cols, 3), th.panel);
        for (x, c, h) in [(2, PREV, Hit::Prev), (6, if self.st.playing { PAUSE } else { PLAY }, Hit::Toggle), (10, NEXT, Hit::Next)] {
            g.set(x, ty, c, if h == Hit::Toggle { th.accent } else { th.fg }, None);
            self.hits.push((Area::new(x - 1, ty, 3, 1), h));
        }
        // rechts: Zufall, Wiederholung, Lautstärke
        let vol = if self.muted.is_some() { 0.0 } else { self.set.volume };
        let mut rx = cols.saturating_sub(1);
        rx = g.put_right(rx, ty, &format!("{:>3}%", (vol * 100.0).round()), th.fg);
        let vw = 10;
        let vx = rx.saturating_sub(vw + 1);
        for i in 0..vw {
            g.set(vx + i, ty, if (i as f32 + 0.5) / (vw as f32) < vol { '▄' } else { '▁' }, if (i as f32 + 0.5) / (vw as f32) < vol { th.accent2 } else { th.dim }, None);
        }
        self.hits.push((Area::new(vx, ty, vw, 1), Hit::Vol));
        let rep = ["Wdh aus", "Wdh alle", "Wdh Titel"][self.set.repeat as usize % 3];
        rx = g.put_right(vx.saturating_sub(2), ty, rep, if self.set.repeat > 0 { th.ok } else { th.dim });
        self.hits.push((Area::new(rx, ty, rep.chars().count(), 1), Hit::Repeat));
        rx = g.put_right(rx.saturating_sub(2), ty, "Zufall", if self.set.shuffle { th.ok } else { th.dim });
        self.hits.push((Area::new(rx, ty, 6, 1), Hit::Shuffle));
        // kleines Spektrum
        if cols > 110 {
            rx = rx.saturating_sub(18);
            for i in 0..16 {
                let v = self.viz.bars.get(i * 6..i * 6 + 6).map(|b| b.iter().cloned().fold(0.0, f32::max)).unwrap_or(0.0);
                let lvl = ((v * 8.0) as u32).min(7);
                if lvl > 0 {
                    g.set(rx + i, ty, char::from_u32(0x2580 + lvl).unwrap_or(' '), self.bar_color(i as f32 / 16.0, v), None);
                }
            }
        }
        let max = rx.saturating_sub(2);
        match self.cur_track() {
            Some(t) => {
                let tr = &self.lib.tracks[t];
                let sub = format!("{} · {}", self.lib.projects[tr.project].name, self.lib.albums[tr.album].title);
                let e = self.wavy(g, 14, ty, &tr.title.clone(), th.accent, max);
                g.put(e + 2, ty, &sub, th.dim, None, max);
                self.hits.push((Area::new(14, ty, max.saturating_sub(14), 1), Hit::Now));
            }
            None => {
                g.put(14, ty, "Nichts ausgewählt", th.dim, None, max);
            }
        }
        // ---- Fortschritt
        let py = y + 2;
        let load = self.st.current().filter(|_| self.st.loading).map(|c| self.dl.status(&c.id));
        let frac = match (&load, self.seek_preview) {
            (Some(St::Loading(a, b)), _) if *b > 0 => *a as f32 / *b as f32,
            (Some(_), _) => 0.0,
            (None, Some(f)) => f,
            (None, None) if self.st.dur > 0.0 => (self.st.pos / self.st.dur) as f32,
            _ => 0.0,
        };
        let pos = if load.is_some() { "lädt".into() } else { time(self.seek_preview.map(|f| f as f64 * self.st.dur).unwrap_or(self.st.pos)) };
        let dur = if load.is_some() { format!("{:.0}%", frac * 100.0) } else { time(self.st.dur) };
        g.put_right(8, py, &pos, th.fg);
        g.put(cols.saturating_sub(8), py, &dur, th.dim, None, cols);
        let (bx, bw) = (10, cols.saturating_sub(20));
        let done = (frac.clamp(0.0, 1.0) * bw as f32) as usize;
        for i in 0..bw {
            let on = i < done;
            let col = if load.is_some() { th.warn } else if th.party { self.th.glow(self.now / 6.0 + i as f64 / bw as f64) } else { th.accent };
            let c = match (on, th.party) {
                (true, true) => PATTERN[..3][(i as f64 + 99.0 - self.now * if self.st.playing { 3.0 } else { 0.0 }).rem_euclid(3.0) as usize],
                (true, false) => '━',
                (false, true) => '░',
                (false, false) => '─',
            };
            g.set(bx + i, py, c, if on { col } else { mix(th.dim, th.panel, 0.4) }, None);
        }
        if load.is_none() && self.st.dur > 0.0 {
            g.set(bx + done.min(bw.saturating_sub(1)), py, '█', th.fg, None);
            self.hits.push((Area::new(bx, py, bw, 1), Hit::Seek));
        }
        // ---- Hinweise
        let hy = y + 3;
        if let Some((m, err, _)) = &self.msg {
            g.put(1, hy, m, if *err { th.err } else { th.fg }, None, cols);
            return;
        }
        let hint = match self.screen {
            Screen::Sources if self.typing => "YouTube-Link mit Strg+V einfügen · Enter hinzufügen · Esc löschen/zurück",
            Screen::Sources => "W/S bewegen · Enter an/aus · Tab neuer Link · X entfernen · R neu lesen · Esc zurück",
            _ if self.typing => if self.online { "tippen · Enter sucht auf YouTube · Tab eigene Bibliothek · Esc löschen/zurück" } else { "tippen zum Suchen · Enter/↓ zu den Treffern · Tab auf YouTube suchen · Esc löschen/zurück" },
            Screen::Home if self.menu_focus => "W/S bewegen · Enter wählen · Tab/D Projekte · Leertaste Pause · H Hilfe",
            Screen::Home => "W/S bewegen · Enter öffnen · Tab/A Menü · / Suche · T Themes · Leertaste Pause · H Hilfe",
            Screen::Project if self.track_focus => "W/S bewegen · Enter abspielen · A/Esc Alben · Leertaste Pause · N/P weiter/zurück · ,/. spulen · H Hilfe",
            Screen::Project => "W/S bewegen · Enter Album abspielen · D Titel · A/Esc zurück · X ausblenden · H Hilfe",
            Screen::Now => "W/S Warteschlange · Enter springen · D zum Album · L LSD · C Cover · Esc zurück · H Hilfe",
            Screen::Search if self.online => "W/S bewegen · Enter anhören · D dauerhaft aufnehmen · / neu suchen · Esc zurück",
            Screen::Search => "W/S bewegen · Enter abspielen/öffnen · Tab YouTube · / neu suchen · Esc zurück",
            Screen::Downloads => "Enter anhalten/fortsetzen · R Fehler wiederholen · O Ordner öffnen · Esc zurück",
        };
        let v = format!("v{} ", env!("CARGO_PKG_VERSION"));
        let vx = g.put_right(cols, hy, &v, th.dim);
        g.put(1, hy, hint, th.dim, None, vx);
    }

    fn bar_color(&self, x: f32, y: f32) -> Color32 {
        if self.th.party { self.th.glow(x as f64 * 0.9 + self.now / 8.0) } else { mix(self.th.accent, self.th.accent2, y) }
    }

    // ------------------------------------------------------------------ Start

    fn draw_home(&mut self, ctx: &egui::Context, g: &mut Grid, b: Area, ratio: f32) {
        let th = self.th.clone();
        let mut y = b.y + 1;
        let lw = LOGO[0].chars().count();
        if b.h >= 24 && b.w > lw + 4 {
            if th.sky && b.w >= 90 {
                // Mond links, Sonne rechts, dazwischen der Name
                let h = if b.h >= 32 { 7 } else { 5 };
                let mid = b.x + b.w / 2;
                let wide = |a: Art| square_cols(h, ratio * self.arts.aspect(a));
                let (wm, ws) = (wide(Art::Moon), wide(Art::Sun));
                self.headline(g, Area::new(mid - 25, y + (h - 5) / 2, 50, 5), "Tänzelplayer", true);
                g.figures.push(Figure { area: Area::new(mid - 27 - wm, y, wm, h), art: Art::Moon, ink: th.glow(self.now / 9.0) });
                g.figures.push(Figure { area: Area::new(mid + 27, y, ws, h), art: Art::Sun, ink: th.glow(self.now / 9.0 + 0.3) });
                y += h - 5;
            } else if th.party {
                self.headline(g, Area::new(b.x + 2, y, b.w - 4, 5), "☽ ⛧  Tänzelplayer  ⛧ ☾", true);
            } else {
                for (i, l) in LOGO.iter().enumerate() {
                    g.put((b.w - lw) / 2, y + i, l, mix(th.accent, th.accent2, i as f32 / 4.0), None, b.w);
                }
            }
            y += 5 + usize::from(!th.party);
        }
        let sub = "Tänzelcore · Kellersynth · Techno · Extratöne";
        self.wavy(g, b.w.saturating_sub(sub.chars().count()) / 2, y, sub, th.dim, b.w);
        y += 2;

        let mw = 34.min(b.w / 3);
        let pw = b.w.saturating_sub(mw + 7).min(90);
        let x = b.w.saturating_sub(mw + 3 + pw) / 2;
        let ph = (b.y + b.h).saturating_sub(y + 1);
        let focus = self.menu_focus;
        // ---- Menü
        g.put(x + 1, y, "Menü", if focus { th.accent } else { th.dim }, None, x + mw);
        for (i, (label, key)) in MENU.iter().enumerate() {
            let yy = y + 1 + i;
            let a = Area::new(x, yy, mw, 1);
            if focus && i == self.menu.sel {
                self.row_bg(g, a, true);
            }
            g.put(x + 2, yy, label, th.fg, None, x + mw - 3);
            g.put_right(x + mw - 1, yy, &if *key == ' ' { "␣".to_string() } else { key.to_string() }, th.accent2);
            self.hits.push((a, Hit::Menu(i)));
        }
        // ---- Logo des ausgewählten Projekts
        let cy = y + MENU.len() + 2;
        let room = (b.y + b.h).saturating_sub(cy + 1);
        if let Some(a) = self.cur_project().and_then(|p| self.vis_albums(p).first().copied()) {
            let ch = room.min((mw as f32 / ratio) as usize);
            if ch >= 5 {
                self.draw_cover(ctx, g, Area::new(x, cy, square_cols(ch, ratio).min(mw), ch), a);
            }
        }
        // ---- Projekte
        let list = self.vis_projects();
        let a = Area::new(x + mw + 3, y, pw, ph);
        self.panel(g, a, &format!("Projekte ({})", list.len()), !focus);
        let (ix, iw) = (a.x + 2, a.w.saturating_sub(4));
        if list.is_empty() {
            let (s, col) = match (self.busy(), self.source_error()) {
                (Some(s), _) => (format!("Einen Moment … {s}"), th.fg),
                (None, Some(e)) => (format!("Nichts erreichbar: {e}"), th.err),
                _ if self.all_sources().iter().all(|s| !s.on) => ("Alle Quellen sind aus · U öffnet die Quellen".into(), th.dim),
                _ => ("Alles ausgeblendet · X zeigt Ausgeblendetes".into(), th.dim),
            };
            g.put(ix, y + 2, &s, col, None, ix + iw);
            return;
        }
        let rooms = ph.saturating_sub(2) / 2;
        self.projects.fit(list.len(), rooms);
        for (j, p) in list.iter().enumerate().skip(self.projects.top).take(rooms) {
            let yy = y + 1 + (j - self.projects.top) * 2;
            let r = Area::new(ix, yy, iw, 2);
            if j == self.projects.sel {
                self.row_bg(g, r, !focus);
            }
            let albums = self.vis_albums(*p);
            let tracks: Vec<usize> = albums.iter().flat_map(|a| self.listed(&self.lib.albums[*a].tracks)).collect();
            let c = self.dl.counts(tracks.iter().map(|t| self.lib.tracks[*t].id.as_str()));
            let (s, col) = if c.done == c.total { ("✓".into(), th.ok) } else { (format!("{}/{}", c.done, c.total), th.dim) };
            let rx = g.put_right(ix + iw - 1, yy, &s, col);
            let name = &self.lib.projects[*p].name;
            let here = self.cur_track().map(|t| self.lib.tracks[t].project) == Some(*p);
            if here {
                let e = self.wavy(g, ix + 2, yy, name, th.accent, rx - 3);
                g.set(e + 1, yy, if self.st.playing { PLAY } else { PAUSE }, th.accent, None);
            } else {
                g.put(ix + 2, yy, name, th.fg, None, rx - 1);
            }
            g.put(ix + 2, yy + 1, &format!("{} · {}", count(albums.len(), "Album", "Alben"), count(tracks.len(), "Titel", "Titel")), th.dim, None, ix + iw);
            self.hits.push((r, Hit::Project(j)));
        }
        self.scrollbar(g, a, self.projects.top, rooms, list.len());
    }

    fn scrollbar(&self, g: &mut Grid, a: Area, top: usize, room: usize, n: usize) {
        if n <= room || a.h < 4 {
            return;
        }
        let h = a.h - 2;
        let k = (h * room / n).max(1);
        let y = (h - k) * top / (n - room);
        for i in 0..k {
            g.set(a.x + a.w - 1, a.y + 1 + y + i, '█', self.th.accent2, None);
        }
    }

    // ------------------------------------------------------------------ Projekt

    fn draw_project(&mut self, ctx: &egui::Context, g: &mut Grid, b: Area, ratio: f32) {
        let th = self.th.clone();
        let Some(p) = self.cur_project() else { return };
        let lib = self.lib.clone();
        let hh = if b.h >= 22 { 3 } else { 1 };
        self.headline(g, Area::new(2, b.y, b.w - 4, hh), &lib.projects[p].name, false);
        let y = b.y + hh;
        let h = b.h - hh;
        // ---- Alben
        let rows = self.album_rows();
        let aw = (b.w * 36 / 100).clamp(24, 52);
        let a = Area::new(1, y, aw, h);
        self.panel(g, a, &count(lib.projects[p].albums.len(), "Album", "Alben"), !self.track_focus);
        let room = h.saturating_sub(2) / 2;
        self.albums.fit(rows.len(), room);
        for (j, r) in rows.iter().enumerate().skip(self.albums.top).take(room) {
            let yy = y + 1 + (j - self.albums.top) * 2;
            let ar = Area::new(a.x + 2, yy, aw - 4, 2);
            if j == self.albums.sel {
                self.row_bg(g, ar, !self.track_focus);
            }
            let max = ar.x + ar.w - 1;
            match r {
                None => {
                    g.put(ar.x + 2, yy, "Alle Titel", th.accent2, None, max);
                    let n: usize = self.vis_albums(p).iter().map(|a| self.listed(&lib.albums[*a].tracks).len()).sum();
                    g.put(ar.x + 2, yy + 1, &format!("{n} Titel am Stück"), th.dim, None, max);
                }
                Some(al) => {
                    if self.cur_track().map(|t| lib.tracks[t].album) == Some(*al) {
                        self.wavy(g, ar.x + 2, yy, &lib.albums[*al].title, th.accent, max);
                    } else {
                        g.put(ar.x + 2, yy, &lib.albums[*al].title, th.fg, None, max);
                    }
                    g.put(ar.x + 2, yy + 1, &self.vis_meta(*al), th.dim, None, max);
                }
            }
            self.hits.push((ar, Hit::Album(j)));
        }
        self.scrollbar(g, a, self.albums.top, room, rows.len());
        // ---- rechts: Cover + Titel
        let rx = a.x + aw + 1;
        let rw = b.w.saturating_sub(rx + 1);
        let tracks = self.track_rows();
        let mut ty = y;
        let album = rows.get(self.albums.sel).copied().flatten();
        if let (Some(al), true) = (album, h >= 20) {
            let ch = (h * 2 / 5).clamp(8, 16);
            let cw = square_cols(ch, ratio).min(rw / 2);
            self.draw_cover(ctx, g, Area::new(rx, y, cw, ch), al);
            let (ix, max) = (rx + cw + 2, rx + rw);
            let info = &lib.albums[al];
            // langer Titel: auf mehrere Zeilen umbrechen
            let mut yy = y + 1;
            for l in wrap(&info.title, max.saturating_sub(ix), 4) {
                self.wavy(g, ix, yy, &l, th.accent, max);
                yy += 1;
            }
            yy += 1;
            for s in [info.year.clone(), info.note.trim_matches(|c| c == '(' || c == ')').to_string(), count(tracks.len(), "Titel", "Titel")] {
                if !s.is_empty() && yy < y + ch {
                    g.put(ix, yy, &s, th.dim, None, max);
                    yy += 1;
                }
            }
            let c = self.dl.counts(tracks.iter().map(|t| lib.tracks[*t].id.as_str()));
            if yy < y + ch {
                let (s, col) = if c.done == c.total { ("✓ komplett geladen".to_string(), th.ok) } else { (format!("{}/{} geladen", c.done, c.total), th.warn) };
                g.put(ix, yy, &s, col, None, max);
            }
            ty += ch + 1;
        }
        let f = Area::new(rx, ty, rw, (b.y + b.h).saturating_sub(ty));
        self.panel(g, f, "Titel", self.track_focus);
        let room = f.h.saturating_sub(2);
        self.tracks.fit(tracks.len(), room);
        for (j, t) in tracks.iter().enumerate().skip(self.tracks.top).take(room) {
            let r = Area::new(f.x + 2, f.y + 1 + j - self.tracks.top, f.w.saturating_sub(4), 1);
            let extra = album.is_none().then(|| lib.albums[lib.tracks[*t].album].title.clone());
            let nr = if album.is_some() { lib.tracks[*t].no.map(|n| n as usize).unwrap_or(j + 1) } else { j + 1 };
            self.track_row(g, r, *t, nr, j == self.tracks.sel && self.track_focus, true, extra);
            self.hits.push((r, Hit::Track(j)));
        }
        self.scrollbar(g, f, self.tracks.top, room, tracks.len());
    }

    // ------------------------------------------------------------------ Läuft gerade

    fn draw_now(&mut self, ctx: &egui::Context, g: &mut Grid, b: Area, ratio: f32) {
        let th = self.th.clone();
        let lib = self.lib.clone();
        let Some(t) = self.cur_track() else {
            g.put_center(b, b.y + b.h / 2, "Es läuft nichts. Esc, Projekt aussuchen, Enter.", th.dim);
            return;
        };
        let tr = &lib.tracks[t];
        let vh = (b.h / 3).clamp(4, 14);
        let uh = b.h - vh - 1;
        let cw = square_cols(uh, ratio).min(b.w * 2 / 5);
        self.draw_cover(ctx, g, Area::new(2, b.y, cw, uh), tr.album);
        let x = cw + 4;
        let w = b.w.saturating_sub(x + 2);
        let hh = if uh > 12 { 4 } else { 2 };
        self.headline(g, Area::new(x, b.y, w, hh), &tr.title, false);
        let al = &lib.albums[tr.album];
        g.put(x, b.y + hh, &lib.projects[tr.project].name, th.accent2, None, x + w);
        let meta = if al.year.is_empty() { al.title.clone() } else { format!("{} · {}", al.title, al.year) };
        g.put(x, b.y + hh + 1, &meta, th.dim, None, x + w);
        // ---- Warteschlange
        let f = Area::new(x, b.y + hh + 3, w, uh.saturating_sub(hh + 3));
        self.panel(g, f, &format!("Warteschlange {}/{}", self.st.at + 1, self.st.order.len()), true);
        let room = f.h.saturating_sub(2);
        // der Auswahl folgt dem laufenden Titel, sobald der wechselt
        if self.queue_at != self.st.at {
            self.queue_at = self.st.at;
            self.queue.sel = self.st.at;
            self.queue.top = self.st.at.saturating_sub(room / 3);
        }
        self.queue.fit(self.st.order.len(), room);
        let st = self.st.clone();
        for (j, qi) in st.order.iter().enumerate().skip(self.queue.top).take(room) {
            let Some(t) = st.queue.get(*qi).and_then(|i| self.by_id.get(&i.id)).copied() else { continue };
            let r = Area::new(f.x + 2, f.y + 1 + j - self.queue.top, f.w.saturating_sub(4), 1);
            self.track_row(g, r, t, j + 1, j == self.queue.sel, true, Some(lib.projects[lib.tracks[t].project].name.clone()));
            self.hits.push((r, Hit::Queue(j)));
        }
        self.scrollbar(g, f, self.queue.top, room, st.order.len());
        // ---- Spektrum: Balken 2 breit, 1 Lücke
        let vy = b.y + uh + 1;
        let n = b.w.saturating_sub(4) / 3;
        for i in 0..n {
            let k = i * self.viz.bars.len() / n.max(1);
            let (v, pk) = (self.viz.bars[k], self.viz.peaks[k]);
            let eighths = (v * vh as f32 * 8.0) as usize;
            let py = ((pk * vh as f32) as usize).min(vh - 1);
            for row in 0..vh {
                let fill = eighths.saturating_sub(row * 8).min(8) as u32;
                let yy = vy + vh - 1 - row;
                let col = self.bar_color(i as f32 / n as f32, row as f32 / vh as f32);
                for dx in 0..2 {
                    if fill > 0 {
                        g.set(2 + i * 3 + dx, yy, char::from_u32(0x2580 + fill).unwrap_or('█'), col, None);
                    } else if row == py && pk > 0.02 {
                        g.set(2 + i * 3 + dx, yy, '▁', th.fg, None);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ Suche

    fn draw_search(&mut self, g: &mut Grid, b: Area) {
        let th = self.th.clone();
        let lib = self.lib.clone();
        let a = Area::new(2, b.y + 1, b.w - 4, 3);
        self.panel(g, a, "Suche", self.typing);
        // rechts im Rahmen: wo gesucht wird
        let mut sx = a.x + a.w - 25;
        for (s, online) in [(" Bibliothek ", false), (" YouTube ", true)] {
            let on = self.online == online;
            let e = g.put(sx, a.y, s, if on { th.bg } else { th.dim }, Some(if on { th.accent } else { th.bg }), a.x + a.w - 1);
            self.hits.push((Area::new(sx, a.y, e - sx, 1), Hit::Scope(online)));
            sx = e + 1;
        }
        let e = g.put(a.x + 2, a.y + 1, &self.query, th.fg, None, a.x + a.w - 4);
        if self.typing {
            g.set(e, a.y + 1, '█', th.accent, None);
        } else if self.query.is_empty() {
            g.put(a.x + 2, a.y + 1, "/ drücken und tippen", th.dim, None, a.x + a.w);
        }
        let f = Area::new(2, a.y + 4, b.w - 4, b.h.saturating_sub(6));
        if self.online {
            self.draw_videos(g, f);
            return;
        }
        self.panel(g, f, &count(self.found.len(), "Treffer", "Treffer"), !self.typing);
        if self.found.is_empty() {
            let s = if self.query.is_empty() { "Titel, Alben und Projekte – z. B. \"tanzel\", \"peter\" oder \"ruprecht acid\"" } else { "Nichts gefunden." };
            g.put(f.x + 3, f.y + 2, s, th.dim, None, f.x + f.w - 2);
            return;
        }
        let room = f.h.saturating_sub(2);
        self.results.fit(self.found.len(), room);
        let shown: Vec<(usize, Found)> = self.found.iter().copied().enumerate().skip(self.results.top).take(room).collect();
        for (j, r) in shown {
            let ar = Area::new(f.x + 2, f.y + 1 + j - self.results.top, f.w - 4, 1);
            let sel = j == self.results.sel;
            match r {
                Found::Album(i) => {
                    if sel {
                        self.row_bg(g, ar, !self.typing);
                    }
                    let al = &lib.albums[i];
                    g.put(ar.x + 2, ar.y, "Album", th.accent2, None, ar.x + ar.w);
                    let e = g.put(ar.x + 9, ar.y, &al.title, th.fg, None, ar.x + ar.w);
                    g.put(e + 2, ar.y, &lib.projects[al.project].name, th.dim, None, ar.x + ar.w);
                }
                Found::Track(t) => {
                    let tr = &lib.tracks[t];
                    let extra = format!("{} · {}", lib.projects[tr.project].name, lib.albums[tr.album].title);
                    self.track_row(g, ar, t, tr.no.unwrap_or(0) as usize, sel, !self.typing, Some(extra));
                }
            }
            self.hits.push((ar, Hit::Result(j)));
        }
        self.scrollbar(g, f, self.results.top, room, self.found.len());
    }

    fn draw_videos(&mut self, g: &mut Grid, f: Area) {
        let th = self.th.clone();
        let title = if self.videos.is_empty() { "YouTube".into() } else { format!("{} für \"{}\"", count(self.videos.len(), "Treffer", "Treffer"), self.asked) };
        self.panel(g, f, &title, !self.typing);
        if self.videos.is_empty() {
            let (s, col) = match &self.asking {
                Src::Busy(s) => (Some(youtube::status()).filter(|t| !t.is_empty()).unwrap_or(format!("{s} …")), th.warn),
                Src::Err(e) => (format!("Suche gescheitert: {e}"), th.err),
                Src::Ok if self.asked.is_empty() => ("Suchwort eintippen und Enter, z. B. \"kellersynth\". Ein Link geht auch.".into(), th.dim),
                Src::Ok => ("Nichts gefunden.".into(), th.dim),
            };
            g.put(f.x + 3, f.y + 2, &s, col, None, f.x + f.w - 2);
            return;
        }
        let room = f.h.saturating_sub(2) / 2;
        self.video.fit(self.videos.len(), room);
        let playing = self.st.current().map(|c| c.id.clone());
        let shown: Vec<(usize, Video)> = self.videos.iter().cloned().enumerate().skip(self.video.top).take(room).collect();
        for (j, v) in shown {
            let r = Area::new(f.x + 2, f.y + 1 + (j - self.video.top) * 2, f.w.saturating_sub(4), 2);
            if j == self.video.sel {
                self.row_bg(g, r, !self.typing);
            }
            self.hits.push((r, Hit::Video(j)));
            let max = r.x + r.w - 1;
            let has = self.has_video(&v);
            let bx = g.put_right(max, r.y, if has { "✓ dabei" } else { "+ dazu" }, if has { th.ok } else { th.accent2 });
            if !has {
                self.hits.push((Area::new(bx, r.y, max - bx, 1), Hit::Add(j)));
            }
            let dx = g.put_right(max.saturating_sub(9), r.y, &time(v.secs), th.dim);
            let name = library::display(&v.title);
            if playing.as_deref() == Some(v.key().as_str()) {
                g.set(r.x + 2, r.y, if self.st.playing { PLAY } else { PAUSE }, th.accent, None);
                self.wavy(g, r.x + 4, r.y, &name, th.accent, dx.saturating_sub(1));
            } else {
                g.put(r.x + 2, r.y, &name, th.fg, None, dx.saturating_sub(1));
            }
            let views = match v.views {
                0 => String::new(),
                n if n < 1000 => format!(" · {n} Aufrufe"),
                n if n < 1_000_000 => format!(" · {} Tsd. Aufrufe", n / 1000),
                n => format!(" · {:.1} Mio. Aufrufe", n as f64 / 1e6).replace('.', ",").replace("Mio,", "Mio."),
            };
            g.put(r.x + 2, r.y + 1, &format!("{}{views}", library::display(&v.channel)), th.dim, None, max);
        }
        self.scrollbar(g, f, self.video.top, room, self.videos.len());
    }

    // ------------------------------------------------------------------ Downloads

    fn draw_downloads(&mut self, g: &mut Grid, b: Area) {
        let th = self.th.clone();
        let lib = self.lib.clone();
        let a = Area::new(2, b.y + 1, b.w - 4, b.h - 2);
        self.panel(g, a, "Downloads", true);
        let (x, max) = (a.x + 3, a.x + a.w - 3);
        let mut y = a.y + 2;
        let c = self.dl.counts(lib.tracks.iter().map(|t| t.id.as_str()));
        let im = self.dl.counts(lib.images.iter().map(|i| i.0.as_str()));
        let (state, col) = if self.busy().is_some() && lib.tracks.is_empty() {
            ("Die Quellen werden gelesen …", th.warn)
        } else if c.total > 0 && c.done == c.total {
            ("Alles ist da.", th.ok)
        } else if self.dl.paused() {
            ("Angehalten – es wird nur geladen, was du abspielst. Enter setzt fort.", th.warn)
        } else if self.dl.cooling() {
            ("Google drosselt – es geht gleich weiter.", th.warn)
        } else {
            ("Alles wird im Hintergrund geladen. Abspielen geht sofort. Enter hält an.", th.fg)
        };
        g.put(x, y, state, col, None, max);
        y += 2;
        let w = max.saturating_sub(x + 10);
        let done = if c.total > 0 { w * c.done / c.total } else { 0 };
        for i in 0..w {
            let col = if th.party { self.th.glow(i as f64 / w as f64 + self.now / 6.0) } else { mix(th.accent, th.accent2, i as f32 / w as f32) };
            g.set(x + i, y, if i < done { '▓' } else { '░' }, if i < done { col } else { th.dim }, None);
        }
        g.put_right(max, y, &format!("{}/{}", c.done, c.total), th.fg);
        y += 2;
        // Tempo, etwa einmal pro Sekunde gemessen
        let (since, before, speed) = self.speed;
        let el = since.elapsed().as_secs_f64();
        if el > 1.0 {
            let b = self.dl.bytes();
            self.speed = (Instant::now(), b, (b - before) as f64 / el);
        }
        let mb = self.dl.bytes() as f64 / 1048576.0;
        g.put(x, y, &format!("Titel {}/{} · Bilder {}/{} · diese Sitzung {:.0} MB · {:.1} MB/s", c.done, c.total, im.done, im.total, mb, speed / 1048576.0), th.dim, None, max);
        y += 1;
        g.put(x, y, &format!("Ordner {}", music_dir().display()), th.dim, None, max);
        y += 2;
        let mut lines: Vec<(usize, String, Color32)> = Vec::new();
        let mut errors = Vec::new();
        for (i, t) in lib.tracks.iter().enumerate() {
            match self.dl.status(&t.id) {
                St::Loading(a, b) => lines.push((i, if b > 0 { format!("{:>3}% von {:.1} MB", a * 100 / b, b as f64 / 1048576.0) } else { "startet".into() }, th.warn)),
                St::Error(e) => errors.push((i, e, th.err)),
                _ => {}
            }
        }
        if !errors.is_empty() {
            g.put(x, y, &format!("{} fehlgeschlagen · R versucht es nochmal", errors.len()), th.err, None, max);
            y += 2;
        }
        lines.extend(errors);
        for (i, s, col) in lines {
            if y + 1 >= a.y + a.h {
                break;
            }
            let rx = g.put_right(max, y, &s, col);
            let t = &lib.tracks[i];
            let e = g.put(x, y, &t.title, th.fg, None, rx.saturating_sub(2));
            g.put(e + 2, y, &lib.projects[t.project].name, th.dim, None, rx.saturating_sub(2));
            y += 1;
        }
    }

    // ------------------------------------------------------------------ Quellen

    fn draw_sources(&mut self, g: &mut Grid, b: Area) {
        let th = self.th.clone();
        let a = Area::new(2, b.y + 1, b.w - 4, 3);
        self.panel(g, a, "Neuer YouTube-Link", self.typing);
        self.hits.push((a, Hit::Link));
        let (x, max) = (a.x + 2, a.x + a.w - 2);
        if self.link.is_empty() {
            g.put(x + 2 * usize::from(self.typing), a.y + 1, "Video, Playlist oder Kanal – einfach mit Strg+V einfügen", th.dim, None, max);
        }
        // bei langen Links das Ende zeigen
        let n = self.link.chars().count();
        let s: String = self.link.chars().skip(n.saturating_sub(max - x - 1)).collect();
        let e = g.put(x, a.y + 1, &s, th.fg, None, max);
        if self.typing {
            g.set(e, a.y + 1, '█', th.accent, None);
        }
        let list = self.all_sources();
        let f = Area::new(2, a.y + 4, b.w - 4, b.h.saturating_sub(6));
        self.panel(g, f, &format!("Quellen ({})", list.len()), !self.typing);
        let room = f.h.saturating_sub(2) / 2;
        self.sources.fit(list.len(), room);
        for (j, s) in list.iter().enumerate().skip(self.sources.top).take(room) {
            let r = Area::new(f.x + 2, f.y + 1 + (j - self.sources.top) * 2, f.w.saturating_sub(4), 2);
            if j == self.sources.sel {
                self.row_bg(g, r, !self.typing);
            }
            let max = r.x + r.w - 1;
            let (m, mc) = if s.on { ("an", th.ok) } else { ("aus", th.dim) };
            let rx = g.put_right(max, r.y, m, mc);
            g.put(r.x + 2, r.y, &self.source_name(s), if s.on { th.fg } else { th.dim }, None, rx - 1);
            let tracks = || self.raw.iter().filter(|f| f.source == s.url).flat_map(|f| &f.files).filter(|f| library::is_track(f)).count();
            let (t, col) = match self.src.get(&s.url) {
                Some(Src::Busy(t)) => (Some(youtube::status()).filter(|y| !y.is_empty() && s.url != sources::ARCHIVE).unwrap_or(t.clone()), th.warn),
                Some(Src::Err(e)) if s.on => (e.clone(), th.err),
                _ => (count(tracks(), "Titel", "Titel"), th.dim),
            };
            let kind = match (s.name.is_empty(), s.url == sources::ARCHIVE) {
                (_, true) => "Google Drive, fest dabei",
                (false, _) => "YouTube, fest dabei",
                _ => "YouTube, eigener Link",
            };
            g.put(r.x + 2, r.y + 1, &format!("{kind} · {t}"), col, None, max);
            self.hits.push((r, Hit::Source(j)));
        }
        self.scrollbar(g, f, self.sources.top, room, list.len());
    }

    // ------------------------------------------------------------------ Popups

    fn draw_themes(&mut self, g: &mut Grid, sel: usize) {
        let th = self.th.clone();
        let all = themes();
        self.hits.push((Area::new(0, 0, g.cols, g.rows), Hit::ClosePopup));
        let (w, h) = (42.min(g.cols - 2), (all.len() + 4).min(g.rows));
        // in kleinen Fenstern scrollt die Liste
        let room = h - 4;
        let top = (sel + 1).saturating_sub(room);
        let a = Area::new((g.cols - w) / 2, g.rows.saturating_sub(h) / 2, w, h);
        g.popup(a, "Theme", th.accent, th.accent, th.panel, th.party);
        self.hits.push((a, Hit::Popup));
        for (j, t) in all.iter().enumerate().skip(top).take(room) {
            let r = Area::new(a.x + 1, a.y + 2 + j - top, w - 2, 1);
            if j == sel {
                g.fill(r, th.sel);
            }
            g.put(r.x + 2, r.y, t.name, th.fg, None, r.x + r.w - 11);
            for (k, c) in [t.bg, t.accent, t.accent2, t.ok, t.err].iter().enumerate() {
                g.set(r.x + r.w - 11 + k * 2, r.y, '█', *c, None);
            }
            self.hits.push((r, Hit::Theme(j)));
        }
        g.put(a.x + 2, a.y + h - 1, " W/S · Enter · Esc ", th.dim, None, a.x + w - 1);
    }

    fn draw_update(&mut self, g: &mut Grid, r: Release, up: Up) {
        let th = self.th.clone();
        self.hits.push((Area::new(0, 0, g.cols, g.rows), Hit::ClosePopup));
        let w = 72.min(g.cols - 2);
        let mut lines: Vec<(String, Color32)> = Vec::new();
        for (l, head) in update::note_lines(&r.notes) {
            lines.extend(wrap(&l, w - 8, 9).into_iter().map(|s| (s, if head { th.accent2 } else { th.fg })));
        }
        let room = g.rows.saturating_sub(9).min(18);
        if lines.len() > room {
            lines.truncate(room.saturating_sub(1));
            lines.push(("…".into(), th.dim));
        }
        let h = (lines.len() + 8).min(g.rows);
        let a = Area::new((g.cols - w) / 2, (g.rows - h) / 2, w, h);
        g.popup(a, &format!("Version {} ist da", r.version), th.accent, th.accent, th.panel, th.party);
        self.hits.push((a, Hit::Popup));
        let (x, max) = (a.x + 4, a.x + w - 3);
        g.put(x, a.y + 2, &format!("Du hast {}. Musik und Einstellungen bleiben.", update::current()), th.dim, None, max);
        for (i, (s, c)) in lines.iter().enumerate() {
            g.put(x, a.y + 4 + i, s, *c, None, max);
        }
        let y = a.y + h - 3;
        let keys: &[(&str, K)] = match &up {
            Up::Ask => &[("Enter aktualisieren", K::Enter), ("Esc später", K::Esc), ("U überspringen", K::Ch('u'))],
            Up::Loading => &[],
            Up::Ready => &[("Enter neu starten", K::Enter), ("Esc später", K::Esc)],
            Up::Failed(_) => &[("Enter nochmal", K::Enter), ("Esc schließen", K::Esc)],
        };
        let (s, c) = match &up {
            Up::Ask => (format!("Download {:.1} MB", r.size as f64 / 1048576.0), th.dim),
            Up::Loading => (format!("lade {} …", youtube::status()), th.warn),
            Up::Ready => ("Fertig. Nach dem Neustart läuft die neue Version.".into(), th.ok),
            Up::Failed(e) => (e.clone(), th.err),
        };
        g.put(x, y, &s, c, None, max);
        let mut kx = x;
        for (i, (s, k)) in keys.iter().enumerate() {
            let s = format!(" {s} ");
            let e = g.put(kx, y + 1, &s, if i == 0 { th.bg } else { th.fg }, Some(if i == 0 { th.accent } else { th.sel }), max);
            self.hits.push((Area::new(kx, y + 1, e - kx, 1), Hit::Press(*k)));
            kx = e + 2;
        }
    }

    fn draw_help(&mut self, g: &mut Grid) {
        let th = self.th.clone();
        const KEYS: [(&str, &str); 25] = [
            ("W/S  ↑/↓  J/K", "bewegen"),
            ("A/D  ←/→  Tab", "Bereich wechseln"),
            ("Enter  E", "öffnen / abspielen"),
            ("Esc", "zurück"),
            ("", ""),
            ("Leertaste", "Pause / weiter"),
            ("N  P", "nächster / voriger Titel"),
            (",  .", "10 Sekunden zurück / vor"),
            ("+  -  M", "lauter / leiser / stumm"),
            ("Z  R", "Zufall / Wiederholung"),
            ("", ""),
            ("/  Strg+F", "Suche"),
            ("Y", "auf YouTube suchen"),
            ("V", "läuft gerade + Spektrum"),
            ("U", "Quellen: eigene YouTube-Links"),
            ("G", "Downloads"),
            ("T", "Theme wechseln"),
            ("C", "Cover scharf / verpixelt"),
            ("X  Umschalt+X", "ausblenden / Ausgeblendetes zeigen"),
            ("O", "Musikordner öffnen"),
            ("Strg + / - / 0", "Schriftgröße"),
            ("F11", "Vollbild"),
            ("L", "LSD"),
            ("I", "nach Updates suchen"),
            ("Q", "beenden"),
        ];
        self.hits.push((Area::new(0, 0, g.cols, g.rows), Hit::ClosePopup));
        let (w, h) = (58.min(g.cols - 2), (KEYS.len() + 4).min(g.rows));
        let a = Area::new((g.cols - w) / 2, (g.rows - h) / 2, w, h);
        g.popup(a, "Hilfe", th.accent, th.accent, th.panel, th.party);
        self.hits.push((a, Hit::Popup));
        for (i, (k, d)) in KEYS.iter().enumerate().take(h - 2) {
            g.put(a.x + 3, a.y + 2 + i, k, th.accent2, None, a.x + 20);
            g.put(a.x + 21, a.y + 2 + i, d, th.fg, None, a.x + w - 2);
        }
        g.put(a.x + 2, a.y + h - 1, " Maus: Klick wählt, Doppelklick spielt · Esc ", th.dim, None, a.x + w - 1);
    }
}

/// Umbruch an Wortgrenzen auf höchstens `lines` Zeilen; die letzte darf überlaufen (wird gekürzt).
fn wrap(s: &str, width: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    for w in s.split(' ') {
        let last = out.last_mut().unwrap();
        let fits = last.is_empty() || last.chars().count() + 1 + w.chars().count() <= width;
        if fits || out.len() >= lines {
            let last = out.last_mut().unwrap();
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(w);
        } else {
            out.push(w.to_string());
        }
    }
    out
}
