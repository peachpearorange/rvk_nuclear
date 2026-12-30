//! First-person player: movement, health, radiation, weapons and interaction.
use crate::doors::{self, Latch};
use crate::Game;
use crate::blast::Blast;
use crate::body::Limb;
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::gfx::{Light, Scene};
use crate::input::Key;
use crate::items::*;
use crate::computers::DISKS;
use crate::notes::NOTES;
use crate::npc::*;
use crate::perks::Perk;
use crate::prelude::*;
use crate::quest::Mark;
use crate::sound::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const EYE: f32 = 1.65;
pub const HEIGHT: f32 = 1.75;
/// How much lower the eyes are when sneaking.
const CROUCH: f32 = 0.6;
pub const RADIUS: f32 = 0.3;

pub struct Player {
    pub pos: Vec3,
    pub vy: f32,
    pub grounded: bool,
    pub sneak: bool,
    /// Health is so low that `Perk::Anomaly` has gone off.
    pub burst: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub hp: f32,
    /// 0..1000. Every ten rads take one hundredth off maximum health; 1000 kills.
    pub rads: f32,
    pub rad_rate: f32,
    pub ap: f32,
    /// Out of breath: no sprinting until Shift is let go.
    pub spent: bool,
    pub bag: Bag,
    /// Floppy disks, by number.
    pub disks: BTreeSet<usize>,
    /// What has happened in the smaller stories.
    pub marks: BTreeSet<Mark>,
    /// Experience, and the perks it has paid for.
    pub xp: u32,
    pub perks: BTreeMap<Perk, u8>,
    /// Drugs at work and the seconds they have left, and those you can't do without.
    pub drugs: BTreeMap<Item, f32>,
    /// Those who come along or wait for you.
    pub friends: Vec<crate::friends::Friend>,
    /// The way you came.
    pub trail: Vec<Vec3>,
    /// The robot on the drawing board.
    pub plan: crate::robots::Bot,
    pub hooked: BTreeSet<Item>,
    /// Damage to each limb.
    pub limbs: [f32; 3],
    pub needs: crate::body::Needs,
    pub weapon: Item,
    /// Has the armour on.
    pub worn: bool,
    /// Clothes you have on, and what has been done to your weapons.
    pub wear: BTreeSet<Item>,
    pub mods: BTreeSet<(Item, crate::gear::Mod)>,
    pub clip: HashMap<Item, u32>,
    pub cooldown: f32,
    pub reload: f32,
    /// The weapon is put away, and how far down it is, 0 to 1.
    pub away: bool,
    pub low: f32,
    /// How long R has been held, until it has done something.
    held: Option<f32>,
    /// What you ate that still has to do its work: health and rads.
    pub meal: (f32, f32),
    /// Health a med kit has yet to give.
    pub mend: f32,
    pub safe: Vec3,
    pub dead: f32,
    /// How far the last shot has thrown the gun up, radians.
    pub kick: f32,
    /// Metres a second over the ground.
    pub speed: f32,
    /// How well you are lit, 0 to 1.
    pub lit: f32,
    /// A foot has just come down, this hard. And whether it was the left one.
    pub trod: Option<f32>,
    pub left: bool,
    /// Until anyone says something to you in passing.
    pub hush: f32,
    /// Half a turn for every step taken.
    stride: f32,
    /// Knees giving when you jump and land: height and speed.
    knees: Vec2,
    /// The way you are going, metres a second.
    pub vel: Vec2,
    /// How far the eyes lag behind the feet after a step up or down.
    pub step: f32,
    pub climb: Option<Climb>,
    /// Where recent attacks came from, and how long to show it.
    pub hits: Vec<(Vec2, f32)>,
    /// What is left of having the eyes shut and opening them, seconds.
    pub blink: f32,
    /// Your horse, wherever it is, and whether you are on it.
    pub horse: Option<crate::herd::Steed>,
    pub riding: bool,
    /// Height of your eyes on it, seconds it bolts for, and damage it has taken for you.
    pub seat: f32,
    pub bolt: f32,
    pub spared: f32,
}
/// On the way up something: over the edge, then down to where you will stand.
pub struct Climb {
    from: Vec3,
    over: Vec3,
    to: Vec3,
    /// 0 to 1.
    t: f32,
    long: f32,
}
/// The last part of a blink; the eyes stay shut for a while before it.
pub const OPENING: f32 = 0.5;
pub const BLINK: f32 = 1.3;
impl Player {
    /// How far the eyelids are down, 0 to 1.
    pub fn shut(&self) -> f32 {
        let s = (self.blink / OPENING).max(1.0 - self.dead / 0.4 - if self.dead == 0.0 { 1.0 } else { 0.0 }).clamp(0.0, 1.0);
        s * s * (3.0 - 2.0 * s)
    }
    /// Maximum health without radiation, hunger or infection.
    pub fn whole(&self) -> f32 {
        100.0 + 20.0 * self.perk(Perk::Life) as f32 + if self.on(Item::Steroids) { 50.0 } else { 0.0 }
    }
    pub fn max_hp(&self) -> f32 {
        self.whole() * (1.0 - self.rads / 1000.0) * self.needs.vigour()
    }
    pub fn eye(&self) -> Vec3 {
        if self.riding {
            return self.pos + Vec3::Y * (self.seat + self.step);
        }
        self.pos + Vec3::Y * (EYE * self.tall() + self.bob() + self.knees.x + self.step)
    }
    /// Share of your height that is up.
    pub fn tall(&self) -> f32 {
        if self.riding { self.seat / EYE } else if self.sneak { 1.0 - CROUCH / EYE } else { 1.0 }
    }
    /// The head dips with every step: more, the faster you go.
    fn bob(&self) -> f32 {
        (self.stride * 2.0).cos() * 0.045 * (self.speed / 6.8).powi(2)
    }
    /// Look round with the mouse.
    pub fn glance(&mut self, keys: &crate::input::Input) {
        let zoom = if keys.button[1] { 0.5 } else { 1.0 };
        self.yaw -= keys.mouse.x * 0.0022 * zoom;
        self.pitch = (self.pitch - keys.mouse.y * 0.0022 * zoom).clamp(-1.54, 1.54);
    }
    pub fn look(&self) -> Vec3 {
        self.turn() * Vec3::NEG_Z
    }
    pub fn turn(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, (self.pitch + self.kick).min(1.55), 0.0)
    }
    /// What time does to med kits, food, drugs and needs.
    pub fn live(&mut self, dt: f32, log: &mut Log) {
        if self.meal.0 > 0.0 {
            let part = (DIGEST * dt / self.meal.0).min(1.0);
            let (h, r) = (self.meal.0 * part, self.meal.1 * part);
            self.hp = (self.hp + h).min(self.max_hp());
            self.rads = (self.rads + r).min(1000.0);
            self.meal = (self.meal.0 - h, self.meal.1 - r);
        }
        let h = (MEND * dt).min(self.mend);
        self.mend -= h;
        self.hp = (self.hp + h).min(self.max_hp());
        self.sober(dt);
        self.needs.pass(dt / crate::weather::HOUR, log);
    }
    pub fn drink(&mut self, rads: f32) {
        self.needs.drink = 0.0;
        self.rads = (self.rads + rads).min(1000.0);
    }
    pub fn hurt(&mut self, dmg: f32) {
        self.hp -= dmg * self.soft();
    }
    pub fn new(city: &City) -> Player {
    // You crawl out by Landakot church, a kilometre from the survivors on the hill.
    let b = city.buildings.iter().find(|b| b.name.as_deref() == Some("Landakotskirkja")).expect("start");
    let p = b.centre + Vec2::new(4.0, 34.0);
    let pos = up(p, city.ground(p) + 0.1);
    let mut bag = Bag::default();
    for (i, n) in [(Item::Crowbar, 1), (Item::Pistol, 1), (Item::PistolAmmo, 24), (Item::Grenade, 2), (Item::MedKit, 1), (Item::RadFlush, 1)] {
        bag.add(i, n);
    }
        Player {
            pos, vy: 0.0, grounded: true, sneak: false, burst: false, yaw: -1.2, pitch: 0.0, hp: 100.0, rads: 0.0, rad_rate: 0.0, ap: 100.0, spent: false, bag, disks: default(), marks: default(), xp: 0, perks: default(), drugs: default(), friends: vec![], trail: vec![], plan: crate::robots::Bot::PLAIN, hooked: default(), limbs: [0.0; 3], needs: default(),
            weapon: Item::Pistol, worn: false, wear: default(), mods: default(), clip: HashMap::from([(Item::Pistol, 12)]), cooldown: 0.0, reload: 0.0, away: false, low: 0.0, held: None, meal: (0.0, 0.0), mend: 0.0, safe: pos, dead: 0.0, kick: 0.0, speed: 0.0, lit: 1.0, trod: None, left: false, hush: 5.0, stride: 0.0, knees: Vec2::ZERO, vel: Vec2::ZERO, step: 0.0, climb: None, hits: vec![], blink: 0.0, horse: None, riding: false, seat: 0.0, bolt: 0.0, spared: 0.0,
        }
    }
}

