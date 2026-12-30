//! The bodies of everything that moves: how they are built, and how they move.
//! Everyone faces +z, so their left is +x.
pub use crate::clothes::*;
use crate::geo::*;
use crate::gfx::Rigged;
use crate::heads::*;
use crate::models::*;
use crate::npc::*;
use crate::prelude::*;
use crate::sculpt::*;

// ------------------------------------------------------------------------------- skeletons

// Bones of anything with two legs. Pairs are left, right.
const HIPS: u8 = 0;
const CHEST: u8 = 1;
const HEAD: u8 = 2;
const ARM: u8 = 3;
const FORE: u8 = 5;
const HAND: u8 = 7;
const THIGH: u8 = 9;
const SHIN: u8 = 11;
const FOOT: u8 = 13;
/// Whatever is carried in both hands.
const HELD: u8 = 15;

/// Joints at rest: arms hang out at an angle so they don't melt into the body.
pub struct Frame {
    pub hips: Vec3,
    pub chest: Vec3,
    pub neck: Vec3,
    pub shoulder: Vec3,
    pub elbow: Vec3,
    pub wrist: Vec3,
    pub hip: Vec3,
    pub knee: Vec3,
    pub ankle: Vec3,
}
const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
pub const MAN: Frame = Frame { hips: v3(0.0, 0.96, 0.0), chest: v3(0.0, 1.12, 0.0), neck: v3(0.0, 1.5, -0.01), shoulder: v3(0.175, 1.42, -0.01), elbow: v3(0.338, 1.187, -0.02), wrist: v3(0.484, 0.978, 0.0), hip: v3(0.09, 0.93, 0.0), knee: v3(0.1, 0.5, 0.012), ankle: v3(0.105, 0.09, -0.01) };
const GIANT: Frame = Frame { hips: v3(0.0, 1.2, 0.0), chest: v3(0.0, 1.5, 0.0), neck: v3(0.0, 2.32, 0.2), shoulder: v3(0.5, 2.2, 0.05), elbow: v3(0.9, 1.7, 0.02), wrist: v3(1.28, 1.2, 0.05), hip: v3(0.22, 1.15, 0.0), knee: v3(0.26, 0.64, 0.03), ankle: v3(0.27, 0.12, -0.02) };
const MACHINE: Frame = Frame { hips: v3(0.0, 0.78, 0.0), chest: v3(0.0, 0.95, 0.0), neck: v3(0.0, 1.6, 0.0), shoulder: v3(0.36, 1.4, 0.0), elbow: v3(0.56, 1.13, 0.0), wrist: v3(0.74, 0.87, 0.03), hip: v3(0.17, 0.74, 0.0), knee: v3(0.19, 0.44, 0.03), ankle: v3(0.2, 0.13, -0.01) };

pub fn side(v: Vec3, i: usize) -> Vec3 {
    if i == 0 { v } else { v3(-v.x, v.y, v.z) }
}

/// Where the body's parts should be; limbs bend to reach.
#[derive(Clone, Copy)]
struct Pose {
    /// Moved from rest.
    hips: Vec3,
    turn: Quat,
    chest: Quat,
    head: Quat,
    hand: [Vec3; 2],
    /// Which way the elbows point.
    elbow: [Vec3; 2],
    palm: [Quat; 2],
    foot: [Vec3; 2],
    /// Pitch of the feet, toes up.
    toe: [f32; 2],
    held: Vec3,
    aim: Quat,
}
impl Pose {
    fn mix(self, o: Pose, t: f32) -> Pose {
        let l = |a: [Vec3; 2], b: [Vec3; 2]| [a[0].lerp(b[0], t), a[1].lerp(b[1], t)];
        Pose {
            hips: self.hips.lerp(o.hips, t),
            turn: self.turn.slerp(o.turn, t),
            chest: self.chest.slerp(o.chest, t),
            head: self.head.slerp(o.head, t),
            hand: l(self.hand, o.hand),
            elbow: l(self.elbow, o.elbow),
            palm: [self.palm[0].slerp(o.palm[0], t), self.palm[1].slerp(o.palm[1], t)],
            foot: l(self.foot, o.foot),
            toe: [self.toe[0] + (o.toe[0] - self.toe[0]) * t, self.toe[1] + (o.toe[1] - self.toe[1]) * t],
            held: self.held.lerp(o.held, t),
            aim: self.aim.slerp(o.aim, t),
        }
    }
}

/// Middle joint and end of a two-part limb from `a` towards `to`.
pub fn bend(a: Vec3, to: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    let d = to - a;
    let len = d.length().clamp((l1 - l2).abs() + 0.01, (l1 + l2) * 0.999);
    let dir = d.normalize_or(Vec3::NEG_Y);
    let x = (l1 * l1 - l2 * l2 + len * len) / (2.0 * len);
    let out = (pole - dir * pole.dot(dir)).normalize_or(Vec3::Z);
    (a + dir * x + out * (l1 * l1 - x * x).max(0.0).sqrt(), a + dir * len)
}
/// Bone turned by q, its joint moved from rest to p.
pub fn joint(rest: Vec3, p: Vec3, q: Quat) -> Mat4 {
    Mat4::from_rotation_translation(q, p - q * rest)
}
pub fn arc(a: Vec3, b: Vec3) -> Quat {
    Quat::from_rotation_arc(a.normalize(), b.normalize_or(Vec3::NEG_Y))
}
fn stand(f: &Frame, p: &Pose, out: &mut Vec<Mat4>) {
    out.resize(16, Mat4::IDENTITY);
    let hips = f.hips + p.hips;
    let chest_q = p.turn * p.chest;
    let chest = hips + p.turn * (f.chest - f.hips);
    let on_chest = |v: Vec3| chest + chest_q * (v - f.chest);
    out[HIPS as usize] = joint(f.hips, hips, p.turn);
    out[CHEST as usize] = joint(f.chest, chest, chest_q);
    out[HEAD as usize] = joint(f.neck, on_chest(f.neck), chest_q * p.head);
    for i in 0..2 {
        let r = |v: Vec3| side(v, i);
        let (s, e, w) = (r(f.shoulder), r(f.elbow), r(f.wrist));
        let at = on_chest(s);
        let (mid, end) = bend(at, p.hand[i], s.distance(e), e.distance(w), p.elbow[i]);
        // Go from hanging in the chest's frame, so shoulders don't twist when the body leans.
        let q1 = arc(chest_q * (e - s), mid - at) * chest_q;
        let q2 = arc(q1 * (w - e), end - mid) * q1;
        out[ARM as usize + i] = joint(s, at, q1);
        out[FORE as usize + i] = joint(e, mid, q2);
        out[HAND as usize + i] = joint(w, end, q2 * p.palm[i]);
        let (h, k, a) = (r(f.hip), r(f.knee), r(f.ankle));
        let at = hips + p.turn * (h - f.hips);
        let (mid, end) = bend(at, p.foot[i], h.distance(k), k.distance(a), p.turn * v3(if i == 0 { 0.12 } else { -0.12 }, 0.3, 1.0));
        let q1 = arc(p.turn * (k - h), mid - at) * p.turn;
        let q2 = arc(q1 * (a - k), end - mid) * q1;
        out[THIGH as usize + i] = joint(h, at, q1);
        out[SHIN as usize + i] = joint(k, mid, q2);
        out[FOOT as usize + i] = joint(a, end, p.turn * Quat::from_rotation_x(-p.toe[i]));
    }
    out[HELD as usize] = Mat4::from_rotation_translation(p.aim, p.held);
}

// ---------------------------------------------------------------------------------- moving

