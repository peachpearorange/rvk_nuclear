//! Ravens. They come to the dead when nobody is near, and leave when somebody is.
use crate::Game;
use crate::gfx::{Rigged, Scene};
use crate::geo::Mat;
use crate::player::{Mode, fastrand};
use crate::prelude::*;
use crate::sculpt::Clay;
use crate::sound::Sound;

pub struct Raven {
    at: Vec3,
    /// Where it lands: beside this body.
    meal: u64,
    to: Vec3,
    yaw: f32,
    clock: f32,
    /// Has had enough of whoever came.
    off: bool,
    down: bool,
}
#[derive(Default)]
pub struct Flock {
    birds: Vec<Raven>,
    wait: f32,
}
impl Flock {
    /// One that stays put, for a picture.
    pub fn pose(&mut self, at: Vec3, yaw: f32, clock: f32, down: bool) {
        self.birds.push(Raven { at, meal: 0, to: at, yaw, clock, off: false, down });
    }
    pub fn count(&self) -> usize {
        self.birds.len()
    }
}
const MOST: usize = 5;
/// How near you can get.
const SHY: f32 = 9.0;

pub fn step(g: &mut Game) {
    let dt = g.dt;
    let Game { flock, npcs, pl, city, solids, snd, fx, sky, mode, t, .. } = g;
    if !mode.live() || *mode == Mode::Intro {
        return;
    }
    let dice = |k: f32| fastrand(*t + k);
    let calm = !crate::routine::foul(sky) && (6.5..18.5).contains(&sky.hour);
    flock.wait -= dt;
    if flock.wait < 0.0 {
        flock.wait = 3.0 + 5.0 * dice(0.1);
        // Dead for a while, out in the open, and nobody about.
        let find = npcs.iter().filter(|n| n.hp <= 0.0 && n.clock > 25.0 && n.kind.bot().is_none()).find(|n| {
            let far = n.pos.distance(pl.pos);
            (SHY + 7.0..70.0).contains(&far) && flock.birds.iter().filter(|b| b.meal == n.id).count() < 3 && solids.ceiling(n.pos.xz(), n.pos.y + 0.5) > n.pos.y + 30.0 && !npcs.iter().any(|o| o.hp > 0.0 && o.pos.distance(n.pos) < 5.0)
        });
        if calm && flock.birds.len() < MOST && fx.bang.0 > 20.0 && let Some(n) = find {
            let side = Vec2::from_angle(dice(0.3) * 6.28);
            let p = n.pos.xz() + side * (0.5 + 0.5 * dice(0.5));
            let to = Vec3::new(p.x, solids.floor(city, p, n.pos.y + 0.5), p.y);
            flock.birds.push(Raven { at: to + Vec3::new(side.x * 45.0, 24.0, side.y * 45.0), meal: n.id, to, yaw: 0.0, clock: dice(0.7) * 9.0, off: false, down: false });
        }
    }
    for b in &mut flock.birds {
        b.clock += dt;
        let scared = !calm || b.at.distance(pl.pos) < SHY || fx.bang.0 < 0.5 && fx.bang.1.distance(b.at) < 80.0 || b.down && npcs.iter().any(|n| n.hp > 0.0 && n.pos.distance(b.at) < 4.0);
        if scared && !b.off {
            b.off = true;
            b.down = false;
            let away = (b.at.xz() - pl.pos.xz()).normalize_or(Vec2::X);
            b.to = b.at + Vec3::new(away.x * 80.0, 45.0, away.y * 80.0);
            snd.from(Sound::Caw, 0.5, 0.9 + 0.2 * dice(b.clock), 90.0, b.at);
        }
        if b.down {
            continue;
        }
        let to = b.to - b.at;
        let far = to.length();
        let speed = if b.off { 9.0 } else { (far * 0.8).clamp(1.5, 9.0) };
        b.at += to.normalize_or_zero() * (speed * dt).min(far);
        b.yaw = to.x.atan2(to.z);
        if far < 0.1 {
            b.down = true;
            b.clock = 0.0;
        }
    }
    // One of them has something to say now and then.
    if !flock.birds.is_empty() && fx.chance(dt * 0.07) {
        snd.from(Sound::Caw, 0.4, 0.9 + 0.2 * dice(0.9), 90.0, flock.birds[0].at);
    }
    flock.birds.retain(|b| !(b.off && b.at.distance(b.to) < 1.0) && b.at.distance(pl.pos) < 130.0);
}

