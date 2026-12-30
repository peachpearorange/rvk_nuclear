//! Scripted play for automated checks. Set RVK_TEST to a `;`-separated script, e.g.
//!   RVK_TEST="go 0 0 90 -5; shot out/a; key KeyE; wait 5; state"
//! go X Z YAW PITCH (degrees) | at PLACE YAW PITCH [back metres] | scene KIND METRES [ANGLE] | fly Y | key/hold/release NAME | click
//! | front KIND N METRES UP [ANGLE] (the Nth settlement of a kind and folk, from in front and above)
//! | face KIND [metres: go there first] | look item|box|bench|note|ITEM | wait FRAMES | gallery METRES MODEL... | shot PATH | time FRAMES | home/shop/office/food/bar/hotel N IN [YAW] [STOREY] | thing MODEL METRES N [ANGLE] | hurt HP DX DZ (from there) | learn | hour H XP | perk NAME LEVEL | slay KIND | talk WHO | meet KIND KIND METRES | break LIMB | needs HOURS (without anything) | cut (an open wound) | state. The game exits at the end.
use crate::player::*;
use crate::Game;
use crate::npc::*;
use crate::input::Key;
use crate::prelude::*;
use crate::robots::Bot;
use std::collections::VecDeque;

#[derive(Default)]
pub struct Script {
    steps: VecDeque<String>,
    wait: u32,
    fly: Option<f32>,
    held: Vec<Key>,
    /// Hide the weapon and the interface.
    pub bare: bool,
    /// Those sent after you by `mob`. You can't be hurt meanwhile.
    mob: Vec<u64>,
}
pub enum Do {
    Nothing,
    /// Leave the world as it is.
    Still,
    Shot(String),
    /// Draw it so many times and say how long that takes.
    Time(u32),
    Exit,
}
impl Script {
    pub fn new(s: &str) -> Script {
        Script { steps: s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(), wait: 5, ..default() }
    }
}