pub fn rx(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
pub fn ry(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
pub fn rz(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Seconds from asleep to standing.
pub const WAKING: f32 = 0.8;
/// Two unused components in the transposed bone palette, beside the
/// tint. The head mesh stores the per-vertex travel at full closure.
pub fn animate_face(palette: &mut [Mat4], act: Act, clock: f32, seed: u64, speaking: bool) {
    let phase = (seed % 101) as f32 * 0.037;
    let t = clock + phase;
    let blink = (t + 0.26 * (t * 1.5).sin()).rem_euclid(3.81 + phase * 0.32);
    let asleep = matches!(act, Act::Sleep | Act::Die);
    palette[0].w_axis.w = if asleep { 1.0 } else {
        ease((blink - 1.4) / 0.082) * ease((1.63 - blink) / 0.114)
    };
    palette[1].w_axis.w = if speaking && !asleep {
        let syllable = 0.45 + 0.41 * (t * 23.0).sin() + 0.19 * (t * 37.0).sin();
        syllable.clamp(0.0, 1.0) * ease(1.25 + (t * 3.7).cos() * 1.7)
    } else { 0.0 };
}
/// Name of the model, and where its bones are now.
pub fn pose(kind: Kind, act: Act, clock: f32, was: (Act, f32), speed: f32, out: &mut Vec<Mat4>) -> &'static str {
    let kind = kind.bot().map_or(kind, Kind::Robot);
    // Getting up takes longer than anything else.
    let t = ease(clock / if was.0 == Act::Sleep || act == Act::Sleep || act == Act::Sit || was.0 == Act::Sit { WAKING } else { 0.18 });
    if let Kind::Spider | Kind::Beetle = kind {
        let (b, name) = if kind == Kind::Spider { (&SPIDER, "spider") } else { (&BEETLE, "beetle") };
        bug_pose(b, act, clock, was, t, speed, out);
        return name;
    }
    if kind.grazes() {
        return crate::beasts::pose(kind, act, clock, was, t, speed, out);
    }
    if kind == Kind::Fox {
        fox_pose(act, clock, was, t, speed, out);
        return "fox";
    }
    if let Kind::Survivor(Who::Suit(_)) = kind {
        return knight_pose(clock, (clock * 0.43).sin() * 0.4, out);
    }
    let (f, name) = match kind {
        Kind::Haugbui => (&GIANT, "haugbui"),
        // Drawn part by part.
        Kind::Robot(_) => (&MACHINE, ""),
        Kind::Draugur => (&MAN, "draugur"),
        Kind::Raider => (&MAN, "raider"),
        Kind::Ember => (&MAN, "ember"),
        Kind::Survivor(Who::Sigrun) => (&MAN, "sigrun"),
        Kind::Survivor(Who::Bjarki) => (&MAN, "bjarki"),
        Kind::Survivor(Who::Una) => (&MAN, "una"),
        Kind::Survivor(Who::Stella) => (&MAN, "stella"),
        Kind::Survivor(Who::Gunnar) => (&MAN, "gunnar"),
        Kind::Survivor(Who::Ragna) => (&MAN, "ragna"),
        Kind::Survivor(Who::Otto) => (&MAN, "otto"),
        Kind::Survivor(Who::Disa) => (&MAN, "disa"),
        Kind::Survivor(Who::Isleifur) => (&MAN, "isleifur"),
        Kind::Survivor(Who::Hekla) => (&MAN, "hekla"),
        Kind::Survivor(Who::Lulli) => (&MAN, "lulli"),
        Kind::Survivor(Who::Geiri) => (&MAN, "raider_b"),
        Kind::Survivor(Who::Thordis) => (&MAN, "thordis"),
        Kind::Survivor(Who::Marteinn) => (&MAN, "marteinn"),
        Kind::Survivor(Who::Halldor) => (&MAN, "halldor"),
        Kind::Survivor(Who::Settler(n)) => (&MAN, SETTLERS[n as usize % 20]),
        _ => (&MAN, "kari"),
    };
    // Asleep is lying as if dead, but for people, who have something to lie on.
    let lying = |a: Act, t: f32| if a == Act::Sleep && !kind.human() { (Act::Die, 9.0) } else { (a, t) };
    let (act, clock) = lying(act, clock);
    let mut p = biped(f, kind, act, clock, speed);
    if t < 1.0 {
        let (a, b) = lying(was.0, was.1 + clock);
        p = biped(f, kind, a, b, speed).mix(p, t);
    }
    stand(f, &p, out);
    name
}

fn biped(f: &Frame, kind: Kind, act: Act, t: f32, speed: f32) -> Pose {
    use Kind::*;
    let leg = f.hip.y - f.ankle.y;
    let arm = f.shoulder.distance(f.elbow) + f.elbow.distance(f.wrist);
    let beast = matches!(kind, Draugur | Haugbui);
    // Stance.
    let hunch = match kind {
        Draugur => 0.32,
        Haugbui => 0.3,
        Ember => 0.12,
        _ => 0.03,
    };
    let breath = (t * if beast { 2.6 } else { 1.7 }).sin();
    let sink = leg * match kind {
        Draugur => 0.07,
        Haugbui => 0.08,
        Robot(_) => 0.03,
        _ => 0.012,
    };
    let mut p = Pose {
        hips: v3((t * 0.6).sin() * 0.012, -sink, -hunch * leg * 0.12),
        turn: rx(hunch * 0.3),
        chest: rx(hunch * 0.7 + breath * 0.015),
        head: rx(-hunch * 0.8) * ry((t * 0.43).sin() * 0.22),
        hand: [0, 1].map(|i| side(v3(f.shoulder.x + arm * 0.12, f.shoulder.y - arm * 0.965 - sink, f.shoulder.z + arm * (0.08 + hunch * 0.9)), i)),
        elbow: [v3(0.25, 0.0, -1.0), v3(-0.25, 0.0, -1.0)],
        palm: [Quat::IDENTITY; 2],
        foot: [0, 1].map(|i| side(f.ankle + v3(leg * 0.03, 0.0, if i == 0 { leg * 0.05 } else { -leg * 0.05 }), i)),
        toe: [0.0; 2],
        held: Vec3::ZERO,
        aim: Quat::IDENTITY,
    };
    match act {
        Act::Idle | Act::Attack => {}
        Act::Sleep => {
            // On the back, hands on the belly.
            let low = 0.155 + leg * 0.13;
            p.hips = v3(0.0, low - f.hips.y, 0.0);
            p.turn = rx(-1.55);
            p.chest = rx(0.06 + breath * 0.02);
            p.head = rx(0.14) * ry(0.35);
            for i in 0..2 {
                p.foot[i] = side(v3(0.09, 0.2, leg * 0.96), i);
                p.toe[i] = -0.3;
                p.hand[i] = side(v3(0.05, low + 0.17, -0.12 - 0.07 * i as f32), i);
                p.elbow[i] = side(v3(1.0, -0.4, 0.2), i);
            }
        }
        Act::Sit => {
            // On the ground, knees up and arms round them.
            p.hips = v3(0.0, -(f.hips.y - leg * 0.17), 0.0);
            p.turn = rx(-0.12);
            p.chest = rx(0.42 + breath * 0.015);
            p.head = rx(-0.1) * ry((t * 0.43).sin() * 0.3);
            for i in 0..2 {
                p.foot[i] = side(f.ankle + v3(0.03, 0.0, leg * (0.62 + 0.08 * i as f32)), i);
                p.hand[i] = side(v3(0.05, leg * 0.5, leg * 0.5), i);
                p.elbow[i] = side(v3(1.0, -0.3, -0.2), i);
            }
        }
        Act::Walk | Act::Run => {
            let run = act == Act::Run;
            let v = if run { speed } else { 1.3 };
            let stride = leg * if run { 0.62 } else { 0.4 };
            let w = std::f32::consts::PI * v / (2.0 * stride) * if matches!(kind, Robot(_)) { 0.8 } else { 1.0 };
            let ph = [t * w, t * w + std::f32::consts::PI];
            let limp = if kind == Draugur { 0.8 } else { 1.0 };
            for i in 0..2 {
                let (s, c) = ph[i].sin_cos();
                let k = if i == 0 { limp } else { 1.0 };
                p.foot[i] = side(f.ankle, i) + v3(0.0, c.max(0.0) * leg * if run { 0.3 } else { 0.12 } * k, s * stride * k - if run { 0.05 } else { 0.0 });
                p.toe[i] = if s > 0.0 { s * 0.35 } else { s * if run { 0.9 } else { 0.5 } };
                let swing = ph[1 - i].sin();
                if run && !beast {
                    p.hand[i] = side(v3(f.shoulder.x + 0.04, f.shoulder.y - arm * 0.6 + swing.max(0.0) * 0.12, f.shoulder.z + arm * (0.15 + swing * 0.42)), i);
                } else if run {
                    // Reaching for you, elbows hanging.
                    p.elbow[i] = side(v3(0.3, -1.0, -0.1), i);
                    p.hand[i] = side(v3(f.shoulder.x * 0.85, f.shoulder.y - arm * (0.32 - swing * 0.08), f.shoulder.z + arm * (0.78 + swing * 0.12)), i);
                } else {
                    p.hand[i] += v3(0.0, swing.abs() * 0.02, swing * arm * 0.26);
                }
            }
            let lean = if run { 0.22 } else { 0.05 };
            p.hips += v3((ph[0]).cos() * -0.018, (ph[0] * 2.0).cos() * leg * 0.02 - leg * if run { 0.07 } else { 0.03 }, 0.0);
            // Hands that hold something keep the chest still.
            let twist = ph[0].sin() * if matches!(kind, Raider | Robot(_) | Survivor(Who::Hekla | Who::Lulli | Who::Geiri)) { 0.03 } else if run && beast { 0.07 } else { 0.13 };
            p.turn = rx(lean + hunch * 0.3) * ry(-twist);
            p.chest = ry(twist * 2.0) * rx(hunch * 0.6 + lean * 0.4);
            p.head = ry(-twist) * rx(-hunch * 0.8 - lean);
        }
        Act::Die => {
            // Knees give, then onto the back.
            let (a, b) = (ease(t / 0.45), ease((t - 0.25) / 0.5));
            let low = f.hips.y - leg * 0.17;
            p.hips = v3(0.0, -low * (a * 0.45 + b * 0.55), -leg * 0.35 * b);
            p.turn = rx(-1.5 * b + 0.25 * (a - b));
            p.chest = rx(0.3 * (a - b) - 0.04) * rz(0.1 * b);
            p.head = rx(0.5 * (a - b) - 0.12 * b) * ry(0.5 * b);
            for i in 0..2 {
                let s = if i == 0 { 1.0 } else { -1.0 };
                p.foot[i] = side(f.ankle, i) + v3(s * leg * 0.12 * b, 0.02 * b, leg * (0.28 + 0.16 * i as f32) * b);
                p.toe[i] = b * 1.1;
                let end = v3(s * arm * (0.55 + 0.2 * i as f32), 0.06, -leg * 0.35 - (f.shoulder.y - f.hips.y) + arm * (0.1 + 0.6 * i as f32));
                p.hand[i] = p.hand[i].lerp(end, b);
                p.elbow[i] = v3(s, 0.2, 0.0);
            }
        }
    }
    let hit = if act == Act::Attack { t } else { -1.0 };
    match kind {
        // Clawing or clubbing: up and back, then down hard as the blow lands at 0.45 s.
        Draugur | Haugbui | Ember if hit >= 0.0 => {
            let (up, down) = (ease(hit / 0.26), ease((hit - 0.28) / 0.16));
            let high = v3(f.shoulder.x * 0.9, f.shoulder.y + arm * 0.62, f.shoulder.z + arm * 0.1);
            let low = v3(f.shoulder.x * 0.3, f.shoulder.y - arm * 0.45, f.shoulder.z + arm * 0.85);
            for i in 0..2 {
                let one = kind == Ember && i == 0;
                let k = if one { 0.15 } else { 1.0 } * if kind == Draugur && i == 0 { ease((hit - 0.06) / 0.26) } else { up };
                p.hand[i] = p.hand[i].lerp(side(high, i), k).lerp(side(low, i), if one { 0.2 } else { down });
                p.elbow[i] = side(v3(1.0, -0.2, -0.3), i);
            }
            p.turn = rx(-0.12 * up + 0.35 * down);
            p.chest = rx(-0.3 * up + 0.75 * down);
            p.head = rx(0.2 * up - 0.7 * down);
            p.foot[1].z += leg * 0.35 * down;
        }
        Raider | Survivor(Who::Hekla | Who::Lulli | Who::Geiri) if !matches!(act, Act::Die | Act::Sleep) => {
            // Carried low, shouldered to shoot.
            let k = if hit >= 0.0 { ease(hit / 0.25) } else { 0.0 };
            let (a, b) = (v3(-0.02, 1.12, 0.26), v3(-0.13, 1.42, 0.3));
            p.held = a.lerp(b, k) + v3(0.0, p.hips.y, 0.0);
            p.aim = (ry(0.75) * rx(0.42)).slerp(Quat::IDENTITY, k);
            p.hand = [p.held + p.aim * v3(0.0, -0.05, 0.24), p.held + p.aim * v3(0.0, -0.09, -0.06)];
            p.elbow = [v3(0.35, -1.0, 0.0), v3(-0.5, -1.0, -0.4)];
            if k > 0.0 {
                p.chest = ry(0.35 * k) * p.chest;
                p.head = p.head * ry(-0.35 * k) * rz(-0.12 * k);
                p.foot[0].z += 0.16 * k;
                p.foot[1].z -= 0.14 * k;
            }
        }
        Raider | Survivor(Who::Hekla | Who::Lulli | Who::Geiri) => {
            // Drops it.
            let b = ease(t / 0.5);
            p.held = v3(-0.35 * b - 0.02, 1.12 + (0.05 - 1.12) * b * b, 0.3);
            p.aim = ry(0.75 + b) * rx(0.42 * (1.0 - b)) * rz(1.5 * b);
        }
        Robot(b) => {
            let k = if hit >= 0.0 { ease(hit / 0.3) } else { 0.0 };
            if act != Act::Die {
                for i in 0..2 {
                    let s = side(f.shoulder, i);
                    p.hand[i] = s + side(v3(0.08, -arm * 0.62, arm * 0.55), i) + v3(0.0, p.hips.y, 0.0);
                    p.elbow[i] = side(v3(0.8, -0.6, -0.6), i);
                    if b.saws() {
                        // Up, then down.
                        let down = ease((hit - 0.28) / 0.16);
                        p.hand[i] = p.hand[i].lerp(s + side(v3(0.0, arm * 0.5, arm * 0.5), i), k).lerp(s + side(v3(-0.2, -arm * 0.3, arm * 0.85), i), down);
                    }
                }
                if !b.saws() {
                    // The right arm is the gun.
                    p.hand[1] = p.hand[1].lerp(side(f.shoulder, 1) + v3(-0.02, -0.05, arm * 0.93), k);
                }
                p.palm = [Quat::IDENTITY; 2];
                p.chest = Quat::IDENTITY;
                p.head = ry((t * 0.8).sin() * 0.5 * (1.0 - k));
            }
            if b.tracks() || b.hovers() {
                // Nothing under it takes steps.
                let (low, tip) = if act == Act::Die { (ease(t / 0.4), ease((t - 0.1) / 0.5)) } else { (0.0, 0.0) };
                let lift = if b.hovers() { (0.1 + (t * 2.1).sin() * 0.03) * (1.0 - low) - 0.4 * low } else { 0.0 };
                let lean = if b.hovers() && act == Act::Run { 0.2 } else { 0.0 };
                p.hips = v3(0.0, lift, 0.0);
                p.turn = rx(lean) * if b.hovers() { rz(0.9 * tip) } else { Quat::IDENTITY };
                if act == Act::Die {
                    p.chest = rx(0.55 * tip);
                    p.head = rx(0.5 * tip);
                    for i in 0..2 {
                        p.hand[i] = side(v3(f.shoulder.x + 0.1, f.shoulder.y - arm * 0.9, arm * 0.45), i) - v3(0.0, 0.35 * low, 0.0);
                    }
                } else {
                    p.hand.iter_mut().for_each(|h| h.y += lift + leg * 0.03);
                }
            }
        }
        Survivor(_) if act == Act::Idle => {
            // Everyone stands their own way.
            match kind {
                Survivor(Who::Sigrun) => p.hand = [v3(0.09, 1.02, 0.17), v3(-0.02, 1.06, 0.19)],
                Survivor(Who::Bjarki) => p.hand = [v3(0.13, 1.18, 0.16), v3(-0.12, 1.2, 0.18)],
                Survivor(Who::Stella) => p.hand = [v3(0.2, 1.02, -0.02), v3(-0.2, 1.02, -0.02)],
                Survivor(Who::Gunnar) => p.hand[1] = v3(-0.36, 1.12, 0.2),
                Survivor(Who::Ragna | Who::Kari) => p.hand = [v3(0.2, 1.02, -0.02), v3(-0.2, 1.02, -0.02)],
                Survivor(Who::Disa | Who::Isleifur) => p.hand = [v3(0.09, 1.02, 0.17), v3(-0.02, 1.06, 0.19)],
                _ => {}
            }
            p.elbow = [v3(1.0, -0.4, -0.5), v3(-1.0, -0.4, -0.5)];
        }
        _ => {}
    }
    p
}

// ------------------------------------------------------------------------------------- parts

/// One hand hanging along the forearm, palm inwards. `curl` 0 is flat, 1 a fist.
fn hand(c: &mut Clay, f: &Frame, i: usize, k: f32, curl: f32, claw: f32) {
    let (w, d) = (side(f.wrist, i), side(f.wrist - f.elbow, i).normalize());
    let z = (Vec3::Z - d * d.z).normalize();
    let n = d.cross(z) * if i == 0 { 1.0 } else { -1.0 };
    let at = |a: f32, b: f32, h: f32| (w + (d * a + z * b + n * h) * k).to_array();
    c.bone = HAND + i as u8;
    c.k = 0.012 * k;
    c.cap(at(-0.03, 0.0, 0.0), at(0.02, 0.0, 0.0), 0.027 * k, 0.024 * k).k(0.02 * k);
    for q in [-0.024, 0.0, 0.024] {
        c.cap(at(0.02, q * 0.7, 0.0), at(0.082, q, 0.0), 0.0165 * k, 0.0145 * k);
    }
    for j in 0..4 {
        let q = 0.03 - 0.02 * j as f32;
        let l = [0.037, 0.042, 0.039, 0.03][j] * (1.0 + claw * 0.35);
        let (a1, a2) = (0.35 + curl * 1.1, 0.75 + curl * 1.9);
        let p1 = [0.088 + l * a1.cos(), l * a1.sin()];
        let p2 = [p1[0] + l * a2.cos(), p1[1] + l * a2.sin()];
        c.cap(at(0.088, q, 0.0), at(p1[0], q * 1.05, p1[1]), 0.0105 * k, 0.0095 * k).k(0.006 * k);
        let tip = c.cap(at(p1[0], q * 1.05, p1[1]), at(p2[0], q * 1.05, p2[1]), 0.0095 * k, 0.0075 * k).k(0.006 * k);
        if claw > 0.0 {
            let dark = tip.col * 0.25;
            let a3 = a2 + 0.3;
            c.cap(at(p2[0], q * 1.05, p2[1]), at(p2[0] + 0.03 * a3.cos(), q * 1.05, p2[1] + 0.03 * a3.sin()), 0.006 * k, 0.002 * k).k(0.003 * k).col(dark);
        }
    }
    c.cap(at(0.03, 0.028, 0.004), at(0.066, 0.05, 0.016), 0.0135 * k, 0.0115 * k);
    c.cap(at(0.066, 0.05, 0.016), at(0.095, 0.046, 0.034), 0.0115 * k, 0.0085 * k).k(0.006 * k);
}

/// Trunk in clothes `t` thicker than the body.
pub fn trunk(c: &mut Clay, t: f32, belly: f32, bust: f32) {
    c.k = 0.06;
    c.bone = HIPS;
    c.cap([-0.06, 0.93, -0.005], [0.06, 0.93, -0.005], 0.1 + t, 0.1 + t).s(1.0, 1.0, 0.95);
    c.cap([0.0, 0.98, 0.0], [0.0, 1.08, 0.0], 0.108 + t, 0.108 + t).s(1.12, 1.0, 0.84);
    c.bone = CHEST;
    c.cap([0.0, 1.12, 0.0], [0.0, 1.34, -0.01], 0.115 + t, 0.132 + t).s(1.14, 1.0, 0.8);
    c.cap([-0.13, 1.405, -0.014], [0.13, 1.405, -0.014], 0.056 + t, 0.056 + t);
    c.cap([0.0, 1.36, -0.02], [0.0, 1.47, -0.022], 0.09 + t, 0.058 + t);
    if belly > 0.0 {
        c.bone = HIPS;
        c.ball([0.0, 1.03, 0.045], [0.12 + t + belly * 0.3, 0.12, 0.08 + t + belly]);
    }
    for s in [-1.0, 1.0] {
        c.ball([s * 0.065, 1.285, 0.065], [0.07 + t * 0.6, 0.065, 0.04 + t * 0.6 + bust]).on(CHEST).k(0.045 + t);
    }
}
pub fn sleeves(c: &mut Clay, f: &Frame, t: f32) {
    for i in 0..2 {
        let (s, e, w) = (side(f.shoulder, i).to_array(), side(f.elbow, i).to_array(), side(f.wrist, i));
        c.cap(s, e, 0.055 + t, 0.043 + t).on(ARM + i as u8).k(0.03);
        c.ball((side(f.shoulder, i) + v3(0.0, 0.005, 0.0)).to_array(), [0.06 + t * 0.75, 0.057 + t * 0.75, 0.06 + t * 0.75]).on(ARM + i as u8).k(0.03);
        c.cap(e, w.lerp(Vec3::from(e), 0.06).to_array(), 0.044 + t, 0.031 + t).on(FORE + i as u8).k(0.03);
    }
}
pub fn trousers(c: &mut Clay, f: &Frame, t: f32) {
    c.k = 0.04;
    c.cap([-0.06, 0.92, -0.008], [0.06, 0.92, -0.008], 0.102 + t, 0.102 + t).on(HIPS);
    c.cap([0.0, 0.96, 0.0], [0.0, 1.03, 0.0], 0.108 + t, 0.106 + t).s(1.12, 1.0, 0.86).on(HIPS);
    for i in 0..2 {
        let (h, k, a) = (side(f.hip, i), side(f.knee, i), side(f.ankle, i));
        c.cap(h.to_array(), k.to_array(), 0.086 + t, 0.058 + t).on(THIGH + i as u8);
        c.cap(k.to_array(), (a + v3(0.0, 0.03, 0.0)).to_array(), 0.056 + t, 0.044 + t).on(SHIN + i as u8);
        c.ball((k.lerp(a, 0.28) + v3(0.0, 0.0, -0.022)).to_array(), [0.045 + t, 0.09, 0.045 + t]).on(SHIN + i as u8);
    }
}
pub fn boots(m: &mut Rigged, f: &Frame, col: Vec3, high: f32) -> Clay {
    let mut c = Clay::new(col);
    for i in 0..2 {
        let a = side(f.ankle, i);
        let p = |x: f32, y: f32, z: f32| (a + side(v3(x, y, z), i)).to_array();
        c.bone = SHIN + i as u8;
        c.cap(p(0.0, high, -0.005), p(0.0, 0.0, 0.0), 0.062, 0.05).k(0.02);
        c.cap(p(0.0, high, -0.005), p(0.0, high + 0.012, -0.005), 0.066, 0.066).k(0.006).col(col * 0.8);
        c.bone = FOOT + i as u8;
        c.cap(p(0.0, -0.045, -0.045), p(0.006, -0.052, 0.13), 0.043, 0.042).k(0.03);
        c.cap(p(0.0, -0.01, 0.0), p(0.004, -0.04, 0.09), 0.045, 0.036).k(0.03);
        c.slab(p(0.003, -0.115, 0.05), [0.2, 0.031, 0.3], 0.004, Quat::IDENTITY).cut().k(0.004);
    }
    c.mesh(m, 0.0162, Mat::Leather, &|p, c| if p.y < 0.026 { c * 0.35 } else { c });
    c
}
/// Strap or belt: a band around an ellipse.
fn band(m: &mut Rigged, bone: u8, mat: Mat, o: Vec3, r: Vec2, h: f32, tilt: Quat, col: Vec3) {
    let k = m.geo.v.len();
    m.lathe(mat, Vec3::ZERO, Vec3::Y, &[[0.97, -h], [1.0, -h], [1.0, h], [0.97, h]], 28, col);
    for v in &mut m.geo.v[k..] {
        let p = Vec3::from(v.pos);
        v.pos = (o + tilt * v3(p.x * r.x, p.y, p.z * r.y)).to_array();
    }
    m.bind(bone);
}

// ----------------------------------------------------------------------------------- people

/// Everything except clothes: head, hair and hands.
fn person(m: &mut Rigged, open: &mut Rigged, look: &Look, curl: f32, gloves: Option<Vec3>) {
    head(m, open, look);
    let mut c = Clay::new(gloves.unwrap_or(look.face.skin * 0.92));
    c.bend = 0.03;
    for i in 0..2 {
        hand(&mut c, &MAN, i, if gloves.is_some() { 1.1 } else { 1.0 }, curl, 0.0);
    }
    c.mesh(m, 0.0065, if gloves.is_some() { Mat::Leather } else { Mat::Skin }, &|p, c| c * (0.85 + 0.3 * noise3(p * 60.0)));
}
/// Faces and hair of those who have a name.
fn look(name: &str) -> Look {
    // Habitual expression and proportions at rest. The height of the
    // mouth is independent of both the jaw length and the nose.
    let (set, quirk, arch, freckles, philtrum, parted) = match name {
        "sigrun" => (0.26, -0.45, 0.46, 0.54, -2.8, 0.0),
        "bjarki" => (-0.07, 0.16, -0.89, 0.16, 2.0, 0.0),
        "una" => (0.02, 0.08, 0.76, 1.0, -1.4, 0.92),
        "stella" => (-0.66, -0.41, -0.51, 0.72, 3.4, 0.0),
        "gunnar" => (0.88, 0.21, -0.59, 0.45, 1.6, 0.55),
        "ragna" => (-0.08, -0.29, 0.91, 0.19, -2.3, 0.0),
        "otto" => (-0.87, 0.36, -0.91, 0.23, 3.3, 0.23),
        "disa" => (1.07, -0.36, 0.58, 0.71, -0.6, 0.43),
        "isleifur" => (-0.18, 0.85, 0.96, 0.37, 4.1, 1.0),
        "hekla" => (0.38, -1.08, -0.82, 0.7, -3.6, 0.04),
        "marteinn" => (-0.5, 0.26, 0.21, 0.15, 3.8, 0.0),
        "thordis" => (0.04, 0.55, 0.29, 0.32, 1.8, 0.64),
        "lulli" => (0.89, 0.74, -0.14, 0.07, -0.4, 0.16),
        "halldor" => (-0.51, -0.27, -0.69, 0.08, 2.0, 1.08),
        _ => (-0.43, 0.29, -0.85, 0.28, 0.0, 0.0),
    };
    let f = |skin: Vec3, eye: Vec3, old: f32| Face {
        old, set, quirk, arch, freckles, philtrum, parted, ..Face::new(PALE * skin, eye)
    };
    let h = Hair::new;
    let (blue, brown, green) = (v3(0.095, 0.175, 0.235), v3(0.105, 0.057, 0.023), v3(0.085, 0.14, 0.074));
    match name {
        "sigrun" => Look { face: Face { wide: -0.35, jaw: -0.54, chin: 0.04, cheek: 0.72, full: -0.55, long: 0.32, nose: 0.36, hump: 0.54, lips: -0.48, mouth: 0.18, apart: 0.22, slant: -0.22, big: -0.12, ..f(v3(0.99, 0.94, 0.92), blue, 0.88) }, hair: Hair { thin: 0.25, mess: 0.23, ..h(v3(0.32, 0.305, 0.28), Style::Braid, 0.32) } },
        "bjarki" => Look { face: Face { jaw: 0.67, wide: 0.63, long: -0.13, chin: 0.36, brow: 0.67, nose: 0.63, hump: 0.75, nostril: 0.32, full: 0.19, apart: 0.34, big: -0.38, lips: -0.26, stubble: 0.53, ..f(v3(0.95, 0.9, 0.88), brown, 0.53) }, hair: Hair { thin: 0.65, beard: 0.031, lip: 0.012, mess: 0.12, ..h(v3(0.076, 0.048, 0.028), Style::Parted(0.02), 0.082) } },
        "una" => Look { face: Face { wide: -0.18, jaw: -0.58, chin: -0.35, full: 0.52, cheek: 0.22, brow: -0.62, nose: -0.65, nostril: -0.36, hump: -0.72, lips: 0.54, mouth: -0.5, apart: 0.49, big: 0.56, long: -0.45, slant: 0.38, ears: 0.4, ..f(v3(1.0, 0.95, 0.92), v3(0.076, 0.158, 0.116), 0.04) }, hair: Hair { lift: 0.36, curl: 0.57, mess: 0.49, ..h(v3(0.255, 0.082, 0.026), Style::Parted(-0.019), 0.157) } },
        "stella" => Look { face: Face { jaw: 0.64, chin: 0.43, cheek: 0.8, brow: 0.22, nose: 0.46, long: 0.24, full: -0.63, mouth: 0.71, lips: -0.39, big: -0.48, slant: -0.39, hump: 0.18, ..f(v3(0.95, 0.84, 0.81), v3(0.11, 0.16, 0.19), 0.7) }, hair: Hair { hat: Some(0.066), curl: 0.22, mess: 0.31, ..h(v3(0.25, 0.202, 0.135), Style::Parted(0.0), 0.167) } },
        "gunnar" => Look { face: Face { jaw: 0.83, wide: 0.82, full: 0.96, nose: 0.82, nostril: 1.0, ears: 0.8, brow: 0.5, long: -0.54, slant: -0.62, big: -0.45, mouth: 0.5, ..f(v3(0.98, 0.85, 0.8), blue, 1.0) }, hair: Hair { beard: 0.08, lip: 0.022, curl: 0.4, hat: Some(0.066), ..h(v3(0.42, 0.4, 0.36), Style::Short, 0.05) } },
        "ragna" => Look { face: Face { jaw: -0.16, chin: 0.27, cheek: 0.91, full: -0.21, lips: 0.84, nostril: 0.72, nose: -0.25, hump: -0.48, mouth: 0.6, slant: 0.53, wide: 0.45, long: -0.18, apart: 0.24, brow: -0.19, ..f(v3(0.4, 0.34, 0.3), v3(0.09, 0.05, 0.025), 0.5) }, hair: Hair { curl: 0.8, ..h(v3(0.02, 0.018, 0.018), Style::Bun, 0.1) } },
        "otto" => Look { face: Face { long: 0.54, wide: -0.28, jaw: 0.43, full: -0.87, nose: 0.94, hump: 0.95, nostril: -0.21, ears: 1.0, chin: 0.64, brow: 0.46, slant: -0.53, big: -0.26, stubble: 0.7, ..f(v3(0.98, 0.9, 0.88), v3(0.12, 0.2, 0.26), 1.0) }, hair: Hair { beard: 0.02, lip: 0.02, mess: 0.6, ..h(v3(0.32, 0.31, 0.29), Style::Ring, 0.05) } },
        "disa" => Look { face: Face { jaw: -0.19, chin: -0.45, wide: 0.43, long: -0.63, full: 0.8, cheek: 0.2, nose: -0.63, nostril: -0.19, hump: -0.48, lips: 0.38, mouth: 0.37, big: 0.42, apart: 0.64, brow: -0.46, ..f(v3(1.0, 0.9, 0.86), v3(0.09, 0.16, 0.24), 0.2) }, hair: Hair { mess: 0.4, ..h(v3(0.4, 0.29, 0.13), Style::Plaits, 0.28) } },
        "isleifur" => Look { face: Face { long: 1.0, wide: -0.6, jaw: -0.4, chin: -0.4, full: -0.8, nose: 0.8, brow: 0.3, apart: -0.5, big: 0.6, stubble: 0.4, ..f(v3(1.0, 0.9, 0.85), blue, 0.85) }, hair: Hair { mess: 0.9, curl: 0.5, thin: 0.7, ..h(v3(0.5, 0.49, 0.45), Style::Wild, 0.12) } },
        "hekla" => Look { face: Face { wide: -0.22, long: -0.31, jaw: 0.06, cheek: 0.78, brow: 0.22, full: -0.32, slant: 0.76, big: -0.14, apart: -0.32, nose: 0.09, hump: -0.18, nostril: 0.23, lips: 0.28, mouth: 0.57, chin: -0.06, ..f(v3(0.91, 0.82, 0.76), v3(0.092, 0.142, 0.151), 0.27) }, hair: Hair { mess: 0.29, lift: 0.45, ..h(v3(0.039, 0.025, 0.016), Style::Mohawk, 0.075) } },
        "marteinn" => Look { face: Face { wide: 0.69, long: -0.43, full: 0.9, jaw: 0.24, nose: 0.42, nostril: 0.8, hump: -0.43, ears: 0.7, chin: -0.68, slant: -0.4, apart: -0.38, big: -0.39, stubble: 0.5, ..f(v3(1.0, 0.84, 0.78), v3(0.12, 0.16, 0.2), 0.9) }, hair: Hair { thin: 0.9, lip: 0.024, ..h(v3(0.42, 0.41, 0.39), Style::Back, 0.1) } },
        "thordis" => Look { face: Face { jaw: 0.79, wide: 0.33, long: -0.39, cheek: 0.38, full: 0.25, nose: 0.16, nostril: -0.29, lips: -0.11, mouth: -0.34, chin: 0.48, brow: 0.1, big: -0.25, apart: -0.28, ..f(v3(0.98, 0.88, 0.84), blue, 0.6) }, hair: h(v3(0.2, 0.15, 0.09), Style::Bun, 0.1) },
        "lulli" => Look { face: Face { wide: 0.39, long: -0.27, full: 0.58, jaw: -0.39, chin: -0.3, nose: 0.27, lips: 0.3, mouth: 0.6, ears: 0.5, big: -0.22, slant: 0.24, brow: 0.18, ..f(v3(1.0, 0.88, 0.83), brown, 0.45) }, hair: Hair { lip: 0.014, ..h(v3(0.08, 0.06, 0.045), Style::Parted(0.02), 0.07) } },
        // The dead do not comb their hair.
        "halldor" => Look { face: Face { long: 0.5, full: -1.2, cheek: 0.6, jaw: 0.1, nose: 0.4, brow: 0.7, stubble: 0.8, ..f(v3(0.72, 0.8, 0.8), v3(0.3, 0.32, 0.32), 0.9) }, hair: Hair { mess: 0.6, ..h(v3(0.2, 0.19, 0.18), Style::Parted(0.015), 0.19) } },
        _ => Look { face: Face { jaw: 1.0, wide: 0.7, brow: 1.0, chin: 0.7, nose: 0.4, hump: 0.8, nostril: 0.7, full: 0.2, ears: -0.4, stubble: 0.8, ..f(v3(0.8, 0.72, 0.68), green, 0.4) }, hair: Hair { beard: 0.055, lip: 0.02, curl: 0.5, hat: Some(0.05), ..h(v3(0.07, 0.04, 0.025), Style::Short, 0.05) } },
    }
}
/// Two hats among the settlers, by number.
fn hat(m: &mut Rigged, n: usize) {
    match n {
        1 => beanie(m, v3(0.09, 0.12, 0.2)),
        2 => flat_cap(m, v3(0.14, 0.115, 0.08)),
        _ => hard_hat(m, v3(0.6, 0.55, 0.5)),
    }
}
pub const SETTLERS: [&str; 20] = ["settler_0", "settler_1", "settler_2", "settler_3", "settler_4", "settler_5", "settler_6", "settler_7", "settler_8", "settler_9", "settler_10", "settler_11", "settler_12", "settler_13", "settler_14", "settler_15", "settler_16", "settler_17", "settler_18", "settler_19"];
/// Head and hands of a settler. Outfits are models of their own.
fn settler(detail: f32, n: usize) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged { detail, ..default() });
    // As the names in npc.rs go: two women, then two men. Every one has the next hairstyle.
    let mut look = dealt((n / 4 * 2 + n % 2) as u64, n % 4 < 2);
    let on = [0, 0, 0, 1, 0, 0, 2, 0, 0, 0, 3, 0, 1, 0, 0, 0][n % 16];
    if on > 0 {
        look.hair.hat = Some(0.052);
        hat(&mut m, on);
    }
    person(&mut m, &mut open, &look, 0.45, None);
    [m, open]
}
pub fn cloth(col: Vec3) -> Clay {
    let mut c = Clay::new(col);
    c.rough = (0.0055, v3(17.0, 9.0, 17.0));
    c
}