/// What the keyboard is currently talking to.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Play,
    Items,
    Map,
    Perks,
    Quests,
    Craft,
    Cook,
    Robots,
    Trade(Who),
    /// Loot this body, or eat it?
    Corpse(u64),
    Talk(Who, u32),
    Note(usize),
    /// A page on a screen, and the disk still in the drive: which, and its id.
    Computer(usize, Option<(usize, u64)>),
    Disk(usize),
    Intro,
    /// How long to wait or sleep, and the waiting itself.
    Rest,
    /// Continue or start again, when there is a saved game.
    Start,
}
impl Mode {
    /// Does the world go on? Only full-screen menus and the console stop it.
    pub fn live(self) -> bool {
        matches!(self, Mode::Play | Mode::Talk(..) | Mode::Intro)
    }
}
/// Health a second from food.
pub const DIGEST: f32 = 1.0;
/// And from a med kit.
pub const MEND: f32 = 6.0;

/// Thing under the crosshair.
#[derive(Default, Clone)]
pub struct Target {
    pub prompt: String,
    /// Id of the container or body looked at.
    pub loot: Option<u64>,
    pub what: Option<Hovered>,
    /// Health of the enemy aimed at, and what it began with, for those who can tell.
    pub health: Option<(f32, f32)>,
}
#[derive(Clone)]
pub enum Hovered {
    /// Water you can drink.
    Lake,
    Prop(Prop),
    Corpse(Kind),
    /// A body you could also eat.
    Meal(u64),
    Person(Who),
    /// A companion who can't get up alone.
    Fallen(u64),
    /// One that you know how to switch off.
    Robot(u64),
    Horse(u64),
}

/// Messages in the corner of the screen.
#[derive(Default)]
pub struct Log(pub Vec<(String, f32)>);
impl Log {
    pub fn say(&mut self, s: impl Into<String>) {
        self.0.push((s.into(), 5.0));
        if self.0.len() > 6 {
            self.0.remove(0);
        }
    }
}

/// Slide a standing body along walls, stepping up onto low things. Returns the new feet position.
pub fn slide(city: &City, solids: &Solids, mut pos: Vec3, delta: Vec2, radius: f32, height: f32) -> Vec3 {
    let n = (delta.length() / 0.2).ceil().max(1.0) as i32;
    for _ in 0..n {
        let p = solids.push_out(pos.xz() + delta / n as f32, pos.y, height, radius, 0.5);
        // Too steep or too tall a step: stay put.
        if city.ground(p) > pos.y + 0.6 {
            break;
        }
        // Head or chest against the edge of a floor or the underside of stairs.
        let hits = |q: Vec2| solids.slab(q, pos.y + 0.55, pos.y + height);
        if hits(p + delta.normalize_or_zero() * radius) && !hits(pos.xz()) {
            break;
        }
        (pos.x, pos.z) = (p.x, p.y);
        let f = solids.floor(city, p, pos.y + 0.5);
        if f > pos.y {
            pos.y = f;
        }
    }
    pos
}

/// What there is to climb in this direction, no higher than `most`: the edge to get over, and where to stand afterwards.
fn ledge(city: &City, solids: &Solids, pos: Vec3, dir: Vec2, most: f32) -> Option<(Vec3, Vec3)> {
    let fits = |p: Vec2, y: f32, tall: f32, wide: f32| solids.push_out(p, y, tall, wide, 0.2).distance(p) < 0.02 && !solids.slab(p, y + 0.2, y + tall) && city.ground(p) < y + 0.2;
    let (q, h) = [0.4, 0.55, 0.7, 0.85].into_iter().map(|d| pos.xz() + dir * d).map(|q| (q, solids.floor(city, q, pos.y + most))).find(|(_, h)| *h > pos.y + 0.5)?;
    if solids.slab(pos.xz(), pos.y + HEIGHT, h + 1.0) {
        return None;
    }
    let over = up(q, h);
    // Something wide enough to stand on.
    let deep = q + dir * 0.35;
    let y = solids.floor(city, deep, h + 0.3);
    if (y - h).abs() < 0.3 && fits(deep, y, HEIGHT, RADIUS - 0.05) {
        return Some((over, up(deep, y)));
    }
    // A low wall or a window: through to the other side.
    if fits(q, h, 1.0, 0.2) {
        for d in [0.6, 0.8, 1.0] {
            let p = q + dir * d;
            let y = solids.floor(city, p, h + 0.2);
            if h - y < 2.5 && fits(p, y, HEIGHT, RADIUS - 0.02) {
                return Some((over, up(p, y)));
            }
        }
    }
    fits(q, h, HEIGHT, 0.2).then_some((over, over))
}

