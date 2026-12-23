//! Hand-modelled landmarks that a footprint alone can't describe.
use crate::blast::Blast;
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::kit::*;
use crate::prelude::*;

/// The roofs of the church.
const DARK: Vec3 = Vec3::new(0.085, 0.085, 0.09);
/// A flat piece that faces away from `inner`.
fn skin(g: &mut Geo, p: &[Vec3], inner: Vec3, c: Vec3) {
    let mut p = p.to_vec();
    if (p[1] - p[0]).cross(p[2] - p[0]).dot(p[0] - inner) < 0.0 {
        p.reverse();
    }
    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
    let u = Vec3::Y.cross(n).try_normalize().unwrap_or(Vec3::X);
    let uv: Vec<Vec2> = p.iter().map(|q| Vec2::new(q.dot(u), q.dot(u.cross(n))) / 2.0).collect();
    g.fan(&p, &uv, c);
}

/// Hallgrímskirkja, placed on its real footprint: 75 m concrete tower with a spire, hollow nave behind it.
/// Survivors live in the nave. Local frame: +s right, +t from the front door towards the altar.
pub struct Church {
    pub front: Vec2,
    pub axis: Vec2,
    pub y: f32,
}
impl Church {
    pub fn new(city: &City) -> Church {
        let front = v(&[267.9, -167.0]);
        let axis = Vec2::new(0.517, 0.856).normalize();
        let y = (0..14).flat_map(|i| (-2..=2).map(move |j| (i, j))).map(|(i, j)| city.ground(front + axis * i as f32 * 5.0 + axis.perp() * j as f32 * 5.0)).fold(0.0, f32::max) + 0.1;
        Church { front, axis, y }
    }
    pub fn at(&self, s: f32, t: f32) -> Vec2 {
        self.front + self.axis.perp() * s + self.axis * t
    }
    pub fn build(&self, city: &City, out: &mut Built) {
        let yaw = self.axis.x.atan2(self.axis.y);
        let c = Vec3::new(0.62, 0.6, 0.56);
        let y = self.y;
        let col = |out: &mut Built, s: f32, t: f32, hs: f32, ht: f32, lo: f32, hi: f32, c: Vec3| {
            out.solid(Mat::Concrete, up(self.at(s, t), y + (lo + hi) / 2.0), Vec3::new(hs, (hi - lo) / 2.0, ht), yaw, c);
        };
        // Stepped basalt-column wings, sweeping up to the tower. The blast came from the right-hand
        // side as you face the door... and took the tops off a few.
        let mut r = Rng::new(1845);
        for k in 0..13 {
            let s = 6.0 + k as f32 * 1.55;
            let high = |k: f32| 6.0 + 44.0 * (-k / 3.6).exp();
            let h = high(k as f32);
            for side in [-1.0, 1.0] {
                let hurt = if side < 0.0 && k > 1 && r.chance(0.45) { r.range(0.45, 0.8) } else { 1.0 };
                let (t, shade) = (3.2 + k as f32 * 0.35, r.range(0.9, 1.05));
                // Further down a dark roof runs along the curve, where it still holds.
                let roofed = k > 3 && hurt == 1.0;
                let (from, to) = (high(k as f32 - 0.5), high(k as f32 + 0.5));
                col(out, s * side, t, 0.74, 2.5, -5.0, if roofed { to } else { h * hurt }, c * shade);
                if roofed {
                    let p = |a: f32, b: f32, h: f32| up(self.at((s + a * 0.775) * side, t + b * 2.5), y + h);
                    let inner = up(self.at(s * side, t), y + to - 1.0);
                    skin(out.g(Mat::Iron), &[p(-1.0, -1.0, from), p(-1.0, 1.0, from), p(1.0, 1.0, to), p(1.0, -1.0, to)], inner, DARK);
                    for b in [-1.0, 1.0] {
                        skin(out.g(Mat::Concrete), &[p(-1.0, b, to), p(1.0, b, to), p(-1.0, b, from)], inner, c * shade);
                    }
                }
            }
        }
        // Tower: a square shaft, open at the base for the door, and a slender spire above the belfry.
        for side in [-1.0, 1.0] {
            col(out, 3.4 * side, 3.6, 2.0, 3.6, -5.0, 48.0, c);
            col(out, 5.0 * side, 3.6, 0.5, 2.4, -5.0, 44.0, c * 0.92);
        }
        col(out, 0.0, 3.6, 1.5, 3.3, 7.0, 48.0, c * 0.96);
        // Half width at each height; it is as deep as it is wide in the end.
        const SPIRE: [(f32, f32); 6] = [(48.0, 1.0), (53.0, 0.82), (58.0, 0.62), (64.0, 0.38), (69.0, 0.18), (72.3, 0.05)];
        let hub = |h: f32| up(self.at(0.0, 3.6), y + h);
        let corner = |(h, k): (f32, f32), i: usize| {
            let (a, b) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i % 4];
            up(self.at(a * 5.2 * k, 3.6 + b * 3.6 * k.max(0.05)), y + h)
        };
        for w in SPIRE.windows(2) {
            for i in 0..4 {
                skin(out.g(Mat::Concrete), &[corner(w[0], i), corner(w[0], i + 1), corner(w[1], i + 1), corner(w[1], i)], hub(w[0].0), c * 0.95);
            }
        }
        for i in 0..4 {
            // Columns climb each side of the spire, until it has no room for them.
            let (a, b) = (corner(SPIRE[0], i), corner(SPIRE[0], i + 1));
            let away = ((a + b) / 2.0 - hub(48.0)).normalize();
            for k in 0..7 {
                let x = (k as f32 - 3.0) / 3.0;
                let foot = a.lerp(b, 0.5 + x * 0.47);
                let mut last = foot - Vec3::Y * 9.0;
                out.g(Mat::Concrete).bar(last, foot, 0.2, c * 0.9);
                last = foot;
                for p in SPIRE[1..].iter().filter(|p| p.1 >= x.abs() * 0.94 - 0.02 && p.1 > 0.1) {
                    let (l, m) = (corner(*p, i), corner(*p, i + 1));
                    let next = (l + m) / 2.0 + (b - a) * x * 0.47;
                    out.g(Mat::Concrete).bar(last, next, 0.2, c * 0.9);
                    last = next;
                }
                // Each ends in a tip that stands clear of the slope.
                out.g(Mat::Concrete).bar(last, last + Vec3::Y * 1.6, 0.17, c * 0.85);
            }
            // The belfry, open to all sides, and a clock under it.
            for k in [-1.0, 0.0, 1.0] {
                let m = (a + b) / 2.0 + (b - a) * k * 0.157 + away * 0.06;
                let u = (b - a).normalize() * 0.36;
                skin(out.g(Mat::Gloss), &[m - u - Vec3::Y * 5.5, m + u - Vec3::Y * 5.5, m + u - Vec3::Y * 0.6, m + Vec3::Y * 0.2, m - u - Vec3::Y * 0.6], hub(44.0), Vec3::splat(0.02));
            }
            let m = (a + b) / 2.0 - Vec3::Y * 8.5 + away * if i % 2 == 0 { 0.08 } else { 0.38 };
            let ring: Vec<Vec3> = (0..12).map(|k| Vec2::from_angle(k as f32 * 0.5236)).map(|d| m + (b - a).normalize() * d.x * 1.25 + Vec3::Y * d.y * 1.25).collect();
            skin(out.g(Mat::Gloss), &ring, hub(39.5), Vec3::splat(0.03));
            for (x, h) in [(0.75, 0.35), (-0.1, 1.05)] {
                let from = m + away * 0.04;
                out.g(Mat::Steel).bar(from, from + (b - a).normalize() * x + Vec3::Y * h, 0.05, Vec3::splat(0.6));
            }
        }
        out.g(Mat::Steel).bar(hub(72.0), hub(75.0), 0.11, Vec3::splat(0.6));
        let arm = up(self.axis.perp() * 0.75, 0.0);
        out.g(Mat::Steel).bar(hub(74.1) - arm, hub(74.1) + arm, 0.11, Vec3::splat(0.6));
        // Nave: buttressed walls with tall narrow windows.
        let (w, t0, t1, wall) = (10.0, 6.0, 58.0, 15.0);
        let bays = 13;
        for side in [-1.0, 1.0] {
            for b in 0..bays {
                let t = t0 + (t1 - t0) * (b as f32 + 0.5) / bays as f32;
                let half = (t1 - t0) / bays as f32 / 2.0;
                let hole = side < 0.0 && (b == 5 || b == 6);
                col(out, w * side, t - half + 0.75, 0.35, 0.75, -5.0, if hole { 5.0 } else { wall }, c * 0.95);
                col(out, w * side, t + half - 0.75, 0.35, 0.75, -5.0, if hole { 7.0 } else { wall }, c * 0.95);
                col(out, w * side, t, 0.35, half, -5.0, 2.6, c * 0.95);
                if !hole {
                    col(out, w * side, t, 0.35, half, 12.5, wall, c * 0.95);
                }
                col(out, (w + 0.9) * side, t + half, 0.6, 0.35, -5.0, wall - 4.0, c * 0.85);
            }
        }
        // front wall beside the tower, and the apse
        for side in [-1.0, 1.0] {
            col(out, 7.7 * side, t0, 2.4, 0.35, -5.0, wall, c * 0.9);
        }
        for k in 0..9 {
            let a = std::f32::consts::PI * k as f32 / 8.0;
            let p = Vec2::new(a.cos() * w, t1 + a.sin() * 7.5);
            col(out, p.x, p.y, if k % 2 == 0 { 1.7 } else { 1.9 }, 0.9, if k % 2 == 1 { 11.0 } else { -5.0 }, wall, c * 0.95);
            col(out, p.x, p.y, 2.0, 0.6, -5.0, if k % 2 == 1 { 6.0 } else { 2.6 }, c * 0.95);
        }
        // Behind the nave a gable rises in steps, and behind that a pointed dome over the choir.
        for k in 0..13 {
            let s = (k as f32 - 6.0) * 1.6;
            col(out, s, t1, 0.8, 0.4, wall - 0.3, 25.0 - s.abs() * 0.8, c * if k % 2 == 0 { 0.95 } else { 0.88 });
        }
        const DOME: [(f32, f32, f32); 10] = [(10.4, 7.9, 15.0), (6.0, 5.2, 16.6), (6.0, 5.2, 20.0), (6.3, 5.45, 20.2), (6.2, 5.35, 22.0), (5.5, 4.75, 24.6), (4.2, 3.6, 27.0), (2.5, 2.15, 29.0), (1.0, 0.85, 30.3), (0.05, 0.05, 31.8)];
        let round = |(s, t, h): (f32, f32, f32), i: usize| {
            let d = Vec2::from_angle(i as f32 / 20.0 * std::f32::consts::TAU);
            up(self.at(d.x * s, t1 + 2.0 * (1.0 - s / 12.0) + d.y * t), y + h)
        };
        for (k, w) in DOME.windows(2).enumerate() {
            for i in 0..20 {
                // The lowest ring only goes round the back, where the nave has no roof.
                if k == 0 && i >= 10 {
                    continue;
                }
                let q = [round(w[0], i), round(w[0], i + 1), round(w[1], i + 1), round(w[1], i)];
                let hub = up(self.at(0.0, t1 + 1.5), y + w[0].2.min(w[1].2) - 1.0);
                skin(out.g(Mat::Concrete), &q, hub, c * if k == 0 { 0.6 } else if i % 2 == 0 { 0.92 } else { 0.86 });
                skin(out.g(Mat::Concrete), &q, hub + (q[0] - hub) * 3.0 + Vec3::Y * 40.0, c * 0.4);
            }
        }
        // Floor (two overlapping slabs), pitched roof with holes.
        let floor = [self.at(-w, 0.0), self.at(w, 0.0), self.at(w, t1 + 7.0), self.at(-w, t1 + 7.0)];
        out.g(Mat::Floor).poly(&floor, |_| y, true, Vec3::splat(0.7));
        out.shapes.push(Shape::Tile { p: floor.to_vec(), c: y, g: Vec2::ZERO });
        for side in [-1.0f32, 1.0] {
            for b in 0..bays {
                if side < 0.0 && (4..8).contains(&b) || side > 0.0 && b == 9 {
                    continue;
                }
                let (a, z) = (t0 + (t1 - t0) * b as f32 / bays as f32, t0 + (t1 - t0) * (b + 1) as f32 / bays as f32);
                let q = [up(self.at(w * 1.05 * side, a), y + wall), up(self.at(w * 1.05 * side, z), y + wall), up(self.at(0.0, z), y + 23.0), up(self.at(0.0, a), y + 23.0)];
                let q = if side > 0.0 { q } else { [q[1], q[0], q[3], q[2]] };
                out.g(Mat::Iron).face(q[0], q[1], q[2], q[3], DARK);
                out.g(Mat::Concrete).face(q[1], q[0], q[3], q[2], c * 0.5);
            }
        }
        for b in 0..=bays {
            // rib arches
            let t = t0 + (t1 - t0) * b as f32 / bays as f32;
            for side in [-1.0, 1.0] {
                out.g(Mat::Concrete).bar(up(self.at(w * side, t), y + 9.0), up(self.at(w * 0.55 * side, t), y + 17.0), 0.22, c * 0.8);
                out.g(Mat::Concrete).bar(up(self.at(w * 0.55 * side, t), y + 17.0), up(self.at(0.0, t), y + 22.5), 0.22, c * 0.8);
            }
        }
        // front steps
        let drop = y - city.ground(self.at(0.0, -7.0));
        let g = self.axis * drop / 7.0;
        let ramp = [self.at(-9.0, -7.0), self.at(9.0, -7.0), self.at(9.0, 0.2), self.at(-9.0, 0.2)];
        let c0 = y - g.dot(self.at(0.0, 0.0));
        out.g(Mat::Concrete).poly(&ramp, |p| (c0 + g.dot(p)).min(y), true, Vec3::splat(0.6));
        out.shapes.push(Shape::Tile { p: ramp.to_vec(), c: c0, g });
        // pews
        for row in 0..7 {
            for side in [-1.0, 1.0] {
                if (row * 3 + (side > 0.0) as i32) % 5 == 0 {
                    continue;
                }
                let (s, t) = (4.6 * side, 16.0 + row as f32 * 2.2);
                out.solid(Mat::Planks, up(self.at(s, t), y + 0.24), Vec3::new(2.4, 0.24, 0.22), yaw, Vec3::splat(0.6));
                out.g(Mat::Planks).block(up(self.at(s, t - 0.26), y + 0.5), Vec3::new(2.4, 0.5, 0.04), Quat::from_rotation_y(yaw), Vec3::splat(0.55));
            }
        }
        let prop = |id: u64, model, s: f32, t: f32, turn: f32, kind| Prop { id: (1 << 40) + id, model, scale: 1.0, pos: up(self.at(s, t), y), yaw: yaw + turn, kind, usage: "home".into() };
        out.props.extend([
            prop(1, "workbench", 8.6, 38.0, 1.57, PropKind::Bench),
            prop(2, "sofa", -8.9, 36.0, -1.57, PropKind::Scenery),
            prop(3, "table", 0.0, 51.0, 0.0, PropKind::Scenery),
            prop(4, "barrel", 2.6, 44.0, 0.0, PropKind::Scenery),
            prop(5, "cabinet", 9.0, 46.0, 1.57, PropKind::Container),
            prop(6, "military_crate", -8.6, 42.0, -1.57, PropKind::Container),
            prop(7, "armchair", -6.0, 47.0, -2.2, PropKind::Scenery),
            prop(8, "fire_pit", -2.6, 46.0, 0.0, PropKind::Scenery),
        ]);
        let fire = up(self.at(-2.6, 46.0), y);
        for i in 0..9 {
            let d = up(Vec2::from_angle(i as f32 * 2.4) * 0.25, 0.1);
            crate::kit::chunk(out.g(Mat::Glow), &mut r, fire + d, Vec3::splat(0.07), Vec3::new(1.0, 0.24, 0.03));
        }
        out.lights.push((fire + Vec3::Y * 0.9, srgb(1.0, 0.6, 0.28), 110_000.0));
    }
}

