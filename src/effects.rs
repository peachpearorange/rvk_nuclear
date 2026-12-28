//! Muzzle flashes, smoke, sparks and grenades, the marks they leave, and small things that get knocked about.
use crate::Game;
use crate::body::Limb;
use crate::buildings::{PropKind, up};
use crate::city::Rng;
use crate::gfx::{Light, Scene, Sprite};
use crate::npc::Kind;
use crate::perks::Perk;
use crate::prelude::*;
use crate::sound::Sound;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const SMOKE: f32 = 0.0;
const STREAK: f32 = 1.0;
const FLASH: f32 = 2.0;
const HOLE: f32 = 3.0;
const DROP: f32 = 4.0;
const SOOT: f32 = 6.0;
const BLOOD: f32 = 7.0;
const PRINT: f32 = 8.0;

/// A mark that stays: a bullet hole, soot or blood.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Stain {
    s: Sprite,
    /// Pools spread until they are this large.
    full: f32,
}
const STAINS: usize = 500;
const PRINTS: usize = 300;

struct Bit {
    s: Sprite,
    vel: Vec3,
    fall: f32,
    /// Metres a second.
    grow: f32,
    age: f32,
    life: f32,
}
struct Grenade {
    pos: Vec3,
    vel: Vec3,
    fuse: f32,
}
pub struct Effects {
    bits: Vec<Bit>,
    pub stains: VecDeque<Stain>,
    /// Feet in the snow.
    prints: VecDeque<Sprite>,
    /// Blood on its way to whatever is behind: from where, and which way.
    spilt: Vec<(Vec3, Vec3)>,
    /// What still burns after a blast, and for how long.
    fires: Vec<(Vec3, f32)>,
    /// Small things knocked about: which, how fast, and how long since.
    loose: Vec<(u64, Vec3, f32)>,
    /// Seconds since a shot or a blast, and where: birds mind.
    pub bang: (f32, Vec3),
    /// Place, colour, seconds left, seconds in all.
    lights: Vec<(Vec3, Vec3, f32, f32)>,
    grenades: Vec<Grenade>,
    rng: Rng,
}
impl Effects {
    pub fn new() -> Effects {
        Effects { bits: vec![], stains: default(), prints: default(), spilt: vec![], fires: vec![], loose: vec![], bang: (99.0, Vec3::ZERO), lights: vec![], grenades: vec![], rng: Rng::new(77) }
    }
    fn any(&mut self) -> Vec3 {
        Vec3::new(self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0), self.rng.range(-1.0, 1.0))
    }
    #[allow(clippy::too_many_arguments)]
    fn bit(&mut self, kind: f32, pos: Vec3, size: f32, color: [f32; 4], vel: Vec3, fall: f32, grow: f32, life: f32) {
        // For everything but streaks the axis only makes each one ragged in its own way.
        let axis = self.any();
        self.bits.push(Bit { s: Sprite { pos, size, axis, kind, color: color.into() }, vel, fall, grow, age: 0.0, life });
    }
    fn line(&mut self, a: Vec3, b: Vec3, size: f32, color: [f32; 4], life: f32) {
        self.bits.push(Bit { s: Sprite { pos: (a + b) / 2.0, size, axis: (b - a) / 2.0, kind: STREAK, color: color.into() }, vel: Vec3::ZERO, fall: 0.0, grow: 0.0, age: 0.0, life });
    }
    fn sparks(&mut self, at: Vec3, n: Vec3, count: usize, speed: f32) {
        for _ in 0..count {
            let v = (n + self.any() * 0.9) * self.rng.range(0.4, 1.0) * speed;
            let life = self.rng.range(0.1, 0.35);
            self.bits.push(Bit { s: Sprite { pos: at, size: 0.006, axis: v * 0.02, kind: STREAK, color: Vec4::new(1.0, 0.72, 0.3, 1.0) }, vel: v, fall: 9.0, grow: 0.0, age: 0.0, life });
        }
    }
    /// A gun goes off at `at`, pointing along `d`, and the bullet flies to `to`.
    pub fn shot(&mut self, at: Vec3, d: Vec3, to: Vec3, big: f32) {
        self.bang = (0.0, at);
        self.bit(FLASH, at, 0.15 * big, [1.0, 0.55, 0.18, 1.0], d, 0.0, 1.0, 0.055);
        self.bit(FLASH, at + d * 0.09 * big, 0.08 * big, [1.0, 0.5, 0.15, 1.0], d * 2.0, 0.0, 1.0, 0.045);
        for i in 0..4 {
            let v = d * self.rng.range(0.4, 1.8) + self.any() * 0.15 + Vec3::Y * 0.25;
            let life = self.rng.range(0.35, 0.8);
            self.bit(SMOKE, at + d * 0.05 * i as f32, 0.03, [0.5, 0.49, 0.46, 0.2], v, 0.0, 0.22 * big, life);
        }
        self.lights.push((at + d * 0.3, srgb(1.0, 0.75, 0.4) * 9.0 * big, 0.06, 0.06));
        if at.distance(to) > 3.0 {
            self.line(at + d * 1.5, to, 0.01, [1.0, 0.85, 0.6, 0.3], 0.07);
        }
    }
    pub fn laser(&mut self, a: Vec3, b: Vec3) {
        self.line(a, b, 0.05, [1.0, 0.1, 0.05, 0.6], 0.12);
        self.line(a, b, 0.012, [1.0, 0.75, 0.6, 1.0], 0.1);
        self.lights.push((a, srgb(1.0, 0.1, 0.05) * 6.0, 0.08, 0.08));
    }
    /// Metal on something hard. Bullets leave a hole and dust.
    pub fn strike(&mut self, at: Vec3, n: Vec3, bullet: bool) {
        self.sparks(at + n * 0.02, n, if bullet { 5 } else { 3 }, 3.0);
        for _ in 0..if bullet { 4 } else { 1 } {
            let v = n * self.rng.range(0.3, 1.4) + self.any() * 0.3;
            self.bit(SMOKE, at + n * 0.05, 0.04, [0.42, 0.39, 0.34, 0.45], v, 0.4, 0.5, 0.6);
        }
        if bullet {
            for _ in 0..5 {
                let v = (n + self.any() * 0.7) * self.rng.range(0.8, 2.6);
                let size = self.rng.range(0.004, 0.012);
                self.bit(DROP, at + n * 0.02, size, [0.3, 0.28, 0.25, 1.0], v, 9.8, 0.0, 0.5);
            }
            self.stain(HOLE, at + n * 0.006, n, 0.075, 0.075, Vec4::ONE);
        }
    }
    fn stain(&mut self, kind: f32, pos: Vec3, axis: Vec3, size: f32, full: f32, color: Vec4) {
        self.stains.push_back(Stain { s: Sprite { pos, size, axis, kind, color }, full });
        if self.stains.len() > STAINS {
            self.stains.pop_front();
        }
    }
    fn blood(&mut self, at: Vec3, n: Vec3, size: f32, full: f32) {
        self.stain(BLOOD, at + n * 0.008, n, size, full, Vec4::new(0.075, 0.004, 0.003, 0.9));
    }
    /// It bleeds where it fell.
    pub fn pool(&mut self, at: Vec3, n: Vec3) {
        let full = self.rng.range(0.45, 0.8);
        self.blood(at, n, 0.05, full);
    }
    /// A foot in the snow, on ground that faces `n`.
    pub fn print(&mut self, pos: Vec3, n: Vec3, way: Vec2, size: f32) {
        self.prints.push_back(Sprite { pos, size, axis: n, kind: PRINT, color: Vec4::new(way.x, way.y, 0.0, 0.42) });
        if self.prints.len() > PRINTS {
            self.prints.pop_front();
        }
    }
    /// Warm breath in cold air.
    pub fn breath(&mut self, at: Vec3, d: Vec3) {
        self.bit(SMOKE, at, 0.03, [0.55, 0.57, 0.6, 0.16], d * 0.5 + Vec3::Y * 0.08, -0.05, 0.16, 1.1);
    }
    /// Knock a small thing about.
    pub fn knock(&mut self, id: u64, vel: Vec3) {
        // What belongs to a landmark stays where it was put.
        if id >> 40 != 1 && self.loose.iter().all(|l| l.0 != id) {
            self.loose.push((id, vel, 0.0));
        }
    }
    /// Something living, or a robot, is hit by a thing moving along `d`.
    pub fn wound(&mut self, kind: Kind, at: Vec3, d: Vec3) {
        if kind.bot().is_some() {
            self.sparks(at, -d, 14, 4.0);
            return;
        }
        self.spilt.push((at, d));
        for _ in 0..14 {
            let v = -d * self.rng.range(-1.2, 1.4) + self.any() * 1.1 + Vec3::Y * 0.8;
            let (size, life) = (self.rng.range(0.006, 0.02), self.rng.range(0.3, 0.6));
            self.bit(DROP, at - d * 0.1, size, [0.2, 0.006, 0.004, 0.95], v, 9.8, 0.0, life);
        }
        for _ in 0..3 {
            let v = -d * 0.4 + self.any() * 0.4;
            self.bit(SMOKE, at - d * 0.12, 0.05, [0.22, 0.012, 0.008, 0.6], v, 1.0, 0.45, 0.35);
        }
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.rng.chance(p)
    }
    /// Lightning between two points.
    pub fn bolt(&mut self, a: Vec3, b: Vec3) {
        const N: usize = 7;
        let mut last = a;
        for i in 1..=N {
            let p = a.lerp(b, i as f32 / N as f32) + if i < N { self.any() * a.distance(b) * 0.09 } else { Vec3::ZERO };
            self.line(last, p, 0.03, [0.3, 0.5, 1.0, 0.5], 0.09);
            self.line(last, p, 0.008, [0.85, 0.95, 1.0, 1.0], 0.09);
            last = p;
        }
        self.sparks(b, (a - b).normalize_or(Vec3::Y), 4, 3.0);
    }
    /// Light for this frame only.
    pub fn glow(&mut self, at: Vec3, color: Vec3) {
        self.lights.push((at, color, 1e-3, 1e-3));
    }
    /// A ball of light, for this frame.
    pub fn orb(&mut self, at: Vec3, k: f32) {
        for s in [2.6, 1.3] {
            self.bit(FLASH, at, s * (0.3 + k), [0.45, 0.7, 1.0, k * 0.8], Vec3::ZERO, 0.0, 0.0, 0.06);
        }
    }
    pub fn smoke(&mut self, at: Vec3) {
        let (v, life) = (self.any() * 0.3 + Vec3::Y * 0.7, self.rng.range(1.0, 2.5));
        self.bit(SMOKE, at, 0.12, [0.3, 0.3, 0.32, 0.4], v, -0.2, 0.35, life);
    }
    fn blast(&mut self, at: Vec3) {
        self.bang = (0.0, at);
        for i in 0..5 {
            let (p, size) = (at + self.any() * 0.5 + Vec3::Y * 0.4, self.rng.range(1.0, 1.9));
            self.bit(FLASH, p, size, [1.0, 0.5, 0.14, 1.0], Vec3::Y, 0.0, 6.0, 0.2 + i as f32 * 0.05);
        }
        for _ in 0..22 {
            let v = self.any() * Vec3::new(3.0, 1.6, 3.0) + Vec3::Y * 1.6;
            let (life, dark) = (self.rng.range(0.9, 2.6), self.rng.range(0.01, 0.07));
            let p = at + self.any() * 0.4 + Vec3::Y * 0.3;
            self.bit(SMOKE, p, 0.45, [dark, dark * 0.95, dark * 0.85, 0.75], v, -0.3, 0.75, life);
        }
        for _ in 0..26 {
            let v = self.any() * 6.0 + Vec3::Y * 4.0;
            let size = self.rng.range(0.015, 0.05);
            self.bit(DROP, at + Vec3::Y * 0.1, size, [0.12, 0.1, 0.08, 1.0], v, 9.8, 0.0, 1.1);
        }
        self.sparks(at + Vec3::Y * 0.2, Vec3::Y * 0.4, 40, 11.0);
        self.lights.push((at + Vec3::Y * 0.8, srgb(1.0, 0.6, 0.25) * 110.0, 0.3, 0.3));
    }
    pub fn throw(&mut self, pos: Vec3, vel: Vec3) {
        self.grenades.push(Grenade { pos, vel, fuse: 2.6 });
    }
}

