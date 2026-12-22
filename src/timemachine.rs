//! Ísleifur's time machine on Arnarhóll: hoops that spin round whoever stands inside, once it has all its parts.
use crate::Game;
use crate::buildings::*;
use crate::city::*;
use crate::details::Kit;
use crate::geo::*;
use crate::gfx::Scene;
use crate::kit::At;
use crate::npc::{Act, Kind, Who};
use crate::prelude::*;
use crate::sound::Sound;
use std::f32::consts::TAU;

/// He is inside by then, and it starts to turn.
const START: f32 = 4.5;
/// He is gone.
const FLASH: f32 = START + 7.5;
const END: f32 = FLASH + 7.0;
/// Radius and height of the turntable, and how far the coils stand from the middle.
const TABLE: (f32, f32) = (2.25, 0.2);
const COILS: f32 = 3.5;
const TALL: f32 = 3.3;

#[derive(Default)]
pub struct Rig {
    /// Seconds since he said goodbye.
    pub t: Option<f32>,
    turn: f32,
}
impl Rig {
    /// How hard it is running, 0 to 1.
    fn power(&self) -> f32 {
        match self.t {
            Some(t) if t > FLASH => (-(t - FLASH) * 0.8).exp(),
            Some(t) => ((t - START).max(0.0) / (FLASH - START)).powi(2),
            None => 0.0,
        }
    }
    /// How white everything is.
    pub fn glare(&self) -> f32 {
        self.t.filter(|t| *t > FLASH).map_or(0.0, |t| (1.0 - (t - FLASH) / 1.5).max(0.0))
    }
}

fn coil(i: usize) -> Vec2 {
    Vec2::from_angle(i as f32 * TAU / 3.0 + 0.52) * COILS
}
/// Where he stands: beside the way in.
pub fn stand(city: &City, c: Vec2) -> Vec3 {
    let p = c + Vec2::new(0.9, 5.0);
    up(p, city.ground(p))
}
fn floor(city: &City, c: Vec2) -> f32 {
    (0..8).map(|i| city.ground(c + Vec2::from_angle(i as f32 * TAU / 8.0) * TABLE.0)).fold(city.ground(c), f32::max) + TABLE.1
}

/// Everything about it that does not move.
pub fn build(city: &City, c: Vec2, out: &mut Built) {
    let y = floor(city, c);
    let (grey, copper) = (Vec3::splat(0.4), Vec3::new(0.75, 0.33, 0.14));
    let ring: Vec<Vec2> = (0..24).map(|i| c + Vec2::from_angle(i as f32 * TAU / 24.0) * TABLE.0).collect();
    out.g(Mat::Rust).poly(&ring, |_| y, true, grey);
    for i in 0..24 {
        let (a, b) = (ring[i], ring[(i + 1) % 24]);
        out.g(Mat::Rust).face(up(b, y - 1.5), up(a, y - 1.5), up(a, y), up(b, y), grey * 0.7);
    }
    out.shapes.push(Shape::Tile { p: ring, c: y, g: Vec2::ZERO });
    let mut k = Kit { at: At { city, p: c, yaw: 0.0, level: None }, r: Rng::new(1885), out, id: (1 << 40) + 3000, who: None };
    for i in 0..3 {
        // Coils made of whatever wire there was, on three legs each.
        let p = coil(i);
        let base = city.ground(c + p) - y + TABLE.1;
        for a in 0..3 {
            let d = Vec2::from_angle(a as f32 * TAU / 3.0 + i as f32) * 0.55;
            k.bar(Mat::Rust, [p.x + d.x, -0.1, p.y + d.y], [p.x, 1.1, p.y], 0.035, grey);
        }
        k.bar(Mat::Rust, [p.x, 0.5, p.y], [p.x, TALL - base, p.y], 0.05, grey * 0.6);
        for n in 0..14 {
            let h = 1.05 + n as f32 * 0.11;
            let w = 0.24 - n as f32 * 0.009;
            for q in [0.0, TAU / 8.0] {
                k.solid(Mat::Rust, [p.x, h, p.y], [w, 0.04, w], q + n as f32 * 0.2, copper);
                k.out.shapes.pop();
            }
        }
        let o = k.at.g(p.x, 0.0, p.y);
        k.out.shapes.push(Shape::Box { at: o.xz(), half: Vec2::splat(0.3), rot: Vec2::X, y0: o.y - 0.5, y1: o.y + TALL });
        // Cables, lying where they fell.
        let mut from = p;
        for n in 1..=6 {
            let to = p.lerp(Vec2::new(-4.6, 2.2), n as f32 / 6.0) + Vec2::new(k.r.range(-0.3, 0.3), k.r.range(-0.3, 0.3));
            k.bar(Mat::Paint, [from.x, 0.03, from.y], [to.x, 0.03, to.y], 0.022, Vec3::splat(0.03));
            from = to;
        }
    }
    k.prop("generator", -5.0, 2.2, 1.2, PropKind::Scenery, Vec2::new(0.4, 0.27), 0.6);
    k.prop("jerrycan", -5.4, 1.2, 0.4, PropKind::Scenery, Vec2::ZERO, 0.0);
    k.prop("utility_box", -4.4, 3.2, 1.9, PropKind::Scenery, Vec2::new(0.26, 0.2), 1.1);
    k.prop("workbench", 4.6, 4.4, -2.3, PropKind::Bench, Vec2::new(0.66, 0.38), 0.96);
    k.prop("tool_chest", 5.6, 3.2, -1.9, PropKind::Container, Vec2::new(0.36, 0.18), 0.4);
    k.prop("desk", 2.9, 5.7, 3.14, PropKind::Scenery, Vec2::new(1.0, 0.48), 0.79);
    k.lift("laptop", 2.7, 0.8, 5.7, 3.3, PropKind::Scenery, Vec2::ZERO, 0.0, 1.0);
    k.lift("alarm_clock", 3.4, 0.8, 5.6, 2.8, PropKind::Scenery, Vec2::ZERO, 0.0, 1.0);
    k.lift("lantern", 2.1, 0.8, 5.8, 0.0, PropKind::Scenery, Vec2::ZERO, 0.0, 1.0);
    let lamp = k.at.g(2.1, 1.2, 5.6);
    k.out.lights.push((lamp, srgb(1.0, 0.7, 0.4), 60_000.0));
}

