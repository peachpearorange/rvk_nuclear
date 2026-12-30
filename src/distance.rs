//! What makes the city look lived in from afar: the land around it, trees that have grown since, parked cars,
//! and shadows beyond the reach of the shadow maps.
use crate::blast::*;
use crate::buildings::*;
use crate::city::*;
use crate::details::{Placed, Spot};
use crate::gfx::Pixels;
use crate::geo::*;
use crate::kit::{At, Auto, coat};
use crate::landmarks::Church;
use crate::prelude::*;
use crate::world::Cover;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Everything from the edge of the map to 45 km out, in rings of points. Esja is the big one in the north-east.
pub struct Land {
    around: usize,
    points: Vec<Vec3>,
    /// The first direction and row of the ring's squares that Esja takes the place of, and how many.
    esja: [usize; 4],
    /// Directions and rows of its own finer points. Those out of sight are missing.
    fine: (usize, usize),
    slopes: Vec<Option<Vec3>>,
}
impl Land {
    pub fn new(city: &City) -> Land {
        let raw = include_bytes!("../assets/city/land.bin");
        let n = |i: usize| u16::from_le_bytes([raw[i], raw[i + 1]]) as usize;
        let (around, rows) = (n(0), n(2));
        let far = |k: usize| f32::from_le_bytes(raw[4 + k * 4..8 + k * 4].try_into().unwrap());
        let all = city.all();
        let mut points = vec![];
        for k in 0..=rows {
            for i in 0..around {
                let (s, c) = (i as f32 / around as f32 * std::f32::consts::TAU).sin_cos();
                let d = Vec2::new(s, -c);
                let rim = (Vec2::select(d.cmpgt(Vec2::ZERO), all.hi - 0.5, 0.5 - all.lo) / d.abs().max(Vec2::splat(1e-6))).min_element();
                // The first ones lie along the edge of the map.
                points.push(if k == 0 || far(k - 1) < rim + 60.0 {
                    up(d * rim, city.ground(d * rim) - 0.3)
                } else {
                    let h = 4 + rows * 4 + ((k - 1) * around + i) * 2;
                    up(d * far(k - 1), i16::from_le_bytes([raw[h], raw[h + 1]]) as f32 / 2.0)
                });
            }
        }
        let at = 4 + rows * 4 + rows * around * 2;
        let [d0, ds, r0, rs, per_d, per_r] = std::array::from_fn(|i| n(at + i * 2));
        let fine = (ds * per_d + 1, rs * per_r + 1);
        let slopes = (0..fine.0 * fine.1).map(|i| {
            let (k, i, h) = (i / fine.0, i % fine.0, at + 12 + i * 2);
            let h = i16::from_le_bytes([raw[h], raw[h + 1]]);
            let (s, c) = ((d0 as f32 + i as f32 / per_d as f32) / around as f32 * std::f32::consts::TAU).sin_cos();
            let (row, f) = (r0 + k / per_r, (k % per_r) as f32 / per_r as f32);
            let d = far(row) + (far((row + 1).min(rows - 1)) - far(row)) * f;
            (h > i16::MIN).then(|| up(Vec2::new(s, -c) * d, h as f32 / 2.0))
        });
        // Row 0 of the points is the edge of the map.
        Land { around, points, esja: [d0, ds, r0 + 1, rs], fine, slopes: slopes.collect() }
    }
    fn height(&self, p: Vec2) -> f32 {
        let turn = (p.x.atan2(-p.y) / std::f32::consts::TAU).rem_euclid(1.0) * self.around as f32;
        let (i, f) = (turn as usize % self.around, turn.fract());
        let r = p.length();
        // Distance and height along the ray through p.
        let on = |row: &[Vec3]| {
            let (a, b) = (row[i], row[(i + 1) % self.around]);
            Vec2::new(a.xz().length(), a.y).lerp(Vec2::new(b.xz().length(), b.y), f)
        };
        let mut last = on(&self.points);
        for row in self.points.chunks(self.around) {
            let next = on(row);
            if next.x > r {
                return last.y + (next.y - last.y) * ((r - last.x) / (next.x - last.x).max(0.01)).clamp(0.0, 1.0);
            }
            last = next;
        }
        last.y
    }
    pub fn mesh(&self) -> Geo {
        let (around, rows, [d0, ds, r0, rs]) = (self.around, self.points.len() / self.around, self.esja);
        let mut g = Geo::of(Mat::Land);
        let ring = |k: i32, i: i32| self.points.get(usize::try_from(k).ok()? * around + i.rem_euclid(around as i32) as usize).copied();
        slope(&mut g, (around, rows - 1), 1, ring, |k, i| !((r0..r0 + rs).contains(&k) && (d0..d0 + ds).contains(&i)));
        let fine = |k: i32, i: i32| *self.slopes.chunks(self.fine.0).nth(usize::try_from(k).ok()?)?.get(usize::try_from(i).ok()?)?;
        slope(&mut g, (self.fine.0 - 1, self.fine.1 - 1), 4, fine, |_, _| true);
        g
    }
}
/// Squares of land between points. The u of a point is how many metres it lies below those `near` steps away: gullies hold snow.
fn slope(g: &mut Geo, (across, rows): (usize, usize), near: i32, at: impl Fn(i32, i32) -> Option<Vec3>, has: impl Fn(usize, usize) -> bool) {
    let mut made = HashMap::new();
    for (k, i) in (0..rows).flat_map(|k| (0..across).map(move |i| (k, i))) {
        let square = [(k, i), (k, i + 1), (k + 1, i), (k + 1, i + 1)].map(|(k, i)| (k as i32, i as i32));
        let [Some(a), Some(b), Some(c), Some(d)] = square.map(|(k, i)| at(k, i)) else { continue };
        if !has(k, i) || [a, b, c, d].iter().all(|p| p.y <= 0.0) {
            continue;
        }
        let [a, b, c, d] = square.map(|(k, i)| {
            *made.entry((k, i)).or_insert_with(|| {
                let p = at(k, i).unwrap();
                let or = |dk, di| at(k + dk, i + di).unwrap_or(p);
                let n = (or(0, 1) - or(0, -1)).cross(or(1, 0) - or(-1, 0)).try_normalize().unwrap_or(Vec3::Y);
                // Only across: further out is always further up.
                let hollow = (or(0, near).y + or(0, -near).y) / 2.0 - p.y;
                g.vert(p, n, Vec3::X, Vec2::new(hollow, 0.0), Vec3::ONE)
            })
        });
        g.idx.extend([a, b, c, c, b, d]);
    }
}

