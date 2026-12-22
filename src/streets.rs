//! What stands along the streets of any city: signs, traffic lights, crossings, wires, billboards, shop fronts.
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::kit::*;
use crate::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum Sign {
    Yield,
    NoEntry,
    Crossing,
    Thirty,
    Lights,
}
#[derive(Clone, Copy)]
pub enum Thing {
    /// Seen by someone looking along -`d`.
    Sign { p: Vec2, d: Vec2, what: Sign, lean: Vec2 },
    /// Painted across a road of this width that runs along `d`.
    Zebra { p: Vec2, d: Vec2, w: f32 },
    Dash { p: Vec2, d: Vec2 },
    Wire { a: Vec3, b: Vec3, cut: bool },
    Billboard { p: Vec2, d: Vec2 },
}
impl Thing {
    pub fn place(&self) -> Vec2 {
        match self {
            Thing::Sign { p, .. } | Thing::Zebra { p, .. } | Thing::Dash { p, .. } | Thing::Billboard { p, .. } => *p,
            Thing::Wire { a, .. } => a.xz(),
        }
    }
}

/// Where three or more streets meet: the middle, and which way each one leaves with its width.
pub fn junctions(city: &City) -> Vec<(Vec2, Vec<(Vec2, f32)>)> {
    let mut at: HashMap<IVec2, (Vec2, Vec<(Vec2, f32)>)> = HashMap::new();
    for road in city.roads.iter().filter(|r| r.w > 5.0) {
        let p: Vec<Vec2> = road.pts.iter().map(v).collect();
        for i in 0..p.len() {
            let e = at.entry((p[i] * 2.0).round().as_ivec2()).or_insert((p[i], vec![]));
            for j in [i.wrapping_sub(1), i + 1] {
                if let Some(q) = p.get(j) {
                    e.1.push(((*q - p[i]).normalize_or(Vec2::X), road.w));
                }
            }
        }
    }
    let mut all: Vec<_> = at.into_values().filter(|j| j.1.len() > 2).collect();
    all.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
    all
}

/// Signs, lights and crossings of every junction.
pub fn plan(all: &[(Vec2, Vec<(Vec2, f32)>)], r: &mut Rng, lean: impl Fn(Vec2) -> Vec2) -> Vec<Thing> {
    let mut out: Vec<Thing> = vec![];
    for (c, arms) in all {
        let wide = arms.iter().map(|a| a.1).fold(0.0, f32::max);
        let lights = wide > 8.5 && arms.iter().filter(|a| a.1 > 7.5).count() > 2;
        for &(d, w) in arms {
            let stop = *c + d * (wide / 2.0 + 2.5);
            // On the right of someone driving up to it.
            let kerb = |back: f32| stop + d * back + (-d).perp() * (w / 2.0 + 0.6);
            let mut sign = |p: Vec2, what: Sign| out.push(Thing::Sign { p, d, what, lean: lean(p) * r.range(0.3, 1.6) });
            if lights {
                sign(kerb(0.0), Sign::Lights);
            } else if w < wide || (d.x > 0.3 && arms.len() > 3) {
                sign(kerb(0.0), Sign::Yield);
            } else if d.y > 0.6 {
                sign(kerb(0.0), if d.x > 0.0 { Sign::NoEntry } else { Sign::Thirty });
            }
            if r.chance(if lights { 0.9 } else { 0.4 }) {
                out.push(Thing::Zebra { p: stop + d * 1.5, d, w });
                if !lights {
                    let p = kerb(3.4);
                    out.push(Thing::Sign { p, d, what: Sign::Crossing, lean: lean(p) * r.range(0.3, 1.6) });
                }
            }
        }
    }
    // Junctions close together share what stands between them.
    let mut kept: Vec<Thing> = vec![];
    for t in out {
        let gap = if matches!(t, Thing::Zebra { .. }) { 9.0 } else { 2.5 };
        if !kept.iter().any(|k| std::mem::discriminant(k) == std::mem::discriminant(&t) && k.place().distance(t.place()) < gap) {
            kept.push(t);
        }
    }
    kept
}

const RED: Vec3 = Vec3::new(0.42, 0.035, 0.03);
const YELLOW: Vec3 = Vec3::new(0.62, 0.42, 0.06);
const WHITE: Vec3 = Vec3::new(0.55, 0.54, 0.5);
const BLUE: Vec3 = Vec3::new(0.03, 0.12, 0.34);

