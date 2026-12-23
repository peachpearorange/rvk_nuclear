//! Clothes and armour: what people wear, and the same pieces lying about as things to put on.
use crate::creatures::*;
use crate::geo::*;
use crate::gfx::Rigged;
use crate::heads::EYES;
use crate::models::*;
use crate::prelude::*;
use crate::sculpt::*;

const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
const BLACK: Vec3 = v3(0.02, 0.02, 0.021);
const STEEL: Vec3 = v3(0.22, 0.22, 0.22);

/// Patterns in world.wgsl, by number.
pub const CHECKS: f32 = 1.0;
pub const STRIPES: f32 = 2.0;
pub const BLOTS: f32 = 3.0;
fn mark(m: &mut Rigged, from: usize, kind: f32, own: f32) {
    m.geo.v[from..].iter_mut().for_each(|v| v.uv = [kind * 10.0 + 1.0, own]);
}
fn down(x: f32, z: f32, y0: f32, y1: f32) -> Vec<Vec3> {
    (0..=10).map(|i| v3(x, y0 + (y1 - y0) * i as f32 / 10.0, z)).collect()
}
/// A pocket sewn on: its outline, and a flap.
fn pocket(m: &mut Rigged, c: &Clay, o: Vec3, w: f32, h: f32, col: Vec3) {
    let e = |x: f32, y: f32| o + v3(x * w, y * h, 0.0);
    c.lay(m, &curve(&[e(-1.0, 0.8), e(-1.0, -0.8), e(-0.8, -1.0), e(0.8, -1.0), e(1.0, -0.8), e(1.0, 0.8)], 3), 0.0035, 0.0012, Mat::Cloth, col * 0.6);
    c.lay(m, &[e(-1.05, 0.75), e(-0.3, 0.72), e(0.3, 0.72), e(1.05, 0.75)], h * 0.5, 0.0045, Mat::Cloth, col * 0.95);
    c.lay(m, &[e(-0.09, 0.62), e(0.09, 0.62)], 0.01, 0.0075, Mat::Steel, STEEL);
}
fn zip(m: &mut Rigged, c: &Clay, x: f32, y0: f32, y1: f32, tape: Vec3) {
    c.lay(m, &down(x, 0.4, y0, y1), 0.02, 0.0015, Mat::Cloth, tape);
    c.lay(m, &down(x, 0.4, y0, y1), 0.0055, 0.0035, Mat::Steel, STEEL * 1.3);
    c.lay(m, &[v3(x, y1 - 0.035, 0.4), v3(x, y1 - 0.01, 0.4)], 0.007, 0.007, Mat::Steel, STEEL * 1.6);
}
/// Side seams and hems, so cloth looks cut and sewn.
fn seams(m: &mut Rigged, c: &Clay, y0: f32, y1: f32, col: Vec3) {
    for x in [-0.4, 0.4] {
        c.lay(m, &down(x, -0.01, y0, y1), 0.004, 0.0012, Mat::Cloth, col * 0.55);
    }
    for i in 0..2 {
        let (e, w) = (side(MAN.elbow, i), side(MAN.wrist, i));
        let d = (w - e).normalize();
        let ring: Vec<Vec3> = (0..=12).map(|k| Quat::from_axis_angle(d, k as f32 * 0.5236) * (d.any_orthonormal_vector() * 0.12)).map(|o| e.lerp(w, 0.88) + o).collect();
        c.lay(m, &ring, 0.004, 0.0012, Mat::Cloth, col * 0.55);
    }
}

// ------------------------------------------------------------------------------------ on the body