/// The real houses east and south of the map (tools/bake_suburbs.py), in squares of a kilometre. Nobody can go there.
pub fn suburbs(city: &City, land: &Land, blast: &Blast) -> Vec<Geo> {
    const MID: Vec2 = Vec2::new(2600.0, 1450.0);
    let mut raw = include_bytes!("../assets/city/suburbs.bin").as_slice();
    let mut squares: BTreeMap<(i32, i32), Geo> = BTreeMap::new();
    let mut r = Rng::new(1968);
    let mut taken = HashSet::new();
    let square = |p: Vec2| ((p.x / 1000.0).floor() as i32, (p.y / 1000.0).floor() as i32);
    // A tree is a handful of large sprigs.
    let tree = |squares: &mut BTreeMap<(i32, i32), Geo>, r: &mut Rng, p: Vec2| {
        let (h, green) = (r.range(3.0, 8.5), *r.pick(&[Vec3::new(0.105, 0.125, 0.036), Vec3::new(0.1, 0.112, 0.055), Vec3::new(0.034, 0.055, 0.028)]));
        let y = land.height(p);
        if city.all().holds(p, -8.0) || y < 0.8 {
            return;
        }
        let g = squares.entry(square(p)).or_default();
        // Whoever stands at the edge of the map sees these well.
        if city.all().holds(p, -400.0) {
            let kind = *r.pick(&[Tree::Birch, Tree::Spruce, Tree::Poplar]);
            let (mut wood, mut leaf) = (Geo::of(Mat::Paint), Geo::of(Mat::Leaf));
            Growth { p, kind, h }.build(y, &mut wood, &mut leaf, Detail::Far);
            for part in [wood, leaf] {
                let k = g.v.len() as u32;
                g.v.extend(part.v);
                g.idx.extend(part.idx.iter().map(|i| i + k));
            }
            return;
        }
        g.mat = Mat::Leaf;
        for i in 0..7 {
            let d = Vec3::new(r.range(-0.22, 0.22), r.range(0.3, 0.85), r.range(-0.22, 0.22)) * h;
            let q = Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.28), r.range(-0.9, 0.9), r.range(0.0, 6.28));
            if i < 3 {
                let along = q * Vec3::Y * h * 0.65;
                sprig(g, BROAD, up(p, y) + d - along / 2.0, along, h * 0.65, 0.0, d - Vec3::Y * h * 0.3, green * 1.9);
            }
        }
    };
    while let [levels, pitched, n, rest @ ..] = raw {
        let (ring, rest) = rest.split_at(*n as usize * 4);
        raw = rest;
        let p: Vec<Vec2> = ring.chunks_exact(4).map(|b| MID + Vec2::new(i16::from_le_bytes([b[0], b[1]]) as f32, -(i16::from_le_bytes([b[2], b[3]]) as f32)) / 8.0).collect();
        let mid = p.iter().sum::<Vec2>() / p.len() as f32;
        let ground = land.height(mid);
        // On a pier or a bank too small for the land around.
        if ground < -1.0 {
            continue;
        }
        let y = ground.max(0.6);
        let hurt = overpressure(mid.distance(blast.zero)) / if *pitched == 1 { 5.0 } else { 8.0 } * r.range(0.4, 1.4) + r.range(0.0, 0.3);
        let burnt = if hurt > 0.7 && r.chance(0.5) { 0.4 } else { 1.0 };
        let c = paint(*r.pick(&CONCRETE)) * 0.64 * burnt;
        let roof = paint(*r.pick(&ROOFS)) * 0.64 * burnt;
        // Of the worst hit a wall or two is left, and others have lost their roof.
        let storeys = if hurt > 1.0 { 1 } else { *levels as u32 };
        let top = y + storeys as f32 * STOREY - if hurt > 1.0 { r.range(0.6, 2.2) } else { 0.0 };
        let kind = if *levels > 2 { *r.pick(&[1.0, 1.0, 2.0]) } else { *r.pick(&[0.0, 1.0]) } * 32.0;
        let g = squares.entry(square(mid)).or_default();
        g.mat = Mat::Facade;
        for (i, a) in p.iter().enumerate() {
            let b = p[(i + 1) % p.len()];
            let (m, s) = ((a.distance(b) / 3.0).round(), storeys as f32);
            let blank = [Vec2::splat(0.03); 4];
            g.quad([up(*a, y - 4.0), up(b, y - 4.0), up(b, y), up(*a, y)], blank, c * 0.7);
            let uv = if m < 1.0 || hurt > 1.0 { blank } else { [Vec2::new(0.0, s + kind), Vec2::new(m, s + kind), Vec2::new(m, kind), Vec2::new(0.0, kind)] };
            g.quad([up(*a, y), up(b, y), up(b, top), up(*a, top)], uv, c);
        }
        if *pitched == 1 && hurt < 0.75 {
            let s = (p[0].distance(p[1]) < p[1].distance(p[2])) as usize;
            let q = |i: usize| p[(i + s) % 4];
            let rise = Vec3::Y * (q(1).distance(q(2)) * 0.22).min(2.6);
            let (e, f) = (up(q(3).lerp(q(0), 0.5), top) + rise, up(q(1).lerp(q(2), 0.5), top) + rise);
            let uv = [Vec2::new(0.03, 6.0 * 32.0 + 0.03); 4];
            g.quad([up(q(0), top), up(q(1), top), f, e], uv, roof);
            g.quad([up(q(2), top), up(q(3), top), e, f], uv, roof);
            g.fan(&[up(q(1), top), up(q(2), top), f], &[Vec2::splat(0.03); 3], c);
            g.fan(&[up(q(3), top), up(q(0), top), e], &[Vec2::splat(0.03); 3], c);
        } else {
            let (y, c) = if hurt > 0.75 { (top - 0.4, Vec3::splat(0.1)) } else { (top, Vec3::splat(0.2)) };
            far_poly(g, &p, |_| y, c, Vec2::new(0.03, 7.0 * 32.0 + 0.03));
        }
        if r.chance(0.75) {
            let p = mid + Vec2::from_angle(r.range(0.0, 6.28)) * (p[0].distance(mid) + r.range(2.0, 7.0));
            tree(&mut squares, &mut r, p);
        }
        taken.insert((mid / 25.0).floor().as_ivec2());
    }
    // Between the houses nearest to the map, and in the woods on Öskjuhlíð.
    const HILL: Vec2 = Vec2::new(660.0, 1640.0);
    for i in 0..30000 {
        let hill = i < 4000;
        let p = if hill { HILL + Vec2::from_angle(r.range(0.0, 6.28)) * r.f().sqrt() * 430.0 } else if i % 2 == 0 { Vec2::new(r.range(2310.0, 3700.0), r.range(-1300.0, 3600.0)) } else { Vec2::new(r.range(-1300.0, 3700.0), r.range(2110.0, 3600.0)) };
        if (hill || r.f() < ((noise(p / 90.0, 31) - 0.3) * 1.8).clamp(0.05, 1.0)) && !taken.contains(&(p / 25.0).floor().as_ivec2()) {
            tree(&mut squares, &mut r, p);
        }
    }
    squares.into_values().collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tree {
    Birch,
    Willow,
    Spruce,
    /// Alaskan: planted all over town, and comes up again from its roots.
    Poplar,
    /// Birds carry the berries into the ruins.
    Rowan,
    /// Not a tree but a patch of plants, on bare gravel.
    Lupin,
}
/// For the streets around you, those in the distance and those on the horizon.
#[derive(Clone, Copy, PartialEq)]
pub enum Detail {
    Fine,
    Far,
    Faint,
}
#[derive(Clone, Copy)]
pub struct Growth {
    pub p: Vec2,
    pub kind: Tree,
    pub h: f32,
}
impl Growth {
    /// Trunks go into `wood` and leaves into `leaf`. From afar there are fewer and larger sprigs in the same shape.
    pub fn build(&self, ground: f32, wood: &mut Geo, leaf: &mut Geo, detail: Detail) {
        let fine = detail == Detail::Fine;
        let Growth { p, kind, h } = *self;
        let mut r = Rng::new((p.x.to_bits() as u64) << 21 ^ p.y.to_bits() as u64);
        let foot = up(p, ground - 0.2);
        if kind == Tree::Lupin && detail == Detail::Faint {
            return;
        }
        if kind == Tree::Lupin {
            return lupin(foot + Vec3::Y * 0.2, h, &mut r, leaf, fine);
        }
        let (bark, c) = match kind {
            Tree::Birch => (Bark::Birch, Vec3::new(0.42, 0.385, 0.34)),
            Tree::Willow => (Bark::Willow, Vec3::new(0.19, 0.165, 0.13)),
            Tree::Spruce => (Bark::Spruce, Vec3::new(0.17, 0.12, 0.092)),
            Tree::Poplar => (Bark::Poplar, Vec3::new(0.27, 0.27, 0.225)),
            _ => (Bark::Rowan, Vec3::new(0.225, 0.2, 0.175)),
        };
        let sides = if fine { 9 } else { 4 };
        let green = match kind {
            Tree::Birch if r.chance(0.16) => Vec3::new(0.21, 0.155, 0.035),
            Tree::Birch => Vec3::new(0.105, 0.125, 0.036),
            Tree::Willow => Vec3::new(0.1, 0.112, 0.055),
            Tree::Spruce => Vec3::new(0.034, 0.055, 0.028),
            Tree::Poplar => Vec3::new(0.085, 0.135, 0.032),
            _ => Vec3::new(0.075, 0.11, 0.035),
        } * r.range(0.8, 1.2);
        // Salt wind from the sea bends them all a little the same way.
        let lean = Vec2::new(0.07, 0.03) * h;
        let stems = match kind {
            Tree::Birch => 1 + r.u() % 3,
            Tree::Willow | Tree::Rowan => 3,
            _ => 1,
        };
        for _ in 0..if fine { stems } else { 1 } {
            let out = if stems > 1 { Vec2::from_angle(r.range(0.0, 6.28)) * h * 0.14 } else { Vec2::ZERO };
            let top = foot + up(out + lean * 0.8, h * 0.8);
            let knee = foot + up(out * 0.7 + lean * 0.2, h * 0.35);
            let w = 0.012 * h + 0.015;
            let at = |t: f32| foot.lerp(knee, t).lerp(knee.lerp(top, t), t);
            if fine {
                // It spreads at the root, and bends evenly.
                let line: Vec<_> = [0.0f32, 0.06, 0.2, 0.4, 0.6, 0.8, 1.0].map(|t| (at(t), w * (1.1 - 0.8 * t + 0.5 * (1.0 - t).powi(20)))).into();
                wood.limb(&line, sides, bark, 0.0, c);
            } else if detail != Detail::Faint {
                wood.limb(&[(foot, w * 1.1), (knee, w * 0.8)], sides, bark, 0.0, c);
            }
            if fine {
                for _ in 0..if kind == Tree::Spruce { 0 } else { 4 } {
                    let t = 0.4 + 0.6 * r.range(0.0, 0.7);
                    let (a, out) = (at(t), up(Vec2::from_angle(r.range(0.0, 6.28)) * h * 0.2, h * r.range(0.08, 0.2)));
                    wood.limb(&[(a, w * 0.45), (a + out * 0.5 - Vec3::Y * 0.02 * h, w * 0.32), (a + out, w * 0.12)], 6, bark, 5.0, c * 0.85);
                }
            }
        }
        // Sprigs grow outwards in a shell round the middle of the crown.
        let all = (h * h * if kind == Tree::Willow { 14.0 } else { 2.6 }).clamp(50.0, 150.0);
        let (n, size) = match detail {
            Detail::Fine => (all, 1.0),
            Detail::Far => (all / 6.0, 1.9),
            Detail::Faint => (4.0, 1.9 * (all / 24.0).sqrt()),
        };
        let size = size * (h * if kind == Tree::Willow { 0.24 } else { 0.1 } + 0.3);
        // Rowan has its own colours in the picture; the others are grey there.
        let tint = if kind == Tree::Rowan { Vec3::splat(0.65) } else { green * 1.9 };
        let lumps = r.u() % 9999;
        for i in 0..n as u32 {
            let turn = Vec2::from_angle(r.range(0.0, 6.2832));
            if kind == Tree::Spruce && detail == Detail::Faint {
                if i < 2 {
                    sprig(leaf, SPRUCE, foot, up(lean, h), h * 0.5, i as f32 * 1.57, Vec3::Y, tint);
                }
                continue;
            }
            if kind == Tree::Spruce {
                // Whorls of boughs, the lowest the longest, and a spire.
                let t = 1.0 - (1.0 - i as f32 / n).sqrt();
                let long = ((1.0 - t) * h * 0.24 + 0.25) * r.range(0.8, 1.15);
                let o = foot + up(lean * t, h * (0.08 + 0.86 * t));
                let along = if i + 2 > n as u32 { Vec3::Y } else { up(turn, 0.9 * t - 0.25) };
                let wide = if fine { 0.6 } else { 1.3 };
                sprig(leaf, SPRUCE, o, along.normalize() * long, long * wide, r.range(-0.9, 0.9), up(turn, 0.7), tint * r.range(0.7, 1.25));
                continue;
            }
            let y = r.range(-1.0, 1.0f32);
            let d = up(turn * (1.0 - y * y).sqrt(), y);
            let (round, mid) = match kind {
                Tree::Birch => (Vec3::new(0.3, 0.37, 0.3), 0.62),
                Tree::Poplar => (Vec3::new(0.17, 0.42, 0.17), 0.56),
                Tree::Rowan => (Vec3::new(0.36, 0.33, 0.36), 0.62),
                _ => (Vec3::new(0.6, 0.45, 0.6), 0.42),
            };
            let lump = 0.6 + 0.65 * noise(Vec2::new(d.x + d.y, d.z - d.y) * 1.9 + 7.0, lumps);
            let deep = r.f().powf(0.4);
            let c = d * round * h * lump * deep + Vec3::Y * h * mid;
            let c = foot + c + up(lean * (c.y / h), 0.0);
            let s = size * r.range(0.75, 1.25);
            let along = (d + Vec3::new(r.range(-0.6, 0.6), r.range(0.0, 1.0), r.range(-0.6, 0.6))).normalize_or(Vec3::Y) * s;
            let piece = match kind {
                Tree::Willow => WILLOW,
                Tree::Rowan => ROWAN,
                _ => BROAD,
            };
            sprig(leaf, piece, c - along * 0.6, along, s, r.range(-1.6, 1.6), d + Vec3::Y * 0.5, tint * r.range(0.7, 1.25) * (0.55 + 0.45 * deep));
        }
    }
}