/// Health at which `Perk::Anomaly` goes off.
pub const ANOMALY: f32 = 20.0;
pub const BLAST: f32 = 7.5;
pub const BLAST_DAMAGE: f32 = 150.0;

/// Move everything along. Stands still in menus, like the rest of the world.
pub fn step(g: &mut Game) {
    let dt = g.dt;
    let Game { fx, city, solids, npcs, pl, snd, log, mode, chunks, sky, .. } = g;
    if !mode.live() {
        return;
    }
    for b in &mut fx.bits {
        b.age += dt;
        b.vel.y -= b.fall * dt;
        b.s.pos += b.vel * dt;
        b.s.size += b.grow * dt;
        if b.s.kind == STREAK && b.fall > 0.0 {
            b.s.axis = b.vel * 0.02;
        } else if b.s.kind == SMOKE {
            b.vel *= (-2.5 * dt).exp();
        }
    }
    fx.bits.retain(|b| b.age < b.life);
    fx.bang.0 += dt;
    for (at, d) in std::mem::take(&mut fx.spilt) {
        // Some on the wall behind, some on the floor.
        for d in [d + fx.any() * 0.3 - Vec3::Y * 0.15, fx.any() * 0.35 - Vec3::Y] {
            let d = d.normalize_or(Vec3::NEG_Y);
            if let Some(t) = solids.ray(city, at, d, 2.6) && let Some(n) = solids.normal(city, at, d, t) {
                let size = fx.rng.range(0.1, 0.28);
                fx.blood(at + d * t, n, size, size);
            }
        }
    }
    // Pools spread, rain washes blood off whatever it reaches, and snow fills footprints or melts under them.
    let air = &sky.air;
    fx.stains.retain_mut(|m| {
        m.s.size += (m.full - m.s.size) * (dt * 0.35).min(1.0);
        if air.rain > 0.0 && m.s.kind == BLOOD && solids.ceiling(m.s.pos.xz(), m.s.pos.y + 0.3) > m.s.pos.y + 30.0 {
            m.s.color.w -= air.rain * dt / 100.0;
        }
        m.s.color.w > 0.05
    });
    fx.prints.retain_mut(|p| {
        p.color.w -= dt * (air.snow / 160.0 + (1.0 - air.white) / 20.0);
        p.color.w > 0.03
    });
    burn(fx, npcs, pl, dt);
    // Boots kick what lies in the way.
    if pl.speed > 3.0 {
        for p in chunks.props.iter().filter(|p| matches!(p.kind, PropKind::Item(_)) && (p.pos.y - pl.pos.y).abs() < 0.3 && p.pos.xz().distance(pl.pos.xz()) < 0.32) {
            fx.knock(p.id, up(pl.vel * 0.45, 0.9));
        }
    }
    tumble(fx, chunks, city, solids, snd, dt);
    fx.lights.retain_mut(|l| {
        l.2 -= dt;
        l.2 > 0.0
    });
    let mut done = vec![];
    for n in &mut fx.grenades {
        n.fuse -= dt;
        n.vel.y -= 9.8 * dt;
        let (d, len) = (n.vel.normalize_or(Vec3::NEG_Y), n.vel.length() * dt);
        const R: f32 = 0.05;
        if let Some(t) = solids.ray(city, n.pos, d, len + R) {
            let up = solids.normal(city, n.pos, d, t).unwrap_or(-d);
            if n.vel.length() > 2.0 {
                snd.from(Sound::Clang, 0.3, 1.0, 30.0, n.pos);
            }
            n.pos += d * (t - R).max(0.0);
            n.vel = (n.vel - up * n.vel.dot(up) * 1.4) * 0.55;
        } else {
            n.pos += n.vel * dt;
        }
        if n.fuse < 0.0 {
            let (most, reach) = pl.blast();
            done.push((n.pos + Vec3::Y * 0.1, most, reach, pl.perk(Perk::Explosives) > 2));
        }
    }
    fx.grenades.retain(|n| n.fuse >= 0.0);
    // Once each time you sink that low.
    if pl.hp <= ANOMALY && pl.hp > 0.0 && !pl.burst && pl.perk(Perk::Anomaly) > 0 {
        done.push((pl.pos + Vec3::Y, 400.0, 15.0, true));
    }
    pl.burst = pl.hp <= ANOMALY;
    for (at, most, reach, safe) in done {
        fx.blast(at);
        snd.from(Sound::Boom, 1.1, 1.0, 400.0, at);
        // Soot on the ground, and what burns goes on burning.
        if let Some(t) = solids.ray(city, at, Vec3::NEG_Y, 2.0) {
            let p = at - Vec3::Y * t;
            let n = solids.normal(city, at, Vec3::NEG_Y, t).unwrap_or(Vec3::Y);
            fx.stain(SOOT, p + n * 0.01, n, 2.2, 2.2, Vec4::new(0.0, 0.0, 0.0, 0.88));
            for _ in 0..6 {
                let q = at.xz() + fx.any().xz() * 1.6;
                let y = solids.floor(city, q, at.y + 0.6);
                if (y - p.y).abs() < 0.8 && city.water(q).is_none_or(|w| y > w) {
                    let life = fx.rng.range(5.0, 14.0);
                    fx.fires.push((up(q, y), life));
                }
            }
        }
        for p in chunks.props.iter().filter(|p| matches!(p.kind, PropKind::Item(_)) && p.pos.distance(at) < reach) {
            let d = p.pos + Vec3::Y * 0.3 - at;
            fx.knock(p.id, d.normalize_or(Vec3::Y) * 9.0 * (1.0 - d.length() / reach).max(0.1) + Vec3::Y * 2.0);
        }
        // Walls stop it; half as strong at half the distance.
        let hurt = |p: Vec3| if p.distance(at) < reach && solids.sees(city, at + Vec3::Y * 0.2, p) { most * (1.0 - p.distance(at) / reach) } else { 0.0 };
        if !safe {
            let d = hurt(pl.pos + Vec3::Y);
            Limb::ALL.into_iter().for_each(|l| pl.wound(l, d, log));
            pl.hurt(d);
        }
        for n in npcs.iter_mut().filter(|n| n.hp > 0.0) {
            let d = hurt(n.pos + Vec3::Y);
            if d > 0.0 {
                n.hurt(d * pl.against(n.kind));
                Limb::ALL.into_iter().for_each(|l| _ = n.maim(l, d * pl.breaks()));
                fx.wound(n.kind, n.pos + Vec3::Y, (n.pos - at).normalize_or(Vec3::Y));
                if n.hp <= 0.0 {
                    n.fling = (n.pos + Vec3::Y * 0.5 - at).normalize_or(Vec3::Y) * (2.0 + 6.0 * d / most) + Vec3::Y * 2.5;
                    pl.fell(n.kind, log);
                }
            }
            if n.pos.distance(at) < 60.0 && !matches!(n.kind, crate::npc::Kind::Survivor(_)) {
                n.alert = n.alert.max(8.0);
            }
        }
    }
}