/// Lopapeysa: wool with a patterned yoke, or a plain jumper with a high neck.
pub fn jumper(m: &mut Rigged, col: Vec3, yoke: Option<f32>, bust: f32) {
    let from = m.geo.v.len();
    let mut c = cloth(col);
    trunk(&mut c, 0.02, 0.0, bust);
    c.cap([-0.06, 0.88, 0.0], [0.06, 0.88, 0.0], 0.128, 0.13).on(0);
    sleeves(&mut c, &MAN, 0.016);
    c.cap([0.0, 1.49, -0.018], [0.0, if yoke.is_some() { 1.53 } else { 1.56 }, -0.012], 0.07, 0.066).on(1).k(0.02);
    c.mesh(m, 0.0162, Mat::Knit, &|_, c| c);
    mark(m, from, yoke.is_some() as u8 as f32, yoke.unwrap_or(0.0));
}
/// `kind` as in the shader. Sleeves can be left off.
pub fn shirt(m: &mut Rigged, col: Vec3, kind: f32, belly: f32, arms: bool) {
    let from = m.geo.v.len();
    let mut c = cloth(col);
    trunk(&mut c, 0.013, belly, 0.0);
    if arms {
        sleeves(&mut c, &MAN, 0.012);
    }
    c.cap([0.0, 1.48, -0.018], [0.0, 1.527, -0.01], 0.067, 0.066).on(1).k(0.018);
    c.mesh(m, 0.0162, Mat::Cloth, &|_, c| c);
    mark(m, from, kind, 0.0);
    c.lay(m, &down(0.0, 0.4, 1.0, 1.5), 0.03, 0.0015, Mat::Cloth, col * 0.75);
    for i in 0..5 {
        c.lay(m, &[v3(-0.005, 1.08 + i as f32 * 0.09, 0.4), v3(0.005, 1.08 + i as f32 * 0.09, 0.4)], 0.01, 0.004, Mat::Plastic, Vec3::splat(0.35));
    }
}
pub fn long_coat(m: &mut Rigged, col: Vec3, hem: f32) {
    let mut c = cloth(col);
    trunk(&mut c, 0.03, 0.01, 0.006);
    sleeves(&mut c, &MAN, 0.02);
    skirt(&mut c, hem, 0.15);
    c.slab([0.0, 1.1, 0.26], [0.045, 0.5, 0.2], 0.01, Quat::IDENTITY).cut().k(0.015);
    c.slab([0.0, 1.49, 0.17], [0.09, 0.09, 0.1], 0.01, Quat::from_rotation_z(0.785)).cut().k(0.015);
    c.cap([-0.085, 1.49, -0.05], [0.085, 1.49, -0.05], 0.03, 0.03).on(1).k(0.012);
    c.mesh(m, 0.0149, Mat::Cloth, &|_, c| c);
    seams(m, &c, hem + 0.03, 1.32, col);
    for s in [-1.0, 1.0] {
        pocket(m, &c, v3(s * 0.12, 0.96, 0.4), 0.045, 0.055, col);
        // Lapels, folded back.
        let edge = [v3(s * 0.1, 1.5, 0.3), v3(s * 0.105, 1.42, 0.35), v3(s * 0.088, 1.33, 0.4), v3(s * 0.066, 1.24, 0.4)];
        c.lay(m, &curve(&edge, 4), 0.042, 0.007, Mat::Cloth, col * 0.85);
        for y in [1.17, 1.07, 0.97] {
            c.lay(m, &[v3(s * 0.066 - 0.008, y, 0.4), v3(s * 0.066 + 0.008, y, 0.4)], 0.016, 0.006, Mat::Plastic, BLACK * 2.0);
        }
    }
}
/// Quilted, with fur round the hood.
pub fn parka(m: &mut Rigged, open: &mut Rigged, col: Vec3) {
    let mut c = cloth(col);
    c.rough.0 = 0.004;
    trunk(&mut c, 0.028, 0.01, 0.0);
    sleeves(&mut c, &MAN, 0.022);
    c.cap([-0.06, 0.88, 0.0], [0.06, 0.88, 0.0], 0.14, 0.142).on(0);
    // Down in rolls.
    for i in 0..7 {
        let y = 0.88 + i as f32 * 0.082;
        c.cap([-0.05, y, -0.003], [0.05, y, -0.003], 0.136, 0.136).s(1.05, 1.0, if y > 1.12 { 0.96 } else { 1.0 }).on((y > 1.1) as u8).k(0.012);
        c.blobs.last_mut().unwrap().slim(0.5);
    }
    for i in 0..2 {
        let (s, e, w) = (side(MAN.shoulder, i), side(MAN.elbow, i), side(MAN.wrist, i));
        for j in 0..7 {
            let t = j as f32 / 6.0 * 1.85 + 0.12;
            let (p, r, b) = if t < 1.0 { (s.lerp(e, t), 0.082 - 0.012 * t, 3) } else { (e.lerp(w, t - 1.0), 0.07 - 0.012 * (t - 1.0), 5) };
            c.ball(p.to_array(), [r, r, r]).on(b + i as u8).k(0.014);
        }
    }
    c.cap([0.0, 1.5, -0.02], [0.0, 1.53, -0.01], 0.084, 0.082).on(1).k(0.012);
    c.ball([0.0, 1.47, -0.12], [0.11, 0.075, 0.065]).on(1).k(0.03);
    c.mesh(m, 0.0149, Mat::Cloth, &|_, c| c);
    zip(m, &c, 0.0, 0.8, 1.53, col * 0.5);
    for s in [-1.0, 1.0] {
        c.lay(m, &[v3(s * 0.085, 1.06, 0.4), v3(s * 0.13, 0.94, 0.4)], 0.014, 0.004, Mat::Cloth, col * 0.45);
    }
    // Fur along the edge of the hood.
    open.geo.m(Mat::Hair);
    let r = &mut crate::city::Rng::new(5);
    let edge = curve(&[v3(0.06, 1.545, 0.05), v3(0.1, 1.55, -0.01), v3(0.115, 1.535, -0.09), v3(0.07, 1.5, -0.175), v3(0.0, 1.49, -0.19), v3(-0.07, 1.5, -0.175), v3(-0.115, 1.535, -0.09), v3(-0.1, 1.55, -0.01), v3(-0.06, 1.545, 0.05)], 10);
    for p in edge.windows(2).flat_map(|w| [w[0], w[0].lerp(w[1], 0.5), w[0], w[1]]) {
        let out = (v3(p.x, 0.0, p.z + 0.03).normalize_or(Vec3::Z) + v3(r.range(-0.6, 0.6), r.range(0.2, 1.3), r.range(-0.6, 0.6))).normalize();
        crate::heads::tuft(open, p - out * 0.008, out, 0.045, 0.02, v3(0.3, 0.24, 0.16) * r.range(0.6, 1.2), 1, r);
    }
}
/// Fisherman's oilskins, hood down.
pub fn oilskin(m: &mut Rigged, col: Vec3) {
    let mut c = cloth(col);
    trunk(&mut c, 0.032, 0.0, 0.01);
    sleeves(&mut c, &MAN, 0.024);
    skirt(&mut c, 0.78, 0.15);
    c.cap([-0.05, 1.5, -0.08], [0.05, 1.5, -0.08], 0.06, 0.06).on(1).k(0.03);
    for s in [-1.0, 1.0] {
        c.cap([s * 0.075, 1.5, -0.03], [s * 0.03, 1.46, 0.075], 0.032, 0.028).on(1).k(0.03);
    }
    c.mesh(m, 0.0162, Mat::Plastic, &|_, c| c);
    c.lay(m, &down(0.022, 0.4, 0.8, 1.44), 0.05, 0.004, Mat::Plastic, col * 0.85);
    let ring = |y: f32| -> Vec<Vec3> { (0..=32).map(|k| k as f32 * 0.19635).map(|a| v3(a.sin() * 0.4, y, a.cos() * 0.4)).collect() };
    c.lay(m, &ring(1.19), 0.036, 0.0015, Mat::Paint, v3(0.42, 0.43, 0.42));
    for y in [1.36, 1.24, 1.1, 0.96] {
        c.lay(m, &[v3(0.012, y, 0.4), v3(0.024, y, 0.4)], 0.012, 0.009, Mat::Steel, STEEL * 1.5);
    }
}
pub fn leather_jacket(m: &mut Rigged, col: Vec3) {
    let mut c = cloth(col);
    trunk(&mut c, 0.026, 0.0, 0.0);
    sleeves(&mut c, &MAN, 0.018);
    c.cap([-0.06, 0.93, 0.0], [0.06, 0.93, 0.0], 0.118, 0.12).on(0).k(0.02);
    for s in [-1.0, 1.0] {
        c.cap([s * 0.085, 1.5, -0.04], [s * 0.055, 1.485, 0.05], 0.026, 0.02).on(1).k(0.02);
    }
    c.cap([-0.085, 1.5, -0.05], [0.085, 1.5, -0.05], 0.03, 0.03).on(1).k(0.015);
    c.slab([0.0, 0.79, 0.0], [0.4, 0.08, 0.4], 0.01, Quat::IDENTITY).cut().k(0.008);
    c.mesh(m, 0.0149, Mat::Leather, &|_, c| c);
    zip(m, &c, 0.035, 0.9, 1.43, col * 0.5);
    for s in [-1.0, 1.0] {
        c.lay(m, &[v3(s * 0.075, 1.12, 0.4), v3(s * 0.12, 1.0, 0.4)], 0.0065, 0.003, Mat::Steel, STEEL);
        c.lay(m, &curve(&[v3(s * 0.07, 1.49, 0.3), v3(s * 0.085, 1.4, 0.35), v3(s * 0.045, 1.34, 0.4)], 4), 0.036, 0.007, Mat::Leather, col * 0.85);
        c.lay(m, &curve(&[v3(s * 0.2, 1.36, 0.3), v3(s * 0.1, 1.31, 0.4), v3(s * 0.05, 1.3, 0.4)], 3), 0.004, 0.0015, Mat::Leather, col * 0.5);
    }
    c.lay(m, &(0..=32).map(|k| k as f32 * 0.19635).map(|a| v3(a.sin() * 0.4, 0.915, a.cos() * 0.4)).collect::<Vec<_>>(), 0.005, 0.0015, Mat::Leather, col * 0.5);
}
/// Trousers and jacket for work: plain, or blotted green.
pub fn fatigues(m: &mut Rigged, col: Vec3, kind: f32) {
    let from = m.geo.v.len();
    let mut c = cloth(col);
    trunk(&mut c, 0.024, 0.0, 0.0);
    sleeves(&mut c, &MAN, 0.018);
    c.cap([-0.06, 0.9, 0.0], [0.06, 0.9, 0.0], 0.125, 0.128).on(0);
    c.cap([0.0, 1.48, -0.02], [0.0, 1.53, -0.014], 0.078, 0.074).on(1).k(0.012);
    c.mesh(m, 0.0149, Mat::Cloth, &|_, c| c);
    mark(m, from, kind, 0.0);
    zip(m, &c, 0.0, 0.8, 1.5, col * 0.6);
    seams(m, &c, 0.8, 1.32, col);
    for s in [-1.0, 1.0] {
        pocket(m, &c, v3(s * 0.08, 1.32, 0.4), 0.036, 0.042, col);
        pocket(m, &c, v3(s * 0.095, 0.99, 0.4), 0.045, 0.05, col);
    }
}
/// Orange with bands that shine.
pub fn hivis(m: &mut Rigged) {
    let col = v3(0.75, 0.2, 0.02);
    let mut c = cloth(col);
    c.rough.0 = 0.004;
    trunk(&mut c, 0.04, 0.0, 0.0);
    c.cap([-0.06, 0.88, 0.0], [0.06, 0.88, 0.0], 0.142, 0.145).on(0);
    c.slab([0.0, 1.49, 0.17], [0.075, 0.075, 0.1], 0.01, Quat::from_rotation_z(0.785)).cut().k(0.01);
    for s in [-1.0, 1.0] {
        c.ball([s * 0.245, 1.4, -0.01], [0.075, 0.12, 0.12]).cut().k(0.01);
    }
    c.mesh(m, 0.0149, Mat::Cloth, &|_, c| c);
    let ring = |y: f32| -> Vec<Vec3> { (0..=32).map(|k| k as f32 * 0.19635).map(|a| v3(a.sin() * 0.4, y, a.cos() * 0.4)).collect() };
    for y in [0.92, 1.12] {
        c.lay(m, &ring(y), 0.045, 0.0015, Mat::Paint, v3(0.55, 0.57, 0.56));
    }
    for s in [-1.0, 1.0] {
        c.lay(m, &down(s * 0.12, 0.4, 1.12, 1.44), 0.045, 0.0018, Mat::Paint, v3(0.55, 0.57, 0.56));
    }
    zip(m, &c, 0.0, 0.8, 1.3, col * 0.5);
}
/// Everything in one, taped shut. The hood is for whoever wears it.
pub fn rad_suit(m: &mut Rigged) {
    let col = v3(0.62, 0.48, 0.05);
    let mut c = cloth(col);
    trunk(&mut c, 0.036, 0.0, 0.0);
    sleeves(&mut c, &MAN, 0.026);
    trousers(&mut c, &MAN, 0.032);
    c.cap([0.0, 1.49, -0.03], [0.0, 1.55, -0.05], 0.09, 0.085).on(1).k(0.03);
    c.mesh(m, 0.0189, Mat::Plastic, &|_, c| c);
    c.lay(m, &down(0.03, 0.4, 0.95, 1.5), 0.045, 0.003, Mat::Plastic, v3(0.3, 0.3, 0.28));
    let disc: Vec<Vec3> = (0..=16).map(|k| k as f32 * 0.3927).map(|a| v3(-0.09 + a.cos() * 0.03, 1.34 + a.sin() * 0.03, 0.4)).collect();
    c.lay(m, &disc, 0.006, 0.002, Mat::Paint, BLACK);
    for k in 0..3 {
        let a = k as f32 * 2.0944 + 1.5708;
        c.lay(m, &[v3(-0.09 + a.cos() * 0.008, 1.34 + a.sin() * 0.008, 0.4), v3(-0.09 + a.cos() * 0.024, 1.34 + a.sin() * 0.024, 0.4)], 0.015, 0.002, Mat::Paint, BLACK);
    }
}