/// He walks in, it turns, and then he is not there.
pub fn step(g: &mut Game) {
    let Game { rig, mode, npcs, pop, solids, city, sites, fx, snd, sky, log, pl, dt, .. } = g;
    let Some(was) = rig.t.filter(|_| mode.live()) else { return };
    let (t, c) = (was + *dt, sites.machine);
    let y = floor(city, c);
    let near = (1.0 - pl.pos.xz().distance(c) / 150.0).clamp(0.1, 1.0);
    if was == 0.0 {
        pop.dead.extend(pop.spawns.iter().filter(|s| s.kind == Kind::Survivor(Who::Isleifur)).map(|s| s.id));
    }
    if let Some(n) = npcs.iter_mut().find(|n| n.kind == Kind::Survivor(Who::Isleifur)) {
        let to = c - n.pos.xz();
        if to.length() > 0.1 && t < START {
            let p = n.pos.xz() + to.normalize() * (1.3 * *dt).min(to.length());
            n.pos = up(p, solids.floor(city, p, n.pos.y + 0.5));
            n.yaw = to.x.atan2(to.y);
            n.act(Act::Walk);
        } else {
            n.act(Act::Idle);
        }
    }
    let at = |t0: f32| was < t0 && t >= t0;
    if at(START) {
        snd.play(Sound::Warp, near * 0.8);
    }
    if at(FLASH) {
        npcs.retain(|n| n.kind != Kind::Survivor(Who::Isleifur));
        snd.play(Sound::Thunder, near);
        snd.play(Sound::Boom, near * 0.7);
        sky.air.flash = 1.0;
        log.say("VERKEFNI LOKIÐ: Morguninn áður");
    }
    rig.t = Some(t);
    let power = rig.power();
    rig.turn += power * 17.0 * *dt;
    let mid = up(c, y + 1.2);
    fx.glow(mid, Vec3::new(0.35, 0.6, 1.0) * 1800.0 * power);
    if t < FLASH {
        fx.orb(mid, power);
        for i in 0..3 {
            if fx.chance(power * *dt * 45.0) {
                let p = c + coil(i);
                let a = i as f32 * 2.1 + rig.turn;
                fx.bolt(up(p, city.ground(p) + TALL), mid + Vec3::new(a.cos() * 1.9, (a * 1.7).sin(), a.sin() * 1.9));
            }
        }
    } else if fx.chance(*dt * 12.0 * power) {
        fx.smoke(mid - Vec3::Y * 1.1);
    }
    if t > END {
        rig.t = None;
    }
}

/// The parts that turn.
pub fn show(g: &Game, s: &mut Scene, model: &mut dyn FnMut(&'static str, bool) -> usize) {
    let c = g.sites.machine;
    let o = up(c, floor(&g.city, c));
    if o.distance(s.eye) > 260.0 {
        return;
    }
    let (power, turn) = (g.rig.power(), g.rig.turn);
    let far = o.distance(s.eye) > 25.0;
    let mut add = |name, y: f32, k: f32, a: f32, tint: Vec3| {
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(k), Quat::from_rotation_y(a), o + Vec3::Y * y);
        s.add(model(name, far), o + Vec3::Y * 1.5, 3.5, &[m], tint);
    };
    add("time_arch", 0.0, 1.0, turn, Vec3::ONE);
    add("time_arch", 0.0, 0.84, 1.2 - turn * 1.3, Vec3::ONE);
    let up = (power * 6.0).min(1.0);
    for i in 0..3 {
        let rest = 0.05 + i as f32 * 0.1;
        let high = 1.15 + (turn * 0.45 + i as f32 * TAU / 3.0).sin() * 1.0;
        add("time_hoop", rest + (high - rest) * up, 1.0, turn * 0.6, Vec3::new(1.0 + power * 12.0, 1.0 + power * 22.0, 1.0 + power * 60.0));
    }
}
