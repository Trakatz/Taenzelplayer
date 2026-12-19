//! Cover laden: dekodiert in eigenen Threads, einmal scharf und einmal verpixelt.

use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

pub struct Cover {
    pub sharp: TextureHandle,
    pub pixel: TextureHandle,
    pub aspect: f32,
}

enum Slot {
    /// noch nicht auf der Platte (zuletzt geprüft um …)
    Absent(Instant),
    Loading,
    Ready(Cover),
    Broken,
}

type Decoded = (PathBuf, Option<(ColorImage, ColorImage)>);

pub struct Covers {
    map: HashMap<PathBuf, Slot>,
    tx: Sender<Decoded>,
    rx: Receiver<Decoded>,
}

fn decode(p: &Path) -> Option<(ColorImage, ColorImage)> {
    // Inhalt statt Endung: manche Cover heißen .jpg und sind PNG
    let img = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let conv = |i: image::DynamicImage| {
        let r = i.to_rgba8();
        ColorImage::from_rgba_unmultiplied([r.width() as usize, r.height() as usize], r.as_raw())
    };
    Some((conv(img.thumbnail(720, 720)), conv(img.thumbnail(56, 56))))
}

impl Covers {
    pub fn new() -> Covers {
        let (tx, rx) = channel();
        Covers { map: HashMap::new(), tx, rx }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((p, r)) = self.rx.try_recv() {
            let slot = match r {
                Some((a, b)) => {
                    let aspect = a.size[0] as f32 / a.size[1].max(1) as f32;
                    let name = p.to_string_lossy().to_string();
                    Slot::Ready(Cover { sharp: ctx.load_texture(&name, a, TextureOptions::LINEAR), pixel: ctx.load_texture(format!("{name}#px"), b, TextureOptions::NEAREST), aspect })
                }
                None => Slot::Broken,
            };
            self.map.insert(p, slot);
        }
    }

    pub fn get(&mut self, ctx: &egui::Context, p: &Path) -> Option<&Cover> {
        let retry = match self.map.get(p) {
            None => true,
            Some(Slot::Absent(t)) => t.elapsed().as_millis() > 700,
            _ => false,
        };
        if retry {
            if p.exists() {
                self.map.insert(p.into(), Slot::Loading);
                let (tx, p, ctx) = (self.tx.clone(), p.to_path_buf(), ctx.clone());
                std::thread::spawn(move || {
                    let r = decode(&p);
                    let _ = tx.send((p, r));
                    ctx.request_repaint();
                });
            } else {
                self.map.insert(p.into(), Slot::Absent(Instant::now()));
            }
        }
        match self.map.get(p) {
            Some(Slot::Ready(c)) => Some(c),
            _ => None,
        }
    }
}