/// Sólfar, the steel dream-boat on the shore: a keel, curved ribs and raised prows.
pub fn sun_voyager(city: &City, out: &mut Built) {
    let p = city.place("Sólfar");
    let dir = Vec2::new(0.55, -0.83).normalize(); // pointing out to sea
    let y = city.ground(p) + 0.2;
    let c = Vec3::splat(0.75);
    out.solid(Mat::Concrete, up(p, y - 0.4), Vec3::new(5.0, 0.6, 5.0), 0.0, Vec3::splat(0.5));
    let at = |t: f32, s: f32, h: f32| up(p + dir * t + dir.perp() * s, y + h);
    let keel = |t: f32| 1.2 + (t / 9.0).powi(2) * 3.2;
    for i in -9..9 {
        let t = i as f32;
        out.g(Mat::Rust).bar(at(t, 0.0, keel(t)), at(t + 1.0, 0.0, keel(t + 1.0)), 0.16, c);
        for side in [-1.0, 1.0] {
            let w = 3.2 * (1.0 - (t / 10.5).powi(2)).max(0.05);
            out.g(Mat::Rust).bar(at(t, 0.0, keel(t)), at(t, w * 0.7 * side, keel(t) + 0.6), 0.07, c);
            out.g(Mat::Rust).bar(at(t, w * 0.7 * side, keel(t) + 0.6), at(t, w * side, keel(t) + 2.3), 0.07, c);
        }
    }
    for (t, h) in [(8.5, 6.8), (-8.5, 6.0), (3.0, 6.4), (-3.0, 6.0)] {
        out.g(Mat::Rust).bar(at(t, 0.0, keel(t)), at(t * 1.08, 0.0, h), 0.11, c);
    }
    for t in [-3.0, 0.0, 3.0] {
        out.solid(Mat::Rust, at(t, 0.0, 0.6), Vec3::new(0.2, 0.8, 0.2), 0.0, c);
    }
}

