//! What the map knows to be standing about in the streets: statues, busts, stones, benches and flagpoles.
//! The best known are modelled after the real ones; the rest get a figure of the right sort.
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::gfx::Rigged;
use crate::prelude::*;
use crate::sculpt::Clay;

const BRONZE: Vec3 = Vec3::new(0.05, 0.07, 0.055);
const STONE: Vec3 = Vec3::new(0.27, 0.26, 0.245);

/// Forwards, for something that looks `turn` degrees east of north.
fn ahead(t: &Thing) -> Vec2 {
    let a = t.turn.to_radians();
    Vec2::new(a.sin(), -a.cos())
}
/// How much room it takes, from the middle.
pub fn radius(t: &Thing) -> f32 {
    match t.kind { Sort::Bench => 0.8, Sort::Flag => 0.2, _ => 1.4 }
}
pub fn is_art(t: &Thing) -> bool {
    !matches!(t.kind, Sort::Bench | Sort::Flag)
}
/// Put a clay model, made facing +x, where it belongs.
pub fn cast(c: &Clay, step: f32, mat: Mat, at: Vec3, dir: Vec2, size: f32, col: Vec3, out: &mut Built) {
    let mut m = Rigged::default();
    c.mesh(&mut m, step, mat, &|_, c| c);
    let q = Quat::from_rotation_y(-dir.to_angle());
    let g = out.g(mat);
    let k = g.v.len() as u32;
    for v in &m.geo.v {
        g.vert(at + q * Vec3::from(v.pos) * size, q * Vec3::new(v.nor[0] as f32, v.nor[1] as f32, v.nor[2] as f32) / 127.0, q * Vec3::X, v.uv.into(), col);
    }
    g.idx.extend(m.geo.idx.iter().map(|i| i + k));
}
/// Somebody standing in a long coat, 1.8 m tall. `hands` is where they are.
fn figure(hands: [[f32; 3]; 2]) -> Clay {
    let mut c = Clay::new(BRONZE);
    c.k = 0.06;
    for (s, x) in [(-1.0, 0.1), (1.0, -0.06)] {
        c.cap([0.0, 0.9, 0.09 * s], [x, 0.08, 0.12 * s], 0.11, 0.07);
        c.cap([x - 0.04, 0.05, 0.12 * s], [x + 0.14, 0.05, 0.14 * s], 0.06, 0.05);
    }
    c.cap([-0.03, 0.55, 0.0], [0.0, 1.05, 0.0], 0.2, 0.16).s(1.0, 1.0, 1.25);
    c.cap([0.0, 1.0, 0.0], [0.0, 1.38, 0.0], 0.16, 0.17).s(0.85, 1.0, 1.25);
    c.cap([0.0, 1.4, 0.0], [0.02, 1.56, 0.0], 0.07, 0.06);
    c.ball([0.03, 1.68, 0.0], [0.1, 0.13, 0.085]);
    for (i, h) in hands.iter().enumerate() {
        let s = i as f32 * 2.0 - 1.0;
        let elbow = Vec3::new(0.0, 1.4, 0.23 * s).lerp(Vec3::from(*h), 0.5) + Vec3::new(-0.08, -0.04, 0.07 * s);
        c.cap([0.0, 1.4, 0.22 * s], elbow.into(), 0.075, 0.06);
        c.cap(elbow.into(), *h, 0.06, 0.045);
    }
    c
}
const AT_SIDES: [[f32; 3]; 2] = [[0.08, 0.85, -0.3], [0.08, 0.85, 0.3]];