/// Pieces of leaves.png: left, top, width, height.
const BROAD: [f32; 4] = [0.0, 0.0, 0.5, 0.5];
const WILLOW: [f32; 4] = [0.5, 0.0, 0.5, 0.5];
const ROWAN: [f32; 4] = [0.0, 0.5, 0.5, 0.5];
const SPRUCE: [f32; 4] = [0.5, 0.5, 0.25, 0.5];
const LUPIN: [[f32; 4]; 2] = [[0.75, 0.5, 0.25, 0.25], [0.75, 0.75, 0.25, 0.25]];

/// A piece of the picture growing from `o`, `along` tall and `wide`, rolled round its stem and lit as if it faced `n`.
#[allow(clippy::too_many_arguments)]
fn sprig(g: &mut Geo, [u, v, w, h]: [f32; 4], o: Vec3, along: Vec3, wide: f32, roll: f32, n: Vec3, col: Vec3) {
    let flat = along.cross(Vec3::Y).normalize_or(Vec3::X);
    let side = Quat::from_axis_angle(along.normalize(), roll) * flat * wide / 2.0;
    let k = g.v.len() as u32;
    for (p, x, y) in [(o - side, 0.0, 1.0), (o + side, 1.0, 1.0), (o + side + along, 1.0, 0.0), (o - side + along, 0.0, 0.0)] {
        g.vert(p, n.normalize(), Vec3::X, Vec2::new(u + w * x, v + h * y), col);
    }
    g.idx.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
}