// ------------------------------------------------------------------------------------ legs and feet

/// Work trousers with pockets on the thighs, or jeans.
pub fn pants(m: &mut Rigged, col: Vec3, cargo: bool, kind: f32) {
    let from = m.geo.v.len();
    let mut c = cloth(col);
    trousers(&mut c, &MAN, if cargo { 0.018 } else { 0.012 });
    c.mesh(m, 0.0203, Mat::Cloth, &|_, c| c);
    mark(m, from, kind, 0.0);
    for s in [-1.0, 1.0] {
        c.lay(m, &curve(&[v3(s * 0.4, 0.98, 0.0), v3(s * 0.4, 0.7, 0.01), v3(s * 0.4, 0.5, 0.012), v3(s * 0.4, 0.2, 0.0)], 4), 0.004, 0.0012, Mat::Cloth, if cargo { col * 0.55 } else { v3(0.3, 0.17, 0.05) });
        c.lay(m, &curve(&[v3(s * 0.07, 1.0, 0.4), v3(s * 0.1, 0.94, 0.4), v3(s * 0.4, 0.91, 0.12)], 3), 0.0035, 0.0012, Mat::Cloth, col * 0.55);
        if cargo {
            let o = v3(s * 0.4, 0.68, 0.01);
            let e = |z: f32, y: f32| o + v3(0.0, y * 0.075, z * 0.055);
            c.lay(m, &curve(&[e(-1.0, 0.8), e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 0.8)], 4), 0.004, 0.0015, Mat::Cloth, col * 0.55);
            c.lay(m, &[e(-1.05, 0.75), e(0.0, 0.75), e(1.05, 0.75)], 0.04, 0.006, Mat::Cloth, col * 0.95);
        }
    }
}
/// Bib and braces over the shirt.
pub fn overalls(m: &mut Rigged, col: Vec3) {
    pants(m, col, false, 0.0);
    let mut c = cloth(col);
    c.rough.0 = 0.004;
    c.cap([0.0, 1.05, 0.004], [0.0, 1.28, -0.002], 0.146, 0.152).s(1.0, 1.0, 0.93).on(1);
    c.cap([-0.05, 0.98, 0.0], [0.05, 0.98, 0.0], 0.122, 0.124).on(0);
    c.slab([0.0, 1.3, -0.17], [0.4, 0.22, 0.14], 0.01, Quat::IDENTITY).cut().k(0.01);
    for s in [-1.0, 1.0] {
        c.slab([s * 0.26, 1.3, 0.0], [0.14, 0.17, 0.4], 0.01, Quat::from_rotation_z(s * 0.12)).cut().k(0.02);
    }
    c.slab([0.0, 1.5, 0.0], [0.4, 0.13, 0.4], 0.01, Quat::IDENTITY).cut().k(0.01);
    c.mesh(m, 0.0149, Mat::Cloth, &|_, c| c);
    pocket(m, &c, v3(0.0, 1.28, 0.4), 0.06, 0.055, col);
    let mut body = Clay::new(col);
    trunk(&mut body, 0.016, 0.0, 0.0);
    for s in [-1.0, 1.0] {
        body.lay(m, &curve(&[v3(s * 0.09, 1.34, 0.3), v3(s * 0.095, 1.45, 0.2), v3(s * 0.09, 1.6, -0.02), v3(s * 0.07, 1.45, -0.3), v3(s * 0.03, 1.2, -0.4)], 5), 0.034, 0.005, Mat::Cloth, col * 0.9);
        body.lay(m, &[v3(s * 0.09, 1.35, 0.3), v3(s * 0.09, 1.38, 0.3)], 0.038, 0.012, Mat::Steel, v3(0.35, 0.27, 0.12));
    }
}
pub fn sneakers(m: &mut Rigged, col: Vec3) {
    let mut c = Clay::new(col);
    for i in 0..2 {
        let a = side(MAN.ankle, i);
        let p = |x: f32, y: f32, z: f32| (a + side(v3(x, y, z), i)).to_array();
        c.bone = 13 + i as u8;
        c.cap(p(0.0, 0.01, -0.012), p(0.0, -0.03, -0.01), 0.046, 0.045).k(0.02);
        c.cap(p(0.0, -0.05, -0.045), p(0.006, -0.056, 0.125), 0.038, 0.037).k(0.03);
        c.cap(p(0.0, -0.02, 0.01), p(0.004, -0.045, 0.085), 0.04, 0.034).k(0.03);
        c.slab(p(0.003, -0.115, 0.05), [0.2, 0.031, 0.3], 0.004, Quat::IDENTITY).cut().k(0.004);
    }
    c.mesh(m, 0.013, Mat::Leather, &|p, c| if p.y < 0.034 { Vec3::splat(0.5) } else { c });
    for i in 0..2 {
        let a = side(MAN.ankle, i);
        for k in 0..5 {
            let z = 0.035 + k as f32 * 0.016;
            c.lay(m, &[a + v3(-0.022, 0.1, z), a + v3(0.0, 0.1, z + 0.006), a + v3(0.022, 0.1, z)], 0.006, 0.003, Mat::Cloth, Vec3::splat(0.5));
        }
        for s in [-1.0, 1.0] {
            c.lay(m, &curve(&[a + v3(s * 0.2, -0.02, -0.03), a + v3(s * 0.2, -0.05, 0.03), a + v3(s * 0.2, -0.04, 0.08)], 3), 0.01, 0.002, Mat::Paint, Vec3::splat(0.5));
        }
    }
}
/// Boots with laces and, if asked, a steel cap.
pub fn work_boots(m: &mut Rigged, col: Vec3, steel: bool) {
    let c = boots(m, &MAN, col, 0.14);
    for i in 0..2 {
        let a = side(MAN.ankle, i);
        for k in 0..6 {
            let (y, z) = [(0.12, 0.0), (0.09, 0.0), (0.06, 0.0), (0.03, 0.01), (0.1, 0.05), (0.1, 0.075)][k];
            let ahead = if k < 4 { v3(0.0, 0.0, 0.2) } else { v3(0.0, 0.0, z) };
            c.lay(m, &[a + v3(-0.02, y, 0.0) + ahead, a + v3(0.0, y - 0.006, 0.01) + ahead, a + v3(0.02, y, 0.0) + ahead], 0.0055, 0.003, Mat::Cloth, v3(0.25, 0.2, 0.1));
        }
        if steel {
            let k = m.geo.v.len();
            m.lathe(Mat::Steel, a + v3(0.004, -0.058, 0.1), Vec3::Z, &[[0.047, 0.0], [0.047, 0.03], [0.038, 0.055], [0.02, 0.07], [0.0, 0.074]], 16, STEEL * 1.3);
            m.geo.v[k..].iter_mut().for_each(|v| v.pos[1] = v.pos[1].max(0.012));
            m.bind(13 + i as u8);
        }
    }
}

