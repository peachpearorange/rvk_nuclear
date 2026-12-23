//! Hand-built pieces used to dress the ruins: wrecks, heaps, bones, fences, boats, painted writing.
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::prelude::*;

/// A spot on the ground with a direction: local +z is forward, +x is right.
#[derive(Clone, Copy)]
pub struct At<'a> {
    pub city: &'a City,
    pub p: Vec2,
    pub yaw: f32,
    /// Indoors: the height of the floor, instead of the terrain.
    pub level: Option<f32>,
}
impl At<'_> {
    pub fn xz(&self, x: f32, z: f32) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        self.p + Vec2::new(x * c + z * s, z * c - x * s)
    }
    /// The other way: a place in the world as (x, z) here.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let ((s, c), d) = (self.yaw.sin_cos(), p - self.p);
        Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c)
    }
    /// Local point, `h` above the ground there.
    pub fn g(&self, x: f32, h: f32, z: f32) -> Vec3 {
        let p = self.xz(x, z);
        up(p, self.level.unwrap_or_else(|| self.city.ground(p)) + h)
    }
    /// Frame tilted to lie on the ground, for things of this half length and width.
    pub fn lie(&self, half: Vec2) -> Xf {
        let (f, b, l, r) = (self.g(0.0, 0.0, half.y), self.g(0.0, 0.0, -half.y), self.g(-half.x, 0.0, 0.0), self.g(half.x, 0.0, 0.0));
        let z = (f - b).normalize();
        let y = z.cross(r - l).normalize();
        Xf { o: (f + b + l + r) / 4.0, q: Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)) }
    }
    pub fn flat(&self, h: f32) -> Xf {
        Xf { o: self.g(0.0, h, 0.0), q: Quat::from_rotation_y(self.yaw) }
    }
}
/// Position and rotation.
#[derive(Clone, Copy)]
pub struct Xf {
    pub o: Vec3,
    pub q: Quat,
}
impl Xf {
    pub fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.o + self.q * Vec3::new(x, y, z)
    }
    pub fn turned(self, q: Quat) -> Xf {
        Xf { q: self.q * q, ..self }
    }
    pub fn moved(self, x: f32, y: f32, z: f32) -> Xf {
        Xf { o: self.at(x, y, z), ..self }
    }
    pub fn block(&self, g: &mut Geo, c: [f32; 3], h: [f32; 3], col: Vec3) {
        g.block(self.at(c[0], c[1], c[2]), h.into(), self.q, col);
    }
    pub fn bar(&self, g: &mut Geo, a: [f32; 3], b: [f32; 3], r: f32, col: Vec3) {
        g.bar(self.at(a[0], a[1], a[2]), self.at(b[0], b[1], b[2]), r, col);
    }
    /// Side profile (z, y) swept across the width.
    pub fn prism(&self, g: &mut Geo, prof: &[Vec2], half: f32, col: Vec3) {
        let flat: Vec<f32> = prof.iter().flat_map(|v| [v.x, v.y]).collect();
        let cw = (0..prof.len()).map(|i| prof[i].perp_dot(prof[(i + 1) % prof.len()])).sum::<f32>() < 0.0;
        for t in earcutr::earcut(&flat, &[], 2).unwrap_or_default().chunks_exact(3) {
            for x in [-half, half] {
                let mut q = [prof[t[0]], prof[t[1]], prof[t[2]]];
                if ((q[1] - q[0]).perp_dot(q[2] - q[0]) > 0.0) == (x > 0.0) {
                    q.swap(1, 2);
                }
                g.fan(&q.map(|v| self.at(x, v.y, v.x)), &q.map(|v| v / 2.0), col);
            }
        }
        for i in 0..prof.len() {
            let (mut a, mut b) = (prof[i], prof[(i + 1) % prof.len()]);
            if !cw {
                std::mem::swap(&mut a, &mut b);
            }
            g.face(self.at(-half, a.y, a.x), self.at(-half, b.y, b.x), self.at(half, b.y, b.x), self.at(half, a.y, a.x), col);
        }
    }
    /// Closed cylinder along local x.
    pub fn drum(&self, g: &mut Geo, c: [f32; 3], r: f32, half: f32, col: Vec3) {
        let prof: Vec<Vec2> = (0..10).map(|i| Vec2::new(c[2], c[1]) + Vec2::from_angle(i as f32 * 0.628) * r).collect();
        self.moved(c[0], 0.0, 0.0).prism(g, &prof, half, col);
    }
}
pub fn yaw(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}

