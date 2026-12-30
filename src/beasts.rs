//! Horses and sheep: how they are built, and how they move. One skeleton does for both.
use crate::creatures::{arc, bend, ease, joint, rx, ry, rz};
use crate::geo::*;
use crate::gfx::Rigged;
use crate::heads::tuft;
use crate::npc::{Act, Kind};
use crate::prelude::*;
use crate::sculpt::*;

const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Joints at rest. Bones: 0 rump, 1 chest, 2-3 neck, 4 head, 5-6 tail, then for each leg (front left, front right,
/// back left, back right) upper, cannon, hoof.
struct Frame {
    rump: Vec3,
    chest: Vec3,
    neck: [Vec3; 2],
    poll: Vec3,
    tail: [Vec3; 2],
    /// On the left, front and back: shoulder or hip, knee or hock, fetlock.
    legs: [[Vec3; 3]; 2],
    /// Size next to a horse, for the length of a stride.
    k: f32,
    /// Half as thick as this when it lies on its side.
    thick: f32,
}
const HORSE: Frame = Frame {
    rump: v3(0.0, 1.05, -0.35), chest: v3(0.0, 1.05, 0.05), neck: [v3(0.0, 1.14, 0.5), v3(0.0, 1.43, 0.79)], poll: v3(0.0, 1.7, 0.99), tail: [v3(0.0, 1.2, -0.84), v3(0.0, 0.88, -0.98)],
    legs: [[v3(0.15, 1.0, 0.44), v3(0.15, 0.47, 0.46), v3(0.15, 0.15, 0.44)], [v3(0.15, 1.05, -0.52), v3(0.15, 0.52, -0.77), v3(0.15, 0.15, -0.72)]],
    k: 1.0, thick: 0.27,
};
const SHEEP: Frame = Frame {
    rump: v3(0.0, 0.53, -0.18), chest: v3(0.0, 0.53, 0.06), neck: [v3(0.0, 0.57, 0.28), v3(0.0, 0.68, 0.4)], poll: v3(0.0, 0.79, 0.48), tail: [v3(0.0, 0.6, -0.42), v3(0.0, 0.5, -0.46)],
    legs: [[v3(0.1, 0.5, 0.22), v3(0.1, 0.25, 0.23), v3(0.1, 0.07, 0.22)], [v3(0.1, 0.52, -0.25), v3(0.1, 0.27, -0.36), v3(0.1, 0.07, -0.33)]],
    k: 0.55, thick: 0.22,
};
fn frame(kind: Kind) -> &'static Frame {
    if kind == Kind::Horse { &HORSE } else { &SHEEP }
}
fn leg(f: &Frame, i: usize) -> [Vec3; 3] {
    f.legs[i / 2].map(|v| if i % 2 == 0 { v } else { v3(-v.x, v.y, v.z) })
}

/// Up to this speed a horse walks, and somewhere past the second it gallops.
pub const WALK: f32 = 2.4;
const TOLT: f32 = 6.5;
/// How much of a gallop it is, 0 to 1.
fn gallop(f: &Frame, speed: f32) -> f32 {
    ease((speed / f.k - TOLT) / 2.0)
}
/// Metres in a stride: every hoof once.
pub fn stride(kind: Kind, act: Act, speed: f32) -> f32 {
    let f = frame(kind);
    f.k * if act == Act::Run { 2.3 + 2.1 * gallop(f, speed) } else { 1.4 }
}

