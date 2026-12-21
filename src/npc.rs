//! Everything that moves: draugar, mutant foxes, raiders, robots and the last people in town.
use crate::blast::Blast;
use crate::buildings::up;
use crate::city::*;
use crate::details::{Faction, Spot, faction};
use crate::geo::*;
use crate::items::*;
use crate::landmarks::{Church, Sites};
use crate::player::*;
use crate::sound::*;
use crate::world::*;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Who {
    Sigrun,
    Bjarki,
    Una,
    Stella,
    Gunnar,
}
impl Who {
    pub fn name(self) -> &'static str {
        match self {
            Who::Sigrun => "Sigrún, Warden of the Hill",
            Who::Bjarki => "Bjarki the Medic",
            Who::Una => "Una of the Shore",
            Who::Stella => "Stella, Skipper at Grandi",
            Who::Gunnar => "Gunnar the Gardener",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Draugur,
    Fox,
    Raider,
    Robot,
    /// Someone who moved to the crater on purpose.
    Ember,
    /// Mound-dweller: what the crater makes of those who stay longest.
    Haugbui,
    Survivor(Who),
}
struct Stats {
    hp: f32,
    damage: f32,
    speed: f32,
    sight: f32,
    /// 0 = melee
    shoots: f32,
    delay: f32,
    radius: f32,
    height: f32,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Draugur => "Draugur",
            Kind::Fox => "Mutant Fox",
            Kind::Raider => "Raider",
            Kind::Robot => "Sentry Robot",
            Kind::Ember => "Ember Cultist",
            Kind::Haugbui => "Haugbúi",
            Kind::Survivor(w) => w.name(),
        }
    }
    fn stats(self) -> Stats {
        let s = |hp, damage, speed, sight, shoots, delay, radius, height| Stats { hp, damage, speed, sight, shoots, delay, radius, height };
        match self {
            Kind::Draugur => s(60.0, 11.0, 4.6, 24.0, 0.0, 1.2, 0.35, 1.8),
            Kind::Fox => s(36.0, 8.0, 6.4, 28.0, 0.0, 0.9, 0.45, 1.0),
            Kind::Raider => s(75.0, 7.0, 3.6, 38.0, 22.0, 0.9, 0.35, 1.8),
            Kind::Robot => s(170.0, 11.0, 2.0, 32.0, 26.0, 1.5, 0.5, 1.9),
            Kind::Ember => s(65.0, 9.0, 4.3, 30.0, 0.0, 0.9, 0.35, 1.8),
            Kind::Haugbui => s(320.0, 26.0, 3.5, 30.0, 0.0, 1.8, 0.6, 2.9),
            Kind::Survivor(_) => s(100.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.35, 1.8),
        }
    }
    /// (model, scale, clip numbers for: idle walk run attack death)
    fn rig(self) -> (&'static str, f32, [usize; 5]) {
        match self {
            Kind::Draugur => ("draugur", 0.58, [0, 1, 2, 3, 5]),
            Kind::Raider => ("raider", 0.58, [0, 1, 2, 4, 5]),
            Kind::Fox => ("fox", 0.0125, [0, 1, 2, 2, 0]),
            Kind::Robot => ("robot", 0.42, [2, 10, 6, 5, 1]),
            Kind::Ember => ("ember", 0.58, [0, 1, 2, 3, 5]),
            Kind::Haugbui => ("draugur", 0.94, [0, 1, 2, 3, 5]),
            Kind::Survivor(Who::Bjarki | Who::Gunnar) => ("survivor_m", 0.58, [0, 1, 2, 3, 5]),
            Kind::Survivor(_) => ("survivor_f", 0.58, [0, 1, 2, 3, 5]),
        }
    }
    pub fn loot(self, r: &mut Rng) -> Bag {
        let mut b = Bag::default();
        match self {
            Kind::Raider => {
                b.add(Item::PistolAmmo, 5 + (r.u() % 8) as u32);
                for (i, p) in [(Item::MedKit, 0.3), (Item::Rations, 0.4), (Item::RifleAmmo, 0.25), (Item::ArmourPlate, 0.12), (Item::Tape, 0.3)] {
                    if r.chance(p) {
                        b.add(i, 1 + (i == Item::RifleAmmo) as u32 * 3);
                    }
                }
            }
            Kind::Robot => {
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
            Kind::Fox => b.add(Item::Cloth, 1 + (r.u() % 2) as u32),
            _ => {
                b = loot_bag("home", r);
                b.add(Item::Cloth, 1);
            }
        }
        b
    }
    /// Ray against an upright cylinder. Returns distance and whether it hit the head.
    pub fn ray(self, feet: Vec3, o: Vec3, d: Vec3, fat: f32) -> Option<(f32, bool)> {
        let s = self.stats();
        let (p, v) = ((o - feet).xz(), d.xz());
        let (a, b, c) = (v.dot(v), p.dot(v), p.dot(p) - (s.radius + fat).powi(2));
        let disc = b * b - a * c;
        if disc < 0.0 || a < 1e-6 {
            return None;
        }
        let t = ((-b - disc.sqrt()) / a).max(0.0);
        let y = o.y + d.y * t - feet.y;
        ((-b + disc.sqrt()) > 0.0 && y > -fat && y < s.height + fat).then_some((t, y > s.height * 0.82))
    }
}

