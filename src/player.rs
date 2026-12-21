//! First-person player: movement, health, radiation, weapons and interaction.
use crate::blast::Blast;
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::items::*;
use crate::landmarks::Church;
use crate::notes::NOTES;
use crate::npc::*;
use crate::sound::*;
use crate::world::*;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use std::collections::HashMap;

pub const EYE: f32 = 1.65;
pub const HEIGHT: f32 = 1.75;
pub const RADIUS: f32 = 0.3;
const CARRY: f32 = 80.0;

#[derive(Resource)]
pub struct Player {
    pub pos: Vec3,
    pub vy: f32,
    pub grounded: bool,
    pub yaw: f32,
    pub pitch: f32,
    pub hp: f32,
    /// 0..1000. Every ten rads take one point off maximum health; 1000 kills.
    pub rads: f32,
    pub rad_rate: f32,
    pub ap: f32,
    pub bag: Bag,
    pub weapon: Item,
    pub clip: HashMap<Item, u32>,
    pub cooldown: f32,
    pub reload: f32,
    pub safe: Vec3,
    pub dead: f32,
}
impl Player {
    pub fn max_hp(&self) -> f32 {
        100.0 - self.rads / 10.0
    }
    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::Y * EYE
    }
    pub fn look(&self) -> Vec3 {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0) * Vec3::NEG_Z
    }
    pub fn hurt(&mut self, dmg: f32) {
        self.hp -= dmg * (1.0 - 0.12 * self.bag.count(Item::ArmourPlate).min(3) as f32);
    }
}

/// What the keyboard is currently talking to.
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Play,
    Items,
    Map,
    Craft,
    Loot(u64),
    Talk(Who, u32),
    Note(usize),
}

#[derive(Resource, Default)]
pub struct Containers(pub HashMap<u64, Bag>);

/// Thing under the crosshair.
#[derive(Resource, Default, Clone)]
pub struct Target {
    pub prompt: String,
    pub what: Option<Hovered>,
}
#[derive(Clone)]
pub enum Hovered {
    Prop(Prop),
    Corpse(u64, Kind),
    Person(Who),
}

/// Messages in the corner of the screen.
#[derive(Resource, Default)]
pub struct Log(pub Vec<(String, f32)>);
impl Log {
    pub fn say(&mut self, s: impl Into<String>) {
        self.0.push((s.into(), 5.0));
        if self.0.len() > 6 {
            self.0.remove(0);
        }
    }
}

#[derive(Component)]
struct ViewModel(Item);
/// The handheld's light, on F.
#[derive(Component)]
struct Lamp;
#[derive(Component)]
pub struct Tracer(pub f32);
#[derive(Resource)]
pub struct Fx {
    pub beam: Handle<Mesh>,
    pub bullet: Handle<StandardMaterial>,
    pub laser: Handle<StandardMaterial>,
}
impl Fx {
    pub fn beam(&self, cmd: &mut Commands, a: Vec3, b: Vec3, laser: bool) {
        let d = b - a;
        if d.length() < 0.5 {
            return;
        }
        let w = if laser { 0.03 } else { 0.008 };
        cmd.spawn((
            Mesh3d(self.beam.clone()),
            MeshMaterial3d(if laser { self.laser.clone() } else { self.bullet.clone() }),
            Transform::from_translation((a + b) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Z, d.normalize())).with_scale(Vec3::new(w, w, d.length())),
            Tracer(0.07),
        ));
    }
}

pub struct PlayerPlugin;
impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        let city = app.world().resource::<City>();
        // You crawl out by Landakot church, a kilometre from the survivors on the hill.
        let b = city.buildings.iter().find(|b| b.name.as_deref() == Some("Landakotskirkja")).expect("start");
        let p = b.centre + Vec2::new(4.0, 34.0);
        let pos = up(p, city.ground(p) + 0.1);
        let mut bag = Bag::default();
        for (i, n) in [(Item::Crowbar, 1), (Item::Pistol, 1), (Item::PistolAmmo, 24), (Item::MedKit, 1), (Item::RadFlush, 1)] {
            bag.add(i, n);
        }
        app.insert_resource(Player {
            pos, vy: 0.0, grounded: true, yaw: -1.2, pitch: 0.0, hp: 100.0, rads: 0.0, rad_rate: 0.0, ap: 100.0, bag,
            weapon: Item::Pistol, clip: HashMap::from([(Item::Pistol, 12)]), cooldown: 0.0, reload: 0.0, safe: pos, dead: 0.0,
        })
        .init_resource::<Mode>()
        .init_resource::<Containers>()
        .init_resource::<Target>()
        .init_resource::<Log>()
        .add_systems(Startup, setup)
        .add_systems(Update, (cursor, walk, radiation, health, target, interact, fight, camera, tracers, lamp).chain());
    }
}

fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut log: ResMut<Log>) {
    cmd.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 65f32.to_radians(), near: 0.05, far: 2500.0, ..default() }),
        DistanceFog { color: FOG, falloff: FogFalloff::ExponentialSquared { density: 0.0011 }, ..default() },
        // The washed-out green-brown look of Fallout 3.
        ColorGrading { global: ColorGradingGlobal { temperature: 0.02, tint: -0.03, post_saturation: 0.85, ..default() }, ..default() },
        Transform::default(),
        Visibility::default(),
    ))
    .with_child((PointLight { color: Color::srgb(0.75, 1.0, 0.8), intensity: 250_000.0, range: 22.0, ..default() }, Visibility::Hidden, Lamp));
    let glow = |c: Color| StandardMaterial { base_color: c, unlit: true, fog_enabled: false, ..default() };
    cmd.insert_resource(Fx {
        beam: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        bullet: mats.add(glow(Color::srgb(1.0, 0.85, 0.5))),
        laser: mats.add(glow(Color::srgb(1.0, 0.08, 0.04))),
    });
    log.say("Thirty-one years under Landakot. The air scrubbers are dead. Time to go.");
    log.say("Someone lights a fire in Hallgrímskirkja every night. Follow the tower.");
}

fn cursor(mode: Res<Mode>, mut c: Single<&mut CursorOptions, With<PrimaryWindow>>, mouse: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>, mut free: Local<bool>) {
    if keys.just_pressed(KeyCode::Escape) && *mode == Mode::Play {
        *free = true;
    }
    if mouse.just_pressed(MouseButton::Left) {
        *free = false;
    }
    let want = if *free { CursorGrabMode::None } else { CursorGrabMode::Locked };
    // Browsers release the mouse on Esc without telling us, so every click asks again.
    if c.grab_mode != want || mouse.just_pressed(MouseButton::Left) {
        c.grab_mode = want;
        c.visible = *free;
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
        (pos.x, pos.z) = (p.x, p.y);
        let f = solids.floor(city, p, pos.y + 0.5);
        if f > pos.y {
            pos.y = f;
        }
    }
    pos
}

