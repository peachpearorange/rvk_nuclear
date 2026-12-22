//! Skrot: a town of scrap metal in the park at Klambratún, built in a bowl round the bomb that didn't go off.
use crate::blast::Blast;
use crate::buildings::*;
use crate::city::*;
use crate::details::{self, Kit};
use crate::geo::*;
use crate::kit::*;
use crate::npc::Who;
use crate::prelude::*;

/// Outer wall.
const WALL: f32 = 30.0;
/// The bowl is this deep.
const DEEP: f32 = 4.2;
/// Upper floors and the walkway that joins them.
const UPPER: f32 = 2.75;
pub const STOREY: f32 = 2.6;

pub fn centre(city: &City) -> Vec2 {
    city.place("Klambratún") + Vec2::new(-10.0, 84.0)
}
pub fn taken(city: &City, p: Vec2) -> bool {
    p.distance(centre(city)) < WALL + 13.0
}
/// Height of the ground at the wall.
fn rim(city: &City) -> f32 {
    city.ground(centre(city)) + DEEP
}
fn dip(r: f32) -> f32 {
    let t = ((r - 7.0) / 16.0).clamp(0.0, 1.0);
    DEEP * (1.0 - t * t * (3.0 - 2.0 * t))
}

/// Shape the ground: level under the wall, a bowl inside.
pub fn dig(city: &mut City) {
    let (c, half) = (centre(city), Vec2::from(city.half));
    let base = (0..24).map(|i| city.ground(c + Vec2::from_angle(i as f32 * 0.2618) * WALL)).sum::<f32>() / 24.0;
    for j in 0..city.nz {
        for i in 0..city.nx {
            let r = (Vec2::new(i as f32, j as f32) * city.step - half).distance(c);
            if r < WALL + 14.0 {
                let h = &mut city.height[j * city.nx + i];
                let out = ((r - WALL - 3.0) / 11.0).clamp(0.0, 1.0);
                *h = {
                    let (a, t) = (base - dip(r), out * out * (3.0 - 2.0 * out));
                    a + (*h - a) * t
                };
            }
        }
    }
}

/// Where Hekla stands outside the gate, with those who are let in no further.
pub fn hekla(city: &City) -> Vec2 {
    let t = Town { city, c: centre(city), y: rim(city) };
    t.at(0.0, 0.0).xz(-2.2, WALL + 7.0)
}
/// Who lives here, and where they stand.
pub fn people(city: &City) -> Vec<(Who, Vec3)> {
    let t = Town { city, c: centre(city), y: rim(city) };
    [(Who::Kari, 3.4, WALL + 3.0), (Who::Otto, 2.0, -4.0), (Who::Ragna, -4.5, 3.5), (Who::Disa, -16.2, 19.4)]
        .map(|(w, x, z)| {
            let p = t.at(0.0, 0.0).xz(x, z);
            (w, up(p, city.ground(p) + 0.1))
        })
        .into()
}

struct Town<'a> {
    city: &'a City,
    c: Vec2,
    y: f32,
}
impl<'a> Town<'a> {
    /// Frame on the circle of radius `r`, +z pointing outwards. Angle 0 is the gate, towards the city centre.
    fn at(&self, deg: f32, r: f32) -> At<'a> {
        let yaw = deg.to_radians() - 1.75;
        At { city: self.city, p: self.c + Vec2::new(yaw.sin(), yaw.cos()) * r, yaw, level: Some(self.y) }
    }
}

pub const COLOURS: [Vec3; 9] = [
    Vec3::new(0.3, 0.16, 0.1), Vec3::new(0.32, 0.32, 0.3), Vec3::new(0.12, 0.2, 0.22), Vec3::new(0.35, 0.27, 0.14), Vec3::new(0.26, 0.12, 0.08),
    Vec3::new(0.42, 0.42, 0.4), Vec3::new(0.2, 0.22, 0.2), Vec3::new(0.38, 0.2, 0.08), Vec3::new(0.1, 0.15, 0.26),
];

