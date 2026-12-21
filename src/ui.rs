//! Fallout-style green terminal HUD, handheld menu (items, map), looting, crafting and dialogue.
use crate::blast::Blast;
use crate::city::*;
use crate::items::*;
use crate::notes::NOTES;
use crate::player::*;
use crate::quest::*;
use crate::sound::*;
use crate::world::*;
use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::render::render_resource::*;
use std::collections::BTreeSet;

const GREEN: Color = Color::srgb(0.1, 1.0, 0.5);
const DIM: Color = Color::srgba(0.1, 1.0, 0.5, 0.25);
const MAP_H: f32 = 560.0;

#[derive(Component, Clone, Copy, PartialEq)]
enum Slot {
    Hp, Ap, Rads, Ammo, Prompt, Log, Compass, Objective, Panel, Title, Body, Help, MapArea, MapYou, Dead, Cross, Hurt,
}
#[derive(Component)]
struct MapPin;
/// Highlighted row in whichever list is open.
#[derive(Resource, Default)]
struct Cursor(usize);
/// Named places the player has reached.
#[derive(Resource, Default)]
pub struct Found(pub BTreeSet<String>);

pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cursor>().init_resource::<Found>().init_resource::<Quest>().add_systems(PostStartup, setup).add_systems(Update, (discover, menus, hud, panel).chain().after(fight));
    }
}

fn text(font: &Handle<Font>, size: f32) -> (Text, TextFont, TextColor) {
    (Text::default(), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(GREEN))
}
fn abs(l: Val, r: Val, t: Val, b: Val) -> Node {
    Node { position_type: PositionType::Absolute, left: l, right: r, top: t, bottom: b, ..default() }
}

fn setup(mut cmd: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>, city: Res<City>, blast: Res<Blast>, cover: Res<Cover>) {
    let f: Handle<Font> = assets.load("fonts/mono.ttf");
    let a = Val::Auto;
    let bar = |cmd: &mut Commands, node: Node, s: Slot| {
        cmd.spawn((Node { width: px(230), height: px(12), padding: UiRect::all(px(2)), ..node }, BackgroundColor(DIM))).with_child((Node { width: percent(100), height: percent(100), ..default() }, BackgroundColor(GREEN), s));
    };
    bar(&mut cmd, abs(px(40), a, a, px(36)), Slot::Hp);
    bar(&mut cmd, abs(a, px(40), a, px(36)), Slot::Ap);
    cmd.spawn((text(&f, 17.0), abs(px(40), a, a, px(74)), Slot::Compass));
    cmd.spawn((text(&f, 17.0), abs(px(40), a, a, px(52)), Slot::Rads));
    cmd.spawn((text(&f, 22.0), abs(a, px(40), a, px(54)), Slot::Ammo));
    cmd.spawn((text(&f, 17.0), Node { max_width: px(460), ..abs(px(40), a, px(32), a) }, Slot::Log));
    cmd.spawn((text(&f, 16.0), abs(a, px(40), px(32), a), Slot::Objective));
    let centre = |t: f32| Node { justify_content: JustifyContent::Center, ..abs(px(0), px(0), percent(t), a) };
    cmd.spawn(centre(58.0)).with_child((text(&f, 20.0), TextLayout::new_with_justify(Justify::Center), Slot::Prompt));
    cmd.spawn(centre(42.0)).with_child((text(&f, 34.0), TextLayout::new_with_justify(Justify::Center), Slot::Dead));
    cmd.spawn((Node { width: percent(100), height: percent(100), justify_content: JustifyContent::Center, align_items: AlignItems::Center, position_type: PositionType::Absolute, ..default() }, Slot::Cross))
        .with_child((Node { width: px(5), height: px(5), ..default() }, BackgroundColor(GREEN)));
    cmd.spawn((Node { width: percent(100), height: percent(100), position_type: PositionType::Absolute, ..default() }, BackgroundColor(Color::NONE), Slot::Hurt));

    // ---- the panel, shared by every menu
    let map = images.add(map_image(&city, &blast, &cover));
    let map_w = MAP_H * city.half[0] / city.half[1];
    cmd.spawn((
        Node { width: percent(100), height: percent(100), position_type: PositionType::Absolute, justify_content: JustifyContent::Center, align_items: AlignItems::Center, display: Display::None, ..default() },
        BackgroundColor(Color::srgb(0.0, 0.03, 0.015)),
        GlobalZIndex(1),
        Slot::Panel,
    ))
    .with_children(|p| {
        p.spawn((Node { width: px(940), height: px(690), padding: UiRect::all(px(24)), border: UiRect::all(px(2)), flex_direction: FlexDirection::Column, row_gap: px(12), ..default() }, BorderColor::all(GREEN))).with_children(|p| {
            p.spawn((text(&f, 24.0), Slot::Title));
            p.spawn((text(&f, 18.0), Node { flex_grow: 1.0, ..default() }, Slot::Body));
            p.spawn((Node { width: px(map_w), height: px(MAP_H), align_self: AlignSelf::Center, display: Display::None, ..default() }, ImageNode::new(map), Slot::MapArea)).with_child((Node { width: px(10), height: px(10), ..abs(px(0), a, px(0), a) }, BackgroundColor(Color::srgb(1.0, 0.8, 0.2)), Slot::MapYou));
            p.spawn((text(&f, 16.0), Slot::Help));
        });
    });
}

