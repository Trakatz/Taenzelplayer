//! Das Zeichenraster aus dem KavIDE-TUI: alles wird Zelle für Zelle in einer Monospace-Schrift
//! gezeichnet, Rahmen und Blöcke exakt auf dem Raster. Dazu kommen Bilder und große Schrift.

use crate::art::{Art, Arts};
use egui::text::{LayoutJob, TextFormat};
use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect, Shape, TextureId, Vec2};
use std::collections::HashMap;

pub const PLAY: char = '\u{e000}';
pub const PAUSE: char = '\u{e001}';
pub const NEXT: char = '\u{e002}';
pub const PREV: char = '\u{e003}';
pub const MOON: char = '\u{e004}';
pub const SUN: char = '\u{e005}';

#[derive(Clone, Copy, PartialEq)]
pub struct Cell {
    pub ch: char,
    pub fg: Color32,
    pub bg: Color32,
}

/// Bereich in Zellen.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Area {
    pub fn new(x: usize, y: usize, w: usize, h: usize) -> Area {
        Area { x, y, w, h }
    }
    pub fn contains(&self, x: usize, y: usize) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    fn touches(&self, o: &Area) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

pub struct Img {
    pub area: Area,
    pub tex: TextureId,
    /// Breite / Höhe
    pub aspect: f32,
    pub border: Option<Color32>,
}

/// Text, der größer als eine Zelle ist (Logo, aktueller Titel).
pub struct Big {
    pub area: Area,
    pub text: String,
    pub colors: Vec<Color32>,
    pub fraktur: bool,
    pub center: bool,
}

/// Mond oder Sonne in einem Bereich.
pub struct Figure {
    pub area: Area,
    pub art: Art,
    pub ink: Color32,
}

pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    pub images: Vec<Img>,
    pub bigs: Vec<Big>,
    pub figures: Vec<Figure>,
    /// Popups verdecken Bilder und große Schrift darunter.
    popup: Option<Area>,
}

/// Wie gemalt wird.
pub struct Paint<'a> {
    pub origin: Pos2,
    pub cw: f32,
    pub ch: f32,
    pub font: FontId,
    pub base: Color32,
    /// Kachel-Hintergrund statt Vollfarbe
    pub tile: Option<TextureId>,
    /// LSD-Modus: Zeit in Sekunden
    pub lsd: Option<f64>,
    pub arts: &'a Arts,
    /// Verkleinerung für Zeichen, die breiter als ihre Zelle sind
    pub fit: &'a mut HashMap<char, f32>,
}

impl Grid {
    pub fn new(cols: usize, rows: usize, fg: Color32, bg: Color32) -> Grid {
        Grid { cols, rows, cells: vec![Cell { ch: ' ', fg, bg }; cols * rows], images: Vec::new(), bigs: Vec::new(), figures: Vec::new(), popup: None }
    }

    pub fn set(&mut self, x: usize, y: usize, ch: char, fg: Color32, bg: Option<Color32>) {
        if x < self.cols && y < self.rows {
            let c = &mut self.cells[y * self.cols + x];
            c.ch = ch;
            c.fg = fg;
            if let Some(b) = bg {
                c.bg = b;
            }
        }
    }

    /// Text schreiben, abgeschnitten vor Spalte `max_x`. Gibt die Spalte danach zurück.
    pub fn put(&mut self, x: usize, y: usize, s: &str, fg: Color32, bg: Option<Color32>, max_x: usize) -> usize {
        let max = max_x.min(self.cols);
        let n = s.chars().count();
        let room = max.saturating_sub(x);
        let mut cx = x;
        for (i, ch) in s.chars().enumerate().take(room) {
            let ch = if n > room && i + 1 == room { '…' } else { ch };
            self.set(cx, y, ch, fg, bg);
            cx += 1;
        }
        cx
    }

    pub fn put_right(&mut self, right: usize, y: usize, s: &str, fg: Color32) -> usize {
        let x = right.saturating_sub(s.chars().count());
        self.put(x, y, s, fg, None, right);
        x
    }

    pub fn put_center(&mut self, a: Area, y: usize, s: &str, fg: Color32) {
        let n = s.chars().count();
        self.put(a.x + a.w.saturating_sub(n) / 2, y, s, fg, None, a.x + a.w);
    }

    pub fn fill(&mut self, a: Area, bg: Color32) {
        for y in a.y..(a.y + a.h).min(self.rows) {
            for x in a.x..(a.x + a.w).min(self.cols) {
                let c = &mut self.cells[y * self.cols + x];
                c.bg = bg;
                c.ch = ' ';
            }
        }
    }

