//! Einstellungen und Pfade. Portabel: alles liegt neben der .exe (Musik\ und data\).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub font_size: f32,
    pub volume: f32,
    pub shuffle: bool,
    /// 0 = aus, 1 = alles, 2 = ein Titel
    pub repeat: u8,
    /// Alles im Hintergrund laden.
    pub auto_download: bool,
    pub pixel_cover: bool,
    /// Ausgeblendete Titel (IDs): werden weder gezeigt, gespielt noch geladen.
    pub hidden: BTreeSet<String>,
    /// Eigene YouTube-Links.
    pub own_sources: Vec<String>,
    /// Abgeschaltete Quellen.
    pub sources_off: BTreeSet<String>,
    /// Diese Version nicht mehr anbieten.
    pub skip_version: String,
    pub last_track: String,
    pub last_pos: f64,
    pub window: Option<(f32, f32)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "Tänzelcore".into(),
            font_size: 15.0,
            volume: 0.7,
            shuffle: false,
            repeat: 0,
            auto_download: true,
            pixel_cover: false,
            hidden: BTreeSet::new(),
            own_sources: Vec::new(),
            sources_off: BTreeSet::new(),
            skip_version: String::new(),
            last_track: String::new(),
            last_pos: 0.0,
            window: None,
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read(data_dir().join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            write_atomic(&data_dir().join("settings.json"), &b);
        }
    }
}

pub fn write_atomic(p: &std::path::Path, b: &[u8]) {
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, b).is_ok() {
        let _ = std::fs::rename(&tmp, p);
    }
}

/// Stammordner: TAENZEL_HOME, sonst der Ordner der .exe, sonst (nicht beschreibbar) ~\Music\Tänzelplayer.
pub fn home() -> &'static PathBuf {
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| {
        let mut candidates: Vec<PathBuf> = Vec::new();
        candidates.extend(std::env::var_os("TAENZEL_HOME").map(PathBuf::from));
        candidates.extend(std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())));
        candidates.extend(std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Music").join("Tänzelplayer")));
        for c in &candidates {
            let d = c.join("data");
            let probe = d.join(".schreibtest");
            if std::fs::create_dir_all(&d).is_ok() && std::fs::write(&probe, b"").is_ok() {
                let _ = std::fs::remove_file(probe);
                return c.clone();
            }
        }
        PathBuf::from(".")
    })
}

pub fn data_dir() -> PathBuf {
    home().join("data")
}

pub fn music_dir() -> PathBuf {
    home().join("Musik")
}
