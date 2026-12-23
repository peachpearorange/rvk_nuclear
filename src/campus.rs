//! The half-round lawn in front of the main building of the university: sunk below the street that curves round
//! it behind a stone wall with a walk along its top, with two paths and Sæmundur on the seal. Laid out as mapped.
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::gfx::Rigged;
use crate::prelude::*;
use crate::sculpt::Clay;

const STONE: Vec3 = Vec3::new(0.25, 0.24, 0.225);
/// How far the walk on top of the wall goes back.
const WALK: f32 = 5.0;
/// The foot of the wall from south to north, with the lawn on the right.
const WALL: [[f32; 2]; 20] = [
    [-790.3, -429.2], [-794.4, -420.5], [-797.7, -411.4], [-799.7, -400.9], [-799.8, -390.7], [-797.8, -380.0], [-794.4, -369.1], [-789.8, -359.4], [-781.1, -342.4], [-777.0, -334.6],
    [-771.7, -327.0], [-767.2, -321.8], [-758.3, -313.9], [-748.5, -308.0], [-737.1, -303.6], [-724.3, -301.5], [-710.3, -301.1], [-701.8, -301.9], [-686.3, -304.8], [-670.9, -310.0],
];
/// The straight side, along Sæmundargata.
const STREET: [[f32; 2]; 4] = [[-664.0, -312.0], [-747.0, -474.0], [-762.0, -464.0], [-778.0, -451.0]];
/// Both paths, from the steps to the circle and from there to the street.
const PATHS: [[[f32; 2]; 2]; 4] = [[[-779.5, -347.7], [-737.0, -369.2]], [[-784.9, -358.3], [-737.8, -382.1]], [[-717.6, -379.3], [-700.0, -388.3]], [[-722.6, -389.6], [-705.6, -399.1]]];
const STATUE: [f32; 2] = [-727.7, -380.7];

/// A spot on the wall, and the heights of the lawn and the walk there.
pub type Bank = (Vec2, f32, f32);

/// Away from the lawn, from a to b along the wall.
fn back(a: Vec2, b: Vec2) -> Vec2 {
    (b - a).normalize().perp() * -1.0
}
/// Make the slope that the survey has here into a step, for the wall to stand in.
pub fn level(city: &mut City) {
    let w: Vec<Vec2> = WALL.iter().map(|p| v(p)).collect();
    city.bank = (0..w.len()).map(|i| {
        let n = back(w[i.max(1) - 1], w[(i + 1).min(w.len() - 1)]);
        (w[i], city.ground(w[i] - n * 9.0), city.ground(w[i] + n * 4.0))
    }).collect();
    let half = Vec2::from(city.half);
    for k in 0..city.height.len() {
        let p = Vec2::new((k % city.nx) as f32, (k / city.nx) as f32) * city.step - half;
        for i in 1..w.len() {
            let ((a, l0, h0), (b, l1, h1)) = (city.bank[i - 1], city.bank[i]);
            let t = (p - a).dot(b - a) / a.distance_squared(b);
            let d = (p - a).dot(back(a, b));
            if (-0.05..1.05).contains(&t) && (-9.0..8.0).contains(&d) {
                let h = &mut city.height[k];
                *h = if d < WALK / 2.0 { h.min(l0 + (l1 - l0) * t) } else { h.max(h0 + (h1 - h0) * t) };
                break;
            }
        }
    }
}
/// The lawn and the walk round it, where nothing else may stand.
pub fn taken(city: &City, p: Vec2) -> bool {
    if p.distance(v(&STATUE)) > 110.0 {
        return false;
    }
    let w: Vec<Vec2> = city.bank.iter().map(|b| b.0).collect();
    let rim = (0..w.len()).map(|i| w[i] + back(w[i.max(1) - 1], w[(i + 1).min(w.len() - 1)]) * WALK);
    inside(&rim.chain(STREET.iter().map(|p| v(p))).collect::<Vec<_>>(), p)
}

pub fn build(city: &City, out: &mut Built) {
    for (i, s) in city.bank.windows(2).enumerate() {
        let ((a, l0, h0), (b, l1, h1)) = (s[0], s[1]);
        let n = (a.distance(b) / 2.5).ceil();
        let (dir, len) = ((b - a).normalize(), a.distance(b) / n);
        for k in 0..n as usize {
            let t = (k as f32 + 0.5) / n;
            let (lo, hi) = (l0 + (l1 - l0) * t - 1.0, h0 + (h1 - h0) * t + 0.06);
            let shade = 0.93 + 0.14 * noise(Vec2::new(i as f32, k as f32) * 1.7, 8);
            out.solid(Mat::Concrete, up(a.lerp(b, t) + back(a, b) * WALK / 2.0, (lo + hi) / 2.0), Vec3::new(len / 2.0 + 0.2, (hi - lo) / 2.0, WALK / 2.0), -dir.to_angle(), STONE * shade);
        }
    }
    // Steps up to the walk, at the head of each path.
    let (a, b) = (city.bank[7], city.bank[8]);
    for [from, to] in &PATHS[..2] {
        let (p, dir) = (v(from), (v(to) - v(from)).normalize());
        let t = (p - a.0).dot(b.0 - a.0) / a.0.distance_squared(b.0);
        let foot = a.0.lerp(b.0, t);
        let (lo, hi) = (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t + 0.06);
        let n = ((hi - lo) / 0.17).ceil();
        for k in 0..n as usize {
            let top = hi - (hi - lo) / n * (k as f32 + 1.0);
            let q = foot + dir * 0.34 * (k as f32 + 0.5);
            out.solid(Mat::Concrete, up(q, (top + lo - 0.5) / 2.0), Vec3::new(0.17, (top - lo + 0.5) / 2.0, 1.5), -dir.to_angle(), STONE * 1.15);
        }
    }
    let mut strip = |line: &[Vec2]| {
        for s in line.windows(2) {
            let side = (s[1] - s[0]).normalize().perp() * 1.3;
            let q = [s[0] - side, s[1] - side, s[1] + side, s[0] + side].map(|p| up(p, city.ground(p) + 0.05));
            out.g(Mat::Rubble).face(q[3], q[2], q[1], q[0], Vec3::splat(0.33));
        }
    };
    for [a, b] in &PATHS {
        let (a, b) = (v(a), v(b));
        let n = (a.distance(b) / 1.5) as usize;
        strip(&(0..=n).map(|k| a.lerp(b, k as f32 / n as f32)).collect::<Vec<_>>());
    }
    let mid = v(&STATUE);
    strip(&(0..=40).map(|k| mid + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 40.0) * 10.2).collect::<Vec<_>>());
    statue(mid, city.ground(mid), out);
    front(city, out);
}