/// The little eight-sided kiosk on Lækjartorg: white boards under a red roof in two tiers.
pub fn kiosk(city: &City, out: &mut Built) {
    let p = kiosk_at(city);
    let y = city.ground(p) + 0.1;
    let (white, red) = (Vec3::new(0.95, 0.93, 0.87), Vec3::new(0.34, 0.06, 0.04));
    let at = |i: usize, r: f32, h: f32| up(p + Vec2::from_angle(i as f32 * 0.7854 + 0.3) * r, y + h);
    out.solid(Mat::Concrete, up(p, y - 0.4), Vec3::new(2.0, 0.42, 2.0), 0.0, Vec3::splat(0.4));
    for i in 0..8 {
        let (a, b) = (at(i, 1.9, 0.0), at(i + 1, 1.9, 0.0));
        out.g(Mat::Planks).bar(a, a + Vec3::Y * 2.7, 0.08, white);
        if i != 2 {
            // boarded to the counter, open above it
            for (h0, h1) in [(0.0, 1.0), (2.2, 2.7)] {
                let (u, v) = (Vec3::Y * h0, Vec3::Y * h1);
                out.g(Mat::Planks).face(b + u, a + u, a + v, b + v, white);
                out.g(Mat::Planks).face(a + u, b + u, b + v, a + v, white * 0.6);
            }
            out.g(Mat::Planks).bar(a.lerp(b, 0.5) + Vec3::Y, a.lerp(b, 0.5) + Vec3::Y * 2.2, 0.03, white);
            out.shapes.push(Shape::Wall { a: a.xz(), b: b.xz(), y0: y - 1.0, y1: y + 2.7 });
        }
        for (r0, h0, r1, h1, m, c) in [(2.6, 2.55, 1.05, 3.5, Mat::Iron, red), (0.95, 3.5, 0.95, 4.05, Mat::Planks, white), (1.35, 3.95, 0.0, 5.0, Mat::Iron, red)] {
            let q = [at(i + 1, r0, h0), at(i, r0, h0), at(i, r1, h1), at(i + 1, r1, h1)];
            out.g(m).face(q[0], q[1], q[2], q[3], c);
            out.g(m).face(q[1], q[0], q[3], q[2], c * 0.5);
        }
    }
    out.g(Mat::Rust).bar(up(p, y + 4.9), up(p, y + 5.7), 0.04, Vec3::splat(0.4));
}
pub fn kiosk_at(city: &City) -> Vec2 {
    let p = city.place("Lækjartorg");
    (0..400).map(|i| p + Vec2::from_angle(i as f32 * 2.4) * (i as f32).sqrt() * 1.5).find(|q| (0..9).all(|k| city.building_at(*q + Vec2::from_angle(k as f32 * 0.785) * 5.5 * (k < 8) as i32 as f32).is_none())).unwrap_or(p)
}