pub fn walk(g: &mut Game) {
    let dt = g.dt;
    let Game { pl, city, solids, chunks, mode, input: keys, ready, log, .. } = g;
    // Wait for the ground to exist before falling onto it.
    *ready |= chunks.settled;
    if pl.dead > 0.0 || !*ready || *mode == Mode::Intro {
        return;
    }
    if pl.riding {
        return crate::herd::ride(g);
    }
    if let Some(c) = &mut pl.climb {
        // Up, then forward over the edge.
        c.t += dt / c.long;
        let (rise, on) = ((c.t / 0.6).min(1.0), ((c.t - 0.5) / 0.5).clamp(0.0, 1.0));
        let p = if on < 0.5 { c.from.lerp(c.over, on * 2.0) } else { c.over.lerp(c.to, on * 2.0 - 1.0) };
        pl.pos = if on < 0.5 { p.with_y(c.from.y + (c.over.y - c.from.y) * rise * rise * (3.0 - 2.0 * rise)) } else { p };
        if c.t >= 1.0 {
            pl.pos = c.to;
            pl.climb = None;
        }
        (pl.vy, pl.grounded, pl.speed, pl.vel) = (0.0, true, 0.0, Vec2::ZERO);
        return;
    }
    let mut dir = Vec2::ZERO;
    let mut run = false;
    if *mode == Mode::Play {
        pl.glance(keys);
        let (f, r) = (Vec2::new(-pl.yaw.sin(), -pl.yaw.cos()), Vec2::new(pl.yaw.cos(), -pl.yaw.sin()));
        for (k, d) in [(Key::KeyW, f), (Key::KeyS, -f), (Key::KeyD, r), (Key::KeyA, -r)] {
            if keys.pressed(k) {
                dir += d;
            }
        }
        pl.spent = keys.pressed(Key::ShiftLeft) && (pl.spent || pl.ap <= 0.0);
        if keys.just_pressed(Key::KeyC) {
            pl.sneak = !pl.sneak;
            pl.step += if pl.sneak { CROUCH } else { -CROUCH };
        }
        run = keys.pressed(Key::ShiftLeft) && !pl.sneak && dir != Vec2::ZERO && !pl.spent && !pl.lame(Limb::Leg);
        if keys.just_pressed(Key::Space) && pl.grounded && let Some((over, to)) = (dir != Vec2::ZERO).then(|| [2.1, pl.climbs()].into_iter().find_map(|h| ledge(city, solids, pl.pos, dir.normalize(), h))).flatten() {
            pl.climb = Some(Climb { from: pl.pos, over, to, t: 0.0, long: 0.45 + 0.3 * (over.y - pl.pos.y) });
            return;
        }
        if keys.just_pressed(Key::Space) && pl.grounded {
            pl.vy = 4.8;
            pl.knees.y = -0.7;
            pl.grounded = false;
        }
    }
    let wet = city.water(pl.pos.xz()).is_some_and(|w| pl.pos.y < w - 0.6);
    let speed = if run { 6.8 } else if pl.sneak && pl.perk(Perk::Quiet) < 3 { 2.1 } else { 4.2 } * if wet && pl.perk(Perk::Seal) == 0 { 0.5 } else { 1.0 } * if pl.load() > pl.carry() { 0.45 } else { 1.0 };
    let speed = speed * if pl.lame(Limb::Leg) { 0.7 } else { 1.0 } * if pl.perk(Perk::Light) > 0 && !pl.armoured() { 1.1 } else { 1.0 } * pl.clothes().map(|w| w.speed).product::<f32>() * pl.high(Item::Cocaine, 1.2, 0.9);
    // Slower uphill.
    let dir = dir.normalize_or_zero();
    let rise = if pl.grounded { ((solids.floor(city, pl.pos.xz() + dir * 0.5, pl.pos.y + 0.6) - pl.pos.y) / 0.5).clamp(0.0, 1.0) } else { 0.0 };
    let speed = speed / (1.0 + 1.3 * rise);
    pl.ap = (pl.ap + if run { -11.0 * pl.high(Item::Steam, 1.0, 2.0) / (1.0 + 0.5 * pl.perk(Perk::Stamina) as f32) } else { 14.0 * pl.high(Item::Cocaine, 2.0, 0.5) * if pl.needs.thirsty() { 0.5 } else { 1.0 } } * dt).clamp(0.0, 100.0);
    let was = pl.pos.y;
    let due = if pl.grounded { was } else { was + (pl.vy - 14.0 * dt) * dt };
    let mut p = slide(city, solids, pl.pos, dir * speed * dt, RADIUS, HEIGHT);
    (p.x, p.z) = solids.stop(p.xz(), p.y, HEIGHT, RADIUS).into();
    // Stay on the map.
    let all = city.all();
    (p.x, p.z) = p.xz().clamp(all.lo + 25.0, all.hi - 25.0).into();
    if p.y > was && pl.vy < 0.0 {
        pl.vy = 0.0;
    }
    pl.vy -= 14.0 * dt;
    let mut y = p.y + pl.vy * dt;
    let floor = solids.floor(city, p.xz(), p.y + 0.5).max(city.water(p.xz()).map_or(f32::MIN, |w| w - 1.2)); // you float
    if pl.vy > 0.0 {
        let c = solids.ceiling(p.xz(), p.y + HEIGHT - 0.2);
        if y + HEIGHT > c {
            y = c - HEIGHT;
            pl.vy = 0.0;
        }
    }
    let snap = if pl.grounded { 0.35 } else { 0.0 };
    if y <= floor + if pl.vy <= 0.0 { snap } else { 0.0 } {
        if pl.vy < -11.0 && pl.perk(Perk::Cat) == 0 {
            let v = -pl.vy - 11.0;
            pl.wound(Limb::Leg, v * v * 2.0, log);
            pl.hurt(v * v * 2.0);
        }
        if !pl.grounded {
            pl.knees.y += pl.vy.max(-9.0) * 0.3;
            pl.trod = (pl.vy < -2.0).then_some(0.35);
        }
        y = floor;
        pl.vy = 0.0;
        pl.grounded = true;
    } else {
        pl.grounded = false;
    }
    p.y = y;
    let gone = if pl.grounded { p.xz().distance(pl.pos.xz()) } else { 0.0 };
    // The feet jump up a step at once; the eyes follow.
    let jolt = y - due;
    if jolt.abs() > gone * 1.2 + 0.02 {
        pl.step = (pl.step - jolt).clamp(-0.6, 0.6);
    }
    pl.step *= (-dt * 9.0).exp();
    pl.vel = (p.xz() - pl.pos.xz()) / dt.max(1e-4);
    pl.speed += (gone / dt.max(1e-4) - pl.speed) * (dt * 10.0).min(1.0);
    // The foot is down when the head is lowest.
    let foot = |s: f32| (s / std::f32::consts::PI + 0.5).floor();
    let was = foot(pl.stride);
    pl.stride += gone / if run { 2.1 } else { 1.5 } * std::f32::consts::PI;
    if foot(pl.stride) > was {
        pl.trod = Some(crate::traces::tread(pl.speed, pl.sneak));
    }
    for _ in 0..4 {
        pl.knees.y -= (pl.knees.x * 170.0 + pl.knees.y * 20.0) * dt / 4.0;
        pl.knees.x += pl.knees.y * dt / 4.0;
    }
    pl.pos = p;
}