fn sigrun(m: &mut Rigged, open: &mut Rigged) {
    person(m, open, &look("sigrun"), 0.35, None);
    jumper(m, v3(0.2, 0.185, 0.165), Some(0.0), 0.012);
    pants(m, v3(0.06, 0.055, 0.05), false, 0.0);
    work_boots(m, v3(0.07, 0.045, 0.03), false);
    band(m, HIPS, Mat::Leather, v3(0.0, 0.99, 0.0), Vec2::new(0.15, 0.121), 0.02, Quat::IDENTITY, v3(0.09, 0.05, 0.03));
    // The warden's keys.
    m.lathe(Mat::Steel, v3(0.13, 0.95, 0.06), v3(1.0, 0.0, 0.5), &[[0.018, -0.002], [0.022, -0.002], [0.022, 0.002], [0.018, 0.002]], 12, Vec3::splat(0.3));
    for i in 0..4 {
        m.slab(Mat::Steel, v3(0.135, 0.915 - 0.004 * i as f32, 0.05 + i as f32 * 0.008), v3(0.0015, 0.03, 0.004), 0.001, rx(0.2 * i as f32 - 0.3), v3(0.3, 0.26, 0.18));
    }
    m.bind(HIPS);
}

fn bjarki(m: &mut Rigged, open: &mut Rigged) {
    person(m, open, &look("bjarki"), 0.45, None);
    // White coat gone grey, over a dark jumper.
    jumper(m, v3(0.09, 0.1, 0.11), None, 0.0);
    long_coat(m, v3(0.42, 0.4, 0.35), 0.62);
    pants(m, v3(0.07, 0.075, 0.09), false, 0.0);
    work_boots(m, v3(0.05, 0.04, 0.035), false);
    // Armband with a cross.
    let mut arm = Clay::new(Vec3::ONE);
    sleeves(&mut arm, &MAN, 0.022);
    let (s, d) = (MAN.shoulder, (MAN.elbow - MAN.shoulder).normalize());
    let (u, v) = d.any_orthonormal_pair();
    let ring: Vec<Vec3> = (0..=16).map(|i| i as f32 * 0.3927).map(|a| s + d * 0.14 + (u * a.cos() + v * a.sin()) * 0.2).collect();
    arm.lay(m, &ring, 0.085, 0.004, Mat::Cloth, Vec3::splat(0.55));
    let out = v3(0.75, 0.45, 0.5);
    for (a, b, w) in [(d * 0.112, d * 0.168, 0.02), (d * 0.14 - Vec3::Z * 0.028 + v3(0.02, 0.012, 0.0), d * 0.14 + Vec3::Z * 0.028 - v3(0.02, 0.012, 0.0), 0.02)] {
        arm.lay(m, &[s + a + out * 0.12, s + (a + b) / 2.0 + out * 0.12, s + b + out * 0.12], w, 0.006, Mat::Cloth, v3(0.42, 0.03, 0.02));
    }
    glasses(m, v3(0.05, 0.05, 0.05), false);
    // Stethoscope.
    let hose: Vec<Vec3> = [[-0.075, 1.5, -0.04], [-0.085, 1.49, 0.03], [-0.07, 1.4, 0.125], [-0.02, 1.27, 0.17], [0.03, 1.24, 0.175], [0.07, 1.34, 0.158], [0.085, 1.45, 0.09], [0.075, 1.5, -0.03]].map(Vec3::from).to_vec();
    m.pipe(Mat::Plastic, &curve(&hose, 5), 0.0045, 6, v3(0.02, 0.02, 0.025));
    m.lathe(Mat::Steel, v3(0.0, 1.25, 0.173), Vec3::Z, &[[0.0, 0.0], [0.019, 0.0], [0.019, 0.01], [0.0, 0.012]], 14, Vec3::splat(0.35));
    m.bind(CHEST);
    satchel(m, v3(0.3, 0.29, 0.24));
}
/// Round wire spectacles, some mended at the bridge.
fn glasses(m: &mut Rigged, wire: Vec3, mended: bool) {
    for s in [-1.0, 1.0] {
        let o = EYES + v3(s * 0.032, -0.002, 0.092);
        let ring: Vec<Vec3> = (0..=24).map(|i| i as f32 / 24.0 * 6.2832)
            .map(|a| o + v3(a.cos() * 0.0215, a.sin() * 0.019,
                -a.cos() * s * 0.0042 - a.sin() * 0.00065)).collect();
        m.pipe(Mat::Steel, &ring, 0.00125, 5, wire);
        m.pipe(Mat::Steel, &[
            o + v3(s * 0.021, 0.004, -0.0042),
            EYES + v3(s * 0.067, 0.005, 0.071),
            EYES + v3(s * 0.078, 0.008, 0.035),
            EYES + v3(s * 0.08, 0.009, -0.011),
            EYES + v3(s * 0.079, 0.003, -0.025),
        ], 0.00125, 5, wire);
    }
    // Saddle bridge: bend back from the inner rims to sit on the
    // sides of the nose, then over the glabella.
    m.pipe(Mat::Steel, &[
        EYES + v3(-0.0107, 0.0015, 0.096),
        EYES + v3(-0.0083, 0.001, 0.089),
        EYES + v3(-0.0067, 0.0005, 0.0858),
        EYES + v3(-0.0048, 0.0038, 0.0901),
        EYES + v3(0.0, 0.0057, 0.0925),
        EYES + v3(0.0048, 0.0038, 0.0901),
        EYES + v3(0.0067, 0.0005, 0.0858),
        EYES + v3(0.0083, 0.001, 0.089),
        EYES + v3(0.0107, 0.0015, 0.096),
    ], 0.00125, 5, wire);
    if mended {
        m.slab(Mat::Cloth, EYES + v3(0.0, 0.0045, 0.092), v3(0.0073, 0.0033, 0.0027), 0.001, Quat::IDENTITY, v3(0.5, 0.45, 0.35));
    }
    m.bind(HEAD);
}

fn una(m: &mut Rigged, open: &mut Rigged) {
    person(m, open, &look("una"), 0.3, None);
    oilskin(m, v3(0.5, 0.17, 0.028));
    let mut c = cloth(v3(0.36, 0.12, 0.024));
    trousers(&mut c, &MAN, 0.018);
    c.mesh(m, 0.0203, Mat::Plastic, &|_, c| c);
    boots(m, &MAN, v3(0.03, 0.05, 0.03), 0.26);
}

fn stella(m: &mut Rigged, open: &mut Rigged) {
    person(m, open, &look("stella"), 0.8, None);
    // Navy roll-neck under a skipper's coat.
    jumper(m, v3(0.03, 0.045, 0.085), None, 0.012);
    long_coat(m, v3(0.1, 0.095, 0.085), 0.7);
    pants(m, v3(0.05, 0.05, 0.06), false, 0.0);
    boots(m, &MAN, v3(0.035, 0.035, 0.03), 0.24);
    // Cap.
    let at = EYES;
    m.lathe(Mat::Cloth, at + v3(0.0, 0.058, -0.012), v3(0.0, 1.0, -0.12), &[[0.0915, 0.0], [0.0925, 0.028], [0.114, 0.05], [0.112, 0.062], [0.08, 0.075], [0.0, 0.079]], 24, v3(0.025, 0.03, 0.05));
    m.lathe(Mat::Leather, at + v3(0.0, 0.058, -0.012), v3(0.0, 1.0, -0.12), &[[0.0925, 0.002], [0.0945, 0.002], [0.0945, 0.02], [0.0925, 0.02]], 24, v3(0.015, 0.015, 0.015));
    let peak: Vec<Vec3> = (0..=10).map(|i| (i as f32 / 10.0 - 0.5) * 2.1).map(|a| v3(a.sin(), 0.0, a.cos())).collect();
    for w in peak.windows(2) {
        let o = at + v3(0.0, 0.066, -0.012);
        let e = |d: Vec3, r: f32, y: f32| o + v3(d.x * r, y, d.z * r);
        let reach = |d: Vec3| 0.0935 + 0.05 * ((d.z - 0.45) / 0.55).max(0.0).sqrt();
        for f in [0.0, -0.004] {
            let q = [e(w[0], 0.0925, f), e(w[0], reach(w[0]), f - 0.02), e(w[1], reach(w[1]), f - 0.02), e(w[1], 0.0925, f)];
            m.geo.m(Mat::Leather);
            if f == 0.0 { m.geo.fan(&q, &[Vec2::ZERO; 4], v3(0.015, 0.015, 0.015)) } else { m.geo.fan(&[q[3], q[2], q[1], q[0]], &[Vec2::ZERO; 4], v3(0.012, 0.012, 0.012)) }
        }
    }
    m.lathe(Mat::Steel, at + v3(0.0, 0.092, 0.09), v3(0.0, 0.3, 1.0), &[[0.0, 0.0], [0.012, 0.0], [0.012, 0.003], [0.0, 0.006]], 10, v3(0.4, 0.3, 0.1));
    m.bind(HEAD);
    for s in [-1.0, 1.0] {
        for y in [1.28, 1.18, 1.08] {
            m.lathe(Mat::Steel, v3(s * 0.095, y, 0.152), Vec3::Z, &[[0.011, 0.0], [0.011, 0.005], [0.0, 0.008]], 8, v3(0.35, 0.26, 0.1));
        }
    }
    m.bind(CHEST);
}

fn gunnar(m: &mut Rigged, open: &mut Rigged) {
    person(m, open, &look("gunnar"), 0.75, Some(v3(0.2, 0.15, 0.07)));
    // Checked shirt, green apron.
    shirt(m, v3(0.3, 0.07, 0.05), CHECKS, 0.05, true);
    let green = v3(0.075, 0.1, 0.05);
    let mut c = cloth(green);
    c.rough.0 = 0.004;
    c.k = 0.05;
    c.cap([0.0, 1.08, 0.012], [0.0, 1.31, 0.008], 0.14, 0.145).s(1.0, 1.0, 1.0).on(CHEST);
    c.ball([0.0, 1.03, 0.05], [0.158, 0.13, 0.15]).on(HIPS);
    c.cap([0.0, 0.98, 0.01], [0.0, 0.62, 0.02], 0.14, 0.15).s(1.1, 1.0, 0.95).on(HIPS);
    c.slab([0.0, 1.0, -0.1], [0.4, 0.7, 0.13], 0.01, Quat::IDENTITY).cut().k(0.01);
    c.slab([0.0, 0.42, 0.0], [0.4, 0.15, 0.4], 0.01, Quat::IDENTITY).cut().k(0.01);
    c.mesh(m, 0.0162, Mat::Cloth, &|p, c| if p.y < 0.85 { c.lerp(v3(0.06, 0.045, 0.03), 0.6 * noise3(p * 12.0)) } else { c });
    c.lay(m, &curve(&[v3(-0.1, 1.0, 0.5), v3(-0.1, 0.86, 0.5), v3(0.1, 0.86, 0.5), v3(0.1, 1.0, 0.5)], 4), 0.004, 0.0015, Mat::Cloth, green * 0.5);
    for s in [-1.0, 1.0] {
        m.pipe(Mat::Leather, &curve(&[v3(s * 0.09, 1.36, 0.125), v3(s * 0.085, 1.45, 0.075), v3(s * 0.075, 1.5, 0.0), v3(s * 0.05, 1.49, -0.1)], 4), 0.008, 5, v3(0.09, 0.055, 0.03));
    }
    m.bind(CHEST);
    pants(m, v3(0.1, 0.085, 0.06), false, 0.0);
    boots(m, &MAN, v3(0.04, 0.06, 0.035), 0.24);
    // Straw hat.
    let at = EYES;
    m.lathe(Mat::Cloth, at + v3(0.0, 0.062, -0.01), v3(0.0, 1.0, -0.08), &[[0.097, -0.004], [0.2, -0.02], [0.203, -0.014], [0.102, 0.004], [0.092, 0.06], [0.075, 0.085], [0.0, 0.09]], 28, v3(0.36, 0.27, 0.13));
    m.lathe(Mat::Cloth, at + v3(0.0, 0.066, -0.01), v3(0.0, 1.0, -0.08), &[[0.0, -0.007], [0.2, -0.0245]].map(|p: [f32; 2]| [p[0], p[1]]).into_iter().rev().collect::<Vec<_>>(), 28, v3(0.2, 0.15, 0.08));
    m.lathe(Mat::Leather, at + v3(0.0, 0.066, -0.01), v3(0.0, 1.0, -0.08), &[[0.1025, 0.002], [0.1, 0.024]], 28, v3(0.1, 0.04, 0.02));
    m.bind(HEAD);
    // Leaning on a hoe.
    let grip = side(MAN.wrist, 1) + side(MAN.wrist - MAN.elbow, 1).normalize() * 0.085;
    let d = v3(0.35, 0.35, 0.93).normalize();
    m.pipe(Mat::Planks, &[grip - d * 1.12, grip + d * 0.35], 0.014, 7, v3(0.4, 0.33, 0.22));
    m.bind(HAND + 1);
}

/// The people of Skrot, dressed from the same heap.
fn citizen(m: &mut Rigged, open: &mut Rigged, name: &str) {
    person(m, open, &look(name), 0.45, match name {
        "otto" => Some(v3(0.1, 0.07, 0.04)),
        "isleifur" => Some(v3(0.4, 0.13, 0.03)),
        _ => None,
    });
    let brown = v3(0.045, 0.035, 0.025);
    match name {
        "ragna" => {
            jumper(m, v3(0.3, 0.27, 0.2), None, 0.012);
            long_coat(m, v3(0.24, 0.05, 0.045), 0.6);
            pants(m, v3(0.05, 0.05, 0.055), false, 0.0);
            work_boots(m, brown, false);
        }
        "otto" => {
            fatigues(m, v3(0.3, 0.22, 0.06), 0.0);
            pants(m, v3(0.09, 0.08, 0.06), true, 0.0);
            work_boots(m, brown, true);
            goggles(m);
        }
        "disa" => {
            shirt(m, v3(0.38, 0.36, 0.32), STRIPES, 0.0, true);
            overalls(m, v3(0.08, 0.16, 0.19));
            sneakers(m, v3(0.35, 0.3, 0.05));
        }
        "isleifur" => {
            shirt(m, v3(0.16, 0.08, 0.06), 0.0, 0.0, true);
            long_coat(m, v3(0.46, 0.45, 0.4), 0.58);
            pants(m, v3(0.08, 0.075, 0.07), false, 0.0);
            sneakers(m, v3(0.1, 0.1, 0.11));
            glasses(m, v3(0.25, 0.25, 0.25), true);
        }
        "hekla" => {
            fatigues(m, v3(0.12, 0.13, 0.08), BLOTS);
            vest(m, v3(0.05, 0.055, 0.05));
            pants(m, v3(0.12, 0.13, 0.08), true, BLOTS);
            work_boots(m, brown, false);
            carbine(m);
            m.bind(HELD);
        }
        "thordis" => {
            shirt(m, v3(0.36, 0.35, 0.32), 0.0, 0.0, true);
            overalls(m, v3(0.05, 0.08, 0.17));
            work_boots(m, brown, true);
            glasses(m, v3(0.05, 0.05, 0.05), true);
        }
        "lulli" => {
            shirt(m, v3(0.2, 0.28, 0.36), 0.0, 0.0, true);
            long_coat(m, v3(0.6, 0.6, 0.58), 0.58);
            pants(m, v3(0.06, 0.06, 0.07), false, 0.0);
            work_boots(m, brown, false);
            glasses(m, v3(0.05, 0.05, 0.05), true);
            carbine(m);
            m.bind(HELD);
        }
        "marteinn" => {
            jumper(m, v3(0.26, 0.05, 0.05), Some(3.0), 0.0);
            pants(m, v3(0.05, 0.05, 0.06), false, 0.0);
            work_boots(m, brown, false);
        }
        "halldor" => {
            shirt(m, v3(0.3, 0.3, 0.28), 0.0, 0.0, true);
            pants(m, v3(0.13, 0.14, 0.17), false, 0.0);
            work_boots(m, v3(0.03, 0.03, 0.03), false);
        }
        _ => {
            parka(m, open, v3(0.12, 0.1, 0.07));
            pants(m, v3(0.1, 0.095, 0.075), true, 0.0);
            work_boots(m, brown, true);
            beanie(m, v3(0.2, 0.06, 0.03));
            sign(m, true);
        }
    }
}

/// Coat tails, following the thighs.
pub fn skirt(c: &mut Clay, hem: f32, r: f32) {
    for i in 0..2 {
        let x = if i == 0 { 1.0 } else { -1.0 };
        c.cap([x * 0.06, 0.96, -0.01], [x * 0.085, hem, -0.012], r * 0.88, r * 0.92).s(1.0, 1.0, 0.95).on(THIGH + i).k(0.05);
    }
    c.slab([0.0, hem - 0.17, 0.0], [0.5, 0.17, 0.5], 0.01, Quat::IDENTITY).cut().k(0.012);
}
fn satchel(m: &mut Rigged, col: Vec3) {
    m.slab(Mat::Cloth, v3(-0.21, 0.9, 0.0), v3(0.05, 0.1, 0.13), 0.02, rz(-0.08), col);
    m.slab(Mat::Cloth, v3(-0.262, 0.93, 0.0), v3(0.008, 0.075, 0.132), 0.006, rz(-0.08), col * 0.85);
    m.slab(Mat::Paint, v3(-0.271, 0.92, 0.0), v3(0.003, 0.012, 0.036), 0.001, rz(-0.08), v3(0.4, 0.03, 0.02));
    m.slab(Mat::Paint, v3(-0.271, 0.92, 0.0), v3(0.003, 0.036, 0.012), 0.001, rz(-0.08), v3(0.4, 0.03, 0.02));
    m.bind(HIPS);
    m.pipe(Mat::Leather, &curve(&[v3(-0.2, 1.0, 0.06), v3(-0.14, 1.15, 0.155), v3(0.02, 1.35, 0.158), v3(0.12, 1.47, 0.03), v3(0.05, 1.42, -0.13), v3(-0.15, 1.15, -0.14), v3(-0.2, 1.0, -0.06)], 5), 0.009, 5, v3(0.08, 0.05, 0.03));
    m.bind(CHEST);
}

// ---------------------------------------------------------------------------------- enemies

