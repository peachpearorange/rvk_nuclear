//! Items, what junk breaks down into, loot tables and crafting recipes. All plain data.
use crate::city::Rng;
use crate::perks::Perk;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Item {
    // components
    Steel, Wood, Plastic, Glass, Copper, Circuitry, Adhesive, Cloth, Oil, Screws, Chemicals,
    // junk
    TinCan, AlarmClock, Boombox, PlasticJug, CircuitBoard, Wrench, Laptop, Camera, LightBulb, CassettePlayer,
    Tape, Drill, Jerrycan, Lubricant, BrassPot, Gamepad, Thermos, Microwave, PropaneTank, RubberDuck, Bleach,
    // aid
    Rations, CannedFish, MedKit, RadFlush,
    // drugs
    Iodine, Morphine, Berserk, Steroids, Steam,
    // gear
    PistolAmmo, RifleAmmo, Crowbar, Pistol, Rifle, Grenade, ArmourPlate, PumpController,
    // for the time machine
    AtomClock, RadioTube, MagnetCoil,
    Record, Ticket,
    Krona,
}
use Item::*;

#[derive(Clone, Copy)]
pub enum Use {
    Component,
    Junk(&'static [(Item, u32)]),
    /// hp restored, rads added (negative removes)
    Aid(f32, f32),
    /// The same, but it takes a while to go down.
    Food(f32, f32),
    /// Seconds it works, and the risk of getting hooked.
    Drug(f32, f32),
    Money,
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
        match self {
            Steel => d("Stál", 0.1, "steel_bits", 1.0, 0.0, Component),
            Wood => d("Viður", 0.1, "wood_bits", 1.0, 0.0, Component),
            Plastic => d("Plast", 0.1, "plastic_bits", 1.0, 0.0, Component),
            Glass => d("Gler", 0.1, "glass_bits", 1.0, 0.0, Component),
            Copper => d("Kopar", 0.1, "copper_coil", 1.0, 0.0, Component),
            Circuitry => d("Rafrásir", 0.1, "chips", 1.0, 0.0, Component),
            Adhesive => d("Lím", 0.1, "glue", 1.0, 0.0, Component),
            Cloth => d("Tau", 0.1, "rags", 1.0, 0.0, Component),
            Oil => d("Olía", 0.1, "oil_bottle", 1.0, 0.0, Component),
            Screws => d("Skrúfur", 0.1, "screws", 1.0, 0.0, Component),
            Chemicals => d("Íðefni", 0.1, "flask", 1.0, 0.0, Component),
            TinCan => d("Niðursuðudós", 0.2, "can", 1.0, 0.0, Junk(&[(Steel, 2)])),
            AlarmClock => d("Vekjaraklukka", 0.5, "alarm_clock", 1.0, 0.0, Junk(&[(Copper, 1), (Glass, 1), (Screws, 1)])),
            Boombox => d("Ferðatæki", 3.0, "boombox", 0.7, 0.0, Junk(&[(Plastic, 3), (Circuitry, 1), (Copper, 2)])),
            PlasticJug => d("Plastbrúsi", 0.3, "plastic_jug", 1.0, 0.0, Junk(&[(Plastic, 2)])),
            CircuitBoard => d("Rásaspjald hersins", 1.0, "circuit_board", 0.7, 0.0, Junk(&[(Circuitry, 3), (Copper, 2)])),
            Wrench => d("Skrúflykill", 1.0, "wrench", 1.2, 0.01, Junk(&[(Steel, 3), (Screws, 1)])),
            Laptop => d("Ónýt fartölva", 2.0, "laptop", 0.6, 0.0, Junk(&[(Circuitry, 2), (Plastic, 2), (Glass, 1), (Screws, 2)])),
            Camera => d("Myndavél ferðamanns", 1.0, "camera", 1.0, 0.0, Junk(&[(Glass, 2), (Circuitry, 1), (Screws, 1)])),
            LightBulb => d("Ljósapera", 0.1, "bulb", 1.3, 0.0, Junk(&[(Glass, 1), (Copper, 1)])),
            CassettePlayer => d("Kassettutæki", 0.6, "cassette_player", 1.2, 0.0, Junk(&[(Plastic, 1), (Copper, 1), (Screws, 1)])),
            Tape => d("Heftiplástur", 0.1, "tape", 2.0, 0.0, Junk(&[(Adhesive, 2), (Cloth, 1)])),
            Drill => d("Borvél", 1.5, "drill", 1.2, 0.0, Junk(&[(Steel, 2), (Screws, 2), (Copper, 1)])),
            Jerrycan => d("Bensínbrúsi", 3.0, "jerrycan", 0.9, 0.0, Junk(&[(Steel, 3), (Oil, 3)])),
            Lubricant => d("Smurúði", 0.4, "spray_can", 1.3, 0.0, Junk(&[(Oil, 2), (Steel, 1)])),
            BrassPot => d("Messingpottur", 1.5, "brass_pot", 0.8, 0.0, Junk(&[(Copper, 3)])),
            Gamepad => d("Leikjastýring", 0.4, "gamepad", 0.5, 0.0, Junk(&[(Plastic, 2), (Circuitry, 1)])),
            Thermos => d("Límdur hitabrúsi", 0.6, "thermos", 1.0, 0.0, Junk(&[(Steel, 1), (Adhesive, 2), (Glass, 1)])),
            Microwave => d("Örbylgjuofn", 6.0, "microwave", 0.5, 0.0, Junk(&[(Steel, 4), (Circuitry, 1), (Glass, 1), (Copper, 1)])),
            PropaneTank => d("Gaskútur", 5.0, "propane_tank", 0.8, 0.0, Junk(&[(Steel, 4), (Oil, 1)])),
            RubberDuck => d("Gúmmíönd", 0.2, "rubber_duck", 0.6, 0.0, Junk(&[(Plastic, 1), (Cloth, 1)])),
            Bleach => d("Klórbrúsi", 1.0, "bleach", 1.0, 0.0, Junk(&[(Chemicals, 3), (Plastic, 1)])),
            Rations => d("Neyðarskammtur", 0.5, "rations", 1.0, 0.0, Food(25.0, 6.0)),
            CannedFish => d("Fiskur í dós", 0.3, "fish_can", 1.6, 0.0, Food(15.0, 12.0)),
            MedKit => d("Sjúkrakassi", 1.0, "med_kit", 0.7, 0.0, Aid(60.0, 0.0)),
            RadFlush => d("Geislaskol", 0.2, "radflush", 1.0, 0.0, Aid(0.0, -300.0)),
            Iodine => d("Joðtöflur", 0.1, "pills_white", 1.0, 0.0, Drug(240.0, 0.0)),
            Morphine => d("Morfín", 0.1, "syringe_blue", 1.0, 0.0, Drug(120.0, 0.1)),
            Berserk => d("Berserkur", 0.1, "syringe_red", 1.0, 0.0, Drug(120.0, 0.1)),
            Steroids => d("Sterar", 0.1, "pills_brown", 1.0, 0.0, Drug(120.0, 0.1)),
            Steam => d("Gufa", 0.1, "inhaler", 1.0, 0.0, Drug(10.0, 0.15)),
            PistolAmmo => d("9 mm skot", 0.01, "ammo_box", 0.8, 0.0, Ammo),
            RifleAmmo => d("7,62 skot", 0.02, "ammo_box", 1.0, 0.0, Ammo),
            Crowbar => d("Kúbein", 3.0, "crowbar", 1.0, 0.02, Weapon(self::Weapon { damage: 22.0, range: 2.4, delay: 0.55, ammo: None, clip: 0, spread: 0.0 })),
            Pistol => d("9 mm skammbyssa", 2.0, "pistol", 1.0, 0.017, Weapon(self::Weapon { damage: 24.0, range: 90.0, delay: 0.24, ammo: Some(PistolAmmo), clip: 12, spread: 0.014 })),
            Rifle => d("Veiðiriffill", 6.0, "rifle", 1.0, 0.024, Weapon(self::Weapon { damage: 75.0, range: 300.0, delay: 1.3, ammo: Some(RifleAmmo), clip: 5, spread: 0.002 })),
            Grenade => d("Handsprengja", 0.5, "grenade", 1.0, 0.03, Thrown(crate::effects::BLAST_DAMAGE)),
            ArmourPlate => d("Brynplata úr skroti", 4.0, "armour_plate", 1.0, 0.0, Component),
            PumpController => d("Dælustýring", 2.0, "pump_controller", 1.0, 0.0, Quest),
            AtomClock => d("Atómklukka", 4.0, "atom_clock", 1.0, 0.0, Quest),
            RadioTube => d("Sendilampi", 1.0, "radio_tube", 1.0, 0.0, Quest),
            MagnetCoil => d("Segulspóla", 6.0, "magnet_coil", 1.0, 0.0, Quest),
            Record => d("Plata nr. 5", 0.2, "record", 1.0, 0.0, Quest),
            Ticket => d("Boðsmiði í Hörpu", 0.0, "ticket", 1.0, 0.0, Quest),
            Krona => d("Krónur", 0.0, "coins", 1.0, 0.0, Money),
        }
    }
    pub fn weapon(self) -> Option<Weapon> {
        if let Use::Weapon(w) = self.def().usage { Some(w) } else { None }
    }
}