/// One run of patched wall from a to b (local x, z), with a doorway and the odd window.
pub fn run(k: &mut Kit, a: Vec2, b: Vec2, h: f32, door: bool) {
    let (len, dir) = (a.distance(b), (b - a).normalize());
    let turn = (-dir.y).atan2(dir.x);
    let gap = door.then_some((len * 0.5 - 0.65, len * 0.5 + 0.65));
    let parts = match gap {
        Some((p, q)) => vec![(0.0, p), (q, len)],
        None => vec![(0.0, len)],
    };
    for (s, e) in parts {
        let n = ((e - s) / 1.2).round().max(1.0) as i32;
        let w = (e - s) / n as f32;
        for i in 0..n {
            let m = a + dir * (s + (i as f32 + 0.5) * w);
            let (m0, col) = (*k.r.pick(&[Mat::Iron, Mat::Iron, Mat::Rust, Mat::Planks]), *k.r.pick(&COLOURS));
            let window = w > 0.9 && k.r.chance(if door { 0.6 } else { 0.22 });
            let q = Quat::from_rotation_y(k.at.yaw + turn + k.r.range(-0.03, 0.03));
            let piece = |k: &mut Kit, y0: f32, y1: f32| {
                let c = k.at.g(m.x, (y0 + y1) / 2.0, m.y);
                k.out.g(m0).block(c, Vec3::new(w / 2.0 + 0.05, (y1 - y0) / 2.0, k.r.range(0.03, 0.06)), q, col);
            };
            if window {
                piece(k, 0.0, 0.95);
                piece(k, 1.75, h);
                for x in [-0.18f32, 0.18] {
                    let p = m + dir * x;
                    k.bar(Mat::Rust, [p.x, 0.95, p.y], [p.x, 1.75, p.y], 0.012, Vec3::splat(0.3));
                }
            } else {
                piece(k, 0.0, h);
            }
        }
        let y = k.at.g(0.0, 0.0, 0.0).y;
        let (p, q) = (a + dir * s, a + dir * e);
        k.out.shapes.push(Shape::Wall { a: k.at.xz(p.x, p.y), b: k.at.xz(q.x, q.y), y0: y - 0.6, y1: y + h });
    }
    if gap.is_some() {
        let m = a + dir * len * 0.5;
        let c = k.at.g(m.x, (2.05 + h) / 2.0, m.y);
        k.out.g(Mat::Planks).block(c, Vec3::new(0.7, (h - 2.05) / 2.0, 0.05), Quat::from_rotation_y(k.at.yaw + turn), Vec3::splat(0.35));
    }
}
/// Level or sloped floor over local corners, seen from both sides. `y` is the height at each corner's z.
pub fn deck(k: &mut Kit, m: Mat, x0: f32, x1: f32, z0: f32, z1: f32, y0: f32, y1: f32, col: Vec3) {
    let q = [k.at.g(x0, y1, z1), k.at.g(x1, y1, z1), k.at.g(x1, y0, z0), k.at.g(x0, y0, z0)];
    k.out.g(m).face(q[0], q[1], q[2], q[3], col);
    let d = Vec3::Y * 0.08;
    k.out.g(m).face(q[1] - d, q[0] - d, q[3] - d, q[2] - d, col * 0.6);
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        k.out.g(m).face(a - d, b - d, b, a, col * 0.7);
    }
    let n = (q[1] - q[0]).cross(q[2] - q[0]);
    let g = -n.xz() / n.y;
    k.out.shapes.push(Shape::Tile { p: q.map(|v| v.xz()).to_vec(), c: q[0].y - g.dot(q[0].xz()), g });
}
/// One room: `w` wide, `d` deep, door in +z. The frame's level is its floor.
pub fn room(k: &mut Kit, w: f32, d: f32, roof: bool, words: &str) {
    let (x, z) = (w / 2.0, d / 2.0);
    deck(k, Mat::Planks, -x, x, -z, z, 0.0, 0.0, Vec3::splat(0.42));
    run(k, Vec2::new(-x, z), Vec2::new(x, z), STOREY, true);
    run(k, Vec2::new(x, -z), Vec2::new(-x, -z), STOREY, false);
    run(k, Vec2::new(-x, -z), Vec2::new(-x, z), STOREY, false);
    run(k, Vec2::new(x, z), Vec2::new(x, -z), STOREY, false);
    for (a, b) in [(-x, -z), (x, -z), (-x, z), (x, z)] {
        k.bar(Mat::Planks, [a, -0.8, b], [a, STOREY + 0.1, b], 0.07, Vec3::splat(0.35));
    }
    if roof {
        let c = *k.r.pick(&COLOURS);
        let tilt = k.r.range(0.25, 0.6);
        deck(k, Mat::Iron, -x - 0.3, x + 0.3, -z - 0.3, z + 0.7, STOREY + tilt, STOREY, c);
        for i in 0..5 {
            let c = k.at.g((i as f32 - 2.0) * w * 0.2, STOREY + tilt * 0.5 + 0.12, k.r.range(-z, z) * 0.7);
            k.lay_tyre(c);
        }
    }
    if !words.is_empty() {
        let q = Quat::from_rotation_y(k.at.yaw);
        let long = (words.chars().count() as f32 * 0.27).min(w);
        let c = k.at.g(0.0, STOREY - 0.22, z + 0.12);
        k.out.g(Mat::Planks).block(c, Vec3::new(long / 2.0 + 0.2, 0.24, 0.03), q, Vec3::splat(0.3));
        let o = c + q * Vec3::new(-long / 2.0, 0.15, 0.04);
        write(k.out.g(Mat::Glow), &mut k.r, words, o, q * Vec3::X, Vec3::Y, 0.3, w, Vec3::new(1.0, 0.45, 0.12));
    }
}