/// Mostly in seed by now, and here and there a late flower.
fn lupin(foot: Vec3, h: f32, r: &mut Rng, leaf: &mut Geo, fine: bool) {
    for _ in 0..if fine { 8 } else { 3 } {
        let c = foot + up(Vec2::from_angle(r.range(0.0, 6.28)) * 1.7 * r.f().sqrt(), -0.03);
        let (turn, piece, col) = (r.range(0.0, 3.14), LUPIN[r.chance(0.2) as usize], Vec3::splat(r.range(0.5, 0.85)));
        for i in 0..if fine { 2 } else { 1 } {
            let wide = h * if fine { 1.1 } else { 2.2 };
            sprig(leaf, piece, c, Vec3::Y * h * r.range(0.9, 1.1), wide, turn + i as f32 * 1.57, Vec3::Y, col);
        }
    }
}

/// A car as two boxes, painted as it will be close by.
pub fn far_car(city: &City, g: &mut Geo, p: Vec2, yaw: f32, detail: Detail) {
    let (mut r, kind) = car(p);
    let c = coat(&mut r);
    let c = c.lerp(Vec3::splat(c.element_sum() / 3.0), 0.35) * 0.55;
    let (l, w, belt, roof, a, b) = match kind {
        Auto::Jeep => (2.3, 0.95, 1.15, 1.95, -2.0, 0.4),
        Auto::Van => (2.5, 0.98, 1.15, 2.15, -2.4, 1.6),
        _ => (2.1, 0.84, 0.88, 1.42, -1.1, 0.3),
    };
    let x = At { city, p, yaw, level: None }.lie(Vec2::new(w, l * 0.7));
    x.block(g, [0.0, belt / 2.0 + 0.1, 0.0], [w, belt / 2.0 - 0.1, l], c);
    if detail == Detail::Faint {
        return;
    }
    x.block(g, [0.0, (belt + roof) / 2.0 - 0.03, (a + b) / 2.0], [w * 0.84, (roof - belt) / 2.0 - 0.03, (b - a) / 2.0], Vec3::splat(0.03));
    x.block(g, [0.0, roof, (a + b) / 2.0], [w * 0.86, 0.04, (b - a) / 2.0], c);
}
/// The dice for a car at this spot, and what it is.
pub fn car(p: Vec2) -> (Rng, Auto) {
    let mut r = Rng::new((p.x.to_bits() as u64) << 20 ^ p.y.to_bits() as u64);
    let kind = *r.pick(&[Auto::Car, Auto::Car, Auto::Car, Auto::Jeep, Auto::Van]);
    (r, kind)
}

