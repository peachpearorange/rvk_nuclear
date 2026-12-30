//! Every object in the game, built when first seen. Things stand on y = 0 and face +z;
//! guns and tools are centred on the grip and point along +x.
use crate::city::Rng;
use crate::creatures;
use crate::geo::*;
use crate::gfx::*;
use crate::kit;
use crate::prelude::*;
use crate::sculpt::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Things drawn lying on their side when dropped.
pub const LYING: [&str; 20] = ["wrench", "crowbar", "pistol", "rifle", "knife", "bat", "machete", "axe", "spear", "sledge", "smg", "shotgun", "lopapeysa", "parka", "leather_jacket", "fatigues", "rad_suit", "vest", "tyre_armour", "sign_armour"];

#[derive(Default)]
pub struct Models(HashMap<(&'static str, bool), usize>);
impl Models {
    /// Creatures take a moment each to sculpt, so do it before play starts.
    pub fn warm(&mut self, gfx: &mut Gfx) {
        for name in creatures::ALL.into_iter().chain(crate::clothes::PIECES) {
            self.get(gfx, name, false);
            self.get(gfx, name, true);
        }
        self.get(gfx, "handheld", false);
    }
    /// `far` gives a coarser version for things at a distance.
    pub fn get(&mut self, gfx: &mut Gfx, name: &'static str, far: bool) -> usize {
        if let Some(m) = self.0.get(&(name, far)) {
            return *m;
        }
        let coarse = (!far).then(|| self.get(gfx, name, true));
        let m = gfx.add_model(&build(name, if far { 2.2 } else { 1.0 }), coarse);
        self.0.insert((name, far), m);
        m
    }
}
pub fn build(name: &str, detail: f32) -> [Rigged; 2] {
    creatures::build(name, detail).unwrap_or_else(|| {
        let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged::default());
        // Clothes lie about a little coarser than they are worn: nobody's nose is that close.
        (m.detail, open.detail) = if crate::clothes::PIECES.contains(&name) { (detail * 1.5, detail * 1.5) } else { (detail, 1.0) };
        if !crate::clothes::piece(name, &mut m, &mut open) && !crate::arms::piece(name, &mut m) && !crate::homeware::piece(name, &mut m, &mut open) && !crate::workware::piece(name, &mut m) {
            object(name, &mut m, &mut open);
        }
        [m, open]
    })
}

/// Smooth line through points, `n` steps between each pair.
pub fn curve(p: &[Vec3], n: usize) -> Vec<Vec3> {
    let g = |i: i32| p[i.clamp(0, p.len() as i32 - 1) as usize];
    let mut out: Vec<Vec3> = (0..(p.len() - 1) * n)
        .map(|k| {
            let (i, t) = ((k / n) as i32, (k % n) as f32 / n as f32);
            let (a, b, c, d) = (g(i - 1), g(i), g(i + 1), g(i + 2));
            0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
        })
        .collect();
    out.push(p[p.len() - 1]);
    out
}


const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
fn ry(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
fn rz(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}
const I: Quat = Quat::IDENTITY;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;
const BLACK: Vec3 = v3(0.025, 0.025, 0.027);
const DARK: Vec3 = v3(0.06, 0.06, 0.06);
const STEEL: Vec3 = v3(0.25, 0.25, 0.25);
const WOOD: Vec3 = v3(0.42, 0.3, 0.18);
pub const BRASS: Vec3 = v3(0.42, 0.28, 0.09);

impl Rigged {
    /// Box: centre, half size, bevel.
    pub fn b(&mut self, mat: Mat, c: [f32; 3], h: [f32; 3], bevel: f32, col: Vec3) {
        self.slab(mat, c.into(), h.into(), bevel, I, col);
    }
    /// Closed cylinder from `o` along `axis`, with its edges knocked off.
    pub fn cyl(&mut self, mat: Mat, o: [f32; 3], axis: Vec3, r: f32, len: f32, col: Vec3) {
        let e = (r * 0.12).min(len * 0.2).min(0.008);
        self.lathe(mat, o.into(), axis, &[[0.0, 0.0], [r - e, 0.0], [r, e], [r, len - e], [r - e, len], [0.0, len]], if r > 0.1 { 24 } else if r > 0.02 { 16 } else { 9 }, col);
    }
    pub fn rod(&mut self, mat: Mat, p: &[[f32; 3]], r: f32, col: Vec3) {
        self.pipe(mat, &p.iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>(), r, if r > 0.02 { 10 } else { 6 }, col);
    }
    pub fn hose(&mut self, mat: Mat, p: &[[f32; 3]], r: f32, col: Vec3) {
        self.pipe(mat, &curve(&p.iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>(), 5), r, 7, col);
    }
    pub fn screw(&mut self, p: [f32; 3], n: Vec3, r: f32) {
        self.lathe(Mat::Steel, p.into(), n, &[[r, 0.0], [r * 0.8, r * 0.5], [0.0, r * 0.7]], 7, STEEL * 0.8);
    }
    /// Loose plank with worn ends.
    pub fn plank(&mut self, a: [f32; 3], b: [f32; 3], w: f32, t: f32, up: Vec3, col: Vec3) {
        let (a, b) = (Vec3::from(a), Vec3::from(b));
        let z = (b - a).normalize();
        let x = up.cross(z).normalize();
        self.slab(Mat::Planks, (a + b) / 2.0, v3(w, t, a.distance(b) / 2.0), 0.004, Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)), col);
    }
}
pub fn arc(c: Vec3, u: Vec3, v: Vec3, r: f32, from: f32, to: f32, n: usize) -> Vec<Vec3> {
    (0..=n).map(|i| from + (to - from) * i as f32 / n as f32).map(|a| c + (u * a.cos() + v * a.sin()) * r).collect()
}
/// Closed hoop facing +z.
fn hoop(c: Vec3, r: f32) -> Vec<Vec3> {
    arc(c, X, Y, r, 0.0, TAU, 14)
}
fn plain(_: Vec3, c: Vec3) -> Vec3 {
    c
}