/// Top-down map drawn from the same data as the world.
fn map_image(city: &City, blast: &Blast, cover: &Cover) -> Image {
    let (h, half) = (900u32, Vec2::from(city.half));
    let w = (h as f32 * half.x / half.y) as u32;
    let mut d = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = Vec2::new((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32) * 2.0 * half - half;
            let k = if city.water(p).is_some() {
                0.02
            } else if p.distance(blast.zero) < blast.crater_r {
                0.75
            } else if let Some(b) = city.building_at(p) {
                if blast.damage[b].amount > 0.95 { 0.2 } else { 0.42 }
            } else if cover.at(p).x > 0.4 {
                0.14
            } else {
                0.08
            };
            d.extend([(25.0 * k) as u8, (255.0 * k) as u8, (128.0 * k) as u8, 255]);
        }
    }
    Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, d, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn discover(pl: Res<Player>, city: Res<City>, mut found: ResMut<Found>, mut log: ResMut<Log>, mut chunks: ResMut<Chunks>, quest: Res<Quest>, mut placed: Local<bool>) {
    for (n, p) in &city.places {
        if v(p).distance(pl.pos.xz()) < 55.0 && !found.0.contains(n) {
            found.0.insert(n.clone());
            log.say(format!("DISCOVERED: {}", n.to_uppercase()));
        }
    }
    // The quest item appears in Harpa once someone has told you about it.
    if *quest == Quest::GetController && !*placed {
        *placed = true;
        chunks.add_quest_item(&city);
    }
}

/// Rows of the open list.
fn rows(mode: Mode, pl: &Player, boxes: &Containers, quest: Quest) -> Vec<String> {
    let count = |i: &Item, n: &u32| if *n > 1 { format!("{} ({n})", i.def().name) } else { i.def().name.to_string() };
    match mode {
        Mode::Items => pl
            .bag
            .0
            .iter()
            .map(|(i, n)| {
                let d = i.def();
                let info = match d.usage {
                    Use::Weapon(w) => format!("DMG {:.0}{}", w.damage, if pl.weapon == *i { "  [EQUIPPED]" } else { "" }),
                    Use::Aid(h, r) if r < 0.0 => format!("{r:.0} RADS{}", if h > 0.0 { format!("  +{h:.0} HP") } else { String::new() }),
                    Use::Aid(h, r) => format!("+{h:.0} HP{}", if r > 0.0 { format!("  +{r:.0} RADS") } else { String::new() }),
                    Use::Junk(p) => p.iter().map(|(i, n)| format!("{} {n}", i.def().name)).collect::<Vec<_>>().join(", "),
                    _ if *i == Item::ArmourPlate => "-12% damage taken (up to 3)".into(),
                    _ => String::new(),
                };
                format!("{:<30}{:>6.1}  {info}", count(i, n), d.weight * *n as f32)
            })
            .collect(),
        Mode::Loot(id) => boxes.0.get(&id).map(|b| b.0.iter().map(|(i, n)| count(i, n)).collect()).unwrap_or_default(),
        Mode::Craft => std::iter::once("BREAK DOWN ALL JUNK".to_string())
            .chain(RECIPES.iter().map(|r| {
                let ok = r.needs.iter().all(|(i, n)| pl.bag.count(*i) >= *n);
                format!("{} {:<30}{}", if ok { "+" } else { "-" }, count(&r.makes.0, &r.makes.1), r.needs.iter().map(|(i, n)| format!("{} {}/{n}", i.def().name, pl.bag.count(*i))).collect::<Vec<_>>().join("  "))
            }))
            .collect(),
        Mode::Talk(w, n) => line(w, n, quest, &pl.bag).1.iter().map(|x| x.0.to_string()).collect(),
        _ => vec![],
    }
}