/// Runs before each frame, in place of a keyboard and mouse.
pub fn run(s: &mut Script, g: &mut Game) -> Do {
    let Game { input: keys, pl, chunks, city, solids, quest, machine, scenes, sites, blast, cover, mode, target, npcs, flock, t: now, .. } = g;
    for k in s.held.drain(..) {
        keys.set(k, false);
    }
    keys.button[0] = false;
    if let Some(y) = s.fly {
        pl.pos.y = y;
        pl.vy = 0.0;
        pl.hp = 100.0;
        pl.rads = 0.0;
    }
    if !s.mob.is_empty() {
        (pl.hp, pl.rads) = (100.0, 0.0);
        npcs.iter_mut().filter(|n| s.mob.contains(&n.id)).for_each(|n| n.alert = 99.0);
    }
    if s.wait > 0 {
        s.wait -= 1;
        return Do::Nothing;
    }
    if !chunks.settled {
        return Do::Nothing;
    }
    let Some(step) = s.steps.pop_front() else { return Do::Exit };
    let a: Vec<&str> = step.split_whitespace().collect();
    let f = |i: usize| a.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
    let key = |n: &str| serde_json::from_str::<KeyName>(&format!("\"{n}\"")).map(|k| k.code()).unwrap_or_else(|_| panic!("unknown key {n}"));
    let aim = |pl: &mut Player, p: Vec3| {
        let d = p - pl.eye();
        pl.yaw = (-d.x).atan2(-d.z);
        pl.pitch = (d.y / d.xz().length()).atan();
    };
    match a[0] {
        "go" | "at" => {
            let (p, k) = if a[0] == "go" { (Vec2::new(f(1), f(2)), 3) } else { (city.place(&a[1].replace('_', " ")), 2) };
            pl.yaw = -f(k).to_radians();
            pl.pitch = f(k + 1).to_radians();
            let p = p + if a[0] == "at" { Vec2::new(pl.yaw.sin(), pl.yaw.cos()) * f(4) } else { Vec2::ZERO };
            pl.pos = Vec3::new(p.x, solids.floor(city, p, city.ground(p) + 2.0) + 0.1, p.y);
            pl.vy = 0.0;
            s.fly = None;
            s.wait = 3;
        }
        "scene" => {
            // scene KIND METRES [ANGLE]: stand that far from the nearest one and look at it. plane and trawler work too.
            let p = match a[1] {
                "plane" => sites.plane,
                "trawler" => sites.trawler,
                "machine" => sites.machine,
                "town" => crate::town::centre(city),
                k => scenes.iter().filter(|s| format!("{:?}{}", s.scene, s.who.map_or(String::new(), |w| format!("{w:?}"))).starts_with(k)).map(|s| s.p).min_by(|x, y| x.distance(pl.pos.xz()).total_cmp(&y.distance(pl.pos.xz()))).expect("scene"),
            };
            let at = p + Vec2::from_angle(f(3).to_radians()) * f(2);
            pl.pos = up2(at, city.ground(at) + 0.1);
            let c = up2(p, city.ground(p) + 1.0);
            aim(pl, c);
            info!("TEST scene {} at {p:.0}", a[1]);
            s.wait = 3;
        }
        "herd" => {
            // herd KIND METRES: that far south of the nearest one that has its home outdoors
            let p = g.pop.spawns.iter().filter(|s| format!("{:?}", s.kind).starts_with(a[1])).map(|s| s.at).min_by(|x, y| x.distance(pl.pos).total_cmp(&y.distance(pl.pos))).expect("herd");
            pl.pos = up2(p.xz() + Vec2::Y * f(2), city.ground(p.xz() + Vec2::Y * f(2)) + 0.1);
            aim(pl, p + Vec3::Y);
            info!("TEST herd {} at {p:.0}", a[1]);
            s.wait = 3;
        }
        "tree" => {
            // tree KIND METRES: by the trunk of the nearest grown one, or Bare for a dead one
            let all = if a[1] == "Bare" { chunks.dead() } else { chunks.trees().into_iter().filter(|t| format!("{:?}", t.kind) == a[1] && t.h > 3.5).map(|t| t.p).collect() };
            let p = all.into_iter().filter(|p| city.building_at(*p).is_none()).min_by(|x, y| x.distance(pl.pos.xz()).total_cmp(&y.distance(pl.pos.xz()))).expect("tree");
            let at = p + Vec2::new(-0.75, 0.66) * f(2);
            pl.pos = up2(at, city.ground(at) + 0.1);
            aim(pl, up2(p, city.ground(p) + 1.1));
            s.wait = 3;
        }
        "front" => {
            let n = scenes.iter().filter(|s| format!("{:?}{:?}", s.scene, s.folk).starts_with(a[1])).nth(f(2) as usize).expect("scene");
            let at = n.p + Vec2::from_angle(-f(5).to_radians()).rotate(Vec2::new(n.yaw.sin(), n.yaw.cos())) * f(3);
            pl.pos = up2(at, city.ground(at) + f(4) + 0.1);
            aim(pl, up2(n.p, city.ground(n.p) + 2.5));
            s.fly = (f(4) > 0.0).then_some(pl.pos.y);
            info!("TEST front {} at {:.0}, house {}", a[1], n.p, n.on);
            s.wait = 3;
        }
        "intro" => crate::intro::begin(g),
        "inside" => {
            // inside THING METRES: stand by the nearest computer, disk or sleeper (Spider, Beetle, Draugur) in a house.
            let mut near: Vec<usize> = (0..city.buildings.len()).collect();
            near.sort_by(|a, b| city.buildings[*a].centre.distance(pl.pos.xz()).total_cmp(&city.buildings[*b].centre.distance(pl.pos.xz())));
            let found = near.into_iter().find_map(|i| {
                let mut b = crate::buildings::Built::default();
                crate::buildings::Plan::new(city, blast, i).near(city, blast, cover, &mut b);
                let prop = b.props.iter().find(|p| format!("{:?}", p.kind).starts_with(a[1])).map(|p| (p.pos, Vec2::new(p.yaw.sin(), p.yaw.cos()), p.pos));
                prop.or(b.sleepers.iter().find(|s| format!("{:?}", s.kind).starts_with(a[1])).map(|s| (s.at, Vec2::from_angle(f(3)), s.at))).map(|x| (i, x))
            });
            let (i, (p, d, to)) = found.expect("thing");
            pl.pos = p + up2(d * f(2), 0.05);
            pl.pos.y = p.y - if a[1] == "Computer" || a[1] == "Disk" { 0.75 } else { -0.05 };
            aim(pl, to + Vec3::Y * 0.15);
            info!("TEST inside {} at {p:.1}, {:?} {}", a[1], city.buildings[i].name, city.buildings[i].usage);
            s.wait = 3;
        }
        "home" | "shop" | "office" | "food" | "bar" | "hotel" => {
            // home N IN [YAW] [STOREY]: that far in through the front door of the Nth nearest home that isn't locked
            let mut near: Vec<usize> = (0..city.buildings.len()).filter(|i| city.buildings[*i].usage == a[0] && city.buildings[*i].area > 60.0 && blast.damage[*i].amount < 0.5 && !crate::buildings::Plan::new(city, blast, *i).locked).collect();
            near.sort_by(|a, b| city.buildings[*a].centre.distance(pl.pos.xz()).total_cmp(&city.buildings[*b].centre.distance(pl.pos.xz())));
            let plan = crate::buildings::Plan::new(city, blast, near[f(1) as usize]);
            let (m, o) = plan.front(city);
            pl.pos = up2(m - o * f(2), plan.y0 + 0.05 + f(4) * crate::buildings::STOREY);
            pl.yaw = o.x.atan2(o.y) + f(3).to_radians();
            pl.pitch = -0.15;
            info!("TEST {} {} at {m:.1}, {:.0} m2, {} storeys, damage {:.2}, {:?}", a[0], near[f(1) as usize], plan.b.area, plan.b.levels, plan.d.amount, plan.b.signs.iter().map(|s| &s.0).collect::<Vec<_>>());
            s.wait = 3;
        }
        "thing" => {
            // thing MODEL METRES N [ANGLE]: in front of the Nth nearest of what fills the homes, or of what can be searched in them
            let here = chunks.all(a[1]);
            let mut near: Vec<_> = here.into_iter().filter(|t| t.0.y > pl.pos.y - 9.0).collect();
            near.sort_by(|x, y| x.0.distance(pl.pos).total_cmp(&y.0.distance(pl.pos)));
            let (p, q) = near[f(3) as usize];
            pl.pos = p + q * Quat::from_rotation_y(f(4).to_radians()) * Vec3::Z * f(2);
            pl.pos.y = p.y - (p.y - 0.12 - city.building_at(p.xz()).map_or(0.0, |b| city.buildings[b].base)).rem_euclid(crate::buildings::STOREY) + 0.05;
            aim(pl, p + Vec3::Y * 0.9);
            info!("TEST thing {} at {p:.1}, {} there", a[1], near.len());
            s.wait = 6;
        }
        "time" => return Do::Time(f(1) as u32),
        "hour" => {
            (g.sky.hour, s.wait) = (f(1), 3);
            npcs.iter_mut().for_each(|n| n.fresh = true);
        }
        "weather" => g.sky.force(crate::weather::ALL.into_iter().find(|s| format!("{s:?}") == a[1]).expect("weather")),
        "fly" => {
            s.fly = Some(f(1));
            s.wait = 2;
        }
        "key" => {
            let k = key(a[1]);
            keys.set(k, true);
            s.held.push(k);
            s.wait = 1;
        }
        "hold" => keys.set(key(a[1]), true),
        "release" => keys.set(key(a[1]), false),
        "drag" => {
            keys.button[0] = true;
            keys.mouse = Vec2::new(f(1), f(2));
        }
        "wheel" => keys.wheel = f(1),
        "click" => (keys.button[0], keys.click) = (true, true),
        "face" => {
            let n = npcs.iter().filter(|n| format!("{:?}", n.kind).starts_with(a[1])).min_by(|x, y| x.pos.distance(pl.pos).total_cmp(&y.pos.distance(pl.pos)));
            match n {
                Some(n) => {
                    if a.len() > 2 {
                        let at = n.pos + Quat::from_rotation_y(n.yaw) * Vec3::Z * f(2);
                        pl.pos = Vec3::new(at.x, solids.floor(city, at.xz(), at.y + 1.0) + 0.1, at.z);
                    }
                    aim(pl, n.pos + Vec3::Y * if a.len() > 3 { f(3) } else if n.hp > 0.0 { (n.kind.stats().height * 0.7).min(1.2) } else { 0.3 });
                    info!("TEST face {:?} hp {} at {:.1} m", n.kind, n.hp, n.pos.distance(pl.pos));
                }
                None => info!("TEST face: no {}", a[1]),
            }
        }
        "door" => {
            // door N METRES: outside the house over cellar N
            let (p, o) = city.cellars[f(1) as usize].front;
            let q = p + o * f(2);
            pl.pos = up2(q, city.ground(q) + 0.1);
            aim(pl, up2(p, pl.pos.y + 1.2));
        }
        "look" => {
            use crate::buildings::PropKind::*;
            use crate::doors::Latch;
            let want = |k| matches!((a[1], k), ("item", Item(_)) | ("box", Container) | ("bench", Bench) | ("robots", RobotBench) | ("note", Note(_)) | ("bed", Bed) | ("shut", Door(Latch::Shut)) | ("locked", Door(Latch::Locked))) || matches!(k, Item(i) if format!("{i:?}") == a[1]);
            if let Some(p) = chunks.props.iter().filter(|p| want(p.kind) || p.model == a[1]).min_by(|x, y| x.pos.distance(pl.pos).total_cmp(&y.pos.distance(pl.pos))) {
                // stand next to it
                let side = Vec2::new(p.yaw.sin(), p.yaw.cos()) * 1.4;
                pl.pos = p.pos + Vec3::new(side.x, 0.0, side.y);
                aim(pl, if matches!(p.kind, Door(_)) { p.leaf() } else { p.pos + Vec3::Y * 0.2 });
                info!("TEST look {} at {:.1}", p.model, p.pos);
            } else {
                info!("TEST look: no {}", a[1]);
            }
        }
        "gallery" => {
            // gallery METRES NAME...: put models in a row, creatures as KIND:ACT:SECONDS:TURN:SPEED
            (chunks.props, *npcs) = (vec![], vec![]);
            let (f, r) = (pl.look().with_y(0.0).normalize(), Vec3::Y.cross(-pl.look()).normalize());
            let n = a.len() - 2;
            for (i, name) in a[2..].iter().enumerate() {
                let p = pl.pos + f * a[1].parse::<f32>().unwrap() + r * (i as f32 - (n as f32 - 1.0) / 2.0) * a[1].parse::<f32>().unwrap() * 0.42;
                let p = p.with_y(city.ground(p.xz()));
                let part: Vec<&str> = name.split(':').collect();
                let g = |i: usize| part.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                let kinds = [Kind::Horse, Kind::Sheep, Kind::Draugur, Kind::Fox, Kind::Raider, Kind::Robot(Bot::GUARD), Kind::Robot(Bot::ROAD), Kind::Robot(Bot::MAIL), Kind::Robot(Bot::FISH), Kind::Ember, Kind::Haugbui, Kind::Spider, Kind::Beetle, Kind::Survivor(Who::Sigrun), Kind::Survivor(Who::Bjarki), Kind::Survivor(Who::Una), Kind::Survivor(Who::Stella), Kind::Survivor(Who::Gunnar), Kind::Survivor(Who::Ragna), Kind::Survivor(Who::Otto), Kind::Survivor(Who::Disa), Kind::Survivor(Who::Kari), Kind::Survivor(Who::Isleifur), Kind::Survivor(Who::Hekla)];
                let yaw = (-f.x).atan2(-f.z);
                if part[0] == "ravens" {
                    // TURN, SECONDS and whether it stands
                    flock.pose(p + Vec3::Y * if g(3) > 0.0 { 0.0 } else { 0.5 }, yaw + g(1).to_radians(), g(2), g(3) > 0.0);
                } else if let Some(k) = kinds.into_iter().chain((0..20).map(|n| Kind::Survivor(Who::Settler(n)))).find(|k| (format!("{k:?}") + if let Kind::Robot(b) = k { b.name() } else { "" }).contains(part[0])) {
                    let act = [Act::Idle, Act::Walk, Act::Run, Act::Attack, Act::Die, Act::Sleep, Act::Sit].into_iter().find(|x| part.get(1).is_some_and(|p| format!("{x:?}") == *p)).unwrap_or(Act::Idle);
                    let mut n = Npc::posed(k, p, yaw + g(3).to_radians(), act, g(2));
                    n.pace = if g(4) > 0.0 { g(4) } else { n.pace };
                    npcs.push(n);
                } else {
                    let at = p + Vec3::Y * g(2);
                    chunks.props.push(crate::buildings::Prop { id: 1, model: Box::leak(part[0].to_string().into_boxed_str()), scale: 1.0, pos: at, yaw: yaw + g(1).to_radians(), kind: crate::buildings::PropKind::Scenery, usage: String::new() });
                }
            }
            s.bare = true;
            return Do::Still;
        }
        "give" => *pl.bag.0.entry(serde_json::from_str(&format!("\"{}\"", a[1])).expect("item")).or_default() += a.get(2).map_or(1, |n| n.parse().unwrap()),
        // fit ITEM MOD, as if at a workbench; craft opens one; wear ITEM
        "fit" => _ = pl.mods.insert(serde_json::from_str(&format!("[\"{}\",\"{}\"]", a[1], a[2])).expect("item and mod")),
        "craft" => *mode = Mode::Craft,
        "wear" => pl.dress(serde_json::from_str(&format!("\"{}\"", a[1])).expect("item")),
        "perk" => _ = pl.perks.insert(serde_json::from_str(&format!("\"{}\"", a[1])).expect("perk"), f(2) as u8),
        "mob" => {
            // mob N METRES: that many draugar come for you from all sides
            let mut r = crate::city::Rng::new(pl.pos.x.to_bits() as u64);
            npcs.clear();
            s.mob.clear();
            for _ in 0..500 {
                if s.mob.len() == f(1) as usize { break }
                let p = pl.pos.xz() + Vec2::from_angle(r.range(0.0, 6.28)) * f(2) * r.range(0.8, 1.2);
                if city.building_at(p).is_none() && city.water(p).is_none() {
                    let p = solids.push_out(p, city.ground(p), 1.8, 0.4, 0.5);
                    let mut n = Npc::posed(Kind::Draugur, up2(p, solids.floor(city, p, city.ground(p) + 0.6)), 0.0, Act::Idle, 0.0);
                    (n.id, n.hp) = ((1 << 52) + s.mob.len() as u64, 1e9);
                    s.mob.push(n.id);
                    npcs.push(n);
                }
            }
        }
        "meet" => {
            // meet KIND KIND METRES: one of each, that far in front of you and six metres apart, and nobody else
            let kinds = [Kind::Horse, Kind::Sheep, Kind::Draugur, Kind::Fox, Kind::Raider, Kind::Robot(Bot::GUARD), Kind::Ember, Kind::Haugbui];
            let (ahead, side) = (pl.look().with_y(0.0).normalize(), pl.look().cross(Vec3::Y).normalize());
            npcs.clear();
            for i in 0..2 {
                let k = *kinds.iter().find(|k| format!("{k:?}").starts_with(a[1 + i])).expect("kind");
                let p = pl.pos + ahead * f(3) + side * (i as f32 * 6.0 - 3.0);
                let mut n = Npc::posed(k, up2(p.xz(), solids.floor(city, p.xz(), p.y + 1.0)), 0.0, Act::Idle, 0.0);
                (n.id, n.hp) = ((1 << 53) + i as u64, k.stats().hp);
                npcs.push(n);
            }
        }
        "arrived" => {
            // For those who have not come: is there a way at all, how long is it, and how many places does it take to find?
            let way = |n: &Npc| {
                let mut r = crate::paths::Search::new(0, n.pos, pl.pos, &n.kind.stats());
                r.most = 60000;
                let w = loop { if let Some((_, w)) = r.step(city, solids, 1.0) { break w } };
                if w.last().is_some_and(|e| e.distance(pl.pos) < 1.3) { format!("({} steps, {} looked at)", w.len(), r.done) } else { format!("(no way, {} looked at)", r.done) }
            };
            let far: Vec<String> = npcs.iter().filter(|n| s.mob.contains(&n.id) && n.pos.distance(pl.pos) > 4.0).map(|n| format!("{:.1} {} route {} ask {:.1} stuck {:.1} dodge {:.1} {:?} radius {:.2};", n.pos, way(n), n.route.len(), n.ask, n.stuck, n.dodge, n.act, n.kind.stats().radius)).collect();
            info!("TEST arrived at {:.1} ground {:.1}: {} of {}, not {}", pl.pos, city.ground(pl.pos.xz()), s.mob.len() - far.len(), s.mob.len(), far.join(" "));
        }
        "slay" => {
            if let Some(n) = npcs.iter_mut().filter(|n| n.hp > 0.0 && format!("{:?}", n.kind).starts_with(a[1])).min_by(|x, y| x.pos.distance(pl.pos).total_cmp(&y.pos.distance(pl.pos))) {
                n.hp = 0.0;
            }
        }
        "talk" => *mode = npcs.iter().find_map(|n| if let Kind::Survivor(w) = n.kind && format!("{w:?}") == a[1] { Some(Mode::Talk(w, pl.greeting(w))) } else { None }).expect("person"),
        "needs" => pl.needs.pass(f(1), &mut g.log),
        "friend" => pl.call(crate::npc::Who::Hekla, true),
        "down" => npcs.iter_mut().filter(|n| matches!(n.kind, Kind::Survivor(w) if pl.friend(w).is_some())).for_each(|n| (n.down, n.hp) = (true, 1.0)),
        "cut" => pl.needs.wound = Some(0.0),
        "break" => pl.limbs[f(1) as usize] = crate::body::LIMB,
        "learn" => pl.learn(f(1) as u32, &mut g.log),
        "hurt" => {
            pl.hurt(f(1));
            pl.hits.push((pl.pos.xz() + Vec2::new(f(2), f(3)), 1.5));
        }
        "wait" => s.wait = f(1) as u32,
        "shot" => {
            s.wait = 1;
            return Do::Shot(format!("{}.png", a[1]));
        }
        "state" => {
            info!("TEST state t={:.1} pos {:.1} hp {:.1} rads {:.1} mode {:?} quest {:?} {:?} weapon {:?} clip {:?} xp {} {:?} target {:?} ground {:.1} bag {:?}", now, pl.pos, pl.hp, pl.rads, *mode, *quest, *machine, pl.weapon, pl.clip, pl.xp, pl.perks, target.prompt, city.ground(pl.pos.xz()), pl.bag.0);
            info!("TEST   lit {:.2}, bodies {} here and {} elsewhere, {} stains, {} ravens", pl.lit, npcs.iter().filter(|n| n.hp <= 0.0).count(), g.pop.bodies.len(), g.fx.stains.len(), flock.count());
            for n in npcs.iter().filter(|n| n.id >> 53 == 1 || n.kind.grazes() || n.hunts || n.kind.human() && n.pos.distance(pl.pos) < 25.0 || matches!(n.kind, Kind::Survivor(w) if pl.friend(w).is_some())) {
                info!("TEST   {} {:?} hp {:.0} at {:.1}, {:.1} m away, down {}", n.kind.name(), n.act, n.hp, n.pos, n.pos.distance(pl.pos), n.down);
            }
        }
        x => panic!("unknown test step {x}"),
    }
    Do::Nothing
}

fn up2(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

#[derive(serde::Deserialize)]
enum KeyName {
    KeyC, KeyP, KeyW, KeyA, KeyS, KeyD, KeyE, KeyR, KeyX, KeyM, KeyT, KeyF, KeyG, KeyQ, Tab, Space, ShiftLeft, Digit1, Digit2, Digit3, Escape,
}
impl KeyName {
    fn code(&self) -> Key {
        use KeyName::*;
        match self {
            KeyC => Key::KeyC, KeyP => Key::KeyP, KeyW => Key::KeyW, KeyA => Key::KeyA, KeyS => Key::KeyS, KeyD => Key::KeyD, KeyE => Key::KeyE,
            KeyR => Key::KeyR, KeyX => Key::KeyX, KeyM => Key::KeyM, KeyT => Key::KeyT, KeyF => Key::KeyF, KeyG => Key::KeyG, KeyQ => Key::KeyQ, Tab => Key::Tab, Space => Key::Space,
            ShiftLeft => Key::ShiftLeft, Digit1 => Key::Digit1, Digit2 => Key::Digit2, Digit3 => Key::Digit3, Escape => Key::Escape,
        }
    }
}