// ------------------------------------------------------------------------------------------- hats

pub fn beanie(m: &mut Rigged, col: Vec3) {
    let from = m.geo.v.len();
    let mut h = Clay::new(col);
    h.ball([0.0, 0.078, -0.018], [0.0915, 0.08, 0.109]);
    h.slab([0.0, -0.03, 0.0], [0.2, 0.068, 0.2], 0.01, Quat::from_rotation_x(0.12)).cut().k(0.008);
    let h = h.placed(1.0, EYES, 2);
    h.mesh(m, 0.0075, Mat::Knit, &|_, c| c);
    // Turned up at the edge.
    let ring: Vec<Vec3> = (0..=24).map(|k| k as f32 * 0.2618).map(|a| EYES + v3(a.sin() * 0.2, 0.062 - a.cos() * 0.013, a.cos() * 0.22 - 0.018)).collect();
    h.lay(m, &ring, 0.036, 0.007, Mat::Knit, col * 0.8);
    mark(m, from, 0.0, 0.0);
}
pub fn flat_cap(m: &mut Rigged, col: Vec3) {
    let mut h = Clay::new(col);
    h.ball([0.0, 0.082, -0.008], [0.096, 0.042, 0.116]);
    h.ball([0.0, 0.07, -0.02], [0.088, 0.05, 0.106]).k(0.02);
    h.slab([0.0, 0.0, 0.0], [0.2, 0.05, 0.2], 0.008, Quat::from_rotation_x(0.1)).cut().k(0.006);
    h.cap([-0.045, 0.058, 0.09], [0.045, 0.058, 0.09], 0.011, 0.011).k(0.02);
    h.cap([-0.03, 0.05, 0.112], [0.03, 0.05, 0.112], 0.008, 0.008).k(0.015);
    h.placed(1.0, EYES, 2).mesh(m, 0.007, Mat::Cloth, &|_, c| c);
}
/// Builder's hat.
pub fn hard_hat(m: &mut Rigged, col: Vec3) {
    m.lathe(Mat::Plastic, EYES + v3(0.0, 0.06, -0.014), v3(0.0, 1.0, -0.06), &[[0.1, 0.0], [0.124, -0.004], [0.126, 0.001], [0.105, 0.009], [0.1, 0.04], [0.083, 0.072], [0.05, 0.09], [0.0, 0.096]], 30, col);
    m.lathe(Mat::Plastic, EYES + v3(0.0, 0.06, -0.014), v3(0.0, -1.0, 0.06), &[[0.0, -0.05], [0.1, 0.0], [0.124, 0.0035]], 30, col * 0.4);
    let over: Vec<Vec3> = (0..=12).map(|i| (i as f32 / 12.0 - 0.5) * 2.7).map(|a| EYES + v3(0.0, 0.065 + a.cos() * 0.092, -0.017 - a.sin() * 0.1)).collect();
    m.pipe(Mat::Plastic, &over, 0.009, 7, col);
    let peak: Vec<Vec3> = (0..=8).map(|i| (i as f32 / 8.0 - 0.5) * 1.6).map(|a| EYES + v3(a.sin() * 0.112, 0.052, a.cos() * 0.13 - 0.006)).collect();
    m.pipe(Mat::Plastic, &peak, 0.008, 6, col);
    m.bind(2);
}
/// Steel pot with a strap.
pub fn helmet(m: &mut Rigged, col: Vec3) {
    m.lathe(Mat::Metal, EYES + v3(0.0, 0.045, -0.016), v3(0.0, 1.0, -0.05), &[[0.11, -0.012], [0.121, -0.016], [0.123, -0.01], [0.11, 0.012], [0.106, 0.05], [0.088, 0.086], [0.05, 0.107], [0.0, 0.113]], 32, col);
    m.lathe(Mat::Leather, EYES + v3(0.0, 0.045, -0.016), v3(0.0, -1.0, 0.05), &[[0.0, -0.06], [0.098, -0.02], [0.121, 0.016]], 32, v3(0.05, 0.035, 0.025));
    m.bind(2);
}
/// Rubber face, two lenses and a filter.
pub fn gas_mask(m: &mut Rigged) {
    let mut c = Clay::new(v3(0.035, 0.036, 0.033));
    c.ball([0.0, 0.0, 0.05], [0.066, 0.083, 0.048]);
    c.ball([0.0, -0.048, 0.072], [0.042, 0.04, 0.044]);
    c.cap([0.0, 0.03, 0.094], [0.0, -0.02, 0.105], 0.012, 0.014).k(0.015);
    c.placed(1.0, EYES, 2).mesh(m, 0.006, Mat::Leather, &|_, c| c);
    for s in [-1.0, 1.0] {
        let ax = v3(s * 0.28, 0.05, 1.0);
        let o = EYES + v3(s * 0.032, 0.012, 0.083);
        m.lathe(Mat::Steel, o, ax, &[[0.025, 0.0], [0.026, 0.014], [0.021, 0.0165], [0.0205, 0.012]], 18, v3(0.2, 0.17, 0.12));
        m.lathe(Mat::Gloss, o, ax, &[[0.021, 0.0115], [0.012, 0.0145], [0.0, 0.0155]], 18, v3(0.05, 0.03, 0.008));
        m.pipe(Mat::Leather, &[EYES + v3(s * 0.06, 0.02, 0.05), EYES + v3(s * 0.09, 0.03, -0.01), EYES + v3(s * 0.07, 0.035, -0.09), EYES + v3(0.0, 0.035, -0.12)], 0.006, 5, BLACK);
    }
    m.lathe(Mat::Metal, EYES + v3(0.0, -0.06, 0.1), v3(0.0, -0.4, 1.0), &[[0.02, 0.0], [0.02, 0.012], [0.034, 0.012], [0.034, 0.045], [0.03, 0.05], [0.024, 0.046], [0.0, 0.046]], 20, v3(0.1, 0.12, 0.08));
    m.bind(2);
}
pub fn goggles(m: &mut Rigged) {
    for s in [-1.0, 1.0] {
        let o = EYES + v3(s * 0.032, 0.062, 0.072);
        m.lathe(Mat::Leather, o, v3(s * 0.25, 0.5, 1.0), &[[0.026, 0.0], [0.026, 0.02], [0.021, 0.021]], 16, v3(0.05, 0.035, 0.025));
        m.lathe(Mat::Gloss, o, v3(s * 0.25, 0.5, 1.0), &[[0.021, 0.014], [0.0, 0.016]], 16, v3(0.01, 0.03, 0.02));
    }
    m.bind(2);
}