/// Rads a second from wading.
const WATER: f32 = 4.0;
/// Rads from drinking out of a lake.
pub const LAKE: f32 = 25.0;
/// Radiation at a point, including shelter from being indoors.
pub fn rads_at(pos: Vec3, city: &City, blast: &Blast, solids: &Solids) -> f32 {
    let mut r = blast.rads(pos.xz());
    if solids.ceiling(pos.xz(), pos.y + 1.5) < pos.y + 12.0 {
        r *= 0.4;
    }
    if city.water(pos.xz()).is_some_and(|w| pos.y < w - 0.2) {
        r += WATER;
    }
    r
}

pub fn radiation(g: &mut Game) {
    let dt = g.dt;
    let Game { pl, city, blast, solids, chunks, snd, tick, mode, t, sky, .. } = g;
    let mut r = rads_at(pl.pos, city, blast, solids);
    if pl.perk(Perk::Seal) > 0 && city.water(pl.pos.xz()).is_some_and(|w| pl.pos.y < w - 0.2) {
        r -= WATER;
    }
    if solids.ceiling(pl.pos.xz(), pl.pos.y + 1.5) > pl.pos.y + 12.0 {
        r += sky.rads();
    }
    for p in &chunks.props {
        if p.kind == PropKind::RadBarrel {
            r += 7.0 * (1.0 - p.pos.distance(pl.pos) / 4.5).max(0.0);
        }
    }
    pl.rad_rate = r * pl.exposed();
    if pl.dead > 0.0 || !mode.live() || *mode == Mode::Intro {
        return;
    }
    pl.rads = (pl.rads + pl.rad_rate * dt).min(1000.0);
    if pl.perk(Perk::Glow) > 0 {
        pl.hp += r * 0.5 * dt;
    }
    // Geiger counter: random clicks, busier with dose.
    *tick -= dt * r;
    if *tick < 0.0 && r > 0.0 {
        *tick = -(1.0 - fastrand(*t)).max(0.01).ln() * 0.35;
        snd.play(Sound::Click, 0.35);
    }
}
/// Cheap per-frame randomness, for things that needn't be repeatable.
pub fn fastrand(t: f32) -> f32 {
    Rng(t.to_bits() as u64 * 7919).f()
}

pub fn health(g: &mut Game) {
    let dt = g.dt;
    if g.pl.dead > 0.0 && g.pl.dead <= dt && let Some(s) = g.save.clone() {
        return crate::save::load(g, s);
    }
    let Game { pl, mode, log, church, hurt, ready, .. } = g;
    for l in &mut log.0 {
        l.1 -= dt;
    }
    log.0.retain(|l| l.1 > 0.0);
    pl.hits.iter_mut().for_each(|h| h.1 -= dt);
    pl.hits.retain(|h| h.1 > 0.0);
    // The eyes stay shut until there is something to see.
    if *ready || pl.blink > OPENING {
        pl.blink = (pl.blink - dt).max(0.0);
    }
    // Flash red when hit.
    if pl.hp < hurt.0 - 1.0 {
        hurt.1 = 0.25;
    }
    *hurt = (pl.hp, (hurt.1 - dt).max(0.0));
    if pl.pos.xz().distance(church.at(0.0, 30.0)) < 15.0 {
        pl.safe = up(church.at(0.0, 14.0), church.y);
    }
    if pl.dead > 0.0 {
        pl.dead -= dt;
        if pl.dead <= 0.0 {
            // Someone drags you home.
            pl.dead = 0.0;
            pl.blink = OPENING;
            pl.pos = pl.safe;
            pl.rads = pl.rads.min(300.0);
            pl.needs = default();
            pl.hp = pl.max_hp() * 0.6;
            pl.limbs = [0.0; 3];
            log.say("Þú rankar við þér á kunnuglegum stað.");
        }
        return;
    }
    if mode.live() && *mode != Mode::Intro {
        pl.live(dt, log);
    }
    pl.hp = pl.hp.min(pl.max_hp());
    if pl.hp <= 0.0 {
        pl.hp = 0.0;
        pl.dead = 4.0;
        (pl.meal, pl.mend) = ((0.0, 0.0), 0.0);
        pl.climb = None;
        pl.sneak = false;
        pl.riding = false;
        *mode = Mode::Play;
    }
}