pub fn build(city: &City, _blast: &Blast, out: &mut Built) {
    let t = Town { city, c: centre(city), y: rim(city) };
    let mut k = Kit { at: t.at(0.0, 0.0), r: Rng::new(1974), out, id: (1 << 40) + 2000, who: None };
    let k = &mut k;
    use PropKind::*;
    const NONE: Vec2 = Vec2::ZERO;

    // ---- the wall: whatever stands up, riveted to whatever stands next to it
    let n = 92;
    for i in 0..n {
        let deg = i as f32 * 360.0 / n as f32;
        let off = (deg + 180.0) % 360.0 - 180.0;
        if off.abs() < 6.5 {
            continue;
        }
        k.at = t.at(deg, WALL);
        let high = 4.6 + 2.2 * noise(Vec2::new(i as f32 * 0.35, 3.0), 5) + k.r.range(0.0, 0.7);
        let mut y = -0.6;
        while y < high {
            let h = k.r.range(1.5, 3.0);
            let (m, col) = (*k.r.pick(&[Mat::Iron, Mat::Rust, Mat::Iron, Mat::Rust, Mat::Planks]), *k.r.pick(&COLOURS));
            let c = k.at.g(k.r.range(-0.2, 0.2), y + h / 2.0, k.r.range(-0.12, 0.12));
            let q = Quat::from_rotation_y(k.at.yaw + k.r.range(-0.08, 0.08)) * Quat::from_rotation_z(k.r.range(-0.05, 0.05));
            k.out.g(m).block(c, Vec3::new(k.r.range(1.05, 1.35), h / 2.0 + 0.1, 0.04), q, col * k.r.range(0.8, 1.15));
            y += h * 0.92;
        }
        let tip = high + k.r.range(0.0, 0.9);
        k.bar(Mat::Rust, [1.0, -0.5, -0.25], [1.0, tip, -0.2], 0.05, Vec3::splat(0.3));
        if i % 3 == 0 {
            k.bar(Mat::Planks, [0.0, 0.0, -2.2], [0.0, high * 0.75, -0.15], 0.08, Vec3::splat(0.38));
        }
        if i % 2 == 0 {
            for s in [-0.7, 0.0, 0.7] {
                k.bar(Mat::Rust, [s, high - 0.6, 0.1], [s * 1.3, high + 0.5, 0.9], 0.025, Vec3::splat(0.35));
            }
        }
        let (a, b) = (k.at.xz(-1.1, 0.0), k.at.xz(1.1, 0.0));
        k.out.shapes.push(Shape::Wall { a, b, y0: t.y - 3.0, y1: t.y + high });
        if i % 11 == 5 {
            // old containers shore it up from outside
            container(At { p: t.at(deg, WALL + 1.7).p, yaw: k.at.yaw + 1.57, level: None, city }, k.out, &mut k.r, 0.0, false);
        }
    }

    // ---- the gate, under the tail of an airliner
    for s in [-1.0f32, 1.0] {
        k.at = t.at(0.0, WALL);
        let c = *k.r.pick(&COLOURS);
        k.solid(Mat::Rust, [s * 4.4, 3.8, 0.0], [1.0, 4.6, 1.0], 0.0, c);
        k.solid(Mat::Iron, [s * 4.4, 8.6, 0.0], [1.4, 0.5, 1.4], 0.0, Vec3::new(0.3, 0.17, 0.1));
        let l = k.at.g(s * 3.2, 4.6, 1.3);
        k.out.g(Mat::Glow).block(l, Vec3::splat(0.1), Quat::IDENTITY, Vec3::new(1.0, 0.75, 0.4));
        k.out.lights.push((l + Vec3::Y * 0.1, srgb(1.0, 0.75, 0.45), 60_000.0));
        // doors, standing open
        k.solid(Mat::Iron, [s * 3.5, 2.2, 1.9], [0.06, 2.5, 1.7], s * 0.35, Vec3::new(0.34, 0.3, 0.24));
    }
    for y in [5.0, 7.4] {
        k.bar(Mat::Rust, [-3.6, y, 0.0], [3.6, y, 0.0], 0.14, Vec3::splat(0.3));
    }
    let q = Quat::from_rotation_y(k.at.yaw);
    let c = k.at.g(0.0, 6.2, 0.0);
    k.out.g(Mat::Iron).block(c, Vec3::new(3.4, 1.05, 0.06), q, Vec3::new(0.4, 0.38, 0.34));
    for s in [1.0, -1.0] {
        let u = q * Vec3::X * s;
        let o = c - u * 3.0 + Vec3::Y * 0.75 + q * Vec3::Z * s * 0.09;
        write(k.out.g(Mat::Glow), &mut k.r, "SKROT", o, u, Vec3::Y, 1.5, 7.0, Vec3::new(1.0, 0.4, 0.1));
    }
    let x = Xf { o: k.at.g(0.0, 7.4, 0.0), q: q * Quat::from_rotation_y(1.5708) };
    let fin = [Vec2::new(-2.6, 0.0), Vec2::new(2.2, 0.0), Vec2::new(-1.2, 6.2), Vec2::new(-3.0, 6.2)];
    x.prism(k.out.g(Mat::Rust), &fin, 0.14, Vec3::new(0.1, 0.17, 0.36));
    k.at.level = None;
    k.sandbags(3.6, 4.6, 5, 4, 0.0);

    // ---- the ring: a room on the ground facing the wall, and one above facing the bowl
    let homes = [
        (40.0, 7.0, "KAFFI", "HERBERGI"), (80.0, 6.4, "VERKSTÆÐI", "HEIMA"), (120.0, 7.4, "", "RÚM 2 DÓSIR"), (160.0, 6.0, "MÁLMUR", ""),
        (200.0, 6.6, "", "EKKI ÖSKRA"), (240.0, 7.2, "SKÓLI", ""), (280.0, 6.2, "", "ELDHÚS"), (320.0, 7.0, "VAKT", "RAGNA"),
    ];
    for (i, (deg, w, low, high)) in homes.into_iter().enumerate() {
        let d = 5.0;
        k.at = t.at(deg, 20.7);
        // foundations, down the slope
        k.solid(Mat::Concrete, [0.0, -0.95, 0.0], [w / 2.0, 1.0, d / 2.0], 0.0, Vec3::splat(0.36));
        k.at.level = Some(t.y + 0.1);
        room(k, w, d, false, low);
        furnish(k, i, w);
        let inward = At { p: k.at.p, yaw: k.at.yaw + std::f32::consts::PI, level: Some(t.y + UPPER), city };
        k.at = inward;
        room(k, w * 0.94, d - 0.1, true, high);
        furnish(k, i + 20, w * 0.94);
        let l = k.at.g(0.0, 1.7, 0.4);
        k.out.lights.push((l, srgb(1.0, 0.65, 0.3), 22_000.0));
    }
    // ---- the walkway
    let steps = 48;
    for i in 0..steps {
        let deg = (i as f32 + 0.5) * 360.0 / steps as f32;
        k.at = t.at(deg, 16.95);
        k.at.level = Some(t.y + UPPER - 0.02);
        let c = Vec3::splat(k.r.range(0.32, 0.46));
        deck(k, Mat::Planks, -1.2, 1.2, -1.35, 1.32, 0.0, 0.0, c);
        k.bar(Mat::Rust, [-1.08, 0.95, -1.3], [1.08, 0.95, -1.3], 0.025, Vec3::splat(0.32));
        if i % 2 == 0 {
            k.bar(Mat::Rust, [0.0, -0.1, -1.3], [0.0, 0.95, -1.3], 0.025, Vec3::splat(0.32));
            for z in [-1.2, 1.1] {
                let foot = city.ground(k.at.xz(0.0, z)) - k.at.level.unwrap() - 0.2;
                k.bar(Mat::Planks, [0.0, foot, z], [0.0, -0.05, z], 0.09, Vec3::splat(0.34));
            }
        }
        let (a, b, y) = (k.at.xz(-1.12, -1.3), k.at.xz(1.12, -1.3), t.y + UPPER);
        k.out.shapes.push(Shape::Wall { a, b, y0: y - 0.1, y1: y + 0.95 });
    }
    // ramps up to it from the lane behind the houses
    for deg in [20.0, 180.0, 340.0] {
        k.at = t.at(deg, 0.0);
        k.at.level = Some(t.y);
        deck(k, Mat::Planks, -0.95, 0.95, 18.1, 28.4, UPPER - 0.02, -0.05, Vec3::splat(0.4));
        for i in 0..10 {
            let f = (i as f32 + 0.5) / 10.0;
            k.bar(Mat::Planks, [-0.9, UPPER * (1.0 - f) + 0.02, 18.1 + 10.3 * f], [0.9, UPPER * (1.0 - f) + 0.02, 18.1 + 10.3 * f], 0.03, Vec3::splat(0.3));
        }
        for s in [-0.9, 0.9] {
            k.bar(Mat::Rust, [s, UPPER + 0.95, 18.2], [s, 1.2, 27.0], 0.025, Vec3::splat(0.3));
            for f in [0.05, 0.45, 0.85] {
                let (z, y) = (18.1 + 10.3 * f, UPPER * (1.0 - f));
                let foot = city.ground(k.at.xz(s, z)) - t.y - 0.2;
                k.bar(Mat::Planks, [s, foot, z], [s, y + 0.98, z], 0.05, Vec3::splat(0.34));
            }
        }
    }

    // ---- down in the bowl
    for (i, (deg, words)) in [(62.0, "BIÐJIÐ HÉR"), (128.0, "SÚPA"), (232.0, ""), (298.0, "BAÐ 1 DÓS")].into_iter().enumerate() {
        k.at = t.at(deg, 10.4);
        k.at.yaw += std::f32::consts::PI;
        k.at.level = Some(t.y - DEEP + 1.0);
        k.solid(Mat::Concrete, [0.0, -0.8, 0.0], [2.1, 0.78, 1.7], 0.0, Vec3::splat(0.34));
        room(k, 4.2, 3.4, true, words);
        deck(k, Mat::Planks, -0.8, 0.8, 1.7, 4.4, 0.0, -1.02, Vec3::splat(0.4));
        furnish(k, i + 40, 4.2);
    }
    k.at = t.at(0.0, 0.0);
    k.at.level = None;
    bomb(k);
    // ---- lamps strung across the hole
    for (a, b) in [(30.0f32, 205.0f32), (100.0, 285.0), (150.0, 330.0)] {
        let end = |d: f32| up(t.at(d, 15.6).p, t.y + UPPER + 2.0);
        let (p, q) = (end(a), end(b));
        for e in [p, q] {
            k.out.g(Mat::Rust).bar(e - Vec3::Y * 2.0, e, 0.04, Vec3::splat(0.3));
        }
        let hang = |f: f32| p.lerp(q, f) - Vec3::Y * 2.2 * 4.0 * f * (1.0 - f);
        for i in 0..16 {
            let (f, g) = (i as f32 / 16.0, (i + 1) as f32 / 16.0);
            k.out.g(Mat::Rust).bar(hang(f), hang(g), 0.012, Vec3::splat(0.1));
            if i > 0 {
                k.out.g(Mat::Glow).block(hang(f) - Vec3::Y * 0.1, Vec3::splat(0.055), Quat::IDENTITY, Vec3::new(1.0, 0.72, 0.35));
            }
        }
        k.out.lights.push((hang(0.5), srgb(1.0, 0.75, 0.45), 60_000.0));
    }
    // ---- life in the lane and on the slope
    k.at = t.at(0.0, 0.0);
    for (deg, r, m, half, h) in [
        (52.0f32, 26.5f32, "plastic_chair", NONE, 0.0), (47.0, 26.0, "table", Vec2::new(0.6, 0.4), 0.7), (33.0, 26.4, "plastic_chair", NONE, 0.0), (75.0, 26.8, "generator", Vec2::new(0.5, 0.35), 0.8),
        (98.0, 27.0, "barrel", Vec2::splat(0.3), 0.9), (101.0, 27.2, "barrel", Vec2::splat(0.3), 0.9), (140.0, 26.6, "hand_truck", NONE, 0.0), (165.0, 27.4, "covered_car", Vec2::new(0.9, 2.2), 1.4),
        (222.0, 26.8, "planter", Vec2::new(0.5, 0.3), 0.4), (227.0, 26.9, "planter", Vec2::new(0.5, 0.3), 0.4), (262.0, 26.6, "bin", Vec2::splat(0.3), 0.9), (300.0, 27.0, "tool_chest", Vec2::new(0.4, 0.25), 0.9),
        (335.0, 24.0, "lantern", NONE, 0.0), (12.0, 12.0, "lantern", NONE, 0.0), (350.0, 9.0, "horse_head", NONE, 0.0),
    ] {
        let p = Vec2::new(deg.to_radians().sin(), deg.to_radians().cos()) * r;
        let lift = if m == "lantern" { 0.17 } else { 0.0 };
        k.lift(m, p.x, lift, p.y, deg.to_radians() + 0.4, Scenery, half, h, 1.0);
    }
    details::scenery(k, 7.0);
}

