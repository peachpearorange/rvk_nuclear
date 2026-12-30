//! Horses and sheep on the green parts of town: where they are, what scares them, and riding.
use crate::Game;
use crate::beasts::{WALK, stride};
use crate::blast::Blast;
use crate::body::Limb;
use crate::buildings::up;
use crate::city::*;
use crate::geo::Solids;
use crate::input::Key;
use crate::npc::*;
use crate::player::*;
use crate::prelude::*;
use crate::sound::*;
use crate::world::{CHUNK, Cover};
use serde::{Deserialize, Serialize};

/// Metres a second at a tölt and at a gallop.
const TOLT: f32 = 5.2;
const GALLOP: f32 = 10.5;
/// Your eyes when you sit on one, and how high you both reach.
const SEAT: f32 = 2.08;
const TALL: f32 = 2.25;
/// How near anything dangerous may come.
const FEAR: f32 = 10.0;
/// Seconds it bolts for when it is hit under you.
const BOLT: f32 = 2.0;
/// Health a second while yours grazes.
const HEAL: f32 = 0.5;

/// The horse that is yours.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Steed {
    pub id: u64,
    pub pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
}
impl Kind {
    pub fn grazes(self) -> bool {
        matches!(self, Kind::Horse | Kind::Sheep)
    }
}
impl Player {
    /// The one under you.
    pub fn mount(&self) -> Option<u64> {
        self.horse.filter(|_| self.riding).map(|h| h.id)
    }
}

/// Herds on open grass, away from whatever eats them. Numbered apart from everyone else.
pub fn place(city: &City, blast: &Blast, cover: &Cover, pop: &mut Population) {
    let mut r = Rng::new(1874);
    let all = city.all();
    let n = (all.size() / CHUNK).as_ivec2();
    let wild: Vec<Vec2> = pop.spawns.iter().filter(|s| !matches!(s.kind, Kind::Survivor(_))).map(|s| s.at.xz()).collect();
    let mut id = 1u64 << 54;
    for k in 0..n.x * n.y {
        let lo = all.lo + Vec2::new((k % n.x) as f32, (k / n.x) as f32) * CHUNK;
        let mid = lo + CHUNK / 2.0;
        let open = |p: &Vec2| city.building_at(*p).is_none() && city.water(*p).is_none() && cover.at(*p).z > 0.5;
        let spots: Vec<Vec2> = (0..14).map(|_| lo + Vec2::new(r.f(), r.f()) * CHUNK).filter(open).collect();
        let dice = r.f();
        if spots.len() < 8 || blast.rads(mid) > 0.3 || mid.distance(pop.start) < 40.0 || wild.iter().any(|w| w.distance(mid) < 60.0) {
            continue;
        }
        let (kind, count) = if dice < 0.14 { (Kind::Horse, 2 + r.u() % 3) } else if dice < 0.4 { (Kind::Sheep, 4 + r.u() % 4) } else { continue };
        for _ in 0..count {
            let p = spots[0] + Vec2::new(r.range(-7.0, 7.0), r.range(-7.0, 7.0));
            if open(&p) {
                id += 1;
                pop.spawns.push(Spawn { id, kind, at: up(p, city.ground(p)) });
            }
        }
    }
}

/// Your horse is where you left it.
pub fn fetch(npcs: &mut Vec<Npc>, pl: &mut Player, log: &mut Log) {
    let Some(h) = &mut pl.horse else { return };
    if let Some(n) = npcs.iter().find(|n| n.id == h.id) {
        (h.pos, h.yaw, h.hp) = (n.pos, n.yaw, n.hp);
        if n.hp <= 0.0 {
            log.say("Hesturinn þinn er dauður.");
            pl.horse = None;
        }
    } else if h.pos.distance(pl.pos) < 95.0 {
        npcs.push(Npc::posed(Kind::Horse, h.pos, h.yaw, Act::Idle, 0.0).at_home(h.id, h.hp));
    }
}