/// Three kinds, by what they have taken from others.
fn raider(m: &mut Rigged, _open: &mut Rigged, kind: usize) {
    // Welder's hood over a gas mask: no face to feel sorry for.
    let mut c = Clay::new([v3(0.05, 0.048, 0.042), v3(0.16, 0.13, 0.08), v3(0.12, 0.03, 0.025)][kind]);
    c.ball([0.0, 0.035, -0.01], [0.088, 0.1, 0.106]);
    c.ball([0.0, -0.035, 0.03], [0.072, 0.075, 0.07]).k(0.04);
    c.cap([0.0, -0.06, -0.012], [0.0, -0.19, -0.03], 0.068, 0.085).k(0.04);
    c.ball([0.0, 0.0, 0.12], [0.06, 0.09, 0.055]).cut().k(0.015);
    c.rough = (0.004, v3(24.0, 14.0, 24.0));
    c.placed(1.0, EYES, HEAD).mesh(m, 0.0075, Mat::Cloth, &|_, c| c);
    gas_mask(m);
    let olive = v3(0.075, 0.075, 0.055);
    match kind {
        0 => {
            leather_jacket(m, v3(0.12, 0.068, 0.038));
            pants(m, olive, true, 0.0);
            sign(m, false);
        }
        1 => {
            jumper(m, v3(0.13, 0.12, 0.1), None, 0.0);
            tyres(m);
            pants(m, v3(0.07, 0.085, 0.12), false, 0.0);
            helmet(m, v3(0.1, 0.105, 0.075));
        }
        _ => {
            fatigues(m, v3(0.17, 0.13, 0.075), BLOTS);
            pants(m, v3(0.05, 0.05, 0.045), true, 0.0);
            hard_hat(m, v3(0.45, 0.06, 0.03));
            m.slab(Mat::Metal, v3(0.0, 1.25, 0.172), v3(0.13, 0.14, 0.004), 0.003, rx(-0.05), v3(0.2, 0.17, 0.13));
            for (x, y) in [(-0.11, 1.36), (0.11, 1.36), (-0.11, 1.14), (0.11, 1.14)] {
                m.lathe(Mat::Steel, v3(x, y, 0.176), Vec3::Z, &[[0.01, 0.0], [0.008, 0.006], [0.0, 0.008]], 7, Vec3::splat(0.2));
            }
            m.bind(CHEST);
        }
    }
    work_boots(m, v3(0.04, 0.03, 0.022), kind == 1);
    let mut c = Clay::new(v3(0.06, 0.04, 0.026));
    c.bend = 0.03;
    for i in 0..2 {
        hand(&mut c, &MAN, i, 1.12, 0.85, 0.0);
    }
    c.mesh(m, 0.0075, Mat::Leather, &|_, c| c);
    if kind != 1 {
        // Steel on one shoulder.
        for (i, (r, h)) in [(0.1, 0.0), (0.09, -0.055), (0.078, -0.105)].into_iter().enumerate() {
            let k = m.geo.v.len();
            m.lathe(Mat::Metal, Vec3::ZERO, Vec3::Y, &[[r, 0.0], [r * 0.97, 0.03], [r * 0.75, 0.06], [0.0, 0.075]], 16, v3(0.16, 0.13, 0.1));
            let q = arc(Vec3::Y, side(MAN.shoulder - MAN.elbow, 1) + v3(-0.12, 0.0, 0.0));
            for v in &mut m.geo.v[k..] {
                v.pos = (side(MAN.shoulder, 1) + v3(-0.012 * i as f32, 0.02 + h, 0.0) + q * Vec3::from(v.pos)).to_array();
            }
        }
        m.bind(ARM + 1);
    }
    band(m, HIPS, Mat::Leather, v3(0.0, 0.985, 0.0), Vec2::new(0.163, 0.136), 0.022, Quat::IDENTITY, v3(0.05, 0.035, 0.025));
    for (x, z) in [(0.12, 0.085), (0.15, 0.04), (-0.13, 0.08)] {
        m.slab(Mat::Cloth, v3(x, 0.965, z * 1.25), v3(0.028, 0.042, 0.022), 0.008, ry(x * 5.0), v3(0.1, 0.095, 0.06));
    }
    // Toll money, strung on wire.
    for i in 0..5 {
        m.lathe(Mat::Steel, v3(-0.03 + i as f32 * 0.015, 0.94 - 0.01 * (i as f32 - 2.0).abs(), 0.143), Vec3::Z, &[[0.0, -0.002], [0.012, -0.002], [0.012, 0.002], [0.0, 0.002]], 9, v3(0.38, 0.3, 0.14));
    }
    m.bind(HIPS);
    m.pipe(Mat::Leather, &curve(&[v3(0.17, 1.02, 0.07), v3(0.1, 1.2, 0.18), v3(-0.08, 1.4, 0.145), v3(-0.13, 1.485, 0.0), v3(-0.05, 1.38, -0.15), v3(0.12, 1.12, -0.15)], 5), 0.012, 5, v3(0.045, 0.03, 0.02));
    m.bind(CHEST);
    carbine(m);
    m.bind(HELD);
}

/// Pipe carbine, pointing along +z with its grip near the origin.
fn carbine(m: &mut Rigged) {
    let (steel, wood) = (Vec3::splat(0.12), v3(0.3, 0.2, 0.12));
    m.pipe(Mat::Steel, &[v3(0.0, 0.0, 0.02), v3(0.0, 0.0, 0.5)], 0.011, 10, steel);
    m.pipe(Mat::Steel, &[v3(0.0, 0.0, 0.38), v3(0.0, 0.0, 0.47)], 0.018, 10, steel * 0.7);
    m.slab(Mat::Steel, v3(0.0, -0.005, 0.02), v3(0.017, 0.027, 0.11), 0.005, Quat::IDENTITY, steel);
    m.slab(Mat::Steel, v3(0.0, -0.09, 0.07), v3(0.012, 0.075, 0.02), 0.004, rx(-0.18), steel * 0.8);
    m.slab(Mat::Planks, v3(0.0, -0.075, -0.055), v3(0.014, 0.05, 0.02), 0.008, rx(0.35), wood);
    m.slab(Mat::Planks, v3(0.0, -0.025, -0.2), v3(0.016, 0.03, 0.11), 0.01, rx(-0.12), wood);
    m.slab(Mat::Planks, v3(0.0, -0.052, -0.3), v3(0.018, 0.055, 0.02), 0.008, rx(-0.05), wood * 0.8);
    m.slab(Mat::Planks, v3(0.0, -0.022, 0.25), v3(0.017, 0.016, 0.09), 0.008, Quat::IDENTITY, wood);
    m.slab(Mat::Steel, v3(0.0, 0.02, 0.48), v3(0.002, 0.012, 0.006), 0.001, Quat::IDENTITY, steel);
    for z in [0.18, 0.3] {
        m.lathe(Mat::Cloth, v3(0.0, -0.008, z), Vec3::Z, &[[0.026, -0.012], [0.027, 0.0], [0.026, 0.012]], 9, v3(0.2, 0.18, 0.13));
    }
}

fn draugur(detail: f32) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged::default());
    let dead = v3(0.2, 0.185, 0.15);
    let raw = v3(0.17, 0.035, 0.025);
    let bone = v3(0.42, 0.37, 0.27);
    corpse_head(&mut m, &mut open, v3(0.0, 1.652, 0.02), 1.0, dead);
    // Starved trunk: every rib shows.
    let mut c = Clay::new(dead);
    c.rough = (0.0035, Vec3::splat(38.0));
    c.k = 0.045;
    c.bone = HIPS;
    c.cap([-0.07, 0.95, -0.005], [0.07, 0.95, -0.005], 0.082, 0.082);
    c.cap([0.0, 0.98, -0.02], [0.0, 1.14, -0.028], 0.072, 0.075).s(1.2, 1.0, 0.85);
    c.bone = CHEST;
    c.cap([0.0, 1.22, -0.012], [0.0, 1.35, -0.018], 0.108, 0.108).s(1.16, 1.0, 0.84);
    c.cap([-0.13, 1.42, -0.015], [0.13, 1.42, -0.015], 0.042, 0.042);
    c.cap([0.0, 1.38, -0.03], [0.0, 1.54, -0.005], 0.05, 0.042);
    for i in 0..6 {
        let y = 1.17 + i as f32 * 0.036;
        let w = 0.118 - (i as f32 - 3.0).abs() * 0.006;
        for s in [-1.0, 1.0] {
            let rib = [v3(s * 0.03, y + 0.03, -0.108), v3(s * w, y + 0.012, -0.03), v3(s * w * 0.92, y - 0.006, 0.04), v3(s * 0.035, y + 0.006, 0.092)];
            for r in curve(&rib, 3).windows(2) {
                c.cap(r[0].to_array(), r[1].to_array(), 0.0085, 0.0085).k(0.012).col(dead.lerp(bone, 0.3));
            }
        }
    }
    for i in 0..12 {
        c.ball([0.0, 1.0 + i as f32 * 0.036, -0.105 - 0.012 * ((i as f32 - 6.0) / 6.0).cos()], [0.012, 0.012, 0.014]).k(0.012);
    }
    // Torn open on one side.
    c.ball([0.075, 1.1, 0.075], [0.05, 0.055, 0.05]).cut().k(0.015);
    let f = &MAN;
    for i in 0..2 {
        let (s, e, w) = (side(f.shoulder, i), side(f.elbow, i), side(f.wrist, i));
        c.ball(s.to_array(), [0.045, 0.045, 0.045]).on(ARM + i as u8);
        c.cap(s.to_array(), e.to_array(), 0.032, 0.026).on(ARM + i as u8).k(0.02);
        c.ball(s.lerp(e, 0.45).to_array(), [0.036, 0.055, 0.036]).on(ARM + i as u8).k(0.02);
        c.ball(e.to_array(), [0.031, 0.031, 0.031]).on(FORE + i as u8).k(0.02);
        c.cap(e.lerp(w, 0.2).to_array(), w.to_array(), 0.031, 0.019).on(FORE + i as u8).k(0.02);
        c.cap(side(v3(0.03, 1.455, 0.045), i).to_array(), side(v3(0.15, 1.445, 0.01), i).to_array(), 0.011, 0.012).on(CHEST).k(0.012);
    }
    let wound = move |p: Vec3, c: Vec3| {
        let n = noise3(p * 7.0) * 0.7 + noise3(p * 23.0) * 0.3;
        let gash = (1.0 - p.distance(v3(0.075, 1.1, 0.06)) / 0.075).max(0.0) * 1.5;
        let c = c * v3(0.95 + 0.25 * noise3(p * 14.0), 1.0, 0.95);
        // Sores, and black veins.
        let vein = 1.0 - ((noise3(p * 16.0 + 5.0) - 0.5).abs() * 26.0).min(1.0);
        c.lerp(raw, ((n - 0.6) * 7.0).clamp(0.0, 0.85).max(gash.min(1.0))) * (1.0 - 0.45 * vein)
    };
    c.mesh(&mut m, 0.0142, Mat::Flesh, &wound);
    let mut c = Clay::new(dead * 0.85);
    c.bend = 0.03;
    for i in 0..2 {
        hand(&mut c, f, i, 1.08, 0.12, 1.0);
        let (k, a) = (side(f.knee, i), side(f.ankle, i));
        let p = |x: f32, y: f32, z: f32| (a + side(v3(x, y, z), i)).to_array();
        c.cap(k.lerp(a, 0.3).to_array(), p(0.0, 0.0, 0.0), 0.034, 0.024).on(SHIN + i as u8).k(0.02);
        c.bone = FOOT + i as u8;
        c.cap(p(0.0, -0.055, -0.035), p(0.0, -0.06, 0.08), 0.03, 0.026).k(0.02);
        c.cap(p(0.0, 0.0, 0.0), p(0.0, -0.045, 0.06), 0.028, 0.026).k(0.02);
        for t in 0..5 {
            let x = -0.028 + t as f32 * 0.014;
            c.cap(p(x, -0.07, 0.09), p(x * 1.25, -0.077, 0.135 - (t as f32) * 0.008), 0.0095, 0.008).k(0.006);
        }
    }
    c.mesh(&mut m, 0.0082, Mat::Flesh, &wound);
    // Rags of what they wore that day.
    let mut c = cloth(v3(0.075, 0.08, 0.1));
    c.rough = (0.009, v3(22.0, 10.0, 22.0));
    c.cap([-0.06, 0.93, -0.008], [0.06, 0.93, -0.008], 0.1, 0.1).on(HIPS);
    c.cap([0.0, 0.97, -0.01], [0.0, 1.01, -0.01], 0.092, 0.09).s(1.15, 1.0, 0.9).on(HIPS);
    for i in 0..2 {
        let (h, k, a) = (side(f.hip, i), side(f.knee, i), side(f.ankle, i));
        c.cap(h.to_array(), k.to_array(), 0.083, 0.058).on(THIGH + i as u8);
        c.cap(k.to_array(), k.lerp(a, 0.55 - 0.3 * i as f32).to_array(), 0.056, 0.055).on(SHIN + i as u8);
        for j in 0..7 {
            // Tatters at the hem.
            let g = j as f32 * 0.9;
            let y = k.lerp(a, 0.68 - 0.3 * i as f32).y;
            c.cap([k.x + g.cos() * 0.055, y - 0.04, k.z + g.sin() * 0.055], [k.x + g.cos() * 0.06, y + 0.05 * (j % 3) as f32, k.z + g.sin() * 0.06], 0.02, 0.004).cut().k(0.006);
        }
    }
    c.ball([0.1, 0.72, 0.09], [0.03, 0.05, 0.05]).cut().k(0.01);
    c.mesh(&mut m, 0.0169, Mat::Cloth, &|p, c| if noise3(p * 8.0) > 0.62 { c.lerp(v3(0.07, 0.03, 0.02), 0.7) } else { c });
    // Strips of a jacket hanging from the shoulders.
    let rag = v3(0.1, 0.07, 0.045);
    open.geo.m(Mat::Paint);
    for i in 0..12 {
        let a = -2.6 + i as f32 * 0.42;
        let (top, r) = (1.44 - 0.02 * (i % 3) as f32, 0.145);
        let at = |y: f32, r: f32, a: f32| v3(a.cos() * r * 1.12, y, a.sin() * r * 0.92 - 0.015);
        if a.sin() > 0.75 {
            continue;
        }
        let l = 0.22 + 0.13 * ((i * 7 % 5) as f32 / 4.0);
        let w = 0.17;
        open.geo.fan(&[at(top, r * 0.85, a), at(top - l * 0.5, r + 0.01, a), at(top - l * 0.5, r + 0.01, a + w), at(top, r * 0.85, a + w * 1.2)], &[Vec2::ZERO; 4], rag * (0.7 + 0.1 * (i % 4) as f32));
        open.geo.fan(&[at(top - l * 0.5, r + 0.01, a), at(top - l, r * 0.98, a + w * 0.5), at(top - l * 0.5, r + 0.01, a + w)], &[Vec2::ZERO; 3], rag * 0.6);
    }
    open.bind(CHEST);
    [m, open]
}
/// Skull with too little left on it. Draugar and what they grow into.
fn corpse_head(m: &mut Rigged, open: &mut Rigged, at: Vec3, f: f32, skin: Vec3) {
    let raw = v3(0.15, 0.03, 0.022);
    let tooth = v3(0.4, 0.33, 0.2);
    let mut c = Clay::new(skin);
    c.rough = (0.0018, Vec3::splat(80.0));
    c.k = 0.022;
    c.ball([0.0, 0.045, -0.012], [0.072, 0.078, 0.092]);
    c.ball([0.0, 0.035, 0.03], [0.055, 0.045, 0.05]);
    c.ball([0.0, -0.022, 0.035], [0.043, 0.04, 0.043]);
    c.cap([0.0, -0.05, -0.012], [0.0, -0.2, -0.045], 0.038, 0.045).k(0.03);
    for s in [-1.0, 1.0] {
        c.cap([s * 0.05, 0.013, 0.066], [s * 0.012, 0.012, 0.083], 0.0095, 0.0085).k(0.012);
        c.cap([s * 0.062, -0.018, 0.02], [s * 0.032, -0.028, 0.076], 0.0095, 0.0115).k(0.012);
        c.ball([s * 0.031, -0.002, 0.09], [0.021, 0.016, 0.026]).cut().k(0.01);
        c.ball([s * 0.05, -0.06, 0.05], [0.02, 0.028, 0.032]).cut().k(0.02);
        c.cap([s * 0.054, -0.05, 0.0], [s * 0.022, -0.115, 0.06], 0.0125, 0.0125).k(0.016);
        c.cap([s * 0.036, -0.14, 0.02], [s * 0.012, -0.19, 0.02], 0.007, 0.007).k(0.015);
        c.ball([s * 0.073, -0.01, -0.01], [0.007, 0.021, 0.014]).k(0.006);
        // Nose rotted down to the holes.
        c.ball([s * 0.007, -0.033, 0.092], [0.006, 0.011, 0.014]).cut().k(0.005);
    }
    c.cap([0.0, 0.008, 0.08], [0.0, -0.012, 0.092], 0.007, 0.006).k(0.01);
    c.cap([-0.022, -0.117, 0.06], [0.022, -0.117, 0.06], 0.0125, 0.0125).k(0.014);
    c.cap([-0.022, -0.05, 0.066], [0.022, -0.05, 0.066], 0.012, 0.012).k(0.012);
    // Open mouth.
    c.ball([0.0, -0.084, 0.07], [0.028, 0.017, 0.045]).cut().k(0.012);
    let skull = c.clone();
    c.placed(f, at, HEAD).mesh(m, 0.0048 * f, Mat::Flesh, &move |p, c| {
        let q = (p - at) / f;
        let near = |v: Vec3, r: f32| (1.0 - v3(q.x.abs(), q.y, q.z).distance(v) / r).max(0.0);
        let n = noise3(q * 30.0);
        let k = (near(v3(0.03, -0.002, 0.08), 0.032) * 1.3 + near(v3(0.0, -0.08, 0.08), 0.045) * 1.5 + near(v3(0.045, -0.06, 0.05), 0.035) + (n - 0.62) * 3.0).clamp(0.0, 1.0);
        c.lerp(raw, k * 0.85) * (0.75 + 0.5 * noise3(q * 55.0))
    });
    // Teeth, long where the gums have gone.
    for i in 0..9 {
        let a = (i as f32 - 4.0) * 0.21;
        let (x, z) = (a.sin() * 0.031, 0.048 + a.cos() * 0.032);
        let l = [0.011, 0.009, 0.013, 0.01, 0.0095, 0.011, 0.006, 0.013, 0.01][i];
        m.slab(Mat::Skin, at + v3(x, -0.0585 - l * 0.7, z) * f, v3(0.0028, l, 0.0026) * f, 0.0012 * f, ry(a), tooth * (0.7 + 0.06 * (i % 4) as f32));
        if i != 5 {
            m.slab(Mat::Skin, at + v3(x * 0.93, -0.108 + l * 0.6, z - 0.002) * f, v3(0.0027, l * 0.8, 0.0026) * f, 0.0012 * f, ry(a), tooth * (0.6 + 0.07 * (i % 3) as f32));
        }
    }
    m.bind(HEAD);
    // Blind eyes that still find you.
    for s in [-1.0, 1.0] {
        eye(m, at + v3(s * 0.031, -0.003, 0.07) * f, f, s, &Face::new(v3(0.12, 0.1, 0.075), v3(0.5, 0.52, 0.42)), 1.0);
    }
    m.bind(HEAD);
    // What is left of its hair.
    let from = open.geo.v.len();
    let hair = Hair { thin: 1.0, mess: 0.5, lift: 0.1, ..Hair::new(v3(0.075, 0.062, 0.05), Style::Short, 0.2) };
    open.detail = m.detail;
    patchy(open, &skull, &hair);
    open.geo.v[from..].iter_mut().for_each(|v| v.pos = ((Vec3::from(v.pos) - EYES) * f + at).to_array());
}