/// Circles that are in use, for finding room.
#[derive(Default)]
pub struct Room(HashMap<IVec2, Vec<(Vec2, f32)>>);
impl Room {
    const CELL: f32 = 14.0;
    pub fn take(&mut self, p: Vec2, r: f32) {
        self.0.entry((p / Self::CELL).floor().as_ivec2()).or_default().push((p, r));
    }
    pub fn free(&self, p: Vec2, r: f32) -> bool {
        let c = (p / Self::CELL).floor().as_ivec2();
        (-1..2).all(|x| (-1..2).all(|y| self.0.get(&(c + IVec2::new(x, y))).is_none_or(|v| v.iter().all(|q| q.0.distance(p) > q.1 + r))))
    }
    /// Three circles in a row.
    pub fn take_car(&mut self, p: Vec2, yaw: f32) {
        let d = Vec2::new(yaw.sin(), yaw.cos()) * 1.5;
        [-1.0, 0.0, 1.0].iter().for_each(|k| self.take(p + d * *k, 1.05));
    }
    fn car_fits(&self, p: Vec2, yaw: f32) -> bool {
        let d = Vec2::new(yaw.sin(), yaw.cos()) * 1.5;
        [-1.0, 0.0, 1.0].iter().all(|k| self.free(p + d * *k, 1.1))
    }
}

