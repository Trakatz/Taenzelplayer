//! Schriften: eine Monospace-Schrift vom System (Nerd Font / Cascadia / Consolas), Windows-Symbol-
//! schriften für Runen und ⛧☽🂠, und eine eingebaute Fraktur für das Tänzelcore-Theme.

use egui::{FontData, FontDefinitions, FontFamily, FontTweak};
use std::path::PathBuf;
use std::sync::Arc;

const FRAKTUR: &[u8] = include_bytes!("../assets/UnifrakturMaguntia.ttf");

/// Zeilenhöhe des Rasters als Vielfaches der Schriftgröße.
pub const CELL_H: f32 = 1.35;

pub fn tui() -> FontFamily {
    FontFamily::Name("tui".into())
}

/// Aus KavIDE: 1 em = Schriftgröße, Textmitte = Zellenmitte.
fn tweak_for(bytes: &[u8], row_factor: Option<f32>) -> FontTweak {
    let mut t = FontTweak::default();
    let Ok(face) = ttf_parser::Face::parse(bytes, 0) else { return t };
    let upm = face.units_per_em() as f32;
    let (asc, desc, gap) = (face.ascender() as f32, face.descender() as f32, face.line_gap() as f32);
    let h = asc - desc;
    if upm <= 0.0 || h <= 0.0 {
        return t;
    }
    let cap = face.capital_height().filter(|c| *c > 0).map(|c| c as f32).unwrap_or(upm * 0.7);
    let xh = face.x_height().filter(|c| *c > 0).map(|c| c as f32).unwrap_or(upm * 0.5);
    let s = (h / upm).clamp(0.8, 1.6);
    let row = row_factor.map(|f| f * h).unwrap_or(h + gap);
    let d = row / 2.0 + s * (cap + xh) / 4.0 - asc;
    t.scale = s;
    t.y_offset_factor = (d + (1.0 - s) * 0.5 * (asc + desc)) / (h * s);
    t
}

fn dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    v.extend(std::env::var_os("WINDIR").map(|w| PathBuf::from(w).join("Fonts")));
    v.extend(std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts")));
    v
}

fn read(name: &str) -> Option<Vec<u8>> {
    dirs().iter().find_map(|d| std::fs::read(d.join(name)).ok())
}

/// Erste installierte Nerd-Font-Mono, falls vorhanden.
fn nerd() -> Option<Vec<u8>> {
    for d in dirs() {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        let mut c: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                n.contains("nerdfontmono-regular") && n.ends_with(".ttf")
            })
            .collect();
        c.sort();
        if let Some(b) = c.first().and_then(|p| std::fs::read(p).ok()) {
            return Some(b);
        }
    }
    None
}

pub fn build() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut list: Vec<String> = Vec::new();
    let main = nerd().or_else(|| ["CascadiaMono.ttf", "CascadiaCode.ttf", "consola.ttf"].iter().find_map(|f| read(f)));
    let mut add = |defs: &mut FontDefinitions, key: &str, b: Vec<u8>| {
        let t = tweak_for(&b, Some(CELL_H));
        defs.font_data.insert(key.into(), Arc::new(FontData::from_owned(b).tweak(t)));
        list.push(key.into());
    };
    if let Some(b) = main {
        add(&mut defs, "main", b);
    }
    for (key, file) in [("symbol", "seguisym.ttf"), ("runen", "seguihis.ttf"), ("segoe", "segoeui.ttf")] {
        if let Some(b) = read(file) {
            add(&mut defs, key, b);
        }
    }
    list.extend(defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default());
    defs.families.insert(tui(), list.clone());
    defs.font_data.insert("fraktur".into(), Arc::new(FontData::from_static(FRAKTUR)));
    list.insert(0, "fraktur".into());
    defs.families.insert(FontFamily::Name("fraktur".into()), list);
    defs
}