/// What Alþingishúsið has besides four walls: the round hall of glass at the back, the balcony over the door
/// and the king's crown over the eaves.
pub fn parliament(city: &City, out: &mut Built) {
    let b = &city.buildings[city.named("Alþingishúsið")];
    let (a, c) = (v(&[-356.77, 367.01]), v(&[-384.22, 376.07]));
    let (mid, u) = (a.lerp(c, 0.5), (c - a).normalize());
    let n = -u.perp() * (b.centre - mid).dot(-u.perp()).signum() * -1.0;
    let (yaw, y, eaves, stone) = (-u.to_angle(), b.base + 0.12, b.base + 0.12 + b.levels as f32 * STOREY, Vec3::new(0.12, 0.115, 0.105));
    let at = |out: &mut Built, x: f32, far: f32, h: f32, half: Vec3| out.solid(Mat::Concrete, up(mid + u * x + n * far, h), half, yaw, stone);
    at(out, 0.0, 0.6, y + STOREY + 0.02, Vec3::new(1.7, 0.1, 0.6));
    for x in [-1.3, 1.3] {
        at(out, x, 0.3, y + STOREY - 0.35, Vec3::new(0.14, 0.27, 0.3));
    }
    for i in 0..9 {
        at(out, -1.6 + i as f32 * 0.4, 1.12, y + STOREY + 0.5, Vec3::new(0.06, 0.4, 0.06));
    }
    at(out, 0.0, 1.12, y + STOREY + 0.95, Vec3::new(1.7, 0.06, 0.09));
    // The gable with the crown.
    at(out, 0.0, -0.1, eaves + 0.6, Vec3::new(1.5, 0.6, 0.25));
    at(out, 0.0, -0.1, eaves + 1.35, Vec3::new(1.0, 0.15, 0.3));
    let top = up(mid - n * 0.1, eaves + 1.5);
    let ring = |i: i32, r: f32, h: f32| top + up(Vec2::from_angle(i as f32 * 0.7854) * r, h);
    for i in 0..8 {
        out.g(Mat::Concrete).bar(ring(i, 0.42, 0.1), ring(i + 1, 0.42, 0.1), 0.1, stone * 1.3);
        out.g(Mat::Concrete).bar(ring(i, 0.42, 0.1), ring(i, 0.5, 0.5), 0.05, stone * 1.3);
        out.g(Mat::Concrete).bar(ring(i, 0.5, 0.5), top + Vec3::Y * 0.85, 0.05, stone * 1.3);
    }
    out.g(Mat::Concrete).block(top + Vec3::Y * 1.0, Vec3::new(0.05, 0.16, 0.05), Quat::IDENTITY, stone * 1.3);
    // The hall.
    let (o, r, high) = (v(&[-377.4, 351.4]), 3.9, 5.6);
    let at = |i: i32, r: f32, h: f32| up(o + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0) * r, y + h);
    let (white, copper) = (Vec3::new(0.55, 0.54, 0.5), Vec3::new(0.2, 0.36, 0.3));
    for i in 0..16 {
        let (p, q) = (at(i, r, 0.0), at(i + 1, r, 0.0));
        for (m, h0, h1, c) in [(Mat::Plaster, -1.2, 0.8, white), (Mat::Gloss, 0.8, 4.6, Vec3::splat(0.02)), (Mat::Plaster, 4.6, high, white)] {
            let (h0, h1) = (Vec3::Y * h0, Vec3::Y * h1);
            out.g(m).face(q + h0, p + h0, p + h1, q + h1, c);
        }
        out.g(Mat::Plaster).bar(p + Vec3::Y * 0.8, p + Vec3::Y * 4.6, 0.12, white);
        out.g(Mat::Plaster).bar(at(i, r + 0.15, high), at(i + 1, r + 0.15, high), 0.14, white);
        out.shapes.push(Shape::Wall { a: p.xz(), b: q.xz(), y0: y - 1.2, y1: y + high });
        for k in 0..5 {
            let ring = |k: i32| { let t = k as f32 * std::f32::consts::FRAC_PI_2 / 5.0; (r * t.cos(), high + 1.9 * t.sin()) };
            let ((r0, h0), (r1, h1)) = (ring(k), ring(k + 1));
            out.g(Mat::Iron).face(at(i + 1, r0, h0), at(i, r0, h0), at(i, r1.max(0.02), h1), at(i + 1, r1.max(0.02), h1), copper);
        }
    }
}
/// The tower of Dómkirkjan, astride the ridge over the front door: a white box with clocks under a green roof.
pub fn cathedral(city: &City, out: &mut Built) {
    let b = &city.buildings[city.named("Dómkirkjan")];
    let (o, u) = (v(&[-340.6, 355.6]), (v(&[-342.7, 357.6]) - v(&[-338.0, 356.5])).normalize());
    let (w, yaw) = (u.perp(), -u.to_angle());
    let (lo, hi, half) = (b.base + b.levels as f32 * STOREY, b.base + b.levels as f32 * STOREY + 6.4, Vec2::new(2.3, 2.3));
    let (cream, white, copper) = (Vec3::new(0.62, 0.55, 0.36), Vec3::splat(0.65), Vec3::new(0.2, 0.36, 0.3));
    out.solid(Mat::Plaster, up(o, (lo + hi) / 2.0), Vec3::new(half.x, (hi - lo) / 2.0, half.y), yaw, cream);
    let q = Quat::from_rotation_y(yaw);
    out.g(Mat::Concrete).block(up(o, hi), Vec3::new(half.x + 0.3, 0.15, half.y + 0.3), q, white);
    out.g(Mat::Concrete).block(up(o, lo + 3.6), Vec3::new(half.x + 0.12, 0.1, half.y + 0.12), q, white);
    for (d, side) in [(u, w), (-u, -w), (w, -u), (-w, u)] {
        let c = o + d * (half.x + 0.03);
        // A clock above, a louvred opening below it.
        let face: Vec<Vec3> = (0..16).map(|i| { let a = i as f32 * std::f32::consts::TAU / 16.0; up(c + side * a.cos() * 0.8, hi - 1.4 + a.sin() * 0.8) }).collect();
        skin(out.g(Mat::Paint), &face, up(o, hi - 1.4), Vec3::splat(0.03));
        for (a, l) in [(1.1f32, 0.7), (2.9, 0.48)] {
            let m = c + d * 0.03;
            out.g(Mat::Paint).bar(up(m, hi - 1.4), up(m + side * a.cos() * l, hi - 1.4 + a.sin() * l), 0.03, Vec3::new(0.5, 0.4, 0.12));
        }
        let hole = [(-0.5, 0.9), (0.5, 0.9), (0.5, 3.0), (-0.5, 3.0)].map(|(x, h)| up(c + side * x, lo + h));
        skin(out.g(Mat::Gloss), &hole, up(o, lo + 2.0), Vec3::splat(0.02));
        // The roof is a pyramid with its foot well out over the walls.
        let foot = [-1.0, 1.0].map(|s| up(o + d * (half.x + 0.35) + side * s * (half.x + 0.35), hi + 0.15));
        skin(out.g(Mat::Iron), &[foot[0], foot[1], up(o, hi + 2.6)], up(o, hi), copper);
    }
    out.g(Mat::Rust).bar(up(o, hi + 2.5), up(o, hi + 4.0), 0.05, Vec3::splat(0.3));
    out.g(Mat::Rust).bar(up(o - w * 0.35, hi + 3.5), up(o + w * 0.35, hi + 3.5), 0.05, Vec3::splat(0.3));
}