fn walk(mut pl: ResMut<Player>, city: Res<City>, solids: Res<Solids>, chunks: Res<Chunks>, mode: Res<Mode>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<AccumulatedMouseMotion>, buttons: Res<ButtonInput<MouseButton>>, time: Res<Time>) {
    let dt = time.delta_secs().min(0.1);
    if pl.dead > 0.0 || !chunks.settled && solids.is_changed() && time.elapsed_secs() < 3.0 {
        return;
    }
    let mut dir = Vec2::ZERO;
    let mut run = false;
    if *mode == Mode::Play {
        let zoom = if buttons.pressed(MouseButton::Right) { 0.5 } else { 1.0 };
        pl.yaw -= mouse.delta.x * 0.0022 * zoom;
        pl.pitch = (pl.pitch - mouse.delta.y * 0.0022 * zoom).clamp(-1.54, 1.54);
        let (f, r) = (Vec2::new(-pl.yaw.sin(), -pl.yaw.cos()), Vec2::new(pl.yaw.cos(), -pl.yaw.sin()));
        for (k, d) in [(KeyCode::KeyW, f), (KeyCode::KeyS, -f), (KeyCode::KeyD, r), (KeyCode::KeyA, -r)] {
            if keys.pressed(k) {
                dir += d;
            }
        }
        run = keys.pressed(KeyCode::ShiftLeft) && dir != Vec2::ZERO && pl.ap > 1.0;
        if keys.just_pressed(KeyCode::Space) && pl.grounded {
            pl.vy = 4.8;
            pl.grounded = false;
        }
    }
    let wet = city.water(pl.pos.xz()).is_some_and(|w| pl.pos.y < w - 0.6);
    let speed = if run { 6.8 } else { 4.2 } * if wet { 0.5 } else { 1.0 } * if pl.bag.weight() > CARRY { 0.45 } else { 1.0 };
    pl.ap = (pl.ap + if run { -11.0 } else { 14.0 } * dt).clamp(0.0, 100.0);
    let was = pl.pos.y;
    let mut p = slide(&city, &solids, pl.pos, dir.normalize_or_zero() * speed * dt, RADIUS, HEIGHT);
    // Stay on the map.
    let edge = Vec2::from(city.half) - 25.0;
    (p.x, p.z) = (p.x.clamp(-edge.x, edge.x), p.z.clamp(-edge.y, edge.y));
    if p.y > was && pl.vy < 0.0 {
        pl.vy = 0.0;
    }
    pl.vy -= 14.0 * dt;
    let mut y = p.y + pl.vy * dt;
    let floor = solids.floor(&city, p.xz(), p.y + 0.5).max(city.water(p.xz()).map_or(f32::MIN, |w| w - 1.2)); // you float
    if pl.vy > 0.0 {
        let c = solids.ceiling(p.xz(), p.y + HEIGHT - 0.2);
        if y + HEIGHT > c {
            y = c - HEIGHT;
            pl.vy = 0.0;
        }
    }
    let snap = if pl.grounded { 0.35 } else { 0.0 };
    if y <= floor + if pl.vy <= 0.0 { snap } else { 0.0 } {
        if pl.vy < -11.0 {
            let v = -pl.vy - 11.0;
            pl.hurt(v * v * 2.0);
        }
        y = floor;
        pl.vy = 0.0;
        pl.grounded = true;
    } else {
        pl.grounded = false;
    }
    p.y = y;
    pl.pos = p;
}

/// Radiation at a point, including shelter from being indoors.
pub fn rads_at(pos: Vec3, city: &City, blast: &Blast, solids: &Solids) -> f32 {
    let mut r = blast.rads(pos.xz());
    if solids.ceiling(pos.xz(), pos.y + 1.5) < pos.y + 12.0 {
        r *= 0.4;
    }
    if city.water(pos.xz()).is_some_and(|w| pos.y < w - 0.2) {
        r += 4.0;
    }
    r
}

fn radiation(mut pl: ResMut<Player>, city: Res<City>, blast: Res<Blast>, solids: Res<Solids>, barrels: Query<&PropEnt>, time: Res<Time>, mut cmd: Commands, snd: Res<Sounds>, mut tick: Local<f32>, mode: Res<Mode>) {
    let mut r = rads_at(pl.pos, &city, &blast, &solids);
    for p in &barrels {
        if p.0.kind == PropKind::RadBarrel {
            r += 7.0 * (1.0 - p.0.pos.distance(pl.pos) / 4.5).max(0.0);
        }
    }
    pl.rad_rate = r;
    if pl.dead > 0.0 || *mode != Mode::Play {
        return;
    }
    pl.rads = (pl.rads + r * time.delta_secs()).min(1000.0);
    // Geiger counter: random clicks, busier with dose.
    *tick -= time.delta_secs() * r;
    if *tick < 0.0 && r > 0.0 {
        *tick = -(1.0 - fastrand(time.elapsed_secs())).max(0.01).ln() * 0.35;
        snd.play(&mut cmd, Sound::Click, 0.35);
    }
}
/// Cheap per-frame randomness, for things that needn't be repeatable.
pub fn fastrand(t: f32) -> f32 {
    Rng(t.to_bits() as u64 * 7919).f()
}