fn ember(detail: f32) -> [Rigged; 2] {
    let (mut m, open) = (Rigged { detail, ..default() }, Rigged::default());
    let at = v3(0.0, 1.652, 0.008);
    // Burnt face painted with ash, deep in a hood.
    let ash = v3(0.4, 0.37, 0.33);
    let f = Face { full: -1.0, cheek: 0.6, nose: -0.8, hump: -1.0, brow: 0.5, lips: -0.8, ..Face::new(v3(0.3, 0.13, 0.085), v3(0.6, 0.18, 0.02)) };
    let mut c = f.clay();
    c.rough = (0.0022, Vec3::splat(60.0));
    c.placed(1.0, at, HEAD).mesh(&mut m, 0.0045, Mat::Skin, &move |p, c| {
        let q = p - at;
        // Three fingers of ash dragged down the face.
        let bars = q.z > 0.03 && ((q.x.abs() - 0.03).abs() < 0.0055 || q.x.abs() < 0.0045);
        let c = c * (0.6 + 0.8 * noise3(q * 48.0));
        if bars { c.lerp(ash, 0.8) } else { c }
    });
    for s in [-1.0, 1.0] {
        eye(&mut m, at + v3(s * 0.031, -0.001, 0.0735), 1.0, s, &f, 2.0);
    }
    m.bind(HEAD);
    let soot = v3(0.05, 0.036, 0.03);
    let edge = v3(0.36, 0.1, 0.02);
    let mut c = Clay::new(soot);
    c.rough = (0.006, v3(16.0, 8.0, 16.0));
    c.ball([0.0, 0.05, -0.02], [0.108, 0.115, 0.128]);
    c.cap([0.0, 0.1, -0.08], [0.0, 0.02, -0.15], 0.05, 0.03).k(0.05);
    c.cap([0.0, -0.05, -0.03], [0.0, -0.18, -0.03], 0.1, 0.125).k(0.04);
    c.ball([0.0, -0.005, 0.12], [0.07, 0.105, 0.13]).cut().k(0.018);
    let mut c = c.placed(1.0, at, HEAD);
    for b in c.blobs.iter_mut().skip(2).take(1) {
        b.bone = CHEST;
    }
    let rim = move |p: Vec3, c: Vec3| {
        let q = p - at;
        if q.z > 0.075 && q.y > -0.12 { edge * 0.8 } else { c }
    };
    c.mesh(&mut m, 0.009, Mat::Cloth, &rim);
    // Robe with scorched, glowing-orange hems.
    let mut c = cloth(soot * 1.25);
    c.rough = (0.009, v3(20.0, 5.0, 20.0));
    trunk(&mut c, 0.03, 0.0, 0.0);
    sleeves(&mut c, &MAN, 0.024);
    for i in 0..2 {
        let (e, w) = (side(MAN.elbow, i), side(MAN.wrist, i));
        c.cap(e.lerp(w, 0.4).to_array(), e.lerp(w, 0.93).to_array(), 0.055, 0.08).on(FORE + i as u8).k(0.03);
        let (x, hem) = (if i == 0 { 1.0 } else { -1.0 }, 0.2);
        c.cap([x * 0.06, 0.95, -0.01], [x * 0.08, 0.56, -0.01], 0.135, 0.15).on(THIGH + i as u8).k(0.06);
        c.cap([x * 0.08, 0.56, -0.01], [x * 0.09, hem, -0.015], 0.15, 0.165).on(SHIN + i as u8).k(0.06);
    }
    c.slab([0.0, 0.0, 0.0], [0.6, 0.2, 0.6], 0.01, Quat::IDENTITY).cut().k(0.01);
    c.bend = 0.12;
    c.mesh(&mut m, 0.0182, Mat::Cloth, &move |p, c| {
        let hem = p.y - 0.2 + 0.09 * noise3(p * 14.0);
        let l = (p - side(MAN.wrist, (p.x < 0.0) as usize)).length();
        if hem < 0.07 || l < 0.05 + 0.03 * noise3(p * 20.0) { edge } else if p.z > 0.06 && p.x.abs() < 0.028 && p.y > 0.98 { edge * 0.55 } else { c * (0.7 + 0.6 * noise3(p * 5.0)) }
    });
    boots(&mut m, &MAN, v3(0.03, 0.022, 0.018), 0.08);
    let mut c = Clay::new(f.skin * 0.8);
    c.bend = 0.03;
    hand(&mut c, &MAN, 0, 1.0, 0.4, 0.0);
    hand(&mut c, &MAN, 1, 1.0, 1.0, 0.0);
    c.mesh(&mut m, 0.0065, Mat::Skin, &move |p, c| if noise3(p * 40.0) > 0.55 { c * 0.4 } else { c });
    // Rope belt and a burnt-out bulb as a holy thing.
    m.pipe(Mat::Cloth, &(0..=20).map(|i| i as f32 / 20.0 * 6.2832).map(|a| v3(a.cos() * 0.162, 1.0 + 0.006 * (a * 9.0).sin(), a.sin() * 0.132)).collect::<Vec<_>>(), 0.013, 6, v3(0.25, 0.17, 0.09));
    m.pipe(Mat::Cloth, &[v3(0.04, 1.0, 0.135), v3(0.05, 0.9, 0.165), v3(0.045, 0.74, 0.175)], 0.01, 6, v3(0.25, 0.17, 0.09));
    m.bind(HIPS);
    m.pipe(Mat::Leather, &curve(&[v3(-0.075, 1.5, 0.0), v3(-0.05, 1.4, 0.125), v3(0.0, 1.3, 0.158), v3(0.05, 1.4, 0.125), v3(0.075, 1.5, 0.0)], 4), 0.004, 5, v3(0.1, 0.06, 0.03));
    let bulb: Vec<[f32; 2]> = vec![[0.012, 0.0], [0.013, 0.02], [0.022, 0.038], [0.026, 0.055], [0.02, 0.074], [0.0, 0.082]];
    m.lathe(Mat::Glow, v3(0.0, 1.305, 0.172), v3(0.0, -1.0, 0.1), &bulb, 12, v3(1.3, 0.42, 0.06));
    m.bind(CHEST);
    // Club: a table leg stuck with nails and wrapped in smouldering cloth.
    let grip = side(MAN.wrist, 1) + side(MAN.wrist - MAN.elbow, 1).normalize() * 0.085;
    let d = v3(0.15, 0.1, 1.0).normalize();
    m.pipe(Mat::Planks, &[grip - d * 0.14, grip + d * 0.5], 0.016, 8, v3(0.28, 0.2, 0.13));
    m.pipe(Mat::Cloth, &[grip + d * 0.42, grip + d * 0.5, grip + d * 0.62, grip + d * 0.68], 0.036, 9, v3(0.035, 0.028, 0.024));
    for i in 0..9 {
        let a = i as f32 * 2.4;
        let o = d.any_orthonormal_vector();
        let o = Quat::from_axis_angle(d, a) * o;
        let p = grip + d * (0.44 + 0.025 * i as f32);
        m.pipe(Mat::Steel, &[p, p + o * 0.075], 0.003, 4, Vec3::splat(0.2));
        m.slab(Mat::Glow, p + Quat::from_axis_angle(d, 1.2) * o * 0.034, v3(0.006, 0.005, 0.008), 0.003, Quat::from_rotation_z(a), v3(1.4, 0.35, 0.03));
    }
    m.bind(HAND + 1);
    [m, open]
}

fn haugbui(detail: f32) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged::default());
    let f = &GIANT;
    let hide = v3(0.13, 0.12, 0.085);
    let (moss, earth) = (v3(0.07, 0.095, 0.022), v3(0.055, 0.038, 0.024));
    let raw = v3(0.17, 0.05, 0.032);
    corpse_head(&mut m, &mut open, v3(0.0, 2.52, 0.3), 1.65, hide * 1.35);
    let mut c = Clay::new(hide);
    c.rough = (0.02, Vec3::splat(11.0));
    c.bend = 0.2;
    c.k = 0.14;
    // A barrow on legs: swollen belly, humped back, one arm grown far too big.
    c.bone = HIPS;
    c.cap([-0.14, 1.18, 0.0], [0.14, 1.18, 0.0], 0.26, 0.26);
    c.ball([0.0, 1.42, 0.13], [0.4, 0.36, 0.38]);
    c.bone = CHEST;
    c.ball([0.0, 1.85, 0.02], [0.46, 0.42, 0.36]);
    c.ball([0.0, 2.15, -0.16], [0.48, 0.32, 0.33]);
    c.cap([-0.42, 2.18, 0.03], [0.42, 2.18, 0.03], 0.19, 0.19);
    c.cap([0.0, 2.2, 0.0], [0.0, 2.4, 0.2], 0.2, 0.13);
    for s in [-1.0, 1.0] {
        c.ball([s * 0.19, 1.95, 0.27], [0.21, 0.16, 0.12]).k(0.08);
    }
    for i in 0..2 {
        let big = if i == 1 { 1.35 } else { 1.0 };
        let (s, e, w) = (side(f.shoulder, i), side(f.elbow, i), side(f.wrist, i));
        c.ball(s.to_array(), [0.21 * big, 0.2 * big, 0.2 * big]).on(ARM + i as u8);
        c.cap(s.to_array(), e.to_array(), 0.15 * big, 0.115 * big).on(ARM + i as u8);
        c.ball(s.lerp(e, 0.5).to_array(), [0.17 * big, 0.2 * big, 0.17 * big]).on(ARM + i as u8);
        c.cap(e.to_array(), w.to_array(), 0.125 * big, 0.085 * big).on(FORE + i as u8);
        c.ball(e.lerp(w, 0.35).to_array(), [0.15 * big, 0.17 * big, 0.15 * big]).on(FORE + i as u8);
        let (h, k, a) = (side(f.hip, i), side(f.knee, i), side(f.ankle, i));
        c.cap(h.to_array(), k.to_array(), 0.21, 0.135).on(THIGH + i as u8);
        c.cap(k.to_array(), a.to_array(), 0.135, 0.1).on(SHIN + i as u8);
        c.ball((k.lerp(a, 0.3) + v3(0.0, 0.0, -0.05)).to_array(), [0.12, 0.18, 0.12]).on(SHIN + i as u8);
        c.cap((a + v3(0.0, -0.04, -0.06)).to_array(), (a + side(v3(0.03, -0.06, 0.2), i)).to_array(), 0.095, 0.08).on(FOOT + i as u8);
        for t in 0..4 {
            c.cap((a + side(v3(-0.05 + t as f32 * 0.045, -0.075, 0.24), i)).to_array(), (a + side(v3(-0.055 + t as f32 * 0.055, -0.09, 0.33), i)).to_array(), 0.034, 0.026).on(FOOT + i as u8).k(0.02);
        }
    }
    // Lumps.
    for (p, r) in [([0.3, 2.35, -0.1], 0.13), ([0.12, 2.42, -0.24], 0.11), ([-0.28, 2.36, -0.18], 0.16), ([0.27, 1.55, 0.36], 0.07), ([-0.2, 1.4, 0.45], 0.09), ([-0.62, 2.0, 0.17], 0.09)] {
        c.ball(p, [r; 3]).k(0.05);
    }
    c.slab([0.0, -0.2, 0.0], [2.0, 0.205, 2.0], 0.01, Quat::IDENTITY).cut().k(0.02);
    c.mesh(&mut m, 0.0405, Mat::Flesh, &move |p, c| {
        let n = noise3(p * 4.0) * 0.65 + noise3(p * 13.0) * 0.35;
        // Turf from the mound still grows on the shoulders and back.
        let top = ((p.y - 1.75) * 1.3 - p.z * 1.6 + (n - 0.5) * 2.2).clamp(0.0, 1.0);
        let sore = ((noise3(p * 6.0 + 30.0) - 0.62) * 8.0).clamp(0.0, 1.0) * (1.0 - top);
        c.lerp(moss.lerp(earth, noise3(p * 20.0)), top).lerp(raw, sore * 0.8).lerp(earth, ((0.7 - p.y) * 1.2).clamp(0.0, 0.7)) * (0.75 + 0.5 * n)
    });
    let mut c = Clay::new(hide * 0.8);
    c.bend = 0.05;
    hand(&mut c, f, 0, 2.6, 0.2, 1.0);
    hand(&mut c, f, 1, 3.6, 0.25, 1.0);
    c.rough = (0.006, Vec3::splat(26.0));
    c.mesh(&mut m, 0.027, Mat::Flesh, &move |p, c| c * (0.6 + 0.7 * noise3(p * 15.0)));
    // Grave goods and stones grown into the hide.
    for (i, p) in [[0.16, 2.44, -0.38], [-0.12, 2.5, -0.33], [-0.4, 2.42, -0.22], [0.36, 2.36, -0.3], [0.02, 2.25, -0.5]].into_iter().enumerate() {
        let i = i as f32;
        let q = Quat::from_euler(EulerRot::YXZ, i * 1.3, -0.5 + 0.2 * i, 0.3 * (i - 2.0));
        m.slab(Mat::Concrete, p.into(), v3(0.07, 0.13 + 0.03 * (i % 2.0), 0.035), 0.02, q, Vec3::splat(0.3));
    }
    let q = rx(-0.35) * rz(0.2);
    m.slab(Mat::Concrete, v3(-0.17, 2.55, -0.42), v3(0.13, 0.26, 0.04), 0.012, q, Vec3::splat(0.4));
    m.slab(Mat::Concrete, v3(-0.17, 2.55, -0.42) + q * v3(0.0, 0.05, -0.04), v3(0.018, 0.14, 0.008), 0.003, q, Vec3::splat(0.2));
    m.slab(Mat::Concrete, v3(-0.17, 2.55, -0.42) + q * v3(0.0, 0.09, -0.04), v3(0.07, 0.018, 0.008), 0.003, q, Vec3::splat(0.2));
    // Roots.
    for i in 0..7 {
        let a = i as f32 * 0.9 - 2.7;
        let s = v3(a.sin() * 0.36, 2.28, -0.12 - a.cos() * 0.3);
        let out = v3(a.sin(), 0.0, -a.cos());
        m.pipe(Mat::Planks, &curve(&[s, s + out * 0.12 + v3(0.0, 0.03, 0.0), s + out * 0.14 - v3(0.0, 0.25, 0.0), s + out * 0.03 - v3(0.05, 0.55, 0.0)], 4), 0.016, 6, v3(0.24, 0.17, 0.11));
    }
    m.bind(CHEST);
    // Grass standing on its back.
    open.geo.m(Mat::Paint);
    for i in 0..150 {
        let (a, r) = (i as f32 * 2.4, (i as f32 / 150.0).sqrt());
        let p = v3(a.cos() * r * 0.46, 0.0, -0.2 + a.sin() * r * 0.28);
        let y = 2.3 + 0.2 * (1.0 - r * r).max(0.0).sqrt() - 0.05 * p.x.abs();
        let l = 0.08 + 0.1 * ((i * 7 % 11) as f32 / 10.0);
        let w = v3((a * 3.0).cos(), 0.0, (a * 3.0).sin()) * 0.012;
        let o = v3(p.x, y - 0.03, p.z);
        open.geo.blade(o - w, o + w, o + v3(p.x * 0.3, l, (p.z + 0.2) * 0.3) + w * 3.0, v3(0.2, 0.19, 0.06));
    }
    open.bind(CHEST);
    [m, open]
}