/// The one that didn't go off: nose down in a puddle, tail in the air.
fn bomb(k: &mut Kit) {
    let g = k.at.g(0.0, 0.0, 0.0);
    let ring: Vec<Vec2> = (0..18).map(|i| i as f32 * 0.349).map(|a| g.xz() + Vec2::from_angle(a) * (3.2 + 0.35 * (a * 3.0).sin())).collect();
    k.out.g(Mat::Water).poly(&ring, |_| g.y + 0.05, true, Vec3::new(0.05, 0.075, 0.04));
    let x = Xf { o: g + Vec3::Y * 1.05, q: Quat::from_rotation_y(k.at.yaw + 0.7) * Quat::from_rotation_x(0.42) };
    shell(k, x, "NR 2");
    k.out.shapes.push(Shape::Box { at: g.xz(), half: Vec2::new(0.75, 1.6), rot: yaw_rot(k.at.yaw + 0.7), y0: g.y - 1.0, y1: g.y + 2.2 });
    for i in 0..26 {
        let a = i as f32 * 0.52 + 0.2;
        let r = 3.9 + (i % 3) as f32 * 0.3;
        k.candle(a.sin() * r, a.cos() * r);
    }
    for (x, z, t) in [(-4.4, -2.4, 1.0), (4.8, 0.4, -1.4)] {
        k.prop("plastic_chair", x, z, t, PropKind::Scenery, Vec2::ZERO, 0.0);
    }
    k.bar(Mat::Planks, [2.6, 0.0, 4.2], [2.6, 1.5, 4.2], 0.05, Vec3::splat(0.4));
    k.scrap(2.6, 4.3, 2.7, 1.5, 0.0, Some("EKKI SPARKA"));
}
/// One of them, with its nose along z.
pub fn shell(k: &mut Kit, x: Xf, name: &str) {
    // profile along the axis: (z, radius, colour)
    let green = Vec3::new(0.13, 0.15, 0.1);
    let yellow = Vec3::new(0.42, 0.3, 0.05);
    let prof = [(-2.3, 0.35, green), (-1.5, 0.6, green), (-0.5, 0.78, green), (0.55, 0.8, yellow), (0.75, 0.8, green), (1.5, 0.66, green), (2.0, 0.4, green), (2.25, 0.02, green)];
    const N: usize = 22;
    for w in prof.windows(2) {
        let (z0, r0, c) = w[0];
        let (z1, r1, _) = w[1];
        for i in 0..N {
            let a = |i: usize| i as f32 / N as f32 * 6.2832;
            let p = |i: usize, z: f32, r: f32| x.at(a(i).cos() * r, a(i).sin() * r, z);
            let geo = k.out.g(Mat::Metal);
            let n = |i: usize| x.q * Vec3::new(a(i).cos(), a(i).sin(), (r0 - r1) / (z1 - z0)).normalize();
            let t = x.q * Vec3::Z;
            let v = [geo.vert(p(i, z0, r0), n(i), t, Vec2::ZERO, c), geo.vert(p(i + 1, z0, r0), n(i + 1), t, Vec2::ZERO, c), geo.vert(p(i + 1, z1, r1), n(i + 1), t, Vec2::ZERO, c), geo.vert(p(i, z1, r1), n(i), t, Vec2::ZERO, c)];
            geo.idx.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
        }
    }
    for i in 0..4 {
        let y = Xf { q: x.q * Quat::from_rotation_z(i as f32 * 1.5708 + 0.785), ..x };
        y.block(k.out.g(Mat::Metal), [0.62, 0.0, -2.15], [0.42, 0.025, 0.55], green * 0.8);
        y.block(k.out.g(Mat::Metal), [0.0, 0.98, -2.45], [0.75, 0.025, 0.24], green * 0.7);
    }
    let q = x.q;
    write(k.out.g(Mat::Paint), &mut k.r, name, x.at(0.82, 0.12, 0.45), -(q * Vec3::Z), q * Vec3::Y, 0.36, 3.0, Vec3::splat(0.5));
    // And on a fin, where it shows when the rest is under water.
    let fin = Xf { q: x.q * Quat::from_rotation_z(0.785), ..x };
    write(k.out.g(Mat::Paint), &mut k.r, name, fin.at(0.75, 0.03, -1.72), -(fin.q * Vec3::Z), -(fin.q * Vec3::X), 0.24, 2.0, Vec3::splat(0.5));
}