/// Sæmundur the Learned rides the Devil in the shape of a seal, and brings the psalter down on its head.
fn statue(p: Vec2, y: f32, out: &mut Built) {
    let dir = (v(&PATHS[2][1]) - v(&PATHS[2][0])).normalize();
    out.solid(Mat::Concrete, up(p, y + 0.2), Vec3::new(1.7, 0.5, 0.9), -dir.to_angle(), STONE * 0.8);
    // Modelled heading for +x.
    let mut c = Clay::new(Vec3::new(0.05, 0.06, 0.05));
    c.k = 0.12;
    c.cap([-1.5, 0.35, 0.0], [-0.5, 0.42, 0.0], 0.14, 0.4);
    c.cap([-0.5, 0.42, 0.0], [0.6, 0.6, 0.0], 0.4, 0.42);
    c.cap([0.6, 0.6, 0.0], [1.15, 1.2, 0.0], 0.38, 0.24);
    c.cap([1.15, 1.25, 0.0], [1.42, 1.32, 0.0], 0.23, 0.13);
    for s in [-1.0, 1.0] {
        c.cap([-1.45, 0.35, 0.0], [-1.95, 0.5, 0.28 * s], 0.1, 0.07);
        c.cap([0.6, 0.35, 0.3 * s], [0.45, 0.06, 0.8 * s], 0.14, 0.07);
        // his legs, astride
        c.cap([-0.1, 1.05, 0.15 * s], [0.35, 0.85, 0.48 * s], 0.16, 0.13);
        c.cap([0.35, 0.85, 0.48 * s], [0.1, 0.35, 0.52 * s], 0.13, 0.09);
    }
    c.cap([-0.1, 1.05, 0.0], [0.1, 1.7, 0.0], 0.24, 0.26);
    c.ball([0.24, 2.12, 0.0], [0.15, 0.19, 0.14]);
    c.cap([0.1, 1.8, 0.24], [0.7, 1.35, 0.15], 0.1, 0.07);
    c.cap([0.1, 1.8, -0.24], [0.25, 2.2, -0.5], 0.1, 0.08);
    c.cap([0.25, 2.2, -0.5], [0.55, 2.5, -0.3], 0.08, 0.06);
    c.k = 0.02;
    c.slab([0.68, 2.6, -0.22], [0.2, 0.05, 0.15], 0.01, Quat::from_rotation_z(0.5));
    let mut m = Rigged::default();
    c.mesh(&mut m, 0.05, Mat::Steel, &|_, c| c);
    let q = Quat::from_rotation_y(-dir.to_angle());
    let g = out.g(Mat::Steel);
    let k = g.v.len() as u32;
    for v in &m.geo.v {
        g.vert(up(p, y + 0.65) + q * Vec3::from(v.pos), q * Vec3::new(v.nor[0] as f32, v.nor[1] as f32, v.nor[2] as f32) / 127.0, q * Vec3::X, v.uv.into(), Vec3::new(0.05, 0.06, 0.05));
    }
    g.idx.extend(m.geo.idx.iter().map(|i| i + k));
    out.shapes.push(Shape::Box { at: p, half: Vec2::new(1.5, 0.45), rot: yaw_rot(-dir.to_angle()), y0: y, y1: y + 2.6 });
}

/// The middle of the main building: tall ribs over the door, up to a stepped crown.
fn front(city: &City, out: &mut Built) {
    let b = &city.buildings[city.named("Aðalbygging")];
    let (a, c) = (v(&[-813.61, -345.15]), v(&[-807.74, -333.49]));
    let (dir, n) = ((c - a).normalize(), -back(a, c));
    let (yaw, roof, grey) = (-dir.to_angle(), b.base + b.levels as f32 * STOREY, Vec3::new(0.62, 0.6, 0.55));
    let high = roof + 2.6;
    for i in 0..9 {
        let q = a.lerp(c, (i as f32 + 0.5) / 9.0) + n * 0.25;
        let lo = b.base + STOREY + 0.2;
        out.solid(Mat::Concrete, up(q, (lo + high) / 2.0), Vec3::new(0.22, (high - lo) / 2.0, 0.35), yaw, grey);
    }
    for (w, deep, lo, hi) in [(6.5, 4.0, roof, roof + 2.4), (4.4, 2.8, roof + 2.4, roof + 4.2)] {
        out.solid(Mat::Concrete, up(a.lerp(c, 0.5) - n * 4.2, (lo + hi) / 2.0), Vec3::new(w, (hi - lo) / 2.0, deep), yaw, grey);
    }
}