fn object(name: &str, m: &mut Rigged, open: &mut Rigged) {
    use Mat::*;
    let r = &mut Rng::new(name.len() as u64 * 31 + name.as_bytes()[0] as u64);
    match name {
        // ------------------------------------------------------------------ weapons
        "pistol" => {
            let (slide, frame) = (v3(0.07, 0.07, 0.075), v3(0.035, 0.036, 0.04));
            m.b(Steel, [0.055, 0.055, 0.0], [0.1, 0.0155, 0.0125], 0.004, slide);
            m.b(Steel, [0.055, 0.0725, 0.0], [0.097, 0.003, 0.007], 0.002, slide * 0.8);
            // Serrations, ejection port, sights.
            for i in 0..6 {
                for s in [-1.0, 1.0] {
                    m.b(Steel, [-0.032 + i as f32 * 0.0055, 0.056, s * 0.0127], [0.0011, 0.011, 0.0006], 0.0003, slide * 0.35);
                }
            }
            m.b(Paint, [0.06, 0.063, -0.0118], [0.017, 0.006, 0.0013], 0.0005, BLACK * 0.3);
            m.b(Steel, [0.062, 0.0615, -0.0122], [0.013, 0.004, 0.001], 0.0005, BRASS);
            m.b(Steel, [-0.036, 0.0785, 0.0], [0.005, 0.0045, 0.009], 0.001, frame);
            m.b(Steel, [0.146, 0.078, 0.0], [0.003, 0.0045, 0.0018], 0.0006, frame);
            m.lathe(Steel, v3(0.148, 0.057, 0.0), X, &[[0.0075, 0.0], [0.0075, 0.012], [0.0048, 0.0125], [0.0045, 0.0], [0.0, 0.0]], 14, STEEL);
            m.b(Steel, [0.055, 0.033, 0.0], [0.09, 0.0085, 0.0115], 0.003, frame);
            m.b(Steel, [0.115, 0.025, 0.0], [0.03, 0.006, 0.009], 0.002, frame);
            // Grip, raked back, with checkered plates.
            let q = rz(-0.28);
            m.slab(Steel, v3(-0.0265, -0.012, 0.0), v3(0.0205, 0.046, 0.0125), 0.005, q, frame);
            for s in [-1.0, 1.0] {
                m.slab(Planks, v3(-0.0265, -0.012, s * 0.013), v3(0.0165, 0.036, 0.0032), 0.0025, q, v3(0.2, 0.11, 0.06));
                m.screw([-0.026, -0.008, s * 0.0162], Z * s, 0.003);
            }
            m.slab(Steel, v3(-0.0405, -0.06, 0.0), v3(0.022, 0.004, 0.012), 0.002, q, frame * 1.4);
            m.pipe(Steel, &arc(v3(0.027, 0.009, 0.0), X, Y, 0.021, 0.5, -PI * 0.92, 10), 0.0028, 6, frame);
            m.pipe(Steel, &[v3(0.016, 0.026, 0.0), v3(0.0205, 0.014, 0.0), v3(0.017, 0.003, 0.0)], 0.0028, 6, STEEL * 0.6);
            m.slab(Steel, v3(-0.049, 0.058, 0.0), v3(0.007, 0.011, 0.004), 0.002, rz(0.4), frame * 1.3);
            m.b(Steel, [0.012, 0.034, 0.0125], [0.012, 0.0028, 0.0012], 0.0008, STEEL * 0.7);
            m.screw([0.045, 0.034, 0.0115], Z, 0.004);
        }
        "rifle" => {
            let (steel, wood) = (v3(0.055, 0.055, 0.06), v3(0.34, 0.2, 0.1));
            // Stock carved from one piece.
            let mut c = Clay::new(wood);
            c.k = 0.025;
            c.slab([0.13, -0.008, 0.0], [0.26, 0.02, 0.019], 0.012, I);
            c.slab([-0.06, -0.012, 0.0], [0.12, 0.024, 0.021], 0.014, I);
            c.cap([-0.16, -0.022, 0.0], [-0.235, -0.052, 0.0], 0.02, 0.019);
            c.slab([-0.43, -0.052, 0.0], [0.19, 0.036, 0.0185], 0.015, rz(0.1));
            c.slab([-0.54, -0.066, 0.0], [0.07, 0.05, 0.0175], 0.014, rz(0.06));
            c.slab([-0.4, -0.008, 0.0], [0.08, 0.018, 0.015], 0.012, rz(0.05));
            c.mesh(m, 0.0075, Planks, &|p, c| c * (0.75 + 0.5 * noise3(p * v3(9.0, 60.0, 60.0))));
            m.slab(Leather, v3(-0.617, -0.07, 0.0), v3(0.01, 0.053, 0.019), 0.005, rz(0.06), BLACK);
            // Barrel, receiver, bolt.
            m.lathe(Steel, v3(0.02, 0.018, 0.0), X, &[[0.0155, 0.0], [0.0145, 0.06], [0.0105, 0.16], [0.0085, 0.56], [0.0105, 0.565], [0.0105, 0.58], [0.0045, 0.581], [0.004, 0.57], [0.0, 0.57]], 14, steel);
            m.cyl(Steel, [-0.17, 0.018, 0.0], X, 0.0155, 0.2, steel);
            m.b(Paint, [-0.06, 0.028, -0.0095], [0.036, 0.0055, 0.006], 0.001, BLACK * 0.3);
            m.cyl(Steel, [-0.215, 0.02, 0.0], X, 0.0105, 0.12, STEEL);
            m.rod(Steel, &[[-0.148, 0.02, -0.008], [-0.15, 0.012, -0.034], [-0.158, -0.008, -0.05]], 0.0045, STEEL);
            m.lathe(Steel, v3(-0.159, -0.012, -0.054), v3(-0.3, -1.0, -0.6), &(0..=6).map(|i| i as f32 / 6.0 * PI).map(|a| [0.0095 * a.sin(), -0.0095 * a.cos()]).collect::<Vec<_>>(), 10, STEEL);
            m.pipe(Steel, &arc(v3(-0.15, -0.045, 0.0), X, Y, 0.026, 0.3, -PI * 1.1, 10), 0.003, 6, steel);
            m.pipe(Steel, &[v3(-0.155, -0.035, 0.0), v3(-0.149, -0.05, 0.0), v3(-0.153, -0.062, 0.0)], 0.0028, 6, STEEL * 0.6);
            m.b(Steel, [-0.055, -0.04, 0.0], [0.045, 0.008, 0.012], 0.003, steel);
            // Telescopic sight.
            m.lathe(Steel, v3(-0.17, 0.062, 0.0), X, &[[0.0, 0.008], [0.0165, 0.008], [0.0185, 0.0], [0.0195, 0.001], [0.0195, 0.05], [0.0125, 0.075], [0.0125, 0.2], [0.021, 0.235], [0.021, 0.285], [0.018, 0.287], [0.017, 0.275]], 18, BLACK);
            m.lathe(Gloss, v3(0.106, 0.062, 0.0), X, &[[0.0175, 0.0], [0.0, 0.003]], 16, v3(0.03, 0.02, 0.06));
            m.cyl(Steel, [-0.045, 0.071, 0.0], Y, 0.0085, 0.016, BLACK);
            m.cyl(Steel, [-0.045, 0.062, -0.01], -Z, 0.0085, 0.014, BLACK);
            for x in [-0.09, 0.015] {
                m.b(Steel, [x, 0.041, 0.0], [0.007, 0.012, 0.009], 0.002, steel);
                m.lathe(Steel, v3(x - 0.007, 0.062, 0.0), X, &[[0.013, 0.0], [0.0155, 0.0], [0.0155, 0.014], [0.013, 0.014]], 14, steel);
            }
            m.lathe(Steel, v3(0.33, 0.005, 0.0), X, &[[0.021, 0.0], [0.0215, 0.001], [0.0215, 0.013], [0.021, 0.014]], 14, steel);
            m.b(Steel, [0.585, 0.034, 0.0], [0.004, 0.008, 0.0015], 0.0006, steel);
            // Sling, and tape where the wood split.
            m.hose(Leather, &[[0.33, -0.018, 0.0], [0.15, -0.085, 0.012], [-0.1, -0.135, 0.01], [-0.35, -0.135, 0.0], [-0.52, -0.112, 0.0]], 0.005, v3(0.13, 0.08, 0.045));
            for i in 0..3 {
                m.slab(Cloth, v3(-0.225 - i as f32 * 0.014, -0.043 - i as f32 * 0.004, 0.0), v3(0.0065, 0.0235, 0.0215), 0.009, rz(0.38 + 0.1 * i as f32), v3(0.3, 0.27, 0.2));
            }
        }
        "grenade" => {
            // Cast iron pineapple, centred on its middle.
            let c = v3(0.05, 0.065, 0.032);
            m.lathe(Metal, v3(0.0, -0.032, 0.0), Y, &[[0.0, 0.0], [0.016, 0.001], [0.025, 0.012], [0.029, 0.03], [0.026, 0.048], [0.016, 0.061], [0.01, 0.063]], 16, c);
            for i in 0..8 {
                let d = ry(i as f32 * TAU / 8.0) * Z;
                for (y, r) in [(-0.016, 0.0255), (-0.001, 0.0285), (0.014, 0.0255)] {
                    m.slab(Metal, d * r + Y * y, v3(0.0085, 0.006, 0.003), 0.002, ry(i as f32 * TAU / 8.0), c * 1.1);
                }
            }
            m.cyl(Steel, [0.0, 0.03, 0.0], Y, 0.0085, 0.02, STEEL);
            m.b(Steel, [0.017, 0.049, 0.0], [0.016, 0.0012, 0.006], 0.0004, STEEL);
            m.b(Steel, [0.033, 0.022, 0.0], [0.0012, 0.028, 0.006], 0.0004, STEEL);
            m.pipe(Steel, &hoop(v3(0.0, 0.042, 0.024), 0.012), 0.0012, 6, STEEL);
        }
        "crowbar" => {
            let red = v3(0.3, 0.035, 0.02);
            let hook = [v3(0.0, -0.28, 0.0), v3(0.0, -0.1, 0.0), v3(0.0, 0.08, 0.0), v3(0.0, 0.19, 0.0), v3(0.0, 0.236, 0.012), v3(0.0, 0.25, 0.04), v3(0.0, 0.232, 0.066)];
            m.pipe(Metal, &curve(&hook, 5), 0.0105, 6, red);
            m.slab(Steel, v3(0.0, 0.214, 0.08), v3(0.0125, 0.024, 0.0045), 0.002, rx(-0.6), STEEL);
            m.slab(Steel, v3(0.0, -0.292, 0.004), v3(0.0125, 0.027, 0.0045), 0.002, rx(-0.22), STEEL);
            m.pipe(Cloth, &[v3(0.0, -0.21, 0.0), v3(0.0, -0.09, 0.0)], 0.0135, 8, v3(0.07, 0.06, 0.05));
        }
        "wrench" => {
            m.slab(Steel, v3(0.0, 0.06, 0.0), v3(0.0125, 0.1, 0.0055), 0.003, I, STEEL);
            m.slab(Paint, v3(0.0, 0.06, 0.0), v3(0.007, 0.075, 0.006), 0.001, I, STEEL * 0.4);
            m.lathe(Steel, v3(0.0, -0.045, -0.006), Z, &[[0.007, 0.0], [0.014, 0.0], [0.014, 0.012], [0.007, 0.012], [0.007, 0.0]], 14, STEEL);
            m.slab(Steel, v3(-0.004, 0.17, 0.0), v3(0.026, 0.02, 0.0085), 0.005, rz(0.3), STEEL);
            m.slab(Steel, v3(-0.026, 0.2, 0.0), v3(0.009, 0.022, 0.008), 0.003, rz(0.3), STEEL);
            m.slab(Steel, v3(0.012, 0.203, 0.0), v3(0.0075, 0.017, 0.007), 0.003, rz(0.3), STEEL * 0.8);
            m.cyl(Steel, [0.002, 0.178, -0.009], Z, 0.007, 0.018, STEEL * 0.5);
        }

        // ------------------------------------------------------------------ small loot
        "can" => {
            m.lathe(Rust, Vec3::ZERO, Y, &[[0.0, 0.003], [0.034, 0.003], [0.036, 0.0], [0.0375, 0.004], [0.0355, 0.01], [0.0355, 0.1], [0.0375, 0.105], [0.0365, 0.108], [0.034, 0.106], [0.034, 0.02], [0.0, 0.02]], 20, v3(0.6, 0.55, 0.5));
            m.lathe(Paint, v3(0.0, 0.02, 0.0), Y, &[[0.0358, 0.0], [0.0358, 0.055]], 20, v3(0.3, 0.1, 0.05));
            m.slab(Steel, v3(0.0, 0.128, -0.032), v3(0.031, 0.024, 0.0008), 0.0005, rx(-0.35), STEEL);
        }
        "alarm_clock" => {
            let c = v3(0.0, 0.082, 0.0);
            m.lathe(Metal, c - Z * 0.025, Z, &[[0.0, 0.0], [0.05, 0.0], [0.058, 0.008], [0.058, 0.044], [0.055, 0.052], [0.051, 0.052], [0.05, 0.044]], 24, v3(0.08, 0.2, 0.18));
            m.lathe(Paint, c + Z * 0.019, Z, &[[0.05, 0.0], [0.0, 0.0001]], 24, v3(0.5, 0.45, 0.33));
            for i in 0..12 {
                let q = rz(i as f32 * TAU / 12.0);
                m.slab(Paint, c + q * v3(0.0, 0.042, 0.0195), v3(0.0012, 0.004, 0.0006), 0.0002, q, BLACK);
            }
            for (a, l, w) in [(2.1, 0.017, 0.0018), (-0.6, 0.026, 0.0012)] {
                m.slab(Paint, c + rz(a) * v3(0.0, l * 0.8, 0.021), v3(w, l, 0.0006), 0.0003, rz(a), BLACK);
            }
            for s in [-1.0, 1.0] {
                let o = c + v3(s * 0.034, 0.053, 0.0);
                m.lathe(Steel, o, v3(s * 0.55, 1.0, 0.0), &[[0.0, 0.0], [0.004, 0.0], [0.004, 0.006], [0.026, 0.006], [0.024, 0.016], [0.014, 0.025], [0.0, 0.028]], 16, BRASS);
                m.rod(Steel, &[[s * 0.03, 0.04, 0.0], [s * 0.045, 0.0, 0.006]], 0.004, BRASS);
            }
            m.rod(Steel, &[[-0.03, 0.155, 0.0], [-0.012, 0.176, 0.0], [0.012, 0.176, 0.0], [0.03, 0.155, 0.0]], 0.0025, BRASS);
        }
        "boombox" => {
            let c = v3(0.085, 0.085, 0.09);
            m.b(Plastic, [0.0, 0.15, 0.0], [0.33, 0.14, 0.075], 0.02, c);
            m.b(Plastic, [0.0, 0.246, 0.076], [0.31, 0.03, 0.005], 0.003, v3(0.3, 0.3, 0.28));
            for s in [-1.0, 1.0] {
                m.lathe(Metal, v3(s * 0.205, 0.111, 0.074), Z, &[[0.105, 0.0], [0.1, 0.012], [0.09, 0.012], [0.084, 0.002]], 24, v3(0.35, 0.35, 0.33));
                m.lathe(Leather, v3(s * 0.205, 0.111, 0.074), Z, &[[0.084, 0.004], [0.07, 0.008], [0.03, -0.006], [0.026, 0.0], [0.0, 0.004]], 24, BLACK);
                m.rod(Metal, &[[s * 0.3, 0.27, 0.0], [s * 0.3, 0.4, 0.0]], 0.01, c);
            }
            m.rod(Plastic, &[[-0.31, 0.4, 0.0], [0.31, 0.4, 0.0]], 0.015, c);
            m.b(Gloss, [0.0, 0.1, 0.075], [0.075, 0.05, 0.006], 0.004, BLACK);
            for s in [-1.0, 1.0] {
                m.lathe(Plastic, v3(s * 0.028, 0.103, 0.081), Z, &[[0.012, 0.0], [0.012, 0.002], [0.0, 0.002]], 12, Vec3::splat(0.4));
            }
            for i in 0..6 {
                m.b(Plastic, [-0.065 + i as f32 * 0.026, 0.035, 0.078], [0.01, 0.007, 0.006], 0.002, if i == 0 { v3(0.4, 0.05, 0.03) } else { Vec3::splat(0.3) });
            }
            m.b(Paint, [-0.06, 0.246, 0.0815], [0.15, 0.014, 0.001], 0.0004, v3(0.5, 0.45, 0.3));
            m.b(Paint, [-0.1, 0.246, 0.083], [0.0015, 0.014, 0.001], 0.0004, v3(0.5, 0.05, 0.03));
            for x in [0.15, 0.2, 0.25] {
                m.cyl(Metal, [x, 0.246, 0.08], Z, 0.016, 0.014, STEEL);
            }
            m.rod(Steel, &[[0.28, 0.29, -0.05], [0.33, 0.52, -0.05]], 0.003, STEEL);
        }
        "plastic_jug" => {
            let mut c = Clay::new(v3(0.42, 0.42, 0.38));
            c.k = 0.02;
            c.slab([0.0, 0.08, 0.0], [0.07, 0.08, 0.058], 0.022, I);
            c.cap([0.0, 0.16, 0.0], [0.012, 0.215, 0.0], 0.048, 0.02);
            c.cap([-0.03, 0.2, 0.0], [-0.063, 0.165, 0.0], 0.014, 0.014);
            c.cap([-0.063, 0.165, 0.0], [-0.066, 0.1, 0.0], 0.013, 0.014);
            c.ball([-0.036, 0.158, 0.0], [0.013, 0.02, 0.05]).cut().k(0.012);
            c.slab([0.02, 0.085, 0.07], [0.035, 0.04, 0.014], 0.006, I).cut().k(0.004);
            c.mesh(m, 0.0065, Plastic, &|p, c| if p.y < 0.05 { c * v3(0.7, 0.6, 0.4) } else { c });
            m.cyl(Plastic, [0.013, 0.225, 0.0], Y, 0.019, 0.02, v3(0.08, 0.15, 0.4));
        }
        "circuit_board" => {
            m.b(Plastic, [0.0, 0.006, 0.0], [0.19, 0.004, 0.15], 0.001, v3(0.03, 0.12, 0.05));
            for _ in 0..34 {
                let (x, z) = (r.range(-0.17, 0.17), r.range(-0.13, 0.13));
                let (w, d, h) = *r.pick(&[(0.022, 0.01, 0.005), (0.012, 0.012, 0.005), (0.03, 0.013, 0.006), (0.006, 0.004, 0.003)]);
                m.b(Plastic, [x, 0.01 + h, z], [w, h, d], 0.001, *r.pick(&[BLACK, BLACK, v3(0.25, 0.2, 0.1)]));
            }
            for _ in 0..10 {
                m.cyl(Steel, [r.range(-0.17, 0.17), 0.01, r.range(-0.13, 0.13)], Y, 0.006, 0.018, *r.pick(&[v3(0.05, 0.08, 0.25), STEEL, BRASS]));
            }
            for i in 0..18 {
                let (x, z) = (r.range(-0.16, 0.1), -0.14 + i as f32 * 0.016);
                m.b(Steel, [x, 0.0105, z], [r.range(0.02, 0.07), 0.0006, 0.0012], 0.0003, BRASS);
            }
            m.b(Steel, [0.0, 0.016, 0.14], [0.13, 0.008, 0.01], 0.002, BRASS);
        }
        "pump_controller" => {
            m.b(Metal, [0.0, 0.07, 0.0], [0.16, 0.07, 0.11], 0.012, v3(0.42, 0.24, 0.03));
            m.b(Metal, [0.0, 0.142, 0.0], [0.135, 0.004, 0.085], 0.002, DARK);
            for x in [-0.07, 0.035] {
                m.lathe(Steel, v3(x, 0.145, -0.02), Y, &[[0.042, 0.0], [0.044, 0.012], [0.038, 0.014], [0.037, 0.007], [0.0, 0.007]], 20, STEEL);
                m.lathe(Paint, v3(x, 0.153, -0.02), Y, &[[0.037, 0.0], [0.0, 0.0001]], 20, v3(0.5, 0.47, 0.36));
                m.slab(Paint, v3(x + 0.006, 0.155, -0.026), v3(0.0012, 0.0006, 0.018), 0.0003, ry(-0.6), v3(0.4, 0.03, 0.02));
            }
            for i in 0..4 {
                m.lathe(if i == 1 { Glow } else { Gloss }, v3(-0.09 + i as f32 * 0.035, 0.145, 0.055), Y, &[[0.007, 0.0], [0.006, 0.006], [0.0, 0.008]], 9, if i == 1 { v3(0.1, 1.4, 0.3) } else { v3(0.2, 0.03, 0.02) });
            }
            m.cyl(Plastic, [0.09, 0.145, 0.055], Y, 0.017, 0.016, v3(0.35, 0.04, 0.03));
            for (i, z) in [-0.06, 0.0, 0.05].into_iter().enumerate() {
                m.cyl(Steel, [0.155, 0.06, z], X, 0.015, 0.02, STEEL);
                m.hose(Plastic, &[[0.17, 0.06, z], [0.24, 0.055, z + 0.01], [0.27, 0.02, z + 0.03], [0.24 - 0.03 * i as f32, 0.012, z + 0.09]], 0.008, [BLACK, v3(0.3, 0.04, 0.03), v3(0.05, 0.1, 0.3)][i]);
            }
        }
        "atom_clock" => {
            let c = v3(0.33, 0.34, 0.32);
            m.b(Metal, [0.0, 0.09, 0.0], [0.2, 0.08, 0.15], 0.006, c);
            m.b(Metal, [0.0, 0.09, 0.152], [0.215, 0.085, 0.004], 0.002, c * 0.7);
            m.b(Gloss, [-0.06, 0.115, 0.157], [0.11, 0.028, 0.002], 0.001, BLACK * 0.4);
            for i in 0..6 {
                let x = -0.15 + i as f32 * 0.034;
                for (dx, dy, w, h) in [(0.0, 0.016, 0.009, 0.0016), (0.0, -0.016, 0.009, 0.0016), (0.01, 0.008, 0.0016, 0.007), (0.01, -0.008, 0.0016, 0.007), (-0.01, if i % 2 == 0 { 0.008 } else { -0.008 }, 0.0016, 0.007)] {
                    m.b(Glow, [x + dx, 0.115 + dy, 0.1595], [w, h, 0.0005], 0.0002, v3(1.6, 0.2, 0.04));
                }
            }
            for i in 0..5 {
                m.cyl(Plastic, [-0.15 + i as f32 * 0.05, 0.05, 0.155], Z, 0.011, 0.014, BLACK);
            }
            m.cyl(Steel, [0.14, 0.09, 0.155], Z, 0.03, 0.016, STEEL);
            for x in [-0.195, 0.195] {
                m.rod(Steel, &[[x, 0.03, 0.155], [x, 0.03, 0.19], [x, 0.15, 0.19], [x, 0.15, 0.155]], 0.006, STEEL);
            }
            // The tube with the caesium in it.
            m.cyl(Steel, [-0.15, 0.2, -0.03], X, 0.035, 0.3, BRASS);
            for x in [-0.11, 0.1] {
                m.b(Steel, [x, 0.185, -0.03], [0.012, 0.025, 0.04], 0.002, STEEL);
            }
        }
        "radio_tube" => {
            m.cyl(Plastic, [0.0, 0.02, 0.0], Y, 0.045, 0.05, v3(0.14, 0.05, 0.03));
            for i in 0..4 {
                let a = i as f32 * TAU / 4.0 + 0.4;
                m.cyl(Steel, [a.cos() * 0.028, 0.0, a.sin() * 0.028], Y, 0.004, 0.022, BRASS);
            }
            m.lathe(Gloss, v3(0.0, 0.07, 0.0), Y, &[[0.036, 0.0], [0.042, 0.02], [0.07, 0.07], [0.072, 0.12], [0.05, 0.18], [0.03, 0.2], [0.0, 0.205]], 26, v3(0.05, 0.06, 0.065));
            // The metal inside shows through where it touches the glass.
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                m.slab(Steel, v3(a.cos() * 0.0705, 0.165, a.sin() * 0.0705), v3(0.0015, 0.03, 0.012), 0.0005, ry(-a), v3(0.4, 0.38, 0.34));
            }
            m.lathe(Glow, v3(0.0, 0.127, 0.0), Y, &[[0.0675, 0.0], [0.0705, 0.006]], 26, v3(1.3, 0.4, 0.06));
            m.cyl(Steel, [0.0, 0.27, 0.0], Y, 0.014, 0.03, STEEL);
        }
        "magnet_coil" => {
            let copper = v3(0.6, 0.23, 0.08);
            for i in 0..9 {
                let y = 0.012 + i as f32 * 0.013;
                m.lathe(Steel, v3(0.0, y, 0.0), Y, &[[0.11, -0.006], [0.19, -0.006], [0.196, 0.0], [0.19, 0.006], [0.11, 0.006], [0.11, -0.006]], 32, copper * if i % 2 == 0 { 1.0 } else { 0.8 });
            }
            for i in 0..6 {
                m.slab(Cloth, ry(i as f32 * TAU / 6.0) * v3(0.153, 0.064, 0.0), v3(0.05, 0.068, 0.014), 0.004, ry(i as f32 * TAU / 6.0), v3(0.35, 0.3, 0.2));
            }
            m.hose(Plastic, &[[0.19, 0.03, 0.04], [0.25, 0.03, 0.06], [0.27, 0.01, 0.12], [0.22, 0.008, 0.18]], 0.008, v3(0.35, 0.04, 0.03));
            m.hose(Plastic, &[[0.19, 0.09, 0.05], [0.24, 0.06, 0.09], [0.24, 0.01, 0.14], [0.17, 0.008, 0.2]], 0.008, BLACK);
        }
        // Parts of the time machine, standing on its turntable.
        "time_arch" => {
            let (r, h) = (2.0, 1.1);
            let mut path = vec![v3(r, 0.02, 0.0), v3(r, h * 0.5, 0.0)];
            path.extend(arc(v3(0.0, h, 0.0), X, Y, r, 0.0, PI, 26));
            path.extend([v3(-r, h * 0.5, 0.0), v3(-r, 0.02, 0.0)]);
            m.pipe(Metal, &path, 0.055, 12, v3(0.3, 0.31, 0.3));
            for i in 0..11 {
                let a = PI * (i as f32 + 0.5) / 11.0;
                let (p, t) = (v3(a.cos() * r, h + a.sin() * r, 0.0), v3(-a.sin(), a.cos(), 0.0));
                m.lathe(Steel, p - t * 0.11, t, &[[0.05, 0.0], [0.092, 0.0], [0.092, 0.22], [0.05, 0.22]], 14, v3(0.6, 0.24, 0.09));
            }
            for s in [-1.0, 1.0] {
                m.b(Metal, [s * r, 0.05, 0.0], [0.11, 0.05, 0.16], 0.01, v3(0.4, 0.28, 0.04));
                m.hose(Plastic, &[[s * r, 0.12, 0.05], [s * (r + 0.12), 0.5, 0.07], [s * (r + 0.08), 0.9, 0.05], [s * r, 1.2, 0.05]], 0.014, BLACK);
            }
        }
        "time_hoop" => {
            m.pipe(Glow, &arc(Vec3::ZERO, X, Z, 1.84, 0.0, TAU, 48), 0.03, 7, v3(0.03, 0.08, 0.13));
            for i in 0..12 {
                let a = i as f32 * TAU / 12.0;
                m.slab(Steel, v3(a.cos() * 1.84, 0.0, a.sin() * 1.84), v3(0.042, 0.042, 0.09), 0.006, ry(-a), STEEL);
            }
        }
        "laptop" => {
            let c = v3(0.32, 0.3, 0.25);
            m.b(Plastic, [0.0, 0.028, 0.02], [0.31, 0.026, 0.22], 0.01, c);
            for row in 0..5 {
                for k in 0..14 {
                    m.b(Plastic, [-0.26 + k as f32 * 0.04, 0.056, -0.1 + row as f32 * 0.038], [0.017, 0.005, 0.016], 0.003, if (k + row) % 13 == 0 { v3(0.2, 0.19, 0.17) } else { c * 0.75 });
                }
            }
            m.cyl(Plastic, [0.0, 0.052, 0.165], Y, 0.028, 0.009, v3(0.35, 0.06, 0.04));
            let q = rx(-0.35);
            let o = v3(0.0, 0.05, -0.19);
            m.slab(Plastic, o + q * v3(0.0, 0.22, 0.0), v3(0.31, 0.21, 0.016), 0.01, q, c);
            m.slab(Gloss, o + q * v3(0.0, 0.23, 0.0165), v3(0.255, 0.165, 0.002), 0.001, q, v3(0.012, 0.02, 0.016));
            for (a, l) in [(0.4, 0.13), (1.7, 0.1), (3.0, 0.12), (4.6, 0.09)] {
                m.slab(Paint, o + q * (v3(0.08, 0.26, 0.0188) + rz(a) * v3(0.0, l / 2.0, 0.0)), v3(0.001, l / 2.0, 0.0005), 0.0002, q * rz(a), Vec3::splat(0.25));
            }
        }
        "camera" => {
            m.b(Leather, [0.0, 0.045, 0.0], [0.068, 0.03, 0.02], 0.006, BLACK);
            m.b(Steel, [0.0, 0.082, 0.0], [0.069, 0.009, 0.02], 0.005, STEEL * 1.3);
            m.b(Steel, [0.0, 0.01, 0.0], [0.069, 0.006, 0.02], 0.004, STEEL * 1.3);
            m.b(Steel, [0.0, 0.1, 0.0], [0.024, 0.014, 0.018], 0.008, STEEL * 1.3);
            m.lathe(Steel, v3(0.0, 0.048, 0.018), Z, &[[0.032, 0.0], [0.032, 0.012], [0.028, 0.014], [0.028, 0.05], [0.031, 0.052], [0.031, 0.066], [0.026, 0.067], [0.022, 0.056]], 22, BLACK);
            m.lathe(Gloss, v3(0.0, 0.048, 0.072), Z, &[[0.0235, 0.0], [0.016, 0.005], [0.0, 0.007]], 18, v3(0.03, 0.02, 0.07));
            for i in 0..14 {
                let q = rz(i as f32 * TAU / 14.0);
                m.slab(Steel, v3(0.0, 0.048, 0.045) + q * v3(0.0, 0.028, 0.0), v3(0.0025, 0.0015, 0.01), 0.0006, q, DARK);
            }
            m.cyl(Steel, [0.047, 0.09, 0.0], Y, 0.011, 0.009, STEEL);
            m.cyl(Steel, [-0.048, 0.09, 0.0], Y, 0.013, 0.007, STEEL);
            m.hose(Leather, &[[-0.07, 0.08, 0.0], [-0.12, 0.03, 0.02], [-0.1, 0.006, 0.09], [0.02, 0.006, 0.13], [0.12, 0.006, 0.08], [0.11, 0.03, 0.01], [0.07, 0.08, 0.0]], 0.0045, v3(0.1, 0.06, 0.035));
        }
        "bulb" => {
            let q = v3(1.0, 0.12, 0.3);
            m.lathe(Gloss, v3(0.0, 0.03, 0.0), q, &[[0.013, 0.0], [0.014, 0.008], [0.024, 0.024], [0.03, 0.042], [0.028, 0.058], [0.017, 0.07], [0.0, 0.074]], 18, v3(0.45, 0.45, 0.4));
            m.lathe(Steel, v3(0.0, 0.03, 0.0), -q, &[[0.0135, 0.0], [0.012, 0.004], [0.0135, 0.007], [0.012, 0.011], [0.0135, 0.014], [0.012, 0.018], [0.0135, 0.021], [0.008, 0.026], [0.004, 0.031], [0.0, 0.032]], 14, BRASS);
        }
        "cassette_player" => {
            m.b(Plastic, [0.0, 0.017, 0.0], [0.058, 0.017, 0.042], 0.005, v3(0.05, 0.1, 0.3));
            m.b(Steel, [0.0, 0.0345, -0.004], [0.052, 0.0012, 0.03], 0.0005, STEEL * 1.4);
            m.b(Gloss, [0.0, 0.0352, -0.004], [0.032, 0.0012, 0.013], 0.0005, BLACK);
            for i in 0..4 {
                m.b(Plastic, [-0.03 + i as f32 * 0.02, 0.02, 0.044], [0.008, 0.006, 0.004], 0.0015, if i == 3 { v3(0.45, 0.13, 0.03) } else { STEEL });
            }
            for s in [-1.0, 1.0] {
                m.lathe(Cloth, v3(0.1 + s * 0.012, 0.018, s * 0.05), v3(0.4, 1.0, s * 0.2), &[[0.0, -0.01], [0.024, -0.01], [0.027, 0.0], [0.024, 0.01], [0.0, 0.011]], 14, v3(0.45, 0.17, 0.04));
            }
            m.hose(Steel, &[[0.088, 0.02, -0.05], [0.14, 0.03, -0.06], [0.19, 0.012, 0.0], [0.15, 0.03, 0.06], [0.112, 0.02, 0.05]], 0.003, STEEL);
            m.hose(Plastic, &[[0.055, 0.01, 0.02], [0.075, 0.003, 0.05], [0.06, 0.003, 0.09], [0.1, 0.006, 0.07]], 0.0018, BLACK);
        }
        "handheld" => {
            use crate::handheld::{AT, SCREEN};
            let (rubber, tablet) = (v3(0.03, 0.03, 0.032), v3(0.1, 0.105, 0.09));
            // The middle: a steel tub with a thick rim round the screen.
            m.b(Metal, [0.0, 0.0, -0.022], [0.224, 0.135, 0.017], 0.005, tablet);
            m.b(Gloss, [0.0, 0.0, -0.006], [SCREEN.x + 0.004, SCREEN.y + 0.004, 0.005], 0.001, BLACK * 0.3);
            for s in [-1.0, 1.0] {
                m.b(Metal, [0.0, s * (SCREEN.y + 0.0125), -0.003], [0.224, 0.0105, 0.009], 0.003, tablet);
                m.b(Metal, [s * (SCREEN.x + 0.013), 0.0, -0.003], [0.011, 0.114, 0.009], 0.003, tablet);
                for x in [-0.212, -0.1, 0.0, 0.1, 0.212] {
                    m.screw([x, s * (SCREEN.y + 0.0125), 0.006], Z, 0.0045);
                }
                // The controllers, one blue and one red.
                let paint = if s < 0.0 { v3(0.02, 0.27, 0.42) } else { v3(0.5, 0.06, 0.045) };
                m.b(Metal, [s * 0.268, 0.0, -0.02], [0.043, 0.134, 0.02], 0.01, paint);
                m.b(Steel, [s * 0.2255, 0.0, -0.012], [0.0025, 0.13, 0.014], 0.001, STEEL);
            }
            // Speaker slots and a lamp.
            for i in 0..5 {
                m.b(Paint, [-0.266 + (i as f32 - 2.0) * 0.007, -0.098, 0.0002], [0.0016, 0.011, 0.0005], 0.0002, BLACK * 0.3);
            }
            m.b(Glow, [-0.234, 0.112, 0.0005], [0.003, 0.003, 0.001], 0.0005, v3(0.1, 1.4, 0.3));
            // The generator: a finned drum on brackets, hot at both ends.
            let (y, z) = (0.18, -0.035);
            let drum = v3(0.13, 0.125, 0.115);
            m.cyl(Metal, [-0.18, y, z], X, 0.022, 0.36, drum);
            for i in 0..12 {
                let q = rx(i as f32 * TAU / 12.0);
                for s in [-1.0, 1.0] {
                    m.slab(Metal, v3(s * 0.084, y, z) + q * v3(0.0, 0.032, 0.0), v3(0.074, 0.013, 0.0012), 0.0004, q, drum * 0.8);
                }
            }
            for s in [-1.0, 1.0] {
                m.lathe(Glow, v3(s * 0.17 - 0.004, y, z), X, &[[0.0226, 0.0], [0.0226, 0.008]], 16, v3(1.5, 0.4, 0.06));
                m.cyl(Steel, [s * 0.187 - 0.007, y, z], X, 0.027, 0.014, STEEL);
                m.b(Steel, [s * 0.168, 0.148, z], [0.012, 0.022, 0.014], 0.002, STEEL);
                m.hose(Plastic, &[[s * 0.194, y, z], [s * 0.222, y + 0.004, z], [s * 0.232, y - 0.022, z], [s * 0.226, 0.13, z]], 0.006, [rubber, v3(0.35, 0.05, 0.03)][(s > 0.0) as usize]);
            }
            // The warning on it.
            let o = v3(0.0, y, z + 0.047);
            m.b(Metal, [0.0, y, z + 0.043], [0.027, 0.027, 0.003], 0.001, v3(0.6, 0.42, 0.03));
            for i in 0..3 {
                let a = PI / 6.0 + i as f32 * TAU / 3.0;
                m.geo.mat = Paint;
                let at = |k: usize, r: f32| o + rz(a + (k as f32 / 6.0 - 0.5) * PI / 3.0) * X * r;
                (0..6).for_each(|k| m.geo.face(at(k, 0.0075), at(k, 0.021), at(k + 1, 0.021), at(k + 1, 0.0075), BLACK));
            }
            m.cyl(Paint, (o - Z * 0.001).into(), Z, 0.0045, 0.0015, BLACK);
            // Wells the sticks sit in.
            for i in [1, 3] {
                m.lathe(Steel, AT[i], Z, &[[0.03, -0.001], [0.029, 0.004], [0.025, 0.005], [0.023, 0.0005], [0.0, 0.0005]], 22, STEEL);
            }
            m.bind(0);
            // Everything that moves.
            for i in [1, 3] {
                m.lathe(Plastic, AT[i], Z, &[[0.009, 0.0], [0.008, 0.004], [0.017, 0.005], [0.0185, 0.007], [0.0185, 0.01], [0.016, 0.012], [0.0135, 0.0112], [0.0, 0.01]], 20, rubber * 1.3);
                m.bind(i as u8);
            }
            for h in [[0.026, 0.0085, 0.006], [0.0085, 0.026, 0.006]] {
                m.b(Plastic, (AT[2] + Z * 0.004).into(), h, 0.002, rubber * 1.6);
            }
            m.bind(2);
            for (i, c) in [(4, v3(0.5, 0.06, 0.04)), (5, v3(0.5, 0.36, 0.04)), (6, v3(0.05, 0.16, 0.5)), (7, v3(0.06, 0.36, 0.1))] {
                m.cyl(Plastic, (AT[i] - Z * 0.002).into(), Z, 0.0105, 0.012, c);
                m.bind(i as u8);
            }
            for i in [8, 9] {
                m.b(Plastic, AT[i].into(), [0.026, 0.009, 0.016], 0.004, rubber * 1.6);
                m.bind(i as u8);
            }
            m.cyl(Plastic, (AT[10] - Z * 0.002).into(), Z, 0.009, 0.007, v3(0.3, 0.3, 0.27));
            m.bind(10);
        }

        // What junk is broken down into.
        "steel_bits" => {
            for (i, a) in [(0, 0.3), (1, -0.5), (2, 0.1)] {
                let q = ry(a);
                let y = 0.008 + i as f32 * 0.014;
                m.slab(Steel, v3(0.0, y, 0.01 * i as f32), v3(0.1 - 0.01 * i as f32, 0.006, 0.022), 0.001, q, STEEL);
                m.slab(Steel, v3(0.0, y + 0.012, 0.01 * i as f32) + q * v3(0.0, 0.0, -0.018), v3(0.1 - 0.01 * i as f32, 0.012, 0.004), 0.001, q, STEEL * 0.8);
            }
        }
        "wood_bits" => {
            for (i, a) in [(0, 0.25), (1, -0.35), (2, 0.05)] {
                m.slab(Planks, v3(0.0, 0.012 + i as f32 * 0.024, 0.0), v3(0.15 - 0.02 * i as f32, 0.011, 0.028), 0.002, ry(a), v3(0.5, 0.38, 0.24));
            }
        }
        "plastic_bits" => {
            for (i, c) in [v3(0.5, 0.07, 0.05), v3(0.06, 0.2, 0.4), v3(0.5, 0.48, 0.4), v3(0.5, 0.35, 0.05)].into_iter().enumerate() {
                let a = i as f32 * 1.7;
                m.slab(Plastic, v3(a.cos() * 0.035, 0.02 + 0.012 * i as f32, a.sin() * 0.035), v3(0.045, 0.004, 0.03), 0.002, ry(a) * rx(0.35) * rz(0.2 * a), c);
            }
        }
        "glass_bits" => {
            for i in 0..5 {
                let a = i as f32 * 1.26;
                m.slab(Gloss, v3(a.cos() * 0.03, 0.05, a.sin() * 0.03), v3(0.02, 0.048 - 0.005 * i as f32, 0.002), 0.001, ry(-a) * rz(0.3) * rx(0.25), v3(0.2, 0.3, 0.28));
            }
        }
        "copper_coil" => {
            for i in 0..5 {
                let r = 0.045 + 0.003 * (i % 2) as f32;
                m.pipe(Metal, &hoop(v3(0.0, 0.006 + i as f32 * 0.009, 0.0), r), 0.0055, 6, v3(0.45, 0.17, 0.06));
            }
        }
        "chips" => {
            for (i, (x, z)) in [(-0.03, -0.015), (0.03, -0.02), (0.0, 0.028)].into_iter().enumerate() {
                let q = ry(0.4 * i as f32);
                let c = v3(x, 0.009, z);
                m.slab(Plastic, c, v3(0.022, 0.005, 0.011), 0.001, q, BLACK);
                for k in 0..6 {
                    for s in [-1.0, 1.0] {
                        m.slab(Steel, c + q * v3(-0.0175 + 0.007 * k as f32, -0.004, s * 0.013), v3(0.0014, 0.005, 0.002), 0.0004, q, STEEL);
                    }
                }
            }
        }
        "glue" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.024, 0.0], [0.026, 0.004], [0.026, 0.085], [0.02, 0.098], [0.008, 0.104], [0.004, 0.135], [0.0, 0.135]], 18, v3(0.55, 0.52, 0.42));
            m.lathe(Paint, v3(0.0, 0.02, 0.0), Y, &[[0.0264, 0.0], [0.0264, 0.05]], 18, v3(0.5, 0.35, 0.05));
        }
        "flask" => {
            m.lathe(Gloss, Vec3::ZERO, Y, &[[0.0, 0.0], [0.032, 0.0], [0.035, 0.005], [0.035, 0.07], [0.014, 0.09], [0.013, 0.11]], 20, v3(0.16, 0.07, 0.02));
            m.cyl(Plastic, [0.0, 0.108, 0.0], Y, 0.017, 0.02, BLACK);
            m.lathe(Paint, v3(0.0, 0.018, 0.0), Y, &[[0.0354, 0.0], [0.0354, 0.04]], 20, v3(0.5, 0.47, 0.38));
        }
        "bleach" => {
            m.b(Plastic, [0.0, 0.09, 0.0], [0.05, 0.09, 0.034], 0.015, v3(0.5, 0.5, 0.46));
            m.cyl(Plastic, [0.0, 0.178, 0.0], Y, 0.019, 0.035, v3(0.05, 0.14, 0.4));
            m.b(Paint, [0.0, 0.085, 0.0342], [0.038, 0.045, 0.0006], 0.0003, v3(0.05, 0.14, 0.4));
            m.b(Paint, [0.0, 0.1, 0.0348], [0.026, 0.008, 0.0006], 0.0003, v3(0.5, 0.5, 0.46));
        }
        "pills_white" | "pills_brown" => {
            let (c, label) = if name == "pills_white" { (v3(0.5, 0.5, 0.46), v3(0.5, 0.28, 0.03)) } else { (v3(0.22, 0.09, 0.02), v3(0.5, 0.48, 0.4)) };
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.022, 0.0], [0.024, 0.003], [0.024, 0.055], [0.019, 0.062], [0.019, 0.066]], 18, c);
            m.cyl(Plastic, [0.0, 0.064, 0.0], Y, 0.022, 0.015, v3(0.5, 0.5, 0.48));
            m.lathe(Paint, v3(0.0, 0.012, 0.0), Y, &[[0.0244, 0.0], [0.0244, 0.034]], 18, label);
        }
        "syringe_blue" | "syringe_red" => {
            // Lying down, ready filled.
            let c = if name == "syringe_blue" { v3(0.05, 0.16, 0.4) } else { v3(0.45, 0.03, 0.02) };
            m.cyl(Gloss, [-0.045, 0.012, 0.0], X, 0.01, 0.08, c);
            m.cyl(Plastic, [0.035, 0.012, 0.0], X, 0.006, 0.012, v3(0.5, 0.5, 0.48));
            m.cyl(Steel, [0.047, 0.012, 0.0], X, 0.0011, 0.04, STEEL);
            m.cyl(Plastic, [-0.049, 0.012, 0.0], X, 0.0165, 0.004, v3(0.5, 0.5, 0.48));
            m.cyl(Plastic, [-0.085, 0.012, 0.0], X, 0.004, 0.038, v3(0.5, 0.5, 0.48));
            m.cyl(Plastic, [-0.088, 0.012, 0.0], X, 0.012, 0.004, v3(0.5, 0.5, 0.48));
        }
        "inhaler" => {
            m.b(Plastic, [0.0, 0.032, 0.0], [0.015, 0.032, 0.014], 0.006, v3(0.45, 0.1, 0.04));
            m.b(Plastic, [0.0, 0.014, 0.026], [0.012, 0.011, 0.018], 0.005, v3(0.45, 0.1, 0.04));
            m.b(Paint, [0.0, 0.014, 0.0443], [0.009, 0.008, 0.0006], 0.0003, BLACK);
            m.cyl(Steel, [0.0, 0.05, 0.0], Y, 0.011, 0.04, v3(0.4, 0.4, 0.4));
        }
        "coins" => {
            for (i, (x, z)) in [(0.0, 0.0), (0.004, 0.003), (-0.003, 0.002), (0.028, 0.012), (-0.02, 0.025)].into_iter().enumerate() {
                m.cyl(Steel, [x, if i < 3 { i as f32 * 0.0024 } else { 0.0 }, z], Y, 0.0135, 0.0022, if i % 2 == 0 { BRASS } else { v3(0.4, 0.4, 0.4) });
            }
        }
        "rags" => {
            for i in 0..4 {
                m.slab(Cloth, v3(0.004 * i as f32, 0.009 + i as f32 * 0.016, 0.0), v3(0.075 - 0.004 * i as f32, 0.009, 0.055), 0.007, ry(0.12 * i as f32 - 0.2), [v3(0.3, 0.27, 0.2), v3(0.14, 0.18, 0.2)][i % 2]);
            }
        }
        "water_bottle" => {
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0, 0.0], [0.03, 0.0], [0.033, 0.006], [0.033, 0.14], [0.014, 0.18], [0.014, 0.195]], 18, v3(0.16, 0.3, 0.38));
            m.lathe(Paint, v3(0.0, 0.06, 0.0), Y, &[[0.0334, 0.0], [0.0334, 0.05]], 18, v3(0.45, 0.45, 0.42));
            m.cyl(Plastic, [0.0, 0.2, 0.0], Y, 0.016, 0.018, v3(0.05, 0.14, 0.4));
        }
        "bandage" => {
            m.cyl(Cloth, [0.0, 0.028, 0.0], X, 0.028, 0.07, v3(0.5, 0.48, 0.42));
            m.b(Cloth, [0.0, 0.003, 0.04], [0.035, 0.002, 0.04], 0.001, v3(0.5, 0.48, 0.42));
        }
        "oil_bottle" => {
            m.b(Plastic, [0.0, 0.06, 0.0], [0.045, 0.06, 0.024], 0.012, v3(0.06, 0.12, 0.07));
            m.cyl(Plastic, [0.018, 0.118, 0.0], Y, 0.014, 0.028, v3(0.45, 0.07, 0.04));
            m.b(Paint, [0.0, 0.055, 0.0242], [0.032, 0.03, 0.0006], 0.0003, v3(0.5, 0.4, 0.1));
        }
        "screws" => {
            for i in 0..5 {
                let a = i as f32 * 1.26 + 0.3;
                let (o, axis) = (v3(a.cos() * 0.012, 0.006, a.sin() * 0.012), v3(a.cos(), 0.0, a.sin()));
                m.cyl(Steel, o.into(), axis, 0.0025, 0.03, STEEL);
                (0..6).for_each(|k| m.cyl(Steel, (o + axis * (0.004 + 0.004 * k as f32)).into(), axis, 0.0036, 0.0016, STEEL));
                m.cyl(Steel, (o + axis * 0.03).into(), axis, 0.006, 0.004, STEEL);
            }
        }
        "armour_plate" => {
            for s in [-1.0, 1.0] {
                m.slab(Metal, v3(s * 0.085, 0.2, 0.0), v3(0.088, 0.19, 0.006), 0.003, ry(s * 0.35), v3(0.16, 0.17, 0.15));
                m.b(Cloth, [s * 0.11, 0.42, -0.03], [0.022, 0.06, 0.004], 0.002, v3(0.2, 0.17, 0.1));
                for y in [0.05, 0.2, 0.35] {
                    m.cyl(Steel, [s * 0.05, y, 0.012], Z, 0.008, 0.012, STEEL);
                }
            }
            m.b(Metal, [0.0, 0.2, 0.034], [0.03, 0.19, 0.004], 0.002, v3(0.3, 0.08, 0.05));
        }
        "tape" => {
            let w = v3(0.48, 0.45, 0.38);
            m.lathe(Cloth, Vec3::ZERO, Y, &[[0.022, 0.0], [0.04, 0.0], [0.042, 0.002], [0.042, 0.028], [0.04, 0.03], [0.022, 0.03]], 24, w);
            m.lathe(Plastic, Vec3::ZERO, Y, &[[0.0225, 0.0301], [0.0185, 0.0301], [0.0185, 0.0], [0.0225, 0.0]], 24, v3(0.4, 0.05, 0.03));
            m.slab(Cloth, v3(0.035, 0.015, 0.04), v3(0.022, 0.015, 0.0008), 0.0004, ry(-0.25), w);
        }
        "radflush" => {
            // Drip bag.
            let mut c = Clay::new(v3(0.42, 0.24, 0.05));
            c.k = 0.02;
            c.slab([0.0, 0.022, 0.0], [0.055, 0.02, 0.08], 0.018, I);
            c.slab([0.0, 0.02, -0.09], [0.03, 0.005, 0.02], 0.004, I);
            c.mesh(m, 0.007, Gloss, &plain);
            m.b(Paint, [0.0, 0.0432, 0.005], [0.034, 0.001, 0.045], 0.0005, v3(0.55, 0.52, 0.42));
            for i in 0..3 {
                // The trefoil.
                let q = ry(i as f32 * TAU / 3.0);
                m.slab(Paint, v3(0.0, 0.0445, -0.008) + q * v3(0.0, 0.0, 0.012), v3(0.0065, 0.0006, 0.006), 0.0002, q, BLACK);
            }
            m.b(Paint, [0.0, 0.0445, 0.032], [0.024, 0.0006, 0.004], 0.0002, v3(0.4, 0.04, 0.03));
            m.hose(Plastic, &[[0.0, 0.02, 0.08], [0.01, 0.008, 0.12], [0.07, 0.004, 0.11], [0.09, 0.004, 0.03], [0.075, 0.004, -0.05]], 0.0035, v3(0.45, 0.42, 0.35));
        }
        "drill" => {
            let c = v3(0.42, 0.25, 0.03);
            let mut k = Clay::new(c);
            k.k = 0.018;
            k.cap([-0.07, 0.165, 0.0], [0.03, 0.165, 0.0], 0.031, 0.029);
            k.cap([-0.055, 0.15, 0.0], [-0.075, 0.05, 0.0], 0.018, 0.017).s(1.15, 1.0, 0.9);
            k.slab([-0.065, 0.02, 0.0], [0.045, 0.021, 0.03], 0.007, I).col(BLACK);
            k.mesh(m, 0.0065, Plastic, &|p, c| if p.x < -0.082 && p.y > 0.13 { BLACK } else { c });
            m.lathe(Steel, v3(0.05, 0.165, 0.0), X, &[[0.0, 0.0], [0.022, 0.0], [0.023, 0.025], [0.012, 0.045], [0.0, 0.045]], 14, DARK);
            m.cyl(Steel, [0.09, 0.165, 0.0], X, 0.0035, 0.07, STEEL);
            m.slab(Plastic, v3(-0.036, 0.118, 0.0), v3(0.007, 0.015, 0.008), 0.004, rz(0.2), BLACK);
        }
        "jerrycan" => {
            let c = v3(0.13, 0.15, 0.07);
            m.b(Metal, [0.0, 0.2, 0.0], [0.17, 0.2, 0.078], 0.03, c);
            for s in [-1.0, 1.0] {
                // Pressed cross.
                for a in [0.72, -0.72] {
                    m.slab(Metal, v3(0.0, 0.2, s * 0.078), v3(0.012, 0.17, 0.005), 0.004, rz(a), c * 0.85);
                }
                m.rod(Metal, &[[-0.09, 0.39, s * 0.04], [-0.085, 0.425, s * 0.04], [0.07, 0.425, s * 0.04], [0.075, 0.39, s * 0.04]], 0.008, c);
            }
            m.rod(Metal, &[[-0.09, 0.39, 0.0], [-0.085, 0.43, 0.0], [0.07, 0.43, 0.0], [0.075, 0.39, 0.0]], 0.008, c);
            m.cyl(Metal, [0.125, 0.38, 0.0], v3(0.4, 1.0, 0.0), 0.027, 0.05, c * 0.8);
            m.b(Steel, [0.14, 0.437, 0.0], [0.032, 0.006, 0.013], 0.003, STEEL * 0.7);
        }
        "spray_can" => can(m, 0.0, 0.0, 0.155, v3(0.05, 0.12, 0.36), v3(0.5, 0.12, 0.03)),
        "spray_paint" => {
            can(m, -0.05, 0.0, 0.2, v3(0.42, 0.42, 0.38), v3(0.4, 0.04, 0.03));
            can(m, 0.04, 0.03, 0.2, v3(0.42, 0.42, 0.38), v3(0.04, 0.04, 0.05));
            // One has rolled over.
            m.lathe(Metal, v3(-0.02, 0.032, 0.11), v3(1.0, 0.0, 0.3), &[[0.0, 0.0], [0.03, 0.0], [0.031, 0.004], [0.031, 0.15], [0.018, 0.166], [0.0, 0.168]], 16, v3(0.42, 0.42, 0.38));
            m.lathe(Paint, v3(-0.02, 0.032, 0.11), v3(1.0, 0.0, 0.3), &[[0.0315, 0.02], [0.0315, 0.11]], 16, v3(0.5, 0.35, 0.03));
        }
        "raw_meat" | "cooked_meat" => {
            // A leg on its side, with the bone sticking out.
            let raw = name == "raw_meat";
            let (meat, bone) = if raw { (v3(0.42, 0.06, 0.05), v3(0.62, 0.56, 0.46)) } else { (v3(0.17, 0.065, 0.025), v3(0.5, 0.4, 0.27)) };
            m.lathe(Paint, v3(-0.11, 0.05, 0.0), X, &[[0.0, 0.0], [0.03, 0.006], [0.046, 0.03], [0.05, 0.06], [0.044, 0.1], [0.03, 0.14], [0.019, 0.17], [0.0, 0.176]], 20, meat);
            m.pipe(Paint, &[v3(0.05, 0.05, 0.0), v3(0.135, 0.05, 0.0)], 0.009, 8, bone);
            for z in [-0.009, 0.009] {
                m.lathe(Paint, v3(0.126, 0.05, z), X, &[[0.0, 0.0], [0.012, 0.005], [0.014, 0.013], [0.009, 0.022], [0.0, 0.025]], 10, bone);
            }
        }
        "brass_pot" => {
            m.lathe(Steel, Vec3::ZERO, Y, &[[0.0, 0.0], [0.09, 0.0], [0.13, 0.03], [0.148, 0.09], [0.14, 0.155], [0.115, 0.19], [0.112, 0.205], [0.13, 0.22], [0.128, 0.225], [0.108, 0.208], [0.11, 0.185], [0.13, 0.15], [0.13, 0.08], [0.0, 0.03]], 28, BRASS);
            m.pipe(Steel, &arc(v3(0.0, 0.2, 0.0), X, v3(0.0, 0.7, 0.7), 0.125, 0.0, PI, 14), 0.005, 6, BRASS * 0.8);
        }
        "gamepad" => {
            let mut c = Clay::new(v3(0.1, 0.1, 0.11));
            c.k = 0.03;
            c.slab([0.0, 0.028, -0.02], [0.12, 0.018, 0.05], 0.016, I);
            for s in [-1.0, 1.0] {
                c.cap([s * 0.12, 0.028, -0.02], [s * 0.15, 0.024, 0.1], 0.024, 0.018).s(1.6, 1.0, 1.0);
            }
            c.mesh(m, 0.009, Plastic, &plain);
            for s in [-1.0, 1.0] {
                m.cyl(Plastic, [s * 0.05, 0.045, 0.015], Y, 0.02, 0.02, BLACK);
            }
            m.b(Plastic, [-0.12, 0.052, -0.03], [0.022, 0.006, 0.007], 0.002, BLACK);
            m.b(Plastic, [-0.12, 0.052, -0.03], [0.007, 0.006, 0.022], 0.002, BLACK);
            for (i, c) in [v3(0.5, 0.05, 0.03), v3(0.05, 0.3, 0.08), v3(0.05, 0.1, 0.45), v3(0.5, 0.35, 0.03)].into_iter().enumerate() {
                let (z, x) = (i as f32 * TAU / 4.0).sin_cos();
                m.cyl(Plastic, [0.12 + x * 0.017, 0.045, -0.03 + z * 0.017], Y, 0.0075, 0.012, c);
            }
            m.hose(Plastic, &[[0.0, 0.03, -0.07], [0.02, 0.01, -0.13], [-0.08, 0.005, -0.19], [-0.17, 0.005, -0.14]], 0.004, BLACK);
        }
        "thermos" => {
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.0], [0.042, 0.0], [0.045, 0.006], [0.045, 0.2], [0.032, 0.23], [0.032, 0.24]], 22, v3(0.07, 0.16, 0.1));
            m.lathe(Steel, v3(0.0, 0.235, 0.0), Y, &[[0.034, 0.0], [0.036, 0.004], [0.034, 0.065], [0.03, 0.07], [0.0, 0.07]], 20, STEEL);
            for y in [0.05, 0.12, 0.185] {
                m.lathe(Plastic, v3(0.0, y, 0.0), v3(0.06, 1.0, 0.03), &[[0.0455, -0.012], [0.0475, -0.01], [0.0475, 0.01], [0.0455, 0.012]], 22, v3(0.35, 0.35, 0.33));
            }
            m.rod(Plastic, &[[0.042, 0.2, 0.0], [0.085, 0.19, 0.0], [0.085, 0.09, 0.0], [0.042, 0.08, 0.0]], 0.007, BLACK);
        }
        "microwave" => {
            let c = v3(0.38, 0.35, 0.28);
            m.b(Metal, [0.0, 0.26, 0.0], [0.48, 0.25, 0.32], 0.015, c);
            m.b(Plastic, [-0.12, 0.26, 0.33], [0.34, 0.225, 0.018], 0.01, v3(0.2, 0.12, 0.06));
            m.b(Gloss, [-0.14, 0.265, 0.348], [0.25, 0.16, 0.004], 0.003, BLACK * 0.6);
            m.rod(Steel, &[[0.18, 0.1, 0.35], [0.18, 0.11, 0.38], [0.18, 0.41, 0.38], [0.18, 0.42, 0.35]], 0.01, STEEL * 1.3);
            m.b(Metal, [0.345, 0.26, 0.325], [0.105, 0.225, 0.012], 0.006, BLACK * 2.0);
            m.b(Paint, [0.345, 0.42, 0.338], [0.08, 0.025, 0.002], 0.001, v3(0.03, 0.06, 0.04));
            for y in [0.32, 0.2] {
                m.lathe(Metal, v3(0.345, y, 0.335), Z, &[[0.045, 0.0], [0.04, 0.02], [0.0, 0.024]], 18, STEEL * 1.4);
                m.b(Paint, [0.345, y + 0.025, 0.359], [0.004, 0.014, 0.002], 0.001, v3(0.4, 0.05, 0.03));
            }
        }
        "propane_tank" => {
            let c = v3(0.38, 0.38, 0.35);
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.0, 0.03], [0.1, 0.03], [0.12, 0.0], [0.125, 0.0], [0.125, 0.04], [0.155, 0.075], [0.165, 0.12], [0.165, 0.215]], 28, c);
            m.lathe(Metal, Vec3::ZERO, Y, &[[0.168, 0.21], [0.168, 0.225], [0.165, 0.225], [0.165, 0.33], [0.15, 0.39], [0.1, 0.43], [0.04, 0.44], [0.0, 0.44]], 28, c);
            m.lathe(Steel, v3(0.0, 0.43, 0.0), Y, &[[0.02, 0.0], [0.02, 0.05], [0.028, 0.055], [0.028, 0.075], [0.0, 0.078]], 12, BRASS);
            for a in [0.4, 2.5, 4.6] {
                let q = ry(a);
                m.slab(Metal, q * v3(0.0, 0.475, 0.115), v3(0.05, 0.06, 0.004), 0.003, q, c);
            }
            m.lathe(Metal, v3(0.0, 0.525, 0.0), Y, &[[0.11, 0.0], [0.122, 0.0], [0.122, 0.018], [0.11, 0.018]], 24, c);
            m.lathe(Paint, v3(0.0, 0.25, 0.0), Y, &[[0.1657, 0.0], [0.1657, 0.05]], 28, v3(0.42, 0.06, 0.03));
        }
        "rubber_duck" => {
            let y = v3(0.55, 0.38, 0.03);
            let mut c = Clay::new(y);
            c.k = 0.035;
            c.ball([0.0, 0.075, -0.01], [0.085, 0.075, 0.115]);
            c.cap([0.0, 0.1, -0.09], [0.0, 0.145, -0.145], 0.04, 0.012);
            c.ball([0.0, 0.2, 0.06], [0.062, 0.062, 0.062]).k(0.02);
            for s in [-1.0, 1.0] {
                c.ball([s * 0.08, 0.095, -0.02], [0.018, 0.04, 0.065]).k(0.012);
            }
            c.slab([0.0, 0.187, 0.125], [0.028, 0.007, 0.026], 0.006, rx(-0.12)).k(0.008).col(v3(0.5, 0.13, 0.02));
            c.slab([0.0, 0.0, 0.0], [0.2, 0.006, 0.2], 0.001, I).cut().k(0.01);
            c.mesh(m, 0.0085, Plastic, &plain);
            for s in [-1.0, 1.0] {
                m.lathe(Gloss, v3(s * 0.031, 0.222, 0.109), v3(s * 0.5, 0.3, 1.0), &[[0.0115, 0.0], [0.008, 0.004], [0.0, 0.0055]], 12, BLACK);
            }
        }
        "rations" => {
            for (i, (x, y, q)) in [(0.0, 0.03, 0.05f32), (0.015, 0.09, -0.12), (-0.01, 0.148, 0.2)].into_iter().enumerate() {
                let c = [v3(0.24, 0.2, 0.11), v3(0.16, 0.17, 0.09), v3(0.24, 0.2, 0.11)][i];
                m.slab(Cloth, v3(x, y, 0.0), v3(0.12, 0.028, 0.075), 0.008, ry(q), c);
                m.slab(Paint, v3(x, y + 0.0285, 0.0) + ry(q) * v3(-0.02, 0.0, 0.0), v3(0.06, 0.0006, 0.03), 0.0003, ry(q), v3(0.45, 0.42, 0.33));
                m.slab(Paint, v3(x, y + 0.0292, 0.0) + ry(q) * v3(-0.02, 0.0, -0.012), v3(0.045, 0.0006, 0.006), 0.0002, ry(q), BLACK);
            }
            m.hose(Cloth, &[[-0.05, 0.0, 0.079], [-0.05, 0.1, 0.086], [-0.045, 0.18, 0.06], [-0.03, 0.18, -0.06], [-0.04, 0.09, -0.085], [-0.05, 0.0, -0.079]], 0.0025, v3(0.35, 0.28, 0.17));
        }
        "fish_can" => {
            for (i, y) in [0.0, 0.029].into_iter().enumerate() {
                let c = [v3(0.42, 0.06, 0.03), v3(0.05, 0.13, 0.32)][i];
                let q = ry(i as f32 * 0.35);
                m.slab(Steel, v3(0.0, y + 0.014, 0.0), v3(0.065, 0.014, 0.042), 0.012, q, BRASS * 1.2);
                m.slab(Paint, v3(0.0, y + 0.0283, 0.0), v3(0.05, 0.0006, 0.028), 0.0003, q, c);
                m.slab(Paint, v3(0.0, y + 0.029, 0.0), v3(0.026, 0.0006, 0.007), 0.0003, q, v3(0.5, 0.5, 0.45));
                m.slab(Paint, v3(0.0, y + 0.029, 0.0) + q * v3(0.03, 0.0, 0.0), v3(0.006, 0.0006, 0.006), 0.0002, q * ry(0.78), v3(0.5, 0.5, 0.45));
            }
        }
        "med_kit" => {
            let w = v3(0.48, 0.46, 0.4);
            m.b(Metal, [0.0, 0.06, 0.0], [0.24, 0.058, 0.16], 0.018, w);
            m.b(Metal, [0.0, 0.074, 0.0], [0.2425, 0.004, 0.1625], 0.003, w * 0.7);
            m.b(Paint, [0.0, 0.1185, 0.0], [0.075, 0.0012, 0.024], 0.0006, v3(0.42, 0.03, 0.02));
            m.b(Paint, [0.0, 0.1185, 0.0], [0.024, 0.0012, 0.075], 0.0006, v3(0.42, 0.03, 0.02));
            m.rod(Steel, &[[-0.06, 0.06, 0.16], [-0.055, 0.05, 0.19], [0.055, 0.05, 0.19], [0.06, 0.06, 0.16]], 0.007, STEEL);
            for x in [-0.16, 0.16] {
                m.b(Steel, [x, 0.074, 0.163], [0.018, 0.016, 0.005], 0.002, STEEL);
            }
        }
        "ammo_box" => {
            let c = v3(0.12, 0.13, 0.07);
            m.b(Metal, [0.0, 0.075, 0.0], [0.042, 0.075, 0.13], 0.006, c);
            m.b(Metal, [0.0, 0.153, 0.0], [0.047, 0.012, 0.136], 0.005, c * 0.9);
            m.rod(Metal, &[[0.0, 0.165, -0.05], [0.0, 0.178, -0.045], [0.0, 0.178, 0.045], [0.0, 0.165, 0.05]], 0.005, c * 0.7);
            m.b(Steel, [0.0, 0.125, 0.137], [0.016, 0.035, 0.004], 0.002, STEEL * 0.7);
            for s in [-1.0, 1.0] {
                for (y, w) in [(0.095, 0.075), (0.072, 0.06)] {
                    m.b(Paint, [s * 0.0425, y, 0.0], [0.0008, 0.006, w], 0.0003, v3(0.45, 0.36, 0.08));
                }
            }
        }
        "clipboard" => {
            m.b(Planks, [0.0, 0.004, 0.0], [0.115, 0.003, 0.16], 0.001, v3(0.5, 0.38, 0.24));
            for i in 0..3 {
                m.slab(Paint, v3(0.0, 0.0085 + i as f32 * 0.0012, 0.008), v3(0.1, 0.0005, 0.14), 0.0002, ry(0.02 * i as f32 - 0.03), v3(0.48, 0.45, 0.35));
            }
            for i in 0..11 {
                let w = 0.03 + 0.045 * ((i * 7 % 5) as f32 / 4.0);
                m.slab(Paint, ry(0.01) * v3(w - 0.08, 0.0118, -0.085 + i as f32 * 0.018), v3(w, 0.0003, 0.0018), 0.0001, ry(0.01), v3(0.08, 0.08, 0.13));
            }
            m.b(Steel, [0.0, 0.014, -0.145], [0.045, 0.005, 0.014], 0.003, STEEL);
        }

        // ------------------------------------------------------------------ furniture
        "armchair" => {
            seat(m, 0.4, v3(0.19, 0.1, 0.05), 1.0, 1);
        }
        "sofa" => {
            seat(m, 0.78, v3(0.09, 0.13, 0.12), 0.82, 2);
        }
        "table" => {
            for i in 0..5 {
                m.plank([-0.9, 0.53, -0.26 + i as f32 * 0.13], [0.9, 0.53, -0.26 + i as f32 * 0.13], 0.063, 0.018, Y, WOOD * r.range(0.8, 1.1));
            }
            for z in [-0.27, 0.27] {
                m.plank([-0.78, 0.475, z], [0.78, 0.475, z], 0.016, 0.035, Y, WOOD * 0.75);
                for x in [-0.8, 0.8] {
                    m.plank([x, 0.0, z], [x * 0.98, 0.51, z], 0.034, 0.034, Z, WOOD * 0.7);
                }
            }
            for x in [-0.8, 0.8] {
                m.plank([x, 0.475, -0.27], [x, 0.475, 0.27], 0.016, 0.035, Y, WOOD * 0.75);
            }
        }
        "shelf" => shelves(m, 0.5, 0.13, 2.05, 5, v3(0.34, 0.26, 0.18), r),
        "bookshelf" => {
            shelves(m, 0.69, 0.27, 2.04, 5, v3(0.26, 0.16, 0.09), r);
            for s in 0..4 {
                // Swollen, scorched books that nobody burned yet.
                let y = 0.1 + s as f32 * 0.4375;
                let mut x = -0.62;
                while x < 0.55 {
                    let (w, h) = (r.range(0.012, 0.032), r.range(0.1, 0.145));
                    if r.chance(0.3) {
                        x += r.range(0.05, 0.3);
                        continue;
                    }
                    let lean = if r.chance(0.2) { -0.25 } else { r.range(-0.03, 0.03) };
                    let c = *r.pick(&[v3(0.2, 0.05, 0.03), v3(0.05, 0.09, 0.16), v3(0.06, 0.11, 0.06), v3(0.25, 0.19, 0.1), v3(0.04, 0.04, 0.04), v3(0.32, 0.3, 0.24)]);
                    m.slab(Cloth, v3(x + w, y + h, r.range(0.0, 0.05)), v3(w, h, 0.1), 0.004, rz(lean), c);
                    x += w * 2.0 + 0.003;
                }
            }
        }
        "door" | "front_door_red" | "front_door_green" | "front_door_brown" => {
            // Hinged at x = 0.
            let c = match name { "front_door_red" => v3(0.26, 0.05, 0.04), "front_door_green" => v3(0.05, 0.14, 0.09), "front_door_brown" => v3(0.2, 0.11, 0.05), _ => v3(0.42, 0.4, 0.34) };
            m.b(Planks, [0.55, 1.045, 0.0], [0.548, 1.045, 0.02], 0.004, c);
            for s in [-1.0, 1.0] {
                for (y, h) in [(0.55, 0.38), (1.5, 0.44)] {
                    for x in [0.31, 0.79] {
                        m.b(Planks, [x, y, s * 0.021], [0.18, h, 0.008], 0.005, c * 0.8);
                    }
                }
                m.lathe(Steel, v3(1.03, 1.02, s * 0.02), Z * s, &[[0.026, 0.0], [0.026, 0.006], [0.01, 0.01], [0.01, 0.04], [0.026, 0.05], [0.022, 0.068], [0.0, 0.074]], 14, BRASS);
            }
        }
        "cabinet" => {
            let c = v3(0.2, 0.28, 0.25);
            m.b(Planks, [0.0, 0.6, 0.0], [0.55, 0.52, 0.27], 0.006, c * 0.8);
            m.b(Planks, [0.0, 1.14, 0.0], [0.6, 0.02, 0.31], 0.008, c);
            m.b(Planks, [0.0, 0.05, 0.0], [0.57, 0.05, 0.28], 0.006, c * 0.7);
            for s in [-1.0, 1.0] {
                door(m, v3(s * 0.27, 0.44, 0.28), v3(0.255, 0.33, 0.012), c);
                m.b(Planks, [s * 0.27, 0.95, 0.28], [0.255, 0.14, 0.012], 0.006, c);
                for y in [0.95, 0.5] {
                    m.lathe(Steel, v3(if y > 0.9 { s * 0.27 } else { s * 0.05 }, y, 0.292), Z, &[[0.008, 0.0], [0.008, 0.012], [0.018, 0.018], [0.015, 0.028], [0.0, 0.031]], 12, BRASS);
                }
            }
        }
        "stove" => {
            let w = v3(0.4, 0.39, 0.34);
            m.b(Metal, [0.0, 0.43, 0.0], [0.33, 0.42, 0.29], 0.012, w);
            m.b(Metal, [0.0, 0.855, 0.0], [0.345, 0.012, 0.3], 0.006, w * 0.9);
            m.b(Metal, [0.0, 0.93, -0.28], [0.33, 0.07, 0.015], 0.006, w);
            m.b(Metal, [0.0, 0.42, 0.295], [0.29, 0.22, 0.018], 0.01, w * 0.95);
            m.b(Gloss, [0.0, 0.43, 0.313], [0.2, 0.12, 0.004], 0.003, BLACK * 0.7);
            m.rod(Steel, &[[-0.22, 0.6, 0.31], [-0.22, 0.6, 0.345], [0.22, 0.6, 0.345], [0.22, 0.6, 0.31]], 0.009, STEEL);
            m.b(Metal, [0.0, 0.1, 0.293], [0.29, 0.065, 0.012], 0.006, w * 0.85);
            for i in 0..5 {
                let x = -0.24 + i as f32 * 0.12;
                m.lathe(Plastic, v3(x, 0.74, 0.29), Z, &[[0.03, 0.0], [0.026, 0.02], [0.0, 0.023]], 14, BLACK * 2.0);
                m.slab(Paint, v3(x, 0.74, 0.3145), v3(0.003, 0.02, 0.0015), 0.0005, rz(i as f32 * 1.1), w);
            }
            for (x, z, r) in [(-0.16, -0.12, 0.085), (0.16, -0.12, 0.11), (-0.16, 0.13, 0.11), (0.16, 0.13, 0.085)] {
                m.lathe(Metal, v3(x, 0.866, z), Y, &[[r + 0.012, 0.0], [r + 0.01, 0.005], [r, 0.006], [r, 0.012], [r * 0.95, 0.014], [0.0, 0.0135]], 24, BLACK);
            }
        }
        "terminal" => {
            // Built for a trawler or a bunker: a cast case with rubber corners, a deep tube and a keyboard bolted on.
            let c = v3(0.23, 0.24, 0.19);
            m.b(Metal, [0.0, 0.235, -0.06], [0.2, 0.17, 0.2], 0.02, c);
            m.b(Metal, [0.0, 0.035, -0.02], [0.215, 0.035, 0.24], 0.01, c * 0.7);
            for x in [-1.0, 1.0] {
                for y in [0.085, 0.385] {
                    m.b(Plastic, [x * 0.185, y, 0.115], [0.027, 0.027, 0.04], 0.008, BLACK);
                    m.screw([x * 0.185, y, 0.156], Z, 0.007);
                }
                m.hose(Steel, &[[x * 0.2, 0.32, 0.06], [x * 0.235, 0.31, 0.05], [x * 0.235, 0.31, -0.13], [x * 0.2, 0.32, -0.14]], 0.007, STEEL);
                for i in 0..5 {
                    m.b(Paint, [x * 0.2005, 0.17 + i as f32 * 0.018, -0.1], [0.001, 0.004, 0.08], 0.0005, BLACK * 0.4);
                }
            }
            // The tube, sunk in its frame.
            m.b(Plastic, [0.0, 0.258, 0.141], [0.152, 0.117, 0.008], 0.004, BLACK);
            m.b(Glow, [0.0, 0.258, 0.1495], [0.132, 0.097, 0.002], 0.001, v3(0.0006, 0.008, 0.004));
            for (i, w) in [0.6, 0.0, 0.95, 0.8, 0.9, 0.35, 0.0, 0.85, 0.7, 0.1].into_iter().enumerate() {
                if w > 0.0 {
                    m.b(Glow, [-0.12 + w * 0.118, 0.335 - i as f32 * 0.0165, 0.152], [w * 0.118, 0.0032, 0.0005], 0.0002, v3(0.05, 0.85, 0.34));
                }
            }
            for y in [0.14, 0.376] {
                m.b(Metal, [0.0, y, 0.15], [0.152, 0.008, 0.014], 0.003, c * 0.8);
            }
            // Slot for disks, and a lamp.
            m.b(Plastic, [0.06, 0.1, 0.141], [0.075, 0.017, 0.006], 0.003, DARK);
            m.b(Paint, [0.06, 0.103, 0.1475], [0.055, 0.0035, 0.0006], 0.0003, BLACK * 0.2);
            m.b(Plastic, [0.1, 0.09, 0.149], [0.01, 0.004, 0.003], 0.001, STEEL);
            m.b(Glow, [-0.13, 0.1, 0.142], [0.006, 0.006, 0.003], 0.001, v3(1.2, 0.35, 0.05));
            // Keyboard.
            m.slab(Metal, v3(0.0, 0.035, 0.29), v3(0.205, 0.014, 0.085), 0.006, rx(0.12), c * 0.8);
            for row in 0..5 {
                for k in 0..14 {
                    let p = v3(0.0, 0.035, 0.29) + rx(0.12) * v3(-0.17 + k as f32 * 0.0262, 0.018, -0.058 + row as f32 * 0.029);
                    m.slab(Plastic, p, v3(0.0108, 0.006, 0.0118), 0.003, rx(0.12), if (k * 3 + row * 5) % 17 == 0 { v3(0.3, 0.06, 0.03) } else { v3(0.33, 0.31, 0.25) });
                }
            }
        }
        "record" => {
            m.lathe(Gloss, Vec3::ZERO, Y, &[[0.0, 0.0], [0.15, 0.0], [0.151, 0.002], [0.15, 0.004], [0.0, 0.004]], 40, v3(0.012, 0.012, 0.014));
            m.cyl(Paint, [0.0, 0.0043, 0.0], Y, 0.05, 0.0004, v3(0.5, 0.42, 0.25));
            m.cyl(Paint, [0.0, 0.0047, 0.0], Y, 0.004, 0.0004, BLACK);
        }
        "ticket" => {
            m.b(Paint, [0.0, 0.002, 0.0], [0.09, 0.001, 0.04], 0.0003, v3(0.55, 0.45, 0.22));
            m.b(Paint, [0.055, 0.0032, 0.0], [0.001, 0.0002, 0.036], 0.0001, BLACK);
            for i in 0..3 {
                m.b(Paint, [-0.02, 0.0032, -0.02 + i as f32 * 0.018], [0.05 - i as f32 * 0.012, 0.0002, 0.003], 0.0001, v3(0.25, 0.03, 0.03));
            }
        }
        "turntable" => {
            m.b(Planks, [0.0, 0.05, 0.0], [0.22, 0.05, 0.18], 0.008, v3(0.3, 0.16, 0.08));
            m.cyl(Steel, [-0.03, 0.108, 0.0], Y, 0.145, 0.008, STEEL);
            m.cyl(Cloth, [-0.03, 0.118, 0.0], Y, 0.14, 0.003, v3(0.12, 0.03, 0.03));
            m.cyl(Steel, [0.17, 0.12, -0.12], Y, 0.018, 0.02, STEEL);
            m.hose(Steel, &[[0.17, 0.142, -0.12], [0.17, 0.142, 0.05], [0.13, 0.135, 0.1]], 0.006, STEEL);
        }
        "horn" => {
            m.lathe(Steel, v3(0.0, 0.0, -0.1), v3(0.0, 0.0, 1.0), &[[0.0, -0.12], [0.07, -0.12], [0.07, 0.0], [0.03, 0.02], [0.05, 0.15], [0.1, 0.3], [0.24, 0.45], [0.25, 0.45], [0.235, 0.44], [0.09, 0.29], [0.0, 0.2]], 28, v3(0.32, 0.33, 0.3));
        }
        "floppy" => {
            let c = v3(0.03, 0.05, 0.11);
            m.b(Plastic, [0.0, 0.0017, 0.0], [0.045, 0.0017, 0.047], 0.0006, c);
            m.b(Steel, [0.006, 0.0018, -0.032], [0.022, 0.0022, 0.0155], 0.0004, STEEL * 1.6);
            m.b(Paint, [0.014, 0.0042, -0.032], [0.005, 0.0002, 0.012], 0.0001, BLACK);
            m.b(Paint, [0.0, 0.0036, 0.018], [0.036, 0.0003, 0.027], 0.0001, v3(0.62, 0.58, 0.46));
            for i in 0..4 {
                m.b(Paint, [-0.004 - (i % 2) as f32 * 0.005, 0.0041, 0.002 + i as f32 * 0.0095], [0.026 - (i % 2) as f32 * 0.005, 0.0002, 0.0011], 0.0001, v3(0.04, 0.05, 0.16));
            }
        }
        "old_radio" => {
            // Valve radio in a rounded walnut case: cloth, a lit dial, two knobs.
            let mut c = Clay::new(v3(0.3, 0.15, 0.07));
            c.k = 0.01;
            c.slab([0.0, 0.14, 0.0], [0.24, 0.135, 0.1], 0.045, I);
            c.slab([-0.07, 0.15, 0.1], [0.135, 0.088, 0.02], 0.012, I).cut();
            c.mesh(m, 0.009, Planks, &|p, c| c * (0.7 + 0.6 * noise3(p * v3(7.0, 70.0, 70.0))));
            m.b(Cloth, [-0.07, 0.15, 0.083], [0.132, 0.085, 0.002], 0.001, v3(0.34, 0.26, 0.14));
            for i in 0..4 {
                m.b(Steel, [-0.07, 0.096 + i as f32 * 0.036, 0.094], [0.134, 0.0035, 0.005], 0.002, BRASS);
            }
            m.b(Steel, [0.145, 0.185, 0.1], [0.068, 0.05, 0.004], 0.003, BRASS);
            m.b(Glow, [0.145, 0.185, 0.1045], [0.06, 0.042, 0.001], 0.0005, v3(1.5, 0.75, 0.2));
            for i in 0..11 {
                let l = if i % 5 == 0 { 0.014 } else { 0.008 };
                m.b(Paint, [0.095 + i as f32 * 0.01, 0.207 - l, 0.106], [0.0009, l, 0.0004], 0.0002, BLACK * 0.3);
            }
            m.b(Paint, [0.158, 0.185, 0.1065], [0.0014, 0.04, 0.0004], 0.0002, v3(0.6, 0.04, 0.02));
            for x in [0.11, 0.18] {
                m.lathe(Plastic, v3(x, 0.085, 0.095), Z, &[[0.024, 0.0], [0.024, 0.012], [0.019, 0.026], [0.0, 0.028]], 18, v3(0.09, 0.05, 0.03));
            }
            for x in [-0.17, 0.17] {
                m.b(Plastic, [x, 0.004, 0.0], [0.03, 0.004, 0.07], 0.002, BLACK);
            }
        }
        "television" => {
            m.b(Planks, [0.0, 0.24, -0.02], [0.3, 0.21, 0.2], 0.012, v3(0.3, 0.17, 0.09));
            m.b(Plastic, [0.0, 0.24, 0.182], [0.285, 0.195, 0.012], 0.006, v3(0.2, 0.19, 0.17));
            let mut c = Clay::new(v3(0.02, 0.026, 0.024));
            c.slab([-0.05, 0.245, 0.185], [0.2, 0.155, 0.024], 0.02, I);
            c.mesh(m, 0.012, Gloss, &plain);
            for i in 0..2 {
                m.lathe(Steel, v3(0.225, 0.35 - i as f32 * 0.08, 0.194), Z, &[[0.027, 0.0], [0.024, 0.02], [0.0, 0.023]], 16, STEEL);
            }
            for i in 0..7 {
                m.b(Paint, [0.225, 0.2 - i as f32 * 0.014, 0.195], [0.035, 0.003, 0.001], 0.0005, BLACK);
            }
            for s in [-1.0, 1.0] {
                m.rod(Steel, &[[s * 0.03, 0.45, -0.05], [s * 0.2, 0.72, -0.08]], 0.003, STEEL);
                m.b(Planks, [s * 0.22, 0.015, 0.0], [0.03, 0.015, 0.15], 0.006, v3(0.12, 0.08, 0.05));
            }
            m.cyl(Plastic, [0.0, 0.445, -0.06], Y, 0.045, 0.018, BLACK);
        }
        "bin" => {
            let c = v3(0.28, 0.29, 0.28);
            let mut p = vec![[0.0, 0.03], [0.22, 0.03], [0.225, 0.0]];
            for i in 0..7 {
                let y = 0.05 + i as f32 * 0.1;
                p.extend([[0.23 + y * 0.055, y], [0.238 + y * 0.055, y + 0.02], [0.23 + y * 0.055, y + 0.04]]);
            }
            p.extend([[0.272, 0.76], [0.28, 0.77], [0.272, 0.78]]);
            m.lathe(Metal, Vec3::ZERO, Y, &p, 28, c);
            m.lathe(Metal, v3(0.02, 0.77, 0.0), v3(0.06, 1.0, 0.03), &[[0.265, 0.0], [0.29, 0.0], [0.29, 0.03], [0.2, 0.075], [0.0, 0.1]], 28, c * 0.9);
            m.pipe(Metal, &arc(v3(0.03, 0.865, 0.0), X, Y, 0.05, 0.0, PI, 8), 0.007, 6, c);
            for s in [-1.0, 1.0] {
                m.pipe(Metal, &arc(v3(s * 0.265, 0.6, 0.0), Z, v3(s * 0.7, -0.7, 0.0), 0.05, 0.0, PI, 8), 0.007, 6, c);
            }
        }
        "desk" => {
            let c = v3(0.2, 0.23, 0.2);
            m.b(Metal, [0.0, 0.77, 0.0], [1.0, 0.02, 0.47], 0.008, v3(0.24, 0.2, 0.15));
            for s in [-1.0, 1.0] {
                m.b(Metal, [s * 0.74, 0.4, 0.0], [0.24, 0.35, 0.44], 0.008, c);
                for i in 0..3 {
                    let (y, h) = [(0.65, 0.085), (0.45, 0.095), (0.2, 0.14)][i];
                    m.b(Metal, [s * 0.74, y, 0.443], [0.22, h, 0.012], 0.006, c * 1.15);
                    m.b(Steel, [s * 0.74, y + h * 0.4, 0.462], [0.06, 0.008, 0.01], 0.003, STEEL);
                    m.b(Paint, [s * 0.74, y, 0.4555], [0.035, 0.014, 0.001], 0.0005, v3(0.42, 0.39, 0.3));
                }
                m.b(Metal, [s * 0.74, 0.025, 0.0], [0.22, 0.025, 0.41], 0.004, DARK);
            }
            m.b(Metal, [0.0, 0.5, -0.38], [0.52, 0.25, 0.01], 0.004, c * 0.9);
            m.b(Metal, [0.0, 0.69, 0.42], [0.48, 0.05, 0.02], 0.006, c * 1.1);
        }
        "chair" => {
            let c = v3(0.24, 0.3, 0.32);
            for s in [-1.0, 1.0] {
                m.plank([s * 0.185, 0.0, 0.2], [s * 0.18, 0.46, 0.19], 0.018, 0.018, Z, c);
                m.plank([s * 0.185, 0.0, -0.24], [s * 0.175, 0.47, -0.19], 0.018, 0.018, Z, c);
                m.plank([s * 0.175, 0.45, -0.19], [s * 0.17, 0.95, -0.28], 0.018, 0.016, Z, c);
                m.plank([s * 0.184, 0.2, -0.22], [s * 0.184, 0.2, 0.2], 0.009, 0.013, Y, c * 0.8);
            }
            m.slab(Planks, v3(0.0, 0.47, 0.0), v3(0.205, 0.014, 0.215), 0.008, I, c);
            m.plank([-0.18, 0.28, 0.19], [0.18, 0.28, 0.19], 0.009, 0.013, Y, c * 0.8);
            for (y, h) in [(0.9, 0.045), (0.76, 0.025), (0.63, 0.025)] {
                m.slab(Planks, v3(0.0, y, -0.19 - (y - 0.45) * 0.18), v3(0.17, h, 0.009), 0.005, rx(-0.18), c * 0.95);
            }
        }
        "plastic_chair" => {
            let c = v3(0.44, 0.43, 0.38);
            let mut k = Clay::new(c);
            k.k = 0.03;
            k.slab([0.0, 0.42, 0.0], [0.23, 0.012, 0.22], 0.01, I);
            for i in 0..5 {
                let x = (i as f32 - 2.0) * 0.095;
                k.cap([x, 0.44, -0.2], [x * 1.05, 0.83, -0.32 + x.abs() * 0.12], 0.013, 0.012).k(0.012);
            }
            k.cap([-0.21, 0.82, -0.29], [0.0, 0.865, -0.33], 0.02, 0.022);
            k.cap([0.21, 0.82, -0.29], [0.0, 0.865, -0.33], 0.02, 0.022);
            for s in [-1.0, 1.0] {
                k.cap([s * 0.235, 0.42, 0.21], [s * 0.285, 0.0, 0.26], 0.021, 0.017);
                k.cap([s * 0.23, 0.42, -0.2], [s * 0.27, 0.0, -0.31], 0.021, 0.017);
                k.cap([s * 0.215, 0.82, -0.28], [s * 0.255, 0.64, -0.2], 0.018, 0.018);
                k.cap([s * 0.255, 0.64, -0.2], [s * 0.275, 0.63, 0.17], 0.02, 0.022).s(1.4, 1.0, 1.0);
                k.cap([s * 0.275, 0.63, 0.17], [s * 0.245, 0.42, 0.21], 0.019, 0.02);
            }
            k.mesh(m, 0.0125, Plastic, &plain);
        }
        "tool_chest" => {
            let c = v3(0.34, 0.045, 0.025);
            m.b(Metal, [0.0, 0.2, 0.0], [0.35, 0.18, 0.18], 0.008, c);
            for i in 0..3 {
                let y = 0.09 + i as f32 * 0.115;
                m.b(Metal, [0.0, y, 0.183], [0.33, 0.05, 0.01], 0.005, c * 1.15);
                m.b(Steel, [0.0, y + 0.022, 0.2], [0.24, 0.006, 0.01], 0.003, STEEL * 1.3);
            }
            let q = rx(-1.1);
            m.slab(Metal, v3(0.0, 0.38, -0.18) + q * v3(0.0, 0.02, 0.18), v3(0.35, 0.025, 0.18), 0.008, q, c);
            m.b(Paint, [0.0, 0.381, 0.0], [0.33, 0.002, 0.165], 0.001, BLACK);
            for _ in 0..5 {
                let (x, z) = (r.range(-0.26, 0.26), r.range(-0.08, 0.1));
                m.slab(Steel, v3(x, 0.392, z), v3(0.009, 0.006, r.range(0.05, 0.1)), 0.003, ry(r.range(-0.8, 0.8)), STEEL);
            }
        }
        "robot_bench" => {
            // A plate to stand on and a frame to hang from.
            let c = v3(0.36, 0.05, 0.03);
            m.cyl(Metal, [0.0, 0.0, 0.0], Y, 0.6, 0.1, Vec3::splat(0.2));
            m.cyl(Steel, [0.0, 0.1, 0.0], Y, 0.5, 0.03, STEEL * 0.7);
            for x in [-0.95, 0.95] {
                m.b(Metal, [x, 1.2, -0.3], [0.035, 1.2, 0.035], 0.004, c);
                m.b(Metal, [x, 0.03, -0.1], [0.05, 0.03, 0.4], 0.006, c * 0.7);
                m.rod(Steel, &[[x, 1.9, -0.3], [x * 0.55, 2.36, -0.3]], 0.016, STEEL);
                m.rod(Steel, &[[x * 0.28, 2.36, -0.12], [x * 0.28, 1.42, -0.02]], 0.007, STEEL);
            }
            m.b(Metal, [0.0, 2.38, -0.3], [0.99, 0.04, 0.05], 0.004, c);
            m.b(Metal, [0.0, 2.36, -0.12], [0.32, 0.02, 0.2], 0.004, c * 0.8);
            // Tools on one post, and the wires down to it.
            m.b(Metal, [0.95, 1.3, -0.24], [0.13, 0.2, 0.02], 0.006, v3(0.06, 0.12, 0.2));
            m.b(Plastic, [0.95, 1.38, -0.21], [0.09, 0.05, 0.02], 0.004, v3(0.02, 0.05, 0.03));
            for (i, x) in [0.88, 0.93, 0.98, 1.03].into_iter().enumerate() {
                m.cyl(Plastic, [x, 1.22, -0.22], Z, 0.013, 0.02, [v3(0.4, 0.05, 0.03), v3(0.35, 0.3, 0.05)][i % 2]);
            }
            m.hose(Plastic, &[[0.9, 1.12, -0.22], [0.6, 0.85, -0.2], [0.35, 1.0, -0.15], [0.14, 1.15, -0.1]], 0.009, v3(0.4, 0.05, 0.03));
            m.hose(Plastic, &[[1.0, 1.12, -0.22], [0.75, 0.6, -0.1], [0.4, 0.7, -0.1], [0.1, 1.05, -0.1]], 0.009, BLACK);
        }
        "workbench" => {
            let c = v3(0.36, 0.05, 0.03);
            m.b(Planks, [0.0, 0.88, 0.0], [0.64, 0.025, 0.36], 0.006, WOOD * 0.7);
            for x in [-0.58, 0.58] {
                for z in [-0.31, 0.31] {
                    m.b(Metal, [x, 0.46, z], [0.022, 0.4, 0.022], 0.003, c);
                    m.lathe(Leather, v3(x - 0.02, 0.06, z), X, &[[0.0, 0.0], [0.052, 0.0], [0.06, 0.008], [0.06, 0.032], [0.052, 0.04], [0.0, 0.04]], 16, BLACK);
                }
            }
            m.b(Metal, [0.0, 0.16, 0.0], [0.6, 0.012, 0.33], 0.004, c * 0.8);
            m.b(Metal, [0.2, 0.72, 0.02], [0.36, 0.12, 0.31], 0.006, c);
            m.b(Steel, [0.2, 0.74, 0.34], [0.15, 0.008, 0.012], 0.003, STEEL);
            // Vice, tools, a tin of screws, something half taken apart.
            m.b(Metal, [-0.45, 0.94, 0.25], [0.05, 0.035, 0.06], 0.008, v3(0.06, 0.12, 0.2));
            m.b(Steel, [-0.45, 0.985, 0.225], [0.06, 0.025, 0.012], 0.003, STEEL);
            m.b(Steel, [-0.45, 0.985, 0.32], [0.06, 0.035, 0.015], 0.003, STEEL);
            m.cyl(Steel, [-0.45, 0.955, 0.33], Z, 0.01, 0.09, STEEL);
            m.rod(Steel, &[[-0.52, 0.955, 0.41], [-0.38, 0.955, 0.41]], 0.006, STEEL);
            m.slab(Planks, v3(0.1, 0.925, 0.2), v3(0.13, 0.013, 0.014), 0.008, ry(0.4), WOOD);
            m.slab(Steel, v3(-0.02, 0.93, 0.25), v3(0.018, 0.018, 0.05), 0.005, ry(0.4), STEEL * 0.7);
            m.cyl(Rust, [0.5, 0.905, -0.2], Y, 0.045, 0.1, Vec3::splat(0.5));
            m.b(Plastic, [0.32, 0.93, 0.05], [0.12, 0.025, 0.08], 0.006, v3(0.07, 0.15, 0.09));
            m.hose(Plastic, &[[0.25, 0.95, 0.08], [0.2, 0.98, 0.14], [0.3, 0.93, 0.2], [0.42, 0.92, 0.16]], 0.004, v3(0.4, 0.05, 0.03));
            m.lathe(Steel, v3(-0.2, 0.905, -0.22), Y, &[[0.0, 0.0], [0.07, 0.0], [0.075, 0.012], [0.02, 0.02], [0.012, 0.03], [0.012, 0.3]], 16, DARK);
            m.lathe(Metal, v3(-0.2, 1.2, -0.2), v3(0.3, -1.0, 0.6), &[[0.0, -0.05], [0.025, -0.05], [0.03, 0.0], [0.08, 0.07], [0.078, 0.072], [0.028, 0.004]], 18, v3(0.06, 0.13, 0.08));
        }
        "bed" => {
            let c = v3(0.07, 0.065, 0.06);
            for (x, h) in [(-0.96, 1.1), (0.96, 0.8)] {
                for z in [-0.42, 0.36] {
                    m.rod(Metal, &[[x, 0.0, z], [x, h - 0.12, z]], 0.018, c);
                    m.lathe(Steel, v3(x, h - 0.12, z), Y, &(0..=6).map(|i| i as f32 / 6.0 * PI).map(|a| [0.028 * a.sin(), 0.02 - 0.028 * a.cos()]).collect::<Vec<_>>(), 12, BRASS);
                }
                m.rod(Metal, &[[x, h - 0.18, -0.42], [x, h - 0.1, -0.03], [x, h - 0.18, 0.36]], 0.012, c);
                m.rod(Metal, &[[x, 0.4, -0.42], [x, 0.4, 0.36]], 0.012, c);
                for i in 1..6 {
                    let z = -0.42 + i as f32 * 0.13;
                    m.rod(Metal, &[[x, 0.4, z], [x, h - 0.14, z]], 0.007, c);
                }
            }
            for z in [-0.42, 0.36] {
                m.rod(Metal, &[[-0.96, 0.33, z], [0.96, 0.33, z]], 0.016, c);
            }
            let mut k = Clay::new(v3(0.34, 0.3, 0.22));
            k.rough = (0.012, v3(9.0, 9.0, 9.0));
            k.slab([0.0, 0.42, -0.03], [0.93, 0.075, 0.37], 0.05, I);
            k.mesh(m, 0.026, Cloth, &|p, c| c * if p.y > 0.4 && (p.x * 14.0).sin() > 0.75 { v3(0.45, 0.5, 0.75) } else { Vec3::ONE });
            let mut k = Clay::new(v3(0.4, 0.37, 0.3));
            k.rough = (0.01, v3(11.0, 11.0, 11.0));
            k.slab([-0.72, 0.54, -0.03], [0.17, 0.06, 0.28], 0.055, rz(-0.1));
            k.mesh(m, 0.02, Cloth, &plain);
            let mut k = Clay::new(v3(0.1, 0.12, 0.08));
            k.rough = (0.03, v3(7.0, 7.0, 7.0));
            k.slab([0.4, 0.5, 0.02], [0.5, 0.035, 0.38], 0.03, I);
            k.slab([0.55, 0.36, 0.36], [0.33, 0.16, 0.025], 0.022, I);
            k.mesh(m, 0.026, Cloth, &plain);
        }
        "wheelchair" => {
            let c = STEEL;
            for s in [-1.0, 1.0] {
                let o = v3(s * 0.32, 0.3, -0.12);
                m.pipe(Leather, &arc(o, Z, Y, 0.29, 0.0, TAU, 28), 0.017, 7, BLACK);
                m.pipe(Steel, &arc(o + X * s * 0.035, Z, Y, 0.25, 0.0, TAU, 24), 0.006, 5, c);
                for i in 0..12 {
                    let a = i as f32 * TAU / 12.0;
                    m.rod(Steel, &[o.to_array(), (o + (Z * a.cos() + Y * a.sin()) * 0.28).to_array()], 0.0022, c);
                }
                m.cyl(Steel, [s * 0.3, 0.3, -0.12], X * s, 0.025, 0.05, c);
                m.pipe(Leather, &arc(v3(s * 0.26, 0.09, 0.33), Z, Y, 0.075, 0.0, TAU, 14), 0.014, 6, BLACK);
                m.rod(Steel, &[[s * 0.26, 0.09, 0.33], [s * 0.25, 0.2, 0.3], [s * 0.25, 0.5, 0.28]], 0.011, c);
                m.rod(Steel, &[[s * 0.25, 0.1, -0.12], [s * 0.25, 0.95, -0.2], [s * 0.25, 1.0, -0.33]], 0.012, c);
                m.rod(Steel, &[[s * 0.25, 0.7, -0.17], [s * 0.25, 0.7, 0.16], [s * 0.25, 0.5, 0.24], [s * 0.2, 0.14, 0.5]], 0.011, c);
                m.b(Leather, [s * 0.255, 0.725, 0.0], [0.026, 0.016, 0.15], 0.01, BLACK);
                m.b(Steel, [s * 0.12, 0.12, 0.54], [0.085, 0.006, 0.05], 0.004, c * 0.6);
                m.rod(Steel, &[[s * 0.25, 0.2, 0.28], [s * 0.25, 0.2, -0.1]], 0.01, c);
                m.rod(Plastic, &[[s * 0.25, 1.0, -0.27], [s * 0.25, 1.0, -0.37]], 0.017, BLACK);
            }
            let mut k = Clay::new(v3(0.09, 0.07, 0.05));
            k.rough = (0.006, v3(12.0, 12.0, 12.0));
            k.slab([0.0, 0.49, 0.05], [0.235, 0.022, 0.21], 0.015, I);
            k.slab([0.0, 0.72, -0.18], [0.235, 0.2, 0.014], 0.012, rx(-0.1));
            k.mesh(m, 0.017, Leather, &plain);
        }

        // ------------------------------------------------------------------ containers and junk
        "barrel" => barrel(m, 0.28, 0.87, v3(0.32, 0.12, 0.06), false),
        "rad_barrel" => {
            barrel(m, 0.31, 0.93, v3(0.45, 0.33, 0.03), true);
        }
        "barrel_stove" => {
            barrel(m, 0.29, 0.86, v3(0.12, 0.08, 0.06), false);
            m.b(Metal, [0.0, 0.42, 0.285], [0.12, 0.13, 0.02], 0.008, DARK);
            for i in 0..5 {
                m.b(Glow, [-0.07 + i as f32 * 0.035, 0.36, 0.306], [0.007, 0.05, 0.001], 0.0005, v3(1.6, 0.4, 0.04));
            }
            m.rod(Steel, &[[0.09, 0.44, 0.31], [0.09, 0.44, 0.34], [0.05, 0.44, 0.34]], 0.006, STEEL);
            m.rod(Metal, &[[0.0, 0.84, -0.12], [0.0, 1.3, -0.12], [0.04, 2.0, -0.14]], 0.055, v3(0.12, 0.08, 0.06));
        }
        "crate" => {
            let c = v3(0.44, 0.34, 0.21);
            m.b(Planks, [0.0, 0.17, 0.0], [0.385, 0.155, 0.185], 0.002, c * 0.35);
            for s in [-1.0, 1.0] {
                for i in 0..3 {
                    let y = 0.055 + i as f32 * 0.112;
                    m.plank([-0.41, y, s * 0.2], [0.41, y, s * 0.2], 0.05, 0.008, Z, c * r.range(0.8, 1.1));
                    m.plank([s * 0.4, y, -0.19], [s * 0.4, y, 0.19], 0.05, 0.008, X, c * r.range(0.8, 1.1));
                }
                for x in [-0.36, 0.36] {
                    m.plank([x, 0.0, s * 0.215], [x, 0.335, s * 0.215], 0.035, 0.008, Z, c * 0.85);
                    for y in [0.06, 0.17, 0.28] {
                        m.screw([x, y, s * 0.223], Z * s, 0.006);
                    }
                }
            }
            for i in 0..4 {
                m.plank([-0.415, 0.336, -0.158 + i as f32 * 0.105], [0.415, 0.336 + r.range(-0.003, 0.006), -0.158 + i as f32 * 0.105], 0.049, 0.009, Y, c * r.range(0.8, 1.15));
            }
        }
        "military_crate" => {
            let c = v3(0.1, 0.12, 0.055);
            m.b(Metal, [0.0, 0.16, 0.0], [0.36, 0.15, 0.24], 0.008, c);
            m.b(Metal, [0.0, 0.35, 0.0], [0.372, 0.045, 0.252], 0.012, c * 0.9);
            for x in [-0.24, 0.0, 0.24] {
                m.b(Metal, [x, 0.2, 0.0], [0.018, 0.2, 0.262], 0.004, c * 0.75);
            }
            for s in [-1.0, 1.0] {
                m.b(Steel, [s * 0.12, 0.3, 0.262], [0.022, 0.035, 0.008], 0.003, STEEL * 0.7);
                m.rod(Steel, &[[s * 0.37, 0.24, -0.07], [s * 0.4, 0.22, -0.06], [s * 0.4, 0.22, 0.06], [s * 0.37, 0.24, 0.07]], 0.008, STEEL * 0.6);
            }
            for (x, w) in [(-0.12, 0.075), (0.12, 0.05)] {
                for y in [0.17, 0.13] {
                    m.b(Paint, [x, y, 0.2405], [w, 0.007, 0.001], 0.0004, v3(0.42, 0.4, 0.3));
                }
            }
        }
        "mattress" => {
            let mut k = Clay::new(v3(0.3, 0.27, 0.2));
            k.rough = (0.02, v3(6.0, 6.0, 6.0));
            k.slab([0.0, 0.08, 0.0], [0.38, 0.075, 0.93], 0.05, I);
            k.mesh(m, 0.026, Cloth, &|p, c| c * if (p.x * 40.0).sin() > 0.6 { v3(0.5, 0.55, 0.75) } else { Vec3::ONE });
        }
        "cardboard_box" => {
            let c = v3(0.34, 0.24, 0.14);
            m.b(Cloth, [0.0, 0.15, 0.0], [0.19, 0.15, 0.25], 0.006, c);
            m.b(Paint, [0.0, 0.3005, 0.0], [0.178, 0.001, 0.238], 0.0005, c * 0.16);
            for (s, a) in [(-1.0f32, 0.5f32), (1.0, 1.0)] {
                m.slab(Cloth, v3(s * 0.19, 0.3, 0.0) + rz(-s * a) * v3(s * 0.085, 0.0, 0.0), v3(0.085, 0.002, 0.245), 0.001, rz(-s * a), c * 1.1);
                m.slab(Cloth, v3(0.0, 0.3, s * 0.25) + rx(s * (a + 0.3)) * v3(0.0, 0.0, s * 0.085), v3(0.18, 0.002, 0.085), 0.001, rx(s * (a + 0.3)), c);
            }
            m.b(Paint, [0.1, 0.2, 0.2505], [0.05, 0.035, 0.0008], 0.0004, v3(0.45, 0.42, 0.34));
            m.b(Paint, [0.0, 0.15, 0.2503], [0.02, 0.15, 0.0006], 0.0003, v3(0.36, 0.28, 0.14));
        }
        "cement_bag" | "compost_bag" => {
            let soil = name == "compost_bag";
            let c = if soil { v3(0.05, 0.2, 0.09) } else { v3(0.36, 0.33, 0.27) };
            let mut k = Clay::new(c);
            k.rough = (0.011, v3(12.0, 9.0, 12.0));
            k.k = 0.05;
            if soil {
                k.slab([0.0, 0.17, 0.0], [0.25, 0.17, 0.13], 0.1, rx(-0.12));
                k.slab([0.0, 0.36, -0.05], [0.2, 0.07, 0.04], 0.035, rx(-0.3));
                k.ball([0.05, 0.05, 0.15], [0.17, 0.05, 0.12]).col(v3(0.045, 0.03, 0.02)).k(0.01);
            } else {
                k.slab([0.0, 0.085, 0.0], [0.22, 0.082, 0.33], 0.07, I);
            }
            k.mesh(m, 0.016, if soil { Plastic } else { Cloth }, &move |p, c| {
                if soil && p.z > 0.1 && p.y < 0.095 { return v3(0.045, 0.03, 0.02) * (0.6 + 0.8 * noise3(p * 60.0)); }
                let label = if soil { p.x.abs() < 0.13 && (0.14..0.25).contains(&p.y) && p.z > 0.0 } else { p.y > 0.12 && p.x.abs() < 0.12 && p.z.abs() < 0.13 };
                if label { v3(0.45, 0.4, 0.28).lerp(c, 0.3) } else { c }
            });
        }
        "trash_bag" => {
            let mut k = Clay::new(v3(0.022, 0.022, 0.025));
            k.rough = (0.02, v3(15.0, 11.0, 15.0));
            k.k = 0.1;
            k.ball([0.0, 0.17, 0.0], [0.24, 0.19, 0.21]);
            k.ball([0.08, 0.13, 0.08], [0.15, 0.13, 0.13]);
            k.cap([0.0, 0.3, 0.0], [0.02, 0.4, 0.0], 0.07, 0.024);
            for i in 0..6 {
                let a = i as f32 * 1.05;
                k.cap([0.02, 0.4, 0.0], [0.02 + a.cos() * 0.055, 0.5 + 0.02 * (i % 2) as f32, a.sin() * 0.055], 0.02, 0.006).k(0.02);
            }
            k.slab([0.0, -0.1, 0.0], [0.5, 0.105, 0.5], 0.01, I).cut().k(0.02);
            k.mesh(m, 0.0145, Gloss, &plain);
        }
        "plastic_crate" => {
            let c = v3(0.05, 0.13, 0.3);
            m.b(Plastic, [0.0, 0.008, 0.0], [0.24, 0.008, 0.19], 0.003, c);
            for s in [-1.0, 1.0] {
                for (y, h) in [(0.03, 0.022), (0.125, 0.012), (0.225, 0.024)] {
                    m.b(Plastic, [0.0, y, s * 0.193], [0.247, h, 0.006], 0.003, c);
                    m.b(Plastic, [s * 0.243, y, 0.0], [0.006, h, 0.197], 0.003, c);
                }
                for i in 0..9 {
                    m.b(Plastic, [-0.24 + i as f32 * 0.06, 0.125, s * 0.193], [0.008, 0.115, 0.0055], 0.002, c * 0.9);
                }
                for i in 0..7 {
                    m.b(Plastic, [s * 0.243, 0.125, -0.18 + i as f32 * 0.06], [0.0055, 0.115, 0.008], 0.002, c * 0.9);
                }
            }
        }
        "plastic_jerrycan" => {
            let c = v3(0.06, 0.12, 0.34);
            m.b(Plastic, [0.0, 0.135, 0.0], [0.12, 0.135, 0.16], 0.028, c);
            m.slab(Plastic, v3(0.0, 0.275, 0.0), v3(0.05, 0.025, 0.1), 0.012, rx(-0.05), c);
            m.rod(Plastic, &[[0.0, 0.27, -0.11], [0.0, 0.315, -0.09], [0.0, 0.32, 0.03], [0.0, 0.28, 0.06]], 0.013, c);
            m.cyl(Plastic, [0.0, 0.262, 0.105], v3(0.0, 1.0, 0.25), 0.03, 0.045, BLACK * 1.5);
        }
        "tyre" => tyre(m, Vec3::ZERO, Z, 0.3, 0.085),
        "wheel_rim" => {
            m.lathe(Metal, Z * -0.08, Z, &[[0.17, 0.0], [0.2, 0.0], [0.2, 0.01], [0.17, 0.03], [0.17, 0.13], [0.2, 0.15], [0.2, 0.16], [0.17, 0.16], [0.155, 0.12], [0.15, 0.09]], 26, v3(0.16, 0.09, 0.06));
            m.lathe(Metal, Vec3::ZERO, Z, &[[0.16, 0.0], [0.12, 0.025], [0.06, 0.03], [0.04, 0.045], [0.0, 0.045]], 26, v3(0.18, 0.1, 0.065));
            m.lathe(Metal, Vec3::ZERO, -Z, &[[0.155, 0.0], [0.0, -0.01]], 26, v3(0.1, 0.06, 0.04));
            for i in 0..5 {
                let (s, c) = (i as f32 * TAU / 5.0).sin_cos();
                m.cyl(Steel, [c * 0.085, s * 0.085, 0.025], Z, 0.011, 0.015, DARK * 2.0);
            }
        }
        "bucket" => {
            let c = v3(0.36, 0.25, 0.15);
            for i in 0..14 {
                let q = ry(i as f32 * TAU / 14.0);
                m.slab(Planks, q * v3(0.0, 0.15, 0.145), v3(0.034, 0.15, 0.009), 0.003, q * rx(0.09), c * r.range(0.75, 1.1));
            }
            m.cyl(Planks, [0.0, 0.02, 0.0], Y, 0.13, 0.015, c * 0.6);
            for (y, r) in [(0.06, 0.152), (0.24, 0.168)] {
                m.lathe(Steel, v3(0.0, y, 0.0), Y, &[[r - 0.003, -0.012], [r + 0.001, -0.012], [r + 0.003, 0.012], [r - 0.002, 0.012]], 28, DARK * 1.6);
            }
            m.pipe(Steel, &arc(v3(0.0, 0.29, 0.0), X, v3(0.0, 0.9, 0.42), 0.17, 0.0, PI, 14), 0.005, 6, STEEL * 0.6);
        }
        "lantern" => {
            let c = v3(0.2, 0.13, 0.08);
            m.b(Planks, [0.0, 0.02, 0.0], [0.105, 0.02, 0.105], 0.005, c);
            m.b(Planks, [0.0, 0.34, 0.0], [0.105, 0.016, 0.105], 0.005, c);
            for x in [-0.09, 0.09] {
                for z in [-0.09, 0.09] {
                    m.b(Planks, [x, 0.18, z], [0.01, 0.15, 0.01], 0.003, c);
                }
            }
            m.lathe(Metal, v3(0.0, 0.355, 0.0), Y, &[[0.09, 0.0], [0.03, 0.07], [0.03, 0.085], [0.0, 0.09]], 4, DARK);
            m.pipe(Steel, &arc(v3(0.0, 0.45, 0.0), X, Y, 0.045, 0.0, PI, 8), 0.004, 5, DARK);
            m.cyl(Cloth, [0.0, 0.04, 0.0], Y, 0.026, 0.09, v3(0.5, 0.46, 0.34));
            m.lathe(Glow, v3(0.0, 0.135, 0.0), Y, &[[0.0, 0.0], [0.011, 0.014], [0.007, 0.034], [0.0, 0.054]], 9, v3(2.0, 1.0, 0.25));
        }
        "spade" => {
            m.rod(Planks, &[[0.0, -0.22, 0.0], [0.0, 0.52, 0.0]], 0.015, WOOD * 0.8);
            m.rod(Planks, &[[-0.055, 0.58, 0.0], [0.055, 0.58, 0.0]], 0.014, WOOD * 0.8);
            for s in [-1.0, 1.0] {
                m.rod(Rust, &[[s * 0.05, 0.58, 0.0], [s * 0.012, 0.5, 0.0]], 0.007, Vec3::splat(0.5));
            }
            m.lathe(Rust, v3(0.0, -0.25, 0.0), Y, &[[0.012, 0.0], [0.02, 0.0], [0.018, 0.14], [0.012, 0.14]], 10, Vec3::splat(0.5));
            m.b(Rust, [0.0, -0.35, 0.004], [0.085, 0.12, 0.003], 0.002, Vec3::splat(0.55));
            m.slab(Rust, v3(0.0, -0.45, 0.004), v3(0.06, 0.06, 0.003), 0.002, rz(PI / 4.0), Vec3::splat(0.55));
        }
        "suitcase" => {
            let c = v3(0.2, 0.1, 0.05);
            m.b(Leather, [0.0, 0.24, 0.0], [0.34, 0.23, 0.1], 0.02, c);
            m.b(Steel, [0.0, 0.24, 0.0], [0.3425, 0.2325, 0.006], 0.003, BRASS * 0.7);
            for x in [-0.2, 0.2] {
                m.b(Leather, [x, 0.24, 0.0], [0.022, 0.235, 0.105], 0.006, c * 0.6);
                m.b(Steel, [x, 0.36, 0.107], [0.028, 0.02, 0.004], 0.002, BRASS);
            }
            m.rod(Leather, &[[-0.07, 0.47, 0.0], [-0.06, 0.51, 0.0], [0.06, 0.51, 0.0], [0.07, 0.47, 0.0]], 0.012, c * 0.6);
            m.slab(Paint, v3(0.05, 0.27, 0.1005), v3(0.055, 0.035, 0.0008), 0.0004, rz(0.2), v3(0.4, 0.33, 0.12));
            m.slab(Paint, v3(-0.07, 0.17, 0.1005), v3(0.045, 0.045, 0.0008), 0.0004, rz(-0.3), v3(0.08, 0.17, 0.3));
        }
        "hand_truck" => {
            let c = v3(0.35, 0.06, 0.03);
            for s in [-1.0, 1.0] {
                m.rod(Metal, &[[s * 0.17, 0.05, 0.03], [s * 0.17, 1.15, 0.03], [s * 0.15, 1.3, -0.04], [s * 0.05, 1.34, -0.07]], 0.015, c);
                tyre(m, v3(s * 0.25, 0.13, -0.03), X, 0.13, 0.035);
                m.cyl(Steel, [s * 0.22, 0.13, -0.03], X * s, 0.05, 0.06, STEEL);
            }
            m.rod(Metal, &[[-0.05, 1.34, -0.07], [0.05, 1.34, -0.07]], 0.015, BLACK);
            m.rod(Steel, &[[-0.25, 0.13, -0.03], [0.25, 0.13, -0.03]], 0.01, STEEL);
            for y in [0.3, 0.6, 0.9, 1.12] {
                m.rod(Metal, &[[-0.17, y, 0.03], [0.17, y, 0.03]], 0.011, c);
            }
            m.b(Metal, [0.0, 0.02, 0.15], [0.21, 0.006, 0.13], 0.003, c * 0.8);
        }
        "generator" => {
            let c = v3(0.36, 0.06, 0.03);
            for z in [-0.24, 0.24] {
                m.rod(Metal, &[[-0.38, 0.03, z], [-0.38, 0.53, z], [0.38, 0.53, z], [0.38, 0.03, z], [-0.38, 0.03, z]], 0.017, BLACK * 1.5);
            }
            for x in [-0.38, 0.38] {
                for y in [0.05, 0.53] {
                    m.rod(Metal, &[[x, y, -0.24], [x, y, 0.24]], 0.015, BLACK * 1.5);
                }
            }
            m.b(Metal, [0.0, 0.46, 0.0], [0.3, 0.075, 0.19], 0.035, c);
            m.cyl(Plastic, [0.12, 0.53, 0.0], Y, 0.04, 0.03, BLACK);
            m.b(Metal, [-0.14, 0.22, 0.0], [0.14, 0.15, 0.15], 0.012, STEEL * 0.8);
            for i in 0..8 {
                m.b(Metal, [-0.14, 0.12 + i as f32 * 0.028, 0.0], [0.155, 0.005, 0.165], 0.002, STEEL * 0.6);
            }
            m.cyl(Metal, [0.02, 0.2, 0.0], X, 0.13, 0.29, v3(0.1, 0.1, 0.11));
            m.cyl(Rust, [-0.33, 0.33, -0.12], X, 0.06, 0.2, Vec3::splat(0.6));
            m.b(Metal, [0.12, 0.25, 0.2], [0.16, 0.1, 0.02], 0.006, BLACK * 2.0);
            for i in 0..3 {
                m.cyl(Plastic, [0.03 + i as f32 * 0.09, 0.23, 0.215], Z, 0.027, 0.01, BLACK);
            }
            m.lathe(Plastic, v3(-0.14, 0.25, 0.16), Z, &[[0.09, 0.0], [0.085, 0.03], [0.03, 0.035], [0.0, 0.03]], 20, BLACK);
        }
        "utility_box" => {
            let c = v3(0.2, 0.25, 0.22);
            m.b(Metal, [0.0, 0.56, 0.0], [0.25, 0.54, 0.19], 0.01, c);
            m.b(Metal, [0.0, 1.11, 0.0], [0.27, 0.014, 0.215], 0.006, c * 0.9);
            m.b(Metal, [0.0, 0.58, 0.193], [0.225, 0.47, 0.01], 0.006, c * 1.1);
            m.b(Steel, [0.17, 0.62, 0.21], [0.012, 0.05, 0.012], 0.004, STEEL);
            m.slab(Paint, v3(-0.02, 0.8, 0.2035), v3(0.075, 0.075, 0.001), 0.0005, rz(PI / 4.0), v3(0.5, 0.35, 0.03));
            // Lightning bolt.
            m.slab(Paint, v3(0.0, 0.825, 0.2048), v3(0.009, 0.035, 0.0008), 0.0004, rz(-0.45), BLACK);
            m.slab(Paint, v3(-0.035, 0.77, 0.2048), v3(0.009, 0.035, 0.0008), 0.0004, rz(-0.45), BLACK);
            m.slab(Paint, v3(-0.018, 0.797, 0.2048), v3(0.022, 0.006, 0.0008), 0.0004, rz(0.2), BLACK);
            for i in 0..6 {
                m.slab(Metal, v3(0.0, 0.25 + i as f32 * 0.03, 0.205), v3(0.14, 0.009, 0.004), 0.002, rx(0.5), c * 0.6);
            }
        }
        "planter" => {
            for s in [-1.0, 1.0] {
                for i in 0..3 {
                    let y = 0.07 + i as f32 * 0.115;
                    m.plank([-0.45, y, s * 0.195], [0.45, y, s * 0.195], 0.053, 0.01, Z, WOOD * r.range(0.7, 0.95));
                    m.plank([s * 0.44, y, -0.19], [s * 0.44, y, 0.19], 0.053, 0.01, X, WOOD * r.range(0.7, 0.95));
                }
            }
            m.b(Rubble, [0.0, 0.29, 0.0], [0.43, 0.02, 0.185], 0.01, v3(0.22, 0.16, 0.11));
            // Potatoes, doing better than anyone expected.
            open.geo.m(Paint);
            for p in 0..5 {
                let o = v3(-0.34 + p as f32 * 0.17, 0.3, r.range(-0.07, 0.07));
                for l in 0..14 {
                    let a = l as f32 * 2.4;
                    let d = v3(a.cos(), 0.0, a.sin());
                    let c = o + d * r.range(0.02, 0.08) + Y * r.range(0.04, 0.16);
                    let (u, w) = (d * 0.035 + Y * 0.01, d.cross(Y) * 0.018);
                    open.geo.fan(&[c - u, c + w, c + u, c - w], &[Vec2::ZERO; 4], v3(0.09, 0.17, 0.04) * r.range(0.7, 1.3));
                }
            }
        }
        "fire_pit" => {
            for i in 0..13 {
                let a = i as f32 * TAU / 13.0;
                let s = r.range(0.11, 0.17);
                m.geo.m(Concrete);
                let c = Vec3::splat(r.range(0.28, 0.45));
                kit::boulder(&mut m.geo, r, v3(a.cos() * 0.56, 0.0, a.sin() * 0.56), v3(s, s * 0.8, s), c);
            }
            m.lathe(Cloth, v3(0.0, -0.05, 0.0), Y, &[[0.55, 0.0], [0.3, 0.05], [0.0, 0.07]], 16, Vec3::splat(0.04));
            for i in 0..7 {
                let a = i as f32 * 0.9;
                let d = v3(a.cos(), 0.0, a.sin());
                m.pipe(Planks, &[d * 0.38 + Y * 0.02, d * -0.05 + Y * (0.2 + 0.02 * i as f32)], 0.034, 7, Vec3::splat(0.09));
            }
            for _ in 0..16 {
                let (a, d) = (r.range(0.0, TAU), r.range(0.0, 0.25));
                m.slab(Glow, v3(a.cos() * d, 0.03, a.sin() * d), Vec3::splat(r.range(0.01, 0.024)), 0.006, ry(a), v3(1.5, 0.35, 0.03) * r.range(0.4, 1.0));
            }
        }
        "lifebuoy" => {
            for i in 0..8 {
                let a = i as f32 * TAU / 8.0;
                m.pipe(Plastic, &arc(Y * 0.075, X, Z, 0.31, a, a + TAU / 8.0, 6), 0.075, 12, if i % 2 == 0 { v3(0.48, 0.13, 0.03) } else { v3(0.48, 0.46, 0.4) });
            }
            for i in 0..4 {
                let a = i as f32 * TAU / 4.0;
                m.pipe(Cloth, &curve(&[a + 0.1, a + 0.4, a + 0.8, a + 1.2, a + 1.47].map(|b| v3(b.cos(), 0.0, b.sin()) * if (b - a - 0.8).abs() < 0.6 { 0.415 } else { 0.375 } + Y * 0.06), 3), 0.008, 6, v3(0.35, 0.3, 0.2));
            }
        }
        "buoy" => {
            let c = v3(0.44, 0.09, 0.03);
            m.lathe(Metal, v3(0.0, -0.8, 0.0), Y, &[[0.0, 0.0], [0.12, 0.0], [0.15, 0.3], [0.42, 0.5], [0.48, 0.62], [0.48, 0.92], [0.42, 1.0], [0.2, 1.05], [0.0, 1.06]], 28, c);
            m.lathe(Leather, v3(0.0, -0.1, 0.0), Y, &[[0.48, -0.05], [0.5, -0.03], [0.5, 0.03], [0.48, 0.05]], 28, BLACK);
            for i in 0..4 {
                let (s, k) = (i as f32 * TAU / 4.0 + 0.4).sin_cos();
                m.rod(Metal, &[[k * 0.32, 0.22, s * 0.32], [k * 0.12, 1.4, s * 0.12]], 0.018, c);
            }
            for (y, r) in [(0.7, 0.235), (1.1, 0.17), (1.4, 0.125)] {
                m.pipe(Metal, &arc(Y * y, X, Z, r, 0.0, TAU, 16), 0.013, 6, c);
            }
            m.cyl(Metal, [0.0, 1.4, 0.0], Y, 0.1, 0.06, c);
            m.lathe(Gloss, v3(0.0, 1.46, 0.0), Y, &[[0.07, 0.0], [0.075, 0.1], [0.05, 0.17], [0.0, 0.19]], 16, v3(0.3, 0.03, 0.02));
        }
        "gnome" => {
            let mut k = Clay::new(v3(0.07, 0.13, 0.3));
            k.k = 0.03;
            k.cap([0.0, 0.13, 0.0], [0.0, 0.24, 0.0], 0.092, 0.075);
            for s in [-1.0, 1.0] {
                k.cap([s * 0.075, 0.27, 0.0], [s * 0.105, 0.18, 0.04], 0.03, 0.026).k(0.015);
                k.ball([s * 0.095, 0.165, 0.065], [0.022, 0.022, 0.022]).col(v3(0.5, 0.3, 0.2)).k(0.008);
                k.cap([s * 0.045, 0.06, 0.0], [s * 0.045, 0.02, 0.0], 0.038, 0.035).col(v3(0.16, 0.1, 0.05)).k(0.01);
                k.ball([s * 0.048, 0.022, 0.04], [0.036, 0.026, 0.055]).col(v3(0.05, 0.035, 0.025)).k(0.01);
            }
            k.ball([0.0, 0.345, 0.005], [0.06, 0.058, 0.058]).col(v3(0.5, 0.3, 0.2)).k(0.01);
            k.ball([0.0, 0.29, 0.04], [0.058, 0.08, 0.036]).col(v3(0.48, 0.46, 0.42)).k(0.012);
            k.ball([0.0, 0.342, 0.066], [0.0155, 0.014, 0.014]).col(v3(0.5, 0.25, 0.18)).k(0.004);
            k.cap([0.0, 0.385, 0.0], [0.01, 0.5, -0.01], 0.062, 0.02).col(v3(0.42, 0.04, 0.025)).k(0.008);
            k.cap([0.01, 0.5, -0.01], [0.025, 0.585, -0.015], 0.02, 0.006).col(v3(0.42, 0.04, 0.025)).k(0.01);
            k.mesh(m, 0.0085, Plastic, &|p, c| if (p.y - 0.13).abs() < 0.012 && p.x.abs() < 0.095 { BLACK } else { c });
            for s in [-1.0, 1.0] {
                m.lathe(Gloss, v3(s * 0.021, 0.36, 0.058), v3(s * 0.3, 0.1, 1.0), &[[0.0065, 0.0], [0.0, 0.004]], 8, BLACK);
            }
        }
        "horse_head" => {
            // For a scorn-pole: what is left of a horse.
            let bone = v3(0.4, 0.35, 0.25);
            let mut k = Clay::new(bone);
            k.rough = (0.004, Vec3::splat(40.0));
            k.k = 0.03;
            k.ball([0.0, 0.29, -0.02], [0.06, 0.055, 0.075]);
            k.cap([0.0, 0.28, 0.0], [0.0, 0.14, 0.17], 0.052, 0.03);
            k.cap([0.0, 0.14, 0.17], [0.0, 0.1, 0.21], 0.03, 0.021);
            for s in [-1.0, 1.0] {
                k.cap([s * 0.035, 0.22, -0.05], [s * 0.02, 0.075, 0.15], 0.022, 0.012).k(0.012);
                k.cap([s * 0.05, 0.285, 0.03], [s * 0.035, 0.2, 0.09], 0.013, 0.014).k(0.012);
                k.ball([s * 0.058, 0.27, 0.035], [0.022, 0.024, 0.022]).cut().k(0.008);
                k.cap([s * 0.014, 0.145, 0.205], [s * 0.012, 0.19, 0.16], 0.009, 0.007).cut().k(0.006);
            }
            k.slab([0.0, 0.125, 0.1], [0.045, 0.012, 0.09], 0.01, rx(0.68)).cut().k(0.01);
            k.mesh(m, 0.0072, Skin, &|p, c| c * (0.6 + 0.6 * noise3(p * 22.0)));
            for s in [-1.0, 1.0] {
                for i in 0..6 {
                    m.b(Skin, [s * 0.02, 0.112 + i as f32 * 0.012, 0.165 - i as f32 * 0.015], [0.004, 0.009, 0.006], 0.002, bone * 0.9);
                }
            }
            // Mane.
            open.geo.m(Paint);
            for i in 0..60 {
                let t = i as f32 / 59.0;
                let o = v3(r.range(-0.03, 0.03), 0.34 - t * 0.2, -0.06 - t * 0.05);
                let w = v3(0.006, 0.0, 0.004);
                open.geo.blade(o - w, o + w, o + v3(r.range(-0.1, 0.1), -r.range(0.08, 0.2), -r.range(0.01, 0.07)), v3(0.09, 0.055, 0.03));
            }
        }
        "covered_car" => {
            // Car under a tarpaulin roped down for a winter that never ended.
            let mut k = Clay::new(v3(0.17, 0.19, 0.16));
            k.rough = (0.055, v3(6.0, 0.7, 6.0));
            k.k = 0.2;
            k.slab([0.0, 0.5, 0.0], [0.84, 0.36, 2.08], 0.2, I);
            k.slab([0.0, 1.02, -0.2], [0.68, 0.34, 0.95], 0.2, I);
            // The hem spreads on the ground.
            k.slab([0.0, 0.2, 0.0], [0.93, 0.3, 2.16], 0.12, I);
            k.slab([0.0, -0.3, 0.0], [2.0, 0.3, 3.0], 0.01, I).cut().k(0.02);
            k.mesh(m, 0.04, Cloth, &|p, c| c * (0.7 + 0.5 * noise3(p * 2.5)) * if p.y < 0.2 { v3(0.75, 0.65, 0.5) } else { Vec3::ONE });
            for z in [-1.0, 0.75] {
                let top = if z < 0.0 { 1.37 } else { 1.12 };
                m.hose(Cloth, &[[-0.98, 0.05, z], [-0.93, 0.65, z], [-0.72, top - 0.12, z], [0.0, top + 0.02, z], [0.72, top - 0.12, z], [0.93, 0.65, z], [0.98, 0.05, z]], 0.014, v3(0.3, 0.24, 0.14));
            }
        }
        x => panic!("no model called {x}"),
    }
}

