//! Models of what people have at home. Furniture stands on y = 0 with its back to -z. What hangs on a wall has its
//! middle at the origin and the wall at z = 0.
use crate::city::Rng;
use crate::geo::Mat::*;
use crate::gfx::Rigged;
use crate::models::*;
use crate::prelude::*;
use crate::sculpt::*;
use std::f32::consts::{PI, TAU};

pub const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
pub const I: Quat = Quat::IDENTITY;
pub const X: Vec3 = Vec3::X;
pub const Y: Vec3 = Vec3::Y;
pub const Z: Vec3 = Vec3::Z;
pub const WHITE: Vec3 = v3(0.5, 0.49, 0.45);
pub const CHROME: Vec3 = v3(0.42, 0.42, 0.42);
pub const BLACK: Vec3 = v3(0.03, 0.03, 0.032);
pub const PINE: Vec3 = v3(0.5, 0.36, 0.2);
pub const TEAK: Vec3 = v3(0.27, 0.15, 0.08);
pub const PAPER: Vec3 = v3(0.52, 0.48, 0.38);
pub const SPINES: [Vec3; 7] = [v3(0.2, 0.05, 0.03), v3(0.05, 0.09, 0.16), v3(0.06, 0.11, 0.06), v3(0.25, 0.19, 0.1), v3(0.04, 0.04, 0.04), v3(0.32, 0.3, 0.24), v3(0.3, 0.16, 0.04)];

#[cfg(test)]
pub const ALL: [&str; 62] = [
    "counter", "sink_unit", "wall_cupboard", "fridge", "dining_table", "toilet", "basin", "bathtub", "mirror", "washing_machine", "towel_rail", "wardrobe", "drawers", "nightstand", "double_bed", "sideboard", "radiator",
    "floor_lamp", "table_lamp", "pendant", "rug", "runner", "painting", "portrait", "photo", "wall_clock", "coat_rack", "umbrella_stand", "curtain", "house_plant", "pot_plant", "books_row", "books_pile", "open_book",
    "magazines", "papers", "plates", "plate", "mug", "bowl", "tumbler", "pan", "kettle", "wine_bottle", "jar", "cereal_box", "knife_block", "candle", "vase", "photo_stand", "telephone", "toothbrushes", "soap_bottle", "toilet_roll",
    "towels", "laundry", "broken_plate", "glass_shards", "plaster_bits", "teddy", "blocks", "broom",
];

/// Little round handle on a front.
pub fn knob(m: &mut Rigged, x: f32, y: f32, z: f32) {
    m.lathe(Steel, v3(x, y, z), Z, &[[0.007, 0.0], [0.007, 0.01], [0.015, 0.016], [0.012, 0.024], [0.0, 0.026]], 10, CHROME);
}
/// A front board of a cupboard, a hand's breadth ajar when `turn` isn't nothing.
pub fn front(m: &mut Rigged, c: [f32; 3], h: [f32; 2], turn: f32, col: Vec3) {
    // Hinged on the side away from the turn.
    let edge = v3(c[0] - h[0] * turn.signum(), c[1], c[2]);
    let q = Quat::from_rotation_y(-turn);
    m.slab(Planks, edge + q * v3(h[0] * turn.signum(), 0.0, 0.0), v3(h[0] - 0.003, h[1] - 0.003, 0.009), 0.003, q, col);
    let k = edge + q * v3(h[0] * 1.8 * turn.signum(), 0.0, 0.009);
    m.lathe(Steel, k, q * Z, &[[0.007, 0.0], [0.007, 0.01], [0.015, 0.016], [0.0, 0.026]], 10, CHROME);
}
pub fn cup(m: &mut Rigged, o: Vec3, r: f32, h: f32, col: Vec3) {
    m.lathe(Plastic, o, Y, &[[0.0, 0.0], [r * 0.8, 0.0], [r, h * 0.25], [r, h], [r - 0.004, h], [r - 0.005, h * 0.3], [0.0, 0.012]], 14, col);
}
/// Loose cloth, thrown down in folds.
pub fn heap(m: &mut Rigged, r: &mut Rng, wide: f32, n: usize, cols: &[Vec3]) {
    for i in 0..n {
        let mut k = Clay::new(cols[i % cols.len()]);
        k.rough = (0.02, v3(11.0, 11.0, 11.0));
        let a = r.range(0.0, TAU);
        let c = v3(a.cos(), 0.0, a.sin()) * wide * r.range(0.0, 0.55) + Y * (0.03 + 0.035 * i as f32);
        k.ball(c.to_array(), [wide * r.range(0.35, 0.6), 0.045, wide * r.range(0.25, 0.5)]).k(0.03);
        k.ball((c + v3(r.range(-0.1, 0.1), 0.03, r.range(-0.1, 0.1))).to_array(), [wide * 0.25, 0.04, wide * 0.2]).k(0.04);
        k.mesh(m, 0.022, Cloth, &|_, c| c);
    }
}
pub fn book(m: &mut Rigged, c: Vec3, h: Vec3, q: Quat, col: Vec3) {
    // The pages show at every side but the back.
    m.slab(Paper, c, h - v3(0.004, 0.003, 0.004), 0.0, q, PAPER);
    for s in [-1.0, 1.0] {
        m.slab(Cloth, c + q * (Y * h.y * s), v3(h.x, 0.002, h.z), 0.0005, q, col);
    }
    m.slab(Cloth, c - q * (X * h.x), v3(0.002, h.y, h.z), 0.0005, q, col);
}
#[allow(non_upper_case_globals)]
pub const Paper: crate::geo::Mat = Cloth;
pub fn frame(m: &mut Rigged, w: f32, h: f32, t: f32, col: Vec3) {
    for s in [-1.0, 1.0] {
        m.slab(Planks, v3(0.0, s * (h - t / 2.0), 0.012), v3(w, t / 2.0, 0.012), 0.003, I, col);
        m.slab(Planks, v3(s * (w - t / 2.0), 0.0, 0.012), v3(t / 2.0, h - t, 0.012), 0.003, I, col);
    }
}
/// Flat patch facing +z, just in front of what is behind it.
pub fn patch(m: &mut Rigged, p: &[[f32; 2]], z: f32, col: Vec3) {
    m.geo.m(Cloth);
    let q: Vec<Vec3> = p.iter().map(|p| v3(p[0], p[1], z)).collect();
    m.geo.fan(&q, &vec![Vec2::ZERO; q.len()], col);
}
/// Dry stems with leaves that have curled up.
pub fn dead(m: &mut Rigged, open: &mut Rigged, r: &mut Rng, y: f32, tall: f32, n: usize) {
    for _ in 0..n {
        let a = r.range(0.0, TAU);
        let (d, h) = (v3(a.cos(), 0.0, a.sin()), tall * r.range(0.5, 1.0));
        let top = d * h * 0.35 + Y * (y + h);
        let line = curve(&[Y * y, d * h * 0.08 + Y * (y + h * 0.6), top, top + d * h * 0.2 - Y * h * 0.15], 3);
        m.pipe(Planks, &line, 0.004, 5, v3(0.2, 0.14, 0.07));
        open.geo.m(Paint);
        for k in 3..line.len() {
            let (p, s) = (line[k], r.range(0.03, 0.06) * tall.sqrt());
            let e = Quat::from_rotation_y(r.range(0.0, TAU)) * v3(s, -s * r.range(0.6, 1.6), 0.0);
            let w = e.cross(Y).normalize_or(X) * s * 0.4;
            let n = v3(e.x, 0.3, e.z).normalize();
            let v = [p, p + e * 0.5 + w, p + e, p + e * 0.5 - w].map(|p| open.geo.vert(p, n, X, Vec2::ZERO, v3(0.24, 0.16, 0.07) * r.range(0.6, 1.1)));
            open.geo.idx.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
        }
    }
}
pub fn bristles(m: &mut Rigged, c: Vec3, h: Vec3, col: Vec3) {
    m.slab(Cloth, c, h, 0.01, I, col);
}

