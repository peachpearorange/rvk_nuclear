//! Scripted play for automated checks. Set RVK_TEST to a `;`-separated script, e.g.
//!   RVK_TEST="go 0 0 90 -5; shot out/a; key KeyE; wait 5; state"
//! go X Z YAW PITCH (degrees) | at PLACE YAW PITCH [back metres] | scene KIND METRES [ANGLE] | fly Y | key/hold/release NAME | click
//! | face KIND [metres: go there first] | look item|box|bench|note|ITEM | wait FRAMES | blind/see (3D rendering off/on, for fast logic checks) | shot PATH | state. The game exits at the end.
use crate::player::*;
use crate::Game;
use crate::input::Key;
use crate::prelude::*;
use std::collections::VecDeque;

#[derive(Default)]
pub struct Script {
    steps: VecDeque<String>,
    wait: u32,
    fly: Option<f32>,
    held: Vec<Key>,
    pub blind: bool,
}
pub enum Do {
    Nothing,
    Shot(String),
    Exit,
}
impl Script {
    pub fn new(s: &str) -> Script {
        Script { steps: s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(), wait: 5, ..default() }
    }
}

/// Runs before each frame, in place of a keyboard and mouse.
pub fn run(s: &mut Script, g: &mut Game) -> Do {
    let Game { input: keys, pl, chunks, city, solids, quest, scenes, sites, mode, target, npcs, t: now, .. } = g;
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
                k => scenes.iter().filter(|s| format!("{:?}{}", s.scene, s.who.map_or(String::new(), |w| format!("{w:?}"))).starts_with(k)).map(|s| s.p).min_by(|x, y| x.distance(pl.pos.xz()).total_cmp(&y.distance(pl.pos.xz()))).expect("scene"),
            };
            let at = p + Vec2::from_angle(f(3).to_radians()) * f(2);
            pl.pos = up2(at, city.ground(at) + 0.1);
            let c = up2(p, city.ground(p) + 1.0);
            aim(pl, c);
            info!("TEST scene {} at {p:.0}", a[1]);
            s.wait = 3;
        }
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
        "click" => (keys.button[0], keys.click) = (true, true),
        "face" => {
            let n = npcs.iter().filter(|n| format!("{:?}", n.kind).starts_with(a[1])).min_by(|x, y| x.pos.distance(pl.pos).total_cmp(&y.pos.distance(pl.pos)));
            match n {
                Some(n) => {
                    if a.len() > 2 {
                        let at = n.pos + Quat::from_rotation_y(n.yaw) * Vec3::Z * f(2);
                        pl.pos = Vec3::new(at.x, solids.floor(city, at.xz(), at.y + 1.0) + 0.1, at.z);
                    }
                    aim(pl, n.pos + Vec3::Y * if n.hp > 0.0 { 1.2 } else { 0.3 });
                    info!("TEST face {:?} hp {} at {:.1} m", n.kind, n.hp, n.pos.distance(pl.pos));
                }
                None => info!("TEST face: no {}", a[1]),
            }
        }
        "look" => {
            use crate::buildings::PropKind::*;
            let want = |k| matches!((a[1], k), ("item", Item(_)) | ("box", Container) | ("bench", Bench) | ("note", Note(_))) || matches!(k, Item(i) if format!("{i:?}") == a[1]);
            if let Some(p) = chunks.props.iter().filter(|p| want(p.kind)).min_by(|x, y| x.pos.distance(pl.pos).total_cmp(&y.pos.distance(pl.pos))) {
                // stand next to it
                let side = Vec2::new(p.yaw.sin(), p.yaw.cos()) * 1.4;
                pl.pos = p.pos + Vec3::new(side.x, 0.0, side.y);
                aim(pl, p.pos + Vec3::Y * 0.2);
                info!("TEST look {} at {:.1}", p.model, p.pos);
            } else {
                info!("TEST look: no {}", a[1]);
            }
        }
        "blind" | "see" => s.blind = a[0] == "blind",
        "wait" => s.wait = f(1) as u32,
        "shot" => {
            s.wait = 1;
            return Do::Shot(format!("{}.png", a[1]));
        }
        "state" => info!("TEST state t={:.1} pos {:.1} hp {:.1} rads {:.1} mode {:?} quest {:?} weapon {:?} clip {:?} target {:?} ground {:.1} bag {:?}", now, pl.pos, pl.hp, pl.rads, *mode, *quest, pl.weapon, pl.clip, target.prompt, city.ground(pl.pos.xz()), pl.bag.0),
        x => panic!("unknown test step {x}"),
    }
    Do::Nothing
}

fn up2(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

#[derive(serde::Deserialize)]
enum KeyName {
    KeyW, KeyA, KeyS, KeyD, KeyE, KeyR, KeyX, KeyM, KeyF, Tab, Space, ShiftLeft, Digit1, Digit2, Digit3, Escape,
}
impl KeyName {
    fn code(&self) -> Key {
        use KeyName::*;
        match self {
            KeyW => Key::KeyW, KeyA => Key::KeyA, KeyS => Key::KeyS, KeyD => Key::KeyD, KeyE => Key::KeyE,
            KeyR => Key::KeyR, KeyX => Key::KeyX, KeyM => Key::KeyM, KeyF => Key::KeyF, Tab => Key::Tab, Space => Key::Space,
            ShiftLeft => Key::ShiftLeft, Digit1 => Key::Digit1, Digit2 => Key::Digit2, Digit3 => Key::Digit3, Escape => Key::Escape,
        }
    }
}