/// One part of a robot. All of them fit the same skeleton, so any four make a whole.
fn bot(detail: f32, part: &str) -> [Rigged; 2] {
    let (mut m, open) = (Rigged { detail, ..default() }, Rigged::default());
    match part {
        "bot_feet" | "bot_tracks" | "bot_hover" => bot_base(&mut m, part),
        "bot_light" | "bot_body" | "bot_heavy" => bot_body(&mut m, part),
        "bot_dome" | "bot_lens" | "bot_lamp" => bot_head(&mut m, part),
        _ => bot_arms(&mut m, part),
    }
    [m, open]
}
const BOT: [Vec3; 4] = [v3(0.3, 0.34, 0.33), v3(0.05, 0.05, 0.05), v3(0.22, 0.22, 0.22), v3(0.42, 0.06, 0.03)];
fn joint_ball(m: &mut Rigged, p: Vec3, r: f32, c: Vec3) {
    m.lathe(Mat::Steel, p, Vec3::Y, &(0..=8).map(|i| i as f32 / 8.0 * std::f32::consts::PI).map(|a| [(r * a.sin()).max(0.0), -r * a.cos()]).collect::<Vec<_>>(), 14, c);
}
fn bot_base(m: &mut Rigged, part: &str) {
    let ([paint, dark, steel, red], f) = (BOT, &MACHINE);
    m.lathe(Mat::Steel, v3(0.0, 0.74, 0.0), Vec3::Y, &[[0.0, -0.07], [0.12, -0.07], [0.2, 0.0], [0.2, 0.1], [0.23, 0.15]], 24, dark * 2.2);
    m.bind(HIPS);
    if part == "bot_tracks" {
        // A turning post between two belts.
        m.lathe(Mat::Steel, v3(0.0, 0.3, 0.0), Vec3::Y, &[[0.0, 0.0], [0.16, 0.0], [0.13, 0.06], [0.1, 0.38], [0.0, 0.4]], 20, dark * 2.0);
        m.slab(Mat::Metal, v3(0.0, 0.25, 0.0), v3(0.2, 0.09, 0.34), 0.03, Quat::IDENTITY, paint * 0.8);
        m.slab(Mat::Metal, v3(0.0, 0.24, 0.38), v3(0.33, 0.07, 0.02), 0.01, rx(-0.35), red);
        for s in [-1.0, 1.0] {
            let x = s * 0.3;
            // The belt runs round a small wheel at either end.
            let ring: Vec<(Vec3, f32)> = (0..28).map(|i| {
                let a = i as f32 / 28.0 * std::f32::consts::TAU;
                (v3(x, 0.17 + a.sin() * 0.15, a.cos().signum() * 0.27 + a.cos() * 0.15), a)
            }).collect();
            for k in 0..28 {
                let (a, b) = (ring[k].0, ring[(k + 1) % 28].0);
                m.slab(Mat::Plastic, (a + b) / 2.0, v3(0.085, 0.016, a.distance(b) / 2.0 + 0.004), 0.005, arc(Vec3::Z, b - a), dark);
            }
            for i in 0..9 {
                for y in [0.0, 0.34] {
                    m.slab(Mat::Plastic, v3(x, y + if y == 0.0 { 0.004 } else { -0.004 }, -0.28 + i as f32 * 0.07), v3(0.09, 0.012, 0.011), 0.004, Quat::IDENTITY, dark * 0.8);
                }
            }
            for z in [-0.27, -0.09, 0.09, 0.27] {
                m.lathe(Mat::Steel, v3(x - 0.075, 0.16, z), Vec3::X, &[[0.0, 0.0], [0.1, 0.0], [0.11, 0.01], [0.11, 0.14], [0.1, 0.15], [0.0, 0.15]], 16, steel);
                m.lathe(Mat::Metal, v3(x + s * 0.075, 0.16, z), Vec3::X * s, &[[0.05, 0.0], [0.045, 0.02], [0.0, 0.022]], 12, red);
            }
            m.slab(Mat::Metal, v3(x, 0.36, 0.0), v3(0.1, 0.012, 0.34), 0.008, Quat::IDENTITY, paint);
        }
        m.bind(HIPS);
        return;
    }
    if part == "bot_hover" {
        // One big fan in a hoop, and the light under it.
        m.lathe(Mat::Metal, v3(0.0, 0.42, 0.0), Vec3::Y, &[[0.3, 0.0], [0.33, 0.02], [0.33, 0.13], [0.3, 0.15], [0.29, 0.13], [0.29, 0.02], [0.3, 0.0]], 32, paint);
        m.lathe(Mat::Metal, v3(0.0, 0.47, 0.0), Vec3::Y, &[[0.331, 0.0], [0.336, 0.004], [0.336, 0.03], [0.331, 0.034]], 32, red);
        m.lathe(Mat::Steel, v3(0.0, 0.42, 0.0), Vec3::Y, &[[0.0, 0.0], [0.05, 0.02], [0.07, 0.1], [0.08, 0.28], [0.0, 0.3]], 16, dark * 2.0);
        for i in 0..6 {
            let q = ry(i as f32 * 1.0472);
            m.slab(Mat::Steel, v3(0.0, 0.5, 0.0) + q * v3(0.0, 0.0, 0.17), v3(0.045, 0.004, 0.12), 0.002, q * rz(0.4), steel);
            if i % 2 == 0 {
                m.pipe(Mat::Steel, &[v3(0.0, 0.66, 0.0) + q * v3(0.0, 0.0, 0.1), v3(0.0, 0.56, 0.0) + q * v3(0.0, 0.0, 0.3)], 0.014, 8, steel);
            }
        }
        m.lathe(Mat::Glow, v3(0.0, 0.415, 0.0), Vec3::NEG_Y, &[[0.045, 0.0], [0.03, 0.012], [0.0, 0.016]], 14, v3(0.2, 0.9, 1.6));
        m.bind(HIPS);
        return;
    }
    for i in 0..2 {
        let r = |v: Vec3| side(v, i);
        let (h, k, a) = (r(f.hip), r(f.knee), r(f.ankle));
        joint_ball(m, h, 0.085, dark * 2.0);
        m.lathe(Mat::Steel, h, k - h, &[[0.05, 0.05], [0.055, 0.28]], 12, steel);
        m.slab(Mat::Metal, h.lerp(k, 0.5) + v3(0.0, 0.0, 0.03), v3(0.075, 0.1, 0.055), 0.02, arc(Vec3::NEG_Y, k - h), paint * 0.9);
        m.bind(THIGH + i as u8);
        m.lathe(Mat::Steel, k - Vec3::X * 0.075, Vec3::X, &[[0.0, 0.0], [0.062, 0.0], [0.066, 0.01], [0.066, 0.14], [0.062, 0.15], [0.0, 0.15]], 16, dark * 2.4);
        m.lathe(Mat::Metal, k + v3(0.0, -0.03, 0.0), a - k, &[[0.06, 0.0], [0.085, 0.04], [0.105, 0.2], [0.1, 0.25], [0.0, 0.25]], 16, paint);
        m.pipe(Mat::Steel, &[k + v3(0.0, 0.0, -0.05), a + v3(0.0, 0.03, -0.09)], 0.014, 8, Vec3::splat(0.35));
        m.bind(SHIN + i as u8);
        m.slab(Mat::Metal, a + v3(0.0, -0.075, 0.05), v3(0.105, 0.045, 0.19), 0.025, Quat::IDENTITY, paint * 0.75);
        m.slab(Mat::Plastic, a + v3(0.0, -0.118, 0.05), v3(0.11, 0.014, 0.195), 0.006, Quat::IDENTITY, dark);
        joint_ball(m, a + v3(0.0, -0.02, 0.0), 0.06, steel);
        m.slab(Mat::Metal, a + v3(0.0, -0.045, 0.19), v3(0.1, 0.03, 0.04), 0.015, rx(0.5), red);
        m.bind(FOOT + i as u8);
    }
}
fn bot_body(m: &mut Rigged, part: &str) {
    let [paint, dark, steel, red] = BOT;
    if part == "bot_light" {
        // A spine and a few ribs, with the works on show.
        m.lathe(Mat::Steel, v3(0.0, 0.88, 0.0), Vec3::Y, &(0..=18).flat_map(|i| { let y = i as f32 * 0.037; [[0.05, y], [0.036, y + 0.018]] }).collect::<Vec<_>>(), 12, dark * 2.4);
        for (y, r) in [(1.05, 0.17), (1.17, 0.2), (1.29, 0.22), (1.41, 0.21)] {
            m.pipe(Mat::Steel, &(0..=20).map(|i| i as f32 / 20.0 * std::f32::consts::TAU).map(|a| v3(a.sin() * r, y, a.cos() * r * 0.75)).collect::<Vec<_>>(), 0.012, 7, steel);
        }
        m.pipe(Mat::Steel, &[v3(-0.36, 1.4, 0.0), v3(0.36, 1.4, 0.0)], 0.03, 10, steel);
        m.slab(Mat::Metal, v3(0.0, 1.5, 0.0), v3(0.19, 0.05, 0.13), 0.02, Quat::IDENTITY, paint);
        m.slab(Mat::Metal, v3(0.0, 1.2, 0.0), v3(0.1, 0.1, 0.085), 0.015, Quat::IDENTITY, paint * 0.8);
        m.slab(Mat::Metal, v3(0.0, 1.2, 0.087), v3(0.07, 0.03, 0.006), 0.003, Quat::IDENTITY, red);
        m.lathe(Mat::Glow, v3(0.05, 1.26, 0.085), Vec3::Z, &[[0.014, 0.0], [0.0, 0.01]], 10, v3(1.2, 0.5, 0.08));
        for s in [-1.0, 1.0] {
            m.pipe(Mat::Plastic, &curve(&[v3(s * 0.07, 1.12, 0.03), v3(s * 0.13, 1.06, 0.05), v3(s * 0.09, 0.98, 0.03), v3(s * 0.04, 0.92, 0.0)], 4), 0.012, 7, [red, dark][(s > 0.0) as usize]);
        }
        m.bind(CHEST);
        return;
    }
    // Boiler of a body.
    m.lathe(Mat::Metal, v3(0.0, 0.95, 0.0), Vec3::Y, &[[0.0, -0.06], [0.2, -0.06], [0.25, -0.02], [0.29, 0.1], [0.305, 0.3], [0.3, 0.46], [0.26, 0.56], [0.19, 0.61], [0.17, 0.615]], 32, paint);
    for y in [0.98, 1.22, 1.44] {
        let r = 0.28 + 0.028 * ((y - 0.98f32) * 5.0).min(1.0);
        m.lathe(Mat::Metal, v3(0.0, y, 0.0), Vec3::Y, &[[r - 0.02, -0.016], [r + 0.012, -0.012], [r + 0.012, 0.012], [r - 0.02, 0.016]], 32, paint * 0.7);
        for i in 0..16 {
            let a = i as f32 * 0.3927 + 0.2;
            m.lathe(Mat::Steel, v3(a.cos() * (r + 0.01), y, a.sin() * (r + 0.01)), v3(a.cos(), 0.0, a.sin()), &[[0.009, 0.0], [0.008, 0.006], [0.0, 0.008]], 6, steel);
        }
    }
    // Chest hatch, lamp, dials, speaker.
    m.slab(Mat::Metal, v3(0.0, 1.32, 0.29), v3(0.13, 0.075, 0.025), 0.012, rx(-0.03), paint * 0.8);
    m.lathe(Mat::Glow, v3(-0.08, 1.34, 0.315), Vec3::Z, &[[0.018, 0.0], [0.014, 0.01], [0.0, 0.014]], 12, v3(1.2, 0.5, 0.08));
    for i in 0..2 {
        m.lathe(Mat::Steel, v3(-0.02 + i as f32 * 0.07, 1.335, 0.312), Vec3::Z, &[[0.027, 0.0], [0.027, 0.009], [0.023, 0.01], [0.022, 0.006], [0.0, 0.006]], 16, Vec3::splat(0.4));
        m.slab(Mat::Paint, v3(-0.02 + i as f32 * 0.07, 1.342, 0.32), v3(0.0014, 0.011, 0.001), 0.0005, rz(0.7 - 1.5 * i as f32), red);
    }
    for i in 0..5 {
        m.slab(Mat::Paint, v3(0.03, 1.285 - i as f32 * 0.009, 0.316), v3(0.08, 0.002, 0.002), 0.001, Quat::IDENTITY, dark * 0.3);
    }
    m.slab(Mat::Metal, v3(0.0, 1.1, 0.292), v3(0.09, 0.05, 0.012), 0.004, Quat::IDENTITY, v3(0.5, 0.46, 0.34));
    for (i, w) in [0.065, 0.05, 0.058].into_iter().enumerate() {
        m.slab(Mat::Paint, v3(w - 0.07, 1.125 - i as f32 * 0.024, 0.305), v3(w, 0.005, 0.001), 0.0005, Quat::IDENTITY, dark);
    }
    // Power pack.
    m.slab(Mat::Metal, v3(0.0, 1.3, -0.33), v3(0.17, 0.2, 0.085), 0.03, Quat::IDENTITY, paint * 0.55);
    for s in [-1.0, 1.0] {
        m.lathe(Mat::Steel, v3(s * 0.1, 1.18, -0.43), Vec3::Y, &[[0.0, 0.0], [0.045, 0.0], [0.05, 0.02], [0.05, 0.24], [0.03, 0.28], [0.0, 0.29]], 14, v3(0.32, 0.26, 0.1));
        m.pipe(Mat::Plastic, &curve(&[v3(s * 0.1, 1.47, -0.43), v3(s * 0.13, 1.56, -0.36), v3(s * 0.19, 1.55, -0.2), v3(s * 0.2, 1.49, -0.12)], 4), 0.016, 8, dark);
    }
    if part == "bot_heavy" {
        // Slabs of plate bolted on all round.
        for (z, back) in [(1.0, false), (-1.0, true)] {
            for x in [-1.0, 1.0] {
                let q = ry(x * z * 0.5 + if back { std::f32::consts::PI } else { 0.0 });
                m.slab(Mat::Metal, v3(x * 0.17, 1.27, z * 0.34), v3(0.17, 0.23, 0.022), 0.012, q * rx(-0.06), paint * 0.85);
                for y in [1.1, 1.44] {
                    m.lathe(Mat::Steel, v3(x * 0.17, y, z * 0.36) + q * v3(0.11, 0.0, 0.0), q * Vec3::Z, &[[0.018, 0.0], [0.016, 0.012], [0.0, 0.015]], 6, steel);
                }
            }
        }
        for s in [-1.0, 1.0] {
            m.slab(Mat::Metal, v3(s * 0.4, 1.53, 0.0), v3(0.13, 0.03, 0.17), 0.02, rz(s * -0.3), paint);
            m.slab(Mat::Metal, v3(s * 0.5, 1.45, 0.0), v3(0.022, 0.08, 0.17), 0.012, rz(s * 0.15), red);
        }
        m.slab(Mat::Metal, v3(0.0, 0.96, 0.29), v3(0.2, 0.08, 0.022), 0.01, rx(0.25), paint * 0.7);
    }
    m.bind(CHEST);
}
fn bot_head(m: &mut Rigged, part: &str) {
    let [paint, dark, steel, red] = BOT;
    if part == "bot_lens" {
        // One great eye on a stalk.
        m.lathe(Mat::Steel, v3(0.0, 1.53, 0.0), Vec3::Y, &[[0.1, 0.0], [0.05, 0.03], [0.045, 0.14], [0.06, 0.16]], 16, dark * 2.0);
        m.lathe(Mat::Metal, v3(0.0, 1.75, -0.13), Vec3::Z, &[[0.0, 0.0], [0.08, 0.0], [0.11, 0.03], [0.115, 0.17], [0.135, 0.19], [0.135, 0.27], [0.12, 0.28], [0.11, 0.25]], 28, paint);
        m.lathe(Mat::Gloss, v3(0.0, 1.75, 0.09), Vec3::Z, &[[0.115, 0.0], [0.1, 0.02], [0.06, 0.035], [0.0, 0.04]], 24, v3(0.02, 0.012, 0.03));
        m.lathe(Mat::Glow, v3(0.0, 1.75, 0.126), Vec3::Z, &[[0.03, 0.0], [0.02, 0.006], [0.0, 0.009]], 14, v3(2.6, 0.16, 0.05));
        m.lathe(Mat::Metal, v3(0.0, 1.75, 0.03), Vec3::Z, &[[0.137, 0.03], [0.142, 0.035], [0.142, 0.055], [0.137, 0.06]], 28, red);
        for s in [-1.0, 1.0] {
            m.pipe(Mat::Steel, &[v3(s * 0.05, 1.84, -0.08), v3(s * 0.11, 2.02, -0.13)], 0.004, 6, steel);
        }
        m.bind(HEAD);
        return;
    }
    if part == "bot_lamp" {
        // A floodlight for a face.
        m.lathe(Mat::Steel, v3(0.0, 1.54, 0.0), Vec3::Y, &[[0.14, 0.0], [0.14, 0.05], [0.07, 0.06]], 20, dark * 2.0);
        m.slab(Mat::Metal, v3(0.0, 1.71, -0.01), v3(0.21, 0.115, 0.1), 0.03, Quat::IDENTITY, paint);
        m.slab(Mat::Metal, v3(0.0, 1.84, 0.03), v3(0.22, 0.012, 0.13), 0.008, rx(0.12), red);
        m.lathe(Mat::Steel, v3(-0.065, 1.71, 0.08), Vec3::Z, &[[0.1, 0.0], [0.1, 0.05], [0.09, 0.05], [0.075, 0.03]], 24, steel);
        m.lathe(Mat::Glow, v3(-0.065, 1.71, 0.09), Vec3::Z, &[[0.088, 0.012], [0.06, 0.026], [0.0, 0.034]], 24, v3(2.4, 2.2, 1.6));
        m.lathe(Mat::Glow, v3(0.12, 1.74, 0.09), Vec3::Z, &[[0.026, 0.0], [0.02, 0.014], [0.0, 0.02]], 12, v3(2.6, 0.16, 0.05));
        for i in 0..4 {
            m.slab(Mat::Paint, v3(0.12, 1.68 - i as f32 * 0.016, 0.091), v3(0.045, 0.004, 0.002), 0.001, Quat::IDENTITY, dark * 0.4);
        }
        m.bind(HEAD);
        return;
    }
    // Head: a dome with one long eye.
    m.lathe(Mat::Steel, v3(0.0, 1.555, 0.0), Vec3::Y, &[[0.13, 0.0], [0.13, 0.05]], 24, dark * 2.0);
    m.lathe(Mat::Metal, v3(0.0, 1.6, 0.0), Vec3::Y, &[[0.0, 0.0], [0.175, 0.0], [0.19, 0.015], [0.19, 0.075]], 32, paint);
    m.lathe(Mat::Gloss, v3(0.0, 1.6, 0.0), Vec3::Y, &[[0.176, 0.072], [0.176, 0.13]], 32, v3(0.012, 0.01, 0.01));
    m.lathe(Mat::Metal, v3(0.0, 1.6, 0.0), Vec3::Y, &[[0.17, 0.126], [0.19, 0.126], [0.186, 0.16], [0.155, 0.215], [0.1, 0.25], [0.04, 0.265], [0.0, 0.267]], 32, paint);
    m.lathe(Mat::Glow, v3(0.0, 1.701, 0.165), Vec3::Z, &[[0.022, 0.0], [0.018, 0.016], [0.0, 0.021]], 14, v3(2.6, 0.16, 0.05));
    m.slab(Mat::Metal, v3(0.0, 1.8, 0.09), v3(0.018, 0.05, 0.1), 0.01, rx(0.55), red);
    m.pipe(Mat::Steel, &[v3(0.12, 1.75, -0.08), v3(0.13, 1.96, -0.1)], 0.004, 6, steel);
    m.lathe(Mat::Glow, v3(0.13, 1.95, -0.1), Vec3::Y, &[[0.0, 0.0], [0.011, 0.008], [0.0, 0.022]], 8, v3(1.8, 0.12, 0.04));
    m.bind(HEAD);
}
fn bot_arms(m: &mut Rigged, part: &str) {
    let ([paint, dark, steel, red], f) = (BOT, &MACHINE);
    for i in 0..2 {
        let r = |v: Vec3| side(v, i);
        let (s, e, w) = (r(f.shoulder), r(f.elbow), r(f.wrist));
        joint_ball(m, s, 0.095, dark * 2.0);
        m.lathe(Mat::Metal, s + r(v3(0.02, 0.02, 0.0)), r(v3(1.0, 0.75, 0.0)), &[[0.125, 0.0], [0.12, 0.05], [0.085, 0.09], [0.0, 0.105]], 20, paint);
        // Ribbed hose arms.
        let ribs = |a: Vec3, b: Vec3, r: f32| (0..=14).flat_map(move |i| { let l = a.distance(b); [[r, (i as f32 - 0.3) / 14.0 * l], [r * 0.82, (i as f32 + 0.2) / 14.0 * l]] }).collect::<Vec<_>>();
        m.lathe(Mat::Plastic, s, e - s, &ribs(s, e, 0.052), 12, dark);
        m.bind(ARM + i as u8);
        joint_ball(m, e, 0.068, steel);
        let d = (w - e).normalize();
        m.lathe(Mat::Metal, e + d * 0.03, d, &[[0.055, 0.0], [0.075, 0.02], [0.082, 0.2], [0.07, 0.27], [0.0, 0.275]], 18, paint);
        m.lathe(Mat::Metal, e + d * 0.12, d, &[[0.078, 0.0], [0.0835, 0.0], [0.085, 0.03], [0.079, 0.03]], 18, red);
        m.bind(FORE + i as u8);
        if part == "bot_saws" {
            // A blade on either hand, upright.
            m.lathe(Mat::Steel, w - d * 0.02, d, &[[0.05, 0.0], [0.05, 0.05], [0.03, 0.06], [0.03, 0.1], [0.0, 0.1]], 12, steel);
            let (c, x) = (w + d * 0.17, d.cross(Vec3::Z).cross(d).normalize().cross(d).normalize());
            let teeth: Vec<[f32; 2]> = vec![[0.0, -0.005], [0.125, -0.004], [0.13, 0.0], [0.125, 0.004], [0.0, 0.005]];
            m.lathe(Mat::Steel, c, x, &teeth, 28, Vec3::splat(0.42));
            for k in 0..14 {
                let a = Quat::from_axis_angle(x, k as f32 * 0.4488);
                m.slab(Mat::Steel, c + a * (d * 0.134), v3(0.004, 0.013, 0.013), 0.002, Quat::from_mat3(&Mat3::from_cols(x, a * d, x.cross(a * d))) * rx(0.785), Vec3::splat(0.35));
            }
            m.lathe(Mat::Metal, c - x * 0.02, x, &[[0.0, 0.0], [0.035, 0.0], [0.035, 0.04], [0.0, 0.04]], 12, red);
        } else if i == 0 {
            // Clamp.
            m.lathe(Mat::Steel, w - d * 0.02, d, &[[0.035, 0.0], [0.035, 0.05], [0.055, 0.06], [0.055, 0.085], [0.0, 0.085]], 12, steel);
            let u = d.cross(Vec3::Z).normalize();
            for a in [0.0, 2.09, 4.19] {
                let o = Quat::from_axis_angle(d, a) * u;
                let b = w + d * 0.06;
                m.pipe(Mat::Steel, &[b + o * 0.04, b + o * 0.085 + d * 0.06, b + o * 0.075 + d * 0.12, b + o * 0.02 + d * 0.17], 0.013, 6, steel);
            }
        } else if part == "bot_nails" {
            // Short and square, with a drum of nails.
            m.lathe(Mat::Steel, w - d * 0.02, d, &[[0.055, 0.0], [0.055, 0.05], [0.0, 0.05]], 12, steel);
            let up = d.cross(Vec3::Z).normalize();
            let q = Quat::from_mat3(&Mat3::from_cols(up, d.cross(up), d));
            m.slab(Mat::Metal, w + d * 0.11, v3(0.04, 0.035, 0.09), 0.01, q, paint * 0.8);
            m.pipe(Mat::Steel, &[w + d * 0.18, w + d * 0.29], 0.014, 10, dark * 2.0);
            m.lathe(Mat::Steel, w + d * 0.26, d, &[[0.022, 0.0], [0.022, 0.03], [0.012, 0.031]], 12, dark * 1.4);
            m.lathe(Mat::Metal, w + d * 0.1 + q * v3(0.0, -0.035, 0.0), q * Vec3::NEG_Y, &[[0.0, 0.0], [0.062, 0.0], [0.062, 0.05], [0.0, 0.05]], 16, red);
        } else {
            // Laser.
            m.lathe(Mat::Steel, w - d * 0.02, d, &[[0.055, 0.0], [0.055, 0.04], [0.03, 0.05], [0.03, 0.2], [0.042, 0.21], [0.042, 0.25], [0.02, 0.25], [0.018, 0.23], [0.0, 0.23]], 14, dark * 1.6);
            m.lathe(Mat::Glow, w + d * 0.212, d, &[[0.017, 0.0], [0.0, 0.004]], 10, v3(2.2, 0.12, 0.05));
            for k in 0..4 {
                m.lathe(Mat::Steel, w + d * (0.05 + 0.03 * k as f32), d, &[[0.03, 0.0], [0.045, 0.002], [0.045, 0.01], [0.03, 0.012]], 14, v3(0.35, 0.2, 0.1));
            }
        }
        m.bind(HAND + i as u8);
    }
}

// ------------------------------------------------------------------------------------ the fox

// 0 rump, 1 chest, 2 head, 3-4 tail, 5 jaw, then per leg (front left, front right, back left, back right): upper, lower, paw.
const RUMP: Vec3 = v3(0.0, 0.6, -0.3);
const BREAST: Vec3 = v3(0.0, 0.6, 0.0);
const NAPE: Vec3 = v3(0.0, 0.7, 0.36);
const TAIL: [Vec3; 2] = [v3(0.0, 0.6, -0.48), v3(0.0, 0.42, -0.78)];
const JAW: Vec3 = v3(0.0, 0.775, 0.5);
const LEGS: [[Vec3; 3]; 4] = [
    [v3(0.1, 0.52, 0.24), v3(0.115, 0.32, 0.18), v3(0.115, 0.05, 0.23)],
    [v3(-0.1, 0.52, 0.24), v3(-0.115, 0.32, 0.18), v3(-0.115, 0.05, 0.23)],
    [v3(0.1, 0.55, -0.36), v3(0.115, 0.25, -0.47), v3(0.115, 0.05, -0.38)],
    [v3(-0.1, 0.55, -0.36), v3(-0.115, 0.25, -0.47), v3(-0.115, 0.05, -0.38)],
];

struct Four {
    lift: Vec3,
    turn: Quat,
    chest: Quat,
    head: Quat,
    jaw: f32,
    tail: Quat,
    paw: [Vec3; 4],
}
fn fox_move(act: Act, t: f32, speed: f32) -> Four {
    let mut p = Four { lift: Vec3::ZERO, turn: Quat::IDENTITY, chest: rx(0.03 * (t * 2.2).sin()), head: rx(0.12) * ry((t * 0.7).sin() * 0.4), jaw: 0.1 + 0.05 * (t * 5.0).sin(), tail: ry((t * 1.3).sin() * 0.25), paw: LEGS.map(|l| l[2]) };
    match act {
        Act::Walk | Act::Run => {
            let run = act == Act::Run;
            let stride = if run { 0.34 } else { 0.14 };
            let w = std::f32::consts::PI * if run { speed * 0.62 } else { 1.3 } / (2.0 * stride);
            // Trot on the diagonals; gallop front and back together.
            let off = if run { [0.0, 0.7, 3.4, 4.1] } else { [0.0, 3.14, 3.14, 0.0] };
            for i in 0..4 {
                let (s, c) = (t * w + off[i]).sin_cos();
                p.paw[i] += v3(0.0, c.max(0.0) * if run { 0.17 } else { 0.07 }, s * stride);
            }
            let g = (t * w).sin();
            if run {
                p.lift.y = 0.05 * (t * w + 0.8).cos();
                p.turn = rx(0.13 * g);
                p.chest = rx(-0.22 * g);
                p.head = rx(0.1 * g + 0.1);
                p.jaw = 0.35;
                p.tail = rx(0.5 + 0.2 * g);
            } else {
                p.lift.y = 0.01 * (t * w * 2.0).sin();
                p.tail = ry(0.2 * g);
            }
        }
        Act::Attack => {
            // Crouch, then lunge with the jaws.
            let (a, b) = (ease(t / 0.24), ease((t - 0.26) / 0.18));
            p.lift = v3(0.0, -0.13 * a + 0.2 * b, -0.12 * a + 0.4 * b);
            p.turn = rx(0.1 * a - 0.4 * b);
            p.head = rx(0.2 * a - 0.1 * b);
            p.jaw = 0.2 + 0.7 * a - 0.8 * b;
            for i in 0..2 {
                p.paw[i] += v3(0.0, 0.22 * b, 0.4 * b);
            }
        }
        Act::Die => {
            let b = ease(t / 0.5);
            p.lift = v3(0.0, -0.45 * b, 0.0);
            p.turn = rz(1.45 * b);
            p.head = rx(0.35 * b);
            p.jaw = 0.45 * b;
            p.tail = Quat::IDENTITY;
            for (i, l) in LEGS.iter().enumerate() {
                let low = i % 2 == 1;
                p.paw[i] = l[2].lerp(v3(-0.5, if low { 0.05 } else { 0.14 }, l[2].z * 1.15 + if low { 0.1 } else { 0.0 }), b);
            }
        }
        Act::Idle | Act::Sleep | Act::Sit => {}
    }
    p
}
fn fox_pose(act: Act, clock: f32, was: (Act, f32), k: f32, speed: f32, out: &mut Vec<Mat4>) {
    let mut p = fox_move(act, clock, speed);
    if k < 1.0 {
        let o = fox_move(was.0, was.1 + clock, speed);
        p = Four {
            lift: o.lift.lerp(p.lift, k),
            turn: o.turn.slerp(p.turn, k),
            chest: o.chest.slerp(p.chest, k),
            head: o.head.slerp(p.head, k),
            jaw: o.jaw + (p.jaw - o.jaw) * k,
            tail: o.tail.slerp(p.tail, k),
            paw: std::array::from_fn(|i| o.paw[i].lerp(p.paw[i], k)),
        };
    }
    out.resize(18, Mat4::IDENTITY);
    out[0] = joint(RUMP, RUMP + p.lift, p.turn);
    let cq = p.turn * p.chest;
    out[1] = joint(BREAST, out[0].transform_point3(BREAST), cq);
    let hq = cq * p.head;
    out[2] = joint(NAPE, out[1].transform_point3(NAPE), hq);
    out[5] = joint(JAW, out[2].transform_point3(JAW), hq * rx(p.jaw));
    let tq = p.turn * p.tail;
    out[3] = joint(TAIL[0], out[0].transform_point3(TAIL[0]), tq);
    out[4] = joint(TAIL[1], out[3].transform_point3(TAIL[1]), tq * p.tail);
    for (i, l) in LEGS.iter().enumerate() {
        let b = if i < 2 { 1 } else { 0 };
        let base = if b == 1 { cq } else { p.turn };
        let at = out[b].transform_point3(l[0]);
        let (mid, end) = bend(at, p.paw[i], l[0].distance(l[1]), l[1].distance(l[2]), base * Vec3::NEG_Z);
        let q1 = arc(base * (l[1] - l[0]), mid - at) * base;
        let q2 = arc(q1 * (l[2] - l[1]), end - mid) * q1;
        out[6 + i * 3] = joint(l[0], at, q1);
        out[7 + i * 3] = joint(l[1], mid, q2);
        out[8 + i * 3] = joint(l[2], end, base);
    }
}