fn health(mut pl: ResMut<Player>, mut mode: ResMut<Mode>, mut log: ResMut<Log>, church: Res<Church>, time: Res<Time>) {
    if pl.pos.xz().distance(church.at(0.0, 30.0)) < 15.0 {
        pl.safe = up(church.at(0.0, 14.0), church.y);
    }
    if pl.dead > 0.0 {
        pl.dead -= time.delta_secs();
        if pl.dead <= 0.0 {
            // Someone drags you home.
            pl.dead = 0.0;
            pl.pos = pl.safe;
            pl.rads = pl.rads.min(300.0);
            pl.hp = pl.max_hp() * 0.6;
            log.say("You come round somewhere familiar.");
        }
        return;
    }
    pl.hp = pl.hp.min(pl.max_hp());
    if pl.hp <= 0.0 {
        pl.hp = 0.0;
        pl.dead = 4.0;
        *mode = Mode::Play;
    }
}

/// Find what the crosshair is on.
fn target(pl: Res<Player>, mode: Res<Mode>, props: Query<&PropEnt>, npcs: Query<(&Npc, &Transform)>, containers: Res<Containers>, city: Res<City>, solids: Res<Solids>, mut t: ResMut<Target>) {
    *t = Target::default();
    if *mode != Mode::Play || pl.dead > 0.0 {
        return;
    }
    let (o, d) = (pl.eye(), pl.look());
    let mut best = f32::MAX;
    let mut test = |c: Vec3, r: f32, reach: f32| {
        let along = (c - o).dot(d);
        let off = (c - o - d * along).length();
        if along < 0.0 || along > reach || off > r || off / r + along * 0.2 > best || !solids.sees(&city, o, o + (c - o) * (1.0 - r.min(0.8) / (c - o).length()).max(0.1)) {
            return false;
        }
        best = off / r + along * 0.2;
        true
    };
    for p in &props {
        let p = &p.0;
        let (c, r) = match p.kind {
            PropKind::Item(_) | PropKind::Note(_) => (p.pos + Vec3::Y * 0.1, 0.3),
            PropKind::Container | PropKind::Bench => (p.pos + Vec3::Y * 0.4, 0.65),
            _ => continue,
        };
        if p.pos.distance_squared(pl.pos) < 14.0 && test(c, r, 2.9) {
            t.prompt = match p.kind {
                PropKind::Item(i) => format!("E) TAKE\n{}", i.def().name),
                PropKind::Note(n) => format!("E) READ\n{}", NOTES[n].title),
                PropKind::Bench => "E) USE\nWorkbench".into(),
                _ => format!("E) SEARCH\n{}{}", container_name(p.model), if containers.0.get(&p.id).is_some_and(|b| b.0.is_empty()) { " [Empty]" } else { "" }),
            };
            t.what = Some(Hovered::Prop(p.clone()));
        }
    }
    for (n, tf) in &npcs {
        if n.hp <= 0.0 && test(tf.translation + Vec3::Y * 0.3, 0.8, 3.0) {
            t.prompt = format!("E) SEARCH\n{}{}", n.kind.name(), if containers.0.get(&n.id).is_some_and(|b| b.0.is_empty()) { " [Empty]" } else { "" });
            t.what = Some(Hovered::Corpse(n.id, n.kind));
        } else if let Kind::Survivor(w) = n.kind
            && test(tf.translation + Vec3::Y * 1.3, 0.6, 3.5)
        {
            t.prompt = format!("E) TALK\n{}", w.name());
            t.what = Some(Hovered::Person(w));
        }
    }
}
fn container_name(m: &str) -> &'static str {
    match m {
        "metal_tool_chest" => "Tool Chest",
        "old_military_crate" => "Military Crate",
        "wooden_crate_01" => "Wooden Crate",
        "metal_trash_can" => "Rubbish Bin",
        "painted_wooden_cabinet" => "Cabinet",
        "metal_office_desk" => "Desk",
        "electric_stove" => "Stove",
        _ => "Container",
    }
}