/// Seconds pass; for one on the move the clock counts strides.
fn tick(n: &mut Npc, dt: f32) {
    n.clock += if matches!(n.act, Act::Walk | Act::Run) { dt * n.pace / stride(n.kind, n.act, n.pace) } else { dt };
}

/// Graze, and run from what comes too near.
#[allow(clippy::too_many_arguments)]
pub fn graze(n: &mut Npc, pl: &Player, wild: &[(u64, Vec3, Kind)], others: &[(u64, Vec2)], city: &City, solids: &Solids, snd: &mut Sounds, now: f32, dt: f32) {
    let horse = n.kind == Kind::Horse;
    let yours = pl.horse.is_some_and(|h| h.id == n.id);
    let near = |p: Vec3, d: f32| n.pos.distance(p) < d;
    // You can get up to one if you go quietly.
    let shy = if pl.sneak { 1.5 } else if pl.speed > 5.0 { 14.0 } else { 7.0 } * if horse { 1.0 } else { 0.8 };
    let you = !yours && pl.dead == 0.0 && near(pl.pos, shy);
    let beast = wild.iter().filter(|w| !w.2.grazes() && near(w.1, FEAR)).min_by(|a, b| a.1.distance(n.pos).total_cmp(&b.1.distance(n.pos)));
    let voice = n.pos + Vec3::Y * n.kind.stats().height;
    let was = n.yaw;
    let call = if horse { Sound::Neigh } else { Sound::Bleat };
    if you || beast.is_some() {
        if n.alert == 0.0 {
            snd.from(call, 0.6, 0.9 + 0.2 * fastrand(n.dice(now)), 60.0, voice);
        }
        n.alert = n.alert.max(2.5);
    }
    if n.alert > 0.0 {
        // Yours doesn't run far.
        n.alert = (n.alert - dt).clamp(0.0, if yours { 3.0 } else { 15.0 });
        let away = (n.pos - beast.map_or(pl.pos, |b| b.1)).xz().normalize_or(Vec2::Y);
        let top = n.kind.stats().speed * if n.lame(Limb::Leg) { 0.5 } else { 1.0 };
        let speed = if n.act == Act::Run { n.pace + 7.0 * dt } else { WALK + 0.2 }.min(top);
        n.walk(n.pos.xz() + away * 12.0, speed, true, others, city, solids, now, dt);
        // This is as good a place as any.
        n.settle_here();
    } else if n.wait > 0.0 {
        n.wait -= dt;
        if n.act != Act::Sit && n.act != Act::Idle || n.clock > 5.0 {
            // Mostly it eats.
            let next = if fastrand(n.dice(now)) < 0.75 { Act::Sit } else { Act::Idle };
            if next == n.act { n.clock -= 2.0 } else { n.act(next) }
        }
        if fastrand(n.dice(now) + 0.7) < dt * 0.015 {
            snd.from(call, 0.4, 0.9 + 0.2 * fastrand(n.dice(now)), 45.0, voice);
        }
    } else {
        n.stroll(if yours { 2.5 } else { 9.0 }, others, city, solids, now, dt);
    }
    // Long bodies don't turn on the spot.
    let to = std::mem::replace(&mut n.yaw, was);
    n.face(to, dt * 1.6);
    if yours && n.act == Act::Sit {
        n.hp = (n.hp + HEAL * dt).min(n.kind.stats().hp);
    }
    tick(n, dt);
}

