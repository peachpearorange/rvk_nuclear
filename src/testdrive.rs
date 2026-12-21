//! Scripted play for automated checks. Set RVK_TEST to a `;`-separated script, e.g.
//!   RVK_TEST="go 0 0 90 -5; shot out/a; key KeyE; wait 5; state"
//! go X Z YAW PITCH (degrees) | at PLACE YAW PITCH [back metres] | scene KIND METRES [ANGLE] | fly Y | key/hold/release NAME | click
//! | face KIND [metres: go there first] | look item|box|bench|note|ITEM | wait FRAMES | blind/see (3D rendering off/on, for fast logic checks) | shot PATH | state. The game exits at the end.
use crate::city::*;
use crate::npc::*;
use crate::player::*;
use crate::quest::Quest;
use crate::world::*;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use std::collections::VecDeque;

#[derive(Resource)]
struct Script {
    steps: VecDeque<String>,
    wait: u32,
    fly: Option<f32>,
}
pub struct TestDrive;
impl Plugin for TestDrive {
    fn build(&self, app: &mut App) {
        if let Ok(s) = std::env::var("RVK_TEST") {
            let steps = s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
            app.insert_resource(Script { steps, wait: 5, fly: None }).add_systems(PreUpdate, run.after(InputSystems)).add_systems(PostStartup, |mut c: Commands, q: Single<Entity, With<Camera3d>>| {
                c.entity(*q).insert(Msaa::Off); // tests often run on a software renderer
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run(mut s: ResMut<Script>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut pl: ResMut<Player>, chunks: Res<Chunks>, (city, solids): (Res<City>, Res<crate::geo::Solids>), (quest, scenes, sites): (Res<Quest>, Res<Scenes>, Res<crate::landmarks::Sites>), mode: Res<Mode>, target: Res<Target>, npcs: Query<(&Npc, &Transform)>, props: Query<&PropEnt>, mut cam: Single<&mut Camera, With<Camera3d>>, mut cmd: Commands, mut exit: MessageWriter<AppExit>, mut held: Local<Vec<KeyCode>>, (mut late, time): (Local<u32>, Res<Time<Real>>)) {
    for k in held.drain(..) {
        keys.release(k);
    }
    mouse.release(MouseButton::Left);
    if let Some(y) = s.fly {
        pl.pos.y = y;
        pl.vy = 0.0;
        pl.hp = 100.0;
        pl.rads = 0.0;
    }
    if s.wait > 0 {
        s.wait -= 1;
        return;
    }
    if !chunks.settled {
        return;
    }
    let Some(step) = s.steps.pop_front() else {
        *late += 1;
        if *late > 4 {
            exit.write(AppExit::Success);
        }
        return;
    };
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
            pl.pos = Vec3::new(p.x, solids.floor(&city, p, city.ground(p) + 2.0) + 0.1, p.y);
            pl.vy = 0.0;
            s.fly = None;
            s.wait = 3;
        }
        "scene" => {
            // scene KIND METRES [ANGLE]: stand that far from the nearest one and look at it. plane and trawler work too.
            let p = match a[1] {
                "plane" => sites.plane,
                "trawler" => sites.trawler,
                k => scenes.0.iter().filter(|s| format!("{:?}{}", s.scene, s.who.map_or(String::new(), |w| format!("{w:?}"))).starts_with(k)).map(|s| s.p).min_by(|x, y| x.distance(pl.pos.xz()).total_cmp(&y.distance(pl.pos.xz()))).expect("scene"),
            };
            let at = p + Vec2::from_angle(f(3).to_radians()) * f(2);
            pl.pos = up2(at, city.ground(at) + 0.1);
            let c = up2(p, city.ground(p) + 1.0);
            aim(&mut pl, c);
            info!("TEST scene {} at {p:.0}", a[1]);
            s.wait = 3;
        }
        "fly" => {
            s.fly = Some(f(1));
            s.wait = 2;
        }
        "key" => {
            let k = key(a[1]);
            keys.press(k);
            held.push(k);
            s.wait = 1;
        }
        "hold" => keys.press(key(a[1])),
        "release" => keys.release(key(a[1])),
        "click" => mouse.press(MouseButton::Left),
        "face" => {
            let n = npcs.iter().filter(|(n, _)| format!("{:?}", n.kind).starts_with(a[1])).min_by(|x, y| x.1.translation.distance(pl.pos).total_cmp(&y.1.translation.distance(pl.pos)));
            match n {
                Some((n, t)) => {
                    if a.len() > 2 {
                        let at = t.translation + t.rotation * Vec3::Z * f(2);
                        pl.pos = Vec3::new(at.x, solids.floor(&city, at.xz(), at.y + 1.0) + 0.1, at.z);
                    }
                    aim(&mut pl, t.translation + Vec3::Y * if n.hp > 0.0 { 1.2 } else { 0.3 });
                    info!("TEST face {:?} hp {} at {:.1} m", n.kind, n.hp, t.translation.distance(pl.pos));
                }
                None => info!("TEST face: no {}", a[1]),
            }
        }
        "look" => {
            use crate::buildings::PropKind::*;
            let want = |k| matches!((a[1], k), ("item", Item(_)) | ("box", Container) | ("bench", Bench) | ("note", Note(_))) || matches!(k, Item(i) if format!("{i:?}") == a[1]);
            if let Some(p) = props.iter().filter(|p| want(p.0.kind)).min_by(|x, y| x.0.pos.distance(pl.pos).total_cmp(&y.0.pos.distance(pl.pos))) {
                // stand next to it
                let side = Vec2::new(p.0.yaw.sin(), p.0.yaw.cos()) * 1.4;
                pl.pos = p.0.pos + Vec3::new(side.x, 0.0, side.y);
                aim(&mut pl, p.0.pos + Vec3::Y * 0.2);
                info!("TEST look {} at {:.1}", p.0.model, p.0.pos);
            } else {
                info!("TEST look: no {}", a[1]);
            }
        }
        "blind" | "see" => cam.is_active = a[0] == "see",
        "wait" => s.wait = f(1) as u32,
        "shot" => {
            cmd.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{}.png", a[1])));
            s.wait = 2;
        }
        "state" => info!("TEST state t={:.1} pos {:.1} hp {:.1} rads {:.1} mode {:?} quest {:?} weapon {:?} clip {:?} target {:?} ground {:.1} fps {:.1} bag {:?}", time.elapsed_secs(), pl.pos, pl.hp, pl.rads, *mode, *quest, pl.weapon, pl.clip, target.prompt, city.ground(pl.pos.xz()), 1.0 / time.delta_secs(), pl.bag.0),
        x => panic!("unknown test step {x}"),
    }
}

fn up2(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

#[derive(serde::Deserialize)]
enum KeyName {
    KeyW, KeyA, KeyS, KeyD, KeyE, KeyR, KeyX, KeyM, KeyF, Tab, Space, ShiftLeft, Digit1, Digit2, Digit3, Escape,
}
impl KeyName {
    fn code(&self) -> KeyCode {
        use KeyName::*;
        match self {
            KeyW => KeyCode::KeyW, KeyA => KeyCode::KeyA, KeyS => KeyCode::KeyS, KeyD => KeyCode::KeyD, KeyE => KeyCode::KeyE,
            KeyR => KeyCode::KeyR, KeyX => KeyCode::KeyX, KeyM => KeyCode::KeyM, KeyF => KeyCode::KeyF, Tab => KeyCode::Tab, Space => KeyCode::Space,
            ShiftLeft => KeyCode::ShiftLeft, Digit1 => KeyCode::Digit1, Digit2 => KeyCode::Digit2, Digit3 => KeyCode::Digit3, Escape => KeyCode::Escape,
        }
    }
}
