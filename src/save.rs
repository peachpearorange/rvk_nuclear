//! One saved game, written by sleeping in a bed: a file in the home folder, or the browser's storage.
use crate::Game;
use crate::items::{Bag, Item};
use crate::effects::ANOMALY;
use crate::npc::{Kind, Who};
use crate::perks::Perk;
use crate::player::{Mode, OPENING};
use crate::quest::{Machine, Mark, Quest};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Serialize, Deserialize, Clone)]
pub struct Save {
    pos: [f32; 3],
    yaw: f32,
    hp: f32,
    rads: f32,
    bag: Bag,
    weapon: Item,
    #[serde(default)]
    worn: bool,
    #[serde(default)]
    wear: BTreeSet<Item>,
    #[serde(default)]
    mods: BTreeSet<(Item, crate::gear::Mod)>,
    clip: HashMap<Item, u32>,
    quest: Quest,
    #[serde(default)]
    machine: Machine,
    boxes: HashMap<u64, Bag>,
    found: BTreeSet<String>,
    taken: HashSet<u64>,
    #[serde(default)]
    disks: BTreeSet<usize>,
    #[serde(default)]
    marks: BTreeSet<Mark>,
    dead: HashSet<u64>,
    #[serde(default)]
    xp: u32,
    #[serde(default)]
    perks: BTreeMap<Perk, u8>,
    #[serde(default)]
    drugs: BTreeMap<Item, f32>,
    #[serde(default)]
    hooked: BTreeSet<Item>,
    #[serde(default)]
    limbs: [f32; 3],
    #[serde(default)]
    needs: crate::body::Needs,
    #[serde(default)]
    friends: Vec<crate::friends::Friend>,
    #[serde(default)]
    horse: Option<crate::herd::Steed>,
    #[serde(default = "start")]
    hour: f32,
    #[serde(default)]
    bodies: Vec<crate::npc::Body>,
    #[serde(default)]
    stains: std::collections::VecDeque<crate::effects::Stain>,
}
fn start() -> f32 {
    crate::weather::START
}

/// What was saved last time, if anything.
pub fn last() -> Option<Save> {
    serde_json::from_str(&disk::read()?).ok()
}

/// Remember everything that matters. False if it could not be written down.
pub fn save(g: &mut Game) -> bool {
    // Those near you lie where they are.
    let mut pop = crate::npc::Population { bodies: g.pop.bodies.clone(), ..Default::default() };
    g.npcs.iter().filter(|n| n.hp <= 0.0).for_each(|n| pop.bury(n));
    let pl = &g.pl;
    let s = Save {
        bodies: pop.bodies, stains: g.fx.stains.clone(),
        pos: pl.pos.into(), yaw: pl.yaw, hp: pl.hp, rads: pl.rads, bag: pl.bag.clone(), weapon: pl.weapon, worn: pl.worn, wear: pl.wear.clone(), mods: pl.mods.clone(), clip: pl.clip.clone(), quest: g.quest, machine: g.machine,
        boxes: g.boxes.clone(), found: g.found.clone(), taken: g.chunks.taken.clone(), disks: pl.disks.clone(), marks: pl.marks.clone(), xp: pl.xp, perks: pl.perks.clone(), drugs: pl.drugs.clone(), hooked: pl.hooked.clone(), limbs: pl.limbs, needs: pl.needs, friends: pl.friends.clone(), horse: pl.horse, hour: g.sky.hour,
        dead: g.pop.dead.iter().copied().chain(g.npcs.iter().filter(|n| n.hp <= 0.0).map(|n| n.id)).collect(),
    };
    let ok = serde_json::to_string(&s).is_ok_and(|t| disk::write(&t));
    g.save = Some(s);
    ok
}

pub fn load(g: &mut Game, s: Save) {
    let pl = &mut g.pl;
    (pl.pos, pl.yaw, pl.pitch, pl.vy) = (s.pos.into(), s.yaw, 0.0, 0.0);
    (pl.hp, pl.rads, pl.ap, pl.dead) = (s.hp, s.rads, 100.0, 0.0);
    (pl.wear, pl.mods) = (s.wear, s.mods);
    (pl.disks, pl.marks, pl.xp, pl.perks) = (s.disks, s.marks, s.xp, s.perks);
    (pl.bag, pl.weapon, pl.worn, pl.clip, pl.reload, pl.cooldown) = (s.bag, s.weapon, s.worn, s.clip, 0.0, 0.0);
    (g.quest, g.boxes, g.found, g.chunks.taken) = (s.quest, s.boxes, s.found, s.taken);
    g.sky.hour = s.hour;
    (g.machine, g.rig) = (s.machine, Default::default());
    (pl.drugs, pl.hooked, pl.limbs, pl.needs) = (s.drugs, s.hooked, s.limbs, s.needs);
    (pl.friends, pl.trail) = (s.friends, vec![]);
    (pl.horse, pl.riding) = (s.horse, false);
    pl.burst = s.hp <= ANOMALY;
    g.hurt = (s.hp, 0.0);
    // Everyone else comes back to where they live, except the dead.
    g.npcs.clear();
    g.pop.live.clear();
    g.pop.dead = s.dead;
    g.pop.bodies = s.bodies;
    g.fx = crate::effects::Effects::new();
    g.fx.stains = s.stains;
    g.flock = Default::default();
    if g.machine == Machine::Gone {
        let gone = g.pop.spawns.iter().filter(|s| s.kind == Kind::Survivor(Who::Isleifur)).map(|s| s.id);
        g.pop.dead.extend(gone);
    }
    g.chunks.wait = 0.0;
    g.ready = false;
    (pl.climb, pl.step, pl.blink, pl.sneak) = (None, 0.0, OPENING, false);
    (pl.away, pl.meal, pl.mend) = (false, (0.0, 0.0), 0.0);
    pl.hits.clear();
    g.mode = Mode::Play;
}

#[cfg(not(target_arch = "wasm32"))]
mod disk {
    fn path() -> Option<std::path::PathBuf> {
        Some(std::env::home_dir()?.join(".rvk_nuclear.json"))
    }
    pub fn read() -> Option<String> {
        std::fs::read_to_string(path()?).ok()
    }
    pub fn write(s: &str) -> bool {
        path().is_some_and(|p| std::fs::write(p, s).is_ok())
    }
}
#[cfg(target_arch = "wasm32")]
mod disk {
    fn store() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }
    pub fn read() -> Option<String> {
        store()?.get_item("rvk_nuclear").ok()?
    }
    pub fn write(s: &str) -> bool {
        store().is_some_and(|d| d.set_item("rvk_nuclear", s).is_ok())
    }
}