/// Find what the crosshair is on.
pub fn target(g: &mut Game) {
    let Game { pl, mode, chunks, npcs, city, solids, target, search, eaten, .. } = g;
    *target = Target::default();
    if *mode != Mode::Play || pl.dead > 0.0 {
        return;
    }
    let (o, d) = (pl.eye(), pl.look());
    if pl.perk(Perk::Anatomy) > 0 {
        let hit = npcs.iter().filter(|n| n.hp > 0.0 && n.act != Act::Sleep && n.kind.mortal() && pl.mount() != Some(n.id)).filter_map(|n| Some((n.ray(o, d, 0.0)?.0, n))).min_by(|a, b| a.0.total_cmp(&b.0));
        target.health = hit.filter(|(t, _)| *t < 100.0 && solids.ray(city, o, d, *t).is_none()).map(|(_, n)| (n.hp, n.kind.stats().hp));
    }
    let mut best = f32::MAX;
    let mut test = |c: Vec3, r: f32, reach: f32| {
        let along = (c - o).dot(d);
        let off = (c - o - d * along).length();
        if along < 0.0 || along > reach || off > r || off / r + along * 0.2 > best || !solids.sees(city, o, o + (c - o) * (1.0 - r.min(0.8) / (c - o).length()).max(0.1)) {
            return false;
        }
        best = off / r + along * 0.2;
        true
    };
    for p in &chunks.props {
        let (c, r) = match p.kind {
            PropKind::Item(_) | PropKind::Note(_) | PropKind::Disk(_) => (p.pos + Vec3::Y * 0.1, 0.3),
            PropKind::Computer(..) => (p.pos + Vec3::Y * 0.2, 0.35),
            PropKind::Container | PropKind::Bench | PropKind::RobotBench | PropKind::Bed => (p.pos + Vec3::Y * 0.4, 0.65),
            PropKind::Door(_) => (p.leaf(), 0.6),
            PropKind::Scenery if p.model == "fire_pit" => (p.pos + Vec3::Y * 0.1, 0.6),
            _ => continue,
        };
        if p.pos.distance_squared(pl.pos) < 14.0 && test(c, r, 2.9) {
            target.prompt = match p.kind {
                PropKind::Item(i) => format!("E) TAKA\n{}", i.def().name),
                PropKind::Note(n) => format!("E) LESA\n{}", NOTES[n].title),
                PropKind::Computer(..) => "E) LESA\nTölva".into(),
                PropKind::Disk(n) => format!("E) TAKA\nDisklingur: {}", DISKS[n].title),
                PropKind::Door(_) if doors::stuck(p, pl.pos) => "LÆST\nHurð".into(),
                PropKind::Door(l) => format!("E) {}\nHurð", if l == Latch::Open { "LOKA" } else { "OPNA" }),
                PropKind::Bench => "E) NOTA\nVinnubekkur".into(),
                PropKind::RobotBench => "E) NOTA\nVélmennabekkur".into(),
                PropKind::Bed => format!("E) SOFA OG VISTA\n{}", if p.model == "bed" { "Rúm" } else { "Dýna" }),
                PropKind::Scenery => "E) ELDA\nVarðeldur".into(),
                _ => container_name(p.model).into(),
            };
            target.loot = (p.kind == PropKind::Container).then_some(p.id);
            target.what = Some(Hovered::Prop(p.clone()));
        }
    }
    for n in npcs.iter() {
        if n.hp <= 0.0 && test(n.pos + Vec3::Y * 0.3, 0.8, 3.0) {
            if pl.sneak && pl.perk(Perk::Cannibal) > 0 && n.kind.human() && !eaten.contains(&n.id) && *search != Some(n.id) {
                target.prompt = format!("E) {}", n.kind.name());
                target.loot = None;
                target.what = Some(Hovered::Meal(n.id));
                continue;
            }
            target.prompt = n.kind.name().into();
            target.loot = Some(n.id);
            target.what = Some(Hovered::Corpse(n.kind));
        } else if n.down && test(n.pos + Vec3::Y * 0.3, 0.8, 3.0) {
            target.prompt = format!("E) HJÁLPA Á FÆTUR\n{}", n.kind.name());
            target.loot = None;
            target.what = Some(Hovered::Fallen(n.id));
        } else if let Kind::Survivor(w) = n.kind
            && !n.down
            && !n.foe()
            && test(n.pos + Vec3::Y * match n.act { Act::Sleep => 0.25, Act::Sit => 0.6, _ => 1.3 }, 0.6, 3.5)
        {
            target.prompt = format!("E) {}\n{}", if n.nap { "VEKJA" } else { "TALA" }, w.name());
            target.loot = None;
            target.what = Some(Hovered::Person(w));
        } else if matches!(n.kind, Kind::Robot(_)) && n.hp > 0.0 && pl.perk(Perk::Robots) > 0 && test(n.pos + Vec3::Y * 1.2, 0.6, 3.0) {
            target.prompt = format!("E) SLÖKKVA\n{}", n.kind.name());
            target.loot = None;
            target.what = Some(Hovered::Robot(n.id));
        } else if n.kind == Kind::Horse && n.hp > 0.0 && !pl.riding && test(n.pos + Vec3::Y * 1.2, 1.0, 3.0) {
            target.prompt = "E) STÍGA Á BAK\nHestur".into();
            target.loot = None;
            target.what = Some(Hovered::Horse(n.id));
        }
    }
    // Fresh water within reach, not the sea.
    if target.what.is_none() && let Some(w) = city.lake(o.xz() + d.xz()).and(city.water(o.xz() + d.xz())) {
        let t = (w - o.y) / d.y;
        if t > 0.0 && t < 3.0 && city.water((o + d * t).xz()) == Some(w) && solids.ray(city, o, d, t - 0.05).is_none() {
            target.prompt = if pl.bag.count(Item::EmptyBottle) > 0 { "E) FYLLA FLÖSKUR\nVatn".into() } else { format!("E) DREKKA\nVatn  +{LAKE:.0} RAD") };
            target.what = Some(Hovered::Lake);
        }
    }
}
fn container_name(m: &str) -> &'static str {
    match m {
        "tool_chest" => "Verkfærakista",
        "military_crate" => "Herkassi",
        "crate" => "Trékassi",
        "bin" => "Ruslatunna",
        "cabinet" => "Skápur",
        "desk" => "Skrifborð",
        "stove" => "Eldavél",
        "fridge" => "Ísskápur",
        "wardrobe" => "Fataskápur",
        "drawers" => "Kommóða",
        "shop_counter" => "Afgreiðsluborð",
        "bar_counter" => "Barborð",
        "drinks_cooler" => "Gosskápur",
        "filing_cabinet" => "Skjalaskápur",
        _ => "Hirsla",
    }
}

/// Loot a body, or eat it.
pub const CORPSE: [&str; 2] = ["LEITA Á LÍKINU", "ÉTA LÍKIÐ"];
pub fn feast(g: &mut Game, id: u64) {
    if g.cur == 0 {
        g.search = Some(id);
    } else {
        g.eaten.insert(id);
        g.pl.needs.food = 0.0;
        g.pl.hp = (g.pl.hp + 25.0).min(g.pl.max_hp());
        g.snd.play(Sound::Hit, 0.4);
    }
    g.mode = Mode::Play;
}

