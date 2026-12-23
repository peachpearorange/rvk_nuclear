//! Models of what stands about in shops and offices, made in the same way as those in homeware.rs.
use crate::city::Rng;
use crate::geo::Mat::*;
use crate::gfx::Rigged;
use crate::homeware::*;
use crate::models::*;
use crate::prelude::*;
use crate::sculpt::*;
use std::f32::consts::{PI, TAU};

const GREY: Vec3 = v3(0.27, 0.28, 0.28);
const BEIGE: Vec3 = v3(0.42, 0.39, 0.31);
const LAMINATE: Vec3 = v3(0.38, 0.3, 0.2);
const RED: Vec3 = v3(0.4, 0.05, 0.04);
const CLOTHES: [Vec3; 7] = [v3(0.08, 0.1, 0.17), v3(0.33, 0.09, 0.07), v3(0.36, 0.33, 0.26), v3(0.07, 0.14, 0.1), v3(0.34, 0.24, 0.06), v3(0.05, 0.05, 0.055), v3(0.2, 0.16, 0.24)];

#[cfg(test)]
pub const ALL: [&str; 31] = [
    "gondola", "shop_counter", "cash_register", "clothes_rail", "mannequin", "shoes", "shopping_basket", "shopping_trolley", "drinks_cooler", "display_case", "sale_poster", "carton", "flour_bag", "bar_stool", "salon_chair", "folded_clothes",
    "record_bin", "swivel_chair", "filing_cabinet", "typewriter", "paper_tray", "whiteboard", "copier", "water_cooler", "meeting_table", "partition", "binders_row", "notice_board", "coffee_machine", "wastebasket", "calendar",
];