pub fn build(t: &Thing, city: &City, out: &mut Built) {
    let p = t.place();
    let mut r = Rng::new((p.x.to_bits() as u64) << 20 ^ p.y.to_bits() as u64);
    match *t {
        Thing::Sign { p, d, what, lean } => {
            let y = city.ground(p);
            let (tall, thick) = if what == Sign::Lights { (3.3, 0.06) } else { (2.7, 0.03) };
            let foot = up(p, y - 0.3);
            // The blast bent the thin posts.
            let v = up(lean.clamp_length_max(1.6), 1.0).normalize();
            let top = up(p, y) + v * tall;
            out.g(Mat::Rust).bar(foot, top, thick, Vec3::splat(0.55));
            let turn = Quat::from_rotation_arc(Vec3::Y, v) * Quat::from_rotation_y(r.range(-0.3, 0.3));
            let (n, u) = (turn * up(d, 0.0), turn * up((-d).perp(), 0.0));
            if what == Sign::Lights {
                let q = Quat::from_mat3(&Mat3::from_cols(u, v, n));
                out.g(Mat::Metal).block(top - v * 0.45 + n * 0.14, Vec3::new(0.16, 0.48, 0.09), q, Vec3::splat(0.05));
            }
            // The lenses are on the front of the box.
            let mut layer = if what == Sign::Lights { 0.18 } else { 0.0 };
            let mut shape = |c: Vec2, pts: &[Vec2], col: Vec3| {
                layer += 0.006;
                let q: Vec<Vec3> = pts.iter().map(|q| top + n * (thick + 0.01 + layer) + u * (q.x + c.x) + v * (q.y + c.y)).collect();
                out.small(Mat::Paint).fan(&q, &vec![Vec2::ZERO; q.len()], col * 0.9);
            };
            let round = |k: f32, n: usize, a: f32| (0..n).map(|i| Vec2::from_angle(a + i as f32 / n as f32 * std::f32::consts::TAU) * k).collect::<Vec<_>>();
            let board = |x: f32, y: f32| [Vec2::new(-x, -y), Vec2::new(x, -y), Vec2::new(x, y), Vec2::new(-x, y)];
            let (c, down) = (Vec2::new(0.0, -0.3), -std::f32::consts::FRAC_PI_2);
            match what {
                Sign::Yield => {
                    shape(c, &round(0.52, 3, down), RED);
                    shape(c, &round(0.34, 3, down), YELLOW);
                }
                Sign::NoEntry => {
                    shape(c, &round(0.34, 16, 0.0), RED);
                    shape(c, &board(0.24, 0.055), YELLOW);
                }
                Sign::Thirty => {
                    shape(c, &round(0.34, 16, 0.0), RED);
                    shape(c, &round(0.27, 16, 0.0), YELLOW);
                    let o = top + n * 0.08 - u * 0.17 - v * 0.1;
                    write(out.small(Mat::Paint), &mut r, "30", o, u, v, 0.23, 1.0, Vec3::splat(0.02));
                }
                Sign::Crossing => {
                    shape(c, &board(0.32, 0.32), BLUE);
                    shape(c - Vec2::Y * 0.05, &round(0.27, 3, -down), WHITE);
                    // someone walking
                    shape(c + Vec2::Y * 0.05, &round(0.03, 8, 0.0), Vec3::splat(0.02));
                    shape(c - Vec2::Y * 0.03, &board(0.018, 0.05), Vec3::splat(0.02));
                    for s in [-1.0, 1.0] {
                        shape(c, &[Vec2::new(0.0, -0.07), Vec2::new(s * 0.075, -0.17), Vec2::new(s * 0.04, -0.17), Vec2::new(0.0, -0.1)], Vec3::splat(0.02));
                    }
                }
                Sign::Lights => {
                    for (i, col) in [Vec3::new(0.3, 0.02, 0.02), Vec3::new(0.32, 0.17, 0.02), Vec3::new(0.02, 0.2, 0.08)].into_iter().enumerate() {
                        shape(Vec2::new(0.0, -0.16 - i as f32 * 0.29), &round(0.1, 12, 0.0), col);
                    }
                }
            }
            if lean.length() < 0.5 {
                out.shapes.push(Shape::Box { at: p, half: Vec2::splat(0.06), rot: Vec2::X, y0: y - 0.3, y1: y + tall });
            }
        }
        Thing::Zebra { p, d, w } => {
            let n = (w / 1.0) as i32;
            for i in 0..n {
                let x = (i as f32 + 0.5 - n as f32 / 2.0) * 1.0;
                for j in 0..4 {
                    if r.chance(0.72) {
                        mark(out, city, p + d.perp() * x + d * (j as f32 - 1.5) * 0.65, d, 0.325, 0.25, r.range(0.55, 1.0));
                    }
                }
            }
        }
        Thing::Dash { p, d } => {
            for j in 0..3 {
                if r.chance(0.75) {
                    mark(out, city, p + d * j as f32 * 0.6, d, 0.3, 0.07, r.range(0.5, 1.0));
                }
            }
        }
        Thing::Wire { a, b, cut } => {
            let n = 9;
            for side in [-0.18, 0.18] {
                let s = up((b - a).xz().normalize_or_zero().perp() * side, 0.0);
                let sag = r.range(0.9, 1.7);
                let at = |i: i32| {
                    let t = i as f32 / n as f32;
                    if cut && side > 0.0 {
                        // Down to the street, and along it.
                        let p = a.xz().lerp(b.xz(), t * 0.4);
                        return up(p, (a.y - 9.0 * t * (2.0 - t)).max(city.ground(p) + 0.03)) + s;
                    }
                    a.lerp(b, t) + s - Vec3::Y * sag * 4.0 * t * (1.0 - t)
                };
                for i in 0..n {
                    out.g(Mat::Paint).bar(at(i), at(i + 1), 0.014, Vec3::splat(0.015));
                }
            }
        }
        Thing::Billboard { p, d } => {
            let y = city.ground(p);
            let (n, u) = (up(d, 0.0), up((-d).perp(), 0.0));
            let (w, h, lo) = (2.9, 1.5, y + 2.7);
            let q = Quat::from_mat3(&Mat3::from_cols(u, Vec3::Y, n));
            let rust = Vec3::new(0.5, 0.36, 0.28);
            for x in [-2.0, 2.0] {
                let f = p + u.xz() * x;
                let g = city.ground(f);
                out.g(Mat::Rust).bar(up(f, g - 0.4), up(f, lo + 2.0 * h), 0.1, rust);
                out.g(Mat::Rust).bar(up(f - d * 1.7, city.ground(f - d * 1.7) - 0.2), up(f, lo + h), 0.05, rust);
                out.shapes.push(Shape::Box { at: f, half: Vec2::splat(0.12), rot: Vec2::X, y0: g - 0.4, y1: lo });
            }
            let mid = up(p + d * 0.16, lo + h);
            out.g(Mat::Iron).block(mid, Vec3::new(w, h, 0.05), q, rust);
            for x in 0..13 {
                let at = mid - n * 0.07 + u * (x as f32 / 6.0 - 1.0) * w * 0.95;
                out.g(Mat::Rust).bar(at - Vec3::Y * h, at + Vec3::Y * h, 0.03, rust);
            }
            let (paper, ink, text) = *r.pick(&[
                (RED, WHITE, "HEKLA COLA ÍSKALT"),
                (Vec3::new(0.05, 0.27, 0.27), WHITE, "FLJÚGÐU NORÐUR Í DAG"),
                (YELLOW, RED, "BRENNA GAS OG OLÍA"),
                (WHITE, BLUE, "SKÝLIN Í LANDAKOTI ERU ÖRUGG"),
                (BLUE, YELLOW, "FRAMTÍÐIN ER HLÝ"),
                (WHITE * 0.9, RED, "SKYR FYRIR STERK BÖRN"),
            ]);
            let at = |x: f32, y: f32, z: f32| mid + n * (0.055 + z) + u * x * w + Vec3::Y * y * h;
            let mut sheet = |a: f32, b: f32, c: f32, e: f32, z: f32, col: Vec3| {
                let g = out.g(Mat::Paint);
                g.face(at(a, b, z), at(c, b, z), at(c, e, z), at(a, e, z), col);
            };
            sheet(-0.97, -0.94, 0.97, 0.94, 0.006, paper);
            write(out.g(Mat::Paint), &mut r, text, at(-0.88, 1.0, 0.014), u, Vec3::Y, 0.62, w * 1.8, ink);
            // Sheets of the poster have come off.
            for i in 0..6 {
                for j in 0..3 {
                    if r.chance(0.2) {
                        let (a, b) = (-0.97 + i as f32 * 0.3234, -0.94 + j as f32 * 0.627);
                        let pts = [(0.0, 0.0), (0.3234, r.range(0.0, 0.2)), (0.3234, 0.627), (r.range(0.0, 0.1), 0.627)].map(|(x, y)| at(a + x, b + y, 0.022));
                        out.g(Mat::Rust).face(pts[0], pts[1], pts[2], pts[3], rust);
                    }
                }
            }
        }
    }
}

