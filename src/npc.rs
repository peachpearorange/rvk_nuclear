//! Everything that moves: draugar, mutant foxes, raiders, robots and the last people in town.
use crate::paths::Search;
use std::collections::VecDeque;
use crate::Game;
use crate::blast::Blast;
use crate::body::Limb;
use crate::buildings::up;
use crate::city::*;
use crate::creatures;
use crate::routine::{self, Surroundings, Want};
use crate::effects::Effects;
use crate::friends::{self, Blow};
use crate::geo::Solids;
use serde::{Deserialize, Serialize};
use crate::details::{Faction, Folk, Placed, Spot, faction};
use crate::gfx::Scene;
use crate::items::*;
use crate::landmarks::{Church, Sites};
use crate::perks::Perk;
use crate::player::*;
use crate::quest::Mark;
use crate::robots::Bot;
use crate::sound::*;
use crate::town;
use crate::world::*;
use crate::prelude::*;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Who {
    Sigrun,
    Bjarki,
    Una,
    Stella,
    Gunnar,
    // in Skrot
    Ragna,
    Otto,
    Disa,
    Kari,
    Isleifur,
    Marteinn,
    Halldor,
    /// Left Tollararnir. Can come with you.
    Hekla,
    /// Runs Verkstæðið.
    Thordis,
    /// Sells drugs from an old pharmacy. The only one of these you can kill.
    Lulli,
    /// A Tollman, and a customer of his.
    Geiri,
    /// In power armour at the door there, until the bill is paid.
    Suit(u8),
    /// The one you built.
    Bot(Bot),
    /// One of the many in the small settlements.
    Settler(u16),
}
impl Who {
    pub fn is_bot(self) -> bool {
        matches!(self, Who::Bot(_))
    }
    pub fn name(self) -> &'static str {
        match self {
            Who::Sigrun => "Sigrún, vörður Hæðarinnar",
            Who::Bjarki => "Bjarki sjúkraliði",
            Who::Una => "Una á ströndinni",
            Who::Stella => "Stella, skipstjóri á Granda",
            Who::Gunnar => "Gunnar garðyrkjumaður",
            Who::Ragna => "Ragna, bæjarstjóri í Skroti",
            Who::Otto => "Ottó sprengjuvörður",
            Who::Disa => "Dísa á kaffihúsinu",
            Who::Kari => "Kári í hliðinu",
            Who::Isleifur => "Ísleifur á Arnarhóli",
            Who::Marteinn => "Marteinn við Hljómskálann",
            Who::Halldor => "Halldór í klefa 4",
            Who::Hekla => "Hekla",
            Who::Thordis => "Þórdís á Verkstæðinu",
            Who::Lulli => "Lúlli í apótekinu",
            Who::Geiri => "Geiri, tollari á bakvakt",
            Who::Suit(_) => "Vörður í brynju",
            Who::Bot(_) => "Vélmennið þitt",
            // In step with the four bodies in creatures.rs.
            Who::Settler(n) => {
                const NAMES: [&str; 20] = ["Birta", "Hildur", "Þorsteinn", "Aron", "Lilja", "Guðrún", "Sveinn", "Tómas", "Sóley", "Steinunn", "Helgi", "Daníel", "Embla", "Ásta", "Baldur", "Jónas", "Freyja", "Erla", "Magnús", "Elías"];
                NAMES[n as usize % 20]
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Kind {
    Draugur,
    Fox,
    Raider,
    Robot(Bot),
    /// Someone who moved to the crater on purpose.
    Ember,
    /// Mound-dweller: what the crater makes of those who stay longest.
    Haugbui,
    Spider,
    Beetle,
    Horse,
    Sheep,
    Survivor(Who),
}
pub struct Stats {
    pub hp: f32,
    pub damage: f32,
    pub speed: f32,
    pub sight: f32,
    /// 0 = melee
    pub shoots: f32,
    pub delay: f32,
    pub radius: f32,
    pub height: f32,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Draugur => "Draugur",
            Kind::Fox => "Stökkbreyttur refur",
            Kind::Raider => "Ræningi",
            Kind::Robot(b) => b.name(),
            Kind::Ember => "Glóðardýrkandi",
            Kind::Haugbui => "Haugbúi",
            Kind::Spider => "Stökkbreytt könguló",
            Kind::Beetle => "Stökkbreyttur járnsmiður",
            Kind::Horse => "Hestur",
            Kind::Sheep => "Kind",
            Kind::Survivor(w) => w.name(),
        }
    }
    pub fn stats(self) -> Stats {
        let s = |hp, damage, speed, sight, shoots, delay, radius, height| Stats { hp, damage, speed, sight, shoots, delay, radius, height };
        match self {
            Kind::Draugur => s(60.0, 11.0, 4.6, 24.0, 0.0, 1.2, 0.35, 1.8),
            Kind::Fox => s(36.0, 8.0, 6.4, 28.0, 0.0, 0.9, 0.45, 1.0),
            Kind::Raider => s(75.0, 7.0, 3.6, 38.0, 22.0, 0.9, 0.35, 1.8),
            Kind::Robot(b) => b.stats(),
            Kind::Ember => s(65.0, 9.0, 4.3, 30.0, 0.0, 0.9, 0.35, 1.8),
            Kind::Haugbui => s(320.0, 26.0, 3.5, 30.0, 0.0, 1.8, 0.6, 2.9),
            Kind::Spider => s(45.0, 10.0, 5.2, 20.0, 0.0, 1.1, 0.45, 0.85),
            Kind::Beetle => s(55.0, 9.0, 3.8, 18.0, 0.0, 1.2, 0.4, 0.6),
            Kind::Horse => s(140.0, 0.0, 10.5, 0.0, 0.0, 1.0, 0.42, 1.6),
            Kind::Sheep => s(40.0, 0.0, 5.5, 0.0, 0.0, 1.0, 0.3, 0.85),
            Kind::Survivor(Who::Bot(b)) => b.stats(),
            Kind::Survivor(Who::Hekla) => s(140.0, 9.0, 3.6, 40.0, 26.0, 0.9, 0.35, 1.8),
            Kind::Survivor(Who::Lulli) => s(100.0, 7.0, 3.6, 38.0, 22.0, 0.9, 0.35, 1.8),
            Kind::Survivor(Who::Suit(_)) => s(100.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.5, 2.1),
            Kind::Survivor(_) => s(100.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.35, 1.8),
        }
    }
    pub fn loot(self, r: &mut Rng) -> Bag {
        let mut b = Bag::default();
        match self {
            Kind::Raider => {
                b.add(Item::PistolAmmo, 5 + (r.u() % 8) as u32);
                for (i, p) in [(Item::MedKit, 0.3), (Item::Rations, 0.4), (Item::RifleAmmo, 0.25), (Item::ArmourPlate, 0.12), (Item::Tape, 0.3), (Item::Grenade, 0.25), (Item::Morphine, 0.12), (Item::Berserk, 0.12), (Item::Steam, 0.1), (Item::Steroids, 0.08)] {
                    if r.chance(p) {
                        b.add(i, 1 + (i == Item::RifleAmmo) as u32 * 3);
                    }
                }
                b.add(Item::Krona, 5 + (r.u() % 21) as u32);
                // Dice of its own, as in `loot_bag`.
                let mut q = crate::city::Rng::new(r.0 ^ 0x6EA2);
                for (i, p) in [(Item::Shells, 0.25), (Item::Knife, 0.15), (Item::GasMask, 0.12), (Item::LeatherJacket, 0.08), (Item::SignArmour, 0.08), (Item::TyreArmour, 0.05), (Item::Machete, 0.08), (Item::Bat, 0.08), (Item::Smg, 0.03), (Item::Shotgun, 0.04)] {
                    if q.chance(p) {
                        b.add(i, stack(i, &mut q));
                    }
                }
            }
            Kind::Robot(_) => {
                b.add(Item::Circuitry, 2 + (r.u() % 3) as u32);
                b.add(Item::Steel, 3 + (r.u() % 4) as u32);
                b.add(Item::Screws, 2);
                b.add(Item::Oil, 1);
            }
            Kind::Ember => {
                b.add(Item::RadFlush, 1 + (r.u() % 2) as u32);
                b.add(Item::Cloth, 2);
            }
            Kind::Haugbui => {
                b = loot_bag("police", r);
                b.add(Item::RadFlush, 2);
                b.add(Item::RifleAmmo, 8);
            }
            Kind::Spider => b.add(Item::Adhesive, 1 + (r.u() % 2) as u32),
            Kind::Beetle => b.add(Item::Plastic, 1 + (r.u() % 2) as u32),
            Kind::Fox => {
                b.add(Item::Cloth, 1 + (r.u() % 2) as u32);
                b.add(Item::FoxMeat, 2);
            }
            Kind::Horse => b.add(Item::HorseMeat, 6),
            Kind::Sheep => {
                b.add(Item::Cloth, 2);
                b.add(Item::SheepMeat, 3);
            }
            Kind::Survivor(Who::Lulli) => b = crate::trade::stock(Who::Lulli),
            _ => {
                b = loot_bag("home", r);
                b.add(Item::Cloth, 1);
            }
        }
        b
    }
    /// The robot it is, yours or not.
    pub fn bot(self) -> Option<Bot> {
        match self {
            Kind::Robot(b) | Kind::Survivor(Who::Bot(b)) => Some(b),
            _ => None,
        }
    }
    /// Someone you could call a person.
    pub fn human(self) -> bool {
        matches!(self, Kind::Raider | Kind::Ember | Kind::Survivor(_))
    }
    /// Can you hurt it? Not those who live here, but for one.
    pub fn mortal(self) -> bool {
        !matches!(self, Kind::Survivor(w) if w != Who::Lulli)
    }
    /// Whose side it is on, among those who fight.
    fn side(self) -> Option<u8> {
        match self {
            Kind::Raider => Some(0),
            // The crater looks after its own.
            Kind::Draugur | Kind::Haugbui | Kind::Ember => Some(1),
            Kind::Fox => Some(2),
            Kind::Robot(_) => Some(3),
            Kind::Spider | Kind::Beetle => Some(4),
            Kind::Survivor(_) | Kind::Horse | Kind::Sheep => None,
        }
    }
    /// Would the two fight if you were not there?
    pub fn hates(self, o: Kind) -> bool {
        self == Kind::Fox && o == Kind::Sheep || self.side().zip(o.side()).is_some_and(|(a, b)| a != b)
    }
    /// Ray against an upright cylinder. Returns distance and what it hit.
    pub fn ray(self, feet: Vec3, o: Vec3, d: Vec3, fat: f32) -> Option<(f32, Limb)> {
        let s = self.stats();
        let (p, v) = ((o - feet).xz(), d.xz());
        let (a, b, c) = (v.dot(v), p.dot(v), p.dot(p) - (s.radius + fat).powi(2));
        let disc = b * b - a * c;
        if disc < 0.0 || a < 1e-6 {
            return None;
        }
        let mut t = ((-b - disc.sqrt()) / a).max(0.0);
        // From above: in through the top.
        let top = feet.y + s.height + fat * 0.9;
        if d.y < 0.0 && o.y + d.y * t > top {
            t = (top - o.y) / d.y;
        }
        let y = o.y + d.y * t - feet.y;
        ((-b + disc.sqrt()) > a * t && y > -fat && y < s.height + fat).then_some((t, {
            // How far to the side of the middle it goes.
            let aside = p.perp_dot(v).abs() / a.sqrt();
            let arms = !matches!(self, Kind::Fox | Kind::Spider | Kind::Beetle | Kind::Horse | Kind::Sheep);
            if y > s.height * 0.82 { Limb::Head } else if y < s.height * 0.47 { Limb::Leg } else if arms && aside > s.radius * 0.55 { Limb::Arm } else { Limb::Body }
        }))
    }
}

pub struct Npc {
    pub id: u64,
    pub kind: Kind,
    pub pos: Vec3,
    pub hp: f32,
    /// Damage to each limb.
    limbs: [f32; 3],
    /// Seconds of remembering where the player is.
    pub alert: f32,
    home: Vec2,
    /// Height of the floor there.
    base: f32,
    wander: Vec2,
    pub wait: f32,
    pub cooldown: f32,
    pub windup: f32,
    /// Where it reckons the player will be when it fires.
    aim: Vec2,
    pub dodge: f32,
    pub stuck: f32,
    pub yaw: f32,
    pub act: Act,
    /// Seconds into the act.
    pub clock: f32,
    /// What it did before, to blend from.
    was: (Act, f32),
    /// Metres a second, when it goes anywhere.
    pub pace: f32,
    /// After you, or someone with you.
    pub hunts: bool,
    /// A friend knocked out, until the fight is over.
    pub down: bool,
    /// Seconds of getting nowhere on the way to you.
    pub lost: f32,
    /// The way round what was in the way, nearest first, and how long until it may look for another.
    pub route: VecDeque<Vec3>,
    pub ask: f32,
    /// Where it last knew you to be, and `alert` as it was then: more than that, and it has heard something new.
    seen: Vec3,
    heed: f32,
    /// Asleep because it is night, not dormant.
    pub nap: bool,
    /// Seconds to stay up after being woken.
    pub up: f32,
    pub want: Want,
    /// The place chosen for that and which way to face there, and seconds on the way.
    pub spot: Option<(Vec3, f32)>,
    pub trip: f32,
    /// Just come into being, or you have slept: it is where it should be by now.
    pub fresh: bool,
    /// Until it says something to you again.
    said: f32,
    /// A body thrown by a blast, metres a second.
    pub fling: Vec3,
    /// Where it was a moment ago, metres since the last footstep, and which foot that was.
    pub last: Vec3,
    pub tread: f32,
    pub left: bool,
}
impl Npc {
    /// A seed for `fastrand`, its own at every moment. The numbers people go by are far too large to add to seconds.
    pub fn dice(&self, now: f32) -> f32 {
        now + (self.id % 9973) as f32 * 0.37
    }
    /// Standing at p, doing this.
    pub fn posed(kind: Kind, pos: Vec3, yaw: f32, act: Act, clock: f32) -> Npc {
        Npc { id: 0, kind, pos, hp: 100.0, limbs: [0.0; 3], alert: 0.0, home: Vec2::ZERO, wander: Vec2::ZERO, wait: 0.0, cooldown: 0.0, windup: 0.0, aim: Vec2::ZERO, dodge: 0.0, stuck: 0.0, yaw, act, clock, was: (act, clock), pace: kind.stats().speed, hunts: false, down: false, lost: 0.0, route: default(), ask: 0.0, base: pos.y, seen: pos, heed: 0.0, nap: false, up: 0.0, want: Want::Day, spot: None, trip: 0.0, fresh: false, said: 0.0, fling: Vec3::ZERO, last: pos, tread: 0.0, left: false }
    }
    /// This one, which lives where it stands.
    pub fn at_home(mut self, id: u64, hp: f32) -> Npc {
        (self.id, self.hp) = (id, hp);
        self.settle_here();
        self
    }
    pub fn settle_here(&mut self) {
        (self.home, self.wander, self.base, self.wait) = (self.pos.xz(), self.pos.xz(), self.pos.y, 3.0);
    }
    /// What a ray hits. A body on four long legs is two cylinders, one behind the other.
    pub fn ray(&self, o: Vec3, d: Vec3, fat: f32) -> Option<(f32, Limb)> {
        let half = match self.kind { Kind::Horse => 0.55, Kind::Sheep => 0.22, _ => return self.kind.ray(self.pos, o, d, fat) };
        let way = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos()) * half;
        [way, -way].into_iter().filter_map(|w| self.kind.ray(self.pos + w, o, d, fat)).min_by(|a, b| a.0.total_cmp(&b.0))
    }
    pub fn home(&self) -> Vec3 {
        up(self.home, self.base)
    }
    /// Turn that way, without hurry.
    pub fn face(&mut self, yaw: f32, dt: f32) {
        let turn = (yaw - self.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.yaw += turn.clamp(-2.5 * dt, 2.5 * dt);
    }
    pub fn act(&mut self, a: Act) {
        if self.act != a {
            self.was = (self.act, self.clock);
            (self.act, self.clock) = (a, 0.0);
        }
    }
    /// Would it attack you? People only when you have hurt them, until they forget.
    pub fn foe(&self) -> bool {
        !self.kind.grazes() && !matches!(self.kind, Kind::Survivor(_)) || self.kind == Kind::Survivor(Who::Lulli) && self.alert > 0.0
    }
    /// Get up after a knock on the head.
    pub fn rise(&mut self) {
        (self.down, self.hp) = (false, self.kind.stats().hp / 2.0);
        self.act(Act::Idle);
    }
    pub fn hurt(&mut self, d: f32) {
        if !self.kind.mortal() {
            return;
        }
        self.hp -= d * if matches!(self.kind, Kind::Robot(_)) { 0.75 } else { 1.0 };
        self.alert = 15.0;
    }
    /// One step towards a place, round whatever is in the way. `keen`: never mind how far down it is.
    #[allow(clippy::too_many_arguments)]
    pub fn walk(&mut self, goal: Vec2, speed: f32, keen: bool, others: &[(u64, Vec2)], city: &City, solids: &Solids, now: f32, dt: f32) {
        let st = self.kind.stats();
        self.pace = speed;
        self.act(if keen && speed > 2.5 { Act::Run } else { Act::Walk });
        let here = self.pos.xz();
        let mut dir = (goal - here).normalize_or_zero();
        if self.dodge != 0.0 {
            // Blocked recently: slide round whatever it was.
            dir = Vec2::from_angle(1.2 * self.dodge.signum()).rotate(dir);
            self.dodge -= self.dodge.signum() * dt.min(self.dodge.abs());
        }
        for (id, p) in others {
            let d = here - *p;
            if *id != self.id && d.length_squared() < 1.2 {
                dir += d.normalize_or_zero() * 0.6;
            }
        }
        let new = slide(city, solids, self.pos, dir.normalize_or_zero() * speed * dt, st.radius, st.height);
        let moved = new.xz().distance(here);
        if moved < speed * dt * 0.4 {
            self.stuck += dt;
            if keen && self.stuck > 0.25 {
                self.dodge = if fastrand(self.dice(now)) < 0.5 { 1.0 } else { -1.0 };
                self.stuck = 0.0;
            }
        } else {
            self.stuck = 0.0;
            self.yaw = dir.x.atan2(dir.y);
        }
        let floor = solids.floor(city, new.xz(), new.y + 0.5);
        // Stay out of the sea, and don't step off what you can't step onto again when only strolling.
        if !keen && floor < self.pos.y - 0.45 {
            self.wander = self.home;
            self.stuck += dt;
        } else if city.water(new.xz()).is_none_or(|w| floor > w - 0.7) {
            self.pos = new.with_y(if floor < new.y { (new.y - 9.0 * dt).max(floor) } else { floor });
        } else {
            self.wander = self.home;
        }
    }
    /// Along the way that was found. There is room at every bend, so nothing in between is looked at again.
    fn follow(&mut self, speed: f32, city: &City, solids: &Solids, dt: f32) {
        self.pace = speed;
        self.act(if speed > 2.5 { Act::Run } else { Act::Walk });
        let mut left = speed * dt;
        while let Some(next) = self.route.front() {
            let to = next.xz() - self.pos.xz();
            self.yaw = if to.length() > 0.01 { to.x.atan2(to.y) } else { self.yaw };
            if to.length() > left {
                let p = self.pos.xz() + to.normalize() * left;
                self.pos = up(p, self.pos.y);
                break;
            }
            left -= to.length();
            self.pos = up(next.xz(), self.pos.y);
            self.route.pop_front();
        }
        let floor = solids.floor(city, self.pos.xz(), self.pos.y + 0.6);
        self.pos.y = if floor < self.pos.y { (self.pos.y - 9.0 * dt).max(floor) } else { floor };
    }
    /// Towards a place, straight on or by a way that is looked for when that fails. True while on such a way.
    #[allow(clippy::too_many_arguments)]
    pub fn seek(&mut self, goal: Vec3, speed: f32, keen: bool, others: &[(u64, Vec2)], city: &City, solids: &Solids, route: &mut Option<Search>, now: f32, dt: f32) -> bool {
        self.ask = (self.ask - dt).max(0.0);
        if self.route.back().is_some_and(|e| e.distance(goal) > 6.0) {
            self.route.clear();
        }
        if !self.route.is_empty() {
            self.follow(speed, city, solids, dt);
            return true;
        }
        let seeking = route.as_ref().is_some_and(|r| r.who == self.id);
        self.walk(goal.xz(), speed, keen, others, city, solids, now, dt);
        if seeking {
            // Soon it knows a better way than round whatever is nearest.
            self.dodge = 0.0;
        }
        if !seeking && (self.dodge != 0.0 || self.stuck > 0.2) && self.ask == 0.0 && route.is_none() {
            *route = Some(Search::new(self.id, self.pos, goal, &self.kind.stats()));
        }
        false
    }
    /// Stand about, and now and then go somewhere else no further than this from home.
    #[allow(clippy::too_many_arguments)]
    pub fn stroll(&mut self, far: f32, others: &[(u64, Vec2)], city: &City, solids: &Solids, now: f32, dt: f32) {
        if self.wait > 0.0 {
            self.wait -= dt;
            self.act(Act::Idle);
        } else if self.wander.distance(self.pos.xz()) < 0.6 || self.stuck > 0.8 {
            let s = self.dice(now);
            self.wait = 2.0 + 6.0 * fastrand(s);
            self.wander = self.home + Vec2::from_angle(fastrand(s + 0.5) * 6.28) * far * fastrand(s + 0.9);
            self.stuck = 0.0;
        } else {
            self.walk(self.wander, 1.3 * if self.lame(Limb::Leg) { 0.5 } else { 1.0 }, false, others, city, solids, now, dt);
        }
    }
    /// Shoot at a place.
    pub fn fire(&self, end: Vec3, fx: &mut Effects, snd: &mut Sounds) {
        let mouth = self.pos + Vec3::Y * self.kind.stats().height * 0.8;
        let laser = self.kind.bot().is_some_and(|b| b.laser());
        snd.from(if laser { Sound::Laser } else { Sound::Shot }, 0.6, 1.0, 160.0, mouth);
        let gun = mouth - Vec3::Y * 0.2 + up((end - mouth).xz().normalize_or_zero() * 0.6, 0.0);
        if laser { fx.laser(gun, end) } else { fx.shot(gun, (end - gun).normalize_or(Vec3::Z), end, 1.3) }
    }
    /// Put out of action by a third of what would kill it.
    pub fn lame(&self, l: Limb) -> bool {
        self.limbs[l as usize] >= self.kind.stats().hp * 0.35
    }
    /// Damage to one limb. True if that was the last it could take.
    pub fn maim(&mut self, l: Limb, d: f32) -> bool {
        if l == Limb::Body || self.lame(l) || !self.kind.mortal() {
            return false;
        }
        self.limbs[l as usize] += d;
        self.lame(l)
    }
}

/// What a body is doing, for animation.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Idle,
    Walk,
    Run,
    Attack,
    Die,
    /// Dormant, until someone walks in. Or only asleep.
    Sleep,
    Sit,
}
#[derive(Clone, Copy)]
pub struct Spawn {
    pub id: u64,
    pub kind: Kind,
    pub at: Vec3,
}
#[derive(Default)]
pub struct Population {
    pub start: Vec2,
    pub spawns: Vec<Spawn>,
    pub live: HashSet<u64>,
    pub dead: HashSet<u64>,
    /// Those who lie where they fell while you are elsewhere.
    pub bodies: Vec<Body>,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Body {
    id: u64,
    kind: Kind,
    pos: Vec3,
    yaw: f32,
}
/// The oldest are gone after this many.
const BODIES: usize = 80;
impl Population {
    pub fn bury(&mut self, n: &Npc) {
        self.dead.insert(n.id);
        self.bodies.push(Body { id: n.id, kind: n.kind, pos: n.pos, yaw: n.yaw });
        if self.bodies.len() > BODIES {
            self.bodies.remove(0);
        }
    }
}

/// Creatures of one part of the map, and whoever belongs to its scenes.
#[allow(clippy::too_many_arguments)]
fn wild(ph: &crate::city::Phase, city: &City, blast: &Blast, cover: &Cover, church: &Church, sites: &Sites, scenes: &[Placed], pop: &mut Population, r: &mut Rng, settlers: &mut u16, add: &mut dyn FnMut(&mut Population, Kind, Vec3)) {
    let start = pop.start;
    cover.see(city, ph);
    for a in &ph.areas {
    let n = (a.size() / CHUNK).as_ivec2();
    for cx in 0..n.x {
        for cz in 0..n.y {
            let lo = Vec2::new(cx as f32, cz as f32) * CHUNK + a.lo;
            // Outdoor spots in this block: open ground, not water, not inside a wall.
            let spots: Vec<Vec2> = (0..12).map(|_| lo + Vec2::new(r.f(), r.f()) * CHUNK).filter(|p| city.building_at(*p).is_none() && city.water(*p).is_none() && a.holds(*p, 30.0)).collect();
            let mid = lo + CHUNK / 2.0;
            if spots.len() < 4 || mid.distance(church.at(0.0, 25.0)) < 120.0 || mid.distance(start) < 95.0 || mid.distance(sites.trawler) < 110.0 || mid.distance(town::centre(city)) < 95.0 || mid.distance(sites.machine) < 95.0 {
                continue;
            }
            let hot = blast.rads(mid);
            let ember = faction(city, blast, mid) == Some(Faction::Ember);
            let green = spots.iter().filter(|p| cover.at(**p).z > 0.5).count() * 2 > spots.len();
            let official = city.building_at(mid).is_some_and(|b| matches!(city.buildings[b].usage.as_str(), "office" | "police" | "medical" | "hotel"));
            let (kind, count) = if ember && r.chance(0.3) {
                (Kind::Ember, 2 + r.u() % 2)
            } else if hot > 0.8 {
                (Kind::Draugur, 2 + r.u() % 3)
            } else if green && r.chance(0.55) {
                (Kind::Fox, 2 + r.u() % 2)
            } else if official && r.chance(0.6) || r.chance(0.06) {
                (Kind::Robot(Bot::GUARD), 1)
            } else if r.chance(0.1) {
                (Kind::Raider, 2 + r.u() % 2)
            } else if r.chance(0.33) {
                (Kind::Draugur, 1 + r.u() % 3)
            } else {
                continue;
            };
            let c = *r.pick(&spots);
            for _ in 0..count {
                let near: Vec<Vec2> = spots.iter().copied().filter(|p| p.distance(c) < 30.0).collect();
                let p = *r.pick(&near) + Vec2::new(r.range(-2.0, 2.0), r.range(-2.0, 2.0));
                if city.building_at(p).is_none() {
                    add(pop, kind, up(p, city.ground(p)));
                }
            }
        }
    }
    }
    // Whoever belongs to the scenes.
    for s in scenes.iter().filter(|s| ph.owns(s.p)) {
        let mut b = crate::buildings::Built::default();
        if s.folk != Folk::Nobody && s.half > 0 && s.scene != Spot::Stockade {
            crate::details::build(s, city, blast, &mut b);
        }
        for p in b.people {
            if s.folk == Folk::Settlers {
                add(pop, Kind::Survivor(Who::Settler(*settlers)), p);
                *settlers += 1;
            } else if s.p.distance(start) > 60.0 {
                add(pop, Kind::Raider, p);
            }
        }
        if s.p.distance(start) < 60.0 || s.p.distance(church.at(0.0, 25.0)) < 120.0 || s.p.distance(town::centre(city)) < 80.0 || s.p.distance(sites.machine) < 80.0 {
            continue;
        }
        let mut group = |kind: Kind, n: usize, d: f32| {
            for i in 0..n {
                let p = s.p + Vec2::from_angle(s.yaw + i as f32 * 2.3) * d;
                if city.building_at(p).is_none() && city.water(p).is_none() {
                    add(pop, kind, up(p, city.ground(p)));
                }
            }
        };
        match (s.scene, s.who) {
            (Spot::Barricade, Some(Faction::Tollmen)) => group(Kind::Raider, 2, 3.0),
            (Spot::Camp | Spot::Tower, Some(Faction::Tollmen)) => group(Kind::Raider, 1, 2.4),
            (Spot::Shrine, _) => {
                group(Kind::Ember, 2, 2.6);
                if r.chance(0.3) {
                    group(Kind::Haugbui, 1, 6.5);
                }
            }
            (Spot::Stockade, _) => group(Kind::Raider, 4, 3.4),
            (Spot::Hamlet, _) if s.folk == Folk::Nobody && r.chance(0.3) => group(Kind::Draugur, 2, 3.0),
            (Spot::Graves, None) if r.chance(0.12) => group(Kind::Draugur, 2, 3.0),
            _ => {}
        }
    }
}

pub fn populate(city: &City, blast: &Blast, cover: &Cover, church: &Church, sites: &Sites, scenes: &[Placed], start: Vec2) -> Population {
    let mut pop = Population { start, ..default() };
    let mut r = Rng::new(2093);
    let mut id = 1u64 << 42;
    let mut add = |pop: &mut Population, kind: Kind, at: Vec3| {
        id += 1;
        // People are counted apart, so that no monster killed in an old save is one of them.
        let id = if matches!(kind, Kind::Survivor(_)) { id | 1 << 46 } else { id };
        pop.spawns.push(Spawn { id, kind, at });
    };
    let mut settlers = 0;
    let [old, new] = city.phases();
    wild(&old, city, blast, cover, church, sites, scenes, &mut pop, &mut r, &mut settlers, &mut add);
    cover.see(city, &new);
    // Set pieces.
    let harpa = city.buildings.iter().find(|b| b.name.as_deref() == Some("Harpa")).expect("Harpa");
    for o in [Vec2::new(12.0, 6.0), Vec2::new(-20.0, -4.0), Vec2::new(22.0, -14.0)] {
        add(&mut pop, Kind::Robot(Bot::GUARD), up(harpa.centre + o, city.ground(harpa.centre + o) + 0.2));
    }
    let hall = city.place("Austurvöllur");
    for i in 0..5 {
        let p = hall + Vec2::from_angle(i as f32 * 1.26) * 7.0;
        add(&mut pop, Kind::Raider, up(p, city.ground(p)));
    }
    for (w, s, t) in [(Who::Sigrun, 0.0, 48.5), (Who::Bjarki, -6.5, 41.0)] {
        add(&mut pop, Kind::Survivor(w), up(church.at(s, t), church.y));
    }
    for (w, p) in town::people(city) {
        add(&mut pop, Kind::Survivor(w), p);
    }
    let p = blast.zero + Vec2::new(6.0, 4.0);
    add(&mut pop, Kind::Haugbui, up(p, city.ground(p)));
    let p = city.place("Hólavallagarður");
    add(&mut pop, Kind::Haugbui, up(p, city.ground(p)));
    let p = sites.trawler + Vec2::new(5.5, 3.0);
    add(&mut pop, Kind::Survivor(Who::Stella), up(p, city.ground(p)));
    if let Some(s) = scenes.iter().filter(|s| s.scene == Spot::Garden && s.who == Some(Faction::Hill)).min_by(|a, b| a.p.distance(church.front).total_cmp(&b.p.distance(church.front))) {
        let p = s.p + Vec2::from_angle(s.yaw) * 4.3;
        add(&mut pop, Kind::Survivor(Who::Gunnar), up(p, city.ground(p)));
    }
    let p = city.place("Sólfar") + Vec2::new(-9.0, 6.0);
    add(&mut pop, Kind::Survivor(Who::Una), up(p, city.ground(p)));
    add(&mut pop, Kind::Survivor(Who::Isleifur), crate::timemachine::stand(city, sites.machine));
    add(&mut pop, Kind::Survivor(Who::Marteinn), crate::stories::stand(city, sites));
    // The fish factory on Grandi still runs, though nobody brings it any fish.
    for i in 0..4 {
        let p = sites.trawler + Vec2::from_angle(i as f32 * 0.35 + 0.6) * 125.0;
        if city.building_at(p).is_none() && city.water(p).is_none() {
            add(&mut pop, Kind::Robot(Bot::FISH), up(p, city.ground(p)));
        }
    }
    add(&mut pop, Kind::Robot(crate::cellars::WARD), city.cellars[2].mid());
    let p = town::hekla(city);
    add(&mut pop, Kind::Survivor(Who::Hekla), up(p, city.ground(p)));
    wild(&new, city, blast, cover, church, sites, scenes, &mut pop, &mut r, &mut settlers, &mut add);
    for (w, p) in crate::garage::people(city, sites.workshop) {
        add(&mut pop, Kind::Survivor(w), p);
    }
    add(&mut pop, Kind::Survivor(Who::Lulli), crate::stories::lulli(city, blast));
    let p = crate::stories::geiri(city);
    add(&mut pop, Kind::Survivor(Who::Geiri), up(p, city.ground(p)));
    // The rest did other work before.
    for s in &mut pop.spawns {
        if s.kind == Kind::Robot(Bot::GUARD) && s.at.xz().distance(harpa.centre) > 90.0 {
            s.kind = Kind::Robot(if s.at.xz().distance(sites.trawler) < 500.0 { Bot::FISH } else { [Bot::GUARD, Bot::GUARD, Bot::ROAD, Bot::MAIL][s.id as usize % 4] });
        }
    }
    // Afterwards, so that the others keep their numbers in saved games.
    pop.spawns.retain(|s| matches!(s.kind, Kind::Survivor(_)) || s.at.xz().distance(sites.speaker) > 60.0 && s.at.xz().distance(sites.workshop.0) > 60.0);
    crate::herd::place(city, blast, cover, &mut pop);
    info!("{} creatures and people", pop.spawns.len());
    pop
}

/// Bring in whoever lives near the player, and forget those left behind.
pub fn spawn(g: &mut Game) {
    let Game { pop, pl, chunks, city, solids, npcs, mode, log, .. } = g;
    if !chunks.settled {
        return;
    }
    npcs.retain(|n| {
        let mate = if let Kind::Survivor(w) = n.kind { pl.friend(w) } else { None };
        let near = mate.is_some_and(|f| f.follows) || n.pos.distance(pl.pos) < if n.act == Act::Sleep && !n.nap { WAKEFUL + 5.0 } else { 115.0 };
        if !near {
            pop.live.remove(&n.id);
            if n.hp <= 0.0 {
                pop.bury(n);
            }
        }
        near
    });
    crate::herd::fetch(npcs, pl, log);
    let Population { bodies, live, .. } = pop;
    bodies.retain(|b| {
        let near = b.pos.distance(pl.pos) < 95.0;
        if near && live.insert(b.id) {
            npcs.push(Npc { id: b.id, hp: 0.0, ..Npc::posed(b.kind, b.pos, b.yaw, Act::Die, 99.0) });
        }
        !near
    });
    for s in &pop.spawns {
        if s.at.distance(pl.pos) > 95.0 || pop.dead.contains(&s.id) || matches!(s.kind, Kind::Survivor(w) if pl.friend(w).is_some()) || !pop.live.insert(s.id) {
            continue;
        }
        let st = s.kind.stats();
        let p = solids.push_out(s.at.xz(), s.at.y, st.height, st.radius, 0.5);
        let y = solids.floor(city, p, s.at.y + 1.0);
        npcs.push(Npc { id: s.id, hp: st.hp, home: p, wander: p, fresh: true, ..Npc::posed(s.kind, up(p, y), (s.id % 628) as f32 / 100.0, Act::Idle, (s.id % 70) as f32 / 10.0) });
    }
    friends::spawn(npcs, pl, city, solids);
    // Those asleep indoors belong to the block they are in, and are nobody at all until you are almost there.
    for s in chunks.sleepers() {
        if s.at.distance(pl.pos) > WAKEFUL || pop.dead.contains(&s.id) || pop.live.contains(&s.id) || *mode == Mode::Intro {
            continue;
        }
        pop.live.insert(s.id);
        let st = s.kind.stats();
        let p = solids.push_out(s.at.xz(), s.at.y, st.height, st.radius, 0.5);
        npcs.push(Npc { id: s.id, hp: st.hp, home: p, wander: p, ..Npc::posed(s.kind, up(p, solids.floor(city, p, s.at.y + 0.5)), (s.id % 628) as f32 / 100.0, Act::Sleep, 0.0) });
    }
}
/// How near the dormant have to be to exist, and to wake.
const WAKEFUL: f32 = 30.0;
const STIRS: f32 = 6.5;

pub fn think(g: &mut Game) {
    let dt = g.dt;
    let Game { npcs, pl, city, sites, solids, fx, snd, t: now, mode, rig, log, route, chunks, sky, lamp_on, .. } = g;
    let now = *now;
    // Harpa's robots take you for one of the audience.
    let harpa = city.place("Harpa");
    let guest = pl.away && pl.bag.count(Item::Ticket) > 0;
    // Menus pause the world, as in Fallout.
    if !mode.live() {
        return;
    }
    let eye = pl.eye();
    let inside = solids.ceiling(pl.pos.xz(), pl.pos.y + 1.5) < pl.pos.y + 12.0;
    let others: Vec<(u64, Vec2)> = npcs.iter().filter(|n| n.hp > 0.0 && n.act != Act::Sleep).map(|n| (n.id, n.pos.xz())).collect();
    pl.track();
    let foes: Vec<(u64, Vec3, f32)> = npcs.iter().filter(|n| n.hunts && n.hp > 0.0).map(|n| (n.id, n.pos, n.kind.stats().height)).collect();
    pl.hush = (pl.hush - dt).max(0.0);
    let mates: Vec<(u64, Vec3, f32)> = npcs.iter().filter(|n| !n.down && matches!(n.kind, Kind::Survivor(w) if pl.friend(w).is_some())).map(|n| (n.id, n.pos, 1.2)).collect();
    // Those who may be at each other's throats.
    let wild: Vec<(u64, Vec3, Kind)> = npcs.iter().filter(|n| n.id != 0 && n.hp > 0.0 && n.act != Act::Sleep && (n.kind.side().is_some() || n.kind == Kind::Sheep)).map(|n| (n.id, n.pos, n.kind)).collect();
    let w = Surroundings { city, solids, chunks, hour: sky.hour, foul: routine::foul(sky), others: &others, taken: npcs.iter().filter_map(|n| Some((n.id, n.spot?.0))).collect(), now, dt };
    // Whoever has just seen you, and calls the others.
    let mut calls: Vec<(Vec3, Kind)> = vec![];
    let mut blows: Vec<Blow> = vec![];
    if let Some((whole, way)) = route.as_mut().and_then(|r| r.step(city, solids, dt)) {
        let who = route.take().map(|r| r.who);
        if let Some(n) = npcs.iter_mut().find(|n| Some(n.id) == who) {
            (n.route, n.dodge, n.stuck) = (way.into(), 0.0, 0.0);
            n.ask = if whole { 0.5 } else { 6.0 };
        }
    }
    // Number 0 is only posing for a picture.
    for n in npcs.iter_mut().filter(|n| n.id != 0) {
        n.said = (n.said - dt).max(0.0);
        if n.nap && n.hp > 0.0 && n.kind == Kind::Raider {
            // Light sleepers, but not that light.
            let near = pl.dead == 0.0 && n.pos.distance(pl.pos) < if pl.sneak { 3.0 * pl.noticed(true) } else { 7.0 } && solids.sees(city, n.pos + Vec3::Y * 0.4, eye);
            if n.alert == 0.0 && !near {
                n.clock += dt;
                routine::live(n, &w, route);
                continue;
            }
            (n.nap, n.up) = (false, 60.0);
            n.act(Act::Idle);
        }
        if n.act == Act::Sleep && !n.nap && n.hp > 0.0 {
            // Costs next to nothing: one distance, and a look only when that is short.
            let near = inside && !(pl.sneak && pl.perk(Perk::Quiet) > 1) && pl.dead == 0.0 && n.pos.distance(pl.pos) < STIRS * pl.noticed(true) && (n.pos.y - pl.pos.y).abs() < 1.5;
            if !(n.alert > 0.0 || near && solids.sees(city, n.pos + Vec3::Y * 0.4, eye)) {
                continue;
            }
            // `alert` stays as it is, so that it calls out when it sees you.
            n.act(Act::Idle);
        }
        // Those in herds count strides.
        if !n.kind.grazes() || n.hp <= 0.0 {
            n.clock += dt;
        }
        if *mode == Mode::Intro || n.was.0 == Act::Sleep && n.hp > 0.0 && n.act == Act::Idle && n.clock < creatures::WAKING {
            continue;
        }
        let st = n.kind.stats();
        let to = pl.pos - n.pos;
        let flat = to.xz().length();
        if n.hp <= 0.0 {
            if n.act != Act::Die && n.kind.bot().is_none() {
                fx.pool(n.pos, solids.normal(city, n.pos + Vec3::Y * 0.5, Vec3::NEG_Y, solids.ray(city, n.pos + Vec3::Y * 0.5, Vec3::NEG_Y, 1.0).unwrap_or(0.5)).unwrap_or(Vec3::Y));
            }
            n.nap = false;
            n.act(Act::Die);
            if n.fling != Vec3::ZERO {
                // Through the air, then along the ground until it stops.
                n.fling.y -= 9.8 * dt;
                let p = slide(city, solids, n.pos, n.fling.xz() * dt, 0.3, 0.6);
                let (y, floor) = (n.pos.y + n.fling.y * dt, solids.floor(city, p.xz(), p.y + 0.4));
                let low = y <= floor;
                n.pos = p.with_y(y.max(floor));
                if low {
                    n.fling = (n.fling * (-6.0 * dt).exp()).with_y(0.0);
                    if n.fling.length() < 0.3 {
                        n.fling = Vec3::ZERO;
                    }
                }
            }
            continue;
        }
        if n.kind.grazes() {
            if pl.mount() != Some(n.id) {
                crate::herd::graze(n, pl, &wild, &others, city, solids, snd, now, dt);
            }
            continue;
        }
        if let Kind::Survivor(who) = n.kind && !n.foe() {
            if who == Who::Isleifur && rig.t.is_some() {
                continue; // on his way
            }
            let talk = matches!(*mode, Mode::Talk(x, _) if x == who);
            if !talk && let Some(k) = pl.friends.iter().position(|f| f.who == who) {
                let with = pl.friends[k].follows;
                blows.extend(friends::act(n, k, pl, &foes, &others, city, solids, fx, snd, now, dt));
                if with && !pl.friends[k].follows {
                    log.say(format!("{} fer heim.", who.name()));
                }
                continue;
            }
            let guard = matches!(who, Who::Suit(_));
            if talk {
                // Up now, and for a while.
                (n.nap, n.up) = (false, 45.0);
            } else if flat < 4.5 && !n.nap && pl.hush == 0.0 && n.said == 0.0 && *mode == Mode::Play && !guard && pl.dead == 0.0 && solids.sees(city, n.pos + Vec3::Y * 0.9, eye) {
                (pl.hush, n.said) = (routine::HUSH, routine::SAID);
                log.say(format!("{}: {}", who.name(), routine::remark(who, pl, sky, *lamp_on, fastrand(n.dice(now)))));
            }
            if talk || guard {
                n.act(Act::Idle);
                n.wait = 2.0;
                // Guards look out from the door.
                let to = if talk { to } else { up(sites.workshop.1, 0.0) };
                n.face(to.x.atan2(to.z), dt);
            } else if !routine::live(n, &w, route) {
                // Those with a name are easy to find again.
                n.stroll(if matches!(who, Who::Settler(_)) { 7.0 } else { 3.5 }, &others, city, solids, now, dt);
            }
            continue;
        }
        n.cooldown = (n.cooldown - dt).max(0.0);
        if n.alert > n.heed {
            n.seen = pl.pos;
        }
        n.alert = (n.alert - dt).max(0.0);
        n.heed = n.alert;
        let mouth = n.pos + Vec3::Y * st.height * 0.8;
        // Hurt one, and it takes a while to forget.
        let host = guest && matches!(n.kind, Kind::Robot(_)) && n.home.distance(harpa) < 90.0;
        let polite = (host || pl.friends(n.kind)) && n.alert < 7.5;
        if host && polite && flat < 12.0 && solids.sees(city, mouth, eye) && pl.marks.insert(Mark::Welcome) {
            snd.play(Sound::Beep, 0.4);
            log.say("Varðvélmenni: GÓÐA KVÖLDIÐ. SÝNINGIN HEFST AÐ LOKNU HLÉI.");
        }
        let faced = n.alert > 0.0 || to.xz().dot(Vec2::new(n.yaw.sin(), n.yaw.cos())) > 0.0;
        let sees = !polite && pl.dead == 0.0 && flat < st.sight * if n.lame(Limb::Head) { 0.5 } else { 1.0 } * if n.alert > 0.0 { 1.6 } else { 1.0 } * pl.noticed(faced) && solids.sees(city, mouth, eye);
        if sees {
            if n.alert == 0.0 {
                let call = match n.kind {
                    Kind::Robot(_) => Sound::Beep,
                    Kind::Draugur | Kind::Haugbui => Sound::Growl((fastrand(n.dice(now)) * 3.0) as u8 % 3),
                    Kind::Fox => Sound::Yap,
                    Kind::Spider | Kind::Beetle => Sound::Hiss,
                    _ => Sound::Shout,
                };
                snd.from(call, 0.7, 1.0, 70.0, mouth);
                calls.push((n.pos, n.kind));
            }
            // People and robots look for you longer.
            n.alert = n.alert.max(if matches!(n.kind, Kind::Raider | Kind::Ember | Kind::Robot(_)) { 14.0 } else { 7.0 });
            n.seen = pl.pos;
        }
        let hunting = !polite && n.alert > 0.0 && pl.dead == 0.0;
        n.hunts = hunting;
        // Whoever stands nearest is the one it goes for.
        let gap = |p: Vec3| p.xz().distance(n.pos.xz());
        let foe = mates.iter().filter(|m| hunting && gap(m.1) < st.sight && (!sees || gap(m.1) < flat) && solids.sees(city, mouth, m.1 + Vec3::Y * m.2)).min_by(|a, b| gap(a.1).total_cmp(&gap(b.1))).copied();
        // Or whatever else it can't stand, if that is nearer than you.
        let near = if hunting { foe.map_or(flat, |f| gap(f.1)).min(18.0) } else { 18.0 };
        let rival = wild.iter().filter(|o| o.0 != n.id && n.kind.hates(o.2) && gap(o.1) < near.min(st.sight) && (o.1.y - n.pos.y).abs() < 4.0).map(|o| (o.0, o.1, o.2.stats().height * 0.6))
            .min_by(|a, b| gap(a.1).total_cmp(&gap(b.1))).filter(|o| solids.sees(city, mouth, o.1 + Vec3::Y * o.2));
        let foe = rival.or(foe);
        let (to, flat, sees) = foe.map_or((to, flat, sees), |f| (f.1 - n.pos, gap(f.1), true));
        if foe.is_some() && rival.is_none() {
            n.alert = n.alert.max(3.0);
        }
        let reach = if st.shoots > 0.0 { st.shoots } else { 1.9 };
        let in_reach = (hunting || rival.is_some()) && sees && flat < reach && (st.shoots > 0.0 || to.y.abs() < 1.6);
        // Attack: wind up, then strike if the player is still there.
        if n.windup > 0.0 {
            n.windup -= dt;
            n.act(Act::Attack);
            n.yaw = to.x.atan2(to.z);
            if n.windup <= 0.0 {
                n.cooldown = st.delay;
                if let Some((on, p, high)) = foe {
                    let seed = n.dice(now);
                    let shaky = |l| if n.lame(l) { 0.5 } else { 1.0 };
                    let mut hit = flat < reach + 0.5 && to.y.abs() < 1.8;
                    if st.shoots > 0.0 {
                        hit = fastrand(seed) < (0.75 - flat / st.shoots * 0.4) * shaky(Limb::Arm) * shaky(Limb::Head);
                        let miss = Vec3::new(fastrand(seed + 1.0) - 0.5, fastrand(seed + 2.0) * 0.8, fastrand(seed + 3.0) - 0.5) * 2.2;
                        n.fire(p + Vec3::Y * high + if hit { Vec3::ZERO } else { miss }, fx, snd);
                    }
                    if hit {
                        blows.push(Blow { yours: false, on, damage: st.damage, at: p + Vec3::Y * high, dir: to.normalize_or(Vec3::Z) });
                    }
                    continue;
                }
                if st.shoots > 0.0 {
                    let laser = matches!(n.kind, Kind::Robot(b) if b.laser());
                    snd.from(if laser { Sound::Laser } else { Sound::Shot }, 0.6, 1.0, 160.0, mouth);
                    let seed = n.dice(now);
                    // Every part of you behind something is a part it can't hit, moving makes it harder, and changing
                    // course after it took aim harder still.
                    let parts = [1.55, 1.25, 0.95, 0.6, 0.25].map(|y| pl.pos + Vec3::Y * y * pl.tall());
                    let open: Vec<Vec3> = parts.into_iter().filter(|p| solids.sees(city, mouth, *p)).collect();
                    let off = n.aim.distance(pl.pos.xz());
                    let chance = (0.75 - flat / st.shoots * 0.4) * open.len() as f32 / 5.0 * (1.0 - pl.speed.min(7.0) * 0.05) * (-(off / 0.7).powi(2)).exp();
                    let shaky = |l| if n.lame(l) { 0.5 } else { 1.0 };
                    let hit = fastrand(seed) < chance * shaky(Limb::Arm) * shaky(Limb::Head);
                    let miss = Vec3::new(fastrand(seed + 1.0) - 0.5, fastrand(seed + 2.0) * 0.8, fastrand(seed + 3.0) - 0.5) * 2.2;
                    let gun = mouth - Vec3::Y * 0.2 + up(to.xz().normalize_or_zero() * 0.6, 0.0);
                    let mut end = if hit { open[open.len() / 2] } else { eye - Vec3::Y * 0.35 + miss };
                    // What misses you hits the wall or car you are behind.
                    let d = (end - mouth).normalize_or(Vec3::Z);
                    if !hit && let Some(t) = solids.ray(city, mouth, d, 60.0) {
                        end = mouth + d * t;
                        fx.strike(end, solids.normal(city, mouth, d, t).unwrap_or(-d), false);
                    }
                    if laser { fx.laser(gun, end) } else { fx.shot(gun, (end - gun).normalize_or(Vec3::Z), end, 1.3) }
                    if hit {
                        pl.struck(st.damage, fastrand(seed + 4.0), log);
                        pl.hits.push((n.pos.xz(), 1.5));
                        snd.play(Sound::Hurt, 0.6);
                    }
                } else if flat < reach + 0.5 && to.y.abs() < 1.8 {
                    pl.struck(st.damage * if n.lame(Limb::Arm) { 0.5 } else { 1.0 }, fastrand(n.dice(now)), log);
                    pl.hits.push((n.pos.xz(), 1.5));
                    if matches!(n.kind, Kind::Draugur | Kind::Ember | Kind::Haugbui) {
                        pl.rads = (pl.rads + 9.0 * pl.exposed()).min(1000.0);
                    }
                    snd.play(Sound::Hurt, 0.6);
                }
            }
            continue;
        }
        if in_reach {
            n.yaw = to.x.atan2(to.z);
            n.act(Act::Idle);
            if n.cooldown == 0.0 {
                n.windup = 0.45;
                n.aim = pl.pos.xz() + pl.vel * n.windup;
            }
            continue;
        }
        // Walk: after someone, or idly around home.
        let (goal, speed) = if hunting && foe.is_none() && !sees && n.seen.distance(n.pos) < 2.0 && n.route.is_empty() {
            // You were here a moment ago. Have a look around.
            let home = std::mem::replace(&mut n.home, n.seen.xz());
            n.wait = n.wait.min(1.0);
            n.stroll(7.0, &others, city, solids, now, dt);
            n.home = home;
            continue;
        } else if hunting || foe.is_some() {
            (foe.map_or(if sees { pl.pos } else { n.seen }, |f| f.1), st.speed * if n.lame(Limb::Leg) { 0.5 } else { 1.0 })
        } else if n.kind == Kind::Raider && routine::live(n, &w, route) {
            continue;
        } else {
            n.route.clear();
            n.stroll(9.0, &others, city, solids, now, dt);
            continue;
        };
        if n.seek(goal, speed, true, &others, city, solids, route, now, dt) && hunting {
            // Nobody gives up halfway.
            n.alert = n.alert.max(1.0);
            n.heed = n.alert;
        }
    }
    for (at, kind) in calls {
        for n in npcs.iter_mut().filter(|n| n.alert == 0.0 && n.kind.side() == kind.side() && matches!(kind, Kind::Raider | Kind::Ember | Kind::Robot(_)) && n.pos.distance(at) < 18.0) {
            n.alert = 7.0;
        }
    }
    for b in blows {
        let Some(n) = npcs.iter_mut().find(|n| n.id == b.on && n.hp > 0.0 && !n.down) else { continue };
        fx.wound(n.kind, b.at, b.dir);
        if !n.kind.mortal() {
            n.hp -= b.damage;
            if n.hp <= 0.0 {
                (n.hp, n.down, n.windup) = (1.0, true, 0.0);
                log.say(format!("{} liggur og kemst ekki á fætur.", n.kind.name()));
            }
        } else {
            let alert = n.alert;
            n.hurt(b.damage);
            if !b.yours {
                // Nothing to do with you.
                n.alert = alert;
            } else if n.hp <= 0.0 {
                pl.fell(n.kind, log);
            }
        }
    }
}

/// Draw everyone, each in the pose of the moment.
pub fn show(g: &Game, s: &mut Scene, model: &mut dyn FnMut(&'static str, bool) -> usize) {
    let mut bones = vec![];
    for n in &g.npcs {
        bones.clear();
        if n.want == Want::Sleep && let Some((p, yaw)) = n.spot {
            // Something to lie on, laid out for the night.
            s.props.push((model("mattress", p.distance(s.eye) > 12.0), Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), p), Vec3::ONE));
        }
        let name = creatures::pose(n.kind, n.act, n.clock, n.was, n.pace, &mut bones);
        let at = Mat4::from_rotation_translation(Quat::from_rotation_y(n.yaw), n.pos);
        bones.iter_mut().for_each(|b| *b = at * *b);
        let h = n.kind.stats().height;
        let far = n.pos.distance(s.eye) > 14.0;
        if let Some(b) = n.kind.bot() {
            for p in b.parts() {
                s.add(model(p.model, far), n.pos + Vec3::Y * h / 2.0, h, &bones, b.tint());
            }
            if b.lamp() && n.hp > 0.0 {
                let ahead = Quat::from_rotation_y(n.yaw) * Vec3::Z;
                s.lights.push(crate::gfx::Light { at: n.pos + Vec3::Y * 1.7 + ahead * 0.6, color: srgb(1.0, 0.95, 0.8) * 14.0, range: 14.0, torch: false });
            }
            continue;
        }
        let mid = n.pos + Vec3::Y * h / 2.0;
        let name = if n.kind == Kind::Raider { ["raider", "raider_b", "raider_c"][(n.id ^ n.id >> 7) as usize % 3] } else { name };
        let tint = if n.kind.grazes() { crate::beasts::coat(n.kind, n.id) } else { Vec3::ONE };
        s.add(model(name, far), mid, h, &bones, tint);
        if let Kind::Survivor(who) = n.kind && !far {
            let speaking = n.said > 0.0 || matches!(g.mode, Mode::Talk(w, _) if w == who);
            let first = s.mats.len() - bones.len();
            creatures::animate_face(&mut s.mats[first..], n.act, n.clock, n.id, speaking);
        }
        // Settlers dress from the same few chests, in cloth more or less washed out.
        if let Kind::Survivor(Who::Settler(k)) = n.kind {
            let k = k as usize;
            let tint = [Vec3::ONE, Vec3::new(0.75, 0.85, 1.0), Vec3::new(1.1, 0.95, 0.75), Vec3::splat(0.65), Vec3::new(0.8, 1.05, 0.8)][(k / 8 + k) % 5];
            s.add(model(creatures::OUTFITS[(k * 3 + k / 8) % 8], far), mid, h, &bones, tint);
        }
    }
}