struct Pose {
    lift: Vec3,
    turn: Quat,
    chest: Quat,
    neck: Quat,
    head: Quat,
    tail: Quat,
    /// Fetlocks, and how far the hooves are folded back.
    foot: [Vec3; 4],
    fold: [f32; 4],
}
impl Pose {
    fn mix(self, o: Pose, k: f32) -> Pose {
        Pose {
            lift: self.lift.lerp(o.lift, k),
            turn: self.turn.slerp(o.turn, k),
            chest: self.chest.slerp(o.chest, k),
            neck: self.neck.slerp(o.neck, k),
            head: self.head.slerp(o.head, k),
            tail: self.tail.slerp(o.tail, k),
            foot: std::array::from_fn(|i| self.foot[i].lerp(o.foot[i], k)),
            fold: std::array::from_fn(|i| self.fold[i] + (o.fold[i] - self.fold[i]) * k),
        }
    }
}
/// Hooves in one gait. `t` counts strides; `land` is when each comes down, `down` the share of the stride it stays there,
/// `high` how far fore and hind hooves are lifted.
fn hooves(f: &Frame, p: &mut Pose, t: f32, long: f32, land: [f32; 4], down: f32, high: [f32; 2]) {
    for i in 0..4 {
        let u = (t - land[i]).rem_euclid(1.0);
        let reach = down * long * f.k / 2.0;
        let (z, y) = if u < down {
            (1.0 - 2.0 * u / down, 0.0)
        } else {
            let v = (u - down) / (1.0 - down);
            (2.0 * ease(v) - 1.0, (v * std::f32::consts::PI).sin())
        };
        p.foot[i] += v3(0.0, y * high[i / 2] * f.k, z * reach);
        p.fold[i] = y * if i < 2 { 1.3 } else { 0.9 };
    }
}
fn moving(f: &Frame, act: Act, t: f32, speed: f32) -> Pose {
    use std::f32::consts::TAU;
    let mut p = Pose { lift: Vec3::ZERO, turn: Quat::IDENTITY, chest: rx(0.008 * (t * 1.6).sin()), neck: Quat::IDENTITY, head: Quat::IDENTITY, tail: ry(0.2 * (t * 1.7).sin().powi(5)), foot: [0, 1, 2, 3].map(|i| leg(f, i)[2]), fold: [0.0; 4] };
    // Each hoof by itself, a hind one and then the fore one on the same side.
    let four = [0.25, 0.75, 0.0, 0.5];
    match act {
        Act::Walk => {
            hooves(f, &mut p, t, 1.4, four, 0.62, [0.12, 0.09]);
            // It nods along.
            p.neck = rx(0.1 + 0.05 * (t * TAU * 2.0).sin());
            p.chest = Quat::IDENTITY;
            p.turn = rz(0.02 * (t * TAU).sin());
            p.lift.y = -0.02 * f.k;
            p.tail = ry(0.12 * (t * TAU).sin());
        }
        Act::Run => {
            // Tölt: as at a walk but quick, the fore hooves high, the back quite still and the head up.
            hooves(f, &mut p, t, 2.3, four, 0.42, [0.4, 0.17]);
            p.neck = rx(-0.14);
            p.head = rx(0.16);
            p.chest = Quat::IDENTITY;
            p.lift.y = (-0.03 + 0.008 * (t * TAU * 4.0).sin()) * f.k;
            p.tail = rx(0.25) * ry(0.08 * (t * TAU).sin());
            let g = gallop(f, speed);
            if g > 0.0 {
                let mut q = Pose { foot: [0, 1, 2, 3].map(|i| leg(f, i)[2]), fold: [0.0; 4], ..p };
                hooves(f, &mut q, t, 4.4, [0.42, 0.56, 0.0, 0.13], 0.24, [0.34, 0.28]);
                let w = (t * TAU + 0.4).sin();
                q.lift = v3(0.0, (0.05 * (t * TAU - 1.9).cos() - 0.03) * f.k, 0.0);
                q.turn = rx(0.07 * w);
                q.chest = rx(-0.05 * w);
                q.neck = rx(0.22 - 0.09 * w);
                q.head = rx(-0.12);
                q.tail = rx(0.75 + 0.12 * w);
                p = p.mix(q, g);
            }
        }
        // Grazing.
        Act::Sit => {
            p.chest = rx(0.06);
            p.neck = rx(0.86 + 0.03 * (t * 0.9).sin());
            p.head = rx(-0.75 + 0.05 * (t * 5.0).sin() * (t * 0.8).sin().max(0.0)) * ry(0.1 * (t * 0.6).sin());
            p.foot[0].z += 0.12 * f.k;
        }
        Act::Die | Act::Sleep => {
            let b = ease(t / 0.8);
            p.lift = v3(0.0, -(f.rump.y - f.thick) * b, 0.0);
            p.turn = rz(1.5 * b);
            p.neck = ry(-0.12 * b) * rx(0.2 * b);
            p.head = ry(-0.1 * b);
            p.tail = Quat::IDENTITY;
            for i in 0..4 {
                let q = f.rump + p.lift + p.turn * (leg(f, i)[2] - f.rump);
                p.foot[i] = p.foot[i].lerp(q - Vec3::Y * if i % 2 == 0 { 0.16 } else { 0.05 } * f.k, b);
            }
        }
        // Looking round.
        Act::Idle | Act::Attack => {
            p.neck = ry(0.25 * (t * 0.5).sin());
            p.head = ry(0.2 * (t * 0.5 - 0.4).sin()) * rx(0.05 * (t * 0.8).sin());
        }
    }
    p
}
pub fn pose(kind: Kind, act: Act, clock: f32, was: (Act, f32), k: f32, speed: f32, out: &mut Vec<Mat4>) -> &'static str {
    let f = frame(kind);
    let mut p = moving(f, act, clock, speed);
    if k < 1.0 {
        p = moving(f, was.0, was.1 + clock, speed).mix(p, k);
    }
    out.resize(19, Mat4::IDENTITY);
    out[0] = joint(f.rump, f.rump + p.lift, p.turn);
    let chest = p.turn * p.chest;
    out[1] = joint(f.chest, out[0].transform_point3(f.chest), chest);
    // The neck bends in two places.
    let low = chest * p.neck;
    let high = low * p.neck;
    out[2] = joint(f.neck[0], out[1].transform_point3(f.neck[0]), low);
    out[3] = joint(f.neck[1], out[2].transform_point3(f.neck[1]), high);
    out[4] = joint(f.poll, out[3].transform_point3(f.poll), high * p.head);
    let tail = p.turn * p.tail;
    out[5] = joint(f.tail[0], out[0].transform_point3(f.tail[0]), tail);
    out[6] = joint(f.tail[1], out[5].transform_point3(f.tail[1]), tail * p.tail);
    for i in 0..4 {
        let l = leg(f, i);
        let (b, base) = if i < 2 { (1, chest) } else { (0, p.turn) };
        let at = out[b].transform_point3(l[0]);
        // Knees fold forwards, hocks back.
        let (mid, end) = bend(at, p.foot[i], l[0].distance(l[1]), l[1].distance(l[2]), base * if i < 2 { Vec3::Z } else { Vec3::NEG_Z });
        let q1 = arc(base * (l[1] - l[0]), mid - at) * base;
        let q2 = arc(q1 * (l[2] - l[1]), end - mid) * q1;
        out[7 + i * 3] = joint(l[0], at, q1);
        out[8 + i * 3] = joint(l[1], mid, q2);
        out[9 + i * 3] = joint(l[2], end, base * rx(p.fold[i]));
    }
    if kind == Kind::Horse { "horse" } else { "sheep" }
}