/// A bit of worn road paint.
fn mark(out: &mut Built, city: &City, p: Vec2, d: Vec2, long: f32, wide: f32, fresh: f32) {
    let c = |a: f32, b: f32| {
        let q = p + d * a * long + d.perp() * b * wide;
        up(q, city.ground(q) + 0.018)
    };
    out.small(Mat::Paint).face(c(-1.0, -1.0), c(-1.0, 1.0), c(1.0, 1.0), c(1.0, -1.0), Vec3::splat(0.25) * fresh);
}

/// Sign and awning over a shop window. `o` is the bottom left of the wall seen from outside.
pub fn shop_front(out: &mut Built, r: &mut Rng, o: Vec3, u: Vec3, n: Vec3, w: f32, name: Option<&str>) {
    let cols = [RED, Vec3::new(0.04, 0.23, 0.22), BLUE, YELLOW * 0.8, Vec3::new(0.05, 0.16, 0.06)];
    let col = *r.pick(&cols);
    if let Some(name) = name {
        let q = Quat::from_mat3(&Mat3::from_cols(u, Vec3::Y, n));
        let size = (0.36f32).min((w - 0.5) / (name.chars().count() as f32 * 5.6 / 6.0));
        let tilt = if r.chance(0.3) { r.range(-0.12, 0.12) } else { 0.0 };
        let c = o + u * w / 2.0 + Vec3::Y * 2.72 + n * 0.06;
        let q = q * Quat::from_rotation_z(tilt);
        out.g(Mat::Metal).block(c, Vec3::new(w / 2.0 - 0.15, 0.25, 0.05), q, col);
        let long = name.chars().count() as f32 * 5.6 / 6.0 * size;
        write(out.g(Mat::Paint), r, name, c + q * Vec3::new(-long / 2.0, size * 0.92, 0.06), q * Vec3::X, q * Vec3::Y, size, 99.0, WHITE);
        return;
    }
    // Striped cloth on a frame, in rags.
    let (hi, lo, deep) = (2.42, 2.05, 1.05);
    let k = ((w - 0.3) / 0.3) as i32;
    let step = (w - 0.3) / k as f32;
    for i in 0..k {
        if r.chance(0.2) {
            continue;
        }
        let (a, b) = (o + u * (0.15 + i as f32 * step), o + u * (0.15 + (i + 1) as f32 * step));
        let c = if i % 2 == 0 { col } else { WHITE * 0.8 };
        let torn = if r.chance(0.25) { r.range(0.4, 0.9) } else { 1.0 };
        let edge = |p: Vec3, t: f32| p + n * deep * t + Vec3::Y * (hi + (lo - hi) * t);
        out.g(Mat::Paint).face(edge(a, torn), edge(b, torn), edge(b, 0.03), edge(a, 0.03), c);
        if torn == 1.0 {
            let drop = Vec3::Y * r.range(0.12, 0.24);
            out.g(Mat::Paint).face(edge(a, 1.0) - drop, edge(b, 1.0) - drop, edge(b, 1.0), edge(a, 1.0), c);
        }
    }
    for x in [0.15, w - 0.15] {
        let a = o + u * x;
        out.g(Mat::Rust).bar(a + Vec3::Y * lo + n * 0.02, a + n * deep + Vec3::Y * (lo - 0.01), 0.015, Vec3::splat(0.4));
    }
    let l = o + n * deep + Vec3::Y * (lo - 0.01);
    out.g(Mat::Rust).bar(l + u * 0.15, l + u * (w - 0.15), 0.015, Vec3::splat(0.4));
}
pub const SHOPS: [&str; 12] = ["BAKARÍ", "APÓTEK", "BÓKABÚÐ", "FISKUR", "PYLSUR", "ULL", "KAFFI", "RAKARI", "PLÖTUR", "SKÓR", "BLÓM", "ÍS"];
