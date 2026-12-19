//! Themes. "Tänzelcore" ist an sigfrid68686.neocities.org angelehnt, die anderen kommen aus KavIDE.

use egui::Color32;

#[derive(Clone)]
pub struct Theme {
    pub name: &'static str,
    pub bg: Color32,
    pub panel: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub sel: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub err: Color32,
    pub warn: Color32,
    pub ok: Color32,
    /// Volles Tänzelcore-Programm: Fraktur, Regenbogen, Muster, dicke grüne Rahmen.
    pub party: bool,
}

fn hex(s: &str) -> Color32 {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn th(name: &'static str, c: [&str; 12]) -> Theme {
    let c = c.map(hex);
    Theme { name, bg: c[0], panel: c[1], fg: c[2], dim: c[3], accent: c[4], accent2: c[5], sel: c[6], hover: c[7], border: c[8], err: c[9], warn: c[10], ok: c[11], party: false }
}

pub fn themes() -> Vec<Theme> {
    let mut t = vec![
        th("Tänzelcore", ["#07072b", "#0d0d42", "#ffffff", "#8f8fd0", "#00ff00", "#ff00ff", "#4b0082", "#15155c", "#00c800", "#ff2020", "#ffd800", "#40e0d0"]),
        th("Kellersynth", ["#0c0b0e", "#151318", "#cfc6b4", "#716a78", "#b89b5e", "#8d6fb0", "#33283f", "#1a171f", "#3a3342", "#b8433a", "#d0a040", "#7d9b6a"]),
        th("Midnight", ["#0b1120", "#111a2e", "#c8d3f5", "#5a6a94", "#7aa2ff", "#c099ff", "#233462", "#131d36", "#24304f", "#ff6b81", "#ffc777", "#8bd5a0"]),
        th("Ember", ["#1a1210", "#241917", "#ead7c3", "#8a7464", "#ff9e64", "#e5c07b", "#4a2e22", "#221816", "#3a2a24", "#f2594b", "#e5c07b", "#b5cc7a"]),
        th("Moss", ["#07110b", "#0c1a12", "#b8f5c8", "#4f7a5c", "#4ade80", "#a3e635", "#14532d", "#0d1f14", "#1c3a26", "#f87171", "#facc15", "#4ade80"]),
        th("Amber", ["#120c02", "#1a1204", "#ffb000", "#8a5f00", "#ffcc33", "#ffd966", "#4a3300", "#1d1405", "#3a2900", "#ff7a33", "#ffd966", "#ffcc33"]),
        th("Glacier", ["#1e2430", "#242b38", "#d8dee9", "#7b8799", "#88c0d0", "#b48ead", "#3b4a62", "#252d3b", "#34405a", "#bf616a", "#ebcb8b", "#a3be8c"]),
        th("Neon", ["#16112a", "#1d1636", "#e6defc", "#7f72a8", "#ff4fd8", "#3ef2ff", "#3d2470", "#1f1738", "#3a2c66", "#ff4f6b", "#ffd84f", "#7dff8a"]),
        th("Sakura", ["#fdf6f8", "#f6e8ee", "#4a3540", "#9c7f8c", "#d6457a", "#7a5bb8", "#f6c6d6", "#faeaf0", "#ead0da", "#c0392b", "#c96a1e", "#3f8f5a"]),
        th("Paper", ["#f6f3ea", "#ebe6d8", "#2b2a26", "#8c877a", "#2f6fdb", "#8b46c9", "#cfdcf5", "#eee9dc", "#d4cdbb", "#c0392b", "#b8860b", "#2e8b57"]),
    ];
    t[0].party = true;
    t
}

impl Theme {
    pub fn light(&self) -> bool {
        self.bg.r() as u32 + self.bg.g() as u32 + self.bg.b() as u32 > 384
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn cycle(stops: &[Color32], t: f64) -> Color32 {
    let p = t.rem_euclid(1.0) * stops.len() as f64;
    let i = p as usize % stops.len();
    mix(stops[i], stops[(i + 1) % stops.len()], p.fract() as f32)
}

/// Titel-Farbwechsel der Seite (etwas hellere Töne, damit es auf Dunkelblau lesbar bleibt).
pub fn rainbow(t: f64) -> Color32 {
    let c = [(255, 40, 40), (255, 165, 0), (255, 255, 0), (0, 230, 60), (70, 110, 255), (220, 60, 255)].map(|(r, g, b)| Color32::from_rgb(r, g, b));
    cycle(&c, t)
}

/// "TECHNO TOTAL!": Rot ↔ Türkis als Welle.
pub fn wave(t: f64) -> Color32 {
    cycle(&[Color32::from_rgb(255, 40, 40), Color32::from_rgb(64, 224, 208)], t)
}