pub fn show(g: &Game, s: &mut Scene, model: &mut dyn FnMut(&'static str, bool) -> usize) {
    for b in &g.flock.birds {
        let flat = Quat::from_rotation_y(b.yaw);
        // On the ground it bends down to peck, looks up, and pecks again.
        let peck = if b.down { ((b.clock * 0.7).sin() * 2.0 - 0.6).clamp(0.0, 1.0) * (0.6 + 0.4 * (b.clock * 9.0).sin()) } else { 0.0 };
        let turn = flat * Quat::from_rotation_x(if b.down { -0.35 + peck } else { 0.0 });
        let body = Mat4::from_rotation_translation(turn, b.at + Vec3::Y * if b.down { 0.17 } else { 0.0 });
        let beat = (b.clock * 17.0).sin() * 0.75 + 0.15;
        let wing = |k: f32| {
            let hinge = Vec3::new(k * 0.05, 0.03, 0.02);
            // Folded back along the body when it stands.
            let q = if b.down { Mat4::from_rotation_z(-k * 1.05) * Mat4::from_rotation_y(k * 1.5) * Mat4::from_scale(Vec3::new(0.62, 1.0, 0.75)) } else { Mat4::from_rotation_z(k * beat) };
            body * Mat4::from_translation(hinge) * q * Mat4::from_translation(-hinge)
        };
        s.add(model("raven", b.at.distance(s.eye) > 14.0), b.at, 0.7, &[body, wing(1.0), wing(-1.0)], Vec3::ONE);
    }
}

/// Head towards +z, wings spread. Bones: body, left wing, right wing.
pub fn build(detail: f32) -> [Rigged; 2] {
    let (mut m, mut open) = (Rigged { detail, ..default() }, Rigged::default());
    let (black, beak) = (Vec3::new(0.004, 0.004, 0.006), Vec3::new(0.012, 0.011, 0.01));
    let mut c = Clay::new(black);
    c.k = 0.03;
    c.cap([0.0, 0.0, -0.12], [0.0, 0.01, 0.1], 0.045, 0.07);
    c.cap([0.0, 0.03, 0.12], [0.0, 0.07, 0.2], 0.05, 0.042);
    c.cap([0.0, 0.065, 0.235], [0.0, 0.045, 0.32], 0.026, 0.012).k(0.012).col(beak);
    for x in [-0.035, 0.035] {
        c.cap([x, -0.05, 0.0], [x, -0.165, 0.02], 0.009, 0.006).k(0.008).col(beak);
    }
    c.mesh(&mut m, 0.012, Mat::Leather, &|_, c| c);
    m.bind(0);
    // Tail and wings are flat, with fingers at the ends.
    let g = &mut open.geo;
    g.m(Mat::Paint);
    let flat = |g: &mut crate::geo::Geo, q: [[f32; 3]; 4]| g.quad(q.map(Vec3::from), [Vec2::ZERO; 4], black);
    flat(g, [[-0.03, 0.01, -0.1], [0.03, 0.01, -0.1], [0.065, 0.0, -0.3], [-0.065, 0.0, -0.3]]);
    open.bind(0);
    for (bone, k) in [(1, 1.0), (2, -1.0)] {
        flat(&mut open.geo, [[k * 0.04, 0.03, 0.09], [k * 0.3, 0.05, 0.1], [k * 0.28, 0.045, -0.09], [k * 0.04, 0.025, -0.1]]);
        for i in 0..5 {
            let z = 0.09 - i as f32 * 0.036;
            let long = 0.54 - (i as f32 - 1.0).abs() * 0.035;
            flat(&mut open.geo, [[k * 0.29, 0.05, z], [k * long, 0.06, z - 0.02 * i as f32], [k * long, 0.06, z - 0.026 - 0.02 * i as f32], [k * 0.28, 0.048, z - 0.036]]);
        }
        open.bind(bone);
    }
    [m, open]
}