pub fn interact(g: &mut Game) {
    if g.mode == Mode::Play && g.input.just_pressed(Key::KeyE) && let Some(Hovered::Prop(bed)) = g.target.what.clone() && bed.kind == PropKind::Bed {
        return crate::rest::sleep(g, bed);
    }
    if g.mode == Mode::Play && g.input.just_pressed(Key::KeyE) {
        match g.target.what {
            Some(Hovered::Horse(id)) => return crate::herd::mount(g, id),
            None if g.pl.riding => return crate::herd::dismount(g),
            _ => {}
        }
    }
    let Game { input: keys, pl, mode, target, boxes, chunks, solids, log, snd, cur, looting, busy, npcs, search, desk, .. } = g;
    if *mode == Mode::Play && *search != target.loot {
        *search = None;
    }
    // What is in a container shows as soon as you look at it.
    if *looting != target.loot {
        *looting = target.loot;
        *cur = 0;
    }
    if let Some(id) = target.loot {
        // What he had not sold yet is on him.
        if let Some(Hovered::Corpse(Kind::Survivor(Who::Lulli))) = target.what && let Some(b) = boxes.remove(&crate::trade::till(Who::Lulli)) {
            boxes.insert(id, b);
        }
        let b = boxes.entry(id).or_insert_with(|| match &target.what {
            Some(Hovered::Corpse(k)) => k.loot(&mut Rng::new(id)),
            Some(Hovered::Prop(p)) => {
                let r = &mut Rng::new(id);
                let mut b = loot_bag(&p.usage, r);
                for _ in 0..pl.perk(Perk::Finder) {
                    let i = loot_item(&p.usage, r);
                    b.add(i, stack(i, r));
                }
                b
            }
            _ => Bag::default(),
        });
        *cur = if keys.wheel > 0.0 { cur.saturating_sub(1) } else { *cur + (keys.wheel < 0.0) as usize }.min(b.0.len().saturating_sub(1));
        let all = keys.just_pressed(Key::KeyR);
        let take: Vec<(Item, u32)> = if all { b.0.iter().map(|(i, n)| (*i, *n)).collect() } else { b.0.iter().nth(*cur).filter(|_| keys.just_pressed(Key::KeyE)).map(|(i, n)| (*i, *n)).into_iter().collect() };
        for (i, n) in &take {
            b.take(*i, *n);
            pl.bag.add(*i, *n);
        }
        if !take.is_empty() {
            snd.play(Sound::Pick, 0.4);
            // The same R must not reload as well.
            *busy |= all;
        }
        *cur = (*cur).min(b.0.len().saturating_sub(1));
        return;
    }
    if *mode != Mode::Play || !keys.just_pressed(Key::KeyE) {
        return;
    }
    match &target.what {
        Some(Hovered::Prop(p)) => match p.kind {
            PropKind::Item(i) => {
                let n = stack(i, &mut Rng::new(p.id));
                pl.bag.add(i, n);
                chunks.taken.insert(p.id);
                chunks.props.retain(|q| q.id != p.id);
                log.say(if n > 1 { format!("Bætt við: {} ({n})", i.def().name) } else { format!("Bætt við: {}", i.def().name) });
                snd.play(Sound::Pick, 0.4);
            }
            PropKind::Note(n) => *mode = Mode::Note(n),
            PropKind::Computer(n, disk) => {
                (desk.at, desk.yaw) = (p.pos, p.yaw);
                *mode = Mode::Computer(n, disk.map(|d| (d, p.id + 1)).filter(|d| !chunks.taken.contains(&d.1)));
                snd.play(Sound::Beep, 0.3);
            }
            PropKind::Disk(n) => {
                pl.disks.insert(n);
                chunks.taken.insert(p.id);
                chunks.props.retain(|q| q.id != p.id);
                log.say(format!("Disklingur: {}", DISKS[n].title));
                snd.play(Sound::Pick, 0.4);
            }
            PropKind::Door(_) if !doors::stuck(p, pl.pos) => {
                doors::swing(chunks, solids, p.id);
                snd.play(Sound::Click, 0.4);
            }
            PropKind::Bench => *mode = Mode::Craft,
            PropKind::Scenery => *mode = Mode::Cook,
            PropKind::RobotBench => {
                pl.plan = pl.bot().map_or(pl.plan, |b| b.0);
                *mode = Mode::Robots;
            }
            _ => {}
        },
        Some(Hovered::Person(w)) => *mode = Mode::Talk(*w, pl.greeting(*w)),
        Some(Hovered::Lake) => {
            let n = pl.bag.count(Item::EmptyBottle);
            if n > 0 {
                pl.bag.take(Item::EmptyBottle, n);
                pl.bag.add(Item::DirtyWater, n);
                log.say(format!("Bætt við: {} ({n})", Item::DirtyWater.def().name));
            } else {
                pl.drink(LAKE);
            }
            snd.play(Sound::Pick, 0.4);
        }
        Some(Hovered::Fallen(id)) => {
            if let Some(n) = npcs.iter_mut().find(|n| n.id == *id) {
                n.rise();
            }
        }
        Some(Hovered::Meal(id)) => *mode = Mode::Corpse(*id),
        Some(Hovered::Robot(id)) => {
            if let Some(n) = npcs.iter_mut().find(|n| n.id == *id) {
                n.hp = 0.0;
                snd.play(Sound::Beep, 0.5);
                pl.fell(n.kind, log);
            }
        }
        _ => {}
    }
}

