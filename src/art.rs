//! Mond und dreibeinige Sonne, als Formen gezeichnet (passen sich jeder Größe und Farbe an).

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
pub enum Art {
    Moon,
    /// Drehung in Umdrehungen
    Sun(f32),
}

/// `ink` ist die Figur, `paper` sind Augen und Mund.
pub fn draw(p: &Painter, c: Pos2, r: f32, art: Art, ink: Color32, paper: Color32) {
    match art {
        Art::Moon => moon(p, c, r, ink, paper),
        Art::Sun(turn) => sun(p, c, r, turn * TAU, ink, paper),
    }
}

/// Sichel, deren Innenseite ein Gesicht im Profil ist.
fn moon(p: &Painter, c: Pos2, r: f32, ink: Color32, paper: Color32) {
    let horn = 58f32.to_radians();
    let n = 72;
    let mut m = Mesh::default();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let a = -horn - t * (TAU - 2.0 * horn);
        let hill = |at: f32, wide: f32| (-((t - at) / wide).powi(2)).exp();
        let x = horn.cos() - 0.98 * (PI * t).sin() + 0.30 * hill(0.49, 0.055) + 0.09 * hill(0.615, 0.022) + 0.09 * hill(0.675, 0.022) + 0.20 * hill(0.77, 0.05);
        let y = horn.sin() * (2.0 * t - 1.0);
        m.colored_vertex(c + Vec2::new(a.cos(), a.sin()) * r, ink);
        m.colored_vertex(c + Vec2::new(x, y) * r, ink);
        if i > 0 {
            let k = i as u32 * 2;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    // das Dreiecksnetz hat harte Kanten, eine dünne Linie drumherum glättet sie
    let edge = |k: usize| m.vertices.iter().skip(k).step_by(2).map(|v| v.pos);
    let outline: Vec<Pos2> = edge(0).chain(edge(1).collect::<Vec<_>>().into_iter().rev()).collect();
    p.add(Shape::mesh(m));
    p.add(Shape::closed_line(outline, Stroke::new(1.5f32, ink)));
    if r > 14.0 {
        p.circle_filled(c + Vec2::new(-0.55, -0.16) * r, r * 0.075, paper);
        p.line_segment([c + Vec2::new(-0.72, -0.34) * r, c + Vec2::new(-0.42, -0.29) * r], Stroke::new(r * 0.05, paper));
        p.line_segment([c + Vec2::new(-0.58, 0.24) * r, c + Vec2::new(-0.36, 0.235) * r], Stroke::new(r * 0.045, paper));
    }
}

/// Lachende Sonne mit drei Beinen, die im Kreis laufen.
fn sun(p: &Painter, c: Pos2, r: f32, turn: f32, ink: Color32, paper: Color32) {
    let at = |a: f32, d: f32| c + Vec2::new(a.cos(), a.sin()) * d * r;
    let body = 0.36;
    for i in 0..15 {
        // an jeder fünften Stelle sitzt ein Bein statt eines Strahls
        if i % 5 != 0 {
            let a = turn + i as f32 / 15.0 * TAU;
            p.add(Shape::convex_polygon(vec![at(a - 0.15, body), at(a, 0.62), at(a + 0.15, body)], ink, Stroke::NONE));
        }
    }
    let limb = |a: Pos2, b: Pos2, w0: f32, w1: f32| {
        let n = (b - a).normalized().rot90() * 0.5 * r;
        p.add(Shape::convex_polygon(vec![a + n * w0, b + n * w1, b - n * w1, a - n * w0], ink, Stroke::NONE));
        p.circle_filled(b, w1 * 0.5 * r, ink);
    };
    for i in 0..3 {
        let a = turn + i as f32 / 3.0 * TAU;
        let (hip, knee) = (at(a, body * 0.8), at(a + 0.12, 0.80));
        let ankle = at(a + 0.72, 0.84);
        limb(hip, knee, 0.24, 0.16);
        limb(knee, ankle, 0.16, 0.10);
        // Schnabelschuh
        let ball = at(a + 0.80, 1.02);
        limb(ankle, ball, 0.11, 0.09);
        limb(ball, at(a + 0.66, 1.10), 0.09, 0.02);
    }
    p.circle_filled(c, body * r, ink);
    if r > 14.0 {
        // das Gesicht bleibt aufrecht
        for s in [-1.0, 1.0] {
            p.circle_filled(c + Vec2::new(s * 0.13, -0.08) * r, r * 0.045, paper);
        }
        p.add(Shape::convex_polygon(vec![c + Vec2::new(-0.025, -0.02) * r, c + Vec2::new(0.05, 0.07) * r, c + Vec2::new(-0.05, 0.07) * r], paper, Stroke::NONE));
        let mouth: Vec<Pos2> = (0..=12).map(|i| PI * (0.15 + 0.7 * i as f32 / 12.0)).map(|a| c + Vec2::new(a.cos() * 0.2, a.sin() * 0.16 + 0.05) * r).collect();
        p.add(Shape::line(mouth, Stroke::new(r * 0.045, paper)));
    }
}