/// More cars along the streets, and in the car parks: paved strips beside a lane, as deep as a car is long.
pub fn park(city: &City, blast: &Blast, cover: &Cover, room: &mut Room, free: &dyn Fn(Vec2) -> bool) -> Vec<(Vec2, f32)> {
    let mut r = Rng::new(1994);
    let mut cars = vec![];
    let stays = |p: Vec2| (1.3 - overpressure(p.distance(blast.zero)) / 14.0).clamp(0.0, 1.0);
    let paved = |p: Vec2| {
        let m = cover.at(p);
        m.y > 0.5 && m.x < 0.4
    };
    let mut put = |r: &mut Rng, room: &mut Room, p: Vec2, yaw: f32, odds: f32| {
        // Room to walk between it and a wall, so no door is blocked.
        let d = Vec2::new(yaw.sin(), yaw.cos());
        let clear = [Vec2::ZERO, d * 3.3, d * -3.3, d.perp() * 1.9, d.perp() * -1.9].iter().all(|k| free(p + *k));
        let yaw = yaw + r.range(-0.06, 0.06) + if r.chance(0.5) { std::f32::consts::PI } else { 0.0 };
        if clear && room.car_fits(p, yaw) {
            // An empty space stays empty.
            room.take_car(p, yaw);
            if r.chance(odds * stays(p)) {
                cars.push((p, yaw));
            }
        }
    };
    for ph in city.phases() {
    cover.see(city, &ph);
    for a in &ph.areas {
    let n = (a.size() / 1.3).as_ivec2();
    for j in 0..n.y {
        for i in 0..n.x {
            let p = Vec2::new(i as f32, j as f32) * 1.3 + a.lo;
            if !paved(p) {
                continue;
            }
            // Towards the lane.
            let (mut to, mut near) = (Vec2::ZERO, false);
            for k in 0..60 {
                let d = Vec2::from_angle(k as f32 * 2.4) * (k as f32 / 60.0).sqrt() * 5.5;
                if cover.at(p + d).x > 0.5 {
                    to += d.normalize_or_zero();
                    near = true;
                }
            }
            if !near || to.length() < 2.0 {
                continue;
            }
            let to = to.normalize();
            let Some(gap) = (1..12).map(|k| k as f32 * 0.4).find(|k| cover.at(p + to * *k).x > 0.5) else { continue };
            let p = p + to * (gap - 2.7);
            if [-1.9, -1.0, 1.0, 1.7].iter().all(|k| paved(p + to * *k)) && [-1.2, 1.2].iter().all(|k| paved(p + to.perp() * *k)) {
                put(&mut r, room, p, to.x.atan2(to.y), 0.72);
            }
        }
    }
    }
    for road in &city.roads[ph.roads.clone()] {
        let pts: Vec<Vec2> = road.pts.iter().map(v).collect();
        for s in pts.windows(2) {
            let (len, dir) = (s[0].distance(s[1]), (s[1] - s[0]).normalize_or_zero());
            for side in [-1.0, 1.0] {
                let mut t = r.range(4.0, 12.0);
                while t < len - 4.0 {
                    put(&mut r, room, s[0] + dir * t + dir.perp() * side * (road.w / 2.0 - 1.15), dir.x.atan2(dir.y), 0.5);
                    t += r.range(5.6, 11.0);
                }
            }
        }
    }
    }
    // Houses beside the old edge of the map came later.
    cars.retain(|c| city.building_at(c.0).is_none());
    cars
}