pub fn fight(g: &mut Game) {
    let dt = g.dt;
    let Game { pl, mode, input: keys, npcs, city, solids, fx, log, snd, t, busy, lamp_on, chunks, .. } = g;
    if keys.just_pressed(Key::KeyF) && *mode == Mode::Play {
        *lamp_on = !*lamp_on;
    }
    pl.kick *= (-dt * 9.0).exp();
    pl.cooldown = (pl.cooldown - dt).max(0.0);
    // The click that closes a menu or grabs the mouse must not fire.
    let playing = *mode == Mode::Play && pl.dead == 0.0;
    pl.low = (pl.low + if pl.away { dt } else { -dt } / 0.3).clamp(0.0, 1.0);
    if !playing {
        *busy = true;
        pl.held = None;
        return;
    }
    if *busy {
        *busy = keys.button[0];
        return;
    }
    for (k, rack) in [Key::Digit1, Key::Digit2, Key::Digit3].into_iter().zip(crate::gear::RACKS) {
        let have: Vec<Item> = rack.iter().copied().filter(|w| pl.bag.count(*w) > 0).collect();
        if keys.just_pressed(k) && !have.is_empty() {
            // Again for the next of its kind.
            let now = have.iter().position(|w| *w == pl.weapon && !pl.away);
            pl.weapon = have[now.map_or(0, |n| n + 1) % have.len()];
            pl.reload = 0.0;
            pl.away = false;
        }
    }
    // R held puts the weapon away or takes it out; a tap reloads, once it is let go.
    let mut tap = false;
    if keys.just_pressed(Key::KeyR) {
        pl.held = Some(0.0);
    }
    if let Some(t) = &mut pl.held {
        *t += dt;
        tap = !keys.pressed(Key::KeyR);
        if *t > 0.4 && !tap {
            pl.away = !pl.away;
            pl.reload = 0.0;
        }
        if *t > 0.4 || tap {
            pl.held = None;
        }
    }
    if keys.just_pressed(Key::KeyG) && pl.cooldown == 0.0 && pl.bag.take(Item::Grenade, 1) {
        fx.throw(pl.eye() + pl.look() * 0.4, pl.look() * pl.throw() + Vec3::Y * 2.5);
        snd.play(Sound::Swing, 0.4);
        pl.cooldown = 0.7;
    }
    if pl.away {
        // An attack or a tap on R takes it out again, and does no more.
        if keys.click || tap {
            pl.away = false;
            *busy = keys.button[0];
        }
        return;
    }
    let item = pl.weapon;
    let w = pl.arm(item);
    let long = matches!(item, Item::Rifle | Item::Shotgun);
    let loaded = pl.clip.get(&item).copied().unwrap_or(0);
    if let Some(ammo) = w.ammo {
        if pl.reload > 0.0 {
            pl.reload -= dt;
            if pl.reload <= 0.0 {
                let n = (w.clip - loaded).min(pl.bag.count(ammo));
                pl.bag.take(ammo, n);
                pl.clip.insert(item, loaded + n);
            }
            return;
        }
        if loaded < w.clip && pl.bag.count(ammo) > 0 && (tap || loaded == 0 && keys.click) {
            pl.reload = pl.handling();
            snd.play(Sound::Reload, 0.5);
            return;
        }
    }
    let trigger = if w.ammo.is_some() && !w.auto { keys.click } else { keys.button[0] };
    if !trigger || pl.cooldown > 0.0 {
        return;
    }
    if w.ammo.is_some() {
        if loaded == 0 {
            log.say("Skotin eru búin.");
            return;
        }
        pl.clip.insert(item, loaded - 1);
        let quiet = if w.loud < 20.0 { 0.25 } else { 1.0 };
        match item {
            Item::Rifle => snd.play(Sound::Rifle, 0.6 * quiet),
            Item::Shotgun => snd.play_at(Sound::Rifle, 0.7, 0.75),
            Item::Smg => snd.play_at(Sound::Shot, 0.45 * quiet, 1.15),
            _ => snd.play(Sound::Shot, 0.6 * quiet),
        }
    } else {
        snd.play(Sound::Swing, 0.4);
    }
    pl.cooldown = pl.pace(&w);
    let (o, now) = (pl.eye(), *t);
    // All the pellets of a shell, or just the one bullet.
    let (mut struck, mut slyness) = (vec![], 1.0);
    for k in 0..w.shots {
        let t = now + k as f32 * 7.31;
        let spread = w.spread * if pl.lame(Limb::Arm) { 3.0 } else { 1.0 } * if pl.needs.tired() { 2.0 } else { 1.0 } * if keys.button[1] { 0.35 } else { 1.0 };
        let d = (pl.look() + Vec3::new(fastrand(t) - 0.5, fastrand(t + 1.3) - 0.5, fastrand(t + 2.7) - 0.5) * 2.0 * spread).normalize();
        let mut reach = solids.ray(city, o, d, w.range).unwrap_or(w.range);
        let mut hit = None;
        for n in npcs.iter() {
            if n.hp > 0.0 && pl.mount() != Some(n.id) && let Some((t, limb)) = n.ray(o, d, if w.ammo.is_none() { 0.35 } else { 0.0 }) && t < reach && (n.act != Act::Sleep || (o + d * t).y < n.pos.y + 0.7) {
                reach = t;
                hit = Some((n.id, limb));
            }
        }
        let at = o + d * reach;
        // Small things on the way are knocked over.
        for p in chunks.props.iter().filter(|p| matches!(p.kind, PropKind::Item(_))) {
            let c = p.pos + Vec3::Y * 0.06 - o;
            let along = c.dot(d);
            if along > 0.0 && along < reach + 0.1 && c.distance(d * along) < 0.12 {
                fx.knock(p.id, d * if w.ammo.is_some() { 5.0 } else { 2.5 } + Vec3::Y * 1.5);
            }
        }
        if hit.is_none() && reach < w.range {
            // Only the hole needs to know which way the wall faces.
            let n = solids.normal(city, o, d, reach);
            fx.strike(at, n.unwrap_or(-d), w.ammo.is_some() && n.is_some());
            if w.ammo.is_none() {
                snd.play(Sound::Clang, 0.5);
            }
        }
        if w.ammo.is_some() && k == 0 {
            let big = if long { 1.6 } else { 1.0 };
            let muzzle = if long { Vec3::new(0.17, -0.13, -1.0) } else { Vec3::new(0.17, -0.11, -0.6) };
            fx.shot(o + pl.turn() * muzzle, pl.look(), at, big);
            pl.kick += match item { Item::Shotgun => 0.13, Item::Rifle => 0.09, Item::Smg => 0.018, _ => 0.035 };
        }
        for n in npcs.iter_mut() {
            if let Some((id, limb)) = hit && n.id == id {
                let first = !struck.contains(&id);
                struck.push(id);
                let sly = if first { pl.ambush(n, &w) } else { slyness };
                slyness = sly;
                if sly > 1.0 && first {
                    log.say(format!("Laumuárás: skaði × {sly}").replace('.', ","));
                }
                let (odds, times) = pl.luck();
                let lucky = sly == 1.0 && n.kind.mortal() && fastrand(t + 4.1) < odds;
                if lucky && first {
                    log.say(format!("Heppnishögg: skaði × {times}"));
                }
                let dmg = pl.damage(&w) / w.shots as f32 * sly * pl.against(n.kind) * if lucky { times } else { 1.0 };
                n.hurt(dmg * if limb == Limb::Head { 2.0 + pl.perk(Perk::Headshot) as f32 } else { 1.0 });
                if n.maim(limb, dmg * pl.breaks()) && n.hp > 0.0 {
                    log.say(format!("{}: {}", n.kind.name(), limb.lamed()));
                }
                snd.play(Sound::Hit, 0.6);
                if matches!(n.kind, Kind::Robot(_)) && w.ammo.is_none() {
                    snd.play(Sound::Clang, 0.4);
                }
                fx.wound(n.kind, at, d);
                if n.hp <= 0.0 {
                    n.fling = d.with_y(0.0) * if long { 3.0 } else { 1.0 };
                    pl.fell(n.kind, log);
                }
            }
            // Gunfire carries.
            if w.ammo.is_some() && !matches!(n.kind, Kind::Survivor(_)) && n.pos.distance(pl.pos) < if n.act == Act::Sleep && !n.nap { w.loud.min(12.0) } else { w.loud } {
                n.alert = n.alert.max(8.0);
            }
        }    }
}