/// Coats, on top of what the model is painted in.
pub fn coat(kind: Kind, id: u64) -> Vec3 {
    let n = (id ^ id >> 3) as usize;
    if kind == Kind::Horse {
        [Vec3::ONE, v3(0.32, 0.33, 0.38), v3(1.5, 2.1, 2.9), v3(0.6, 0.58, 0.55), v3(1.25, 1.35, 1.2)][n % 5]
    } else {
        [Vec3::ONE, Vec3::ONE, Vec3::ONE, v3(0.42, 0.33, 0.25), v3(0.2, 0.2, 0.21), v3(0.6, 0.6, 0.62)][n % 6]
    }
}

pub fn horse(detail: f32) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged::default());
    let f = &HORSE;
    // The shader takes anything much redder than this for an open wound. Shaggy, and bare here and there where the coat never grew back.
    let (fur, mane, raw, dark) = (v3(0.15, 0.1, 0.055), v3(0.33, 0.25, 0.16), v3(0.17, 0.125, 0.11), v3(0.05, 0.038, 0.03));
    let coat = move |p: Vec3, c: Vec3| {
        let n = noise3(p * 3.1 + 7.0) * 0.88 + noise3(p * 19.0) * 0.12;
        let c = c * (0.82 + 0.36 * noise3(p * v3(34.0, 14.0, 34.0)));
        c.lerp(raw * (0.8 + 0.4 * noise3(p * 40.0)), ((n - 0.7) * 16.0).clamp(0.0, 1.0) * (p.y > 0.7) as u8 as f32)
    };
    let mut c = Clay::new(fur);
    c.rough = (0.006, v3(46.0, 18.0, 46.0));
    c.k = 0.09;
    c.bend = 0.16;
    c.cap([0.0, 1.03, -0.56], [0.0, 0.97, -0.18], 0.27, 0.305).s(1.0, 1.06, 1.0).on(0);
    c.cap([0.0, 0.97, -0.12], [0.0, 1.0, 0.34], 0.31, 0.275).s(0.96, 1.08, 1.0).on(1);
    c.ball([0.0, 1.22, -0.5], [0.17, 0.11, 0.2]).on(0);
    c.ball([0.0, 1.24, 0.32], [0.08, 0.1, 0.17]).on(1);
    c.ball([0.0, 0.96, 0.46], [0.215, 0.25, 0.17]).on(1);
    c.cap([0.0, 1.1, 0.42], [0.0, 1.4, 0.76], 0.265, 0.195).s(0.7, 1.0, 1.0).on(2);
    c.cap([0.0, 1.41, 0.77], [0.0, 1.64, 0.95], 0.19, 0.125).s(0.68, 1.0, 1.0).on(3);
    for i in 0..4 {
        let l = leg(f, i);
        let (s, b) = (l[0].x.signum(), 7 + i as u8 * 3);
        if i < 2 {
            c.ball([s * 0.165, 0.95, 0.4], [0.1, 0.21, 0.15]).on(1);
            c.cap([s * 0.165, 0.82, 0.44], [s * 0.15, 0.5, 0.46], 0.112, 0.058).on(b).k(0.05);
        } else {
            c.cap([s * 0.145, 1.0, -0.55], [s * 0.16, 0.74, -0.55], 0.185, 0.145).on(b).k(0.08);
            c.cap([s * 0.16, 0.74, -0.57], [s * 0.15, 0.54, -0.75], 0.125, 0.06).on(b).k(0.05);
        }
        c.ball(l[1].to_array(), if i < 2 { [0.058, 0.07, 0.06] } else { [0.054, 0.075, 0.068] }).on(b + 1).k(0.03);
        c.cap(l[1].to_array(), l[2].to_array(), 0.047, 0.044).on(b + 1).k(0.02).col(fur * 0.75);
        // Hair hangs over the fetlock.
        c.ball((l[2] + v3(0.0, -0.005, -0.012)).to_array(), [0.058, 0.062, 0.066]).on(b + 2).k(0.03).col(fur * 0.7);
        c.cap(l[2].to_array(), (l[2] + v3(0.0, -0.085, 0.045)).to_array(), 0.044, 0.05).on(b + 2).k(0.02).col(fur * 0.7);
    }
    c.cap(f.tail[0].to_array(), (f.tail[0].lerp(f.tail[1], 0.7)).to_array(), 0.05, 0.025).on(5).k(0.05);
    c.mesh(&mut m, 0.03, Mat::Fur, &coat);
    // Head.
    let mut c = Clay::new(fur);
    c.rough = (0.002, v3(60.0, 40.0, 60.0));
    c.k = 0.035;
    c.bone = 4;
    c.ball([0.0, 1.665, 1.03], [0.082, 0.1, 0.115]);
    c.cap([0.0, 1.64, 1.07], [0.0, 1.43, 1.31], 0.095, 0.058).s(0.76, 1.0, 1.0);
    c.cap([0.0, 1.55, 1.06], [0.0, 1.42, 1.25], 0.075, 0.045).s(0.7, 1.0, 1.0);
    c.ball([0.0, 1.4, 1.335], [0.05, 0.055, 0.058]).col(fur * 0.45);
    c.ball([0.0, 1.355, 1.305], [0.034, 0.028, 0.04]).k(0.02).col(fur * 0.4);
    for s in [-1.0, 1.0] {
        c.ball([s * 0.048, 1.56, 1.04], [0.032, 0.085, 0.09]);
        c.ball([s * 0.066, 1.66, 1.1], [0.022, 0.028, 0.034]).k(0.02);
        c.cap([s * 0.045, 1.75, 0.99], [s * 0.056, 1.87, 1.0], 0.03, 0.008).s(1.0, 1.0, 0.65).k(0.02);
        c.ball([s * 0.053, 1.8, 1.018], [0.013, 0.05, 0.014]).cut().k(0.008);
        c.ball([s * 0.034, 1.415, 1.377], [0.013, 0.017, 0.014]).cut().k(0.012);
        c.cap([s * 0.03, 1.368, 1.36], [s * 0.05, 1.395, 1.27], 0.005, 0.004).cut().k(0.006);
    }
    c.mesh(&mut m, 0.0115, Mat::Fur, &coat);
    for i in 0..4 {
        let o = leg(f, i)[2] + v3(0.0, -0.15, 0.055);
        m.lathe(Mat::Skin, o, v3(0.0, 1.0, -0.22), &[[0.0, 0.0], [0.07, 0.0], [0.067, 0.02], [0.053, 0.075], [0.0, 0.08]], 14, dark * 1.6);
        m.bind(9 + i as u8 * 3);
    }
    for s in [-1.0, 1.0] {
        let r = 0.02;
        let ball: Vec<[f32; 2]> = (0..=6).map(|i| i as f32 / 6.0 * 3.1416).map(|a| [r * a.sin(), -r * a.cos()]).collect();
        m.lathe(Mat::Gloss, v3(s * 0.07, 1.655, 1.108), v3(s, 0.05, 0.35), &ball, 12, v3(0.012, 0.008, 0.006));
    }
    m.bind(4);
    // Mane on both sides of the neck, forelock and tail.
    open.geo.m(Mat::Hair);
    let r = &mut crate::city::Rng::new(9);
    let far = detail > 1.5;
    let n = if far { 170 } else { 760 };
    let wide = if far { 0.085 } else { 0.042 };
    let crest = crate::models::curve(&[v3(0.0, 1.335, 0.32), v3(0.0, 1.47, 0.53), v3(0.0, 1.64, 0.74), v3(0.0, 1.775, 0.93)], 20);
    for i in 0..n {
        let k = i as f32 / n as f32;
        let p = crest[(k * 60.0) as usize];
        let s = if r.chance(0.5) { 1.0 } else { -1.0 };
        let b = if k < 0.55 { 2 } else { 3 };
        let d = v3(s * r.range(0.42, 0.7), r.range(-1.0, -0.65), r.range(-0.25, 0.15)).normalize();
        tuft(&mut open, p + v3(s * r.range(0.0, 0.03), r.range(-0.015, 0.02), 0.0), d, r.range(0.3, 0.48), wide, mane * r.range(0.6, 1.2), b, r);
    }
    for _ in 0..n / 7 {
        let d = v3(r.range(-0.3, 0.3), -0.8, r.range(0.45, 0.75)).normalize();
        tuft(&mut open, v3(r.range(-0.04, 0.04), 1.775, 1.0 + r.range(-0.03, 0.03)), d, r.range(0.2, 0.32), wide, mane * r.range(0.6, 1.2), 4, r);
    }
    for i in 0..n / 2 {
        let k = i as f32 / (n / 2) as f32;
        let a = i as f32 * 2.4;
        let p = f.tail[0].lerp(f.tail[1] + v3(0.0, -0.08, 0.0), k) + v3(a.cos(), 0.0, a.sin()) * 0.05;
        let d = v3(a.cos() * 0.16, -1.0, a.sin() * 0.14 - 0.12).normalize();
        tuft(&mut open, p, d, r.range(0.3, 0.5), wide * 1.2, mane * r.range(0.55, 1.15), if k < 0.6 { 5 } else { 6 }, r);
    }
    [m, open]
}