/// What has seeded itself in thirty-one years: birch and willow in gardens and ruins, spruce from the old plantings.
pub fn grow(city: &City, blast: &Blast, cover: &Cover, room: &mut Room, free: &dyn Fn(Vec2) -> bool) -> Vec<Growth> {
    let mut r = Rng::new(2025);
    let mut trees = vec![];
    const APART: f32 = 3.0;
    const STEP: f32 = 5.5;
    for ph in city.phases() {
    cover.see(city, &ph);
    for a in &ph.areas {
    for j in 0..(a.size().y / STEP) as i32 {
        for i in 0..(a.size().x / STEP) as i32 {
            let p = (Vec2::new(i as f32, j as f32) + Vec2::new(r.f(), r.f())) * STEP + a.lo;
            let (dice, tall, kind) = (r.f(), r.f(), r.f());
            let m = cover.at(p);
            // Nothing grows near the crater.
            let alive = ((p.distance(blast.zero) / blast.crater_r - 2.0) / 4.0).clamp(0.0, 1.0);
            let clump = ((noise(p / 45.0, 31) - 0.2) * 2.2).clamp(0.12, 1.0);
            let ground = if m.x > 0.3 { 0.0 } else if m.y > 0.5 { 0.06 } else if m.z > 0.5 { 0.34 } else { 0.5 };
            let inside = city.building_at(p);
            // Where a house has come down altogether they grow through the rubble.
            let ground = inside.map_or(ground, |b| if m.x <= 0.3 && blast.damage[b].amount > 1.0 { 0.2 } else { 0.0 });
            if dice >= ground * clump * alive || city.water(p).is_some() || !cover_free(city, p, inside) || !free(p) || !room.free(p, 0.6) {
                continue;
            }
            // Radiation is hard on spruce, and burnt ones do not come up again: near the bomb there are few, and young.
            let far = ((p.distance(blast.zero) - 500.0) / 1200.0).clamp(0.0, 1.0);
            let kind = if noise(p / 80.0, 77) > 0.62 && kind < 0.6 * far {
                Tree::Spruce
            } else if inside.is_none() && noise(p / 50.0, 41) > 0.6 && kind < 0.7 {
                Tree::Poplar
            } else if kind > if inside.is_some() { 0.6 } else { 0.87 } {
                Tree::Rowan
            } else if kind < 0.55 {
                Tree::Birch
            } else {
                Tree::Willow
            };
            let h = match kind {
                Tree::Birch => 2.6 + 5.0 * tall * tall.sqrt(),
                Tree::Willow => 1.1 + 3.4 * tall * tall,
                Tree::Spruce => (3.0 + 8.5 * tall) * (0.4 + 0.6 * far),
                Tree::Poplar => 4.5 + 9.5 * tall,
                _ => 2.2 + 3.6 * tall,
            };
            room.take(p, 0.8);
            trees.push(Growth { p, kind, h });
        }
    }
    }
    // Lupin takes the gravel, in patches that run together.
    for a in &ph.areas {
    for j in 0..(a.size().y / APART) as i32 {
        for i in 0..(a.size().x / APART) as i32 {
            let p = (Vec2::new(i as f32, j as f32) + Vec2::new(r.f(), r.f())) * APART + a.lo;
            let (dice, h, m) = (r.f(), r.range(0.55, 0.95), cover.at(p));
            let alive = p.distance(blast.zero) > blast.crater_r * 3.0;
            if alive && noise(p / 60.0, 53) > 0.74 && dice < 0.75 && m.max_element() < 0.2 && city.water(p).is_none() && cover_free(city, p, city.building_at(p)) && city.building_at(p).is_none() && free(p) && room.free(p, 0.3) {
                trees.push(Growth { p, kind: Tree::Lupin, h });
            }
        }
    }
    }
    }
    trees.retain(|t| city.building_at(t.p).is_none_or(|b| blast.damage[b].amount > 1.0));
    trees
}
/// Clear of the walls of standing houses.
fn cover_free(city: &City, p: Vec2, inside: Option<usize>) -> bool {
    inside.is_some() || [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().all(|d| city.building_at(p + *d * 1.5).is_none())
}

/// Settlements that may be up on a roof.
pub fn lived_in(scenes: &[Placed]) -> Vec<Vec2> {
    scenes.iter().filter(|s| matches!(s.scene, Spot::Hamlet | Spot::Stockade | Spot::Roost | Spot::Loft | Spot::Row)).map(|s| s.p).collect()
}

/// Shadows beyond the shadow maps. Into the fourth channel of the ground mask goes the height below which each
/// spot is in shadow, in half metres. Worked out some lines of the map at a time, as the sun moves.
pub struct Shade {
    /// How high whatever stands on each spot reaches, column by column.
    top: Vec<f32>,
    size: UVec2,
    px: Vec2,
    /// Where the sun was when this round began, the next line, and the shadow on the last one.
    sun: Vec3,
    next: u32,
    line: Vec<f32>,
}
/// Lines a frame. A round takes a few seconds.
const LINES: u32 = 8;
impl Shade {
    pub fn new(city: &City, blast: &Blast, church: &Church, trees: &[Growth], img: &Pixels) -> Shade {
        let (w, h) = (img.w as usize, img.h as usize);
        let from = city.lo();
        let px = city.all().size() / Vec2::new(w as f32, h as f32);
        let at = |x: usize, y: usize| (Vec2::new(x as f32, y as f32) + 0.5) * px + from;
        let mut top: Vec<f32> = (0..w).flat_map(|x| (0..h).map(move |y| (x, y))).map(|(x, y)| city.ground(at(x, y)).max(0.0)).collect();
        let mut fill = |lo: Vec2, hi: Vec2, f: &dyn Fn(Vec2) -> Option<f32>| {
            let (a, b) = (((lo - from) / px).max(Vec2::ZERO).as_uvec2(), ((hi - from) / px).max(Vec2::ZERO).as_uvec2());
            for x in a.x as usize..=(b.x as usize).min(w - 1) {
                for y in a.y as usize..=(b.y as usize).min(h - 1) {
                    if let Some(v) = f(at(x, y)) {
                        top[x * h + y] = top[x * h + y].max(v);
                    }
                }
            }
        };
        for (b, d) in city.buildings.iter().zip(&blast.damage) {
            if matches!(b.name.as_deref(), Some("Hallgrímskirkja" | "Harpa")) {
                continue;
            }
            let (lo, hi) = b.poly.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let high = b.base + (b.levels as f32 * STOREY + if b.roof == "gable" { 1.6 } else { 0.0 }) * (1.45 - d.amount).clamp(0.1, 1.0);
            fill(lo, hi, &|p| inside(&b.poly, p).then_some(high));
        }
        for t in trees.iter().filter(|t| t.h > 2.5) {
            let wide = t.h * if matches!(t.kind, Tree::Spruce | Tree::Poplar) { 0.13 } else { 0.26 };
            fill(t.p - wide, t.p + wide, &|p| (p.distance(t.p) < wide).then(|| city.ground(p) + t.h * 0.8));
        }
        let c = church.at(0.0, 30.0);
        fill(c - 45.0, c + 45.0, &|p| {
            let d = p - church.front;
            let (s, t) = (d.dot(church.axis.perp()).abs(), d.dot(church.axis));
            let high = if t < 0.0 || t > 66.0 { return None } else if t < 9.6 && s < 5.0 { 72.0 - 3.0 * s } else if t < 12.4 && s < 25.0 { 6.0 + 44.0 * (-(s - 6.0).max(0.0) / 5.6).exp() } else if s < 10.4 { 23.0 - 0.8 * s } else { return None };
            Some(church.y + high)
        });
        Shade { top, size: UVec2::new(img.w, img.h), px, sun: Vec3::ZERO, next: 0, line: vec![] }
    }
    /// Carry on, and say which part of the mask is new: its corner and size. While the sun races, as when you
    /// wait, it follows as well as it can: starting over all the time would stop the game again and again.
    pub fn step(&mut self, sun: Vec3, race: bool, img: &mut Pixels) -> Option<(UVec2, UVec2)> {
        if sun.y <= 0.0 {
            return None;
        }
        // After you sleep all of it is wrong. At sunrise too, but then there is time before the sun is bright enough to tell.
        let jump = !race && sun.y > 0.05 && sun.dot(self.sun) < 0.99;
        if jump {
            self.next = 0;
        }
        if self.next == 0 {
            self.sun = sun;
        }
        // Line by line away from the sun, along whichever side of the map it runs more.
        let to = self.sun.xz() / self.px;
        let across = to.x.abs() > to.y.abs();
        let (size, to) = if across { (self.size, to) } else { (UVec2::new(self.size.y, self.size.x), Vec2::new(to.y, to.x)) };
        if self.next == 0 {
            self.line = vec![0.0; size.y as usize];
        }
        let h = self.size.y as usize;
        let (first, end) = (self.next, if jump { size.x } else { (self.next + if race { 2 * LINES } else { LINES }).min(size.x) });
        let at = |u: u32| if to.x < 0.0 { u } else { size.x - 1 - u };
        for u in first..end {
            let cell = |u: u32, v: usize| if across { (at(u) as usize, v) } else { (v, at(u) as usize) };
            if u > 0 {
                // Each spot is shaded by its neighbour towards the sun, and by whatever shades that.
                let before: Vec<f32> = self.line.iter().enumerate().map(|(v, l)| { let (x, y) = cell(u - 1, v); self.top[x * h + y].max(*l) }).collect();
                for (v, l) in self.line.iter_mut().enumerate() {
                    let q = (v as f32 + to.y / to.x.abs()).clamp(0.0, size.y as f32 - 1.001);
                    let (i, f) = (q as usize, q.fract());
                    *l = before[i] + (before[i + 1] - before[i]) * f - self.sun.y / to.x.abs();
                }
            }
            for (v, l) in self.line.iter().enumerate() {
                let (x, y) = cell(u, v);
                img.rgba[(y * img.w as usize + x) * 4 + 3] = (l * 2.0).clamp(0.0, 255.0) as u8;
            }
        }
        self.next = end % size.x;
        let (lo, part) = (UVec2::new(at(first).min(at(end - 1)), 0), UVec2::new(end - first, size.y));
        Some(if across { (lo, part) } else { (UVec2::new(0, lo.x), UVec2::new(part.y, part.x)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A tower throws its shadow away from the sun, all day.
    #[test]
    fn shadows_follow_the_sun() {
        let (w, h) = (40usize, 30usize);
        let mut top = vec![0.0; w * h];
        top[20 * h + 15] = 20.0;
        let mut s = Shade { top, size: UVec2::new(40, 30), px: Vec2::ONE, sun: Vec3::ZERO, next: 0, line: vec![] };
        let mut img = Pixels { w: 40, h: 30, rgba: vec![0; w * h * 4] };
        for hour in [8.0, 9.5, 12.0, 14.0, 16.5] {
            let sun = crate::weather::sun(hour);
            assert_eq!(s.step(sun, false, &mut img), Some((UVec2::ZERO, UVec2::new(40, 30))));
            let dark = |d: Vec2| { let p = Vec2::new(20.0, 15.0) + d; img.rgba[(p.y.round() as usize * w + p.x.round() as usize) * 4 + 3] };
            let away = -sun.xz().normalize() * 7.0;
            assert!(dark(away) > 0 && dark(-away) == 0, "{hour}: {} {}", dark(away), dark(-away));
        }
    }
    /// Esja, 914 m high and raised by 1.6, stands in the north-east.
    #[test]
    fn esja_is_there() {
        let (city, _, _) = crate::world::make();
        let g = Land::new(&city).mesh();
        let top = g.v.iter().map(|v| Vec3::from(v.pos)).filter(|p| p.x > 0.0 && p.z < 0.0 && p.xz().length() < 24000.0).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        println!("{} triangles, highest near {top:.0}", g.triangles());
        assert!((1370.0..1460.0).contains(&top.y) && g.triangles() < 330_000);
    }
    /// The suburbs stand on dry land outside the map.
    #[test]
    fn suburbs_surround_the_map() {
        let (city, blast, _) = crate::world::make();
        let all = suburbs(&city, &Land::new(&city), &blast);
        let (n, v) = (all.iter().map(|g| g.triangles()).sum::<usize>(), all.iter().flat_map(|g| &g.v).map(|v| Vec3::from(v.pos)));
        println!("{} squares, {n} triangles", all.len());
        assert!(n > 200_000 && n < 700_000);
        for p in v {
            assert!(p.y > -4.0 && p.y < 260.0 && !city.all().holds(p.xz(), 0.0), "{p}");
        }
    }
    /// Cars and trees stand clear of each other, of roads they would block and of standing houses.
    #[test]
    fn growth_and_cars_have_room() {
        let (city, blast, cover) = crate::world::make();
        let mut room = Room::default();
        let cars = park(&city, &blast, &cover, &mut room, &|p| city.building_at(p).is_none());
        let trees = grow(&city, &blast, &cover, &mut room, &|_| true);
        for k in [Tree::Birch, Tree::Willow, Tree::Spruce, Tree::Poplar, Tree::Rowan, Tree::Lupin] {
            println!("{k:?} {}", trees.iter().filter(|t| t.kind == k).count());
        }
        println!("{} cars, {} trees", cars.len(), trees.len());
        assert!(cars.len() > 2500 && trees.len() > 3000);
        assert!(cars.iter().all(|c| city.building_at(c.0).is_none()));
        for t in &trees {
            let on = city.building_at(t.p).map(|b| blast.damage[b].amount);
            assert!(cover.at(t.p).x < 0.31 && on.is_none_or(|d| d > 1.0), "{} {on:?} {}", t.p, cover.at(t.p));
        }
    }
}