// ---------------------------------------------------------------------------------------- armour

/// A road sign on the chest: yellow for danger, or blue.
pub fn sign(m: &mut Rigged, blue: bool) {
    let q = Quat::from_rotation_x(-0.05);
    if blue {
        m.slab(Mat::Metal, v3(0.0, 1.27, 0.178), v3(0.15, 0.15, 0.006), 0.004, q, v3(0.1, 0.2, 0.42));
        m.slab(Mat::Metal, v3(0.0, 1.27, 0.186), v3(0.03, 0.1, 0.003), 0.002, q, Vec3::splat(0.5));
    } else {
        let (sign, q) = (v3(0.5, 0.36, 0.03), Quat::from_rotation_z(0.785) * Quat::from_rotation_x(0.05));
        m.slab(Mat::Metal, v3(-0.01, 1.27, 0.166), v3(0.125, 0.125, 0.006), 0.004, q, sign);
        m.slab(Mat::Metal, v3(-0.01, 1.27, 0.171), v3(0.1, 0.1, 0.004), 0.002, q, Vec3::splat(0.03));
        m.slab(Mat::Metal, v3(-0.01, 1.27, 0.1725), v3(0.094, 0.094, 0.004), 0.002, q, sign);
        for (x, y) in [(0.0, 0.15), (0.0, -0.15), (0.15, 0.0), (-0.15, 0.0)] {
            m.lathe(Mat::Steel, v3(-0.01 + x, 1.27 + y, 0.172), Vec3::Z, &[[0.009, 0.0], [0.008, 0.005], [0.0, 0.007]], 7, STEEL);
        }
    }
    for s in [-1.0, 1.0] {
        m.pipe(Mat::Leather, &curve(&[v3(s * 0.1, 1.36, 0.165), v3(s * 0.11, 1.45, 0.09), v3(s * 0.105, 1.485, 0.0), v3(s * 0.09, 1.42, -0.11), v3(s * 0.05, 1.25, -0.15)], 4), 0.009, 5, v3(0.06, 0.04, 0.025));
    }
    m.bind(1);
}
/// Strips of tyre, wired together, with half a tyre on each shoulder.
pub fn tyres(m: &mut Rigged) {
    let rubber = v3(0.028, 0.028, 0.029);
    let mut c = Clay::new(rubber);
    trunk(&mut c, 0.034, 0.0, 0.0);
    let bend = |y: f32, from: f32, to: f32| -> Vec<Vec3> { (0..=16).map(|k| from + (to - from) * k as f32 / 16.0).map(|a| v3(a.sin() * 0.4, y, a.cos() * 0.4)).collect() };
    for i in 0..5 {
        let y = 0.98 + i as f32 * 0.082;
        c.lay(m, &bend(y, -1.5, 1.5), 0.076, 0.016, Mat::Leather, rubber);
        c.lay(m, &bend(y, 1.65, 4.63), 0.076, 0.016, Mat::Leather, rubber);
        // Tread.
        for k in 0..17 {
            let a = (k as f32 / 16.0 - 0.5) * 2.8;
            for s in [-1.0, 1.0] {
                let p = |d: f32, h: f32| v3((a + d).sin() * 0.4, y + h * s, (a + d).cos() * 0.4);
                c.lay(m, &[p(0.0, 0.006), p(0.03, 0.033)], 0.018, 0.022, Mat::Leather, rubber * 0.8);
            }
        }
        for a in [-1.35f32, 1.35] {
            c.lay(m, &[v3(a.sin() * 0.4, y - 0.02, a.cos() * 0.4), v3(a.sin() * 0.4, y + 0.02, a.cos() * 0.4)], 0.004, 0.02, Mat::Steel, STEEL * 1.5);
        }
    }
    for i in 0..2 {
        let half: Vec<Vec3> = (0..=10).map(|k| k as f32 / 10.0 * 3.6 - 1.8).map(|a| side(MAN.shoulder + v3(0.015, 0.016, 0.0) + v3(a.cos() * 0.08, a.cos() * 0.06, a.sin() * 0.1), i)).collect();
        m.pipe(Mat::Leather, &half, 0.034, 9, rubber);
        m.bind(3 + i as u8);
    }
}
/// Policeman's vest with pouches.
pub fn vest(m: &mut Rigged, col: Vec3) {
    let mut c = cloth(col);
    c.rough.0 = 0.003;
    trunk(&mut c, 0.044, 0.0, 0.0);
    c.slab([0.0, 0.84, 0.0], [0.4, 0.16, 0.4], 0.02, Quat::IDENTITY).cut().k(0.015);
    c.slab([0.0, 1.55, 0.1], [0.095, 0.13, 0.4], 0.04, Quat::IDENTITY).cut().k(0.02);
    for s in [-1.0, 1.0] {
        c.ball([s * 0.25, 1.41, -0.01], [0.09, 0.13, 0.15]).cut().k(0.012);
    }
    c.mesh(m, 0.0142, Mat::Cloth, &|_, c| c);
    let row = |y: f32| [v3(-0.13, y, 0.4), v3(-0.065, y, 0.4), v3(0.0, y, 0.4), v3(0.065, y, 0.4), v3(0.13, y, 0.4)];
    for y in [1.33, 1.29] {
        c.lay(m, &row(y), 0.024, 0.003, Mat::Cloth, col * 0.7);
    }
    c.lay(m, &[v3(-0.075, 1.36, 0.4), v3(0.0, 1.36, 0.4), v3(0.075, 1.36, 0.4)], 0.026, 0.004, Mat::Paint, Vec3::splat(0.42));
    for x in [-0.085, 0.0, 0.085] {
        m.slab(Mat::Cloth, v3(x, 1.13, 0.178 - x.abs() * 0.18), v3(0.034, 0.055, 0.02), 0.008, Quat::from_rotation_y(x * 4.0), col * 0.9);
        m.slab(Mat::Cloth, v3(x, 1.167, 0.182 - x.abs() * 0.18), v3(0.036, 0.02, 0.021), 0.006, Quat::from_rotation_y(x * 4.0), col * 0.75);
    }
    m.bind(1);
}
/// Canvas pack with a bedroll.
pub fn backpack(m: &mut Rigged, col: Vec3) {
    let mut c = cloth(col);
    c.bone = 1;
    c.slab([0.0, 1.22, -0.23], [0.145, 0.2, 0.085], 0.05, Quat::IDENTITY);
    c.slab([0.0, 1.4, -0.23], [0.15, 0.045, 0.095], 0.035, Quat::from_rotation_x(-0.1)).k(0.008);
    c.slab([0.0, 1.13, -0.325], [0.1, 0.085, 0.035], 0.028, Quat::IDENTITY).k(0.01);
    c.mesh(m, 0.0142, Mat::Cloth, &|_, c| c);
    for x in [-0.07, 0.07] {
        c.lay(m, &curve(&[v3(x, 1.45, -0.3), v3(x, 1.36, -0.5), v3(x, 1.25, -0.5), v3(x, 1.15, -0.5)], 4), 0.02, 0.005, Mat::Leather, v3(0.12, 0.07, 0.035));
        c.lay(m, &[v3(x, 1.25, -0.5), v3(x, 1.225, -0.5)], 0.028, 0.009, Mat::Steel, STEEL);
    }
    m.pipe(Mat::Cloth, &[v3(-0.19, 0.99, -0.22), v3(0.19, 0.99, -0.22)], 0.055, 14, v3(0.16, 0.1, 0.07));
    for s in [-1.0, 1.0] {
        m.pipe(Mat::Leather, &curve(&[v3(s * 0.09, 1.38, -0.15), v3(s * 0.105, 1.485, -0.03), v3(s * 0.115, 1.43, 0.11), v3(s * 0.13, 1.25, 0.12), v3(s * 0.17, 1.1, 0.0), v3(s * 0.12, 1.06, -0.16)], 5), 0.011, 6, v3(0.1, 0.06, 0.03));
    }
    m.bind(1);
}