/// Broken lump: a box with every corner knocked about.
pub fn chunk(g: &mut Geo, r: &mut Rng, c: Vec3, h: Vec3, col: Vec3) {
    let q = Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.3), r.range(-0.6, 0.6), r.range(-0.6, 0.6));
    let mut k = [Vec3::ZERO; 8];
    for (i, k) in k.iter_mut().enumerate() {
        let s = |b: usize| if i >> b & 1 == 1 { 1.0 } else { -1.0 };
        *k = c + q * (h * Vec3::new(s(0) * r.range(0.55, 1.1), s(1) * r.range(0.55, 1.1), s(2) * r.range(0.55, 1.1)));
    }
    g.blocks.push((c, h * 0.8, q));
    let col = col * r.range(0.75, 1.15);
    for f in [[4, 5, 7, 6], [1, 0, 2, 3], [5, 1, 3, 7], [0, 4, 6, 2], [6, 7, 3, 2], [0, 1, 5, 4]] {
        g.face(k[f[0]], k[f[1]], k[f[2]], k[f[3]], col);
    }
}
/// Rounded boulder.
pub fn boulder(g: &mut Geo, r: &mut Rng, c: Vec3, h: Vec3, col: Vec3) {
    let seed = r.u();
    let q = yaw(r.range(0.0, 6.3));
    g.blocks.push((c, h * 0.75, q));
    let p = |i: usize, j: usize| {
        let (a, e) = (i as f32 / 8.0 * 6.2832, (j as f32 / 5.0 - 0.5) * 3.1416);
        let d = Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
        c + q * (d * h * (0.72 + 0.55 * noise(Vec2::new(d.x + d.y * 0.7, d.z - d.y * 0.6) * 1.6 + 9.0, seed % 9999)))
    };
    for i in 0..8 {
        for j in 0..5 {
            let k = (i + 1) % 8;
            let v = col * (0.85 + 0.06 * j as f32);
            if j < 4 {
                g.fan(&[p(i, j), p(i, j + 1), p(k, j + 1)], &[Vec2::new(i as f32, j as f32) * 0.3, Vec2::new(i as f32, j as f32 + 1.0) * 0.3, Vec2::new(i as f32 + 1.0, j as f32 + 1.0) * 0.3], v);
            }
            if j > 0 {
                g.fan(&[p(i, j), p(k, j + 1), p(k, j)], &[Vec2::new(i as f32, j as f32) * 0.3, Vec2::new(i as f32 + 1.0, j as f32 + 1.0) * 0.3, Vec2::new(i as f32 + 1.0, j as f32) * 0.3], v);
            }
        }
    }
}

/// Blasted rock: flat sides with worn edges, `h` its half size.
pub fn rock(g: &mut Geo, r: &mut Rng, c: Vec3, h: Vec3, col: Vec3) {
    let q = Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.3), r.range(-0.3, 0.3), r.range(-0.3, 0.3));
    g.blocks.push((c, h * 0.85, q));
    // Three outlines with their corners cut off, the top one drawn in.
    let ring = [(-1.0, 1.0), (0.62, 0.97), (1.0, 0.7)].map(|(y, wide)| {
        std::array::from_fn::<Vec3, 8, _>(|i| {
            let (a, cut) = ([(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][i / 2], r.range(0.45, 0.8));
            let (x, z) = if (i % 2 == 0) == (i / 2 % 2 == 0) { (1.0, cut) } else { (cut, 1.0) };
            c + q * (h * Vec3::new(a.0 * x * wide, y + r.range(-0.1, 0.1), a.1 * z * wide) * r.range(0.9, 1.08))
        })
    });
    let col = col * r.range(0.75, 1.25);
    for i in 0..8 {
        let k = (i + 1) % 8;
        for b in ring.windows(2) {
            g.face(b[0][k], b[0][i], b[1][i], b[1][k], col);
        }
    }
    let t = &ring[2];
    g.fan(&[t[7], t[6], t[5], t[4], t[3], t[2], t[1], t[0]], &[7, 6, 5, 4, 3, 2, 1, 0].map(|i: usize| t[i].xz() / 2.0), col * 1.1);
}
/// Bedrock that the ice has scraped round, with moss on what lies flat.
pub fn outcrop(g: &mut Geo, r: &mut Rng, c: Vec3, h: Vec3, col: Vec3) {
    const N: usize = 18;
    const M: usize = 8;
    let (q, seed) = (yaw(r.range(0.0, 6.3)), r.u() % 9999);
    g.blocks.push((c, h * 0.7, q));
    let p = |i: usize, j: usize| {
        let (a, e) = (i as f32 / N as f32 * 6.2832, (j as f32 / M as f32 * 1.2 - 0.2) * 1.5708);
        let d = Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
        c + q * (d * h * (0.75 + 0.5 * noise(Vec2::new(d.x + d.y * 0.7, d.z - d.y * 0.6) * 1.7 + 9.0, seed)))
    };
    let k = g.v.len() as u32;
    for j in 0..=M {
        for i in 0..=N {
            let at = p(i, j);
            let up = p(i, (j + 1).min(M)) - p(i, j.min(M - 1).max(1) - 1);
            let n = if j == M { Vec3::Y } else { up.cross(p(i + 1, j) - p(i + N - 1, j)).normalize_or(Vec3::Y) };
            let moss = ((n.y - 0.55) * 4.0).clamp(0.0, 1.0) * ((noise(at.xz() * 1.8, seed + 1) - 0.42) * 6.0).clamp(0.0, 1.0);
            g.vert(at, n, Vec3::X, at.xz() * 0.4 + Vec2::splat(at.y * 0.4), col.lerp(Vec3::new(0.1, 0.105, 0.045), moss) * r.range(0.93, 1.07));
        }
    }
    for j in 0..M as u32 {
        for i in 0..N as u32 {
            let [a, b, d, e] = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)].map(|(i, j)| k + j * (N as u32 + 1) + i);
            g.idx.extend([a, b, d, a, d, e]);
        }
    }
}

