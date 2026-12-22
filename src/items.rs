//! Items, what junk breaks down into, loot tables and crafting recipes. All plain data.
use crate::city::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Item {
    // components
    Steel, Wood, Plastic, Glass, Copper, Circuitry, Adhesive, Cloth, Oil, Screws,
    // junk
    TinCan, AlarmClock, Boombox, PlasticJug, CircuitBoard, Wrench, Laptop, Camera, LightBulb, CassettePlayer,
    Tape, Drill, Jerrycan, Lubricant, BrassPot, Gamepad, Thermos, Microwave, PropaneTank, RubberDuck,
    // aid
    Rations, CannedFish, MedKit, RadFlush,
    // gear
    PistolAmmo, RifleAmmo, Crowbar, Pistol, Rifle, Grenade, ArmourPlate, PumpController,
}
use Item::*;

#[derive(Clone, Copy)]
pub enum Use {
    Component,
    Junk(&'static [(Item, u32)]),
    /// hp restored, rads added (negative removes)
    Aid(f32, f32),
    Ammo,
    Weapon(Weapon),
    /// Damage at the centre.
    Thrown(f32),
    Quest,
}
#[derive(Clone, Copy)]
pub struct Weapon {
    pub damage: f32,
    pub range: f32,
    pub delay: f32,
    pub ammo: Option<Item>,
    pub clip: u32,
    pub spread: f32,
}
pub struct Def {
    pub name: &'static str,
    pub weight: f32,
    pub model: &'static str,
    pub scale: f32,
    /// Raise the model so it sits on the surface.
    pub lift: f32,
    pub usage: Use,
}
const fn d(name: &'static str, weight: f32, model: &'static str, scale: f32, lift: f32, usage: Use) -> Def {
    Def { name, weight, model, scale, lift, usage }
}

impl Item {
    pub fn def(self) -> Def {
        use Use::*;
        const C: &str = "";
        match self {
            Steel => d("Steel", 0.1, C, 1.0, 0.0, Component),
            Wood => d("Wood", 0.1, C, 1.0, 0.0, Component),
            Plastic => d("Plastic", 0.1, C, 1.0, 0.0, Component),
            Glass => d("Glass", 0.1, C, 1.0, 0.0, Component),
            Copper => d("Copper", 0.1, C, 1.0, 0.0, Component),
            Circuitry => d("Circuitry", 0.1, C, 1.0, 0.0, Component),
            Adhesive => d("Adhesive", 0.1, C, 1.0, 0.0, Component),
            Cloth => d("Cloth", 0.1, C, 1.0, 0.0, Component),
            Oil => d("Oil", 0.1, C, 1.0, 0.0, Component),
            Screws => d("Screws", 0.1, C, 1.0, 0.0, Component),
            TinCan => d("Tin Can", 0.2, "can", 1.0, 0.0, Junk(&[(Steel, 2)])),
            AlarmClock => d("Alarm Clock", 0.5, "alarm_clock", 1.0, 0.0, Junk(&[(Copper, 1), (Glass, 1), (Screws, 1)])),
            Boombox => d("Boombox", 3.0, "boombox", 0.7, 0.0, Junk(&[(Plastic, 3), (Circuitry, 1), (Copper, 2)])),
            PlasticJug => d("Plastic Jug", 0.3, "plastic_jug", 1.0, 0.0, Junk(&[(Plastic, 2)])),
            CircuitBoard => d("Military Circuit Board", 1.0, "circuit_board", 0.7, 0.0, Junk(&[(Circuitry, 3), (Copper, 2)])),
            Wrench => d("Wrench", 1.0, "wrench", 1.2, 0.01, Junk(&[(Steel, 3), (Screws, 1)])),
            Laptop => d("Dead Laptop", 2.0, "laptop", 0.6, 0.0, Junk(&[(Circuitry, 2), (Plastic, 2), (Glass, 1), (Screws, 2)])),
            Camera => d("Tourist's Camera", 1.0, "camera", 1.0, 0.0, Junk(&[(Glass, 2), (Circuitry, 1), (Screws, 1)])),
            LightBulb => d("Light Bulb", 0.1, "bulb", 1.3, 0.0, Junk(&[(Glass, 1), (Copper, 1)])),
            CassettePlayer => d("Cassette Player", 0.6, "cassette_player", 1.2, 0.0, Junk(&[(Plastic, 1), (Copper, 1), (Screws, 1)])),
            Tape => d("Medical Tape", 0.1, "tape", 2.0, 0.0, Junk(&[(Adhesive, 2), (Cloth, 1)])),
            Drill => d("Power Drill", 1.5, "drill", 1.2, 0.0, Junk(&[(Steel, 2), (Screws, 2), (Copper, 1)])),
            Jerrycan => d("Jerrycan", 3.0, "jerrycan", 0.9, 0.0, Junk(&[(Steel, 3), (Oil, 3)])),
            Lubricant => d("Spray Lubricant", 0.4, "spray_can", 1.3, 0.0, Junk(&[(Oil, 2), (Steel, 1)])),
            BrassPot => d("Brass Pot", 1.5, "brass_pot", 0.8, 0.0, Junk(&[(Copper, 3)])),
            Gamepad => d("Gamepad", 0.4, "gamepad", 0.5, 0.0, Junk(&[(Plastic, 2), (Circuitry, 1)])),
            Thermos => d("Glued-Up Thermos", 0.6, "thermos", 1.0, 0.0, Junk(&[(Steel, 1), (Adhesive, 2), (Glass, 1)])),
            Microwave => d("Microwave", 6.0, "microwave", 0.5, 0.0, Junk(&[(Steel, 4), (Circuitry, 1), (Glass, 1), (Copper, 1)])),
            PropaneTank => d("Propane Tank", 5.0, "propane_tank", 0.8, 0.0, Junk(&[(Steel, 4), (Oil, 1)])),
            RubberDuck => d("Rubber Duck", 0.2, "rubber_duck", 0.6, 0.0, Junk(&[(Plastic, 1), (Cloth, 1)])),
            Rations => d("Emergency Rations", 0.5, "rations", 1.0, 0.0, Aid(25.0, 6.0)),
            CannedFish => d("Canned Fish", 0.3, "fish_can", 1.6, 0.0, Aid(15.0, 12.0)),
            MedKit => d("Med Kit", 1.0, "med_kit", 0.7, 0.0, Aid(60.0, 0.0)),
            RadFlush => d("RadFlush", 0.2, "radflush", 1.0, 0.0, Aid(0.0, -300.0)),
            PistolAmmo => d("9mm Rounds", 0.01, "ammo_box", 0.8, 0.0, Ammo),
            RifleAmmo => d("7.62 Rounds", 0.02, "ammo_box", 1.0, 0.0, Ammo),
            Crowbar => d("Crowbar", 3.0, "crowbar", 1.0, 0.02, Weapon(self::Weapon { damage: 22.0, range: 2.4, delay: 0.55, ammo: None, clip: 0, spread: 0.0 })),
            Pistol => d("9mm Service Pistol", 2.0, "pistol", 1.0, 0.017, Weapon(self::Weapon { damage: 24.0, range: 90.0, delay: 0.24, ammo: Some(PistolAmmo), clip: 12, spread: 0.014 })),
            Rifle => d("Hunting Rifle", 6.0, "rifle", 1.0, 0.024, Weapon(self::Weapon { damage: 75.0, range: 300.0, delay: 1.3, ammo: Some(RifleAmmo), clip: 5, spread: 0.002 })),
            Grenade => d("Frag Grenade", 0.5, "grenade", 1.0, 0.03, Thrown(crate::effects::BLAST_DAMAGE)),
            ArmourPlate => d("Scrap Armour Plate", 4.0, C, 1.0, 0.0, Component),
            PumpController => d("Geothermal Pump Controller", 2.0, "pump_controller", 1.0, 0.0, Quest),
        }
    }
    pub fn weapon(self) -> Option<Weapon> {
        if let Use::Weapon(w) = self.def().usage { Some(w) } else { None }
    }
}

/// The sections of the inventory.
pub const SECTIONS: [&str; 4] = ["WEAPONS", "CONSUMABLES", "GEAR", "MISC"];
impl Item {
    pub fn section(self) -> usize {
        match self.def().usage {
            Use::Weapon(_) | Use::Thrown(_) | Use::Ammo => 0,
            Use::Aid(..) => 1,
            _ if self == Item::ArmourPlate => 2,
            _ => 3,
        }
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Bag(pub BTreeMap<Item, u32>);
impl Bag {
    pub fn add(&mut self, i: Item, n: u32) {
        *self.0.entry(i).or_default() += n;
    }
    pub fn count(&self, i: Item) -> u32 {
        self.0.get(&i).copied().unwrap_or(0)
    }
    pub fn take(&mut self, i: Item, n: u32) -> bool {
        let Some(c) = self.0.get_mut(&i).filter(|c| **c >= n) else { return false };
        *c -= n;
        if *c == 0 {
            self.0.remove(&i);
        }
        true
    }
    pub fn weight(&self) -> f32 {
        self.0.iter().map(|(i, n)| i.def().weight * *n as f32).sum()
    }
    /// Break all junk down into components. Returns what came out.
    pub fn scrap(&mut self) -> Bag {
        let mut got = Bag::default();
        let junk: Vec<_> = self.0.iter().filter_map(|(i, n)| if let Use::Junk(p) = i.def().usage { Some((*i, *n, p)) } else { None }).collect();
        for (i, n, parts) in junk {
            self.0.remove(&i);
            for (p, k) in parts {
                got.add(*p, k * n);
                self.add(*p, k * n);
            }
        }
        got
    }
}

pub struct Recipe {
    pub makes: (Item, u32),
    pub needs: &'static [(Item, u32)],
}
pub const RECIPES: &[Recipe] = &[
    Recipe { makes: (MedKit, 1), needs: &[(Cloth, 1), (Adhesive, 1), (Plastic, 1)] },
    Recipe { makes: (RadFlush, 1), needs: &[(Plastic, 2), (Glass, 2), (Oil, 1)] },
    Recipe { makes: (PistolAmmo, 12), needs: &[(Copper, 2), (Steel, 2)] },
    Recipe { makes: (RifleAmmo, 5), needs: &[(Copper, 2), (Steel, 3)] },
    Recipe { makes: (Grenade, 1), needs: &[(Steel, 3), (Oil, 2), (Circuitry, 1), (Screws, 1)] },
    Recipe { makes: (ArmourPlate, 1), needs: &[(Steel, 8), (Cloth, 2), (Screws, 3), (Adhesive, 1)] },
    Recipe { makes: (Pistol, 1), needs: &[(Steel, 10), (Screws, 6), (Oil, 2)] },
    Recipe { makes: (Rifle, 1), needs: &[(Steel, 16), (Wood, 4), (Screws, 8), (Glass, 2), (Oil, 3)] },
];

fn table(usage: &str) -> &'static [Item] {
    match usage {
        "medical" => &[MedKit, RadFlush, Tape, Tape, PlasticJug, Laptop, LightBulb],
        "food" => &[CannedFish, Rations, TinCan, BrassPot, Microwave, PlasticJug, Thermos],
        "bar" => &[CannedFish, TinCan, Boombox, BrassPot, LightBulb, PistolAmmo],
        "workshop" => &[Wrench, Drill, Jerrycan, Lubricant, PropaneTank, CircuitBoard, TinCan, Tape],
        "police" => &[PistolAmmo, PistolAmmo, RifleAmmo, Grenade, MedKit, CircuitBoard, Laptop],
        "office" => &[Laptop, LightBulb, CircuitBoard, Thermos, Tape, Camera, PistolAmmo],
        "school" => &[Laptop, LightBulb, Tape, Gamepad, Thermos, RubberDuck],
        "hotel" => &[AlarmClock, AlarmClock, LightBulb, Camera, Rations, RubberDuck, Boombox],
        "shop" => &[Camera, CassettePlayer, Gamepad, Boombox, PlasticJug, RubberDuck, Rations],
        _ => &[TinCan, TinCan, AlarmClock, LightBulb, PlasticJug, CassettePlayer, BrassPot, RubberDuck, Gamepad, CannedFish, Tape, Thermos, Wrench, Boombox, Microwave],
    }
}
pub fn loot_item(usage: &str, r: &mut Rng) -> Item {
    if r.chance(0.06) { *r.pick(&[MedKit, RadFlush, PistolAmmo, RifleAmmo]) } else { *r.pick(table(usage)) }
}
/// How many come in one pickup.
pub fn stack(i: Item, r: &mut Rng) -> u32 {
    match i {
        PistolAmmo => 4 + (r.u() % 9) as u32,
        RifleAmmo => 2 + (r.u() % 4) as u32,
        _ => 1,
    }
}
pub fn loot_bag(usage: &str, r: &mut Rng) -> Bag {
    let mut b = Bag::default();
    for _ in 0..r.u() % 4 {
        let i = loot_item(usage, r);
        b.add(i, stack(i, r));
    }
    if r.chance(0.4) {
        b.add(*r.pick(&[Wood, Cloth, Screws, Adhesive]), 1 + (r.u() % 3) as u32);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scrapping_conserves_and_removes_junk() {
        let mut b = Bag::default();
        b.add(TinCan, 3);
        b.add(MedKit, 1);
        let got = b.scrap();
        assert_eq!((got.count(Steel), b.count(Steel), b.count(TinCan), b.count(MedKit)), (6, 6, 0, 1));
    }
    #[test]
    fn every_recipe_component_comes_from_some_junk_or_container() {
        let all = [TinCan, AlarmClock, Boombox, PlasticJug, CircuitBoard, Wrench, Laptop, Camera, LightBulb, CassettePlayer, Tape, Drill, Jerrycan, Lubricant, BrassPot, Gamepad, Thermos, Microwave, PropaneTank, RubberDuck];
        let mut have = vec![Wood];
        for i in all {
            if let Use::Junk(p) = i.def().usage {
                have.extend(p.iter().map(|x| x.0));
            }
        }
        for r in RECIPES {
            assert!(r.needs.iter().all(|n| have.contains(&n.0)), "{:?}", r.makes);
        }
    }
}