/// Small fires where something blew up. Standing in one hurts.
fn burn(fx: &mut Effects, npcs: &mut [crate::npc::Npc], pl: &mut crate::player::Player, dt: f32) {
    for (i, (p, left)) in std::mem::take(&mut fx.fires).into_iter().enumerate() {
        let k = (left / 3.0).min(1.0);
        if fx.chance(dt * 26.0) {
            let (off, size) = (fx.any() * Vec3::new(0.16, 0.0, 0.16), fx.rng.range(0.12, 0.3) * k);
            fx.bit(FLASH, p + off + Vec3::Y * size * 0.7, size, [1.0, 0.42, 0.09, 0.85], Vec3::Y * 0.8, 0.0, -0.1, 0.4);
        }
        if fx.chance(dt * 3.0) {
            fx.smoke(p + Vec3::Y * 0.4);
        }
        if i % 2 == 0 {
            let flicker = fx.rng.range(0.75, 1.0) * k;
            fx.glow(p + Vec3::Y * 0.4, srgb(1.0, 0.6, 0.25) * 5.0 * flicker);
        }
        let on = |q: Vec3| q.xz().distance(p.xz()) < 0.45 && (q.y - p.y).abs() < 0.6;
        if on(pl.pos) {
            pl.hurt(8.0 * dt);
        }
        for n in npcs.iter_mut().filter(|n| n.hp > 0.0 && n.kind.mortal() && n.kind.bot().is_none() && on(n.pos)) {
            // Never the last of it: nobody gets the honour.
            n.hp = (n.hp - 8.0 * dt).max(n.hp.min(1.0));
        }
        if left > dt {
            fx.fires.push((p, left - dt));
        }
    }
}

