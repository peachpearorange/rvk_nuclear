//! What you wear, and what can be done to weapons at a workbench.
use crate::items::*;
use crate::player::Player;
use crate::prelude::*;
use serde::{Deserialize, Serialize};
use Item::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Slot { Head, Body, Armour, Feet, Back }
/// A piece of clothing. One can be worn in each slot.
#[derive(Clone, Copy)]
pub struct Wear {
    pub slot: Slot,
    /// Share of a blow it stops.
    pub armour: f32,
    /// Share of radiation it keeps out.
    pub seal: f32,
    /// More kilos to carry.
    pub carry: f32,
    /// Times your speed.
    pub speed: f32,
    /// Times the distance at which you are noticed when sneaking.
    pub seen: f32,
}
impl Wear {
    pub const fn new(slot: Slot, armour: f32) -> Wear {
        Wear { slot, armour, seal: 0.0, carry: 0.0, speed: 1.0, seen: 1.0 }
    }
    /// What it does, in a few words.
    pub fn text(&self) -> String {
        let mut t = vec![];
        if self.armour > 0.0 { t.push(format!("VÖRN {:.0}%", self.armour * 100.0)) }
        if self.seal > 0.0 { t.push(format!("GEISLUN -{:.0}%", self.seal * 100.0)) }
        if self.carry > 0.0 { t.push(format!("+{:.0} kg", self.carry)) }
        if self.speed != 1.0 { t.push(format!("HRAÐI {:+.0}%", (self.speed - 1.0) * 100.0)) }
        if self.seen != 1.0 { t.push(format!("SÉST {:.0}% VERR", (1.0 - self.seen) * 100.0)) }
        t.join("  ")
    }
}

/// Something done to a weapon.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Mod { Sharp, Nails, Weight, Grip, Silencer, Magazine, Sight, Barrel }
use Mod::*;
pub const MODS: [Mod; 8] = [Sharp, Nails, Weight, Grip, Barrel, Magazine, Sight, Silencer];
impl Mod {
    pub fn name(self) -> &'static str {
        match self {
            Sharp => "Brýnd egg",
            Nails => "Naglar",
            Weight => "Þyngdur haus",
            Grip => "Vafið skaft",
            Silencer => "Hljóðdeyfir",
            Magazine => "Stórt magasín",
            Sight => "Punktasjónauki",
            Barrel => "Framlengt hlaup",
        }
    }
    pub fn needs(self) -> &'static [(Item, u32)] {
        match self {
            Sharp => &[(Steel, 1), (Oil, 1)],
            Nails => &[(Steel, 2), (Screws, 6)],
            Weight => &[(Steel, 5), (Adhesive, 1)],
            Grip => &[(Cloth, 2), (Adhesive, 1)],
            Silencer => &[(Steel, 4), (Cloth, 1), (Screws, 2)],
            Magazine => &[(Steel, 3), (Screws, 2)],
            Sight => &[(Glass, 2), (Circuitry, 1), (Screws, 2)],
            Barrel => &[(Steel, 6), (Oil, 1)],
        }
    }
    pub fn fits(self, i: Item) -> bool {
        match self {
            Sharp => matches!(i, Knife | Machete | Axe | Spear),
            Nails => i == Bat,
            Weight => matches!(i, Crowbar | Sledge),
            Grip => i.weapon().is_some_and(|w| w.ammo.is_none()),
            // One or the other on the muzzle.
            Silencer => matches!(i, Pistol | Smg | Rifle),
            Barrel => matches!(i, Pistol | Rifle | Shotgun),
            Magazine => matches!(i, Pistol | Smg | Rifle),
            Sight => matches!(i, Pistol | Smg | Shotgun),
        }
    }
    fn change(self, w: &mut Weapon) {
        match self {
            Sharp | Weight => w.damage *= 1.25,
            Nails => w.damage *= 1.4,
            Grip => w.delay /= 1.2,
            Silencer => w.loud = 12.0,
            Magazine => w.clip = w.clip * 3 / 2,
            Sight => (w.spread, w.zoom) = (w.spread * 0.5, 30.0),
            Barrel => w.damage *= 1.2,
        }
    }
    /// What it does to this weapon.
    pub fn text(self, w: &Weapon) -> String {
        let mut n = *w;
        self.change(&mut n);
        match self {
            Silencer => "ÓVINIR HEYRA MIKLU VERR".into(),
            Magazine => format!("SKOT {} > {}", w.clip, n.clip),
            Sight => "NÁKVÆMARI".into(),
            Grip => "20% HRAÐARI".into(),
            _ => format!("SKAÐI +{:.0}%", (n.damage / w.damage - 1.0) * 100.0),
        }
    }
    /// Model, and where it goes on this weapon.
    pub fn model(self, i: Item) -> Option<(&'static str, Vec3)> {
        let muzzle = match i { Pistol => Vec3::new(0.16, 0.057, 0.0), Smg => Vec3::new(0.255, 0.05, 0.0), Shotgun => Vec3::new(0.58, 0.02, 0.0), _ => Vec3::new(0.6, 0.018, 0.0) };
        Some(match self {
            Sharp => return None,
            Nails => ("fit_nails", Vec3::ZERO),
            Grip => ("fit_grip", Vec3::ZERO),
            Weight => ("fit_weight", Vec3::Y * if i == Sledge { 0.27 } else { 0.13 }),
            Silencer => ("fit_silencer", muzzle),
            Barrel => ("fit_barrel", muzzle),
            Magazine => ("fit_magazine", match i { Pistol => Vec3::new(-0.041, -0.052, 0.0), Smg => Vec3::new(0.06, -0.14, 0.0), _ => Vec3::new(-0.055, -0.045, 0.0) }),
            Sight => ("fit_sight", match i { Pistol => Vec3::new(-0.01, 0.075, 0.0), Smg => Vec3::new(0.0, 0.069, 0.0), _ => Vec3::new(-0.05, 0.037, 0.0) }),
        })
    }
}