/// Point the camera and draw what the player holds.
pub fn camera(g: &mut Game, s: &mut Scene, model: &mut dyn FnMut(&'static str, bool) -> usize, aspect: f32, bare: bool) {
    let Game { pl, input, mode, lamp_on, t, pad, desk, .. } = g;
    s.eye = pl.eye();
    s.turn = pl.turn();
    let mut low = 0.0;
    if pl.dead > 0.0 {
        // Knees go first, then over sideways; the head bounces once.
        let t = 4.0 - pl.dead;
        let (sink, tip) = ((t / 0.5).min(1.0), ((t - 0.25) / 0.75).clamp(0.0, 1.0).powi(2));
        let bounce = if t > 1.0 { ((t - 1.0) * 11.0).sin().max(0.0) * (-(t - 1.0) * 9.0).exp() * 0.12 } else { 0.0 };
        let side = Vec3::new(pl.yaw.cos(), 0.0, -pl.yaw.sin());
        s.eye += side * tip * -0.9 - Vec3::Y * (0.45 * sink * (2.0 - sink) + 0.98 * tip - bounce);
        s.turn = Quat::from_rotation_y(pl.yaw) * Quat::from_rotation_z(1.4 * tip - bounce) * Quat::from_rotation_x(pl.pitch * (1.0 - tip) - 0.25 * sink * (1.0 - tip) + 0.1 * tip);
        low = sink + tip;
    } else if let Some(c) = &pl.climb {
        // Head down over the edge, one shoulder first, hands off the gun.
        let k = (c.t * std::f32::consts::PI).sin();
        s.turn *= Quat::from_rotation_z(-0.09 * k) * Quat::from_rotation_x(-0.22 * k);
        s.eye.y -= 0.35 * k * c.t;
        low = k * 0.7;
    }
    let zoom = input.button[1] && *mode == Mode::Play && !pl.away;
    s.fov = if !zoom { 65f32 } else { pl.arm(pl.weapon).zoom }.to_radians();
    (s.eye, s.turn) = desk.view(s.eye, s.turn, s.fov, aspect);
    // The gun makes way for the console, and for a screen you read.
    low += pad.raised() + desk.near() + pl.low;
    let arm = pl.arm(pl.weapon);
    let swing = if arm.ammo.is_none() { pl.cooldown / pl.pace(&arm) } else { 0.0 };
    let m = Mat4::from_rotation_translation(s.turn, s.eye) * Mat4::from_translation(Vec3::Y * (pl.bob() * 0.3 - low * 0.6)) * hold(pl.weapon, swing, pl.reload, pl.kick);
    if !bare && pl.low < 1.0 {
        s.add(model(pl.weapon.def().model, false), s.eye, 2.0, &[m], Vec3::ONE);
        for (name, at) in pl.mods.iter().filter(|f| f.0 == pl.weapon).filter_map(|f| f.1.model(f.0)) {
            s.add(model(name, false), s.eye, 2.0, &[m * Mat4::from_translation(at)], Vec3::ONE);
        }
    }
    if !bare {
        if pad.up > 0.0 {
            let at = Mat4::from_rotation_translation(s.turn, s.eye) * pad.place(s.fov, aspect);
            s.add(model("handheld", false), s.eye, 1.0, &pad.bones().map(|b| at * b), Vec3::ONE);
        }
        // Your own body is only ever seen as a shadow.
        let mut bones = vec![];
        let act = if pl.dead > 0.0 { Act::Die } else if pl.riding { Act::Sit } else if pl.speed > 1.0 { Act::Run } else { Act::Idle };
        let clock = if pl.dead > 0.0 { 4.0 - pl.dead } else { *t };
        let name = crate::creatures::pose(Kind::Survivor(Who::Una), act, clock, (act, clock), pl.speed, &mut bones);
        let (up, tall) = if pl.riding { (1.25, 1.0) } else { (0.0, pl.tall()) };
        let at = Mat4::from_rotation_translation(Quat::from_rotation_y(pl.yaw + std::f32::consts::PI), pl.pos + Vec3::Y * up) * Mat4::from_scale(Vec3::new(1.0, tall, 1.0));
        bones.iter_mut().for_each(|b| *b = at * *b);
        s.add(model(name, true), pl.pos + Vec3::Y, 1.2, &bones, Vec3::ONE);
        s.items.last_mut().unwrap().ghost = true;
    }
    if *lamp_on {
        s.lights.push(Light { at: s.eye + s.turn * Vec3::new(-0.15, -0.2, 0.0), color: srgb(0.95, 1.0, 0.85) * 60.0, range: 45.0, torch: true });
    }
}
/// Where the weapon sits in view. Guns are modelled pointing along +x.
fn hold(w: Item, swing: f32, reload: f32, kick: f32) -> Mat4 {
    let dip = if reload > 0.0 { -0.35 } else { kick * 2.5 };
    let back = kick * 1.4;
    match w {
        Item::Spear => {
            // Straight ahead.
            let s = (swing * std::f32::consts::PI).sin();
            Mat4::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, 0.08, -1.45, 0.0), Vec3::new(0.24, -0.24, -0.35 - s * 0.6))
        }
        _ if w.weapon().is_some_and(|w| w.ammo.is_none()) => {
            let s = (swing * std::f32::consts::PI).sin();
            Mat4::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, 0.3, -0.35 - s * 1.3, 0.15), Vec3::new(0.32 - s * 0.25, -0.22, -0.55 - s * 0.2))
        }
        Item::Rifle | Item::Shotgun => Mat4::from_rotation_translation(Quat::from_euler(EulerRot::XYZ, dip, 90f32.to_radians(), 0.0), Vec3::new(0.17, -0.19, -0.42 + back)),
        _ => Mat4::from_rotation_translation(Quat::from_euler(EulerRot::XYZ, dip, 90f32.to_radians(), 0.0), Vec3::new(0.17, -0.17, -0.45 + back)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Shape;

    /// What happens at something this high and deep, two metres up in the air on a floor of its own.
    fn climb(high: f32, deep: f32, sill: Option<f32>, most: f32) -> Option<(Vec3, Vec3)> {
        let city = City::load();
        let mut s = Solids::default();
        let y = 60.0;
        let q = |a: f32, b: f32| vec![Vec2::new(a, -9.0), Vec2::new(b, -9.0), Vec2::new(b, 9.0), Vec2::new(a, 9.0)];
        s.add(1, Shape::Tile { p: q(-9.0, 9.0), c: y, g: Vec2::ZERO });
        if deep > 0.0 {
            s.add(1, Shape::Box { at: Vec2::new(0.5 + deep / 2.0, 0.0), half: Vec2::new(deep / 2.0, 5.0), rot: Vec2::X, y0: y, y1: y + high });
        } else {
            s.add(1, Shape::Wall { a: Vec2::new(0.5, -5.0), b: Vec2::new(0.5, 5.0), y0: y, y1: y + high });
        }
        if let Some(top) = sill {
            s.add(1, Shape::Wall { a: Vec2::new(0.5, -5.0), b: Vec2::new(0.5, 5.0), y0: y + top, y1: y + 3.0 });
        }
        ledge(&city, &s, Vec3::new(0.0, y, 0.0), Vec2::X, most).map(|(a, b)| (a - Vec3::Y * y, b - Vec3::Y * y))
    }
    #[test]
    fn climbs_what_arms_can_reach() {
        // Over a low wall and through a window: down on the other side.
        for (h, top) in [(1.1, None), (1.8, None), (0.95, Some(2.3))] {
            let (over, to) = climb(h, 0.0, top, 2.1).expect("over");
            assert!((over.y - h).abs() < 0.05 && to.y < 0.05 && to.x > 0.9, "{h}: {over} {to}");
        }
        // Onto a car or a container's worth of crates.
        for h in [0.9, 1.4, 2.0] {
            let (_, to) = climb(h, 2.0, None, 2.1).expect("onto");
            assert!((to.y - h).abs() < 0.05, "{h}: {to}");
        }
        // Not up a house, not through a slit, and steps need no climbing.
        assert!(climb(3.0, 0.0, None, 2.1).is_none() && climb(3.0, 2.0, None, 2.1).is_none());
        assert!(climb(0.95, 0.0, Some(1.5), 2.1).is_none());
        assert!(climb(0.3, 2.0, None, 2.1).is_none());
        // Higher with practice.
        assert!(climb(2.6, 2.0, None, 2.7).is_some() && climb(3.0, 2.0, None, 2.7).is_none() && climb(3.2, 2.0, None, 3.3).is_some());
    }
}