#[allow(clippy::too_many_arguments)]
fn interact(keys: Res<ButtonInput<KeyCode>>, mut pl: ResMut<Player>, mut mode: ResMut<Mode>, target: Res<Target>, mut boxes: ResMut<Containers>, mut chunks: ResMut<Chunks>, mut log: ResMut<Log>, mut cmd: Commands, snd: Res<Sounds>) {
    if *mode != Mode::Play || !keys.just_pressed(KeyCode::KeyE) {
        return;
    }
    match &target.what {
        Some(Hovered::Prop(p)) => match p.kind {
            PropKind::Item(i) => {
                let n = stack(i, &mut Rng::new(p.id));
                pl.bag.add(i, n);
                chunks.taken.insert(p.id);
                log.say(if n > 1 { format!("{} ({n}) added.", i.def().name) } else { format!("{} added.", i.def().name) });
                snd.play(&mut cmd, Sound::Pick, 0.4);
            }
            PropKind::Note(n) => *mode = Mode::Note(n),
            PropKind::Bench => *mode = Mode::Craft,
            _ => {
                boxes.0.entry(p.id).or_insert_with(|| loot_bag(&p.usage, &mut Rng::new(p.id)));
                *mode = Mode::Loot(p.id);
            }
        },
        Some(Hovered::Corpse(id, kind)) => {
            boxes.0.entry(*id).or_insert_with(|| kind.loot(&mut Rng::new(*id)));
            *mode = Mode::Loot(*id);
        }
        Some(Hovered::Person(w)) => *mode = Mode::Talk(*w, 0),
        None => {}
    }
}

#[allow(clippy::too_many_arguments)]
pub fn fight(mut pl: ResMut<Player>, mode: Res<Mode>, keys: Res<ButtonInput<KeyCode>>, mouse: Res<ButtonInput<MouseButton>>, mut npcs: Query<(&mut Npc, &Transform)>, city: Res<City>, solids: Res<Solids>, fx: Res<Fx>, mut log: ResMut<Log>, mut cmd: Commands, snd: Res<Sounds>, time: Res<Time>, mut busy: Local<bool>) {
    let dt = time.delta_secs();
    pl.cooldown = (pl.cooldown - dt).max(0.0);
    // The click that closes a menu or grabs the mouse must not fire.
    let playing = *mode == Mode::Play && pl.dead == 0.0;
    if !playing {
        *busy = true;
        return;
    }
    if *busy {
        *busy = mouse.pressed(MouseButton::Left);
        return;
    }
    for (k, w) in [(KeyCode::Digit1, Item::Crowbar), (KeyCode::Digit2, Item::Pistol), (KeyCode::Digit3, Item::Rifle)] {
        if keys.just_pressed(k) && pl.bag.count(w) > 0 {
            pl.weapon = w;
            pl.reload = 0.0;
        }
    }
    let item = pl.weapon;
    let w = item.weapon().unwrap();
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
        if loaded < w.clip && pl.bag.count(ammo) > 0 && (keys.just_pressed(KeyCode::KeyR) || loaded == 0 && mouse.just_pressed(MouseButton::Left)) {
            pl.reload = 1.6;
            snd.play(&mut cmd, Sound::Reload, 0.5);
            return;
        }
    }
    let trigger = if w.ammo.is_some() { mouse.just_pressed(MouseButton::Left) } else { mouse.pressed(MouseButton::Left) };
    if !trigger || pl.cooldown > 0.0 {
        return;
    }
    if w.ammo.is_some() {
        if loaded == 0 {
            log.say("Out of ammo.");
            return;
        }
        pl.clip.insert(item, loaded - 1);
        snd.play(&mut cmd, if item == Item::Rifle { Sound::Rifle } else { Sound::Shot }, 0.6);
    } else {
        snd.play(&mut cmd, Sound::Swing, 0.4);
    }
    pl.cooldown = w.delay;
    let (o, mut d) = (pl.eye(), pl.look());
    let t = time.elapsed_secs();
    let spread = w.spread * if mouse.pressed(MouseButton::Right) { 0.35 } else { 1.0 };
    d = (d + Vec3::new(fastrand(t) - 0.5, fastrand(t + 1.3) - 0.5, fastrand(t + 2.7) - 0.5) * 2.0 * spread).normalize();
    let mut reach = solids.ray(&city, o, d, w.range).unwrap_or(w.range);
    let mut hit = None;
    for (n, tf) in &npcs {
        if n.hp > 0.0 && let Some((t, head)) = n.kind.ray(tf.translation, o, d, if w.ammo.is_none() { 0.35 } else { 0.0 }) && t < reach {
            reach = t;
            hit = Some((n.id, head));
        }
    }
    if w.ammo.is_some() {
        let q = Quat::from_euler(EulerRot::YXZ, pl.yaw, pl.pitch, 0.0);
        fx.beam(&mut cmd, o + q * Vec3::new(0.18, -0.14, -0.6), o + d * reach, false);
    }
    for (mut n, tf) in &mut npcs {
        if let Some((id, head)) = hit && n.id == id {
            n.hurt(w.damage * if head { 2.0 } else { 1.0 });
            snd.play(&mut cmd, Sound::Hit, 0.6);
            if n.hp <= 0.0 {
                log.say(format!("{} killed.", n.kind.name()));
            }
        }
        // Gunfire carries.
        if w.ammo.is_some() && tf.translation.distance(pl.pos) < 45.0 {
            n.alert = n.alert.max(8.0);
        }
    }
}