pub fn piece(name: &str, m: &mut Rigged, open: &mut Rigged) -> bool {
    let r = &mut Rng::new(name.len() as u64 * 37 + name.as_bytes()[name.len() / 2] as u64);
    match name {
        // ------------------------------------------------------------------ kitchen
        "counter" | "sink_unit" => {
            let c = v3(0.4, 0.42, 0.36);
            m.b(Planks, [0.0, 0.48, -0.01], [0.299, 0.38, 0.27], 0.003, c * 0.75);
            m.b(Planks, [0.0, 0.05, -0.03], [0.295, 0.05, 0.24], 0.002, BLACK * 2.0);
            let top = v3(0.3, 0.27, 0.22);
            if name == "counter" {
                m.b(Plastic, [0.0, 0.88, 0.0], [0.301, 0.02, 0.3], 0.004, top);
                m.b(Planks, [0.0, 0.76, 0.265], [0.293, 0.08, 0.01], 0.003, c);
                knob(m, 0.0, 0.76, 0.275);
                front(m, [-0.148, 0.385, 0.27], [0.146, 0.28], 0.001, c);
                front(m, [0.148, 0.385, 0.27], [0.146, 0.28], -0.35, c);
            } else {
                // A steel sink let into the top.
                for s in [-1.0, 1.0] {
                    m.b(Steel, [s * 0.265, 0.88, 0.0], [0.036, 0.02, 0.3], 0.003, CHROME);
                    m.b(Steel, [0.0, 0.88, s * 0.245], [0.23, 0.02, 0.055], 0.003, CHROME);
                    m.b(Steel, [s * 0.228, 0.81, 0.0], [0.003, 0.07, 0.19], 0.001, CHROME * 0.7);
                    m.b(Steel, [0.0, 0.81, s * 0.188], [0.228, 0.07, 0.003], 0.001, CHROME * 0.7);
                }
                m.b(Steel, [0.0, 0.865, 0.0], [0.228, 0.003, 0.188], 0.001, CHROME * 0.5);
                m.rod(Steel, &[[0.0, 0.9, -0.24], [0.0, 1.12, -0.24], [0.0, 1.15, -0.2], [0.0, 1.13, -0.06], [0.0, 1.1, -0.05]], 0.011, CHROME);
                for s in [-1.0, 1.0] {
                    m.cyl(Steel, [s * 0.08, 0.9, -0.24], Y, 0.018, 0.045, CHROME);
                }
                front(m, [-0.148, 0.465, 0.27], [0.146, 0.36], 0.001, c);
                front(m, [0.148, 0.465, 0.27], [0.146, 0.36], -0.001, c);
            }
        }
        "wall_cupboard" => {
            let c = v3(0.4, 0.42, 0.36);
            for s in [-1.0, 1.0] {
                m.b(Planks, [s * 0.29, 0.0, 0.15], [0.009, 0.3, 0.15], 0.002, c * 0.8);
                m.b(Planks, [0.0, s * 0.291, 0.15], [0.281, 0.009, 0.15], 0.002, c * 0.8);
            }
            m.b(Planks, [0.0, 0.0, 0.005], [0.282, 0.282, 0.005], 0.001, c * 0.6);
            m.b(Planks, [0.0, 0.0, 0.14], [0.281, 0.008, 0.13], 0.002, c * 0.8);
            cup(m, v3(-0.17, 0.008, 0.15), 0.036, 0.085, v3(0.4, 0.2, 0.1));
            cup(m, v3(-0.07, 0.008, 0.17), 0.036, 0.085, WHITE);
            m.cyl(Plastic, [0.12, -0.28, 0.15], Y, 0.05, 0.14, v3(0.32, 0.25, 0.1));
            front(m, [-0.148, 0.0, 0.31], [0.146, 0.297], 1.2, c);
            front(m, [0.148, 0.0, 0.31], [0.146, 0.297], -0.15, c);
        }
        "fridge" => {
            let c = v3(0.46, 0.45, 0.4);
            m.b(Metal, [0.0, 0.76, -0.03], [0.295, 0.72, 0.27], 0.02, c);
            m.b(Metal, [0.0, 0.52, 0.27], [0.295, 0.47, 0.025], 0.02, c);
            m.b(Metal, [0.0, 1.24, 0.27], [0.295, 0.235, 0.025], 0.02, c);
            for (y, h) in [(0.82, 0.13), (1.12, 0.08)] {
                m.rod(Steel, &[[-0.25, y - h, 0.29], [-0.25, y - h, 0.325], [-0.25, y + h, 0.325], [-0.25, y + h, 0.29]], 0.009, CHROME);
            }
            for x in [-0.24, 0.24] {
                m.cyl(Plastic, [x, 0.0, 0.18], Y, 0.02, 0.045, BLACK);
                m.cyl(Plastic, [x, 0.0, -0.24], Y, 0.02, 0.045, BLACK);
            }
            // A note and a drawing still held up by magnets.
            for (x, y, w, h, t, c) in [(0.05, 0.75, 0.07, 0.1, 0.06, PAPER), (0.14, 1.25, 0.05, 0.05, -0.1, v3(0.45, 0.4, 0.12))] {
                m.slab(Paper, v3(x, y, 0.2965), v3(w, h, 0.0008), 0.0, Quat::from_rotation_z(t), c);
                m.cyl(Plastic, [x, y + h * 0.8, 0.297], Z, 0.012, 0.006, v3(0.4, 0.05, 0.03));
            }
        }
        "dining_table" => {
            m.b(Planks, [0.0, 0.725, 0.0], [0.7, 0.015, 0.42], 0.006, PINE);
            for z in [-0.34, 0.34] {
                m.b(Planks, [0.0, 0.67, z], [0.58, 0.04, 0.011], 0.003, PINE * 0.8);
                for x in [-0.61, 0.61] {
                    m.b(Planks, [x, 0.355, z], [0.028, 0.355, 0.028], 0.005, PINE * 0.8);
                }
            }
            for x in [-0.61, 0.61] {
                m.b(Planks, [x, 0.67, 0.0], [0.011, 0.04, 0.31], 0.003, PINE * 0.8);
            }
        }
        "pan" => {
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.0], [0.1, 0.0], [0.13, 0.045], [0.125, 0.045], [0.097, 0.006], [0.0, 0.006]], 20, BLACK * 1.5);
            m.slab(Plastic, v3(0.21, 0.045, 0.0), v3(0.09, 0.008, 0.012), 0.005, Quat::from_rotation_z(0.12), BLACK);
        }
        "kettle" => {
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.0], [0.09, 0.0], [0.1, 0.02], [0.095, 0.08], [0.06, 0.135], [0.04, 0.14], [0.035, 0.15], [0.0, 0.152]], 20, v3(0.32, 0.06, 0.04));
            m.cyl(Plastic, [0.0, 0.15, 0.0], Y, 0.012, 0.025, BLACK);
            m.rod(Metal, &[[0.08, 0.05, 0.0], [0.13, 0.09, 0.0], [0.16, 0.13, 0.0]], 0.014, v3(0.32, 0.06, 0.04));
            m.pipe(Plastic, &arc(Y * 0.12, X, Y, 0.09, 0.3, PI - 0.3, 8), 0.009, 7, BLACK);
        }
        "plates" => (0..5).for_each(|i| plate(m, v3(r.range(-0.004, 0.004), i as f32 * 0.009, r.range(-0.004, 0.004)), WHITE)),
        "plate" => {
            plate(m, Vec3::ZERO, WHITE);
            // What was on it.
            m.lathe(Cloth, v3(0.01, 0.0065, 0.0), Y, &[[0.055, 0.0], [0.04, 0.004], [0.0, 0.006]], 9, v3(0.1, 0.07, 0.03));
            m.b(Steel, [0.14, 0.004, 0.0], [0.007, 0.0015, 0.09], 0.001, CHROME);
            m.b(Steel, [-0.14, 0.004, 0.0], [0.006, 0.0015, 0.09], 0.001, CHROME);
        }
        "mug" => {
            cup(m, Vec3::ZERO, 0.038, 0.09, WHITE);
            m.pipe(Plastic, &arc(v3(0.04, 0.045, 0.0), X, Y, 0.025, -PI / 2.0, PI / 2.0, 6), 0.005, 6, WHITE);
        }
        "bowl" => m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.04, 0.0], [0.045, 0.01], [0.08, 0.055], [0.076, 0.055], [0.04, 0.014], [0.0, 0.01]], 18, WHITE),
        "tumbler" => m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.028, 0.0], [0.034, 0.11], [0.031, 0.11], [0.026, 0.01], [0.0, 0.01]], 14, v3(0.3, 0.36, 0.35)),
        "wine_bottle" => m.lathe(Gloss, Vec3::ZERO, Y, &[[0.0, 0.0], [0.036, 0.0], [0.037, 0.01], [0.037, 0.19], [0.03, 0.215], [0.014, 0.24], [0.013, 0.295], [0.016, 0.297], [0.016, 0.31], [0.0, 0.31]], 16, v3(0.02, 0.055, 0.025)),
        "jar" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.04, 0.0], [0.043, 0.008], [0.043, 0.09], [0.034, 0.1]], 16, v3(0.3, 0.22, 0.1));
            m.cyl(Metal, [0.0, 0.098, 0.0], Y, 0.038, 0.018, v3(0.4, 0.07, 0.04));
        }
        "cereal_box" => {
            m.b(Cloth, [0.0, 0.14, 0.0], [0.095, 0.14, 0.03], 0.002, v3(0.45, 0.28, 0.06));
            patch(m, &[[-0.07, 0.04], [0.07, 0.04], [0.07, 0.14], [-0.07, 0.17]], 0.0308, PAPER);
            patch(m, &[[-0.08, 0.2], [0.08, 0.215], [0.08, 0.255], [-0.08, 0.24]], 0.0308, v3(0.4, 0.05, 0.03));
        }
        "knife_block" => {
            let q = Quat::from_rotation_x(-0.35);
            m.slab(Planks, v3(0.0, 0.11, 0.0), v3(0.05, 0.1, 0.055), 0.004, q, TEAK);
            for (x, z) in [(-0.028, -0.025), (0.0, -0.025), (0.028, -0.025), (-0.015, 0.02), (0.018, 0.02)] {
                m.slab(Plastic, v3(0.0, 0.11, 0.0) + q * v3(x, 0.14, z), v3(0.007, 0.045, 0.011), 0.004, q, BLACK);
            }
        }
        // ------------------------------------------------------------------ bathroom
        "toilet" => {
            let mut k = Clay::new(WHITE);
            k.k = 0.03;
            k.slab([0.0, 0.1, -0.02], [0.09, 0.1, 0.17], 0.04, I);
            k.ball([0.0, 0.32, 0.06], [0.18, 0.12, 0.25]).k(0.06);
            k.ball([0.0, 0.43, 0.07], [0.125, 0.1, 0.18]).cut().k(0.01);
            k.slab([0.0, 0.34, -0.22], [0.12, 0.09, 0.07], 0.03, I);
            k.mesh(m, 0.02, Plastic, &|_, c| c);
            // The seat, and the lid up.
            let ring: Vec<Vec3> = (0..=20).map(|i| i as f32 / 20.0 * TAU).map(|a| v3(a.cos() * 0.15, 0.425, 0.06 + a.sin() * 0.215)).collect();
            m.pipe(Plastic, &ring, 0.022, 8, WHITE * 0.8);
            m.slab(Plastic, v3(0.0, 0.62, -0.165), v3(0.17, 0.2, 0.011), 0.01, Quat::from_rotation_x(-0.12), WHITE * 0.8);
            m.b(Plastic, [0.0, 0.62, -0.26], [0.19, 0.19, 0.075], 0.02, WHITE);
            m.b(Plastic, [0.0, 0.82, -0.26], [0.197, 0.016, 0.081], 0.01, WHITE);
            m.cyl(Steel, [0.0, 0.835, -0.26], Y, 0.022, 0.008, CHROME);
        }
        "basin" => {
            let mut k = Clay::new(WHITE);
            k.k = 0.02;
            k.slab([0.0, 0.8, 0.0], [0.27, 0.075, 0.21], 0.05, I);
            k.ball([0.0, 0.89, 0.03], [0.2, 0.12, 0.14]).cut().k(0.015);
            k.cap([0.0, 0.0, -0.08], [0.0, 0.74, -0.08], 0.085, 0.07).k(0.05);
            k.mesh(m, 0.02, Plastic, &|_, c| c);
            m.rod(Steel, &[[0.0, 0.87, -0.15], [0.0, 0.97, -0.15], [0.0, 0.98, -0.12], [0.0, 0.96, -0.02]], 0.011, CHROME);
            for s in [-1.0, 1.0] {
                m.cyl(Steel, [s * 0.09, 0.87, -0.15], Y, 0.018, 0.04, CHROME);
            }
        }
        "bathtub" => {
            let mut k = Clay::new(WHITE);
            k.k = 0.01;
            k.slab([0.0, 0.28, 0.0], [0.79, 0.28, 0.355], 0.03, I);
            k.slab([0.0, 0.42, 0.0], [0.71, 0.28, 0.28], 0.12, I).cut().k(0.02);
            // A tide mark where the water stood.
            k.mesh(m, 0.03, Plastic, &|p, c| if p.y < 0.5 && p.x.abs() < 0.73 && p.z.abs() < 0.3 { c.lerp(v3(0.24, 0.17, 0.08), (0.9 - (p.y - 0.14) * 3.0).clamp(0.05, 0.8) * (0.6 + 0.6 * noise3(p * 9.0))) } else { c });
            m.rod(Steel, &[[-0.74, 0.55, 0.0], [-0.74, 0.68, 0.0], [-0.7, 0.7, 0.0], [-0.62, 0.68, 0.0]], 0.014, CHROME);
            for s in [-1.0, 1.0] {
                m.cyl(Steel, [-0.745, 0.55, s * 0.1], Y, 0.022, 0.05, CHROME);
            }
        }
        "mirror" => {
            m.b(Metal, [0.0, 0.0, 0.05], [0.24, 0.28, 0.05], 0.004, WHITE * 0.9);
            // Cracked across, and a piece has fallen out.
            m.geo.m(Gloss);
            for p in [&[[-0.23, -0.27], [0.05, -0.27], [-0.02, 0.0], [-0.23, 0.08]][..], &[[-0.23, 0.08], [-0.02, 0.0], [0.23, 0.12], [0.23, 0.27], [-0.23, 0.27]], &[[0.05, -0.27], [0.23, -0.27], [0.23, -0.12]]] {
                let tilt = r.range(-0.003, 0.003);
                let q: Vec<Vec3> = p.iter().map(|p| v3(p[0], p[1], 0.103 + p[0] * tilt * 4.0)).collect();
                m.geo.fan(&q, &vec![Vec2::ZERO; q.len()], v3(0.13, 0.15, 0.15));
            }
            m.bind(0);
        }
        "washing_machine" => {
            m.b(Metal, [0.0, 0.43, 0.0], [0.298, 0.415, 0.28], 0.012, WHITE);
            m.b(Plastic, [0.0, 0.79, 0.284], [0.29, 0.045, 0.006], 0.003, WHITE * 0.75);
            m.lathe(Plastic, v3(0.0, 0.43, 0.28), Z, &[[0.19, 0.0], [0.19, 0.02], [0.14, 0.035], [0.135, 0.02]], 26, WHITE * 0.6);
            m.lathe(Gloss, v3(0.0, 0.43, 0.28), Z, &[[0.137, 0.022], [0.08, 0.034], [0.0, 0.038]], 22, BLACK * 0.6);
            m.lathe(Plastic, v3(0.2, 0.79, 0.29), Z, &[[0.028, 0.0], [0.025, 0.02], [0.0, 0.022]], 14, BLACK * 3.0);
        }
        "towel_rail" => {
            m.rod(Steel, &[[-0.27, 0.2, 0.0], [-0.27, 0.2, 0.06], [0.27, 0.2, 0.06], [0.27, 0.2, 0.0]], 0.008, CHROME);
            let mut k = Clay::new(v3(0.3, 0.36, 0.38));
            k.rough = (0.012, v3(14.0, 5.0, 14.0));
            k.slab([-0.05, 0.0, 0.075], [0.15, 0.215, 0.02], 0.018, I);
            k.mesh(m, 0.018, Cloth, &|p, c| if (p.y + 0.14).abs() < 0.02 { c * 0.5 } else { c });
        }
        "toothbrushes" => {
            cup(m, Vec3::ZERO, 0.034, 0.09, v3(0.2, 0.32, 0.38));
            for (x, c) in [(-0.018, v3(0.45, 0.1, 0.08)), (0.02, v3(0.08, 0.2, 0.4))] {
                m.rod(Plastic, &[[-x * 0.6, 0.012, 0.0], [x * 1.6, 0.17, 0.008]], 0.005, c);
                m.b(Cloth, [x * 1.65, 0.172, 0.014], [0.006, 0.013, 0.008], 0.001, WHITE);
            }
        }
        "soap_bottle" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.033, 0.0], [0.035, 0.01], [0.034, 0.12], [0.014, 0.145], [0.013, 0.16], [0.0, 0.16]], 14, v3(0.12, 0.34, 0.27));
            m.b(Plastic, [0.012, 0.175, 0.0], [0.024, 0.006, 0.009], 0.003, WHITE);
            m.cyl(Plastic, [0.0, 0.155, 0.0], Y, 0.006, 0.02, WHITE);
        }
        "toilet_roll" => m.lathe(Cloth, Vec3::ZERO, Y, &[[0.02, 0.1], [0.02, 0.0], [0.055, 0.0], [0.055, 0.1], [0.02, 0.1]], 18, WHITE * 1.1),
        "towels" => {
            for (i, c) in [v3(0.32, 0.36, 0.3), v3(0.42, 0.3, 0.26), v3(0.45, 0.43, 0.37)].into_iter().enumerate() {
                let mut k = Clay::new(c);
                k.rough = (0.01, v3(16.0, 16.0, 16.0));
                k.slab([r.range(-0.01, 0.01), 0.032 + i as f32 * 0.06, 0.0], [0.15, 0.03, 0.11], 0.028, Quat::from_rotation_y(r.range(-0.08, 0.08)));
                k.mesh(m, 0.018, Cloth, &|_, c| c);
            }
        }
        // ------------------------------------------------------------------ bedroom
        "wardrobe" => {
            m.b(Planks, [0.0, 0.05, 0.0], [0.48, 0.05, 0.25], 0.004, TEAK * 0.7);
            for s in [-1.0, 1.0] {
                m.b(Planks, [s * 0.485, 1.0, 0.0], [0.013, 0.9, 0.27], 0.003, TEAK);
            }
            m.b(Planks, [0.0, 1.915, 0.005], [0.515, 0.02, 0.29], 0.006, TEAK * 1.1);
            m.b(Planks, [0.0, 0.11, 0.0], [0.472, 0.012, 0.27], 0.002, TEAK * 0.7);
            m.b(Planks, [0.0, 1.0, -0.265], [0.472, 0.9, 0.005], 0.001, TEAK * 0.5);
            m.rod(Steel, &[[-0.47, 1.75, 0.0], [0.47, 1.75, 0.0]], 0.01, CHROME);
            for (i, c) in [v3(0.1, 0.12, 0.2), v3(0.3, 0.1, 0.08), v3(0.3, 0.28, 0.2), v3(0.08, 0.14, 0.1), v3(0.18, 0.16, 0.16)].into_iter().enumerate() {
                let x = 0.02 + i as f32 * 0.085;
                let mut k = Clay::new(c);
                k.rough = (0.02, v3(12.0, 4.0, 12.0));
                k.slab([x, 1.28, 0.0], [0.028, 0.38 - 0.05 * (i % 3) as f32, 0.19], 0.025, I);
                k.mesh(m, 0.03, Cloth, &|_, c| c);
            }
            front(m, [-0.242, 1.01, 0.28], [0.24, 0.88], 0.001, TEAK * 1.15);
            front(m, [0.242, 1.01, 0.28], [0.24, 0.88], -0.55, TEAK * 1.15);
        }
        "drawers" => {
            m.b(Planks, [0.0, 0.44, -0.01], [0.4, 0.38, 0.2], 0.005, PINE * 0.8);
            m.b(Planks, [0.0, 0.835, 0.0], [0.42, 0.015, 0.225], 0.005, PINE);
            m.b(Planks, [0.0, 0.03, -0.01], [0.39, 0.03, 0.19], 0.002, PINE * 0.6);
            for i in 0..4 {
                let (y, z) = (0.15 + i as f32 * 0.19, if i == 2 { 0.28 } else { 0.2 });
                m.b(Planks, [0.0, y, z], [0.385, 0.088, 0.009], 0.004, PINE);
                for s in [-1.0, 1.0] {
                    knob(m, s * 0.2, y, z + 0.009);
                }
            }
            // One has been pulled out.
            for s in [-1.0, 1.0] {
                m.b(Planks, [s * 0.37, 0.52, 0.23], [0.006, 0.07, 0.05], 0.001, PINE * 0.7);
            }
            m.b(Cloth, [0.0, 0.54, 0.23], [0.36, 0.05, 0.04], 0.01, v3(0.36, 0.33, 0.3));
        }
        "nightstand" => {
            m.b(Planks, [0.0, 0.49, 0.0], [0.22, 0.012, 0.19], 0.004, TEAK * 1.1);
            m.b(Planks, [0.0, 0.41, -0.005], [0.2, 0.07, 0.175], 0.003, TEAK * 0.8);
            m.b(Planks, [0.0, 0.41, 0.172], [0.19, 0.058, 0.008], 0.003, TEAK);
            knob(m, 0.0, 0.41, 0.18);
            m.b(Planks, [0.0, 0.14, 0.0], [0.19, 0.01, 0.165], 0.002, TEAK);
            for x in [-0.19, 0.19] {
                for z in [-0.165, 0.155] {
                    m.b(Planks, [x, 0.17, z], [0.013, 0.17, 0.013], 0.002, TEAK * 0.8);
                }
            }
        }
        "double_bed" => {
            m.b(Planks, [0.0, 0.5, -0.98], [0.76, 0.5, 0.02], 0.01, TEAK);
            m.b(Planks, [0.0, 0.22, 0.98], [0.76, 0.22, 0.018], 0.01, TEAK);
            for s in [-1.0, 1.0] {
                m.b(Planks, [s * 0.745, 0.25, 0.0], [0.014, 0.09, 0.96], 0.004, TEAK * 0.9);
            }
            let mut k = Clay::new(v3(0.4, 0.38, 0.32));
            k.rough = (0.012, v3(7.0, 7.0, 7.0));
            k.slab([0.0, 0.34, 0.0], [0.725, 0.11, 0.95], 0.05, I);
            k.mesh(m, 0.045, Cloth, &|p, c| c.lerp(v3(0.2, 0.14, 0.07), (noise3(p * 3.0) - 0.55).clamp(0.0, 0.3) * 2.0));
            for (x, t) in [(-0.36, 0.05), (0.33, -0.3)] {
                let mut k = Clay::new(WHITE * 0.85);
                k.rough = (0.012, v3(9.0, 9.0, 9.0));
                k.slab([x, 0.5, -0.7], [0.29, 0.065, 0.19], 0.06, Quat::from_rotation_y(t));
                k.mesh(m, 0.026, Cloth, &|_, c| c);
            }
            // The covers thrown back to one side.
            let mut k = Clay::new(v3(0.12, 0.17, 0.24));
            k.rough = (0.035, v3(5.0, 5.0, 5.0));
            k.slab([-0.2, 0.47, 0.35], [0.56, 0.04, 0.56], 0.035, Quat::from_rotation_y(0.12));
            k.slab([-0.7, 0.33, 0.3], [0.05, 0.16, 0.5], 0.04, I);
            k.ball([0.1, 0.51, -0.12], [0.35, 0.075, 0.14]).k(0.05);
            k.mesh(m, 0.034, Cloth, &|p, c| if ((p.x * 5.0).fract().abs() < 0.12) || ((p.z * 5.0).fract().abs() < 0.12) { c * 1.9 } else { c });
        }
        "laundry" => heap(m, r, 0.3, 5, &[v3(0.13, 0.16, 0.24), v3(0.38, 0.35, 0.29), v3(0.3, 0.09, 0.07), v3(0.12, 0.16, 0.11)]),
        "teddy" => {
            let mut k = Clay::new(v3(0.3, 0.19, 0.09));
            k.k = 0.012;
            k.ball([0.0, 0.09, 0.0], [0.07, 0.085, 0.06]);
            k.ball([0.0, 0.21, 0.01], [0.055, 0.052, 0.05]);
            k.ball([0.0, 0.198, 0.055], [0.024, 0.02, 0.02]).col(v3(0.42, 0.32, 0.19));
            for s in [-1.0, 1.0] {
                k.ball([s * 0.045, 0.255, 0.0], [0.02, 0.02, 0.012]);
                k.cap([s * 0.05, 0.14, 0.01], [s * 0.1, 0.08, 0.05], 0.024, 0.024);
                k.cap([s * 0.04, 0.035, 0.03], [s * 0.065, 0.03, 0.12], 0.03, 0.028);
            }
            k.mesh(m, 0.009, Fur, &|_, c| c);
            for s in [-1.0, 1.0] {
                m.lathe(Gloss, v3(s * 0.02, 0.222, 0.055), Z, &[[0.007, 0.0], [0.005, 0.005], [0.0, 0.006]], 8, BLACK);
            }
        }
        "blocks" => {
            for i in 0..9 {
                let c = [v3(0.42, 0.07, 0.04), v3(0.06, 0.16, 0.4), v3(0.45, 0.34, 0.05), v3(0.07, 0.28, 0.1), PINE][i % 5];
                let p = if i == 8 { v3(0.0, 0.066, 0.0) } else { v3(r.range(-0.22, 0.22), 0.022, r.range(-0.22, 0.22)) };
                m.slab(Planks, if i == 7 { v3(0.0, 0.022, 0.0) } else { p }, Vec3::splat(0.022), 0.003, Quat::from_rotation_y(r.range(0.0, 1.5)), c);
            }
        }
        // ------------------------------------------------------------------ living room
        "sideboard" => {
            m.b(Planks, [0.0, 0.35, 0.0], [0.79, 0.19, 0.2], 0.005, TEAK * 0.8);
            m.b(Planks, [0.0, 0.55, 0.0], [0.8, 0.013, 0.215], 0.004, TEAK * 1.15);
            for (i, x) in [-0.53, 0.0, 0.53].into_iter().enumerate() {
                front(m, [x, 0.35, 0.21], [0.26, 0.178], if i == 2 { -0.4 } else { 0.001 }, TEAK * 1.05);
            }
            for x in [-0.7, 0.7] {
                for z in [-0.15, 0.15] {
                    m.rod(Planks, &[[x * 1.03, 0.0, z * 1.15], [x, 0.17, z]], 0.014, TEAK * 0.7);
                }
            }
        }
        "radiator" => {
            for i in 0..9 {
                m.b(Metal, [-0.44 + i as f32 * 0.11, 0.37, 0.055], [0.045, 0.27, 0.03], 0.012, WHITE * 0.85);
            }
            for y in [0.15, 0.59] {
                m.rod(Metal, &[[-0.5, y, 0.05], [0.5, y, 0.05]], 0.018, WHITE * 0.8);
            }
            m.rod(Metal, &[[0.5, 0.15, 0.05], [0.54, 0.15, 0.05], [0.54, 0.0, 0.05]], 0.011, WHITE * 0.8);
            m.cyl(Plastic, [0.5, 0.59, 0.05], X, 0.022, 0.06, WHITE * 0.6);
        }
        "floor_lamp" => {
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.0], [0.14, 0.0], [0.14, 0.015], [0.02, 0.03]], 20, BLACK * 2.0);
            m.rod(Steel, &[[0.0, 0.02, 0.0], [0.0, 1.4, 0.0]], 0.011, v3(0.35, 0.25, 0.1));
            shade(m, 1.33, 0.2, 0.13, 0.26);
        }
        "table_lamp" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.06, 0.0], [0.065, 0.02], [0.05, 0.1], [0.018, 0.17], [0.012, 0.2], [0.0, 0.2]], 16, v3(0.13, 0.25, 0.26));
            shade(m, 0.18, 0.12, 0.075, 0.16);
        }
        // Hangs down from the origin.
        "pendant" => {
            m.rod(Plastic, &[[0.0, 0.0, 0.0], [0.0, -0.55, 0.0]], 0.004, BLACK);
            m.cyl(Plastic, [0.0, -0.03, 0.0], Y, 0.045, 0.03, WHITE);
            m.lathe(Metal, v3(0.0, -0.78, 0.0), Y, &[[0.2, 0.0], [0.17, 0.1], [0.06, 0.2], [0.02, 0.24], [0.0, 0.24]], 24, v3(0.4, 0.2, 0.06));
            m.lathe(Metal, v3(0.0, -0.78, 0.0), Y, &[[0.0, 0.225], [0.055, 0.19], [0.165, 0.095], [0.196, 0.0], [0.2, 0.0]], 24, WHITE);
            m.lathe(Plastic, v3(0.0, -0.73, 0.0), Y, &[[0.0, 0.0], [0.028, 0.018], [0.03, 0.04], [0.014, 0.085], [0.0, 0.1]], 12, WHITE);
        }
        "rug" | "runner" => {
            let (w, d): (f32, f32) = if name == "rug" { (1.0, 0.7) } else { (0.33, 0.85) };
            let (a, b, c) = (v3(0.25, 0.05, 0.04), v3(0.4, 0.33, 0.22), v3(0.06, 0.08, 0.14));
            for (k, (s, col)) in [(1.0, b), (0.93, a), (0.76, c), (0.7, b), (0.67, a)].into_iter().enumerate() {
                let (x, z) = (w - (1.0 - s) * d.min(w), d - (1.0 - s) * d.min(w));
                m.geo.m(Knit);
                let y = 0.012 + k as f32 * 0.0006;
                m.geo.fan(&[v3(-x, y, z), v3(x, y, z), v3(x, y, -z), v3(-x, y, -z)], &[Vec2::new(-x, z), Vec2::new(x, z), Vec2::new(x, -z), Vec2::new(-x, -z)], col);
            }
            let n = (d / 0.14) as i32;
            for i in -n / 2..=n / 2 {
                m.geo.m(Knit);
                let (z, s, y) = (i as f32 * 0.21, 0.07, 0.0152);
                if z.abs() < d * 0.6 {
                    m.geo.fan(&[v3(-s, y, z), v3(0.0, y, z + s), v3(s, y, z), v3(0.0, y, z - s)], &[Vec2::ZERO; 4], if i % 2 == 0 { b } else { c });
                }
            }
            m.bind(0);
        }
        "painting" => {
            frame(m, 0.42, 0.31, 0.045, v3(0.34, 0.24, 0.08));
            // Esja over the bay.
            patch(m, &[[-0.38, -0.27], [0.38, -0.27], [0.38, 0.27], [-0.38, 0.27]], 0.006, v3(0.3, 0.36, 0.4));
            patch(m, &[[-0.38, -0.05], [0.38, -0.05], [0.38, 0.06], [0.2, 0.12], [0.02, 0.1], [-0.16, 0.13], [-0.38, 0.02]], 0.0065, v3(0.12, 0.16, 0.22));
            patch(m, &[[0.12, 0.1], [0.24, 0.085], [0.2, 0.12]], 0.007, WHITE);
            patch(m, &[[-0.22, 0.09], [-0.1, 0.1], [-0.16, 0.13]], 0.007, WHITE);
            patch(m, &[[-0.38, -0.27], [0.38, -0.27], [0.38, -0.05], [-0.38, -0.05]], 0.007, v3(0.1, 0.17, 0.22));
            patch(m, &[[-0.38, -0.27], [0.1, -0.27], [-0.12, -0.17], [-0.38, -0.13]], 0.0075, v3(0.17, 0.17, 0.07));
            m.bind(0);
        }
        "portrait" => {
            frame(m, 0.2, 0.27, 0.03, TEAK * 0.6);
            patch(m, &[[-0.175, -0.245], [0.175, -0.245], [0.175, 0.245], [-0.175, 0.245]], 0.006, v3(0.13, 0.1, 0.07));
            patch(m, &[[-0.15, -0.245], [0.15, -0.245], [0.12, -0.08], [0.03, -0.03], [-0.03, -0.03], [-0.12, -0.08]], 0.0065, v3(0.04, 0.04, 0.05));
            let oval = |rx: f32, ry: f32, y: f32| (0..12).map(|i| i as f32 / 12.0 * TAU).map(|a| [a.cos() * rx, y + a.sin() * ry]).collect::<Vec<_>>();
            patch(m, &oval(0.072, 0.09, 0.075), 0.007, v3(0.14, 0.1, 0.06));
            patch(m, &oval(0.055, 0.075, 0.05), 0.0075, v3(0.42, 0.3, 0.21));
            m.bind(0);
        }
        "photo" | "photo_stand" => {
            let up = if name == "photo" { 0.0 } else { 0.105 };
            let k = m.geo.v.len();
            frame(m, 0.075, 0.1, 0.014, BLACK * 2.0);
            patch(m, &[[-0.063, -0.088], [0.063, -0.088], [0.063, 0.088], [-0.063, 0.088]], 0.006, v3(0.36, 0.32, 0.24));
            for (x, h) in [(-0.028, 0.0), (0.005, 0.025), (0.034, -0.012)] {
                patch(m, &[[x - 0.017, -0.075], [x + 0.017, -0.075], [x + 0.013, h], [x - 0.013, h]], 0.0065, v3(0.1, 0.08, 0.06));
                patch(m, &[[x - 0.008, h + 0.002], [x + 0.008, h + 0.002], [x + 0.008, h + 0.022], [x - 0.008, h + 0.022]], 0.0065, v3(0.33, 0.24, 0.17));
            }
            m.geo.v[k..].iter_mut().for_each(|v| v.pos[1] += up);
            if up > 0.0 {
                m.slab(Planks, v3(0.0, 0.05, -0.03), v3(0.012, 0.058, 0.002), 0.0, Quat::from_rotation_x(0.5), BLACK * 2.0);
            }
            m.bind(0);
        }
        "wall_clock" => {
            m.lathe(Plastic, Vec3::ZERO, Z, &[[0.14, 0.0], [0.145, 0.03], [0.13, 0.035], [0.128, 0.02]], 26, v3(0.3, 0.08, 0.04));
            m.lathe(Cloth, v3(0.0, 0.0, 0.018), Z, &[[0.13, 0.0], [0.0, 0.0005]], 26, WHITE * 1.1);
            for i in 0..12 {
                let q = Quat::from_rotation_z(i as f32 / 12.0 * TAU);
                m.slab(Paint, q * v3(0.0, 0.108, 0.02), v3(0.003, 0.012, 0.001), 0.0, q, BLACK);
            }
            // It stopped when everything did.
            for (a, l, w) in [(-0.35f32, 0.055, 0.005), (2.2, 0.09, 0.0035)] {
                let q = Quat::from_rotation_z(-a);
                m.slab(Paint, q * v3(0.0, l * 0.8, 0.022), v3(w, l, 0.001), 0.0, q, BLACK);
            }
        }
        "coat_rack" => {
            m.b(Planks, [0.0, 0.0, 0.012], [0.45, 0.05, 0.012], 0.004, TEAK);
            for i in 0..5 {
                let x = -0.36 + i as f32 * 0.18;
                m.rod(Steel, &[[x, -0.01, 0.02], [x, -0.02, 0.07], [x, 0.02, 0.085]], 0.006, CHROME * 0.6);
            }
            for (x, l, w, c) in [(-0.36, 0.5, 0.15, v3(0.07, 0.1, 0.17)), (0.0, 0.42, 0.14, v3(0.33, 0.24, 0.06)), (0.18, 0.28, 0.05, v3(0.35, 0.08, 0.06))] {
                let mut k = Clay::new(c);
                k.rough = (0.022, v3(13.0, 3.0, 13.0));
                k.cap([x, 0.0, 0.07], [x, -l * 0.35, 0.07], 0.03, w * 0.6).s(1.0, 1.0, 0.5).k(0.05);
                k.slab([x, -l * 0.95, 0.07], [w, l * 0.7, 0.045], 0.04, I).k(0.06);
                k.mesh(m, 0.028, Cloth, &|_, c| c);
            }
        }
        "umbrella_stand" => {
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.0], [0.11, 0.0], [0.11, 0.45], [0.1, 0.45], [0.1, 0.02], [0.0, 0.02]], 20, v3(0.1, 0.16, 0.13));
            m.lathe(Cloth, v3(0.03, 0.05, 0.0), v3(0.08, 1.0, 0.02), &[[0.0, 0.0], [0.03, 0.2], [0.035, 0.45], [0.012, 0.62]], 9, BLACK * 1.5);
            m.rod(Planks, &[[0.08, 0.64, 0.012], [0.095, 0.78, 0.016], [0.07, 0.82, 0.016], [0.05, 0.78, 0.016]], 0.011, TEAK);
        }
        // One side of a pair, hanging from the origin and torn at the foot. A metre wide drawn, bunched to a third.
        "curtain" => {
            open.geo.m(Paint);
            let (n, h) = (22, 7);
            let col = v3(0.4, 0.33, 0.2);
            let base = open.geo.v.len() as u32;
            for j in 0..=h {
                for i in 0..=n {
                    let (x, t) = (i as f32 / n as f32, j as f32 / h as f32);
                    let long = 1.5 - 0.35 * noise3(v3(x * 7.0, 3.0, 0.0)) - if i % 7 == 3 { 0.2 } else { 0.0 };
                    let a = x * 22.0;
                    let wave = a.sin() * (0.025 + 0.015 * t);
                    let p = v3((x - 0.5) * 0.36, -long * t, 0.05 + wave);
                    let nor = v3(-a.cos() * 0.9, 0.0, 1.0).normalize();
                    open.geo.vert(p, nor, X, Vec2::ZERO, col * (0.72 + 0.25 * a.sin()) * (1.0 - 0.4 * t * noise3(p * 6.0)));
                }
            }
            for j in 0..h as u32 {
                for i in 0..n as u32 {
                    let a = base + j * (n as u32 + 1) + i;
                    let b = a + n as u32 + 1;
                    open.geo.idx.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
            open.bind(0);
        }
        "house_plant" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.12, 0.0], [0.17, 0.28], [0.155, 0.28], [0.15, 0.24], [0.0, 0.245]], 20, v3(0.33, 0.14, 0.07));
            dead(m, open, r, 0.24, 0.85, 7);
            open.bind(0);
        }
        "pot_plant" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.045, 0.0], [0.06, 0.1], [0.053, 0.1], [0.05, 0.085], [0.0, 0.087]], 14, v3(0.33, 0.14, 0.07));
            dead(m, open, r, 0.085, 0.2, 5);
            open.bind(0);
        }
        "vase" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.04, 0.0], [0.065, 0.07], [0.055, 0.14], [0.025, 0.19], [0.032, 0.22], [0.027, 0.22], [0.0, 0.15]], 18, v3(0.1, 0.2, 0.3));
            dead(m, open, r, 0.16, 0.3, 4);
            open.bind(0);
        }
        "books_row" => {
            let mut x = -0.16;
            while x < 0.15 {
                let (w, h) = (r.range(0.012, 0.024), r.range(0.09, 0.13));
                book(m, v3(x + w, h, 0.0), v3(h, w, 0.075), Quat::from_rotation_z(PI / 2.0) * Quat::from_rotation_y(PI / 2.0) * Quat::from_rotation_x(0.0), *r.pick(&SPINES));
                x += w * 2.0 + 0.002;
            }
        }
        "books_pile" => {
            let mut y = 0.0;
            for _ in 0..5 {
                let h = r.range(0.01, 0.022);
                book(m, v3(r.range(-0.01, 0.01), y + h, r.range(-0.01, 0.01)), v3(r.range(0.07, 0.085), h, r.range(0.1, 0.125)), Quat::from_rotation_y(r.range(-0.35, 0.35)), *r.pick(&SPINES));
                y += h * 2.0 + 0.002;
            }
        }
        "open_book" => {
            m.b(Cloth, [0.0, 0.003, 0.0], [0.15, 0.002, 0.105], 0.001, SPINES[0]);
            for s in [-1.0, 1.0] {
                m.slab(Paper, v3(s * 0.072, 0.012, 0.0), v3(0.071, 0.006, 0.1), 0.003, Quat::from_rotation_z(s * -0.06), PAPER);
                for i in 0..9 {
                    m.slab(Paint, v3(s * 0.072, 0.0186, -0.075 + i as f32 * 0.018), v3(0.05, 0.0003, 0.002), 0.0, Quat::from_rotation_z(s * -0.06), BLACK * 4.0);
                }
            }
        }
        "magazines" => {
            for (i, c) in [v3(0.35, 0.07, 0.05), v3(0.08, 0.2, 0.3), v3(0.42, 0.34, 0.08), v3(0.4, 0.38, 0.33)].into_iter().enumerate() {
                let q = Quat::from_rotation_y(i as f32 * 0.35 - 0.4);
                let o = v3(i as f32 * 0.02, 0.004 + i as f32 * 0.007, 0.0);
                m.slab(Cloth, o, v3(0.105, 0.003, 0.14), 0.001, q, c);
                m.slab(Cloth, o + q * v3(0.0, 0.0034, 0.03), v3(0.08, 0.0004, 0.07), 0.0, q, c * 0.5 + PAPER * 0.3);
            }
        }
        "papers" => {
            for i in 0..7 {
                let q = Quat::from_rotation_y(r.range(0.0, PI)) * Quat::from_rotation_x(r.range(-0.03, 0.03));
                m.slab(Paper, v3(r.range(-0.3, 0.3), 0.006 + i as f32 * 0.0015, r.range(-0.3, 0.3)), v3(0.105, 0.0005, 0.148), 0.0, q, PAPER * r.range(0.7, 1.0));
            }
        }
        "candle" => {
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.0], [0.05, 0.0], [0.055, 0.012], [0.02, 0.008], [0.017, 0.025]], 14, v3(0.35, 0.25, 0.1));
            m.lathe(Plastic, Y * 0.01, Y, &[[0.014, 0.0], [0.013, 0.07], [0.008, 0.078], [0.0, 0.074]], 10, WHITE * 1.2);
            m.rod(Paint, &[[0.0, 0.08, 0.0], [0.002, 0.092, 0.0]], 0.0015, BLACK);
        }
        "telephone" => {
            let c = v3(0.3, 0.05, 0.03);
            let mut k = Clay::new(c);
            k.slab([0.0, 0.035, 0.0], [0.1, 0.035, 0.1], 0.025, Quat::from_rotation_x(0.12));
            k.slab([0.0, 0.075, -0.05], [0.04, 0.025, 0.025], 0.012, I).k(0.02);
            k.mesh(m, 0.012, Plastic, &|_, c| c);
            m.lathe(Plastic, v3(0.0, 0.066, 0.03), v3(0.0, 1.0, 0.13), &[[0.055, 0.0], [0.052, 0.008], [0.018, 0.009], [0.0, 0.01]], 20, WHITE);
            for i in 0..10 {
                let a = i as f32 * 0.52 - 0.6;
                m.lathe(Paint, v3(a.cos() * 0.038, 0.0758 - a.sin() * 0.005, 0.031 + a.sin() * 0.038), v3(0.0, 1.0, 0.13), &[[0.0075, 0.0], [0.0, 0.0008]], 8, BLACK);
            }
            m.rod(Plastic, &[[-0.1, 0.09, -0.05], [-0.085, 0.115, -0.05], [0.085, 0.115, -0.05], [0.1, 0.09, -0.05]], 0.014, c);
            for s in [-1.0, 1.0] {
                m.cyl(Plastic, [s * 0.1, 0.078, -0.05], Y, 0.028, 0.025, c);
            }
        }
        // ------------------------------------------------------------------ what thirty years have done
        "broken_plate" => {
            for i in 0..7 {
                let (a, s) = (i as f32 * 0.9 + r.range(-0.2, 0.2), r.range(0.03, 0.06));
                let o = v3(a.cos(), 0.0, a.sin()) * r.range(0.04, 0.2) + Y * 0.007;
                shard(m, r, o, s, Plastic, WHITE);
            }
        }
        "glass_shards" => {
            for _ in 0..16 {
                let (a, s) = (r.range(0.0, TAU), r.range(0.012, 0.05));
                let o = v3(a.cos(), 0.0, a.sin()) * r.range(0.0, 0.35) + Y * 0.005;
                shard(m, r, o, s, Gloss, v3(0.12, 0.16, 0.15));
            }
        }
        "plaster_bits" => {
            for _ in 0..14 {
                let (a, s) = (r.range(0.0, TAU), r.range(0.015, 0.075));
                let q = Quat::from_euler(EulerRot::YXZ, r.range(0.0, TAU), r.range(-0.15, 0.15), r.range(-0.15, 0.15));
                m.slab(Concrete, v3(a.cos(), 0.0, a.sin()) * r.range(0.0, 0.42) + Y * 0.012, v3(s, 0.009, s * r.range(0.4, 0.9)), 0.003, q, v3(0.42, 0.4, 0.35));
            }
        }
        "broom" => {
            m.rod(Planks, &[[0.0, 0.12, 0.0], [0.0, 1.35, 0.0]], 0.012, PINE);
            m.b(Planks, [0.0, 0.12, 0.0], [0.15, 0.018, 0.024], 0.006, TEAK);
            bristles(m, v3(0.0, 0.055, 0.0), v3(0.15, 0.05, 0.028), v3(0.32, 0.24, 0.1));
        }
        _ => return false,
    }
    true
}
fn plate(m: &mut Rigged, o: Vec3, col: Vec3) {
    m.lathe(Plastic, o, Y, &[[0.0, 0.0], [0.065, 0.0], [0.07, 0.004], [0.11, 0.014], [0.108, 0.017], [0.07, 0.008], [0.0, 0.006]], 22, col);
}
/// Lampshade, open above and below.
fn shade(m: &mut Rigged, y: f32, wide: f32, top: f32, h: f32) {
    m.lathe(Cloth, Y * y, Y, &[[wide, 0.0], [top, h], [top - 0.004, h], [wide - 0.004, 0.0], [wide, 0.0]], 22, v3(0.42, 0.34, 0.2));
}
fn shard(m: &mut Rigged, r: &mut Rng, o: Vec3, s: f32, mat: crate::geo::Mat, col: Vec3) {
    let turn = r.range(0.0, TAU);
    let p: Vec<Vec3> = [0.0f32, 1.9, 4.0].iter().map(|a| a + turn).map(|a| o + v3(a.cos(), 0.0, a.sin()) * s * r.range(0.6, 1.2) + Y * r.range(0.0, 0.004)).collect();
    m.geo.m(mat);
    m.geo.fan(&[p[0], p[2], p[1]], &[Vec2::ZERO; 3], col);
    m.bind(0);
}