/// Harpa: a hill of glass, with what is left of the steel honeycomb that held it sticking out.
pub fn glass_hill(city: &City, out: &mut Built) {
    let poly = &city.buildings[city.named("Harpa")].poly;
    let (lo, hi) = poly.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let mut r = Rng::new(2011);
    let glass = |r: &mut Rng| {
        let c = *r.pick(&[Vec3::new(0.2, 0.34, 0.33), Vec3::new(0.12, 0.26, 0.28), Vec3::new(0.3, 0.42, 0.42), Vec3::new(0.09, 0.2, 0.3), Vec3::new(0.2, 0.34, 0.33), Vec3::new(0.45, 0.3, 0.06), Vec3::new(0.1, 0.32, 0.16)]);
        c * r.range(0.6, 1.3)
    };
    let spot = |r: &mut Rng, wide: f32| loop {
        let p = lo - wide + Vec2::new(r.f(), r.f()) * (hi - lo + 2.0 * wide);
        // Thinning out past the old walls.
        if inside(poly, p) || edge(poly, p) < wide * r.f() * r.f() {
            break p;
        }
    };
    let ground = |p: Vec2| {
        let n = Vec3::new(city.ground(p - Vec2::X) - city.ground(p + Vec2::X), 2.0, city.ground(p - Vec2::Y) - city.ground(p + Vec2::Y)).normalize();
        (up(p, city.ground(p)), n)
    };
    // Shards, most of them lying flat.
    for _ in 0..34000 {
        let (o, n) = ground(spot(&mut r, 9.0));
        let s = 0.12 + r.f().powi(3) * 0.9;
        let stands = r.chance(0.15);
        let lean = if stands { 1.3 } else { 0.35 };
        let q = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.3), r.range(-lean, lean), r.range(-lean, lean));
        let c = glass(&mut r);
        let o = o + Vec3::Y * s * lean * 0.3;
        let k: Vec<Vec3> = (0..3 + (r.u() % 2) as usize).map(|i| o + q * up(Vec2::from_angle(-1.7 * i as f32 - r.range(0.0, 0.9)) * s * r.range(0.4, 1.0), 0.0)).collect();
        out.small(Mat::Gloss).fan(&k, &vec![Vec2::ZERO; k.len()], c);
        if stands {
            let back: Vec<Vec3> = k.into_iter().rev().collect();
            out.small(Mat::Gloss).fan(&back, &vec![Vec2::ZERO; back.len()], c);
        }
    }
    // Floors and walls.
    for i in 0..900 {
        let (o, n) = ground(spot(&mut r, 5.0));
        if i % 6 == 0 {
            let q = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.3), r.range(-0.5, 0.5), r.range(-0.4, 0.4));
            out.g(Mat::Concrete).block(o, Vec3::new(r.range(0.7, 2.4), 0.13, r.range(0.6, 1.7)), q, Vec3::splat(r.range(0.25, 0.45)));
        } else {
            let s = r.range(0.12, 0.5);
            chunk(out.g(Mat::Concrete), &mut r, o, Vec3::new(s, s * 0.7, s * 0.9), Vec3::splat(0.38));
        }
        if i % 5 == 0 {
            let d = up(Vec2::from_angle(r.range(0.0, 6.3)), r.range(-0.1, 0.9)).normalize() * r.range(1.0, 3.5);
            out.g(Mat::Rust).bar(o - d * 0.3, o + d, r.range(0.04, 0.11), Vec3::splat(0.3));
        }
    }
    // Pieces of the front: six-sided cells of steel, a pane still in some.
    for _ in 0..16 {
        let (o, _) = ground(spot(&mut r, 0.0));
        let q = Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.3), r.range(-1.25, -0.25), r.range(-0.3, 0.3));
        let (wide, tall) = (3 + (r.u() % 4) as i32, 2 + (r.u() % 3) as i32);
        const R: f32 = 0.85;
        let steel = Vec3::splat(r.range(0.16, 0.3));
        for i in -wide..=wide {
            for j in 0..tall * 2 {
                // Ragged at the edges.
                if (i.abs() == wide || j + 1 == tall * 2) && r.chance(0.6) {
                    continue;
                }
                let c = Vec3::new(i as f32 * R * 1.5, (j as f32 + if i & 1 == 0 { 0.0 } else { 0.5 }) * R * 1.732 - 0.6, 0.0);
                let k = |a: i32| o + q * (c + Vec3::new((a as f32 * 1.0472).cos(), (a as f32 * 1.0472).sin(), 0.0) * R);
                for a in 0..6 {
                    out.g(Mat::Rust).bar(k(a), k(a + 1), 0.05, steel);
                }
                if r.chance(0.4) {
                    let c = glass(&mut r);
                    let n = 4 + (r.u() % 3) as i32;
                    let k: Vec<Vec3> = (0..n).map(k).collect();
                    let back: Vec<Vec3> = k.iter().rev().copied().collect();
                    for k in [k, back] {
                        out.g(Mat::Gloss).fan(&k, &vec![Vec2::ZERO; k.len()], c);
                    }
                }
            }
        }
    }
}