fn camera(mut cmd: Commands, pl: Res<Player>, assets: Res<AssetServer>, mouse: Res<ButtonInput<MouseButton>>, mode: Res<Mode>, cam: Single<(Entity, &mut Transform, &mut Projection), (With<Camera3d>, Without<ViewModel>)>, mut view: Query<(Entity, &ViewModel, &mut Transform), Without<Camera3d>>) {
    let (cam, mut t, mut proj) = cam.into_inner();
    t.translation = if pl.dead > 0.0 { pl.pos + Vec3::Y * 0.3 } else { pl.eye() };
    t.rotation = Quat::from_euler(EulerRot::YXZ, pl.yaw, pl.pitch, if pl.dead > 0.0 { 1.3 } else { 0.0 });
    let zoom = mouse.pressed(MouseButton::Right) && *mode == Mode::Play;
    if let Projection::Perspective(p) = &mut *proj {
        p.fov = if !zoom { 65f32 } else if pl.weapon == Item::Rifle { 22.0 } else { 42.0 }.to_radians();
    }
    let mut have = false;
    for (e, v, mut t) in &mut view {
        if v.0 != pl.weapon {
            cmd.entity(e).despawn();
            continue;
        }
        have = true;
        *t = hold(pl.weapon, if v.0 == Item::Crowbar { pl.cooldown / 0.55 } else { 0.0 }, pl.reload);
    }
    if !have {
        cmd.spawn((SceneRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{}.glb", pl.weapon.def().model)))), hold(pl.weapon, 0.0, 0.0), ViewModel(pl.weapon), ChildOf(cam)));
    }
}
/// Where the weapon sits in view. Guns are modelled pointing along +x.
fn hold(w: Item, swing: f32, reload: f32) -> Transform {
    let dip = if reload > 0.0 { -0.35 } else { 0.0 };
    match w {
        Item::Crowbar => {
            let s = (swing * std::f32::consts::PI).sin();
            Transform::from_xyz(0.32 - s * 0.25, -0.22, -0.55 - s * 0.2).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.3, -0.35 - s * 1.3, 0.15))
        }
        Item::Rifle => Transform::from_xyz(0.17, -0.19, -0.42).with_rotation(Quat::from_euler(EulerRot::XYZ, dip, 90f32.to_radians(), 0.0)),
        _ => Transform::from_xyz(0.17, -0.17, -0.45).with_rotation(Quat::from_euler(EulerRot::XYZ, dip, 90f32.to_radians(), 0.0)),
    }
}

fn lamp(keys: Res<ButtonInput<KeyCode>>, mode: Res<Mode>, mut v: Single<&mut Visibility, With<Lamp>>) {
    if keys.just_pressed(KeyCode::KeyF) && *mode == Mode::Play {
        v.toggle_inherited_hidden();
    }
}
fn tracers(mut cmd: Commands, mut q: Query<(Entity, &mut Tracer)>, time: Res<Time>) {
    for (e, mut t) in &mut q {
        t.0 -= time.delta_secs();
        if t.0 < 0.0 {
            cmd.entity(e).despawn();
        }
    }
}