/// Spray can.
fn can(m: &mut Rigged, x: f32, z: f32, h: f32, body: Vec3, cap: Vec3) {
    let o = v3(x, 0.0, z);
    m.lathe(Mat::Metal, o, Y, &[[0.0, 0.0], [0.03, 0.0], [0.031, 0.004], [0.031, h * 0.72], [0.022, h * 0.8]], 18, body);
    m.lathe(Mat::Paint, o, Y, &[[0.0314, h * 0.15], [0.0314, h * 0.6]], 18, cap);
    m.lathe(Mat::Plastic, o, Y, &[[0.022, h * 0.78], [0.027, h * 0.79], [0.026, h * 0.99], [0.024, h], [0.0, h]], 18, cap);
}
fn barrel(m: &mut Rigged, r: f32, h: f32, c: Vec3, sign: bool) {
    let mut p = vec![[0.0, 0.015], [r - 0.02, 0.015], [r - 0.012, 0.0], [r, 0.004], [r, 0.02]];
    for y in [h * 0.33, h * 0.66] {
        p.extend([[r - 0.006, y - 0.03], [r - 0.004, y - 0.018], [r + 0.006, y], [r - 0.004, y + 0.018], [r - 0.006, y + 0.03]]);
    }
    p.extend([[r, h - 0.02], [r, h - 0.004], [r - 0.012, h], [r - 0.02, h - 0.015], [0.0, h - 0.018]]);
    m.lathe(Mat::Metal, Vec3::ZERO, Y, &p, 32, c);
    m.cyl(Mat::Steel, [r * 0.55, h - 0.018, 0.0], Y, 0.03, 0.014, DARK * 2.0);
    m.cyl(Mat::Steel, [-r * 0.6, h - 0.018, 0.05], Y, 0.016, 0.012, DARK * 2.0);
    if !sign {
        return;
    }
    // Trefoil on two sides, laid along the curve; something green seeping out.
    for s in [0.0, PI] {
        let mut dot = |a: f32, y: f32, w: f32, q: f32| {
            let t = ry(s + a / r);
            m.slab(Mat::Paint, t * v3(0.0, y, r - 0.0035), v3(w, w * 0.62, 0.0016), 0.0004, t * rz(q), BLACK);
        };
        for i in 0..3 {
            for (d, w) in [(0.045, 0.02), (0.07, 0.032), (0.095, 0.042)] {
                let a = i as f32 * TAU / 3.0 + PI / 2.0;
                dot(a.cos() * d, h * 0.5 + a.sin() * d, w, a - PI / 2.0);
            }
        }
        dot(0.0, h * 0.5, 0.017, 0.0);
    }
    let green = v3(0.25, 1.1, 0.12);
    for (a, l) in [(0.8f32, 0.3), (1.0, 0.5), (1.25, 0.2), (3.7, 0.4), (4.1, 0.25)] {
        let d = v3(a.cos(), 0.0, a.sin());
        m.pipe(Mat::Glow, &[d * (r + 0.002) + Y * (h - 0.01), d * (r + 0.004) + Y * (h - l * 0.5), d * (r + 0.002) + Y * (h - l)], 0.006, 5, green * 0.6);
    }
    m.lathe(Mat::Glow, v3(0.0, h - 0.016, 0.0), Y, &[[0.13, 0.0], [0.09, 0.003], [0.0, 0.004]], 12, green * 0.7);
}
fn tyre(m: &mut Rigged, o: Vec3, axis: Vec3, r: f32, w: f32) {
    let i = r * 0.6;
    m.lathe(Mat::Leather, o - axis * w, axis, &[[i, 0.02], [i + 0.01, 0.0], [r * 0.85, 0.0], [r * 0.97, 0.02], [r, 0.03], [r, w * 2.0 - 0.03], [r * 0.97, w * 2.0 - 0.02], [r * 0.85, w * 2.0], [i + 0.01, w * 2.0], [i, w * 2.0 - 0.02], [i + 0.03, w * 1.6], [i + 0.03, w * 0.4], [i, 0.02]], 30, BLACK);
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    for k in 0..26 {
        let a = k as f32 * TAU / 26.0;
        let d = u * a.cos() + v * a.sin();
        let q = Quat::from_mat3(&Mat3::from_cols(d.cross(axis), d, axis));
        for s in [-0.5, 0.5] {
            m.slab(Mat::Leather, o + d * r + axis * w * s * 0.85, v3(r * 0.06, 0.006, w * 0.34), 0.003, q * ry(s * 0.9), BLACK * 1.2);
        }
    }
}
/// Armchair or sofa.
fn seat(m: &mut Rigged, w: f32, c: Vec3, h: f32, n: usize) {
    let mut k = Clay::new(c);
    k.rough = (0.013, v3(8.0, 8.0, 8.0));
    k.k = 0.03;
    k.slab([0.0, 0.21, -0.02], [w * 0.95, 0.12, 0.34], 0.04, I);
    k.slab([0.0, h * 0.62, -0.28], [w * 0.88, h * 0.37, 0.085], 0.07, rx(-0.13));
    for s in [-1.0, 1.0] {
        k.slab([s * (w - 0.085), 0.36, 0.0], [0.082, 0.25, 0.35], 0.07, I);
    }
    k.mesh(m, 0.036, Mat::Cloth, &|p, c| c * (0.75 + 0.5 * noise3(p * 5.0)));
    let each = (w - 0.17) / n as f32;
    for i in 0..n {
        let x = -w + 0.17 + each * (2 * i + 1) as f32;
        let mut k = Clay::new(c * 1.12);
        k.rough = (0.014, v3(9.0, 9.0, 9.0));
        k.slab([x, 0.385, 0.05], [each - 0.004, 0.075, 0.29], 0.05, rz(if i == 0 { 0.03 } else { -0.05 }));
        k.slab([x, 0.4 + h * 0.24, -0.185], [each - 0.006, h * 0.25, 0.065], 0.06, rx(-0.16));
        // Springs have gone, and the stuffing with them.
        k.ball([x + 0.06, 0.475, 0.08], [0.14, 0.05, 0.13]).cut().k(0.06);
        k.mesh(m, 0.033, Mat::Cloth, &move |p, c| {
            let hole = p.distance(v3(x + each * 0.5, 0.45, 0.25)) + 0.05 * noise3(p * 30.0);
            if hole < 0.09 { v3(0.42, 0.36, 0.22) } else { c * (0.75 + 0.5 * noise3(p * 6.0)) }
        });
    }
    for x in [-w + 0.09, w - 0.09] {
        for z in [-0.28, 0.26] {
            m.lathe(Mat::Planks, v3(x, 0.0, z), Y, &[[0.0, 0.0], [0.018, 0.0], [0.03, 0.1], [0.0, 0.1]], 10, v3(0.2, 0.12, 0.07));
        }
    }
}
fn shelves(m: &mut Rigged, w: f32, d: f32, h: f32, n: usize, c: Vec3, r: &mut Rng) {
    for s in [-1.0, 1.0] {
        m.b(Mat::Planks, [s * (w - 0.015), h / 2.0, 0.0], [0.015, h / 2.0, d], 0.004, c);
    }
    m.b(Mat::Planks, [0.0, h / 2.0, -d + 0.005], [w - 0.02, h / 2.0 - 0.01, 0.005], 0.001, c * 0.7);
    for i in 0..n {
        let y = 0.06 + (h - 0.09) * i as f32 / (n - 1) as f32;
        let sag = if i > 0 && i + 1 < n && r.chance(0.3) { r.range(-0.05, 0.05) } else { 0.0 };
        m.slab(Mat::Planks, v3(0.0, y, 0.0), v3(w - 0.03, 0.012, d - 0.004), 0.003, rz(sag), c * r.range(0.85, 1.05));
    }
}
/// Cupboard door with a sunk panel.
fn door(m: &mut Rigged, c: Vec3, h: Vec3, col: Vec3) {
    m.slab(Mat::Planks, c - Z * h.z * 0.5, v3(h.x, h.y, h.z * 0.5), 0.002, I, col * 0.8);
    let t = 0.045;
    for s in [-1.0, 1.0] {
        m.slab(Mat::Planks, c + v3(0.0, s * (h.y - t), h.z * 0.3), v3(h.x, t, h.z * 0.7), 0.005, I, col);
        m.slab(Mat::Planks, c + v3(s * (h.x - t), 0.0, h.z * 0.3), v3(t, h.y - t * 2.0, h.z * 0.7), 0.005, I, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A triangle wound the wrong way is invisible from outside.
    fn check(name: &str) {
        let t = std::time::Instant::now();
        let m = build(name, 1.0);
        let ms = t.elapsed().as_millis();
        let g = &m[0].geo;
        let v = |i: u32| Vec3::from(g.v[i as usize].pos);
        let bad = g.idx.chunks(3).filter(|t| {
            let n = (v(t[1]) - v(t[0])).cross(v(t[2]) - v(t[0])).normalize_or_zero();
            let s: Vec3 = t.iter().map(|i| g.v[*i as usize].nor.map(|x| x as f32)).map(|n| Vec3::new(n[0], n[1], n[2])).sum();
            n.dot(s.normalize_or_zero()) < -0.3
        }).count();
        println!("{name}: {ms} ms, {} triangles, {bad} inside out", g.idx.len() / 3);
        assert!(bad * 100 <= g.idx.len() / 3, "{name}");
    }
    #[test]
    fn creatures_face_outwards() {
        creatures::ALL.into_iter().for_each(check);
    }
    const OBJECTS: [&str; 146] = ["raw_meat", "cooked_meat", "water_bottle", "bandage", "lopapeysa", "parka", "leather_jacket", "fatigues", "rad_suit", "beanie", "hard_hat", "helmet", "gas_mask", "tyre_armour", "sign_armour", "vest", "sneakers", "work_boots", "backpack", "knife", "bat", "machete", "axe", "spear", "sledge", "smg", "shotgun", "shells", "fit_silencer", "fit_barrel", "fit_magazine", "fit_sight", "fit_nails", "fit_grip", "fit_weight", "door", "front_door_red", "flask", "bleach", "pills_white", "pills_brown", "syringe_blue", "syringe_red", "inhaler", "coins", "record", "ticket", "turntable", "horn", "terminal", "floppy", "old_radio", "handheld", "atom_clock", "radio_tube", "magnet_coil", "time_arch", "time_hoop", "steel_bits", "wood_bits", "plastic_bits", "glass_bits", "copper_coil", "chips", "glue", "rags", "oil_bottle", "screws", "armour_plate", "mattress", "grenade", "pistol", "rifle", "crowbar", "wrench", "can", "alarm_clock", "boombox", "plastic_jug", "circuit_board", "pump_controller", "laptop", "camera", "bulb", "cassette_player", "tape", "radflush", "drill", "jerrycan", "spray_can", "spray_paint", "brass_pot", "gamepad", "thermos", "microwave", "propane_tank", "rubber_duck", "rations", "fish_can", "med_kit", "ammo_box", "clipboard", "armchair", "sofa", "table", "shelf", "bookshelf", "cabinet", "stove", "television", "bin", "desk", "chair", "plastic_chair", "tool_chest", "workbench", "robot_bench", "bed", "wheelchair", "barrel", "rad_barrel", "barrel_stove", "crate", "military_crate", "cardboard_box", "cement_bag", "compost_bag", "trash_bag", "plastic_crate", "plastic_jerrycan", "tyre", "wheel_rim", "bucket", "lantern", "spade", "suitcase", "hand_truck", "generator", "utility_box", "planter", "fire_pit", "lifebuoy", "buoy", "gnome", "horse_head", "covered_car"];
    #[test]
    fn objects_face_outwards() {
        OBJECTS.into_iter().chain(crate::homeware::ALL).chain(crate::workware::ALL).for_each(check);
    }
}