#[derive(Component)]
pub struct Npc {
    pub id: u64,
    pub kind: Kind,
    pub hp: f32,
    /// Seconds of remembering where the player is.
    pub alert: f32,
    home: Vec2,
    wander: Vec2,
    wait: f32,
    cooldown: f32,
    windup: f32,
    dodge: f32,
    stuck: f32,
    yaw: f32,
    clip: usize,
    player: Option<Entity>,
    playing: usize,
    fall: f32,
}
impl Npc {
    pub fn hurt(&mut self, d: f32) {
        if matches!(self.kind, Kind::Survivor(_)) {
            return;
        }
        self.hp -= d * if self.kind == Kind::Robot { 0.75 } else { 1.0 };
        self.alert = 15.0;
    }
}

pub struct Spawn {
    pub id: u64,
    pub kind: Kind,
    pub at: Vec3,
}
#[derive(Resource, Default)]
pub struct Population {
    pub spawns: Vec<Spawn>,
    live: HashSet<u64>,
    dead: HashSet<u64>,
    rigs: HashMap<&'static str, (Handle<AnimationGraph>, Vec<AnimationNodeIndex>)>,
}

pub struct NpcPlugin;
impl Plugin for NpcPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Population>().add_systems(PostStartup, populate).add_systems(Update, (spawn, think, animate).chain()).add_observer(rigged);
    }
}