#[allow(clippy::too_many_arguments)]
fn menus(keys: Res<ButtonInput<KeyCode>>, wheel: Res<AccumulatedMouseScroll>, mut mode: ResMut<Mode>, mut cur: ResMut<Cursor>, mut pl: ResMut<Player>, mut boxes: ResMut<Containers>, mut quest: ResMut<Quest>, mut log: ResMut<Log>, snd: Res<Sounds>, mut cmd: Commands, mut last: Local<Mode>) {
    if keys.just_pressed(KeyCode::Tab) || keys.just_pressed(KeyCode::Escape) && *mode != Mode::Play {
        *mode = if *mode == Mode::Play && pl.dead == 0.0 { Mode::Items } else { Mode::Play };
        cur.0 = 0;
        *last = *mode;
        return;
    }
    if keys.just_pressed(KeyCode::KeyM) && matches!(*mode, Mode::Play | Mode::Items | Mode::Map) {
        *mode = if *mode == Mode::Map { Mode::Play } else { Mode::Map };
    }
    if matches!(*mode, Mode::Items | Mode::Map) && (keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::KeyD)) {
        *mode = if *mode == Mode::Items { Mode::Map } else { Mode::Items };
    }
    // A menu opened this frame must not also react to the key that opened it.
    if *last != *mode {
        *last = *mode;
        cur.0 = 0;
        return;
    }
    if *mode == Mode::Play {
        return;
    }
    let n = rows(*mode, &pl, &boxes, *quest).len();
    let up = keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) || wheel.delta.y > 0.0;
    let down = keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) || wheel.delta.y < 0.0;
    if up {
        cur.0 = cur.0.saturating_sub(1);
    }
    if down {
        cur.0 += 1;
    }
    cur.0 = cur.0.min(n.saturating_sub(1));
    let ok = keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::Enter);
    match *mode {
        Mode::Items => {
            let Some(i) = pl.bag.0.keys().nth(cur.0).copied() else { return };
            if keys.just_pressed(KeyCode::KeyX) && !matches!(i.def().usage, Use::Quest) {
                let n = pl.bag.count(i);
                let lone = pl.weapon == i;
                if !lone {
                    pl.bag.take(i, n);
                    log.say(format!("{} discarded.", i.def().name));
                }
            }
            if ok {
                match i.def().usage {
                    Use::Weapon(_) => {
                        pl.weapon = i;
                        pl.reload = 0.0;
                    }
                    Use::Aid(h, r) => {
                        pl.bag.take(i, 1);
                        pl.rads = (pl.rads + r).clamp(0.0, 1000.0);
                        pl.hp = (pl.hp + h).min(pl.max_hp());
                        snd.play(&mut cmd, Sound::Pick, 0.4);
                    }
                    _ => {}
                }
            }
        }
        Mode::Note(_) if ok => {
            *mode = Mode::Play;
            *last = Mode::Play;
        }
        Mode::Loot(id) => {
            let Some(b) = boxes.0.get_mut(&id) else { return };
            let take: Vec<(Item, u32)> = if keys.just_pressed(KeyCode::KeyR) {
                b.0.iter().map(|(i, n)| (*i, *n)).collect()
            } else if ok {
                b.0.iter().nth(cur.0).map(|(i, n)| (*i, *n)).into_iter().collect()
            } else {
                return;
            };
            for (i, n) in &take {
                b.take(*i, *n);
                pl.bag.add(*i, *n);
            }
            if !take.is_empty() {
                snd.play(&mut cmd, Sound::Pick, 0.4);
            }
            if b.0.is_empty() {
                *mode = Mode::Play;
                *last = Mode::Play;
            }
        }
        Mode::Craft if ok && cur.0 == 0 => {
            let got = pl.bag.scrap();
            for (i, n) in &got.0 {
                log.say(format!("+{n} {}", i.def().name));
            }
            snd.play(&mut cmd, Sound::Reload, 0.5);
        }
        Mode::Craft if ok => {
            let r = &RECIPES[cur.0 - 1];
            if r.needs.iter().all(|(i, n)| pl.bag.count(*i) >= *n) {
                for (i, n) in r.needs {
                    pl.bag.take(*i, *n);
                }
                pl.bag.add(r.makes.0, r.makes.1);
                log.say(format!("Made {}.", r.makes.0.def().name));
                snd.play(&mut cmd, Sound::Reload, 0.5);
            }
        }
        Mode::Talk(w, node) if ok => {
            let act = line(w, node, *quest, &pl.bag).1[cur.0].1;
            *mode = choose(act, w, &mut quest, &mut pl, &mut log);
            *last = *mode;
            cur.0 = 0;
        }
        _ => {}
    }
}