/// Get on.
pub fn mount(g: &mut Game, id: u64) {
    let Game { pl, npcs, pop, log, .. } = g;
    let Some(n) = npcs.iter().find(|n| n.id == id) else { return };
    if pl.horse.is_none_or(|h| h.id != id) {
        log.say("Þessi er þinn núna. E: fara af baki.");
    }
    // From now on it is only where you leave it.
    pop.dead.insert(id);
    pl.horse = Some(Steed { id, pos: n.pos, yaw: n.yaw, hp: n.hp });
    (pl.riding, pl.sneak, pl.bolt, pl.spared) = (true, false, 0.0, 0.0);
    pl.step = pl.eye().y - n.pos.y - SEAT;
    (pl.pos, pl.vy, pl.seat) = (n.pos, 0.0, SEAT);
}
/// And off, to the left if there is room.
pub fn dismount(g: &mut Game) {
    let Game { pl, npcs, city, solids, .. } = g;
    let Some(n) = npcs.iter_mut().find(|n| Some(n.id) == pl.mount()) else { return };
    let left = Vec2::new(n.yaw.cos(), -n.yaw.sin());
    let free = [left, -left].into_iter().map(|d| n.pos.xz() + d * 0.95).find(|p| solids.push_out(*p, n.pos.y, HEIGHT, RADIUS, 0.5).distance(*p) < 0.05 && (solids.floor(city, *p, n.pos.y + 0.6) - n.pos.y).abs() < 0.9);
    n.settle_here();
    n.act(Act::Idle);
    pl.riding = false;
    let p = free.unwrap_or(n.pos.xz());
    pl.pos = up(p, solids.floor(city, p, n.pos.y + 0.6));
    pl.step = SEAT - EYE;
}