pub fn build(t: &Thing, city: &City, out: &mut Built) {
    let (p, dir) = (v(&t.at), ahead(t));
    let (y, yaw) = (city.ground(p), -dir.to_angle());
    let mut r = Rng::new((t.at[0] * 7.0 + t.at[1] * 131.0).abs() as u64);
    // Steps of stone, each (half width, height), the first a little into the ground. Gives where the top is.
    let plinth = |out: &mut Built, col: Vec3, steps: &[(f32, f32)]| {
        let mut at = y - 0.3;
        for (i, (w, h)) in steps.iter().enumerate() {
            let h = h + if i == 0 { 0.3 } else { 0.0 };
            out.solid(Mat::Concrete, up(p, at + h / 2.0), Vec3::new(*w, h / 2.0, *w), yaw, col);
            at += h;
        }
        up(p, at)
    };
    match (t.kind, t.name.as_deref().unwrap_or("")) {
        (Sort::Statue, "Jón Sigurðsson") => {
            // Coat open, one hand at the lapel, on a tall tapering pillar with a relief.
            let top = plinth(out, STONE, &[(1.7, 0.25), (1.35, 0.25), (0.95, 0.5), (0.72, 2.2), (0.85, 0.16)]);
            let m = up(p + dir * 0.74, y + 1.9);
            out.g(Mat::Steel).block(m, Vec3::new(0.04, 0.45, 0.5), Quat::from_rotation_y(yaw), BRONZE);
            cast(&figure([[0.08, 0.85, -0.3], [0.2, 1.25, 0.08]]), 0.05, Mat::Steel, top, dir, 1.55, BRONZE, out);
        }
        (Sort::Statue, "Ingólfur Arnarson") => {
            // Helmet, spear and round shield, beside the dragon of his high seat.
            let top = plinth(out, STONE, &[(2.0, 0.5), (1.5, 0.9), (1.1, 1.9)]);
            let mut c = figure([[0.25, 1.35, -0.42], [0.1, 0.95, 0.42]]);
            c.cap([0.25, 0.02, -0.44], [0.25, 2.5, -0.44], 0.025, 0.025);
            c.cap([0.25, 2.5, -0.44], [0.25, 2.8, -0.44], 0.05, 0.01);
            c.cap([0.02, 1.76, 0.0], [0.02, 1.88, 0.0], 0.11, 0.02);
            c.ball([0.12, 0.62, 0.46], [0.06, 0.42, 0.4]);
            cast(&c, 0.05, Mat::Steel, top, dir, 1.6, BRONZE, out);
        }
        (Sort::Statue, "Leifur Eiríksson") => {
            // On a stone shaped like the bow of a ship.
            let red = Vec3::new(0.3, 0.2, 0.17);
            plinth(out, red, &[(2.6, 0.3), (2.0, 0.3)]);
            let mut c = Clay::new(red);
            c.k = 0.02;
            c.cap([-0.9, 0.0, 0.0], [-0.5, 4.2, 0.0], 0.95, 0.75);
            c.cap([-0.4, 0.0, 0.0], [0.1, 4.2, 0.0], 0.85, 0.6);
            c.cap([0.7, 0.0, 0.0], [0.95, 4.2, 0.0], 0.35, 0.2);
            c.ball([0.0, 5.2, 0.0], [3.0, 0.95, 3.0]).cut();
            cast(&c, 0.12, Mat::Concrete, up(p, y + 0.5), dir, 1.0, red, out);
            out.shapes.push(Shape::Box { at: p, half: Vec2::new(1.3, 0.8), rot: yaw_rot(yaw), y0: y, y1: y + 4.6 });
            let mut c = figure([[0.22, 1.1, -0.34], [0.12, 1.2, 0.2]]);
            c.cap([0.22, 0.05, -0.36], [0.22, 1.5, -0.36], 0.025, 0.025);
            c.slab([0.33, 1.4, -0.36], [0.11, 0.13, 0.015], 0.01, Quat::IDENTITY);
            c.cap([-0.16, 1.35, 0.0], [-0.24, 0.3, 0.0], 0.16, 0.24);
            cast(&c, 0.05, Mat::Steel, up(p - dir * 0.1, y + 4.72), dir, 1.7, BRONZE, out);
        }
        (_, "Minnisvarði um óþekkta embættismanninn") => {
            // The unknown official: briefcase in hand, and from the waist up a rock.
            let top = plinth(out, STONE, &[(0.75, 0.25)]);
            let mut c = Clay::new(BRONZE);
            c.k = 0.05;
            for (s, x) in [(-1.0, 0.28), (1.0, -0.2)] {
                c.cap([0.0, 0.95, 0.1 * s], [x, 0.1, 0.11 * s], 0.13, 0.08);
                c.cap([x - 0.05, 0.05, 0.11 * s], [x + 0.17, 0.05, 0.12 * s], 0.06, 0.05);
            }
            c.cap([0.05, 1.2, 0.42], [0.08, 0.8, 0.42], 0.07, 0.05);
            c.slab([0.08, 0.6, 0.42], [0.22, 0.16, 0.05], 0.01, Quat::IDENTITY);
            cast(&c, 0.05, Mat::Steel, top, dir, 1.1, BRONZE, out);
            let mut c = Clay::new(STONE);
            c.rough = (0.05, Vec3::splat(4.0));
            c.slab([0.0, 1.6, 0.0], [0.36, 0.62, 0.42], 0.05, Quat::from_rotation_y(0.2));
            cast(&c, 0.09, Mat::Concrete, top, dir, 1.1, STONE * 0.6, out);
        }
        (_, "Svarta keilan, minnisvarði um borgaralega óhlýðni") => {
            // A boulder split by a black cone.
            let mut c = Clay::new(STONE);
            c.rough = (0.07, Vec3::splat(3.0));
            c.k = 0.02;
            c.ball([0.0, 0.5, 0.0], [0.9, 0.95, 0.75]);
            c.slab([0.0, 1.0, 0.0], [0.03, 1.2, 1.2], 0.01, Quat::IDENTITY).cut();
            cast(&c, 0.09, Mat::Concrete, up(p, y), dir, 1.0, STONE, out);
            out.g(Mat::Steel).bar(up(p, y + 1.0), up(p, y + 1.7), 0.07, Vec3::splat(0.02));
            out.shapes.push(Shape::Box { at: p, half: Vec2::new(0.75, 0.6), rot: yaw_rot(yaw), y0: y, y1: y + 1.4 });
        }
        (Sort::Statue, _) => {
            let top = plinth(out, STONE, &[(0.8, 0.2), (0.5, r.range(0.6, 1.5))]);
            let hands = *r.pick(&[AT_SIDES, [[0.08, 0.85, -0.3], [0.2, 1.2, 0.08]], [[0.15, 1.05, -0.12], [0.17, 1.05, 0.12]], [[0.3, 1.2, -0.25], [0.08, 0.85, 0.3]]]);
            cast(&figure(hands), 0.055, Mat::Steel, top, dir, 1.15, BRONZE, out);
        }
        (Sort::Bust, _) => {
            let top = plinth(out, STONE, &[(0.45, 0.15), (0.26, 1.35)]);
            let mut c = Clay::new(BRONZE);
            c.k = 0.06;
            c.cap([-0.02, 0.1, -0.16], [-0.02, 0.1, 0.16], 0.13, 0.13);
            c.cap([0.0, 0.15, 0.0], [0.02, 0.36, 0.0], 0.08, 0.07);
            c.ball([0.04, 0.5, 0.0], [0.13, 0.17, 0.115]);
            cast(&c, 0.04, Mat::Steel, top, dir, 1.2, BRONZE, out);
        }
        (Sort::Stone, _) => {
            let h = r.range(1.2, 2.2);
            let mut c = Clay::new(STONE);
            c.rough = (0.05, Vec3::splat(3.0));
            c.slab([0.0, h / 2.0 - 0.1, 0.0], [0.16, h / 2.0, 0.4], 0.08, Quat::from_rotation_y(0.1));
            cast(&c, 0.09, Mat::Concrete, up(p, y), dir, 1.0, STONE, out);
            out.shapes.push(Shape::Box { at: p, half: Vec2::new(0.22, 0.45), rot: yaw_rot(yaw), y0: y, y1: y + h });
        }
        (Sort::Sculpture, _) => {
            let top = plinth(out, STONE, &[(0.75, r.range(0.25, 0.7))]);
            let mut c = Clay::new(BRONZE);
            c.k = 0.1;
            match r.u() % 4 {
                0 => (0..10).for_each(|i| {
                    let a = |i: i32| { let a = i as f32 * 0.6283; [0.0, 0.95 + 0.7 * a.cos(), 0.7 * a.sin()] };
                    c.cap(a(i), a(i + 1), 0.14, 0.14);
                }),
                1 => (0..4).for_each(|i| {
                    c.slab([0.0, 0.3 + i as f32 * 0.5, 0.1 * (i % 2) as f32], [0.3 - i as f32 * 0.04, 0.25, 0.3], 0.03, Quat::from_rotation_y(i as f32 * 0.5));
                }),
                2 => {
                    c.cap([0.0, 0.1, -0.35], [0.1, 1.5, -0.1], 0.2, 0.14);
                    c.cap([0.1, 1.5, -0.1], [0.0, 2.1, 0.45], 0.14, 0.08);
                    c.cap([0.0, 0.1, 0.3], [0.05, 1.1, 0.0], 0.16, 0.16);
                }
                _ => {
                    c.ball([0.0, 0.8, 0.0], [0.4, 0.8, 0.6]);
                    c.ball([0.0, 0.95, 0.05], [0.8, 0.3, 0.22]).cut();
                }
            }
            cast(&c, 0.07, Mat::Steel, top, dir, 1.0, BRONZE, out);
            out.shapes.push(Shape::Box { at: p, half: Vec2::splat(0.4), rot: yaw_rot(yaw), y0: top.y, y1: top.y + 1.6 });
        }
        (Sort::Bench, _) => {
            let (q, wood) = (Quat::from_rotation_y(yaw), Vec3::new(0.3, 0.22, 0.15));
            let at = |x: f32, h: f32, z: f32| up(p, y) + q * Vec3::new(x, h, z);
            for z in [-0.65, 0.65] {
                out.g(Mat::Concrete).block(at(0.0, 0.17, z), Vec3::new(0.2, 0.25, 0.05), q, Vec3::splat(0.35));
                out.g(Mat::Rust).bar(at(-0.2, 0.3, z), at(-0.3, 0.88, z), 0.025, Vec3::splat(0.3));
            }
            for x in [-0.14, 0.0, 0.14] {
                out.g(Mat::Planks).block(at(x, 0.45, 0.0), Vec3::new(0.06, 0.02, 0.85), q, wood);
            }
            for h in [0.62, 0.8] {
                out.g(Mat::Planks).block(at(-0.24 - (h - 0.6) * 0.2, h, 0.0), Vec3::new(0.02, 0.06, 0.85), q, wood);
            }
            out.shapes.push(Shape::Box { at: p, half: Vec2::new(0.22, 0.85), rot: yaw_rot(yaw), y0: y, y1: y + 0.47 });
        }
        (Sort::Flag, _) => {
            out.g(Mat::Metal).bar(up(p, y - 0.3), up(p, y + 8.0), 0.05, Vec3::splat(0.6));
            out.shapes.push(Shape::Box { at: p, half: Vec2::splat(0.06), rot: Vec2::X, y0: y, y1: y + 8.0 });
        }
    }
}
/// From a distance.
pub fn far(t: &Thing, city: &City, g: &mut Geo) {
    let (p, q) = (v(&t.at), Quat::from_rotation_y(-ahead(t).to_angle()));
    let y = city.ground(p);
    let (w, low, high) = match (t.kind, t.name.as_deref()) {
        (Sort::Statue, Some("Jón Sigurðsson" | "Ingólfur Arnarson")) => (0.8, 3.3, 6.0),
        (Sort::Statue, Some("Leifur Eiríksson")) => (1.0, 4.7, 7.8),
        (Sort::Statue, _) => (0.5, 1.2, 3.2),
        (Sort::Flag, _) => return g.bar(up(p, y), up(p, y + 8.0), 0.05, Vec3::splat(0.4)),
        _ => return,
    };
    g.block(up(p, y + low / 2.0), Vec3::new(w, low / 2.0, w), q, STONE);
    g.block(up(p, y + (low + high) / 2.0), Vec3::new(0.22, (high - low) / 2.0, 0.32), q, BRONZE);
}