fn populate(mut pop: ResMut<Population>, city: Res<City>, blast: Res<Blast>, church: Res<Church>, player: Res<Player>, cover: Res<Cover>, (scenes, sites): (Res<Scenes>, Res<Sites>), assets: Res<AssetServer>, mut graphs: ResMut<Assets<AnimationGraph>>) {
    for (m, n) in [("draugur", 6), ("raider", 6), ("ember", 6), ("survivor_m", 6), ("survivor_f", 6), ("fox", 3), ("robot", 14)] {
        let (g, i) = AnimationGraph::from_clips((0..n).map(|k| assets.load(GltfAssetLabel::Animation(k).from_asset(format!("models/{m}.glb")))));
        pop.rigs.insert(m, (graphs.add(g), i));
    }
    let mut r = Rng::new(2093);
    let mut id = 1u64 << 42;
    let mut add = |pop: &mut Population, kind: Kind, at: Vec3| {
        id += 1;
        pop.spawns.push(Spawn { id, kind, at });
    };
    let half = Vec2::from(city.half);
    let n = (half * 2.0 / CHUNK).as_ivec2();
    let start = player.pos.xz();
    for cx in 0..n.x {
        for cz in 0..n.y {
            let lo = Vec2::new(cx as f32, cz as f32) * CHUNK - half;
            // Outdoor spots in this block: open ground, not water, not inside a wall.
            let spots: Vec<Vec2> = (0..12).map(|_| lo + Vec2::new(r.f(), r.f()) * CHUNK).filter(|p| city.building_at(*p).is_none() && city.water(*p).is_none() && p.abs().cmplt(half - 30.0).all()).collect();
            let mid = lo + CHUNK / 2.0;
            if spots.len() < 4 || mid.distance(church.at(0.0, 25.0)) < 120.0 || mid.distance(start) < 95.0 || mid.distance(sites.trawler) < 110.0 {
                continue;
            }
            let hot = blast.rads(mid);
            let ember = faction(&city, &blast, mid) == Some(Faction::Ember);
            let green = spots.iter().filter(|p| cover.at(**p).z > 0.5).count() * 2 > spots.len();
            let official = city.building_at(mid).is_some_and(|b| matches!(city.buildings[b].usage.as_str(), "office" | "police" | "medical" | "hotel"));
            let (kind, count) = if ember && r.chance(0.3) {
                (Kind::Ember, 2 + r.u() % 2)
            } else if hot > 0.8 {
                (Kind::Draugur, 2 + r.u() % 3)
            } else if green && r.chance(0.55) {
                (Kind::Fox, 2 + r.u() % 2)
            } else if official && r.chance(0.6) || r.chance(0.06) {
                (Kind::Robot, 1)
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
                    add(&mut pop, kind, up(p, city.ground(p)));
                }
            }
        }
    }
    // Whoever belongs to the scenes.
    for s in &scenes.0 {
        if s.p.distance(start) < 60.0 || s.p.distance(church.at(0.0, 25.0)) < 120.0 {
            continue;
        }
        let mut group = |kind: Kind, n: usize, d: f32| {
            for i in 0..n {
                let p = s.p + Vec2::from_angle(s.yaw + i as f32 * 2.3) * d;
                if city.building_at(p).is_none() && city.water(p).is_none() {
                    add(&mut pop, kind, up(p, city.ground(p)));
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
            (Spot::Graves, None) if r.chance(0.12) => group(Kind::Draugur, 2, 3.0),
            _ => {}
        }
    }
    // Set pieces.
    let harpa = city.buildings.iter().find(|b| b.name.as_deref() == Some("Harpa")).expect("Harpa");
    for o in [Vec2::new(12.0, 6.0), Vec2::new(-20.0, -4.0), Vec2::new(22.0, -14.0)] {
        add(&mut pop, Kind::Robot, up(harpa.centre + o, harpa.base + 0.2));
    }
    let hall = city.place("Austurvöllur");
    for i in 0..5 {
        let p = hall + Vec2::from_angle(i as f32 * 1.26) * 7.0;
        add(&mut pop, Kind::Raider, up(p, city.ground(p)));
    }
    for (w, s, t) in [(Who::Sigrun, 0.0, 48.5), (Who::Bjarki, -6.5, 41.0)] {
        add(&mut pop, Kind::Survivor(w), up(church.at(s, t), church.y));
    }
    let p = blast.zero + Vec2::new(6.0, 4.0);
    add(&mut pop, Kind::Haugbui, up(p, city.ground(p)));
    let p = city.place("Hólavallagarður");
    add(&mut pop, Kind::Haugbui, up(p, city.ground(p)));
    let p = sites.trawler + Vec2::new(5.5, 3.0);
    add(&mut pop, Kind::Survivor(Who::Stella), up(p, city.ground(p)));
    if let Some(s) = scenes.0.iter().filter(|s| s.scene == Spot::Garden && s.who == Some(Faction::Hill)).min_by(|a, b| a.p.distance(church.front).total_cmp(&b.p.distance(church.front))) {
        let p = s.p + Vec2::from_angle(s.yaw) * 4.3;
        add(&mut pop, Kind::Survivor(Who::Gunnar), up(p, city.ground(p)));
    }
    let p = city.place("Sólfar") + Vec2::new(-9.0, 6.0);
    add(&mut pop, Kind::Survivor(Who::Una), up(p, city.ground(p)));
    info!("{} creatures and people", pop.spawns.len());
}

fn spawn(mut cmd: Commands, mut pop: ResMut<Population>, player: Res<Player>, chunks: Res<Chunks>, city: Res<City>, solids: Res<Solids>, assets: Res<AssetServer>, q: Query<(Entity, &Npc, &Transform)>) {
    if !chunks.settled {
        return;
    }
    let pop = &mut *pop;
    for (e, n, t) in &q {
        if t.translation.distance(player.pos) > 115.0 {
            pop.live.remove(&n.id);
            if n.hp <= 0.0 {
                pop.dead.insert(n.id);
            }
            cmd.entity(e).despawn();
        }
    }
    for s in &pop.spawns {
        if s.at.distance(player.pos) > 95.0 || pop.dead.contains(&s.id) || !pop.live.insert(s.id) {
            continue;
        }
        let (model, scale, _) = s.kind.rig();
        let st = s.kind.stats();
        let p = solids.push_out(s.at.xz(), s.at.y, st.height, st.radius, 0.5);
        let y = solids.floor(&city, p, s.at.y + 1.0);
        cmd.spawn((
            Npc { id: s.id, kind: s.kind, hp: st.hp, alert: 0.0, home: p, wander: p, wait: 0.0, cooldown: 0.0, windup: 0.0, dodge: 0.0, stuck: 0.0, yaw: s.id as f32, clip: 0, player: None, playing: 99, fall: 0.0 },
            Transform::from_translation(up(p, y)),
            Visibility::default(),
        ))
        .with_child((SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{model}.glb")))), Transform::from_scale(Vec3::splat(scale))));
    }
}

fn rigged(on: On<SceneInstanceReady>, mut cmd: Commands, parents: Query<&ChildOf>, children: Query<&Children>, players: Query<(), With<AnimationPlayer>>, mut npcs: Query<&mut Npc>, pop: Res<Population>) {
    let Ok(parent) = parents.get(on.entity) else { return };
    let Ok(mut n) = npcs.get_mut(parent.parent()) else { return };
    if let Some(p) = children.iter_descendants(on.entity).find(|e| players.contains(*e)) {
        cmd.entity(p).insert(AnimationGraphHandle(pop.rigs[n.kind.rig().0].0.clone()));
        n.player = Some(p);
    }
}

#[allow(clippy::too_many_arguments)]
fn think(mut q: Query<(&mut Npc, &mut Transform)>, mut pl: ResMut<Player>, city: Res<City>, solids: Res<Solids>, fx: Res<Fx>, mut cmd: Commands, snd: Res<Sounds>, time: Res<Time>, mode: Res<Mode>) {
    let dt = time.delta_secs().min(0.1);
    // Menus pause the world, as in Fallout.
    if *mode != Mode::Play {
        return;
    }
    let eye = pl.eye();
    let others: Vec<(u64, Vec2)> = q.iter().filter(|(n, _)| n.hp > 0.0).map(|(n, t)| (n.id, t.translation.xz())).collect();
    for (mut n, mut t) in &mut q {
        let st = n.kind.stats();
        let to = pl.pos - t.translation;
        let flat = to.xz().length();
        if n.hp <= 0.0 {
            n.clip = 4;
            n.fall = (n.fall + dt * 3.0).min(1.0);
            if n.kind == Kind::Fox {
                t.rotation = Quat::from_rotation_y(n.yaw) * Quat::from_rotation_z(1.45 * n.fall);
            }
            continue;
        }
        if let Kind::Survivor(_) = n.kind {
            n.clip = 0;
            if flat < 5.0 {
                n.yaw = to.x.atan2(to.z);
            }
            t.rotation = Quat::from_rotation_y(n.yaw);
            continue;
        }
        n.cooldown = (n.cooldown - dt).max(0.0);
        n.alert = (n.alert - dt).max(0.0);
        let mouth = t.translation + Vec3::Y * st.height * 0.8;
        let sees = pl.dead == 0.0 && flat < if n.alert > 0.0 { st.sight * 1.6 } else { st.sight } && solids.sees(&city, mouth, eye);
        if sees {
            if n.alert == 0.0 {
                snd.play(&mut cmd, if n.kind == Kind::Robot { Sound::Beep } else { Sound::Growl }, (1.0 - flat / 40.0).max(0.1) * 0.6);
            }
            n.alert = n.alert.max(7.0);
        }
        let hunting = n.alert > 0.0 && pl.dead == 0.0;
        let reach = if st.shoots > 0.0 { st.shoots } else { 1.9 };
        let in_reach = hunting && sees && flat < reach && (st.shoots > 0.0 || to.y.abs() < 1.6);
        // Attack: wind up, then strike if the player is still there.
        if n.windup > 0.0 {
            n.windup -= dt;
            n.clip = 3;
            n.yaw = to.x.atan2(to.z);
            t.rotation = Quat::from_rotation_y(n.yaw);
            if n.windup <= 0.0 {
                n.cooldown = st.delay;
                let vol = (1.0 - flat / 50.0).max(0.1) * 0.5;
                if st.shoots > 0.0 {
                    snd.play(&mut cmd, if n.kind == Kind::Robot { Sound::Laser } else { Sound::Shot }, vol);
                    let seed = time.elapsed_secs() + n.id as f32 * 0.37;
                    let hit = sees && fastrand(seed) < 0.75 - flat / st.shoots * 0.4;
                    let miss = if hit { Vec3::ZERO } else { Vec3::new(fastrand(seed + 1.0) - 0.5, fastrand(seed + 2.0) * 0.8, fastrand(seed + 3.0) - 0.5) * 2.2 };
                    let gun = mouth - Vec3::Y * 0.2 + up(to.xz().normalize_or_zero() * 0.6, 0.0);
                    fx.beam(&mut cmd, gun, eye - Vec3::Y * 0.35 + miss, n.kind == Kind::Robot);
                    if hit {
                        pl.hurt(st.damage);
                    }
                } else if flat < reach + 0.5 && to.y.abs() < 1.8 {
                    pl.hurt(st.damage);
                    if matches!(n.kind, Kind::Draugur | Kind::Ember | Kind::Haugbui) {
                        pl.rads = (pl.rads + 9.0).min(1000.0);
                    }
                    snd.play(&mut cmd, Sound::Hit, vol + 0.2);
                }
            }
            continue;
        }
        if in_reach {
            n.yaw = to.x.atan2(to.z);
            n.clip = 0;
            if n.cooldown == 0.0 {
                n.windup = 0.45;
            }
            t.rotation = Quat::from_rotation_y(n.yaw);
            continue;
        }
        // Walk: towards the player, or idly around home.
        let (goal, speed) = if hunting {
            (pl.pos.xz(), st.speed)
        } else {
            if n.wait > 0.0 {
                n.wait -= dt;
                n.clip = 0;
                continue;
            }
            if n.wander.distance(t.translation.xz()) < 0.6 || n.stuck > 0.8 {
                let s = time.elapsed_secs() + n.id as f32;
                n.wait = 2.0 + 6.0 * fastrand(s);
                n.wander = n.home + Vec2::from_angle(fastrand(s + 0.5) * 6.28) * 9.0 * fastrand(s + 0.9);
                n.stuck = 0.0;
                continue;
            }
            (n.wander, 1.3)
        };
        n.clip = if hunting && speed > 2.5 { 2 } else { 1 };
        let here = t.translation.xz();
        let mut dir = (goal - here).normalize_or_zero();
        if n.dodge != 0.0 {
            // Blocked recently: slide round whatever it was.
            dir = Vec2::from_angle(1.2 * n.dodge.signum()).rotate(dir);
            n.dodge -= n.dodge.signum() * dt.min(n.dodge.abs());
        }
        for (id, p) in &others {
            let d = here - *p;
            if *id != n.id && d.length_squared() < 1.2 {
                dir += d.normalize_or_zero() * 0.6;
            }
        }
        let new = slide(&city, &solids, t.translation, dir.normalize_or_zero() * speed * dt, st.radius, st.height);
        let moved = new.xz().distance(here);
        if moved < speed * dt * 0.4 {
            n.stuck += dt;
            if hunting && n.stuck > 0.25 {
                n.dodge = if fastrand(time.elapsed_secs() + n.id as f32) < 0.5 { 1.0 } else { -1.0 };
                n.stuck = 0.0;
            }
        } else {
            n.stuck = 0.0;
            n.yaw = dir.x.atan2(dir.y);
        }
        let floor = solids.floor(&city, new.xz(), new.y + 0.5);
        // Stay out of the sea.
        if city.water(new.xz()).is_none_or(|w| floor > w - 0.7) {
            t.translation = new.with_y(if floor < new.y { (new.y - 9.0 * dt).max(floor) } else { floor });
        } else {
            n.wander = n.home;
        }
        t.rotation = Quat::from_rotation_y(n.yaw);
    }
}

fn animate(mut q: Query<&mut Npc>, mut players: Query<&mut AnimationPlayer>, pop: Res<Population>, mode: Res<Mode>) {
    for mut n in &mut q {
        let Some(mut p) = n.player.and_then(|e| players.get_mut(e).ok()) else { continue };
        if *mode != Mode::Play && !matches!(*mode, Mode::Talk(..)) {
            p.pause_all();
            continue;
        }
        p.resume_all();
        if n.playing == n.clip {
            continue;
        }
        n.playing = n.clip;
        let (name, _, clips) = n.kind.rig();
        let node = pop.rigs[name].1[clips[n.clip]];
        p.stop_all();
        let a = p.play(node);
        if n.clip == 4 && n.kind == Kind::Fox {
            a.set_speed(0.0);
        } else if n.clip < 3 {
            a.repeat();
        }
    }
}