/// Weapons taken out by the keys 1, 2 and 3.
pub const RACKS: [&[Item]; 3] = [&[Crowbar, Knife, Bat, Machete, Axe, Spear, Sledge], &[Pistol, Smg], &[Rifle, Shotgun]];

impl Player {
    pub fn has(&self, i: Item, m: Mod) -> bool {
        self.mods.contains(&(i, m))
    }
    /// A weapon as it is after what you have done to it.
    pub fn arm(&self, i: Item) -> Weapon {
        let mut w = i.weapon().expect("weapon");
        MODS.iter().filter(|m| self.has(i, **m)).for_each(|m| m.change(&mut w));
        w
    }
    /// Every weapon you have with everything that fits it.
    pub fn fittings(&self) -> Vec<(Item, Mod)> {
        self.bag.0.keys().filter(|i| i.weapon().is_some()).flat_map(|i| MODS.iter().filter(|m| m.fits(*i)).map(|m| (*i, *m))).collect()
    }
    /// Do this to a weapon, if you have what it takes. A silencer and a long barrel take each other's place.
    pub fn fit(&mut self, i: Item, m: Mod) -> bool {
        let ok = self.bag.count(i) > 0 && !self.has(i, m) && m.needs().iter().all(|(i, n)| self.bag.count(*i) >= *n);
        if ok {
            m.needs().iter().for_each(|(i, n)| _ = self.bag.take(*i, *n));
            for o in [Silencer, Barrel] {
                if matches!(m, Silencer | Barrel) {
                    self.mods.remove(&(i, o));
                }
            }
            self.mods.insert((i, m));
        }
        ok
    }
    pub fn wears(&self, i: Item) -> bool {
        self.wear.contains(&i) || i == ArmourPlate && self.worn
    }
    /// Put it on, in place of what was there, or take it off.
    pub fn dress(&mut self, i: Item) {
        let slot = |i: Item| if i == ArmourPlate { Some(Slot::Armour) } else { i.wear().map(|w| w.slot) };
        let on = !self.wears(i);
        self.wear.retain(|o| slot(*o) != slot(i));
        self.worn &= slot(i) != Some(Slot::Armour);
        if on && i == ArmourPlate {
            self.worn = true;
        } else if on {
            self.wear.insert(i);
        }
    }
    /// What has left the bag is neither worn nor improved any more.
    pub fn tidy(&mut self) {
        self.worn &= self.bag.count(ArmourPlate) > 0;
        self.wear.retain(|i| self.bag.0.contains_key(i));
        self.mods.retain(|(i, _)| self.bag.0.contains_key(i));
    }
    pub fn clothes(&self) -> impl Iterator<Item = Wear> {
        self.wear.iter().filter_map(|i| i.wear())
    }
    pub fn armoured(&self) -> bool {
        self.worn || self.clothes().any(|w| w.slot == Slot::Armour)
    }
    /// Share of a blow that is stopped: by plates, more the more of them, up to three, and by clothes.
    pub fn armour(&self) -> f32 {
        let plates = if self.worn { self.plate() * self.bag.count(ArmourPlate).min(3) as f32 } else { 0.0 };
        (plates + self.clothes().map(|w| w.armour).sum::<f32>()).min(0.75)
    }
}

