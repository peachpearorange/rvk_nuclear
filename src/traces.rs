//! What moving about does: footsteps that sound like what is underfoot, prints in the snow, breath in the cold, and how
//! well you are lit.
use crate::Game;
use crate::buildings::up;
use crate::city::City;
use crate::geo::Solids;
use crate::npc::{Act, Kind};
use crate::player::fastrand;
use crate::prelude::*;
use crate::sound::{Ground, Sound};
use crate::weather::{Air, NIGHT};
use crate::world::Cover;

/// Is there a roof over this place?
pub fn covered(solids: &Solids, p: Vec3) -> bool {
    solids.ceiling(p.xz(), p.y + 1.5) < p.y + 12.0
}
fn ground(city: &City, solids: &Solids, cover: &Cover, air: &Air, p: Vec3) -> Ground {
    let q = p.xz();
    if city.water(q).is_some_and(|w| p.y < w - 0.05) {
        return Ground::Water;
    }
    let roof = covered(solids, p);
    if roof && city.building_at(q).is_some() || p.y > city.ground(q) + 0.25 {
        return Ground::Wood;
    }
    let k = cover.at(q);
    if air.white > 0.45 && !roof {
        Ground::Snow
    } else if cover.debris(q) > 0.35 {
        Ground::Rubble
    } else if k.x.max(k.y) > 0.5 {
        Ground::Hard
    } else {
        Ground::Soft
    }
}

/// Once a frame, when everyone has moved.
pub fn step(g: &mut Game) {
    let dt = g.dt;
    let Game { pl, npcs, city, solids, cover, chunks, sky, snd, fx, mode, lamp_on, t, .. } = g;
    if !mode.live() || *mode == crate::player::Mode::Intro {
        return;
    }
    // By daylight you are seen as well as ever. At night it takes a lamp: yours or someone else's.
    let day = ((sky.air.at(sky.hour).day - NIGHT) / (1.0 - NIGHT)).clamp(0.0, 1.0) * if covered(solids, pl.pos) { 0.6 } else { 1.0 };
    let chest = pl.pos + Vec3::Y;
    let lamps: f32 = chunks.lights().filter(|l| l.at.distance_squared(chest) < l.range * l.range).map(|l| (1.0 - l.at.distance(chest) / l.range) * 1.4).sum();
    pl.lit = if *lamp_on { 1.0 } else { (day + lamps).min(1.0) };

    let cold = sky.air.white > 0.3;
    if let Some(force) = pl.trod.take() {
        let on = ground(city, solids, cover, &sky.air, pl.pos);
        // Never twice the same.
        let own = fastrand(*t);
        snd.play_at(Sound::Step(on), force * (0.8 + 0.4 * own), 0.9 + 0.2 * own);
        if on == Ground::Snow {
            let way = pl.vel.normalize_or(Vec2::new(-pl.yaw.sin(), -pl.yaw.cos()));
            pl.left = !pl.left;
            let p = pl.pos.xz() + way.perp() * if pl.left { -0.1 } else { 0.1 };
            fx.print(up(p, city.ground(p) + 0.01), slope(city, p), way, 0.15);
        }
    }
    if cold && fx.chance(dt * 0.35) && !covered(solids, pl.pos) {
        let look = pl.look();
        fx.breath(pl.eye() + look * 0.35 - Vec3::Y * 0.12, look);
    }
    for n in npcs.iter_mut() {
        let away = n.pos.distance(pl.pos);
        if n.hp <= 0.0 || n.act == Act::Sleep || away > 45.0 {
            n.last = n.pos;
            continue;
        }
        let height = n.kind.stats().height;
        if cold && n.kind.bot().is_none() && away < 16.0 && fx.chance(dt * 0.4) && !covered(solids, n.pos) {
            let d = Quat::from_rotation_y(n.yaw) * Vec3::Z;
            fx.breath(n.pos + Vec3::Y * height * 0.88 + d * height * if n.kind.grazes() { 0.75 } else { 0.12 }, d);
        }
        let gone = n.pos.xz() - n.last.xz();
        n.last = n.pos;
        n.tread += gone.length();
        // Four hooves in a stride.
        let long = if n.kind.grazes() { crate::beasts::stride(n.kind, n.act, n.pace) / 4.0 } else { height * if n.act == Act::Run { 0.6 } else { 0.38 } };
        if n.tread < long || !matches!(n.act, Act::Walk | Act::Run) {
            continue;
        }
        n.tread = 0.0;
        n.left = !n.left;
        let on = ground(city, solids, cover, &sky.air, n.pos);
        let hover = n.kind.bot().is_some_and(|b| b.0[0] == 2);
        let (loud, pitch) = match n.kind {
            _ if hover => continue,
            Kind::Robot(_) => (0.8, 0.6),
            Kind::Haugbui => (1.0, 0.5),
            Kind::Fox => (0.18, 1.5),
            Kind::Horse => (if n.act == Act::Run { 0.6 } else { 0.4 }, 0.75),
            Kind::Sheep => (0.15, 1.5),
            Kind::Spider | Kind::Beetle => (0.15, 1.8),
            _ if n.act == Act::Run => (0.6, 1.0),
            _ => (0.35, 1.0),
        };
        snd.from(Sound::Step(on), loud, pitch * (0.9 + 0.2 * fastrand(n.dice(*t))), 24.0, n.pos);
        if on == Ground::Snow && n.kind.bot().is_none() {
            let way = gone.normalize_or(Vec2::Y);
            let p = n.pos.xz() + way.perp() * n.kind.stats().radius * if n.left { -0.3 } else { 0.3 };
            fx.print(up(p, city.ground(p) + 0.01), slope(city, p), way, 0.15 * (height / 1.8).max(0.4));
        }
    }
}
/// Which way the ground faces.
fn slope(city: &City, p: Vec2) -> Vec3 {
    let g = |d: Vec2| city.ground(p - d) - city.ground(p + d);
    Vec3::new(g(Vec2::X * 0.2), 0.4, g(Vec2::Y * 0.2)).normalize()
}
/// How hard a foot comes down.
pub fn tread(speed: f32, sneak: bool) -> f32 {
    if sneak { 0.05 } else { 0.1 + 0.03 * speed }
}