fn fox(detail: f32) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged::default());
    // An arctic fox the size of a wolf, losing its coat.
    let (fur, raw, dark) = (v3(0.25, 0.225, 0.19), v3(0.26, 0.1, 0.075), v3(0.07, 0.055, 0.045));
    let coat = move |p: Vec3, c: Vec3| {
        let n = noise3(p * 6.0 + 3.0) * 0.7 + noise3(p * 19.0) * 0.3;
        let c = c.lerp(dark, ((p.y - 0.66) * 4.0).clamp(0.0, 0.6) * (p.z < 0.4) as u8 as f32);
        let c = c * (0.8 + 0.4 * noise3(p * v3(30.0, 30.0, 12.0)));
        c.lerp(raw * (0.7 + 0.6 * noise3(p * 40.0)), ((n - 0.585) * 12.0).clamp(0.0, 1.0))
    };
    let mut c = Clay::new(fur);
    c.rough = (0.008, v3(60.0, 60.0, 20.0));
    c.k = 0.06;
    c.cap([0.0, 0.6, -0.36], [0.0, 0.6, -0.2], 0.105, 0.1).on(0);
    c.cap([0.0, 0.6, -0.12], [0.0, 0.585, 0.22], 0.105, 0.135).s(0.92, 1.12, 1.0).on(1);
    c.cap([0.0, 0.62, 0.22], [0.0, 0.76, 0.42], 0.115, 0.085).on(1);
    for i in 0..5 {
        for s in [-1.0, 1.0] {
            let z = -0.14 + i as f32 * 0.055;
            c.cap([s * 0.1, 0.63, z], [s * 0.075, 0.51, z + 0.03], 0.012, 0.011).on(1).k(0.012);
        }
    }
    for i in 0..9 {
        // Spine pushed up through the skin.
        let z = -0.42 + i as f32 * 0.08;
        c.cap([0.0, 0.71, z], [0.0, 0.76 + 0.02 * (i % 2) as f32, z - 0.03], 0.013, 0.005).on(if i < 4 { 0 } else { 1 }).k(0.012);
    }
    c.ball([-0.08, 0.68, 0.1], [0.05, 0.045, 0.055]).on(1).k(0.03);
    c.ball([0.07, 0.62, -0.33], [0.055, 0.05, 0.05]).on(0).k(0.03);
    c.cap(TAIL[0].to_array(), TAIL[1].to_array(), 0.035, 0.05).on(3);
    c.cap(TAIL[1].to_array(), [0.0, 0.34, -0.96], 0.05, 0.014).on(4);
    for (i, l) in LEGS.iter().enumerate() {
        let b = 6 + i as u8 * 3;
        let back = i > 1;
        c.cap(l[0].to_array(), l[1].to_array(), if back { 0.085 } else { 0.062 }, 0.032).on(b).k(0.05);
        c.cap(l[1].to_array(), l[2].to_array(), 0.031, 0.022).on(b + 1).k(0.02);
        c.cap((l[2] + v3(0.0, -0.018, -0.005)).to_array(), (l[2] + v3(0.0, -0.022, 0.05)).to_array(), 0.028, 0.028).on(b + 2).k(0.015).col(dark);
    }
    c.mesh(&mut m, 0.0169, Mat::Fur, &coat);
    let mut c = Clay::new(fur);
    c.rough = (0.003, v3(90.0, 90.0, 30.0));
    c.k = 0.03;
    c.bone = 2;
    c.ball([0.0, 0.8, 0.5], [0.078, 0.07, 0.085]);
    c.cap([0.0, 0.79, 0.56], [0.0, 0.775, 0.7], 0.044, 0.024);
    c.cap([0.0, 0.74, 0.38], [0.0, 0.79, 0.47], 0.085, 0.07);
    c.ball([0.0, 0.782, 0.72], [0.014, 0.012, 0.012]).k(0.006).col(Vec3::splat(0.01));
    for s in [-1.0, 1.0] {
        c.cap([s * 0.05, 0.85, 0.46], [s * 0.078, 0.955, 0.45], 0.03, 0.009).s(1.0, 1.0, 0.55).k(0.02).col(dark);
        c.ball([s * 0.056, 0.89, 0.478], [0.016, 0.04, 0.014]).cut().k(0.008);
        c.cap([s * 0.05, 0.825, 0.56], [s * 0.02, 0.82, 0.585], 0.012, 0.01).k(0.012);
        c.ball([s * 0.04, 0.808, 0.578], [0.012, 0.01, 0.014]).cut().k(0.006);
        c.ball([s * 0.055, 0.765, 0.55], [0.025, 0.025, 0.04]).k(0.02);
    }
    c.mesh(&mut m, 0.0062, Mat::Fur, &coat);
    let mut c = Clay::new(raw * 0.8);
    c.k = 0.015;
    c.bone = 5;
    for s in [-1.0, 1.0] {
        c.cap([s * 0.035, 0.762, 0.51], [s * 0.012, 0.735, 0.675], 0.015, 0.011);
    }
    c.cap([0.0, 0.742, 0.55], [0.0, 0.737, 0.655], 0.013, 0.011).col(v3(0.25, 0.07, 0.06));
    c.mesh(&mut m, 0.006, Mat::Skin, &|_, c| c);
    let tooth = v3(0.45, 0.38, 0.25);
    for s in [-1.0, 1.0] {
        for i in 0..6 {
            let z = 0.57 + i as f32 * 0.022;
            let x = s * (0.034 - i as f32 * 0.0037);
            let l = if i == 4 { 0.034 } else { 0.015 };
            m.pipe(Mat::Skin, &[v3(x, 0.768, z), v3(x * 1.05, 0.768 - l * 0.6, z), v3(x, 0.768 - l, z - 0.003)], 0.0032, 5, tooth);
        }
        m.bind(2);
        for i in 0..6 {
            let z = 0.575 + i as f32 * 0.018;
            let x = s * (0.028 - i as f32 * 0.0035);
            let l = if i == 5 { 0.03 } else { 0.013 };
            m.pipe(Mat::Skin, &[v3(x, 0.745, z), v3(x * 1.1, 0.745 + l, z)], 0.003, 5, tooth);
        }
        m.bind(5);
        // Milky, and one more than there should be.
        for (p, r) in [(v3(s * 0.043, 0.808, 0.572), 0.011), (v3(0.034, 0.842, 0.555), 0.0085 * (s > 0.0) as u8 as f32)] {
            if r > 0.0 {
                let ball: Vec<[f32; 2]> = (0..=6).map(|i| i as f32 / 6.0 * 3.1416).map(|a| [r * a.sin(), -r * a.cos()]).collect();
                m.lathe(Mat::Gloss, p, v3(s * 0.6, 0.1, 1.0), &ball, 10, v3(0.55, 0.52, 0.3));
            }
        }
        m.bind(2);
    }
    // Ruff and brush, coming out in tufts.
    open.geo.m(Mat::Hair);
    let r = &mut crate::city::Rng::new(4);
    let n = if detail > 1.5 { 90 } else { 420 };
    for i in 0..n {
        let k = i as f32 / n as f32;
        let a = i as f32 * 2.4;
        let c = v3(0.0, 0.62, 0.16).lerp(v3(0.0, 0.76, 0.4), k);
        let d = v3(a.cos(), a.sin(), 0.0);
        let o = c + d * (0.112 - 0.035 * k);
        if noise3(o * 9.0) > 0.36 {
            tuft(&mut open, o, (d * 0.55 + v3(r.range(-0.2, 0.2), -0.15, -0.8)).normalize(), 0.075, 0.03, fur * r.range(0.5, 1.15), 1, r);
        }
    }
    for i in 0..n / 2 {
        let k = i as f32 / (n / 2) as f32;
        let a = i as f32 * 2.4;
        let (p, b) = if k < 0.5 { (TAIL[0].lerp(TAIL[1], k * 2.0), 3) } else { (TAIL[1].lerp(v3(0.0, 0.34, -0.96), k * 2.0 - 1.0), 4) };
        let d = v3(a.cos(), a.sin() * 0.8, 0.0);
        tuft(&mut open, p + d * 0.035 * (1.2 - k), (d * 0.5 + v3(0.0, -0.3, -0.8)).normalize(), 0.09, 0.032, fur.lerp(dark, k * k), b, r);
    }
    [m, open]
}

// ------------------------------------------------------------------------------- power armour

const SUIT: Frame = Frame { hips: v3(0.0, 1.06, 0.0), chest: v3(0.0, 1.24, 0.0), neck: v3(0.0, 1.74, 0.02), shoulder: v3(0.31, 1.6, 0.0), elbow: v3(0.5, 1.31, -0.02), wrist: v3(0.66, 1.05, 0.01), hip: v3(0.15, 1.02, 0.0), knee: v3(0.17, 0.57, 0.02), ankle: v3(0.18, 0.13, -0.01) };

/// Standing guard with a laser rifle across the chest, the head turned `look` to the left.
pub fn knight_pose(t: f32, look: f32, out: &mut Vec<Mat4>) -> &'static str {
    let f = &SUIT;
    let breath = (t * 1.5).sin();
    let mut p = Pose {
        hips: v3((t * 0.5).sin() * 0.01, -0.02, 0.0),
        turn: Quat::IDENTITY,
        chest: rx(0.03 + breath * 0.008) * ry(look * 0.15),
        head: ry(look * 0.85) * rx(0.05),
        hand: [Vec3::ZERO; 2],
        elbow: [v3(0.8, -1.0, -0.2), v3(-0.9, -0.8, -0.5)],
        palm: [Quat::IDENTITY; 2],
        foot: [0, 1].map(|i| side(f.ankle + v3(0.05, 0.0, if i == 0 { 0.08 } else { -0.06 }), i)),
        toe: [0.0; 2],
        held: v3(-0.12, 1.2 + breath * 0.004, 0.37),
        aim: ry(0.95) * rx(0.38),
    };
    p.hand = [p.held + p.aim * v3(0.0, -0.09, 0.3), p.held + p.aim * v3(0.0, -0.12, -0.1)];
    stand(f, &p, out);
    "knight"
}

fn knight(detail: f32) -> [Rigged; 2] {
    let (mut m, open) = (Rigged { detail, ..default() }, Rigged::default());
    let f = &SUIT;
    let (plate, dark, steel) = (v3(0.115, 0.125, 0.11), v3(0.045, 0.045, 0.048), Vec3::splat(0.2));
    let q = Quat::IDENTITY;
    let bolts = |m: &mut Rigged, p: &[Vec3], n: Vec3| p.iter().for_each(|p| m.lathe(Mat::Steel, *p, n, &[[0.013, 0.0], [0.011, 0.007], [0.0, 0.01]], 6, steel * 1.3));
    // Breastplate and belly: thick shells one above the other.
    let mut c = Clay::new(plate);
    c.k = 0.02;
    c.bone = CHEST;
    c.slab([0.0, 1.49, 0.02], [0.275, 0.17, 0.195], 0.1, q);
    c.slab([0.0, 1.52, 0.17], [0.2, 0.11, 0.06], 0.045, rx(-0.18)).k(0.012);
    c.slab([0.0, 1.29, 0.015], [0.2, 0.075, 0.15], 0.06, q).k(0.008);
    c.slab([0.0, 1.66, 0.0], [0.2, 0.06, 0.16], 0.05, q);
    c.slab([0.0, 1.5, 0.235], [0.007, 0.1, 0.03], 0.004, rx(-0.18)).cut().k(0.004);
    c.mesh(&mut m, 0.0125, Mat::Metal, &|p, c| c * (0.8 + 0.4 * noise3(p * 7.0)));
    for x in [-1.0, 1.0] {
        bolts(&mut m, &[v3(x * 0.16, 1.6, 0.206), v3(x * 0.16, 1.44, 0.235)], v3(0.0, 0.1, 1.0));
        // Hoses from the pack over the shoulders to the helmet.
        m.pipe(Mat::Plastic, &curve(&[v3(x * 0.13, 1.55, -0.3), v3(x * 0.17, 1.77, -0.22), v3(x * 0.16, 1.79, -0.04), v3(x * 0.13, 1.71, 0.1)], 5), 0.022, 8, dark);
    }
    m.lathe(Mat::Steel, v3(0.0, 1.69, 0.01), Vec3::Y, &[[0.17, 0.0], [0.175, 0.03], [0.155, 0.055], [0.12, 0.06]], 24, steel);
    m.slab(Mat::Metal, v3(0.0, 1.47, -0.27), v3(0.2, 0.19, 0.085), 0.03, q, plate * 0.7);
    for x in [-0.1, 0.1] {
        m.lathe(Mat::Steel, v3(x, 1.3, -0.385), Vec3::Y, &[[0.0, 0.0], [0.055, 0.0], [0.062, 0.02], [0.062, 0.28], [0.045, 0.33], [0.0, 0.34]], 16, steel);
    }
    m.lathe(Mat::Plastic, v3(0.0, 1.12, 0.0), Vec3::Y, &(0..=8).map(|i| [0.165 - 0.012 * (i % 2) as f32, i as f32 * 0.018]).collect::<Vec<_>>(), 20, dark);
    m.bind(CHEST);
    // Helmet: a pot with two round lenses, a snout and a lamp.
    let mut c = Clay::new(plate);
    c.k = 0.015;
    c.bone = HEAD;
    c.ball([0.0, 1.89, 0.0], [0.135, 0.15, 0.155]);
    c.slab([0.0, 1.83, 0.02], [0.125, 0.075, 0.135], 0.05, q);
    c.slab([0.0, 1.945, 0.11], [0.12, 0.018, 0.055], 0.012, rx(0.2)).k(0.008);
    c.cap([0.0, 1.82, 0.13], [0.0, 1.8, 0.185], 0.05, 0.045).k(0.012);
    for x in [-1.0, 1.0] {
        c.ball([x * 0.055, 1.895, 0.155], [0.037, 0.034, 0.035]).cut().k(0.005);
        c.slab([x * 0.133, 1.875, 0.0], [0.018, 0.045, 0.045], 0.014, q).k(0.006);
    }
    c.slab([0.0, 1.99, -0.02], [0.012, 0.055, 0.12], 0.008, q).k(0.008);
    c.mesh(&mut m, 0.0075, Mat::Metal, &|p, c| c * (0.8 + 0.4 * noise3(p * 11.0)));
    for x in [-1.0, 1.0] {
        m.lathe(Mat::Steel, v3(x * 0.055, 1.895, 0.122), v3(x * 0.2, 0.0, 1.0), &[[0.036, 0.0], [0.038, 0.02], [0.031, 0.022], [0.03, 0.012]], 18, dark * 1.6);
        m.lathe(Mat::Glow, v3(x * 0.055, 1.895, 0.122), v3(x * 0.2, 0.0, 1.0), &[[0.031, 0.012], [0.017, 0.017], [0.0, 0.019]], 16, v3(0.5, 0.26, 0.05));
        m.lathe(Mat::Plastic, v3(x * 0.03, 1.785, 0.17), v3(x * 0.9, -0.35, 0.75), &[[0.0, 0.0], [0.032, 0.0], [0.034, 0.045], [0.026, 0.055], [0.0, 0.055]], 14, dark);
    }
    for i in 0..4 {
        m.slab(Mat::Paint, v3(0.0, 1.835 - i as f32 * 0.014, 0.2235 - i as f32 * 0.002), v3(0.026, 0.003, 0.002), 0.001, q, dark * 0.3);
    }
    m.lathe(Mat::Steel, v3(0.115, 1.975, 0.03), Vec3::Z, &[[0.0, 0.0], [0.026, 0.0], [0.032, 0.05], [0.032, 0.075], [0.027, 0.077]], 14, dark * 1.8);
    m.lathe(Mat::Gloss, v3(0.115, 1.975, 0.03), Vec3::Z, &[[0.028, 0.068], [0.0, 0.074]], 14, Vec3::splat(0.3));
    m.bind(HEAD);
    // Hips: belt, and plates hanging from it.
    m.slab(Mat::Metal, v3(0.0, 1.04, 0.0), v3(0.2, 0.075, 0.15), 0.04, q, plate * 0.75);
    m.slab(Mat::Metal, v3(0.0, 0.95, 0.12), v3(0.085, 0.095, 0.035), 0.02, rx(0.08), plate);
    m.slab(Mat::Leather, v3(0.0, 1.105, 0.0), v3(0.208, 0.022, 0.16), 0.01, q, v3(0.1, 0.055, 0.03));
    m.bind(HIPS);
    let along = |a: Vec3, b: Vec3| arc(Vec3::Y, a - b);
    for i in 0..2 {
        let r = |v: Vec3| side(v, i);
        let (s, e, w) = (r(f.shoulder), r(f.elbow), r(f.wrist));
        let b = i as u8;
        // Shoulder guards are what you notice first.
        let mut c = Clay::new(plate);
        c.k = 0.012;
        c.bone = ARM + b;
        c.ball((s + r(v3(0.045, 0.02, 0.0))).into(), [0.15, 0.155, 0.165]);
        c.ball((s + r(v3(-0.05, -0.17, 0.0))).into(), [0.22, 0.13, 0.22]).cut().k(0.01);
        c.ball((s + r(v3(0.045, 0.02, 0.0))).into(), [0.16, 0.05, 0.175]).k(0.01);
        c.mesh(&mut m, 0.0105, Mat::Metal, &|p, c| c * (0.8 + 0.4 * noise3(p * 9.0)));
        bolts(&mut m, &[s + r(v3(0.1, 0.06, 0.135)), s + r(v3(0.1, 0.06, -0.135))], r(v3(0.6, 0.3, 0.0)));
        m.pipe(Mat::Plastic, &[s, s.lerp(e, 0.5), e], 0.06, 12, dark);
        m.slab(Mat::Metal, s.lerp(e, 0.66), v3(0.075, 0.075, 0.08), 0.03, along(s, e), plate * 0.85);
        m.bind(ARM + b);
        m.lathe(Mat::Steel, e - r(v3(0.075, -0.02, 0.0)), r(v3(1.0, 0.0, 0.0)), &[[0.0, 0.0], [0.06, 0.0], [0.066, 0.01], [0.066, 0.13], [0.06, 0.14], [0.0, 0.14]], 16, steel);
        let d = (w - e).normalize();
        m.lathe(Mat::Metal, e + d * 0.05, d, &[[0.06, 0.0], [0.082, 0.01], [0.098, 0.06], [0.092, 0.2], [0.075, 0.235], [0.0, 0.235]], 18, plate);
        m.lathe(Mat::Steel, e + d * 0.2, d, &[[0.09, 0.0], [0.1, 0.004], [0.1, 0.026], [0.088, 0.03]], 18, steel);
        m.bind(FORE + b);
        // Gauntlet, closed round something.
        let mut c = Clay::new(dark * 1.5);
        c.k = 0.008;
        c.bone = HAND + b;
        let (n, x) = (Vec3::Z, d.cross(Vec3::Z).normalize());
        c.cap((w + d * 0.02).into(), (w + d * 0.07).into(), 0.045, 0.045);
        for k in 0..4 {
            let o = w + d * 0.095 + n * (0.036 - k as f32 * 0.024);
            let inward = x * if i == 0 { -1.0 } else { 1.0 };
            c.cap(o.into(), (o + d * 0.045 + inward * 0.008).into(), 0.017, 0.016);
            c.cap((o + d * 0.045 + inward * 0.008).into(), (o + d * 0.035 + inward * 0.05).into(), 0.016, 0.014);
        }
        c.mesh(&mut m, 0.0068, Mat::Leather, &|_, c| c);
        m.slab(Mat::Metal, w + d * 0.06, v3(0.047, 0.045, 0.05), 0.014, along(e, w), plate * 0.8);
        m.bind(HAND + b);
        let (h, k, a) = (r(f.hip), r(f.knee), r(f.ankle));
        m.pipe(Mat::Plastic, &[h, h.lerp(k, 0.5), k], 0.08, 12, dark);
        m.lathe(Mat::Metal, h + (k - h).normalize() * 0.08, k - h, &[[0.09, 0.0], [0.125, 0.015], [0.13, 0.12], [0.112, 0.27], [0.08, 0.285]], 20, plate);
        m.slab(Mat::Metal, h + r(v3(0.11, -0.06, 0.0)), v3(0.03, 0.12, 0.1), 0.02, rz(if i == 0 { 0.12 } else { -0.12 }), plate * 0.85);
        m.bind(THIGH + b);
        let mut c = Clay::new(plate);
        c.k = 0.014;
        c.bone = SHIN + b;
        c.ball((k + v3(0.0, 0.01, 0.055)).into(), [0.085, 0.1, 0.07]);
        c.cap((k - v3(0.0, 0.1, 0.0)).into(), (a + v3(0.0, 0.1, 0.0)).into(), 0.098, 0.125);
        c.slab((k.lerp(a, 0.55) + v3(0.0, 0.0, 0.1)).into(), [0.055, 0.15, 0.03], 0.018, rx(-0.05)).k(0.01);
        c.mesh(&mut m, 0.0115, Mat::Metal, &|p, c| c * (0.8 + 0.4 * noise3(p * 9.0)));
        m.pipe(Mat::Steel, &[k + v3(0.0, -0.02, -0.075), a + v3(0.0, 0.09, -0.13)], 0.018, 8, steel * 1.4);
        m.bind(SHIN + b);
        let mut c = Clay::new(plate * 0.85);
        c.k = 0.02;
        c.bone = FOOT + b;
        c.slab((a + v3(0.0, -0.045, 0.055)).into(), [0.115, 0.06, 0.2], 0.045, q);
        c.slab((a + v3(0.0, -0.05, 0.2)).into(), [0.12, 0.055, 0.075], 0.045, q).k(0.01);
        c.mesh(&mut m, 0.0115, Mat::Metal, &|p, c| c * (0.75 + 0.4 * noise3(p * 9.0)));
        m.slab(Mat::Plastic, a + v3(0.0, -0.115, 0.06), v3(0.125, 0.015, 0.22), 0.006, q, dark);
        m.bind(FOOT + b);
    }
    laser_rifle(&mut m);
    m.bind(HELD);
    [m, open]
}
/// Points along +z, the grip just behind the middle.
fn laser_rifle(m: &mut Rigged) {
    let (body, dark, q) = (v3(0.2, 0.21, 0.19), v3(0.04, 0.04, 0.042), Quat::IDENTITY);
    m.slab(Mat::Metal, v3(0.0, 0.0, 0.03), v3(0.034, 0.05, 0.2), 0.012, q, body);
    m.slab(Mat::Metal, v3(0.0, 0.0, 0.37), v3(0.027, 0.034, 0.15), 0.01, q, body * 0.8);
    m.slab(Mat::Planks, v3(0.0, -0.045, 0.3), v3(0.026, 0.018, 0.11), 0.009, q, v3(0.3, 0.17, 0.08));
    // Emitter: rings round a lens.
    m.lathe(Mat::Steel, v3(0.0, 0.0, 0.51), Vec3::Z, &[[0.0, 0.0], [0.024, 0.0], [0.024, 0.05], [0.034, 0.055], [0.034, 0.08], [0.024, 0.085], [0.024, 0.11], [0.034, 0.115], [0.034, 0.15], [0.02, 0.152], [0.018, 0.13]], 16, dark * 2.2);
    m.lathe(Mat::Glow, v3(0.0, 0.0, 0.51), Vec3::Z, &[[0.019, 0.132], [0.0, 0.14]], 12, v3(2.6, 0.14, 0.05));
    // The cell that feeds it, a coil on top, sights, grip and stock.
    m.slab(Mat::Glow, v3(0.0, 0.004, 0.06), v3(0.0355, 0.012, 0.055), 0.002, q, v3(1.6, 0.1, 0.03));
    m.slab(Mat::Metal, v3(0.0, -0.085, 0.06), v3(0.024, 0.045, 0.05), 0.008, q, v3(0.34, 0.24, 0.05));
    m.lathe(Mat::Steel, v3(0.0, 0.066, -0.1), Vec3::Z, &(0..=22).map(|i| [if i % 2 == 0 { 0.019 } else { 0.014 }, i as f32 * 0.012]).collect::<Vec<_>>(), 12, v3(0.45, 0.22, 0.08));
    for z in [-0.12, 0.17] {
        m.slab(Mat::Steel, v3(0.0, 0.065, z), v3(0.013, 0.024, 0.01), 0.003, q, dark * 2.0);
    }
    m.slab(Mat::Steel, v3(0.0, 0.05, 0.5), v3(0.003, 0.022, 0.007), 0.001, q, dark);
    m.slab(Mat::Plastic, v3(0.0, -0.1, -0.1), v3(0.017, 0.06, 0.024), 0.01, rx(0.3), dark);
    m.slab(Mat::Metal, v3(0.0, -0.01, -0.25), v3(0.022, 0.03, 0.1), 0.01, rx(-0.1), body * 0.7);
    m.slab(Mat::Planks, v3(0.0, -0.045, -0.37), v3(0.023, 0.07, 0.05), 0.014, rx(-0.06), v3(0.26, 0.14, 0.07));
}