    pub fn frame(&mut self, a: Area, title: &str, fg: Color32, title_fg: Color32, bg: Color32, heavy: bool) {
        let Area { x, y, w, h } = a;
        if w < 2 || h < 2 {
            return;
        }
        self.fill(a, bg);
        let c = if heavy { ['━', '┃', '┏', '┓', '┗', '┛'] } else { ['─', '│', '╭', '╮', '╰', '╯'] };
        for xx in x + 1..x + w - 1 {
            self.set(xx, y, c[0], fg, None);
            self.set(xx, y + h - 1, c[0], fg, None);
        }
        for yy in y + 1..y + h - 1 {
            self.set(x, yy, c[1], fg, None);
            self.set(x + w - 1, yy, c[1], fg, None);
        }
        self.set(x, y, c[2], fg, None);
        self.set(x + w - 1, y, c[3], fg, None);
        self.set(x, y + h - 1, c[4], fg, None);
        self.set(x + w - 1, y + h - 1, c[5], fg, None);
        if !title.is_empty() && w > 6 {
            self.put(x + 2, y, &format!(" {title} "), title_fg, None, x + w - 2);
        }
    }

    /// Rahmen, der über allem liegt.
    pub fn popup(&mut self, a: Area, title: &str, fg: Color32, title_fg: Color32, bg: Color32, heavy: bool) {
        self.popup = Some(a);
        self.frame(a, title, fg, title_fg, bg, heavy);
    }