/// Heap of rubble you can walk up, with slabs, timber and bent steel sticking out.
pub fn heap(city: &City, out: &mut Built, r: &mut Rng, p: Vec2, rad: f32, h: f32, col: Vec3) {
    const N: usize = 9;
    let peak = up(p, city.ground(p) + h);
    let mut ring = [[Vec3::ZERO; N]; 2];
    for i in 0..N {
        let d = Vec2::from_angle(i as f32 / N as f32 * 6.2832) * rad * r.range(0.8, 1.15);
        ring[1][i] = up(p + d, city.ground(p + d) - 0.12);
        let m = p + d * 0.55;
        ring[0][i] = up(m, city.ground(m) + h * r.range(0.45, 0.8));
    }
    for i in 0..N {
        let k = (i + 1) % N;
        // Clockwise in (x, z) seen from above is counter-clockwise in the usual sense, so go backwards.
        for q in [[peak, ring[0][k], ring[0][i]], [ring[0][i], ring[0][k], ring[1][k]], [ring[0][i], ring[1][k], ring[1][i]]] {
            out.g(Mat::Rubble).fan(&q, &q.map(|v| v.xz() / 2.0), col);
            let n = (q[1] - q[0]).cross(q[2] - q[0]);
            let g = -n.xz() / n.y;
            out.shapes.push(Shape::Tile { p: q.map(|v| v.xz()).to_vec(), c: q[0].y - g.dot(q[0].xz()), g });
        }
    }
    let on = |r: &mut Rng| {
        let (a, t) = (r.range(0.0, 6.28), r.f().sqrt());
        let q = p + Vec2::from_angle(a) * t * rad * 1.15;
        (up(q, city.ground(q) + (h * (1.0 - t)).max(0.0)), Vec2::from_angle(a), t)
    };
    for _ in 0..(rad * rad * 3.0) as i32 {
        let (c, _, t) = on(r);
        let s = r.range(0.06, 0.24) * (1.3 - t * 0.6);
        let brick = if r.chance(0.2) { Vec3::new(0.95, 0.6, 0.45) } else { Vec3::ONE };
        chunk(out.g(if r.chance(0.7) { Mat::Concrete } else { Mat::Rust }), r, c, Vec3::new(s, s * 0.6, s * 0.9), col * brick);
    }
    for _ in 0..(rad * 1.3) as i32 {
        let (c, d, _) = on(r);
        let tip = c + up(d * r.range(-0.2, 1.2) + Vec2::from_angle(r.range(0.0, 6.28)) * 0.5, r.range(0.3, 1.0)) * r.range(0.6, 1.5);
        match r.u() % 4 {
            0 => {
                // slab leaning out of the heap
                let q = Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.28), r.range(0.2, 0.8), r.range(-0.3, 0.3));
                out.g(Mat::Concrete).block(c + Vec3::Y * 0.1, Vec3::new(r.range(0.4, 0.9), 0.09, r.range(0.5, 1.1)), q, col * 0.95);
            }
            1 => out.g(Mat::Planks).bar(c, tip, 0.05, Vec3::splat(0.4)),
            _ => {
                let bend = tip + up(Vec2::from_angle(r.range(0.0, 6.28)) * 0.3, -0.15);
                out.g(Mat::Rust).bar(c, tip, 0.012, Vec3::splat(0.5));
                out.g(Mat::Rust).bar(tip, bend, 0.012, Vec3::splat(0.5));
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Auto {
    Car,
    Jeep,
    Van,
    Truck,
    Bus,
}
const RUST: Vec3 = Vec3::new(0.34, 0.17, 0.09);
/// What is left of the paint on a car.
pub fn coat(r: &mut Rng) -> Vec3 {
    const PAINT: [[f32; 3]; 10] = [[0.45, 0.08, 0.05], [0.08, 0.2, 0.38], [0.07, 0.3, 0.3], [0.2, 0.36, 0.42], [0.5, 0.34, 0.09], [0.4, 0.4, 0.38], [0.1, 0.1, 0.1], [0.12, 0.2, 0.14], [0.36, 0.28, 0.12], [0.45, 0.43, 0.38]];
    let burnt = r.chance(0.35);
    if burnt { RUST * r.range(0.5, 0.9) } else { Vec3::from(*r.pick(&PAINT)).lerp(RUST, r.range(0.0, 0.4)) }
}
/// Rusted-out vehicle, nose along +z.
pub fn vehicle(at: At, out: &mut Built, r: &mut Rng, kind: Auto) {
    let paint = coat(r);
    // half length, half width, belt height, roof height, cabin (back, front) along z
    let (l, w, belt, roof, cab) = match kind {
        Auto::Car => (2.1, 0.84, 0.88, 1.42, (-1.5f32, 0.75f32)),
        Auto::Jeep => (2.3f32, 0.95, 1.15, 1.95, (-2.15, 0.7)),
        Auto::Van => (2.5, 0.98, 1.15, 2.15, (-2.4, 1.7)),
        Auto::Truck => (3.6, 1.15, 1.25, 2.6, (1.6, 3.3)),
        Auto::Bus => (5.6, 1.25, 1.2, 3.0, (-5.5, 5.5)),
    };
    let wheel = if matches!(kind, Auto::Car) { 0.31 } else { 0.42 };
    let mut x = at.lie(Vec2::new(w, l * 0.7));
    let sunk = if r.chance(0.5) { wheel * 0.6 } else { 0.0 };
    x = x.moved(0.0, -sunk, 0.0).turned(Quat::from_rotation_z(r.range(-0.04, 0.04)));
    let (fz, bz) = (l * 0.66, -l * 0.62);
    let low = wheel * 0.9;
    let hood = if matches!(kind, Auto::Car | Auto::Jeep) { belt - 0.1 } else { belt };
    let arch = |c: f32| (0..=5).map(move |i| Vec2::new(c, wheel) + Vec2::from_angle(3.1416 * (1.0 - i as f32 / 5.0)) * wheel * 1.22);
    let mut prof = vec![Vec2::new(-l, low)];
    prof.extend(arch(bz).map(|v| v.max(Vec2::new(-l, low))));
    prof.extend(arch(fz).map(|v| v.max(Vec2::new(-l, low))));
    prof.extend([Vec2::new(l, low), Vec2::new(l * 0.99, hood - 0.18), Vec2::new(cab.1.min(l - 0.05), hood + 0.06)]);
    if kind == Auto::Truck {
        prof.extend([Vec2::new(cab.0, belt), Vec2::new(cab.0, wheel * 1.9), Vec2::new(-l, wheel * 1.9)]);
    } else {
        prof.extend([Vec2::new(cab.0, belt), Vec2::new(-l * 0.98, belt - 0.05)]);
    }
    x.prism(out.g(Mat::Rust), &prof, w, paint);
    // cabin: dark inside, posts, roof
    let dark = Vec3::splat(0.05);
    x.block(out.g(Mat::Paint), [0.0, belt + 0.01, (cab.0 + cab.1) / 2.0], [w * 0.9, 0.02, (cab.1 - cab.0) / 2.0 * 0.95], dark);
    let inset = w * 0.84;
    let slope = if matches!(kind, Auto::Car | Auto::Jeep) { 0.55 } else { 0.12 };
    let crushed = !matches!(kind, Auto::Bus) && r.chance(0.25);
    let rh = if crushed { belt + (roof - belt) * 0.45 } else { roof };
    let (rb, rf) = (cab.0 + slope * if kind == Auto::Car { 0.9 } else { 0.1 }, cab.1 - slope);
    let posts = ((rf - rb) / 1.35).ceil() as i32;
    for s in [-1.0, 1.0] {
        for i in 0..=posts {
            let t = i as f32 / posts as f32;
            x.bar(out.g(Mat::Rust), [s * w * 0.93, belt, cab.0 + (cab.1 - cab.0) * t], [s * inset, rh, rb + (rf - rb) * t], 0.035, paint);
        }
        if kind == Auto::Van {
            x.block(out.g(Mat::Rust), [s * w * 0.9, (belt + rh) / 2.0, -0.9], [0.04, (rh - belt) / 2.0, 1.5], paint);
        }
    }
    let tilt = if crushed { 0.12 } else { 0.0 };
    x.moved(0.0, rh, (rb + rf) / 2.0).turned(Quat::from_rotation_z(tilt)).block(out.g(Mat::Rust), [0.0; 3], [inset + 0.03, 0.035, (rf - rb) / 2.0 + 0.05], paint * 0.9);
    // seats
    let rows = if kind == Auto::Bus { 7 } else { 1 + (kind == Auto::Car || kind == Auto::Jeep) as i32 };
    for i in 0..rows {
        let z = cab.1 - 1.0 - i as f32 * if kind == Auto::Bus { 1.4 } else { 0.95 };
        for s in [-0.5, 0.5] {
            x.block(out.g(Mat::Paint), [s * w, belt + 0.12, z - 0.2], [w * 0.3, 0.32, 0.07], Vec3::new(0.09, 0.08, 0.07));
        }
    }
    let mut bed = None;
    if kind == Auto::Truck {
        // flatbed or box
        bed = Some(wheel * 1.9);
        if r.chance(0.5) {
            bed = Some(wheel * 1.9 + 2.2);
            x.block(out.g(Mat::Iron), [0.0, wheel * 1.9 + 1.1, (cab.0 - l) / 2.0 - 0.1], [w, 1.1, (cab.0 + l) / 2.0 - 0.15], paint.lerp(Vec3::splat(0.4), 0.5));
        } else {
            for _ in 0..6 {
                let c = x.at(r.range(-0.8, 0.8), wheel * 1.9 + 0.2, r.range(-l + 0.4, cab.0 - 0.5));
                let s = r.range(0.2, 0.4);
                chunk(out.g(Mat::Concrete), r, c, Vec3::splat(s), Vec3::splat(0.45));
            }
        }
    }
    // bumpers, lights, wheels
    for (z, c) in [(l, Vec3::splat(0.5)), (-l, Vec3::new(0.3, 0.05, 0.03))] {
        x.block(out.g(Mat::Rust), [0.0, low + 0.1, z], [w * 0.97, 0.09, 0.07], Vec3::splat(0.16));
        for s in [-0.72, 0.72] {
            x.block(out.g(Mat::Paint), [s * w, hood - 0.27, z * 0.995], [0.13, 0.06, 0.02], c * 0.5);
        }
    }
    for z in [fz, bz] {
        for s in [-1.0, 1.0] {
            if r.chance(0.72) {
                x.drum(out.g(Mat::Paint), [s * (w - 0.1), wheel, z], wheel, 0.11, Vec3::splat(0.035));
                x.drum(out.g(Mat::Rust), [s * (w - 0.08), wheel, z], wheel * 0.55, 0.115, RUST);
            }
        }
    }
    let top = at.city.ground(at.p);
    let mut solid = |z0: f32, z1: f32, h: f32| out.shapes.push(Shape::Box { at: at.xz(0.0, (z0 + z1) / 2.0), half: Vec2::new(w, (z1 - z0) / 2.0), rot: yaw_rot(at.yaw), y0: top - 0.5, y1: top + h - sunk });
    if let Some(h) = bed {
        solid(-l, cab.0, h);
        solid(cab.0, l, rh);
    } else {
        solid(-l, l, rh);
    }
}

/// Shipping container; `open` ones can be walked into from +z.
pub fn container(at: At, out: &mut Built, r: &mut Rng, h: f32, open: bool) {
    const PAINT: [[f32; 3]; 6] = [[0.34, 0.1, 0.06], [0.08, 0.16, 0.28], [0.1, 0.22, 0.15], [0.42, 0.3, 0.1], [0.4, 0.4, 0.38], [0.3, 0.15, 0.08]];
    let c = Vec3::from(*r.pick(&PAINT)) * r.range(0.6, 1.0);
    let x = at.flat(h);
    let (w, l, t) = (1.22, 3.03, 2.6);
    let y = x.o.y;
    let mut side = |cx: f32, cy: f32, cz: f32, hx: f32, hy: f32, hz: f32| {
        x.block(out.g(Mat::Iron), [cx, cy, cz], [hx, hy, hz], c);
        out.shapes.push(Shape::Box { at: at.xz(cx, cz), half: Vec2::new(hx, hz), rot: yaw_rot(at.yaw), y0: y + cy - hy, y1: y + cy + hy });
    };
    if !open {
        side(0.0, t / 2.0 - 0.2, 0.0, w, t / 2.0 + 0.2, l);
    } else {
        side(-w, t / 2.0, 0.0, 0.04, t / 2.0, l);
        side(w, t / 2.0, 0.0, 0.04, t / 2.0, l);
        side(0.0, t / 2.0, -l, w, t / 2.0, 0.04);
        side(0.0, 0.0, 0.0, w, 0.08, l);
        x.block(out.g(Mat::Iron), [0.0, t, 0.0], [w, 0.04, l], c);
        let q = [(-w, -l), (w, -l), (w, l), (-w, l)].map(|(a, b)| at.xz(a, b)).to_vec();
        out.shapes.push(Shape::Tile { p: q, c: y + t + 0.04, g: Vec2::ZERO });
        for s in [-1.0, 1.0] {
            let d = Xf { o: x.at(s * w, t / 2.0, l), ..x }.turned(yaw(s * r.range(1.2, 2.4)));
            d.block(out.g(Mat::Iron), [-s * w / 2.0, 0.0, 0.0], [w / 2.0, t / 2.0, 0.03], c * 0.9);
        }
    }
    for cx in [-w, w] {
        for cz in [-l, l] {
            x.block(out.g(Mat::Rust), [cx, t / 2.0, cz], [0.06, t / 2.0 + 0.02, 0.06], c * 0.7);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pose {
    Lying,
    Sitting,
    Curled,
}
pub fn skeleton(x: Xf, out: &mut Built, r: &mut Rng, pose: Pose) {
    let c = Vec3::new(0.5, 0.45, 0.34) * r.range(0.8, 1.1);
    let g = out.g(Mat::Paint);
    // the spine runs along local +y of `s`
    let s = match pose {
        Pose::Lying => x.moved(0.0, 0.1, 0.0).turned(Quat::from_rotation_x(-1.57)),
        Pose::Sitting => x.moved(0.0, 0.12, 0.0).turned(Quat::from_rotation_x(-0.22)),
        Pose::Curled => x.moved(0.0, 0.14, 0.0).turned(Quat::from_rotation_z(1.57)),
    };
    s.block(g, [0.0, 0.02, 0.0], [0.13, 0.07, 0.05], c * 0.9);
    s.bar(g, [0.0, 0.05, -0.03], [0.0, 0.56, -0.03], 0.02, c);
    for i in 0..5 {
        let (y, w) = (0.27 + i as f32 * 0.06, 0.13 - (i as f32 - 1.5).abs() * 0.012);
        for k in [-1.0, 1.0] {
            s.bar(g, [0.0, y, -0.04], [k * w, y - 0.02, 0.01], 0.008, c);
            s.bar(g, [k * w, y - 0.02, 0.01], [k * 0.03, y - 0.05, 0.12], 0.008, c);
        }
    }
    s.bar(g, [-0.18, 0.52, 0.0], [0.18, 0.52, 0.0], 0.014, c);
    let nod = r.range(-0.5, 0.5);
    let head = s.moved(0.0, 0.7, 0.02).turned(Quat::from_euler(EulerRot::YXZ, nod, if pose == Pose::Sitting { 0.5 } else { 0.1 }, nod * 0.6));
    boulder(g, &mut Rng(77), head.at(0.0, 0.02, -0.01), Vec3::new(0.1, 0.115, 0.115), c * 1.1);
    head.block(g, [0.0, -0.09, 0.055], [0.05, 0.03, 0.04], c);
    for k in [-1.0, 1.0] {
        head.block(g, [k * 0.04, 0.01, 0.09], [0.022, 0.02, 0.02], Vec3::splat(0.01));
    }
    for k in [-1.0f32, 1.0] {
        // arms
        let a = r.range(0.1, 0.5);
        let (sh, el) = ([k * 0.18, 0.52, 0.0], [k * (0.2 + a * 0.3), 0.26, 0.04]);
        let hand = if pose == Pose::Lying { [k * (0.2 + a * 0.6), 0.02 + a * 0.6, 0.03] } else { [k * 0.12, 0.08, 0.24] };
        s.bar(g, sh, el, 0.016, c);
        s.bar(g, el, hand, 0.013, c);
        s.block(g, hand, [0.03, 0.04, 0.012], c);
        // legs
        let sp = r.range(0.02, 0.16);
        let (hip, knee, foot) = match pose {
            Pose::Lying => ([k * 0.09, 0.0, 0.0], [k * (0.11 + sp), -0.42, 0.03], [k * (0.1 + sp * 1.6), -0.84, 0.0]),
            Pose::Sitting => ([k * 0.09, 0.0, 0.0], [k * (0.12 + sp), 0.05, 0.43], [k * (0.12 + sp), -0.06, 0.85]),
            Pose::Curled => ([k * 0.07, 0.0, 0.0], [k * 0.07, 0.12, 0.4], [k * 0.07, -0.24, 0.22]),
        };
        s.bar(g, hip, knee, 0.02, c);
        s.bar(g, knee, foot, 0.016, c);
        s.block(g, foot, [0.03, 0.03, 0.06], c);
    }
}

/// Open steel lattice mast.
pub fn mast(out: &mut Built, foot: Vec3, top: Vec3, w: f32, col: Vec3) {
    let n = (foot.distance(top) / (w * 1.6)).ceil() as i32;
    let q = Quat::from_rotation_arc(Vec3::Y, (top - foot).normalize());
    let k = |i: i32, c: usize| foot.lerp(top, i as f32 / n as f32) + q * Vec3::new([-1.0, 1.0, 1.0, -1.0][c], 0.0, [-1.0, -1.0, 1.0, 1.0][c]) * w / 2.0;
    let g = out.g(Mat::Rust);
    for c in 0..4 {
        g.bar(k(0, c), k(n, c), w * 0.045, col);
        for i in 0..n {
            g.bar(k(i, c), k(i + 1, (c + 1) % 4), w * 0.025, col);
            g.bar(k(i, c), k(i, (c + 1) % 4), w * 0.025, col);
        }
    }
}

/// Boat hull, bow along +z. Returns deck height above the keel.
pub fn hull(x: Xf, out: &mut Built, l: f32, col: Vec3) -> f32 {
    let (n, w, d) = (12, l * 0.15, l * 0.17);
    // half-breadth and sheer along the length
    let sec = |i: i32| {
        let t = i as f32 / n as f32;
        let b = if t < 0.55 { 0.86 + 0.25 * t } else { (1.0 - ((t - 0.55) / 0.45).powf(2.2)).max(0.02) };
        (t * l * 2.0 - l, b * w, d * (1.0 + 0.45 * t * t), b)
    };
    for i in 0..n {
        let ((z0, w0, h0, b0), (z1, w1, h1, b1)) = (sec(i), sec(i + 1));
        for s in [-1.0f32, 1.0] {
            let strip = |g: &mut Geo, lo: (f32, f32), hi: (f32, f32), c: Vec3| {
                // (fraction of breadth, fraction of height)
                let q = [x.at(s * w0 * lo.0, h0 * lo.1, z0), x.at(s * w1 * lo.0, h1 * lo.1, z1), x.at(s * w1 * hi.0, h1 * hi.1, z1), x.at(s * w0 * hi.0, h0 * hi.1, z0)];
                let q = if s > 0.0 { [q[1], q[0], q[3], q[2]] } else { q };
                g.face(q[0], q[1], q[2], q[3], c);
                g.face(q[1], q[0], q[3], q[2], c * 0.6);
            };
            strip(out.g(Mat::Rust), (0.05, 0.0), (0.75, 0.3), Vec3::new(0.3, 0.1, 0.06));
            strip(out.g(Mat::Rust), (0.75, 0.3), (0.95, 0.62), Vec3::new(0.3, 0.12, 0.07).lerp(col, 0.4));
            strip(out.g(Mat::Iron), (0.95, 0.62), (1.0, 1.25), col);
            let (a, b) = (x.at(s * w0, h0, z0).xz(), x.at(s * w1, h1, z1).xz());
            out.shapes.push(Shape::Wall { a, b, y0: x.o.y - 1.0, y1: x.at(0.0, h0 * 1.25, z0).y });
        }
        let _ = (b0, b1);
        let q = [x.at(-w0, h0 * 0.95, z0), x.at(w0, h0 * 0.95, z0), x.at(w1, h1 * 0.95, z1), x.at(-w1, h1 * 0.95, z1)];
        out.g(Mat::Planks).face(q[1], q[0], q[3], q[2], Vec3::splat(0.35));
    }
    let (z, w, h, _) = sec(0);
    let q = [x.at(-w * 0.8, 0.0, z), x.at(w * 0.8, 0.0, z), x.at(w, h * 1.25, z), x.at(-w, h * 1.25, z)];
    out.g(Mat::Rust).face(q[1], q[0], q[3], q[2], col * 0.7);
    out.g(Mat::Rust).face(q[0], q[1], q[2], q[3], col * 0.7);
    d
}

/// Jagged crack across a surface. `u`, `v` span it; the path wanders from `o` along `dir`.
pub fn crack(g: &mut Geo, r: &mut Rng, o: Vec3, u: Vec3, v: Vec3, dir: Vec2, len: f32, w: f32) {
    let n = (len / 0.16).ceil() as i32;
    let (mut p, mut d) = (Vec2::ZERO, dir.normalize());
    let at = |p: Vec2| o + u * p.x + v * p.y;
    for i in 0..n {
        let k = w * (1.0 - i as f32 / n as f32);
        let k2 = w * (1.0 - (i + 1) as f32 / n as f32);
        d = (Vec2::from_angle(r.range(-0.75, 0.75)).rotate(d) + dir.normalize() * 0.5).normalize();
        let q = p + d * 0.16;
        let s = d.perp();
        g.fan(&[at(p - s * k), at(q - s * k2), at(q + s * k2), at(p + s * k)], &[Vec2::ZERO; 4], Vec3::splat(0.02));
        if i > 1 && k > 0.008 && r.chance(0.16) {
            let fork = Vec2::from_angle(if r.chance(0.5) { 0.9 } else { -0.9 }).rotate(d);
            crack(g, r, at(p), u, v, fork, len * 0.35, k * 0.6);
        }
        p = q;
    }
}

/// Strokes on a 4 x 6 grid; every pair of digits is a point.
fn glyph(c: char) -> &'static str {
    match c {
        'A' => "002640 1232",
        'Á' => "002640 1232 2738",
        'B' => "00063645443303 3342413000",
        'C' => "4536160501103041",
        'D' => "00062644422000",
        'Ð' => "00062644422000 0323",
        'E' => "46060040 0333",
        'É' => "46060040 0333 2738",
        'F' => "460600 0333",
        'G' => "45361605011030414323",
        'H' => "0006 4046 0343",
        'I' => "2026",
        'Í' => "2026 2738",
        'J' => "4641301001",
        'K' => "0006 460340",
        'L' => "060040",
        'M' => "0006234640",
        'N' => "00064046",
        'O' | '0' => "103041453616050110",
        'Ó' => "103041453616050110 2738",
        'Ö' => "103041453616050110 1718 3738",
        'P' => "00063645443303",
        'Q' => "103041453616050110 2240",
        'R' => "00063645443303 2340",
        'S' => "453616050413334241301001",
        'T' => "0646 2620",
        'U' => "060110304146",
        'Ú' => "060110304146 2738",
        'V' => "062046",
        'W' => "0610233046",
        'X' => "0046 0640",
        'Y' => "062346 2320",
        'Ý' => "062346 2320 2738",
        'Z' => "06460040",
        'Þ' => "0006 053544423101",
        'Æ' => "002646 262040 1343",
        '1' => "152620",
        '2' => "051636454400 0040",
        '3' => "05163645443323 334241301001",
        '4' => "30360242",
        '5' => "4606033342413010",
        '6' => "36160501103041423303",
        '7' => "064620",
        '8' => "133344453616050413020110304142 4233",
        '9' => "103041453616050413 1343",
        '-' => "0343",
        '.' => "2021",
        '+' => "0343 2125",
        '\'' => "2624",
        '!' => "2622 2120",
        '?' => "05163645332322 2120",
        '>' => "0343 254321",
        '<' => "0343 250321",
        '|' => "2026",
        'ᛉ' => "2026 062346",
        'ᚦ' => "1016 153311",
        'ᛟ' => "0033261340",
        'ᚺ' => "0006 4046 0442",
        _ => "",
    }
}
#[cfg(test)]
pub fn can_paint(c: char) -> bool {
    c == ' ' || !glyph(c).is_empty()
}
/// Paint words on a surface: `o` is the top left, `u` runs right, `v` up. Long lines wrap at `wide`.
/// Returns the height used.
#[allow(clippy::too_many_arguments)]
pub fn write(g: &mut Geo, r: &mut Rng, text: &str, o: Vec3, u: Vec3, v: Vec3, size: f32, wide: f32, col: Vec3) -> f32 {
    let s = size / 6.0;
    let mut lines = vec![String::new()];
    for w in text.split(' ') {
        let l = lines.last_mut().unwrap();
        if !l.is_empty() && (l.chars().count() + 1 + w.chars().count()) as f32 * 5.6 * s > wide {
            lines.push(w.into());
        } else {
            if !l.is_empty() {
                l.push(' ');
            }
            l.push_str(w);
        }
    }
    for (n, l) in lines.iter().enumerate() {
        let slant = r.range(-0.03, 0.03);
        for (i, c) in l.chars().enumerate() {
            let base = Vec2::new(i as f32 * 5.6 * s, -(n as f32 + 1.0) * size * 1.4 + i as f32 * 5.6 * s * slant + r.range(-0.04, 0.04) * size);
            for stroke in glyph(c).split(' ') {
                let b = stroke.as_bytes();
                let p: Vec<Vec2> = b.chunks_exact(2).map(|k| base + Vec2::new((k[0] - 48) as f32 + r.range(-0.2, 0.2), (k[1] - 48) as f32 + r.range(-0.2, 0.2)) * s).collect();
                for w in p.windows(2) {
                    let d = (w[1] - w[0]).normalize_or_zero() * s * 0.55;
                    let k = d.perp();
                    let at = |p: Vec2| o + u * p.x + v * p.y;
                    g.fan(&[at(w[0] - d - k), at(w[1] + d - k), at(w[1] + d + k), at(w[0] - d + k)], &[Vec2::ZERO; 4], col);
                }
                // runs
                if r.chance(0.12) && !p.is_empty() {
                    let (a, l) = (p[0], r.range(0.5, 2.5) * s);
                    let at = |p: Vec2| o + u * p.x + v * p.y;
                    g.fan(&[at(a + Vec2::new(-0.12 * s, 0.0)), at(a + Vec2::new(-0.06 * s, -l)), at(a + Vec2::new(0.06 * s, -l)), at(a + Vec2::new(0.12 * s, 0.0))], &[Vec2::ZERO; 4], col);
                }
            }
        }
    }
    lines.len() as f32 * size * 1.4
}