// --------------------------------------------------------------------------------- whole outfits

pub const OUTFITS: [&str; 8] = ["wear_0", "wear_1", "wear_2", "wear_3", "wear_4", "wear_5", "wear_6", "wear_7"];
/// What the settlers wear, without the settler.
pub fn outfit(detail: f32, n: usize) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged { detail, ..default() });
    let m1 = &mut m;
    let brown = v3(0.06, 0.04, 0.025);
    let denim = v3(0.075, 0.1, 0.16);
    match n {
        0 => {
            jumper(m1, v3(0.2, 0.185, 0.165), Some(1.0), 0.006);
            pants(m1, denim, false, 0.0);
            boots(m1, &MAN, v3(0.03, 0.05, 0.03), 0.24);
        }
        1 => {
            parka(m1, &mut open, v3(0.32, 0.06, 0.045));
            pants(m1, v3(0.06, 0.06, 0.065), true, 0.0);
            work_boots(m1, brown, false);
        }
        2 => {
            jumper(m1, v3(0.12, 0.13, 0.14), None, 0.004);
            long_coat(m1, v3(0.17, 0.13, 0.085), 0.62);
            pants(m1, v3(0.05, 0.05, 0.055), false, 0.0);
            work_boots(m1, brown * 0.7, false);
        }
        3 => {
            oilskin(m1, v3(0.55, 0.37, 0.03));
            pants(m1, v3(0.09, 0.08, 0.06), false, 0.0);
            boots(m1, &MAN, v3(0.03, 0.045, 0.03), 0.26);
        }
        4 => {
            shirt(m1, v3(0.3, 0.28, 0.24), 0.0, 0.0, false);
            leather_jacket(m1, v3(0.07, 0.045, 0.03));
            pants(m1, denim * 0.7, false, 0.0);
            sneakers(m1, v3(0.35, 0.05, 0.04));
        }
        5 => {
            shirt(m1, v3(0.32, 0.09, 0.06), CHECKS, 0.02, true);
            overalls(m1, denim * 1.1);
            work_boots(m1, brown, true);
        }
        6 => {
            jumper(m1, v3(0.1, 0.11, 0.13), None, 0.0);
            hivis(m1);
            pants(m1, v3(0.05, 0.06, 0.09), true, 0.0);
            work_boots(m1, v3(0.22, 0.13, 0.05), true);
        }
        _ => {
            fatigues(m1, v3(0.13, 0.14, 0.085), BLOTS);
            vest(m1, v3(0.05, 0.055, 0.05));
            pants(m1, v3(0.13, 0.14, 0.085), true, BLOTS);
            work_boots(m1, BLACK * 1.5, false);
        }
    }
    [m, open]
}

