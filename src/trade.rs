//! Buying and selling. Whoever trades has the same things again after you have slept.
use crate::items::*;
use crate::npc::Who;
use crate::perks::Perk;
use crate::player::Player;
use Item::*;

/// What each of them sells, and the money they have.
pub const SHOPS: [(Who, &[(Item, u32)]); 6] = [
    (Who::Ragna, &[(Crowbar, 1), (Pistol, 1), (PistolAmmo, 60), (RifleAmmo, 20), (Grenade, 4), (Shotgun, 1), (Shells, 20), (Machete, 1), (Sledge, 1), (Helmet, 1), (ArmourPlate, 1), (Steel, 20), (Screws, 15), (Copper, 10), (Adhesive, 8), (Circuitry, 5), (Krona, 400)]),
    (Who::Disa, &[(Water, 6), (Rations, 6), (CannedFish, 8), (Steam, 3), (Berserk, 2), (Steroids, 2), (Lopapeysa, 2), (LeatherJacket, 1), (Beanie, 2), (Sneakers, 1), (Backpack, 1), (Krona, 200)]),
    (Who::Stella, &[(Water, 6), (CannedFish, 12), (PistolAmmo, 30), (RifleAmmo, 30), (Oil, 10), (Cloth, 6), (Knife, 1), (Parka, 1), (WorkBoots, 1), (Shells, 10), (Krona, 200)]),
    (Who::Bjarki, &[(Bandages, 6), (Antibiotics, 3), (MedKit, 5), (RadFlush, 5), (Iodine, 3), (Morphine, 3), (Chemicals, 8), (GasMask, 1), (RadSuit, 1), (Krona, 200)]),
    (Who::Thordis, &[(Steel, 40), (Screws, 30), (Copper, 20), (Circuitry, 15), (Oil, 10), (Adhesive, 8), (Plastic, 15), (Glass, 8), (HardHat, 1), (ArmourPlate, 2), (Krona, 600)]),
    (Who::Lulli, &[(Cocaine, 4), (Morphine, 4), (Berserk, 3), (Steroids, 3), (Steam, 4), (Krona, 300)]),
];
/// Where their things are kept among the containers.
pub fn till(w: Who) -> u64 {
    (1 << 40) + 3800 + SHOPS.iter().position(|s| s.0 == w).expect("shop") as u64
}
pub fn stock(w: Who) -> Bag {
    Bag(SHOPS.iter().find(|s| s.0 == w).expect("shop").1.iter().copied().collect())
}

impl Item {
    /// Krónur, before anyone haggles.
    pub fn value(self) -> u32 {
        match self {
            Steel | Wood | Plastic | Cloth | Krona | DirtyWater | EmptyBottle => 1,
            Glass | Copper | Oil | Screws | PistolAmmo => 2,
            Adhesive => 3,
            Chemicals | RifleAmmo => 4,
            Circuitry | Water | Bandages => 5,
            CannedFish | FoxMeat | SheepMeat | HorseMeat => 6,
            Rations | CookedFox | CookedSheep | CookedHorse => 10,
            Crowbar => 15,
            Iodine => 20,
            RadFlush | Grenade | Antibiotics => 30,
            Steam => 35,
            MedKit | Morphine => 40,
            Berserk | Steroids => 45,
            Cocaine => 50,
            Pistol => 80,
            ArmourPlate => 100,
            Rifle => 250,
            Shells => 3,
            Beanie | Bat => 8,
            Knife => 10,
            HardHat | Spear => 15,
            Lopapeysa | Sneakers | Fatigues => 25,
            Machete | Axe | Parka | WorkBoots => 30,
            Sledge | Helmet | Backpack => 40,
            LeatherJacket | GasMask | SignArmour => 50,
            TyreArmour => 60,
            RadSuit => 90,
            Vest | Smg => 180,
            Shotgun => 160,
            i => if let Use::Junk(p) = i.def().usage { p.iter().map(|(i, n)| i.value() * n).sum() } else { 0 },
        }
    }
}
impl Player {
    /// What you pay for one, and what you get for one.
    pub fn price(&self, i: Item) -> (u32, u32) {
        let (v, k) = (i.value() as f32, self.perk(Perk::Haggle) as f32);
        ((v * (1.5 - 0.2 * k)).ceil() as u32, (v * (0.5 + 0.1 * k)).floor().max(1.0) as u32)
    }
    /// Things on one side of the counter: theirs, or yours.
    pub fn wares(&self, shop: &Bag, yours: bool) -> Vec<(Item, u32)> {
        let b = if yours { &self.bag } else { shop };
        // Not the last weapon in your hand, nor what others are waiting for.
        b.0.iter().map(|(i, n)| (*i, n - (yours && *i == self.weapon) as u32)).filter(|(i, n)| *n > 0 && *i != Krona && i.value() > 0).collect()
    }
    /// Buy or sell up to `n`, as many as there is money for. Returns how many.
    pub fn deal(&mut self, shop: &mut Bag, i: Item, n: u32, sell: bool) -> u32 {
        let (buy, get) = self.price(i);
        let each = if sell { get } else { buy };
        let (from, to) = if sell { (&mut self.bag, shop) } else { (shop, &mut self.bag) };
        let n = n.min(to.count(Krona) / each).min(from.count(i));
        if n > 0 {
            from.take(i, n);
            to.add(i, n);
            to.take(Krona, n * each);
            from.add(Krona, n * each);
        }
        self.tidy();
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn money_changes_hands() {
        let mut pl = Player::new(&crate::world::make().0);
        let mut shop = stock(Who::Bjarki);
        assert_eq!(pl.deal(&mut shop, MedKit, 1, false), 0);
        pl.bag.add(Krona, 130);
        assert_eq!(pl.price(MedKit), (60, 20));
        assert_eq!(pl.deal(&mut shop, MedKit, 9, false), 2);
        assert_eq!((pl.bag.count(MedKit), pl.bag.count(Krona), shop.count(MedKit), shop.count(Krona)), (3, 10, 3, 320));
        assert_eq!(pl.deal(&mut shop, MedKit, 1, true), 1);
        assert_eq!((pl.bag.count(Krona), shop.count(Krona)), (30, 300));
        // The gun in your hand stays there, and nobody gains by going back and forth.
        assert!(!pl.wares(&shop, true).iter().any(|w| w.0 == Pistol));
        pl.perks.insert(Perk::Haggle, 2);
        for (_, s) in SHOPS {
            assert!(s.iter().all(|(i, _)| pl.price(*i).0 >= pl.price(*i).1), "{s:?}");
        }
    }
}