/// You go where the horse goes.
pub fn ride(g: &mut Game) {
    use std::f32::consts::{PI, TAU};
    let dt = g.dt;
    let Game { pl, npcs, city, solids, mode, input: keys, .. } = g;
    let Some(n) = npcs.iter_mut().find(|n| Some(n.id) == pl.mount()).filter(|n| n.hp > 0.0) else {
        pl.riding = false;
        return;
    };
    if pl.spared > 0.0 {
        n.hurt(std::mem::take(&mut pl.spared));
        pl.bolt = BOLT;
    }
    pl.bolt = (pl.bolt - dt).max(0.0);
    let (mut to, mut want) = (n.yaw, 0.0);
    let mut fast = false;
    if *mode == Mode::Play {
        pl.glance(keys);
        let on = |k: Key| keys.pressed(k) as i32 as f32;
        let (ahead, aside) = (on(Key::KeyW) - on(Key::KeyS), on(Key::KeyA) - on(Key::KeyD));
        pl.spent = keys.pressed(Key::ShiftLeft) && (pl.spent || pl.ap <= 0.0);
        fast = keys.pressed(Key::ShiftLeft) && ahead > 0.0 && !pl.spent;
        if ahead != 0.0 || aside != 0.0 {
            to = pl.yaw + PI + aside.atan2(ahead);
            want = if fast { GALLOP } else { TOLT };
        }
        if keys.just_pressed(Key::Space) && pl.grounded && n.pace > WALK {
            pl.vy = 5.2;
            pl.grounded = false;
        }
    }
    if pl.bolt > 0.0 {
        (to, want) = (n.yaw, GALLOP);
    }
    let turn = (to - n.yaw + PI).rem_euclid(TAU) - PI;
    let most = 2.8 - 0.12 * n.pace;
    n.yaw += turn.clamp(-most * dt, most * dt);
    let way = Vec2::new(n.yaw.sin(), n.yaw.cos());
    let wet = city.water(pl.pos.xz()).is_some_and(|w| pl.pos.y < w - 0.6);
    let rise = if pl.grounded { ((solids.floor(city, pl.pos.xz() + way * 0.5, pl.pos.y + 0.6) - pl.pos.y) / 0.5).clamp(0.0, 1.0) } else { 0.0 };
    // It slows down for a sharp turn, for water and uphill. What you carry it does not notice.
    want *= if wet { 0.4 } else { 1.0 } / (1.0 + rise) * if n.lame(Limb::Leg) { 0.5 } else { 1.0 } * (1.2 - turn.abs() * 0.5).clamp(0.2, 1.0);
    // A body this heavy takes a moment to get going and to stop.
    if pl.grounded {
        let gain = if want > n.pace { 5.0 } else { 9.0 } * dt;
        n.pace += (want - n.pace).clamp(-gain, gain);
    }
    pl.ap = (pl.ap + if fast { -5.0 } else { 14.0 } * dt).clamp(0.0, 100.0);
    let was = pl.pos;
    // The head needs room as well.
    let nose = pl.pos.xz() + way * (0.95 + n.pace * dt);
    let shut = solids.push_out(nose, pl.pos.y, 1.7, 0.25, 0.6).distance(nose) > 0.02 || city.ground(nose) > pl.pos.y + 1.0;
    let mut p = if shut { was } else { slide(city, solids, was, way * n.pace * dt, 0.4, TALL) };
    let all = city.all();
    (p.x, p.z) = p.xz().clamp(all.lo + 25.0, all.hi - 25.0).into();
    let gone = p.xz().distance(was.xz()) / dt.max(1e-4);
    if gone < n.pace * 0.5 {
        n.pace = gone;
    }
    pl.vy -= 14.0 * dt;
    let floor = solids.floor(city, p.xz(), p.y + 0.5).max(city.water(p.xz()).map_or(f32::MIN, |w| w - 1.2));
    let y = p.y + pl.vy * dt;
    let due = if pl.grounded { was.y } else { y };
    if y <= floor + if pl.grounded && pl.vy <= 0.0 { 0.35 } else { 0.0 } {
        (p.y, pl.vy, pl.grounded) = (floor, 0.0, true);
    } else {
        (p.y, pl.grounded) = (y, false);
    }
    // The feet jump up a step at once; the eyes follow.
    pl.step = (pl.step - (p.y - due)).clamp(-0.6, 0.6) * (-dt * 9.0).exp();
    pl.vel = (p.xz() - was.xz()) / dt.max(1e-4);
    pl.speed = gone;
    pl.trod = None;
    pl.pos = p;
    n.pos = p;
    let v = n.pace;
    n.alert = 0.0;
    n.act(if v < 0.1 { Act::Idle } else if v < WALK { Act::Walk } else { Act::Run });
    tick(n, dt);
    // Nobody spills a drink at a tölt.
    let sway = if n.act == Act::Walk { 0.012 } else { 0.06 * ((v - 6.5) / 2.0).clamp(0.0, 1.0) };
    pl.seat = SEAT + sway * (n.clock * TAU * if n.act == Act::Walk { 2.0 } else { 1.0 }).cos();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_horse_takes_half() {
        let (city, ..) = crate::world::make();
        let mut pl = Player::new(&city);
        pl.riding = true;
        (0..400).for_each(|i| pl.struck(1.0, fastrand(1800.0 + i as f32 * 0.95), &mut Log::default()));
        assert!((150.0..250.0).contains(&pl.spared), "{}", pl.spared);
    }
    #[test]
    fn they_let_you_near_if_you_are_quiet() {
        let (city, ..) = crate::world::make();
        let (mut pl, solids, mut snd) = (Player::new(&city), Solids::default(), Sounds::new());
        let at = city.place("Klambratún");
        let far = |pl: &mut Player, snd: &mut Sounds, yours: bool| {
            let mut n = Npc::posed(Kind::Horse, up(at, city.ground(at)), 0.0, Act::Sit, 0.0).at_home(7, 100.0);
            pl.horse = yours.then_some(Steed { id: 7, pos: n.pos, yaw: 0.0, hp: 100.0 });
            pl.pos = n.pos + Vec3::X * 3.0;
            (0..60).for_each(|i| graze(&mut n, pl, &[], &[], &city, &solids, snd, i as f32 / 20.0, 0.05));
            n.pos.distance(pl.pos)
        };
        assert!(far(&mut pl, &mut snd, false) > 7.0);
        assert!(far(&mut pl, &mut snd, true) < 6.0);
        pl.sneak = true;
        assert!(far(&mut pl, &mut snd, false) < 6.0);
    }
}