/// Things that were knocked about fly, bounce and come to rest.
fn tumble(fx: &mut Effects, chunks: &mut crate::world::Chunks, city: &crate::city::City, solids: &crate::geo::Solids, snd: &mut crate::sound::Sounds, dt: f32) {
    const R: f32 = 0.05;
    fx.loose.retain_mut(|(id, vel, age)| {
        *age += dt;
        let Some(mut pos) = chunks.every(*id).next().map(|p| p.pos + Vec3::Y * R) else { return false };
        vel.y -= 9.8 * dt;
        let (d, len) = (vel.normalize_or(Vec3::NEG_Y), vel.length() * dt);
        let mut rest = *age > 5.0;
        if let Some(t) = solids.ray(city, pos, d, len + R) {
            let n = solids.normal(city, pos, d, t).unwrap_or(-d);
            pos += d * (t - R).max(0.0);
            if vel.length() > 1.5 {
                snd.from(Sound::Clang, 0.12, 1.5, 18.0, pos);
            }
            *vel = (*vel - n * vel.dot(n) * 1.35) * 0.6;
            rest |= n.y > 0.6 && vel.length() < 0.7;
        } else {
            pos += *vel * dt;
        }
        if rest {
            pos.y = solids.floor(city, pos.xz(), pos.y + 0.1) + R;
        }
        let turn = vel.length() * dt * 2.5;
        chunks.every(*id).for_each(|p| (p.pos, p.yaw) = (pos - Vec3::Y * R, p.yaw + turn));
        !rest
    });
}