/// Letters on a wall sign, of boards: only the few that are needed.
fn letters(m: &mut Rigged, text: &str, at: Vec3, h: f32, col: Vec3) {
    let w = h * 0.55;
    let wide = text.len() as f32 * w * 1.35 - w * 0.35;
    for (i, c) in text.chars().enumerate() {
        let o = at + X * (i as f32 * w * 1.35 - wide / 2.0) - Y * h / 2.0;
        let lines: &[[f32; 4]] = match c {
            'U' => &[[0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [1.0, 0.0, 1.0, 1.0]],
            'T' => &[[0.0, 1.0, 1.0, 1.0], [0.5, 1.0, 0.5, 0.0]],
            'S' => &[[1.0, 1.0, 0.0, 1.0], [0.0, 1.0, 0.0, 0.5], [0.0, 0.5, 1.0, 0.5], [1.0, 0.5, 1.0, 0.0], [1.0, 0.0, 0.0, 0.0]],
            'A' => &[[0.0, 0.0, 0.5, 1.0], [0.5, 1.0, 1.0, 0.0], [0.22, 0.4, 0.78, 0.4]],
            _ => &[[0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
        };
        for l in lines {
            let (a, b) = (o + v3(l[0] * w, l[1] * h, 0.0), o + v3(l[2] * w, l[3] * h, 0.0));
            m.slab(Paint, (a + b) / 2.0, v3(a.distance(b) / 2.0 + h * 0.05, h * 0.06, 0.001), 0.0, Quat::from_rotation_z((b.y - a.y).atan2(b.x - a.x)), col);
        }
    }
}
/// A foot with five arms on castors, and the post in the middle.
fn star(m: &mut Rigged, r: f32, high: f32) {
    for i in 0..5 {
        let q = Quat::from_rotation_y(i as f32 / 5.0 * TAU + 0.3);
        m.slab(Plastic, q * v3(r / 2.0, 0.075, 0.0), v3(r / 2.0, 0.014, 0.02), 0.006, q, BLACK);
        m.cyl(Plastic, (q * v3(r - 0.01, 0.028, -0.012)).to_array(), q * Z, 0.027, 0.024, BLACK);
    }
    m.cyl(Steel, [0.0, 0.06, 0.0], Y, 0.022, high - 0.06, CHROME);
}

pub fn piece(name: &str, m: &mut Rigged) -> bool {
    let r = &mut Rng::new(name.len() as u64 * 53 + name.as_bytes()[0] as u64 * 7 + name.as_bytes()[1] as u64);
    match name {
        // ------------------------------------------------------------------ shops
        "gondola" => {
            m.b(Metal, [0.0, 0.05, 0.0], [0.6, 0.05, 0.18], 0.004, GREY * 0.6);
            m.b(Plastic, [0.0, 0.78, -0.175], [0.59, 0.7, 0.006], 0.002, BEIGE * 1.1);
            for x in [-0.59, 0.59] {
                m.b(Metal, [x, 0.77, -0.165], [0.012, 0.72, 0.02], 0.003, GREY);
            }
            for i in 0..4 {
                let y = 0.13 + i as f32 * 0.36;
                let deep = if i == 0 { 0.18 } else { 0.155 };
                m.b(Plastic, [0.0, y, deep - 0.175], [0.585, 0.01, deep], 0.003, BEIGE * 1.1);
                // Price strip, with some of the tickets left.
                m.b(Plastic, [0.0, y - 0.004, deep * 2.0 - 0.17], [0.585, 0.019, 0.004], 0.001, RED);
                for _ in 0..4 {
                    m.b(Paint, [r.range(-0.53, 0.53), y - 0.004, deep * 2.0 - 0.1645], [0.022, 0.014, 0.001], 0.0, WHITE);
                }
            }
        }
        "shop_counter" => {
            m.b(Planks, [0.0, 0.46, 0.02], [0.78, 0.4, 0.25], 0.005, LAMINATE);
            m.b(Planks, [0.0, 0.03, 0.0], [0.75, 0.03, 0.23], 0.002, BLACK);
            m.b(Plastic, [0.0, 0.9, 0.0], [0.82, 0.02, 0.31], 0.006, GREY * 0.9);
            for x in [-0.52, 0.0, 0.52] {
                m.b(Planks, [x, 0.46, 0.275], [0.245, 0.36, 0.008], 0.004, LAMINATE * 0.75);
            }
            m.b(Steel, [0.0, 0.12, 0.29], [0.78, 0.045, 0.004], 0.002, CHROME);
        }
        "cash_register" => {
            m.b(Metal, [0.0, 0.055, 0.0], [0.19, 0.055, 0.2], 0.008, GREY);
            // The drawer hangs open, empty.
            m.b(Metal, [0.0, 0.05, 0.25], [0.175, 0.008, 0.1], 0.002, GREY * 0.7);
            for x in [-0.17, -0.085, 0.0, 0.085, 0.17] {
                m.b(Metal, [x, 0.07, 0.26], [0.003, 0.022, 0.09], 0.001, GREY * 0.8);
            }
            m.b(Metal, [0.0, 0.068, 0.35], [0.185, 0.04, 0.008], 0.003, GREY);
            m.slab(Plastic, v3(0.0, 0.155, 0.0), v3(0.17, 0.045, 0.16), 0.012, Quat::from_rotation_x(0.3), BEIGE);
            let q = Quat::from_rotation_x(0.3);
            for i in 0..5 {
                for k in 0..4 {
                    let c = if i == 4 { RED } else { WHITE };
                    m.slab(Plastic, v3(0.0, 0.155, 0.0) + q * v3(-0.11 + i as f32 * 0.045, 0.05, -0.02 + k as f32 * 0.04), v3(0.016, 0.008, 0.014), 0.003, q, c);
                }
            }
            m.b(Plastic, [0.0, 0.27, -0.12], [0.12, 0.045, 0.03], 0.008, BEIGE);
            m.b(Gloss, [0.0, 0.27, -0.089], [0.1, 0.028, 0.002], 0.001, BLACK);
        }
        "clothes_rail" => {
            for x in [-0.7, 0.7] {
                m.rod(Steel, &[[x, 0.05, -0.24], [x, 0.07, 0.0], [x, 0.05, 0.24]], 0.014, CHROME);
                m.rod(Steel, &[[x, 0.07, 0.0], [x, 1.42, 0.0]], 0.014, CHROME);
                for z in [-0.23, 0.23] {
                    m.cyl(Plastic, [x - 0.01, 0.028, z], X, 0.027, 0.02, BLACK);
                }
            }
            m.rod(Steel, &[[-0.7, 1.42, 0.0], [0.7, 1.42, 0.0]], 0.014, CHROME);
            m.rod(Steel, &[[-0.7, 0.13, 0.0], [0.7, 0.13, 0.0]], 0.01, CHROME);
            let mut x = -0.6;
            while x < 0.62 {
                let col = *r.pick(&CLOTHES);
                m.rod(Steel, &[[x, 1.44, 0.0], [x, 1.37, 0.0]], 0.003, CHROME);
                let mut k = Clay::new(col);
                k.rough = (0.018, v3(5.0, 3.0, 13.0));
                let l = r.range(0.28, 0.45);
                k.cap([x, 1.35, 0.0], [x, 1.29, 0.15], 0.018, 0.022).k(0.03);
                k.cap([x, 1.35, 0.0], [x, 1.29, -0.15], 0.018, 0.022).k(0.03);
                k.slab([x, 1.32 - l, 0.0], [0.02, l, 0.17], 0.02, Quat::from_rotation_x(r.range(-0.05, 0.05))).k(0.03);
                k.mesh(m, 0.026, Cloth, &|_, c| c);
                x += if r.chance(0.3) { 0.26 } else { r.range(0.07, 0.12) };
            }
        }
        "mannequin" => {
            m.cyl(Steel, [0.0, 0.0, 0.0], Y, 0.17, 0.014, CHROME);
            m.rod(Steel, &[[0.0, 0.0, -0.02], [0.0, 0.82, -0.02]], 0.012, CHROME);
            let skin = v3(0.45, 0.4, 0.34);
            let mut k = Clay::new(skin);
            k.k = 0.03;
            for s in [-1.0, 1.0] {
                k.cap([s * 0.085, 0.86, 0.0], [s * 0.09, 0.48, 0.02], 0.078, 0.05);
                k.cap([s * 0.09, 0.48, 0.02], [s * 0.09, 0.09, 0.0], 0.05, 0.032);
                k.ball([s * 0.095, 0.045, 0.045], [0.035, 0.03, 0.09]);
            }
            k.ball([0.0, 0.93, 0.0], [0.15, 0.12, 0.1]);
            k.ball([0.0, 1.62, 0.015], [0.072, 0.105, 0.088]);
            k.cap([0.0, 1.42, 0.0], [0.0, 1.56, 0.0], 0.045, 0.042);
            // One arm is missing.
            k.cap([0.18, 1.36, 0.0], [0.24, 1.1, 0.02], 0.042, 0.034);
            k.cap([0.24, 1.1, 0.02], [0.22, 0.85, 0.1], 0.034, 0.024);
            k.ball([0.22, 0.79, 0.12], [0.022, 0.06, 0.035]);
            k.mesh(m, 0.018, Plastic, &|_, c| c);
            let mut k = Clay::new(CLOTHES[0]);
            k.rough = (0.012, v3(9.0, 4.0, 9.0));
            k.k = 0.05;
            k.ball([0.0, 1.27, 0.0], [0.185, 0.16, 0.12]);
            k.ball([0.0, 1.05, 0.0], [0.155, 0.17, 0.112]);
            k.ball([0.0, 0.85, 0.0], [0.19, 0.1, 0.135]);
            k.cap([0.16, 1.36, 0.0], [0.215, 1.2, 0.0], 0.06, 0.056);
            k.mesh(m, 0.02, Cloth, &|p, c| if (p.y - 1.18).abs() < 0.03 { WHITE * 0.7 } else { c });
        }
        "shoes" => {
            for (s, turn) in [(-1.0, 0.1), (1.0, -0.35)] {
                let q = Quat::from_rotation_y(turn);
                let o = v3(s * 0.06, 0.0, 0.0);
                m.slab(Plastic, o + q * v3(0.0, 0.01, 0.0), v3(0.036, 0.01, 0.13), 0.009, q, BLACK);
                let mut k = Clay::new(v3(0.2, 0.1, 0.05));
                k.k = 0.05;
                k.ball((o + q * v3(0.0, 0.035, 0.05)).to_array(), [0.037, 0.03, 0.078]);
                k.cap((o + q * v3(0.0, 0.035, -0.09)).to_array(), (o + q * v3(0.0, 0.03, 0.06)).to_array(), 0.03, 0.026);
                k.ball((o + q * v3(0.0, 0.05, -0.07)).to_array(), [0.034, 0.048, 0.052]);
                k.mesh(m, 0.009, Leather, &|_, c| c);
                m.cyl(Cloth, (o + q * v3(0.0, 0.085, -0.07)).to_array(), Y, 0.026, 0.014, BLACK * 0.5);
            }
        }
        "shopping_basket" => {
            for i in 0..5 {
                let (y, k) = (0.01 + i as f32 * 0.045, 1.0 + i as f32 * 0.03);
                let (x, z) = (0.19 * k, 0.125 * k);
                m.rod(Plastic, &[[-x, y, -z], [x, y, -z], [x, y, z], [-x, y, z], [-x, y, -z]], if i == 4 { 0.01 } else { 0.005 }, RED);
            }
            for i in 0..9 {
                let x = -0.18 + i as f32 * 0.045;
                m.rod(Plastic, &[[x * 1.12, 0.19, -0.14], [x, 0.01, -0.125], [x, 0.01, 0.125], [x * 1.12, 0.19, 0.14]], 0.004, RED);
            }
            for i in 0..6 {
                let z = -0.11 + i as f32 * 0.044;
                m.rod(Plastic, &[[-0.213, 0.19, z * 1.12], [-0.19, 0.01, z], [0.19, 0.01, z], [0.213, 0.19, z * 1.12]], 0.004, RED);
            }
            m.hose(Plastic, &[[-0.21, 0.19, 0.0], [-0.17, 0.25, 0.09], [0.0, 0.27, 0.12], [0.17, 0.25, 0.09], [0.21, 0.19, 0.0]], 0.008, BLACK);
        }
        "shopping_trolley" => {
            let wire = |m: &mut Rigged, p: &[[f32; 3]]| m.rod(Steel, p, 0.004, CHROME);
            // Basket: narrow in front, x along the way it is pushed.
            let ring = |y: f32| { let k = (y - 0.45) / 0.5; [[-0.4, y, -0.26], [0.3 + 0.12 * k, y, -0.2], [0.3 + 0.12 * k, y, 0.2], [-0.4, y, 0.26], [-0.4, y, -0.26]] };
            for i in 0..7 {
                m.rod(Steel, &ring(0.45 + i as f32 * 0.083), if i % 6 == 0 { 0.008 } else { 0.004 }, CHROME);
            }
            for i in 0..11 {
                let k = i as f32 / 10.0;
                let (x0, x1, z) = (-0.4 + 0.7 * k, -0.4 + 0.82 * k, 0.26 - 0.06 * k);
                wire(m, &[[x1, 0.95, -z], [x0, 0.45, -z], [x0, 0.45, z], [x1, 0.95, z]]);
            }
            for i in 0..7 {
                let z = -0.18 + i as f32 * 0.06;
                wire(m, &[[-0.4, 0.95, z * 1.3], [-0.4, 0.45, z * 1.3], [0.3, 0.45, z], [0.42, 0.95, z]]);
            }
            for s in [-1.0, 1.0] {
                m.rod(Steel, &[[-0.5, 1.0, s * 0.26], [-0.4, 0.95, s * 0.26], [-0.36, 0.2, s * 0.25], [-0.36, 0.13, s * 0.25], [0.36, 0.13, s * 0.17], [0.3, 0.45, s * 0.18]], 0.011, CHROME);
                for (x, z) in [(-0.36, 0.25), (0.34, 0.17)] {
                    m.cyl(Plastic, [x, 0.055, s * z - 0.012], Z, 0.054, 0.024, BLACK);
                    m.rod(Steel, &[[x, 0.13, s * z], [x, 0.055, s * z]], 0.012, CHROME * 0.7);
                }
            }
            m.rod(Plastic, &[[-0.5, 1.0, -0.27], [-0.5, 1.0, 0.27]], 0.017, RED);
        }
        "drinks_cooler" => {
            for s in [-1.0, 1.0] {
                m.b(Metal, [s * 0.33, 0.97, 0.0], [0.02, 0.95, 0.3], 0.006, WHITE);
            }
            m.b(Metal, [0.0, 0.97, -0.28], [0.33, 0.95, 0.02], 0.003, WHITE * 0.8);
            m.b(Metal, [0.0, 0.17, 0.0], [0.33, 0.15, 0.29], 0.005, WHITE);
            for i in 0..5 {
                m.b(Plastic, [0.0, 0.08 + i as f32 * 0.035, 0.292], [0.27, 0.008, 0.004], 0.001, BLACK);
            }
            m.b(Metal, [0.0, 1.82, 0.01], [0.35, 0.13, 0.3], 0.008, v3(0.05, 0.16, 0.36));
            // Ice blue waves on the header.
            for i in 0..3 {
                m.slab(Paint, v3(-0.16 + i as f32 * 0.16, 1.82, 0.3125), v3(0.1, 0.014, 0.001), 0.0, Quat::from_rotation_z(0.35), WHITE);
            }
            for i in 0..4 {
                let y = 0.34 + i as f32 * 0.34;
                for k in 0..8 {
                    let z = -0.24 + k as f32 * 0.062;
                    m.rod(Steel, &[[-0.31, y, z], [0.31, y, z]], 0.004, CHROME);
                }
                for x in [-0.24, -0.12, 0.0, 0.12, 0.24] {
                    if r.chance(0.3) {
                        let c = *r.pick(&[v3(0.06, 0.17, 0.06), v3(0.35, 0.16, 0.03), v3(0.12, 0.05, 0.03)]);
                        m.lathe(Gloss, v3(x, y + 0.005, r.range(-0.18, 0.15)), Y, &[[0.0, 0.0], [0.034, 0.002], [0.034, 0.13], [0.013, 0.18], [0.013, 0.21], [0.0, 0.212]], 12, c);
                    }
                }
            }
            // The door frame stands open; the glass is gone.
            let q = Quat::from_rotation_y(-1.1);
            let h = v3(-0.33, 1.0, 0.31);
            for (c, k) in [(v3(0.025, 0.0, 0.0), v3(0.022, 0.67, 0.016)), (v3(0.635, 0.0, 0.0), v3(0.022, 0.67, 0.016)), (v3(0.33, 0.65, 0.0), v3(0.3, 0.022, 0.016)), (v3(0.33, -0.65, 0.0), v3(0.3, 0.022, 0.016))] {
                m.slab(Metal, h + q * c, k, 0.004, q, GREY);
            }
        }
        "display_case" => {
            m.b(Planks, [0.0, 0.24, 0.0], [0.6, 0.24, 0.26], 0.005, TEAK);
            m.b(Cloth, [0.0, 0.49, 0.0], [0.58, 0.012, 0.24], 0.004, v3(0.2, 0.03, 0.04));
            for x in [-0.59, 0.59] {
                for z in [-0.25, 0.25] {
                    m.b(Steel, [x, 0.74, z], [0.01, 0.26, 0.01], 0.002, BRASS);
                }
                m.b(Steel, [x, 1.0, 0.0], [0.01, 0.01, 0.26], 0.002, BRASS);
            }
            for z in [-0.25, 0.25] {
                m.b(Steel, [0.0, 1.0, z], [0.6, 0.01, 0.01], 0.002, BRASS);
            }
            // Cushions, picked bare.
            for i in 0..4 {
                m.b(Cloth, [-0.42 + i as f32 * 0.28, 0.525, 0.02], [0.09, 0.025, 0.08], 0.016, v3(0.33, 0.3, 0.24));
            }
            for x in [-0.5, -0.31, 0.12, 0.47] {
                let h = r.range(0.04, 0.12);
                m.slab(Gloss, v3(x, 0.5 + h, 0.25), v3(r.range(0.03, 0.08), h, 0.002), 0.0, Quat::from_rotation_z(r.range(-0.3, 0.3)), v3(0.12, 0.16, 0.15));
            }
        }
        "sale_poster" => {
            m.b(Cloth, [0.0, 0.0, 0.003], [0.42, 0.29, 0.002], 0.0, RED * 1.1);
            letters(m, "UTSALA", v3(0.0, 0.06, 0.006), 0.15, WHITE * 1.2);
            // The accent, and a lower price that was crossed out.
            m.slab(Paint, v3(-0.275, 0.175, 0.006), v3(0.028, 0.009, 0.001), 0.0, Quat::from_rotation_z(0.9), WHITE * 1.2);
            m.b(Paint, [0.0, -0.14, 0.006], [0.3, 0.06, 0.001], 0.0, v3(0.5, 0.38, 0.05));
        }
        "carton" => {
            for (x, z, a, c) in [(-0.055, 0.0, 0.1, v3(0.07, 0.17, 0.4)), (0.05, 0.02, -0.2, v3(0.07, 0.3, 0.12))] {
                let q = Quat::from_rotation_y(a);
                let o = v3(x, 0.0, z);
                m.slab(Cloth, o + Y * 0.095, v3(0.036, 0.095, 0.036), 0.002, q, WHITE);
                m.slab(Cloth, o + Y * 0.07, v3(0.0366, 0.03, 0.0366), 0.0, q, c);
                m.slab(Cloth, o + Y * 0.205, v3(0.036, 0.028, 0.012), 0.004, q, c);
            }
        }
        "flour_bag" => {
            let mut k = Clay::new(v3(0.46, 0.4, 0.3));
            k.rough = (0.006, v3(22.0, 22.0, 22.0));
            k.slab([0.0, 0.1, 0.0], [0.055, 0.095, 0.036], 0.02, I);
            k.slab([0.0, 0.205, 0.0], [0.05, 0.02, 0.012], 0.01, I).k(0.03);
            k.mesh(m, 0.012, Cloth, &|p, c| if (p.y - 0.11).abs() < 0.035 { RED } else { c });
        }
        "bar_stool" => {
            for i in 0..4 {
                let a = i as f32 / 4.0 * TAU + PI / 4.0;
                let p = |k: f32, y: f32| [a.cos() * k, y, a.sin() * k];
                m.rod(Steel, &[p(0.2, 0.0), p(0.13, 0.7)], 0.012, CHROME);
            }
            m.pipe(Steel, &arc(Y * 0.25, X, Z, 0.178, 0.0, TAU, 20), 0.008, 6, CHROME);
            m.lathe(Leather, Y * 0.69, Y, &[[0.0, 0.0], [0.16, 0.0], [0.175, 0.02], [0.175, 0.05], [0.15, 0.07], [0.0, 0.075]], 22, RED * 0.7);
        }
        "salon_chair" => {
            m.cyl(Steel, [0.0, 0.0, 0.0], Y, 0.27, 0.03, CHROME);
            m.cyl(Steel, [0.0, 0.03, 0.0], Y, 0.045, 0.37, CHROME);
            m.b(Leather, [0.0, 0.47, 0.0], [0.24, 0.06, 0.24], 0.03, BLACK * 1.3);
            m.slab(Leather, v3(0.0, 0.8, -0.24), v3(0.23, 0.29, 0.045), 0.03, Quat::from_rotation_x(-0.14), BLACK * 1.3);
            for s in [-1.0, 1.0] {
                m.rod(Steel, &[[s * 0.25, 0.46, -0.16], [s * 0.28, 0.68, -0.16], [s * 0.28, 0.68, 0.18], [s * 0.25, 0.46, 0.18]], 0.012, CHROME);
                m.b(Leather, [s * 0.28, 0.695, 0.01], [0.03, 0.016, 0.17], 0.01, BLACK);
            }
            m.rod(Steel, &[[-0.13, 0.4, 0.2], [-0.13, 0.17, 0.4], [0.13, 0.17, 0.4], [0.13, 0.4, 0.2]], 0.011, CHROME);
        }
        "folded_clothes" => {
            let mut y = 0.0;
            for i in 0..4 {
                let h = r.range(0.018, 0.028);
                let mut k = Clay::new(CLOTHES[(i * 3 + 1) % 7]);
                k.rough = (0.006, v3(14.0, 14.0, 14.0));
                k.slab([r.range(-0.012, 0.012), y + h, r.range(-0.01, 0.01)], [0.12, h, 0.1], h * 0.9, Quat::from_rotation_y(r.range(-0.1, 0.1)));
                k.mesh(m, 0.014, Cloth, &|_, c| c);
                y += h * 1.8;
            }
        }
        "record_bin" => {
            for s in [-1.0, 1.0] {
                m.b(Planks, [s * 0.58, 0.45, 0.0], [0.012, 0.45, 0.28], 0.003, PINE);
                m.b(Planks, [0.0, 0.76, s * 0.27], [0.57, 0.13, 0.01], 0.003, PINE);
            }
            m.b(Planks, [0.0, 0.63, 0.0], [0.57, 0.01, 0.27], 0.002, PINE * 0.7);
            for x in [-0.19, 0.19] {
                m.b(Planks, [x, 0.74, 0.0], [0.006, 0.1, 0.26], 0.001, PINE * 0.8);
            }
            for i in 0..3 {
                let mut z = -0.23;
                while z < 0.1 {
                    m.slab(Cloth, v3(-0.38 + i as f32 * 0.38, 0.795, z), v3(0.155, 0.155, 0.0025), 0.0, Quat::from_rotation_x(-0.22 + r.range(-0.03, 0.03)), *r.pick(&SPINES) * 1.2);
                    z += if r.chance(0.25) { 0.07 } else { 0.014 };
                }
            }
        }
        // ------------------------------------------------------------------ offices
        "swivel_chair" => {
            star(m, 0.28, 0.42);
            let c = v3(0.07, 0.09, 0.13);
            m.b(Cloth, [0.0, 0.46, 0.0], [0.23, 0.04, 0.22], 0.03, c);
            m.slab(Cloth, v3(0.0, 0.79, -0.235), v3(0.2, 0.2, 0.03), 0.028, Quat::from_rotation_x(-0.12), c);
            m.rod(Steel, &[[0.0, 0.42, -0.1], [0.0, 0.44, -0.28], [0.0, 0.75, -0.27]], 0.014, BLACK);
            for s in [-1.0, 1.0] {
                m.rod(Plastic, &[[s * 0.21, 0.44, 0.02], [s * 0.26, 0.46, 0.02], [s * 0.26, 0.65, 0.02]], 0.012, BLACK);
                m.b(Plastic, [s * 0.26, 0.66, 0.0], [0.024, 0.012, 0.12], 0.008, BLACK);
            }
        }
        "filing_cabinet" => {
            m.b(Metal, [0.0, 0.66, -0.01], [0.23, 0.655, 0.29], 0.006, GREY * 1.1);
            for i in 0..4 {
                // One has been pulled out, with the files still in it.
                let (y, z) = (0.17 + i as f32 * 0.32, if i == 2 { 0.47 } else { 0.285 });
                m.b(Metal, [0.0, y, z], [0.215, 0.15, 0.01], 0.004, GREY * 1.25);
                m.b(Steel, [0.0, y + 0.03, z + 0.018], [0.06, 0.007, 0.01], 0.003, CHROME);
                m.b(Paint, [0.0, y + 0.085, z + 0.011], [0.045, 0.018, 0.001], 0.0, PAPER);
                if i == 2 {
                    for s in [-1.0, 1.0] {
                        m.b(Metal, [s * 0.205, y - 0.03, 0.37], [0.004, 0.09, 0.09], 0.001, GREY);
                    }
                    m.b(Metal, [0.0, y - 0.12, 0.37], [0.2, 0.004, 0.09], 0.001, GREY);
                    for k in 0..5 {
                        m.slab(Cloth, v3(0.0, y + 0.005, 0.3 + k as f32 * 0.032), v3(0.19, 0.11, 0.003), 0.0, Quat::from_rotation_x(r.range(-0.12, 0.12)), PAPER * 0.8);
                    }
                }
            }
        }
        "typewriter" => {
            m.b(Metal, [0.0, 0.03, 0.0], [0.17, 0.03, 0.16], 0.012, v3(0.1, 0.17, 0.16));
            m.slab(Metal, v3(0.0, 0.085, -0.06), v3(0.16, 0.035, 0.09), 0.015, Quat::from_rotation_x(0.15), v3(0.1, 0.17, 0.16));
            for row in 0..4 {
                for k in 0..10 {
                    let p = v3(-0.125 + k as f32 * 0.026 + row as f32 * 0.005, 0.062 + (3 - row) as f32 * 0.009, 0.05 + row as f32 * 0.024);
                    m.cyl(Plastic, p.to_array(), Y, 0.009, 0.006, WHITE * 0.9);
                }
            }
            m.cyl(Plastic, [-0.2, 0.135, -0.09], X, 0.02, 0.4, BLACK);
            m.rod(Steel, &[[-0.2, 0.135, -0.09], [-0.23, 0.14, -0.07], [-0.25, 0.15, 0.0]], 0.005, CHROME);
            m.slab(Cloth, v3(0.0, 0.215, -0.115), v3(0.1, 0.075, 0.001), 0.0, Quat::from_rotation_x(-0.25), PAPER);
        }
        "paper_tray" => {
            for i in 0..3 {
                let y = 0.006 + i as f32 * 0.07;
                m.b(Plastic, [0.0, y, 0.0], [0.13, 0.004, 0.17], 0.002, BLACK);
                for s in [-1.0, 1.0] {
                    m.b(Plastic, [s * 0.127, y + 0.03, -0.02], [0.004, 0.032, 0.13], 0.002, BLACK);
                }
                if i != 1 {
                    let h = r.range(0.006, 0.02);
                    m.slab(Cloth, v3(0.004, y + 0.005 + h, 0.012), v3(0.1, h, 0.148), 0.0, Quat::from_rotation_y(0.05), PAPER);
                }
            }
        }
        "whiteboard" => {
            m.b(Plastic, [0.0, 0.0, 0.01], [0.78, 0.48, 0.008], 0.002, WHITE * 1.25);
            for s in [-1.0, 1.0] {
                m.b(Steel, [0.0, s * 0.49, 0.013], [0.8, 0.014, 0.013], 0.003, CHROME);
                m.b(Steel, [s * 0.79, 0.0, 0.013], [0.014, 0.5, 0.013], 0.003, CHROME);
            }
            m.b(Steel, [0.0, -0.5, 0.045], [0.3, 0.005, 0.035], 0.002, CHROME);
            // Sales, as far as they went.
            let line = |m: &mut Rigged, a: [f32; 2], b: [f32; 2], c: Vec3| {
                let (a, b) = (v3(a[0], a[1], 0.019), v3(b[0], b[1], 0.019));
                m.slab(Paint, (a + b) / 2.0, v3(a.distance(b) / 2.0, 0.005, 0.0005), 0.0, Quat::from_rotation_z((b.y - a.y).atan2(b.x - a.x)), c);
            };
            let ink = v3(0.03, 0.05, 0.2);
            line(m, [-0.62, 0.3], [-0.62, -0.3], ink);
            line(m, [-0.62, -0.3], [0.1, -0.3], ink);
            for (i, w) in [[-0.6, -0.22], [-0.42, -0.1], [-0.25, -0.14], [-0.08, 0.12], [0.03, 0.24], [0.07, -0.28]].windows(2).enumerate() {
                line(m, w[0], w[1], if i == 4 { RED } else { ink });
            }
            for i in 0..5 {
                line(m, [0.28, 0.3 - i as f32 * 0.1], [0.28 + r.range(0.18, 0.4), 0.3 - i as f32 * 0.1], ink);
            }
        }
        "copier" => {
            m.b(Metal, [0.0, 0.46, 0.0], [0.36, 0.42, 0.3], 0.012, BEIGE);
            m.b(Plastic, [0.0, 0.03, 0.0], [0.34, 0.03, 0.28], 0.004, BLACK);
            for i in 0..3 {
                m.b(Metal, [0.0, 0.17 + i as f32 * 0.17, 0.302], [0.32, 0.075, 0.006], 0.004, BEIGE * 1.15);
                m.b(Plastic, [0.0, 0.21 + i as f32 * 0.17, 0.309], [0.08, 0.012, 0.004], 0.002, BLACK);
            }
            m.b(Plastic, [0.0, 0.9, 0.0], [0.37, 0.025, 0.31], 0.01, GREY);
            m.b(Gloss, [-0.05, 0.927, -0.02], [0.26, 0.003, 0.2], 0.001, BLACK);
            // The lid is up.
            m.slab(Plastic, v3(-0.05, 1.1, -0.36), v3(0.29, 0.2, 0.02), 0.01, Quat::from_rotation_x(-0.45), BEIGE);
            m.b(Plastic, [0.29, 0.935, 0.05], [0.055, 0.012, 0.13], 0.004, BLACK);
            for i in 0..6 {
                m.b(Plastic, [0.27 + (i % 2) as f32 * 0.035, 0.95, -0.02 + (i / 2) as f32 * 0.05], [0.011, 0.004, 0.011], 0.002, if i == 5 { v3(0.08, 0.3, 0.1) } else { WHITE });
            }
            m.b(Plastic, [-0.44, 0.62, 0.0], [0.09, 0.008, 0.16], 0.003, BEIGE);
            m.b(Cloth, [-0.44, 0.635, 0.0], [0.075, 0.006, 0.11], 0.0, PAPER);
        }
        "water_cooler" => {
            m.b(Plastic, [0.0, 0.48, 0.0], [0.155, 0.48, 0.16], 0.02, WHITE);
            m.b(Plastic, [0.0, 0.76, 0.155], [0.12, 0.1, 0.012], 0.006, GREY * 0.6);
            for (x, c) in [(-0.05, v3(0.05, 0.12, 0.4)), (0.05, RED)] {
                m.cyl(Plastic, [x, 0.79, 0.165], Z, 0.014, 0.035, c);
                m.cyl(Plastic, [x, 0.765, 0.195], Y, 0.008, 0.03, c);
            }
            m.b(Plastic, [0.0, 0.655, 0.18], [0.1, 0.008, 0.035], 0.003, GREY);
            m.lathe(Gloss, Y * 0.95, Y, &[[0.0, 0.0], [0.035, 0.0], [0.04, 0.04], [0.125, 0.1], [0.13, 0.12], [0.125, 0.2], [0.13, 0.22], [0.13, 0.33], [0.11, 0.37], [0.0, 0.375]], 24, v3(0.08, 0.16, 0.22));
        }
        "meeting_table" => {
            m.b(Planks, [0.0, 0.725, 0.0], [1.2, 0.018, 0.52], 0.01, TEAK * 1.3);
            for x in [-0.8, 0.8] {
                m.b(Metal, [x, 0.36, 0.0], [0.03, 0.35, 0.2], 0.004, BLACK);
                m.b(Metal, [x, 0.02, 0.0], [0.04, 0.02, 0.36], 0.006, BLACK);
            }
            m.b(Metal, [0.0, 0.62, 0.0], [0.78, 0.03, 0.015], 0.003, BLACK);
        }
        "partition" => {
            m.b(Cloth, [0.0, 0.74, 0.0], [0.78, 0.64, 0.02], 0.004, v3(0.2, 0.22, 0.2));
            for s in [-1.0, 1.0] {
                m.b(Metal, [s * 0.79, 0.72, 0.0], [0.015, 0.68, 0.026], 0.004, GREY);
                m.b(Metal, [s * 0.6, 0.015, 0.0], [0.025, 0.015, 0.16], 0.004, GREY);
                m.b(Metal, [0.0, 0.74 + s * 0.65, 0.0], [0.79, 0.014, 0.026], 0.004, GREY);
            }
            for i in 0..5 {
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                m.slab(Paint, v3(r.range(-0.6, 0.6), r.range(0.85, 1.25), 0.0215 * s), v3(0.05, 0.065, 0.0005), 0.0, Quat::from_rotation_z(r.range(-0.12, 0.12)), PAPER);
            }
        }
        "binders_row" => {
            let mut x = -0.2;
            while x < 0.17 {
                let c = *r.pick(&[BLACK * 1.6, BLACK * 1.6, v3(0.06, 0.1, 0.22), v3(0.28, 0.06, 0.05), v3(0.08, 0.16, 0.1)]);
                let q = Quat::from_rotation_z(if x > 0.05 { -0.12 } else { 0.0 });
                let o = v3(x + 0.03, 0.155, 0.0);
                m.slab(Cloth, o, v3(0.027, 0.15, 0.11), 0.002, q, c);
                m.slab(Paint, o + q * v3(0.0, 0.05, 0.111), v3(0.018, 0.05, 0.0005), 0.0, q, PAPER);
                m.lathe(Steel, o + q * v3(0.0, -0.09, 0.11), Z, &[[0.011, 0.0], [0.011, 0.002], [0.007, 0.002], [0.007, 0.0]], 10, CHROME);
                x += 0.062;
            }
        }
        "notice_board" => {
            frame(m, 0.5, 0.36, 0.03, PINE);
            m.b(Cloth, [0.0, 0.0, 0.006], [0.475, 0.335, 0.004], 0.0, v3(0.33, 0.2, 0.1));
            for i in 0..8 {
                let (x, y) = (-0.35 + (i % 4) as f32 * 0.23 + r.range(-0.03, 0.03), if i < 4 { 0.15 } else { -0.15 } + r.range(-0.03, 0.03));
                let q = Quat::from_rotation_z(r.range(-0.2, 0.2));
                let c = *r.pick(&[PAPER, PAPER, WHITE, v3(0.5, 0.42, 0.1), v3(0.2, 0.36, 0.4)]);
                let h = v3(r.range(0.05, 0.08), r.range(0.06, 0.1), 0.0005);
                m.slab(Paint, v3(x, y, 0.011 + i as f32 * 0.0004), h, 0.0, q, c);
                m.lathe(Plastic, v3(x, y, 0.012) + q * (Y * (h.y - 0.012)), Z, &[[0.004, 0.0], [0.006, 0.008], [0.0, 0.01]], 8, RED);
            }
        }
        "coffee_machine" => {
            m.b(Plastic, [0.0, 0.015, 0.0], [0.1, 0.015, 0.12], 0.006, BLACK);
            m.b(Plastic, [0.0, 0.16, -0.075], [0.1, 0.14, 0.045], 0.01, BLACK * 1.3);
            m.b(Plastic, [0.0, 0.27, 0.0], [0.1, 0.045, 0.115], 0.012, BLACK * 1.3);
            m.lathe(Gloss, v3(0.0, 0.032, 0.035), Y, &[[0.0, 0.0], [0.055, 0.0], [0.068, 0.04], [0.06, 0.1], [0.045, 0.125], [0.05, 0.135], [0.0, 0.136]], 18, v3(0.05, 0.03, 0.02));
            m.hose(Plastic, &[[0.055, 0.15, 0.05], [0.1, 0.14, 0.075], [0.1, 0.07, 0.075], [0.062, 0.06, 0.055]], 0.008, BLACK);
            m.b(Paint, [0.075, 0.05, -0.029], [0.008, 0.012, 0.001], 0.0, RED);
        }
        "wastebasket" => {
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.0], [0.105, 0.0], [0.14, 0.3], [0.145, 0.305], [0.135, 0.305], [0.1, 0.01], [0.0, 0.01]], 20, BLACK * 2.0);
            for i in 0..5 {
                let a = i as f32 * 1.4;
                let mut k = Clay::new(PAPER);
                k.rough = (0.014, v3(30.0, 30.0, 30.0));
                k.ball([a.cos() * 0.06, 0.24 + (i % 2) as f32 * 0.05, a.sin() * 0.06], [0.042, 0.038, 0.042]);
                k.mesh(m, 0.014, Cloth, &|_, c| c);
            }
        }
        "calendar" => {
            m.b(Cloth, [0.0, 0.1, 0.003], [0.15, 0.11, 0.002], 0.0, v3(0.12, 0.25, 0.34));
            patch(m, &[[-0.15, -0.01], [0.15, -0.01], [0.15, 0.07], [0.03, 0.14], [-0.06, 0.08], [-0.15, 0.11]], 0.006, v3(0.14, 0.17, 0.12));
            m.bind(0);
            m.b(Cloth, [0.0, -0.11, 0.003], [0.15, 0.1, 0.002], 0.0, PAPER * 1.1);
            for i in 0..35 {
                // Crossed off, up to the day.
                let c = if i < 17 { RED } else { BLACK * 2.0 };
                m.b(Paint, [-0.12 + (i % 7) as f32 * 0.04, -0.05 - (i / 7) as f32 * 0.032, 0.006], [0.008, 0.006, 0.0005], 0.0, c);
            }
        }
        _ => return false,
    }
    true
}
