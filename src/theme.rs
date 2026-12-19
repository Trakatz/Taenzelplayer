//! Themes. "Tänzelcore" ist an sigfrid68686.neocities.org angelehnt, "Mond & Sonne" bis "Kopierer" an Kassetten-Cover, der Rest kommt aus KavIDE.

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
    /// Volles Tänzelcore-Programm: Fraktur, Farbverläufe, Muster, dicke Rahmen.
    pub party: bool,
    /// Mond und dreibeinige Sonne statt Pentagramm.
    pub sky: bool,
    /// Farben für Überschriften, Balken und Spektrum.
    ramp: Vec<Color32>,
    /// Farbwelle im laufenden Titel.
    wave: Vec<Color32>,
}

fn hex(s: &str) -> Color32 {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn th(name: &'static str, c: [&str; 12]) -> Theme {
    let c = c.map(hex);
    Theme { name, bg: c[0], panel: c[1], fg: c[2], dim: c[3], accent: c[4], accent2: c[5], sel: c[6], hover: c[7], border: c[8], err: c[9], warn: c[10], ok: c[11], party: false, sky: false, ramp: Vec::new(), wave: Vec::new() }
}

/// Ein Tänzelcore-Theme mit eigenen Verläufen.
fn party(name: &'static str, sky: bool, c: [&str; 12], ramp: &[&str], wave: &[&str]) -> Theme {
    let list = |l: &[&str]| l.iter().map(|s| hex(s)).collect();
    Theme { party: true, sky, ramp: list(ramp), wave: list(wave), ..th(name, c) }
}

pub fn themes() -> Vec<Theme> {
    // Reihenfolge der Farben: bg, panel, fg, dim, accent, accent2, sel, hover, border, err, warn, ok
    vec![
        party("Tänzelcore", false, ["#07072b", "#0d0d42", "#ffffff", "#8f8fd0", "#00ff00", "#ff00ff", "#4b0082", "#15155c", "#00c800", "#ff2020", "#ffd800", "#40e0d0"], &["#ff2828", "#ffa500", "#ffff00", "#00e63c", "#466eff", "#dc3cff"], &["#ff2828", "#40e0d0"]),
        party("Mond & Sonne", true, ["#020802", "#061606", "#d8ffd0", "#6cc062", "#39ff14", "#e6ff00", "#0f5208", "#0a2409", "#1fae0c", "#ff3b3b", "#ffe600", "#39ff14"], &["#39ff14", "#b6ff00", "#faff3c", "#b6ff00", "#39ff14", "#00ff8c"], &["#39ff14", "#eaff00"]),
        party("Moos & Efeu", true, ["#a4cf1c", "#93bb14", "#0d1503", "#394b08", "#16240a", "#2b4a00", "#c8f046", "#b2dc30", "#2c3f0a", "#9c1400", "#6b3d00", "#0d5216"], &["#16240a", "#2f5200", "#16240a"], &["#16240a", "#3f6600"]),
        party("Hexennacht", true, ["#0b0210", "#180522", "#f7d9ff", "#b884c4", "#ff3df2", "#39ff14", "#5a0f66", "#240833", "#b01fb0", "#ff3048", "#ffd23c", "#39ff14"], &["#ff3df2", "#b04bff", "#6a5cff", "#b04bff"], &["#ff3df2", "#39ff14"]),
        party("Gelbes Tape", true, ["#fff25a", "#f2e038", "#141200", "#5f570c", "#141200", "#b3001b", "#ffd000", "#ffe93c", "#141200", "#b3001b", "#8a4b00", "#1d6b12"], &["#141200", "#7a0012", "#141200"], &["#141200", "#b3001b"]),
        party("Karlo Bonkel", false, ["#04031a", "#0a0830", "#f2f2ff", "#8a86d6", "#ff1f1f", "#1fe01f", "#3a0d4e", "#120e45", "#17a317", "#ff6a3c", "#ffc800", "#1fe01f"], &["#ff1f1f", "#ff5a1f", "#ff1f1f", "#1fe01f", "#0f9a3c", "#1fe01f"], &["#ff3030", "#1fe01f"]),
        party("Brabant", false, ["#1c0206", "#2e050b", "#fff4ec", "#d09a9a", "#ff2b2b", "#ffffff", "#7a0a14", "#3d0910", "#d8d0c8", "#ff8a3c", "#ffd84a", "#35e835"], &["#ff2b2b", "#ffffff", "#ff2b2b", "#35e835"], &["#ffffff", "#ff5050"]),
        party("Kopierer", false, ["#0a0a0a", "#161616", "#f4f4f4", "#9c9c9c", "#ffffff", "#bdbdbd", "#3c3c3c", "#222222", "#9a9a9a", "#ff5a5a", "#e0c060", "#cfcfcf"], &["#ffffff", "#8c8c8c"], &["#ffffff", "#9a9a9a"]),
        th("Kellersynth", ["#0c0b0e", "#151318", "#cfc6b4", "#716a78", "#b89b5e", "#8d6fb0", "#33283f", "#1a171f", "#3a3342", "#b8433a", "#d0a040", "#7d9b6a"]),
        th("Midnight", ["#0b1120", "#111a2e", "#c8d3f5", "#5a6a94", "#7aa2ff", "#c099ff", "#233462", "#131d36", "#24304f", "#ff6b81", "#ffc777", "#8bd5a0"]),
        th("Ember", ["#1a1210", "#241917", "#ead7c3", "#8a7464", "#ff9e64", "#e5c07b", "#4a2e22", "#221816", "#3a2a24", "#f2594b", "#e5c07b", "#b5cc7a"]),
        th("Moss", ["#07110b", "#0c1a12", "#b8f5c8", "#4f7a5c", "#4ade80", "#a3e635", "#14532d", "#0d1f14", "#1c3a26", "#f87171", "#facc15", "#4ade80"]),
        th("Amber", ["#120c02", "#1a1204", "#ffb000", "#8a5f00", "#ffcc33", "#ffd966", "#4a3300", "#1d1405", "#3a2900", "#ff7a33", "#ffd966", "#ffcc33"]),
        th("Glacier", ["#1e2430", "#242b38", "#d8dee9", "#7b8799", "#88c0d0", "#b48ead", "#3b4a62", "#252d3b", "#34405a", "#bf616a", "#ebcb8b", "#a3be8c"]),
        th("Neon", ["#16112a", "#1d1636", "#e6defc", "#7f72a8", "#ff4fd8", "#3ef2ff", "#3d2470", "#1f1738", "#3a2c66", "#ff4f6b", "#ffd84f", "#7dff8a"]),
        th("Sakura", ["#fdf6f8", "#f6e8ee", "#4a3540", "#9c7f8c", "#d6457a", "#7a5bb8", "#f6c6d6", "#faeaf0", "#ead0da", "#c0392b", "#c96a1e", "#3f8f5a"]),
        th("Paper", ["#f6f3ea", "#ebe6d8", "#2b2a26", "#8c877a", "#2f6fdb", "#8b46c9", "#cfdcf5", "#eee9dc", "#d4cdbb", "#c0392b", "#b8860b", "#2e8b57"]),
    ]
}

impl Theme {
    pub fn light(&self) -> bool {
        self.bg.r() as u32 + self.bg.g() as u32 + self.bg.b() as u32 > 384
    }

    /// Farbton der Hintergrundstruktur; das Original ist blau auf blau.
    pub fn border_glow(&self) -> Color32 {
        if matches!(self.name, "Tänzelcore" | "Karlo Bonkel") { hex("#4646ff") } else { self.accent }
    }

    /// Farbe aus dem Verlauf des Themes, `t` läuft im Kreis von 0 bis 1.
    pub fn glow(&self, t: f64) -> Color32 {
        if self.ramp.is_empty() { self.accent } else { cycle(&self.ramp, t) }
    }

    pub fn wave(&self, t: f64) -> Color32 {
        if self.wave.is_empty() { self.accent } else { cycle(&self.wave, t) }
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

/// Farbwechsel für den LSD-Modus.
pub fn rainbow(t: f64) -> Color32 {
    let c = [(255, 40, 40), (255, 165, 0), (255, 255, 0), (0, 230, 60), (70, 110, 255), (220, 60, 255)].map(|(r, g, b)| Color32::from_rgb(r, g, b));
    cycle(&c, t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kontrast nach WCAG
    fn contrast(a: Color32, b: Color32) -> f32 {
        let l = |c: Color32| {
            let f = |v: u8| { let v = v as f32 / 255.0; if v <= 0.04 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b()) + 0.05
        };
        let (a, b) = (l(a), l(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn party_themes_are_readable() {
        for t in themes().iter().filter(|t| t.party) {
            for (what, c, bg, min) in [("Text", t.fg, t.bg, 7.0), ("Auswahl", t.fg, t.sel, 4.5), ("Akzent", t.accent, t.bg, 4.5), ("Akzent 2", t.accent2, t.bg, 4.5), ("gedimmt", t.dim, t.bg, 3.0), ("gedimmt/Auswahl", t.dim, t.sel, 3.0), ("Fehler", t.err, t.panel, 3.0), ("Balken", t.bg, t.accent, 4.5)] {
                assert!(contrast(c, bg) >= min, "{} {what}: {:.1}", t.name, contrast(c, bg));
            }
        }
    }
}