/// Big made-up wrecks that must show from far away.
pub struct Sites {
    pub plane: Vec2,
    pub trawler: Vec2,
    /// The time machine.
    pub machine: Vec2,
    /// Marteinn's loudspeaker.
    pub speaker: Vec2,
    cranes: Vec<Vec2>,
}
impl Sites {
    pub fn find(city: &City, blast: &Blast) -> Sites {
        // Nearest open, fairly level ground to `want` that is at least `min` away from it.
        let site = |want: Vec2, min: f32, rad: f32, high: f32| {
            (0..6000)
                .map(|i| want + Vec2::from_angle(i as f32 * 2.4) * (min + i as f32 * 0.06))
                .find(|&p| {
                    (0..13).all(|k| {
                        let q = p + if k == 12 { Vec2::ZERO } else { Vec2::from_angle(k as f32 * 0.524) * rad };
                        city.building_at(q).is_none() && city.water(q).is_none() && (0.5..high).contains(&city.ground(q)) && (city.ground(q) - city.ground(p)).abs() < 1.8
                    })
                })
                .unwrap_or(want)
        };
        Sites { plane: site(blast.zero, 190.0, 17.0, 99.0), trawler: site(city.place("Grandi"), 0.0, 15.0, 6.0), machine: site(city.place("Arnarhóll"), 0.0, 7.0, 99.0), speaker: site(city.buildings[city.named("Hljómskálinn")].centre, 9.0, 3.5, 99.0), cranes: vec![site(city.place("Grandi"), 90.0, 6.0, 9.0), site(city.place("Harpa"), 130.0, 6.0, 9.0)] }
    }
    pub fn taken(&self, p: Vec2) -> bool {
        p.distance(self.plane) < 24.0 || p.distance(self.trawler) < 19.0 || p.distance(self.machine) < 12.0 || self.cranes.iter().any(|c| c.distance(p) < 8.0)
    }
    pub fn build(&self, city: &City, out: &mut Built) {
        self.airliner(city, out);
        self.boat_home(city, out);
        for (i, &p) in self.cranes.iter().enumerate() {
            let c = Vec3::new(0.42, 0.3, 0.08);
            let y = city.ground(p);
            let d = Vec2::from_angle(i as f32 * 2.0 + 0.6);
            let top = up(p + d * i as f32 * 3.0, y + 34.0);
            mast(out, up(p, y - 0.5), top, 1.9, c);
            out.shapes.push(Shape::Box { at: p, half: Vec2::splat(1.0), rot: Vec2::X, y0: y - 1.0, y1: y + 30.0 });
            // jib, one of them snapped and hanging
            let knee = top + up(d * 16.0, 1.0);
            mast(out, top - up(d * 9.0, 0.0), knee, 1.3, c);
            mast(out, knee, knee + if i == 0 { up(d * 14.0, 0.5) } else { up(d * 2.0, -13.0) }, 1.2, c);
            out.g(Mat::Concrete).block(top - up(d * 8.0, 1.2), Vec3::new(1.2, 1.0, 1.2), Quat::from_rotation_y(-d.to_angle()), Vec3::splat(0.4));
            out.g(Mat::Rust).bar(top + up(d * 11.0, 0.0), top + up(d * 11.0, -19.0), 0.03, Vec3::splat(0.2));
            out.g(Mat::Rust).block(top + up(d * 11.0, -19.4), Vec3::splat(0.4), Quat::IDENTITY, Vec3::splat(0.25));
        }
    }

