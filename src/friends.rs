//! Those who go with you: Hekla, and the robot you built. They follow, fight what is after you, and wait when asked.
use crate::effects::Effects;
use crate::geo::Solids;
use crate::npc::*;
use crate::player::*;
use crate::prelude::*;
use crate::robots::Bot;
use crate::sound::*;
use crate::buildings::up;
use crate::city::City;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Friend {
    pub who: Who,
    /// Where they are, or wait.
    pub at: Vec3,
    pub home: Vec3,
    pub follows: bool,
}
impl Player {
    pub fn friend(&self, w: Who) -> Option<&Friend> {
        self.friends.iter().find(|f| f.who == w)
    }
    /// The robot you built, if any.
    pub fn bot(&self) -> Option<(Bot, Vec3)> {
        self.friends.iter().find_map(|f| if let Who::Bot(b) = f.who { Some((b, f.at)) } else { None })
    }
    /// Where a talk with someone starts.
    pub fn greeting(&self, w: Who) -> u32 {
        self.friend(w).map_or(0, |f| if f.follows { 10 } else { 20 })
    }
    /// Come along: true. Wait here: false.
    pub fn call(&mut self, w: Who, follows: bool) {
        if let Some(f) = self.friends.iter_mut().find(|f| f.who == w) {
            f.follows = follows;
        } else {
            self.friends.push(Friend { who: w, at: self.pos, home: self.pos, follows });
        }
    }
    pub fn send_home(&mut self, w: Who) {
        if let Some(f) = self.friends.iter_mut().find(|f| f.who == w) {
            (f.follows, f.at) = (false, f.home);
        }
    }
    /// Remember the way you came, so that others can take it too.
    pub fn track(&mut self) {
        if self.trail.last().is_some_and(|p| p.distance(self.pos) > 8.0) {
            // Not walked: loaded, or thrown.
            self.trail.clear();
        }
        if self.trail.last().is_none_or(|p| p.distance(self.pos) > 0.7) {
            self.trail.push(self.pos);
            if self.trail.len() > 60 {
                self.trail.remove(0);
            }
        }
    }
    /// Some way behind you.
    pub fn behind(&self) -> Vec3 {
        self.trail.iter().rev().find(|p| p.distance(self.pos) > 3.0).copied().unwrap_or(self.pos - Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()) * 2.0)
    }
}

/// Everyone who is with you and not here yet.
pub fn spawn(npcs: &mut Vec<Npc>, pl: &Player, city: &City, solids: &Solids) {
    for f in &pl.friends {
        let kind = Kind::Survivor(f.who);
        let near = f.at.distance(pl.pos) < 95.0;
        if npcs.iter().any(|n| n.kind == kind) || !near && !f.follows {
            continue;
        }
        let at = if near { f.at } else { pl.behind() };
        let st = kind.stats();
        let p = solids.push_out(at.xz(), at.y, st.height, st.radius, 0.5);
        let mut n = Npc::posed(kind, up(p, solids.floor(city, p, at.y + 0.6)), 0.0, Act::Idle, 0.0);
        (n.id, n.hp) = (1 << 50 | f.who.is_bot() as u64, st.hp);
        npcs.push(n);
    }
}

/// A blow struck: whom it hits, how hard, where and which way.
pub struct Blow {
    /// Struck on your side.
    pub yours: bool,
    pub on: u64,
    pub damage: f32,
    pub at: Vec3,
    pub dir: Vec3,
}