/// The pieces as things to find: name, and what makes it. On the ground they lie on their backs.
pub fn piece(name: &str, m: &mut Rigged, open: &mut Rigged) -> bool {
    let o = &mut *m;
    match name {
        "lopapeysa" => jumper(o, v3(0.2, 0.185, 0.165), Some(0.0), 0.0),
        "parka" => parka(o, open, v3(0.09, 0.13, 0.2)),
        "leather_jacket" => leather_jacket(o, v3(0.075, 0.045, 0.028)),
        "fatigues" => {
            fatigues(o, v3(0.13, 0.14, 0.085), BLOTS);
            pants(o, v3(0.13, 0.14, 0.085), true, BLOTS);
        }
        "rad_suit" => rad_suit(o),
        "beanie" => beanie(o, v3(0.26, 0.07, 0.04)),
        "hard_hat" => hard_hat(o, v3(0.6, 0.42, 0.04)),
        "helmet" => helmet(o, v3(0.085, 0.1, 0.065)),
        "gas_mask" => gas_mask(o),
        "tyre_armour" => tyres(o),
        "sign_armour" => sign(o, false),
        "vest" => vest(o, v3(0.035, 0.04, 0.055)),
        "sneakers" => sneakers(o, v3(0.35, 0.05, 0.04)),
        "work_boots" => work_boots(o, v3(0.11, 0.065, 0.03), true),
        "backpack" => backpack(o, v3(0.13, 0.13, 0.08)),
        _ => return false,
    }
    // Down to the floor, and round its middle.
    let (lo, hi) = m.geo.v.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), v| (l.min(v.pos.into()), h.max(v.pos.into())));
    let flat = LYING.contains(&name);
    let by = if flat { v3(0.0, (lo.y + hi.y) / 2.0, lo.z.max(hi.z - 0.4)) } else { v3((lo.x + hi.x) / 2.0, lo.y, (lo.z + hi.z) / 2.0) };
    for g in [&mut m.geo, &mut open.geo] {
        g.v.iter_mut().for_each(|v| {
            let mut p = Vec3::from(v.pos) - by;
            if flat {
                // Nobody inside: it falls flat, with the front up once it is laid down.
                p = v3(-p.x, p.y, -p.z * 0.35);
                v.nor = snorm(v3(-v.nor[0] as f32, v.nor[1] as f32, -v.nor[2] as f32 / 0.35).normalize_or(Vec3::Z));
            } else if let cut = hi.y - lo.y - (if name == "sneakers" { 0.012 } else { 0.035 }) && ["sneakers", "work_boots"].contains(&name) && p.y > cut {
                // Open at the top.
                p.y = cut;
                v.col = [20, 20, 20, v.col[3]];
            }
            v.pos = p.to_array();
        });
    }
    m.bone.iter_mut().chain(&mut open.bone).for_each(|b| *b = [0; 4]);
    true
}
pub const PIECES: [&str; 15] = ["lopapeysa", "parka", "leather_jacket", "fatigues", "rad_suit", "beanie", "hard_hat", "helmet", "gas_mask", "tyre_armour", "sign_armour", "vest", "sneakers", "work_boots", "backpack"];