pub fn show(g: &Game, s: &mut Scene, grenade: usize) {
    let fx = &g.fx;
    for (at, color, left, all) in &fx.lights {
        s.lights.push(Light { at: *at, color: *color * (left / all), range: 5.0 + color.x.sqrt() * 1.6, torch: false });
    }
    for n in &fx.grenades {
        let q = Quat::from_euler(EulerRot::XYZ, n.pos.x * 5.0, n.pos.z * 3.0, n.pos.y * 9.0);
        s.add(grenade, n.pos, 0.1, &[Mat4::from_rotation_translation(q, n.pos)], Vec3::ONE);
    }
    s.sprites.extend(fx.stains.iter().map(|m| m.s));
    s.sprites.extend(&fx.prints);
    let mut bits: Vec<Sprite> = fx.bits.iter().map(|b| Sprite { color: b.s.color * Vec4::new(1.0, 1.0, 1.0, 1.0 - (b.age / b.life).powi(2)), ..b.s }).collect();
    // Far ones first, so near smoke covers them; fire shines through all of it.
    bits.sort_by(|a, b| (a.kind == FLASH).cmp(&(b.kind == FLASH)).then(b.pos.distance_squared(s.eye).total_cmp(&a.pos.distance_squared(s.eye))));
    s.sprites.extend(bits);
}