    /// The afternoon flight, broken in two beside the runway. You can walk through it.
    fn airliner(&self, city: &City, out: &mut Built) {
        let mut r = Rng::new(1931);
        let (white, bare) = (Vec3::new(0.5, 0.5, 0.47), Vec3::new(0.2, 0.17, 0.14));
        const R: f32 = 1.9;
        const N: usize = 14;
        let mut id = (1u64 << 40) + 500;
        for (off, turn, l, nose) in [(Vec2::new(0.0, -5.0), 0.0, 9.0, false), (Vec2::new(2.5, 11.5), 0.4, 5.5, true)] {
            let at = At { city, p: self.plane + off, yaw: turn, level: None };
            let base = (0..5).map(|i| city.ground(at.xz(0.0, (i as f32 / 2.0 - 1.0) * l))).fold(f32::MIN, f32::max);
            let x = Xf { o: up(at.p, base + 1.05), q: Quat::from_rotation_y(turn) };
            let n = (l * 2.0 / 1.1) as i32;
            for i in 0..n {
                let (z0, z1) = (i as f32 / n as f32 * 2.0 * l - l, (i + 1) as f32 / n as f32 * 2.0 * l - l);
                // tapers to a nose, or to the tail
                let rad = |z: f32| {
                    let t = if nose { ((z / l - 0.35) / 0.65).max(0.0) } else { ((-z / l - 0.1) / 0.9).max(0.0) * 0.8 };
                    R * (1.0 - t * t * 0.85).max(0.12)
                };
                let ragged = if nose { i < 2 } else { i > n - 3 };
                for k in 0..N {
                    let a = |k: usize| k as f32 / N as f32 * 6.2832 - 1.5708;
                    if ragged && r.chance(0.5) || r.chance(0.05) {
                        continue;
                    }
                    let p = |k: usize, z: f32| x.at(a(k).cos() * rad(z), a(k).sin() * rad(z), z);
                    let q = [p(k, z0), p(k, z1), p(k + 1, z1), p(k + 1, z0)];
                    let soot = (z0 / l * if nose { -1.0 } else { 1.0 }).max(0.0);
                    let c = white.lerp(bare, (soot + r.range(-0.2, 0.25)).clamp(0.0, 1.0));
                    out.g(Mat::Rust).face(q[1], q[0], q[3], q[2], c);
                    out.g(Mat::Rust).face(q[0], q[1], q[2], q[3], c * 0.35);
                    let mid = (a(k) + a(k + 1)) / 2.0;
                    if mid.sin() > 0.1 && mid.sin() < 0.5 && rad(z0) > 1.7 {
                        for s in [1.02, 0.98] {
                            let m = |t: f32, z: f32| x.at((mid + t).cos() * R * s, (mid + t).sin() * R * s, z);
                            out.g(Mat::Paint).face(m(-0.1, z0 + 0.35), m(-0.1, z0 + 0.7), m(0.1, z0 + 0.7), m(0.1, z0 + 0.35), Vec3::splat(0.02));
                        }
                    }
                }
                let w = (rad(z0).powi(2) - 0.6).max(0.05).sqrt();
                out.g(Mat::Floor).face(x.at(-w, -0.8, z1), x.at(w, -0.8, z1), x.at(w, -0.8, z0), x.at(-w, -0.8, z0), Vec3::splat(0.3));
                if rad(z0) > 1.7 && !ragged && i % 2 == 0 {
                    for s in [-1.0, 1.0] {
                        for c in [0.65, 1.2] {
                            if r.chance(0.8) {
                                x.block(out.g(Mat::Paint), [s * c, -0.4, z0], [0.24, 0.06, 0.22], Vec3::new(0.06, 0.08, 0.12));
                                x.block(out.g(Mat::Paint), [s * c, -0.05, z0 - 0.22], [0.24, 0.42, 0.05], Vec3::new(0.07, 0.09, 0.14));
                                if r.chance(0.35) {
                                    skeleton(x.moved(s * c, -0.38, z0 - 0.05), out, &mut r, Pose::Sitting);
                                }
                            }
                        }
                    }
                }
            }
            let y = x.o.y;
            for s in [-1.0, 1.0] {
                out.shapes.push(Shape::Wall { a: at.xz(s * R * 0.95, -l), b: at.xz(s * R * 0.95, l), y0: y - 3.0, y1: y + 1.4 });
            }
            let e = if nose { l } else { -l };
            out.shapes.push(Shape::Wall { a: at.xz(-R, e * 0.8), b: at.xz(R, e * 0.8), y0: y - 3.0, y1: y + 1.4 });
            out.shapes.push(Shape::Tile { p: [(-1.7, -l), (1.7, -l), (1.7, l), (-1.7, l)].map(|(a, b)| at.xz(a, b)).to_vec(), c: y - 0.8, g: Vec2::ZERO });
            for (sx, z, model) in [(0.0, e * 0.7, "military_crate"), (0.1, e * 0.45, "suitcase")] {
                id += 1;
                out.props.push(Prop { id, model, scale: 1.0, pos: x.at(sx, -0.8, z), yaw: turn, kind: PropKind::Container, usage: "hotel".into() });
            }
            if !nose {
                // wings and tail
                let g = |v: [Vec3; 4], out: &mut Built| {
                    for h in [0.0, 0.22] {
                        let v = v.map(|p| p + Vec3::Y * h);
                        out.g(Mat::Rust).face(v[0], v[1], v[2], v[3], Vec3::splat(0.4));
                        out.g(Mat::Rust).face(v[1], v[0], v[3], v[2], Vec3::splat(0.3));
                    }
                };
                g([x.at(1.8, -0.7, 5.0), x.at(13.0, 1.6, -1.5), x.at(13.0, 1.6, -3.2), x.at(1.8, -0.7, 0.2)], out);
                g([x.at(-1.8, -0.7, 0.2), x.at(-7.0, -1.1, -1.4), x.at(-6.2, -1.1, 1.6), x.at(-1.8, -0.7, 5.0)], out);
                let fin = [Vec2::new(-l + 0.3, 1.0), Vec2::new(-l + 4.2, 1.4), Vec2::new(-l + 0.8, 6.3), Vec2::new(-l - 1.0, 6.3)];
                x.prism(out.g(Mat::Rust), &fin, 0.12, Vec3::new(0.08, 0.14, 0.3));
                x.moved(5.0, -0.5, 4.2).turned(Quat::from_rotation_y(1.5708)).drum(out.g(Mat::Rust), [0.0; 3], 0.85, 1.5, Vec3::splat(0.3));
                out.shapes.push(Shape::Box { at: at.xz(5.0, 4.2), half: Vec2::new(0.85, 1.5), rot: yaw_rot(turn), y0: y - 2.0, y1: y + 0.4 });
            }
        }
    }