/// Clothes and weapons in containers of this kind, now and then.
pub fn find(usage: &str, r: &mut crate::city::Rng) -> Option<Item> {
    let table: &[Item] = match usage {
        "medical" => &[GasMask, RadSuit, Sneakers],
        "bar" => &[Bat, Knife, LeatherJacket],
        "workshop" => &[Axe, Sledge, HardHat, WorkBoots, Fatigues, GasMask, Shells],
        "police" => &[Vest, Helmet, Smg, Shotgun, Shells, GasMask, WorkBoots, Fatigues],
        "office" => &[Backpack, Sneakers, Parka],
        "school" => &[Backpack, Sneakers, Beanie, Bat],
        "hotel" => &[Parka, LeatherJacket, Backpack, Lopapeysa],
        "shop" => &[Lopapeysa, Parka, Beanie, Backpack, WorkBoots, Machete, Knife],
        _ => &[Lopapeysa, Lopapeysa, Beanie, Parka, Sneakers, WorkBoots, Knife, Knife, Bat, LeatherJacket, Backpack, Axe, Shells, Machete],
    };
    r.chance(0.16).then(|| *r.pick(table))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn someone() -> Player {
        Player::new(&crate::world::make().0)
    }
    #[test]
    fn clothes_add_up_and_slots_hold_one() {
        let mut pl = someone();
        for i in [Lopapeysa, Parka, Helmet, Vest, Backpack, ArmourPlate, RadSuit, Sneakers] {
            pl.bag.add(i, 1);
        }
        let (carry, exposed) = (pl.carry(), pl.exposed());
        for i in [Lopapeysa, Parka, Helmet, Vest, Backpack] {
            pl.dress(i);
        }
        assert!(!pl.wears(Lopapeysa) && pl.wears(Parka) && pl.armoured());
        let sum: f32 = [Parka, Helmet, Vest].iter().map(|i| i.wear().unwrap().armour).sum();
        assert!((pl.armour() - sum).abs() < 1e-5 && pl.carry() == carry + 25.0);
        // Plates and a vest go in the same place.
        pl.dress(ArmourPlate);
        assert!(pl.worn && !pl.wears(Vest));
        pl.dress(Vest);
        assert!(!pl.worn && pl.wears(Vest));
        pl.dress(RadSuit);
        assert!(pl.exposed() < exposed * 0.6);
        pl.bag.take(Vest, 1);
        pl.tidy();
        assert!(!pl.armoured());
    }
    #[test]
    fn weapons_get_better() {
        let mut pl = someone();
        for i in RACKS.iter().flat_map(|r| r.iter()) {
            pl.bag.add(*i, 1);
        }
        assert!(!pl.fit(Pistol, Silencer));
        for (i, n) in MODS.iter().flat_map(|m| m.needs()) {
            pl.bag.add(*i, n * 20);
        }
        let all = pl.fittings();
        for i in RACKS.iter().flat_map(|r| r.iter()) {
            assert!(all.iter().any(|f| f.0 == *i), "{i:?}");
        }
        for (i, m) in all {
            let (old, _) = (pl.arm(i), assert!(pl.fit(i, m), "{i:?} {m:?}"));
            let new = pl.arm(i);
            assert!(new.damage > old.damage || new.delay < old.delay || new.clip > old.clip || new.loud < old.loud || new.spread < old.spread, "{i:?} {m:?}");
            assert!(m.model(i).is_none_or(|(n, _)| crate::models::build(n, 1.0).iter().any(|g| !g.geo.is_empty())));
        }
        assert!(pl.has(Pistol, Silencer) && !pl.has(Pistol, Barrel));
        let s = serde_json::to_string(&pl.mods).unwrap();
        assert_eq!(serde_json::from_str::<std::collections::BTreeSet<(Item, Mod)>>(&s).unwrap(), pl.mods);
        pl.bag.take(Bat, 1);
        pl.tidy();
        assert!(!pl.has(Bat, Nails) && pl.has(Axe, Sharp));
    }
    #[test]
    fn all_gear_can_be_found_and_drawn() {
        let kinds = ["medical", "food", "bar", "workshop", "police", "office", "school", "hotel", "shop", ""];
        let mut r = crate::city::Rng::new(3);
        let found: std::collections::BTreeSet<Item> = (0..9000).filter_map(|i| find(kinds[i % 10], &mut r)).collect();
        for i in ALL {
            assert!(crate::models::build(i.def().model, 1.0).iter().any(|g| !g.geo.is_empty()), "{i:?}");
            assert!(found.contains(&i) || RECIPES.iter().any(|r| r.makes.0 == i) || crate::trade::SHOPS.iter().any(|s| s.1.iter().any(|x| x.0 == i)), "{i:?} cannot be had");
            assert!(i.value() > 0, "{i:?}");
        }
    }
    const ALL: [Item; 24] = [Knife, Bat, Machete, Axe, Spear, Sledge, Smg, Shotgun, Shells, Lopapeysa, Parka, LeatherJacket, Fatigues, RadSuit, Beanie, HardHat, Helmet, GasMask, SignArmour, TyreArmour, Vest, Sneakers, WorkBoots, Backpack];
}
