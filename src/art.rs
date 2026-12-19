//! Mond und Sonne: die Originalbilder (grün auf schwarz bzw. schwarz auf weiß), freigestellt als weiße Maske.
//! Beim Malen bekommt die Maske die Farbe des Themes.

use egui::{Color32, ColorImage, Painter, Pos2, Rect, TextureFilter, TextureHandle, TextureOptions, Vec2};
use image::{imageops, GrayImage, Luma};

#[derive(Clone, Copy, PartialEq)]
pub enum Art {
    Moon,
    Sun,
}

pub struct Arts([TextureHandle; 2]);

/// Deckkraft: auf hellem Grund zählt das Dunkle, auf schwarzem das Grün. Die Ecke oben links ist der Grund.
fn mask(png: &[u8]) -> GrayImage {
    let img = image::load_from_memory(png).expect("eingebautes Bild").to_rgb8();
    let light = img.get_pixel(0, 0)[1] > 127;
    let m = GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        Luma([if light { 255 - p[1] } else { p[1].saturating_sub(p[0].max(p[2])) }])
    });
    // auf das Motiv zuschneiden
    let on = || m.enumerate_pixels().filter(|(_, _, p)| p[0] > 127);
    let (x0, x1) = (on().map(|p| p.0).min().unwrap_or(0), on().map(|p| p.0).max().unwrap_or(0));
    let (y0, y1) = (on().map(|p| p.1).min().unwrap_or(0), on().map(|p| p.1).max().unwrap_or(0));
    let m = imageops::crop_imm(&m, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image();
    // vergrößern und die Kante nachschärfen, sonst wirkt das kleine Original verwaschen
    let mut m = imageops::resize(&m, m.width() * 4, m.height() * 4, imageops::FilterType::CatmullRom);
    for p in m.pixels_mut() {
        p[0] = ((p[0] as f32 - 127.5) * 3.0 + 127.5).clamp(0.0, 255.0) as u8;
    }
    m
}

impl Arts {
    pub fn load(ctx: &egui::Context) -> Arts {
        let opt = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
        let tex = |name: &str, png: &[u8]| {
            let m = mask(png);
            let pixels = m.pixels().map(|p| Color32::from_white_alpha(p[0])).collect();
            ctx.load_texture(name, ColorImage { size: [m.width() as usize, m.height() as usize], pixels }, opt)
        };
        Arts([tex("mond", include_bytes!("../assets/mond.png")), tex("sonne", include_bytes!("../assets/sonne.png"))])
    }

    fn get(&self, art: Art) -> &TextureHandle {
        &self.0[art as usize]
    }

    /// Breite / Höhe
    pub fn aspect(&self, art: Art) -> f32 {
        self.get(art).aspect_ratio()
    }

    pub fn draw(&self, p: &Painter, center: Pos2, height: f32, art: Art, ink: Color32) {
        let r = Rect::from_center_size(center, Vec2::new(height * self.aspect(art), height));
        p.image(self.get(art).id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_are_cut_out() {
        for png in [&include_bytes!("../assets/mond.png")[..], &include_bytes!("../assets/sonne.png")[..]] {
            let m = mask(png);
            let on = m.pixels().filter(|p| p[0] > 200).count() as f32 / m.pixels().len() as f32;
            // ganz im Bild, nichts am Rand abgeschnitten: an jeder Kante liegt nur eine Spitze oder ein Bogen
            let (w, h) = m.dimensions();
            let full = |n: u32, f: &dyn Fn(u32) -> u8| (0..n).filter(|i| f(*i) > 200).count() as f32 / (n as f32);
            assert!(full(w, &|x| m.get_pixel(x, 0)[0]) < 0.3 && full(h, &|y| m.get_pixel(0, y)[0]) < 0.3);
            assert!((0.25..0.8).contains(&on), "{on}");
        }
    }
}