// ------------------------------------------------------------------------------ eight or six legs

/// Bones: body, hind part, then upper and lower half of every leg, left before right, front pair first.
struct Bug {
    legs: usize,
    body: Vec3,
    tail: Vec3,
    /// From front to back, on the left: where a leg starts, its knee, its foot.
    leg: [[Vec3; 3]; 4],
}
const SPIDER: Bug = Bug {
    legs: 8,
    body: v3(0.0, 0.42, 0.0),
    tail: v3(0.0, 0.45, -0.17),
    leg: [
        [v3(0.1, 0.42, 0.15), v3(0.36, 0.78, 0.5), v3(0.52, 0.0, 0.88)],
        [v3(0.14, 0.42, 0.06), v3(0.52, 0.8, 0.22), v3(0.92, 0.0, 0.34)],
        [v3(0.14, 0.42, -0.04), v3(0.52, 0.8, -0.18), v3(0.9, 0.0, -0.36)],
        [v3(0.1, 0.42, -0.12), v3(0.38, 0.82, -0.5), v3(0.6, 0.0, -0.98)],
    ],
};
const BEETLE: Bug = Bug {
    legs: 6,
    body: v3(0.0, 0.27, 0.16),
    tail: v3(0.0, 0.29, 0.06),
    leg: [
        [v3(0.12, 0.22, 0.28), v3(0.36, 0.34, 0.46), v3(0.44, 0.0, 0.66)],
        [v3(0.15, 0.22, 0.04), v3(0.46, 0.36, 0.0), v3(0.64, 0.0, -0.06)],
        [v3(0.14, 0.22, -0.12), v3(0.44, 0.38, -0.36), v3(0.58, 0.0, -0.68)],
        [Vec3::ZERO; 3],
    ],
};
/// Body lifted and turned, hind part turned, and where the feet are.
#[derive(Clone, Copy)]
struct Crawl {
    lift: Vec3,
    turn: Quat,
    tail: Quat,
    foot: [Vec3; 8],
}
fn crawl(b: &Bug, act: Act, t: f32, speed: f32) -> Crawl {
    let mut p = Crawl { lift: v3(0.0, (t * 2.1).sin() * 0.008, 0.0), turn: Quat::IDENTITY, tail: rx((t * 2.1).sin() * 0.03), foot: std::array::from_fn(|i| side(b.leg[i / 2][2], i % 2)) };
    let h = b.body.y;
    match act {
        Act::Idle | Act::Sit => {}
        Act::Walk | Act::Run => {
            let v = if act == Act::Run { speed } else { 1.3 };
            let stride = if act == Act::Run { 0.3 } else { 0.16 };
            let w = std::f32::consts::PI * v / (2.0 * stride);
            for (i, f) in p.foot.iter_mut().enumerate().take(b.legs) {
                // Neighbours never lift together.
                let (s, c) = (t * w + ((i / 2 + i % 2) % 2) as f32 * std::f32::consts::PI + (i / 2) as f32 * 0.3).sin_cos();
                *f += v3(0.0, c.max(0.0) * 0.13, s * stride);
            }
            p.lift.y += (t * w * 2.0).sin() * 0.012;
        }
        Act::Attack => {
            // Rears up, then comes down with everything as the blow lands at 0.45 s.
            let (up, down) = (ease(t / 0.26), ease((t - 0.3) / 0.14));
            p.turn = rx(-0.55 * up + 0.75 * down);
            p.lift += v3(0.0, 0.1 * up - 0.08 * down, -0.08 * up + 0.3 * down);
            for i in 0..2 {
                p.foot[i] += v3(0.0, 0.75 * up * (1.0 - down), 0.1 * up + 0.2 * down);
            }
        }
        Act::Die => {
            // Over onto its back, and the legs fold.
            let k = ease(t / 0.55);
            p.turn = rz(3.0 * k);
            p.lift = v3(0.0, (0.2 - h) * k + 0.35 * (k * std::f32::consts::PI).sin(), 0.0);
            for (i, f) in p.foot.iter_mut().enumerate() {
                let to = v3(if i % 2 == 0 { -0.1 } else { 0.1 }, 0.2 + h * 0.85, b.leg[i / 2][0].z * 0.8);
                *f = f.lerp(to, k);
            }
        }
        Act::Sleep => {
            p.lift.y = 0.13 - h;
            for f in &mut p.foot {
                *f = (*f * 0.62).with_y(0.0);
            }
        }
    }
    p
}
fn bug_pose(b: &Bug, act: Act, clock: f32, was: (Act, f32), k: f32, speed: f32, out: &mut Vec<Mat4>) {
    let mut p = crawl(b, act, clock, speed);
    if k < 1.0 {
        let o = crawl(b, was.0, was.1 + clock, speed);
        p = Crawl { lift: o.lift.lerp(p.lift, k), turn: o.turn.slerp(p.turn, k), tail: o.tail.slerp(p.tail, k), foot: std::array::from_fn(|i| o.foot[i].lerp(p.foot[i], k)) };
    }
    out.resize(2 + b.legs * 2, Mat4::IDENTITY);
    out[0] = joint(b.body, b.body + p.lift, p.turn);
    out[1] = joint(b.tail, out[0].transform_point3(b.tail), p.turn * p.tail);
    for i in 0..b.legs {
        let [h, n, f] = b.leg[i / 2].map(|v| side(v, i % 2));
        let at = out[0].transform_point3(h);
        let (mid, end) = bend(at, p.foot[i], h.distance(n), n.distance(f), p.turn * side(v3(0.35, 1.0, 0.0), i % 2));
        let q1 = arc(p.turn * (n - h), mid - at) * p.turn;
        let q2 = arc(q1 * (f - n), end - mid) * q1;
        out[2 + i * 2] = joint(h, at, q1);
        out[3 + i * 2] = joint(n, mid, q2);
    }
}
fn legs(c: &mut Clay, b: &Bug, thick: f32, tip: Vec3) {
    for i in 0..b.legs {
        let [h, n, f] = b.leg[i / 2].map(|v| side(v, i % 2));
        let bone = 2 + i as u8 * 2;
        c.cap(h.into(), h.lerp(n, 0.85).into(), thick, thick * 0.75).on(bone).k(0.012);
        c.cap(h.lerp(n, 0.85).into(), n.into(), thick * 0.62, thick * 0.8).on(bone).k(0.012);
        let shin = n.lerp(f, 0.55);
        c.cap(n.into(), shin.into(), thick * 0.72, thick * 0.5).on(bone + 1).k(0.01);
        c.cap(shin.into(), f.into(), thick * 0.45, thick * 0.16).on(bone + 1).k(0.008).col(tip);
    }
}
fn spider(detail: f32) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged::default());
    let (hide, pale) = (v3(0.085, 0.06, 0.045), v3(0.3, 0.2, 0.15));
    let coat = move |p: Vec3, c: Vec3| (c * (0.55 + 0.9 * noise3(p * v3(60.0, 60.0, 25.0)))).lerp(pale, ((noise3(p * 8.0 + 2.0) - 0.62) * 8.0).clamp(0.0, 0.8));
    let mut c = Clay::new(hide);
    c.rough = (0.006, Vec3::splat(50.0));
    c.bend = 0.03;
    c.ball([0.0, 0.42, 0.04], [0.15, 0.1, 0.19]).on(0);
    c.ball([0.0, 0.44, 0.19], [0.09, 0.075, 0.08]).on(0);
    c.cap([0.0, 0.44, -0.14], [0.0, 0.46, -0.24], 0.045, 0.07).on(1);
    c.ball([0.0, 0.5, -0.45], [0.2, 0.185, 0.26]).on(1).k(0.05);
    // Growths that should not be there.
    for (p, r) in [([0.12, 0.62, -0.4], 0.055), ([0.05, 0.67, -0.52], 0.042), ([-0.14, 0.56, -0.58], 0.05)] {
        c.ball(p, [r; 3]).on(1).k(0.02).col(pale);
    }
    for x in [-1.0, 1.0] {
        // Jaws and feelers.
        c.cap([x * 0.035, 0.42, 0.26], [x * 0.042, 0.33, 0.31], 0.033, 0.026).on(0).k(0.01);
        c.cap([x * 0.08, 0.4, 0.22], [x * 0.13, 0.42, 0.38], 0.02, 0.016).on(0).k(0.01);
        c.cap([x * 0.13, 0.42, 0.38], [x * 0.1, 0.28, 0.45], 0.016, 0.012).on(0).k(0.01);
    }
    legs(&mut c, &SPIDER, 0.034, hide * 0.5);
    c.mesh(&mut m, 0.0125, Mat::Fur, &coat);
    for x in [-1.0, 1.0] {
        m.pipe(Mat::Gloss, &curve(&[v3(x * 0.043, 0.33, 0.31), v3(x * 0.04, 0.27, 0.325), v3(x * 0.018, 0.22, 0.3)], 3), 0.011, 6, v3(0.03, 0.008, 0.006));
        for (p, r) in [(v3(x * 0.026, 0.485, 0.262), 0.02), (v3(x * 0.066, 0.48, 0.238), 0.014), (v3(x * 0.03, 0.515, 0.225), 0.012), (v3(x * 0.075, 0.505, 0.19), 0.011)] {
            m.lathe(Mat::Gloss, p, v3(x * 0.4, 0.4, 1.0), &(0..=6).map(|i| i as f32 / 6.0 * 3.1416).map(|a| [r * a.sin(), -r * a.cos()]).collect::<Vec<_>>(), 10, v3(0.05, 0.004, 0.003));
        }
    }
    m.bind(0);
    // Bristles, on the body and all along the legs.
    open.geo.m(Mat::Hair);
    let r = &mut crate::city::Rng::new(8);
    let few = if detail > 1.5 { 4 } else { 1 };
    for i in (0..420).step_by(few) {
        let (y, a) = (1.0 - (i as f32 + 0.5) / 420.0 * 1.7, i as f32 * 2.4);
        let q = (1.0 - y * y).max(0.0).sqrt();
        let d = v3(a.cos() * q, y, a.sin() * q);
        let o = v3(0.0, 0.5, -0.45) + d * v3(0.195, 0.18, 0.255);
        tuft(&mut open, o, (d * 0.8 + v3(r.range(-0.3, 0.3), -0.1, -0.5)).normalize(), 0.07, 0.024, hide * r.range(0.5, 1.6), 1, r);
    }
    let from: Vec<(Vec3, Vec3, [u8; 4])> = m.geo.v.iter().zip(&m.bone).filter(|(v, b)| b[0] > 1 && v.pos[1] > 0.02).map(|(v, b)| (Vec3::from(v.pos), Vec3::new(v.nor[0] as f32, v.nor[1] as f32, v.nor[2] as f32).normalize_or(Vec3::Y), *b)).collect();
    for (p, d, b) in from.iter().step_by((from.len() / (900 / few)).max(1)) {
        tuft(&mut open, *p, (*d + v3(0.0, -0.5, 0.0)).normalize(), 0.05, 0.016, hide * r.range(0.4, 1.3), b[0], r);
    }
    [m, open]
}
/// Járnsmiður, a ground beetle, grown to the size of a dog.
fn beetle(detail: f32) -> [Rigged; 2] {
    let (mut m, open) = (Rigged { detail, ..default() }, Rigged::default());
    let shell = v3(0.03, 0.026, 0.024);
    let mut c = Clay::new(shell);
    c.bend = 0.03;
    c.k = 0.012;
    // Neck shield, head, and wing cases with ridges along them.
    c.ball([0.0, 0.28, 0.2], [0.17, 0.09, 0.13]).on(0);
    c.ball([0.0, 0.26, 0.37], [0.1, 0.07, 0.1]).on(0);
    c.ball([0.0, 0.29, -0.2], [0.23, 0.145, 0.34]).on(1).k(0.006);
    for i in -4..=4 {
        let x = i as f32 * 0.045;
        let y = 0.29 + 0.145 * (1.0 - (x / 0.23f32).powi(2)).sqrt();
        if i == 0 {
            c.cap([0.0, y + 0.004, 0.06], [0.0, y - 0.03, -0.46], 0.007, 0.007).on(1).cut().k(0.006);
        } else {
            c.cap([x, y - 0.012, 0.0], [x * 0.75, y - 0.045, -0.4], 0.009, 0.006).on(1).k(0.012);
        }
    }
    c.ball([0.11, 0.42, -0.28], [0.06, 0.05, 0.07]).on(1).k(0.02).col(v3(0.24, 0.12, 0.08));
    legs(&mut c, &BEETLE, 0.026, shell * 0.8);
    c.mesh(&mut m, 0.0115, Mat::Gloss, &|p, c| c * (0.6 + 0.9 * noise3(p * 14.0)));
    // Pitted, for the shader.
    m.geo.v.iter_mut().for_each(|v| v.uv = [10.0, 0.0]);
    for x in [-1.0, 1.0] {
        m.pipe(Mat::Gloss, &curve(&[v3(x * 0.06, 0.24, 0.43), v3(x * 0.1, 0.23, 0.52), v3(x * 0.07, 0.22, 0.6), v3(x * 0.01, 0.22, 0.62)], 4), 0.014, 7, v3(0.09, 0.03, 0.015));
        m.pipe(Mat::Plastic, &curve(&[v3(x * 0.07, 0.29, 0.43), v3(x * 0.2, 0.38, 0.56), v3(x * 0.34, 0.33, 0.72)], 5), 0.006, 5, shell);
        m.lathe(Mat::Gloss, v3(x * 0.082, 0.29, 0.4), v3(x, 0.5, 0.3), &[[0.024, 0.0], [0.018, 0.014], [0.0, 0.02]], 12, v3(0.12, 0.09, 0.02));
    }
    m.bind(0);
    [m, open]
}

pub fn build(name: &str, detail: f32) -> Option<[Rigged; 2]> {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged { detail, ..default() });
    let (a, b) = (&mut m, &mut open);
    match name {
        "sigrun" => sigrun(a, b),
        "bjarki" => bjarki(a, b),
        "una" => una(a, b),
        "stella" => stella(a, b),
        "gunnar" => gunnar(a, b),
        "ragna" | "otto" | "disa" | "kari" | "hekla" | "isleifur" | "marteinn" | "halldor" | "thordis" | "lulli" => citizen(a, b, name),
        "raider" => raider(a, b, 0),
        "raider_b" => raider(a, b, 1),
        "raider_c" => raider(a, b, 2),
        _ => return beast(name, detail),
    }
    Some([m, open])
}
fn beast(name: &str, detail: f32) -> Option<[Rigged; 2]> {
    Some(match name {
        _ if name.starts_with("settler_") => settler(detail, name[8..].parse().unwrap()),
        _ if name.starts_with("wear_") => outfit(detail, name[5..].parse().unwrap()),
        "draugur" => draugur(detail),
        "ember" => ember(detail),
        "haugbui" => haugbui(detail),
        _ if name.starts_with("bot_") => bot(detail, name),
        "fox" => fox(detail),
        "horse" => crate::beasts::horse(detail),
        "sheep" => crate::beasts::sheep(detail),
        "raven" => crate::ravens::build(detail),
        "knight" => knight(detail),
        "spider" => spider(detail),
        "beetle" => beetle(detail),
        _ => return None,
    })
}
pub const ALL: [&str; 68] = ["horse", "sheep", "raven", "lulli", "thordis", "marteinn", "halldor", "sigrun", "bjarki", "una", "stella", "gunnar", "ragna", "otto", "disa", "kari", "hekla", "isleifur", "settler_0", "settler_1", "settler_2", "settler_3", "settler_4", "settler_5", "settler_6", "settler_7", "settler_8", "settler_9", "settler_10", "settler_11", "settler_12", "settler_13", "settler_14", "settler_15", "settler_16", "settler_17", "settler_18", "settler_19", "wear_0", "wear_1", "wear_2", "wear_3", "wear_4", "wear_5", "wear_6", "wear_7", "raider", "raider_b", "raider_c", "draugur", "ember", "haugbui", "bot_feet", "bot_tracks", "bot_hover", "bot_light", "bot_body", "bot_heavy", "bot_dome", "bot_lens", "bot_lamp", "bot_laser", "bot_nails", "bot_saws", "fox", "knight", "spider", "beetle"];

#[cfg(test)]
mod portrait_tests {
    use super::*;

    #[test]
    fn expressions_use_only_palette_padding() {
        let mut bones = [Mat4::IDENTITY; 2];
        animate_face(&mut bones, Act::Idle, 0.0, 0, false);
        assert_eq!((bones[0].w_axis.w, bones[1].w_axis.w), (0.0, 0.0));
        animate_face(&mut bones, Act::Idle, 1.26, 0, false);
        assert_eq!(bones[0].w_axis.w, 1.0);
        animate_face(&mut bones, Act::Idle, 0.06, 0, true);
        assert!(bones[1].w_axis.w > 0.8);
        animate_face(&mut bones, Act::Sleep, 0.06, 0, true);
        assert_eq!((bones[0].w_axis.w, bones[1].w_axis.w), (1.0, 0.0));
        for mut bone in bones {
            bone.w_axis.w = 1.0;
            assert_eq!(bone, Mat4::IDENTITY);
        }
    }
}