    pub fn paint(&self, p: &egui::Painter, o: &mut Paint) {
        let (cw, ch) = (o.cw, o.ch);
        let full = Rect::from_min_size(o.origin, Vec2::new(cw * self.cols as f32, ch * self.rows as f32)).expand(64.0);
        p.rect_filled(full, 0.0, o.base);
        if let Some(t) = o.tile {
            let s = 128.0;
            p.image(t, full, Rect::from_min_size(Pos2::ZERO, full.size() / s), Color32::WHITE);
        }
        let px = |x: usize| (o.origin.x + x as f32 * cw).round();
        let py = |y: usize| (o.origin.y + y as f32 * ch).round();
        for y in 0..self.rows {
            let row = &self.cells[y * self.cols..(y + 1) * self.cols];
            let mut x = 0;
            while x < self.cols {
                let b = row[x].bg;
                let mut e = x + 1;
                while e < self.cols && row[e].bg == b {
                    e += 1;
                }
                if b != o.base {
                    p.rect_filled(Rect::from_min_max(Pos2::new(px(x), py(y)), Pos2::new(px(e), py(y + 1))), 0.0, b);
                }
                x = e;
            }
        }
        for y in 0..self.rows {
            let row = &self.cells[y * self.cols..(y + 1) * self.cols];
            for (x, c) in row.iter().enumerate() {
                if c.ch == ' ' {
                    continue;
                }
                let mut r = Rect::from_min_max(Pos2::new(px(x), py(y)), Pos2::new(px(x + 1), py(y + 1)));
                let mut fg = c.fg;
                if let Some(t) = o.lsd {
                    let (fx, fy) = (x as f64, y as f64);
                    r = r.translate(Vec2::new((t * 1.3 + fy * 0.35).sin() as f32 * cw * 0.5, (t * 2.1 + fx * 0.18).sin() as f32 * ch * 0.22));
                    fg = crate::theme::mix(fg, crate::theme::rainbow(t * 0.12 + fx * 0.012 + fy * 0.03), 0.75);
                }
                if matches!(c.ch, MOON | SUN) {
                    o.arts.draw(p, r.center(), r.height() * 0.95, if c.ch == MOON { Art::Moon } else { Art::Sun }, fg);
                    continue;
                }
                if (c.ch as u32) >= 0x2000 && draw_box_char(p, r, c.ch, fg) {
                    continue;
                }
                let font = &o.font;
                let k = *o.fit.entry(c.ch).or_insert_with(|| {
                    let w = p.ctx().fonts(|f| f.glyph_width(font, c.ch));
                    if w > cw * 1.2 { (cw * 1.2 / w).max(0.55) } else { 1.0 }
                });
                if k < 1.0 {
                    p.text(r.center(), Align2::CENTER_CENTER, c.ch, FontId::new(o.font.size * k, o.font.family.clone()), fg);
                } else {
                    p.text(Pos2::new(r.center().x, r.top()), Align2::CENTER_TOP, c.ch, o.font.clone(), fg);
                }
            }
        }
        let hidden = |a: &Area| self.popup.map(|p| p.touches(a)).unwrap_or(false);
        let rect = |a: &Area| Rect::from_min_max(Pos2::new(px(a.x), py(a.y)), Pos2::new(px(a.x + a.w), py(a.y + a.h)));
        for i in self.images.iter().filter(|i| !hidden(&i.area)) {
            let r = rect(&i.area);
            let size = if r.width() / r.height() > i.aspect { Vec2::new(r.height() * i.aspect, r.height()) } else { Vec2::new(r.width(), r.width() / i.aspect) };
            let mut q = Rect::from_center_size(r.center(), size);
            if let Some(b) = i.border {
                p.rect_filled(q, 0.0, b);
                q = q.shrink(3.0);
            }
            p.image(i.tex, q, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        let dark = o.base.r() as u32 + o.base.g() as u32 + (o.base.b() as u32) < 384;
        for b in self.bigs.iter().filter(|b| !hidden(&b.area)) {
            paint_big(p, rect(&b.area), b, &o.font, dark);
        }
        for f in self.figures.iter().filter(|f| !hidden(&f.area)) {
            let r = rect(&f.area);
            o.arts.draw(p, r.center(), r.height().min(r.width() / o.arts.aspect(f.art)), f.art, f.ink);
        }
    }
}

fn paint_big(p: &egui::Painter, r: Rect, b: &Big, font: &FontId, shadow: bool) {
    let family = if b.fraktur { FontFamily::Name("fraktur".into()) } else { font.family.clone() };
    let job = |size: f32| {
        let mut j = LayoutJob::default();
        j.wrap.max_width = f32::INFINITY;
        for (i, c) in b.text.chars().enumerate() {
            let color = b.colors[i % b.colors.len()];
            j.append(&c.to_string(), 0.0, TextFormat { font_id: FontId::new(size, family.clone()), color, ..Default::default() });
        }
        p.ctx().fonts(|f| f.layout_job(j))
    };
    let size = (r.height() * 0.78).floor();
    let mut g = job(size);
    if g.size().x > r.width() {
        g = job((size * r.width() / g.size().x * 0.98).floor().max(8.0));
    }
    let x = if b.center { r.center().x - g.size().x / 2.0 } else { r.left() };
    let pos = Pos2::new(x, r.center().y - g.size().y / 2.0);
    if b.fraktur && shadow {
        p.galley_with_override_text_color(pos + Vec2::new(3.0, 3.0), g.clone(), Color32::from_black_alpha(200));
    }
    p.galley(pos, g, Color32::WHITE);
}

/// Rahmen- und Blockzeichen exakt auf der Zelle (wie in modernen Terminals).
fn draw_box_char(p: &egui::Painter, r: Rect, c: char, col: Color32) -> bool {
    let heavy = matches!(c, '━' | '┃' | '┏' | '┓' | '┗' | '┛');
    let t = if heavy { (r.width() * 0.34).round().max(3.0) } else { (r.width() * 0.09).max(1.0).round() };
    let cx = (r.center().x - t / 2.0).round();
    let cy = (r.center().y - t / 2.0).round();
    let bar = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_filled(Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)), 0.0, col);
    };
    // Arme: links, rechts, oben, unten
    let arms = match c {
        '─' | '━' => Some((true, true, false, false)),
        '│' | '┃' => Some((false, false, true, true)),
        '╭' | '┏' => Some((false, true, false, true)),
        '╮' | '┓' => Some((true, false, false, true)),
        '╰' | '┗' => Some((false, true, true, false)),
        '╯' | '┛' => Some((true, false, true, false)),
        _ => None,
    };
    if let Some((l, rr, u, d)) = arms {
        if l {
            bar(r.left(), cy, cx + t, cy + t);
        }
        if rr {
            bar(cx, cy, r.right(), cy + t);
        }
        if u {
            bar(cx, r.top(), cx + t, cy + t);
        }
        if d {
            bar(cx, cy, cx + t, r.bottom());
        }
        return true;
    }
    let (mx, my) = (r.center().x.round(), r.center().y.round());
    let poly = |pts: Vec<Pos2>| {
        p.add(Shape::convex_polygon(pts, col, egui::Stroke::NONE));
    };
    match c {
        '█' => bar(r.left(), r.top(), r.right(), r.bottom()),
        '▀' => bar(r.left(), r.top(), r.right(), my),
        '▄' => bar(r.left(), my, r.right(), r.bottom()),
        '▌' => bar(r.left(), r.top(), mx, r.bottom()),
        '▐' => bar(mx, r.top(), r.right(), r.bottom()),
        '▞' => {
            bar(mx, r.top(), r.right(), my);
            bar(r.left(), my, mx, r.bottom());
        }
        '▁'..='▇' => {
            let k = (c as u32 - 0x2580) as f32 / 8.0;
            bar(r.left(), (r.bottom() - r.height() * k).round(), r.right(), r.bottom());
        }
        '░' | '▒' | '▓' => {
            let k = [0.25, 0.5, 0.75][(c as u32 - 0x2591) as usize];
            p.rect_filled(r, 0.0, col.gamma_multiply(k));
        }
        PLAY | PAUSE | NEXT | PREV => {
            // etwas größer als eine Zelle, quadratisch um die Mitte
            let s = (r.height() * 0.28).round();
            let m = r.center();
            let at = |dx: f32, dy: f32| Pos2::new(m.x + dx * s, m.y + dy * s);
            match c {
                PLAY => poly(vec![at(-0.8, -1.0), at(1.0, 0.0), at(-0.8, 1.0)]),
                PAUSE => {
                    for x in [-0.85, 0.25] {
                        p.rect_filled(Rect::from_min_max(at(x, -1.0), at(x + 0.6, 1.0)), 0.0, col);
                    }
                }
                _ => {
                    let d = if c == NEXT { 1.0 } else { -1.0 };
                    poly(vec![at(-0.9 * d, -0.9), at(0.6 * d, 0.0), at(-0.9 * d, 0.9)]);
                    p.rect_filled(Rect::from_two_pos(at(0.6 * d, -0.9), at(0.95 * d, 0.9)), 0.0, col);
                }
            }
        }
        _ => return false,
    }
    true
}