pub fn sheep(detail: f32) -> [Rigged; 2] {
    let mut m = Rigged { detail, ..default() };
    let f = &SHEEP;
    let (wool, face, dark) = (v3(0.4, 0.365, 0.3), v3(0.42, 0.37, 0.3), v3(0.06, 0.05, 0.045));
    // Dirtier underneath.
    let dirt = move |p: Vec3, c: Vec3| c * (0.7 + 0.5 * noise3(p * 23.0)) * v3(1.0, 0.95, 0.88).lerp(Vec3::ONE, ((p.y - 0.4) * 5.0).clamp(0.0, 1.0)) * (0.6 + 0.4 * ((p.y - 0.3) * 6.0).clamp(0.0, 1.0));
    let mut c = Clay::new(wool);
    c.rough = (0.02, v3(20.0, 12.0, 20.0));
    c.k = 0.08;
    c.bend = 0.1;
    c.cap([0.0, 0.53, -0.24], [0.0, 0.52, -0.02], 0.215, 0.23).on(0);
    c.cap([0.0, 0.52, 0.0], [0.0, 0.54, 0.2], 0.23, 0.2).on(1);
    c.cap([0.0, 0.57, 0.24], [0.0, 0.67, 0.38], 0.17, 0.12).on(2);
    c.cap([0.0, 0.67, 0.38], [0.0, 0.76, 0.455], 0.115, 0.08).on(3);
    c.cap(f.tail[0].to_array(), f.tail[1].to_array(), 0.05, 0.035).on(5).k(0.04);
    for i in 0..4 {
        let l = leg(f, i);
        c.cap(l[0].lerp(l[1], 0.1).to_array(), l[0].lerp(l[1], 0.6).to_array(), 0.1, 0.06).on(7 + i as u8 * 3).k(0.06);
    }
    c.mesh(&mut m, 0.0215, Mat::Fur, &dirt);
    let mut c = Clay::new(face);
    c.k = 0.02;
    for i in 0..4 {
        let l = leg(f, i);
        let b = 7 + i as u8 * 3;
        c.cap(l[0].lerp(l[1], 0.5).to_array(), l[1].to_array(), 0.036, 0.024).on(b);
        c.cap(l[1].to_array(), l[2].to_array(), 0.023, 0.016).on(b + 1);
        c.cap(l[2].to_array(), (l[2] + v3(0.0, -0.035, 0.018)).to_array(), 0.018, 0.021).on(b + 2);
        c.cap((l[2] + v3(0.0, -0.05, 0.022)).to_array(), (l[2] + v3(0.0, -0.053, 0.035)).to_array(), 0.021, 0.017).on(b + 2).k(0.008).col(dark);
    }
    c.mesh(&mut m, 0.0125, Mat::Fur, &|_, c| c);
    let mut c = Clay::new(face);
    c.rough = (0.0015, v3(90.0, 60.0, 90.0));
    c.k = 0.02;
    c.bone = 4;
    c.ball([0.0, 0.775, 0.5], [0.055, 0.06, 0.07]);
    c.cap([0.0, 0.765, 0.52], [0.0, 0.675, 0.63], 0.052, 0.034).s(0.82, 1.0, 1.0);
    c.ball([0.0, 0.665, 0.64], [0.03, 0.028, 0.03]).col(face * 0.7);
    // Wool on the brow.
    c.ball([0.0, 0.82, 0.475], [0.05, 0.035, 0.05]).k(0.03).col(wool);
    for s in [-1.0, 1.0] {
        c.cap([s * 0.055, 0.785, 0.475], [s * 0.145, 0.77, 0.45], 0.02, 0.008).s(1.0, 1.0, 0.6).k(0.015);
        c.ball([s * 0.043, 0.775, 0.545], [0.014, 0.015, 0.018]).k(0.012);
        c.ball([s * 0.014, 0.672, 0.668], [0.007, 0.004, 0.007]).cut().k(0.006);
    }
    c.mesh(&mut m, 0.0085, Mat::Fur, &|_, c| c);
    for s in [-1.0, 1.0] {
        let r = 0.0105;
        let ball: Vec<[f32; 2]> = (0..=6).map(|i| i as f32 / 6.0 * 3.1416).map(|a| [r * a.sin(), -r * a.cos()]).collect();
        m.lathe(Mat::Gloss, v3(s * 0.046, 0.775, 0.55), v3(s, 0.05, 0.4), &ball, 10, v3(0.06, 0.04, 0.012));
        // Horns: back, down and round to the front.
        let horn: Vec<Vec3> = (0..=10).map(|i| i as f32 / 10.0).map(|k| {
            let a = k * 4.4;
            v3(s * (0.035 + 0.1 * k), 0.785 + 0.075 * a.cos() - 0.02 * k, 0.465 - 0.08 * a.sin())
        }).collect();
        for (i, w) in horn.windows(2).enumerate() {
            m.pipe(Mat::Skin, w, 0.025 - 0.0019 * i as f32, 8, v3(0.2, 0.15, 0.09) * (0.8 + 0.3 * (i % 2) as f32));
        }
    }
    m.bind(4);
    [m, Rigged::default()]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hooves on the ground stay where they are while the body moves on.
    #[test]
    fn hooves_do_not_slide() {
        for (kind, act, speed) in [(Kind::Horse, Act::Walk, 1.5), (Kind::Horse, Act::Run, 5.2), (Kind::Horse, Act::Run, 10.5), (Kind::Sheep, Act::Walk, 1.0), (Kind::Sheep, Act::Run, 5.5)] {
            let f = frame(kind);
            let long = stride(kind, act, speed);
            let at = |t: f32| [0, 1, 2, 3].map(|i| moving(f, act, t, speed).foot[i] + Vec3::Z * t * long);
            let mut down = 0;
            for k in 0..200 {
                let t = k as f32 / 200.0;
                for (i, (a, b)) in at(t).into_iter().zip(at(t + 0.002)).enumerate() {
                    if a.y - leg(f, i)[2].y < 1e-4 && b.y - leg(f, i)[2].y < 1e-4 {
                        down += 1;
                        assert!((a.z - b.z).abs() < 0.002 * long, "{kind:?} {act:?} {speed}: {}", a.z - b.z);
                    }
                }
            }
            assert!(down > 100, "{kind:?} {act:?} {down}");
        }
    }
}
