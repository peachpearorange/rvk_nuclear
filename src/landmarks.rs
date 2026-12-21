//! Hand-modelled landmarks that a footprint alone can't describe.
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use bevy::prelude::*;

/// Hallgrímskirkja, placed on its real footprint: 74 m stepped concrete tower, hollow nave behind it.
/// Survivors live in the nave. Local frame: +s right, +t from the front door towards the altar.
#[derive(Resource)]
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
            let h = 6.0 + 44.0 * (-(k as f32) / 3.6).exp();
            for side in [-1.0, 1.0] {
                let hurt = if side < 0.0 && k > 1 && r.chance(0.45) { r.range(0.45, 0.8) } else { 1.0 };
                col(out, s * side, 2.0 + k as f32 * 0.35, 0.74, 1.3, -5.0, h * hurt, c * r.range(0.9, 1.05));
            }
        }
        // Tower: four piers and setbacks up to the spire, open at the base for the door.
        for side in [-1.0, 1.0] {
            col(out, 3.4 * side, 3.6, 2.0, 3.6, -5.0, 52.0, c);
            col(out, 5.0 * side, 3.6, 0.5, 2.4, -5.0, 44.0, c * 0.92);
        }
        col(out, 0.0, 3.6, 1.5, 3.3, 7.0, 56.0, c * 0.96);
        col(out, 0.0, 3.6, 3.4, 2.8, 52.0, 60.0, c);
        col(out, 0.0, 3.6, 2.3, 2.1, 60.0, 66.0, c * 0.95);
        col(out, 0.0, 3.6, 1.1, 1.1, 66.0, 71.0, c);
        out.g(Mat::Rust).bar(up(self.at(0.0, 3.6), y + 71.0), up(self.at(0.5, 3.6), y + 74.0), 0.12, Vec3::splat(0.5));
        for z in [-1.0f32, 1.0] {
            // belfry openings, dark
            for h in [40.0, 46.0] {
                col(out, z * 0.9, 0.35, 0.35, 0.1, h, h + 4.0, Vec3::splat(0.03));
            }
        }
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
                out.g(Mat::Rust).face(q[0], q[1], q[2], q[3], Vec3::new(0.4, 0.45, 0.4));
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
            prop(1, "tool_cart", 8.6, 38.0, 1.57, PropKind::Bench),
            prop(2, "sofa_01", -8.9, 36.0, -1.57, PropKind::Scenery),
            prop(3, "woodentable_01", 0.0, 51.0, 0.0, PropKind::Scenery),
            prop(4, "barrel_01", 2.6, 44.0, 0.0, PropKind::Scenery),
            prop(5, "painted_wooden_cabinet", 9.0, 46.0, 1.57, PropKind::Container),
            prop(6, "old_military_crate", -8.6, 42.0, -1.57, PropKind::Container),
            prop(7, "armchair_01", -6.0, 47.0, -2.2, PropKind::Scenery),
        ]);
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