/// One of them, for a moment. `foes` are after you: id, place and height.
#[allow(clippy::too_many_arguments)]
pub fn act(n: &mut Npc, k: usize, pl: &mut Player, foes: &[(u64, Vec3, f32)], others: &[(u64, Vec2)], city: &City, solids: &Solids, fx: &mut Effects, snd: &mut Sounds, now: f32, dt: f32) -> Option<Blow> {
    let st = n.kind.stats();
    if n.down {
        n.act(Act::Die);
        if n.pos.distance(pl.pos) > LEFT {
            n.rise();
            pl.send_home(pl.friends[k].who);
        }
        return None;
    }
    if foes.is_empty() {
        n.hp = (n.hp + st.hp * 0.05 * dt).min(st.hp);
    }
    n.cooldown = (n.cooldown - dt).max(0.0);
    let follows = pl.friends[k].follows;
    if follows {
        pl.friends[k].at = n.pos;
    }
    let away = n.pos.distance(pl.pos);
    let mouth = n.pos + Vec3::Y * st.height * 0.8;
    let chest = |f: &(u64, Vec3, f32)| f.1 + Vec3::Y * f.2 * 0.6;
    let foe = foes.iter().filter(|f| f.1.distance(n.pos) < st.sight && solids.sees(city, mouth, chest(f))).min_by(|a, b| a.1.distance(n.pos).total_cmp(&b.1.distance(n.pos)));
    if let Some(f) = foe.filter(|_| !follows || away < 20.0) {
        let to = f.1 - n.pos;
        let flat = to.xz().length();
        let reach = if st.shoots > 0.0 { st.shoots } else { 1.9 };
        if n.windup > 0.0 {
            n.windup -= dt;
            n.act(Act::Attack);
            n.yaw = to.x.atan2(to.z);
            if n.windup > 0.0 {
                return None;
            }
            n.cooldown = st.delay;
            let dir = (chest(f) - mouth).normalize_or(Vec3::Z);
            let mut hit = flat < reach + 0.5;
            if st.shoots > 0.0 {
                let seed = n.dice(now);
                hit = fastrand(seed) < 0.85 - flat / st.shoots * 0.4;
                let miss = Vec3::new(fastrand(seed + 1.0) - 0.5, fastrand(seed + 2.0) * 0.8, fastrand(seed + 3.0) - 0.5) * 2.2;
                n.fire(chest(f) + if hit { Vec3::ZERO } else { miss }, fx, snd);
            }
            return hit.then(|| Blow { yours: true, on: f.0, damage: st.damage * FORCE, at: chest(f), dir });
        }
        if flat < reach {
            n.yaw = to.x.atan2(to.z);
            n.act(Act::Idle);
            if n.cooldown == 0.0 {
                n.windup = 0.45;
            }
            return None;
        }
        if follows {
            n.walk(f.1.xz(), st.speed, true, others, city, solids, now, dt);
            return None;
        }
    }
    n.windup = 0.0;
    // Along the way you took, or straight to you if nothing is between.
    let (goal, far) = if follows { (pl.pos, away) } else { (pl.friends[k].at, n.pos.distance(pl.friends[k].at)) };
    let run = far > if n.act == Act::Run { 3.5 } else { 6.0 };
    if far < if n.act == Act::Idle { 3.5 } else { 2.2 } && (goal.y - n.pos.y).abs() < 1.5 {
        n.lost = 0.0;
        n.act(Act::Idle);
        return None;
    }
    let step = if (goal.y - n.pos.y).abs() < 1.0 && solids.sees(city, n.pos + Vec3::Y * 0.7, goal + Vec3::Y * 0.7) || !follows {
        goal
    } else {
        let near = (0..pl.trail.len()).min_by(|a, b| pl.trail[*a].distance(n.pos).total_cmp(&pl.trail[*b].distance(n.pos))).unwrap_or(0);
        pl.trail.get(near + 1).copied().unwrap_or(goal)
    };
    let from = n.pos;
    let speed = if run { FOLLOW } else { 1.8 };
    n.walk(step.xz(), speed, true, others, city, solids, now, dt);
    n.lost = (n.lost + if n.pos.distance(from) < speed * dt * 0.4 { dt } else { -dt * 0.5 }).max(0.0);
    if n.lost > 2.5 || far > 40.0 {
        // Left behind: there again when you look.
        let p = if follows { pl.behind() } else { goal };
        // Side by side.
        let q = p.xz() + Vec2::new(pl.yaw.cos(), -pl.yaw.sin()) * (k as f32 * 1.2);
        let q = solids.push_out(q, p.y, st.height, st.radius, 0.5);
        n.pos = up(q, solids.floor(city, q, p.y + 0.6));
        n.lost = 0.0;
    }
    None
}
/// What makes you nervous would hardly scratch a draugur, so on your side it counts for more.
pub const FORCE: f32 = 2.0;
/// How far you can go from someone who is down before they get up by themselves and go home.
const LEFT: f32 = 50.0;
/// Metres a second when they have to keep up.
const FOLLOW: f32 = 6.5;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Rng;

    /// Up the stairs of a house and through its rooms after someone who walks about in it.
    #[test]
    fn they_keep_up_indoors_and_win() {
        let (city, blast, cover) = crate::world::make();
        let h = &city.cellars[0];
        let mut b = crate::buildings::Built::default();
        crate::buildings::Plan::new(&city, &blast, h.house).near(&city, &blast, &cover, &mut b);
        let mut solids = Solids::default();
        b.shapes.into_iter().for_each(|s| solids.add(1, s));
        solids.harden(&city, 1, b.geo.iter());
        let (door, out) = b.doors[0];
        let at = |p: Vec2| up(p, solids.floor(&city, p, city.ground(p) + 1.5));
        let mut pl = Player::new(&city);
        pl.pos = at(door + out * 6.0);
        let hekla = Kind::Survivor(Who::Hekla);
        pl.call(Who::Hekla, true);
        let mut n = Npc::posed(hekla, at(door + out * 9.0), 0.0, Act::Idle, 0.0);
        let (mut fx, mut snd) = (Effects::new(), Sounds::new());
        let (mut r, mut worst, mut jumps, mut dir) = (Rng::new(5), 0.0f32, 0, -out);
        let mut t = 0.0;
        for i in 0..60 * 60 {
            t += 1.0 / 60.0;
            if i > 150 && i % 40 == 0 {
                dir = Vec2::from_angle(r.range(0.0, 6.28));
            }
            let p = slide(&city, &solids, pl.pos, dir * 3.0 / 60.0, RADIUS, HEIGHT);
            pl.pos = p.with_y(solids.floor(&city, p.xz(), p.y + 0.5));
            pl.track();
            let was = n.pos;
            act(&mut n, 0, &mut pl, &[], &[], &city, &solids, &mut fx, &mut snd, t, 1.0 / 60.0);
            jumps += (n.pos.distance(was) > 1.0) as i32;
            worst = worst.max(n.pos.distance(pl.pos));
        }
        println!("never more than {worst:.1} m behind, {jumps} jumps in a minute");
        assert!(worst < 16.0 && jumps < 8);
        // A fight at ten metres.
        let foe = (7, n.pos + Vec3::new(0.3, 0.0, 0.3), 1.8);
        let dealt: f32 = (0..600).filter_map(|i| act(&mut n, 0, &mut pl, &[foe], &[], &city, &solids, &mut fx, &mut snd, i as f32 / 60.0, 1.0 / 60.0)).map(|b| b.damage).sum();
        assert!(dealt > 30.0, "{dealt}");
        // Down until someone helps, or leaves.
        let mut lie = |n: &mut Npc, pl: &mut Player| (0..600).for_each(|i| _ = act(n, 0, pl, &[], &[], &city, &solids, &mut fx, &mut snd, i as f32 / 60.0, 1.0 / 60.0));
        (n.down, n.hp) = (true, 1.0);
        lie(&mut n, &mut pl);
        assert!(n.down && pl.friends[0].follows);
        n.rise();
        assert!(!n.down && n.hp > 1.0);
        n.down = true;
        pl.pos.x += 60.0;
        lie(&mut n, &mut pl);
        assert!(!n.down && !pl.friends[0].follows);
    }
}