/// One line of compass: heading letters, plus a marker for the quest and found places.
fn compass(pl: &Player, city: &City, found: &Found, quest: Option<&str>) -> String {
    const N: i32 = 33;
    let mut s = vec!['-'; N as usize];
    let mut put = |ang: f32, c: char| {
        // ang: clockwise from north. yaw is counter-clockwise from north.
        let d = (ang + pl.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let k = (d / 1.7 * N as f32 / 2.0).round() as i32 + N / 2;
        if (0..N).contains(&k) {
            s[k as usize] = c;
        }
    };
    let q = std::f32::consts::FRAC_PI_2;
    for k in 0..8 {
        put(k as f32 * q / 2.0, '|');
    }
    let bearing = |p: Vec2| {
        let d = p - pl.pos.xz();
        d.x.atan2(-d.y)
    };
    for n in &found.0 {
        if v(&city.places[n]).distance(pl.pos.xz()) < 350.0 {
            put(bearing(city.place(n)), 'o');
        }
    }
    for (k, c) in ['N', 'E', 'S', 'W'].into_iter().enumerate() {
        put(k as f32 * q, c);
    }
    if let Some(n) = quest {
        put(bearing(city.place(n)), 'V');
    }
    format!("[{}]", s.into_iter().collect::<String>())
}

#[allow(clippy::too_many_arguments)]
fn hud(pl: Res<Player>, mode: Res<Mode>, target: Res<Target>, mut log: ResMut<Log>, quest: Res<Quest>, found: Res<Found>, city: Res<City>, time: Res<Time>, mut q: Query<(&Slot, &mut Node, Option<&mut Text>, Option<&mut BackgroundColor>)>, mut hurt: Local<(f32, f32)>) {
    for l in &mut log.0 {
        l.1 -= time.delta_secs();
    }
    log.0.retain(|l| l.1 > 0.0);
    if pl.hp < hurt.0 - 1.0 {
        hurt.1 = 0.25;
    }
    *hurt = (pl.hp, (hurt.1 - time.delta_secs()).max(0.0));
    let play = *mode == Mode::Play;
    for (s, mut node, text, bg) in &mut q {
        let t = match s {
            Slot::Hp => {
                node.width = percent(pl.hp.max(0.0));
                continue;
            }
            Slot::Ap => {
                node.width = percent(pl.ap);
                continue;
            }
            Slot::Cross => {
                node.display = if play && pl.dead == 0.0 { Display::Flex } else { Display::None };
                continue;
            }
            Slot::Hurt => {
                if let Some(mut b) = bg {
                    b.0 = Color::srgba(0.6, 0.0, 0.0, hurt.1);
                }
                continue;
            }
            Slot::Rads => if pl.rad_rate > 0.05 { format!("HP {:.0}/{:.0}   RADS {:.0}  +{:.1}/s", pl.hp.max(0.0), pl.max_hp(), pl.rads, pl.rad_rate) } else { format!("HP {:.0}/{:.0}   RADS {:.0}", pl.hp.max(0.0), pl.max_hp(), pl.rads) },
            Slot::Ammo => match pl.weapon.weapon().and_then(|w| w.ammo) {
                Some(_) if pl.reload > 0.0 => "RELOADING".into(),
                Some(a) => format!("{} / {}", pl.clip.get(&pl.weapon).copied().unwrap_or(0), pl.bag.count(a)),
                None => String::new(),
            },
            Slot::Prompt => target.prompt.clone(),
            Slot::Dead => if pl.dead > 0.0 { "YOU ARE DEAD".into() } else { String::new() },
            Slot::Log => log.0.iter().map(|l| l.0.clone()).collect::<Vec<_>>().join("\n"),
            Slot::Objective => quest.objective(&pl.bag).into(),
            Slot::Compass => compass(&pl, &city, &found, quest.marker(&pl.bag)),
            _ => continue,
        };
        if let Some(mut x) = text && x.0 != t {
            x.0 = t;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn panel(mut cmd: Commands, mode: Res<Mode>, cur: Res<Cursor>, pl: Res<Player>, boxes: Res<Containers>, quest: Res<Quest>, city: Res<City>, found: Res<Found>, assets: Res<AssetServer>, mut q: Query<(Entity, &Slot, &mut Node, Option<&mut Text>)>, pins: Query<Entity, With<MapPin>>, mut was: Local<Mode>) {
    let map_opened = *mode == Mode::Map && *was != Mode::Map;
    *was = *mode;
    if map_opened {
        pins.iter().for_each(|e| cmd.entity(e).despawn());
    }
    let half = Vec2::from(city.half);
    let pct = |p: Vec2| (p + half) / (2.0 * half) * 100.0;
    let list = rows(*mode, &pl, &boxes, *quest);
    const SHOW: usize = 24;
    let from = cur.0.saturating_sub(SHOW - 4).min(list.len().saturating_sub(SHOW));
    let list = list.iter().enumerate().skip(from).take(SHOW).map(|(i, r)| format!("{} {r}", if i == cur.0 { ">" } else { " " })).collect::<Vec<_>>().join("\n");
    for (e, s, mut node, text) in &mut q {
        let t = match s {
            Slot::Panel => {
                node.display = if *mode == Mode::Play { Display::None } else { Display::Flex };
                continue;
            }
            Slot::MapArea => {
                node.display = if *mode == Mode::Map { Display::Flex } else { Display::None };
                if map_opened {
                    let f: Handle<Font> = assets.load("fonts/mono.ttf");
                    for n in &found.0 {
                        let p = pct(city.place(n));
                        cmd.entity(e).with_child((Text::new(format!("+ {n}")), TextFont { font: f.clone(), font_size: 13.0, ..default() }, TextColor(GREEN), Node { margin: UiRect { left: px(-4), top: px(-8), ..default() }, ..abs(percent(p.x), Val::Auto, percent(p.y), Val::Auto) }, MapPin));
                    }
                    if let Some(n) = quest.marker(&pl.bag) {
                        let p = pct(city.place(n));
                        cmd.entity(e).with_child((Node { width: px(9), height: px(9), margin: UiRect { left: px(-4), top: px(-4), ..default() }, ..abs(percent(p.x), Val::Auto, percent(p.y), Val::Auto) }, BackgroundColor(Color::srgb(1.0, 0.3, 0.2)), MapPin));
                    }
                }
                continue;
            }
            Slot::MapYou => {
                let p = pct(pl.pos.xz());
                (node.left, node.top) = (percent(p.x - 0.8), percent(p.y - 0.8));
                continue;
            }
            Slot::Title => match *mode {
                Mode::Items => format!("[ITEMS]  MAP      WEIGHT {:.0}/80   HP {:.0}/{:.0}   RADS {:.0}", pl.bag.weight(), pl.hp, pl.max_hp(), pl.rads),
                Mode::Map => " ITEMS  [MAP]     YELLOW: you   RED: objective".into(),
                Mode::Craft => "WORKBENCH".into(),
                Mode::Loot(_) => "CONTENTS".into(),
                Mode::Talk(w, _) => w.name().to_uppercase(),
                Mode::Note(n) => NOTES[n].title.into(),
                Mode::Play => String::new(),
            },
            Slot::Body => {
                node.display = if *mode == Mode::Map { Display::None } else { Display::Flex };
                match *mode {
                    Mode::Talk(w, n) => format!("{}\n\n{list}", line(w, n, *quest, &pl.bag).0),
                    Mode::Note(n) => NOTES[n].body.into(),
                    Mode::Loot(_) if list.is_empty() => "Empty.".into(),
                    _ => list.clone(),
                }
            }
            Slot::Help => match *mode {
                Mode::Items => "W/S or wheel: select   E: use/equip   X: discard   A/D: page   TAB: close",
                Mode::Map => "A/D: page   TAB: close",
                Mode::Craft => "W/S or wheel: select   E: make   TAB: close",
                Mode::Loot(_) => "W/S or wheel: select   E: take   R: take all   TAB: close",
                Mode::Note(_) => "E: put it back",
                Mode::Talk(..) => "W/S or wheel: select   E: say   TAB: leave",
                Mode::Play => "",
            }
            .into(),
            _ => continue,
        };
        if let Some(mut x) = text && x.0 != t {
            x.0 = t;
        }
    }
}