/// What is in a room depends on whose it is.
pub fn furnish(k: &mut Kit, i: usize, w: f32) {
    use PropKind::*;
    let x = w / 2.0;
    let none = Vec2::ZERO;
    match i {
        0 => {
            // the café
            k.solid(Mat::Planks, [0.6, 0.5, -0.9], [1.7, 0.52, 0.28], 0.0, Vec3::splat(0.4));
            k.prop("shelf", 0.4, -2.1, 0.0, Container, Vec2::new(0.5, 0.2), 1.6);
            k.prop("barrel_stove", -x + 0.7, -1.8, 0.0, Scenery, Vec2::splat(0.3), 0.86);
            k.lift("brass_pot", 1.6, 1.02, -0.9, 0.3, Scenery, none, 0.0, 1.0);
            k.lift("thermos", 0.2, 1.02, -0.9, 0.0, Scenery, none, 0.0, 1.0);
            for (a, b) in [(-1.9, 0.9), (1.8, 1.2)] {
                k.prop("chair", a, b, 2.0, Scenery, none, 0.0);
            }
        }
        1 => {
            k.prop("workbench", 0.0, -2.0, 0.0, Bench, Vec2::new(0.9, 0.35), 0.9);
            k.prop("tool_chest", x - 0.6, -1.0, -1.57, Container, Vec2::new(0.4, 0.25), 0.9);
            k.prop("tyre", -x + 0.6, 0.6, 0.0, Scenery, none, 0.0);
        }
        3 => {
            for a in 0..3 {
                k.prop("crate", a as f32 * 1.2 - 1.6, -2.0, 0.1, if a == 1 { Container } else { Scenery }, Vec2::new(0.41, 0.21), 0.34);
            }
            k.junk(6, 1.8);
        }
        5 => {
            for a in 0..4 {
                k.prop("plastic_chair", (a % 2) as f32 * 1.6 - 0.8, (a / 2) as f32 * 1.1 - 0.9, 3.14, Scenery, none, 0.0);
            }
            k.prop("bookshelf", x - 0.4, -1.0, -1.57, Container, Vec2::new(0.5, 0.2), 1.8);
            k.note(-0.6, 0.0, -1.8);
        }
        7 | 27 => {
            k.prop("desk", 0.0, -1.5, 0.0, Scenery, Vec2::new(0.7, 0.35), 0.75);
            k.prop("military_crate", x - 0.6, -1.8, 0.0, Container, Vec2::new(0.35, 0.25), 0.4);
            k.note(-1.4, 0.0, -1.6);
        }
        40 => {
            for a in 0..14 {
                k.candle((a % 7) as f32 * 0.45 - 1.4, -1.4 + (a / 7) as f32 * 0.3);
            }
        }
        _ => {
            k.prop("bed", -x + 1.1, -1.0, 0.0, PropKind::Bed, Vec2::new(0.95, 0.4), 0.5);
            if i % 2 == 0 {
                k.prop("cabinet", x - 0.5, -0.9, -1.57, Container, Vec2::new(0.4, 0.25), 1.0);
            } else {
                k.prop("armchair", x - 0.8, -0.8, -0.8, Scenery, Vec2::splat(0.4), 0.8);
            }
            k.lift("lantern", 0.3, 0.17, -1.4, 0.0, Scenery, none, 0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn town_fits_the_park() {
        let (city, ..) = crate::world::make();
        for i in 0..200 {
            let p = centre(&city) + Vec2::from_angle(i as f32 * 2.4) * (i as f32 / 200.0).sqrt() * (WALL + 12.0);
            assert!(city.building_at(p).is_none() && city.water(p).is_none(), "{p}");
        }
        assert!((city.ground(centre(&city)) + DEEP - city.ground(centre(&city) + Vec2::X * WALL)).abs() < 0.3);
    }
}