/// The sections of the inventory.
pub const SECTIONS: [&str; 5] = ["VOPN", "NEYSLUVÖRUR", "BÚNAÐUR", "ÝMISLEGT", "DISKLINGAR"];
impl Item {
    pub fn section(self) -> usize {
        match self.def().usage {
            Use::Weapon(_) | Use::Thrown(_) | Use::Ammo => 0,
            Use::Aid(..) | Use::Food(..) | Use::Drug(..) => 1,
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
    /// Break one kind of junk, or all of it, down into components, with this many extra of each. Returns what came out.
    pub fn scrap(&mut self, only: Option<Item>, extra: u32) -> Bag {
        let mut got = Bag::default();
        let junk: Vec<_> = self.0.iter().filter(|(i, _)| only.is_none_or(|o| o == **i)).filter_map(|(i, n)| if let Use::Junk(p) = i.def().usage { Some((*i, *n, p)) } else { None }).collect();
        for (i, n, parts) in junk {
            self.0.remove(&i);
            for (p, k) in parts {
                got.add(*p, (k + extra) * n);
                self.add(*p, (k + extra) * n);
            }
        }
        got
    }
}

pub struct Recipe {
    pub makes: (Item, u32),
    pub needs: &'static [(Item, u32)],
    /// What you have to know.
    pub perk: Option<Perk>,
}
pub const RECIPES: &[Recipe] = &[
    Recipe { makes: (MedKit, 1), needs: &[(Cloth, 1), (Adhesive, 1), (Plastic, 1)], perk: None },
    Recipe { makes: (RadFlush, 1), needs: &[(Plastic, 2), (Glass, 2), (Oil, 1)], perk: None },
    Recipe { makes: (Iodine, 1), needs: &[(Chemicals, 2), (Plastic, 1)], perk: None },
    Recipe { makes: (Morphine, 1), needs: &[(Chemicals, 3), (Glass, 1)], perk: Some(Perk::Chemist) },
    Recipe { makes: (Berserk, 1), needs: &[(Chemicals, 2), (Glass, 1), (Oil, 1)], perk: Some(Perk::Chemist) },
    Recipe { makes: (Steroids, 1), needs: &[(Chemicals, 3), (Plastic, 1), (Oil, 1)], perk: Some(Perk::Chemist) },
    Recipe { makes: (Steam, 1), needs: &[(Chemicals, 2), (Plastic, 1), (Copper, 1)], perk: Some(Perk::Chemist) },
    Recipe { makes: (PistolAmmo, 12), needs: &[(Copper, 2), (Steel, 2)], perk: None },
    Recipe { makes: (RifleAmmo, 5), needs: &[(Copper, 2), (Steel, 3)], perk: None },
    Recipe { makes: (Grenade, 1), needs: &[(Steel, 3), (Oil, 2), (Circuitry, 1), (Screws, 1)], perk: Some(Perk::Explosives) },
    Recipe { makes: (ArmourPlate, 1), needs: &[(Steel, 8), (Cloth, 2), (Screws, 3), (Adhesive, 1)], perk: Some(Perk::Armourer) },
    Recipe { makes: (Pistol, 1), needs: &[(Steel, 10), (Screws, 6), (Oil, 2)], perk: None },
    Recipe { makes: (Rifle, 1), needs: &[(Steel, 16), (Wood, 4), (Screws, 8), (Glass, 2), (Oil, 3)], perk: Some(Perk::Gunsmith) },
];

fn table(usage: &str) -> &'static [Item] {
    match usage {
        "medical" => &[MedKit, RadFlush, Tape, Tape, PlasticJug, Laptop, LightBulb, Bleach, Bleach, Morphine, Iodine, Steroids],
        "food" => &[CannedFish, Rations, TinCan, BrassPot, Microwave, PlasticJug, Thermos],
        "bar" => &[CannedFish, TinCan, Boombox, BrassPot, LightBulb, PistolAmmo, Steam],
        "workshop" => &[Wrench, Drill, Jerrycan, Lubricant, PropaneTank, CircuitBoard, TinCan, Tape],
        "police" => &[PistolAmmo, PistolAmmo, RifleAmmo, Grenade, MedKit, CircuitBoard, Laptop, Berserk],
        "office" => &[Laptop, LightBulb, CircuitBoard, Thermos, Tape, Camera, PistolAmmo],
        "school" => &[Laptop, LightBulb, Tape, Gamepad, Thermos, RubberDuck],
        "hotel" => &[AlarmClock, AlarmClock, LightBulb, Camera, Rations, RubberDuck, Boombox],
        "shop" => &[Camera, CassettePlayer, Gamepad, Boombox, PlasticJug, RubberDuck, Rations],
        _ => &[TinCan, TinCan, AlarmClock, LightBulb, PlasticJug, CassettePlayer, BrassPot, RubberDuck, Gamepad, CannedFish, CannedFish, Rations, Tape, Thermos, Wrench, Boombox, Microwave, Bleach],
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
    if r.chance(0.3) {
        b.add(Krona, 3 + (r.u() % 13) as u32);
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
        let got = b.clone().scrap(None, 1);
        assert_eq!(got.count(Steel), 9);
        assert!(b.scrap(Some(Wrench), 0).0.is_empty());
        let got = b.scrap(None, 0);
        assert_eq!((got.count(Steel), b.count(Steel), b.count(TinCan), b.count(MedKit)), (6, 6, 0, 1));
    }
    #[test]
    fn everything_has_a_model() {
        let made = RECIPES.iter().flat_map(|r| r.needs.iter().map(|n| n.0).chain([r.makes.0]));
        for i in ["medical", "food", "bar", "workshop", "police", "office", "school", "hotel", "shop", ""].iter().flat_map(|u| table(u).to_vec()).chain(made).chain([Crowbar, PumpController, AtomClock, RadioTube, MagnetCoil, Record, Ticket, Krona]) {
            assert!(crate::models::build(i.def().model, 2.2).iter().any(|m| !m.geo.is_empty()), "{i:?}");
        }
    }
    #[test]
    fn every_recipe_component_comes_from_some_junk_or_container() {
        let all = [TinCan, AlarmClock, Boombox, PlasticJug, CircuitBoard, Wrench, Laptop, Camera, LightBulb, CassettePlayer, Tape, Drill, Jerrycan, Lubricant, BrassPot, Gamepad, Thermos, Microwave, PropaneTank, RubberDuck, Bleach];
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