    /// The trawler the wave left at Grandi, and the people who never got off it.
    fn boat_home(&self, city: &City, out: &mut Built) {
        let at = At { city, p: self.trawler, yaw: 0.7, level: None };
        let x = at.flat(-0.2);
        let l = 12.0;
        let d = hull(x, out, l, Vec3::new(0.07, 0.16, 0.26));
        let y = x.o.y;
        let deck = [(-1.5, -l), (1.5, -l), (1.75, 2.0), (1.0, 8.0), (-1.0, 8.0), (-1.75, 2.0)].map(|(a, b)| at.xz(a, b));
        out.shapes.push(Shape::Tile { p: deck.to_vec(), c: y + d * 0.97, g: Vec2::ZERO });
        // wheelhouse and mast
        let white = Vec3::new(0.5, 0.5, 0.45);
        for (z, w, h0, h1, len) in [(-4.5, 1.25, 0.95, 2.1, 2.2), (-4.0, 1.0, 2.1, 3.0, 1.5)] {
            let c = x.at(0.0, d * (h0 + h1) / 2.0, z);
            out.solid(Mat::Iron, c, Vec3::new(w, d * (h1 - h0) / 2.0, len), 0.7, white);
        }
        for s in [-0.6, 0.0, 0.6] {
            x.block(out.g(Mat::Glow), [s, d * 2.65, -2.48], [0.22, 0.25, 0.02], Vec3::new(0.95, 0.6, 0.25));
        }
        x.bar(out.g(Mat::Rust), [0.0, d, 3.0], [0.0, d + 7.5, 3.4], 0.1, Vec3::splat(0.4));
        x.bar(out.g(Mat::Rust), [0.0, d + 7.0, 3.4], [0.0, d * 2.9, -3.0], 0.015, Vec3::splat(0.2));
        for i in 0..7 {
            // lamps strung from the mast
            let t = (i as f32 + 0.5) / 7.0;
            let p = x.at(0.0, (d + 7.0) * (1.0 - t) + d * 2.9 * t - 0.15, 3.4 - 6.4 * t);
            out.g(Mat::Glow).block(p, Vec3::splat(0.06), Quat::IDENTITY, Vec3::new(1.0, 0.75, 0.4));
        }
        out.lights.push((x.at(0.0, d + 3.5, 1.0), srgb(1.0, 0.75, 0.45), 90_000.0));
        // gangway over the stern
        let run = 6.5;
        let top = d * 1.27;
        let (a, b) = (at.xz(0.0, -l), at.xz(0.0, -l - run));
        let low = city.ground(b);
        let g = (a - b).normalize() * (y + top - low) / run;
        let p = [at.xz(-0.7, -l + 0.2), at.xz(0.7, -l + 0.2), at.xz(0.7, -l - run), at.xz(-0.7, -l - run)];
        let c = low - g.dot(b);
        out.g(Mat::Planks).poly(&p, |q| c + g.dot(q), true, Vec3::splat(0.4));
        out.g(Mat::Planks).poly(&p, |q| c + g.dot(q) - 0.05, false, Vec3::splat(0.25));
        out.shapes.push(Shape::Tile { p: p.to_vec(), c, g });
        let q = x.q;
        let words = ["GRANDI", "FISKUR FYRIR MÁLM"];
        for (i, t) in words.iter().enumerate() {
            let o = x.at(l * 0.15 + 0.03, d * (1.02 - i as f32 * 0.25), 1.0 + i as f32 * 0.6);
            write(out.g(Mat::Paint), &mut Rng::new(5), t, o, -(q * Vec3::Z), Vec3::Y, 0.45 - i as f32 * 0.15, 9.0, Vec3::splat(0.5));
        }
        // the fire they eat round
        let f = self.trawler + Vec2::new(6.5, 4.5);
        let fire = up(f, city.ground(f));
        let mut r = Rng::new(3);
        for i in 0..9 {
            let d = up(Vec2::from_angle(i as f32 * 2.4) * 0.25, 0.1);
            chunk(out.g(Mat::Glow), &mut r, fire + d, Vec3::splat(0.07), Vec3::new(1.0, 0.24, 0.03));
        }
        out.lights.push((fire + Vec3::Y * 0.8, srgb(1.0, 0.55, 0.22), 70_000.0));
        let mut id = (1u64 << 40) + 600;
        for (model, dx, dz, yaw, kind, lift) in [
            ("fire_pit", 0.0, 0.0, 0.0, PropKind::Scenery, 0.12),
            ("plastic_chair", 1.5, 0.4, -1.8, PropKind::Scenery, 0.0),
            ("plastic_chair", 0.2, 1.6, 3.0, PropKind::Scenery, 0.0),
            ("crate", -1.6, 0.8, 0.4, PropKind::Container, 0.0),
            ("workbench", 3.4, -1.2, 0.4, PropKind::Bench, 0.0),
            ("lifebuoy", 3.4, 2.0, 0.6, PropKind::Scenery, 0.46),
            ("barrel", -2.4, 2.4, 0.0, PropKind::Scenery, 0.0),
        ] {
            id += 1;
            let p = f + Vec2::new(dx, dz);
            out.props.push(Prop { id, model, scale: 1.0, pos: up(p, city.ground(p) + lift), yaw, kind, usage: "food".into() });
        }
    }
}
