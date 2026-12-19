//! Programmsymbol: grüner Mond mit Note auf Tänzelcore-Blau, gezeichnet statt geladen.

fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

fn seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (px, py, bx, by) = (p.0 - a.0, p.1 - a.1, b.0 - a.0, b.1 - a.1);
    let h = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (px - bx * h).hypot(py - by * h)
}

pub fn rgba(n: usize) -> Vec<u8> {
    let s = n as f32 / 64.0;
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let px = |d: f32| cover(d * s);
            // Quadrat mit grünem Rand, wie die Bilder auf der Seite
            let edge = fx.min(fy).min(64.0 - fx).min(64.0 - fy);
            let mut c = if edge < 4.0 { [0.0, 255.0, 0.0] } else { [8.0, 8.0, 52.0] };
            let mut lay = |a: f32, col: [f32; 3]| {
                for i in 0..3 {
                    c[i] += (col[i] - c[i]) * a;
                }
            };
            let moon = ((fx - 27.0).hypot(fy - 32.0) - 19.0).max(14.5 - (fx - 34.0).hypot(fy - 29.0));
            lay(px(moon), [0.0, 255.0, 0.0]);
            let note = seg((fx, fy), (46.0, 44.0), (46.0, 18.0)).min(seg((fx, fy), (46.0, 18.0), (54.0, 24.0))) - 2.0;
            let head = ((fx - 42.0) / 1.25).hypot(fy - 45.0) - 5.0;
            lay(px(note.min(head)), [255.0, 0.0, 255.0]);
            out.extend([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    out
}

pub fn write_ico(path: &str) {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let frames: Vec<IcoFrame> = [16u32, 32, 48, 64, 256].iter().filter_map(|n| IcoFrame::as_png(&rgba(*n as usize), *n, *n, image::ExtendedColorType::Rgba8).ok()).collect();
    if let Ok(f) = std::fs::File::create(path) {
        let _ = IcoEncoder::new(f).encode_images(&frames);
    }
}
