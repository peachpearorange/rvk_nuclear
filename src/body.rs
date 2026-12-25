//! What drugs and broken limbs do to you.
use crate::items::{Item, Use};
use crate::perks::Perk;
use crate::player::{Log, Player};

/// Parts that can be put out of action one by one. Left and right count as one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Limb {
    Head,
    Arm,
    Leg,
    /// The rest, which can't.
    Body,
}
impl Limb {
    pub const ALL: [Limb; 3] = [Limb::Head, Limb::Arm, Limb::Leg];
    pub fn name(self) -> &'static str {
        ["Höfuð", "Handleggur", "Fótur", ""][self as usize]
    }
    /// The one lying on the floor of a sentence: "Ræningi: fótur lamaður".
    pub fn lamed(self) -> &'static str {
        ["höfuð lamað", "handleggur lamaður", "fótur lamaður", ""][self as usize]
    }
}
/// Damage that puts one of yours out of action.
pub const LIMB: f32 = 40.0;
/// Speed of everything else while `Item::Steam` works.
pub const SLOW: f32 = 0.4;

impl Player {
    pub fn lame(&self, l: Limb) -> bool {
        self.limbs[l as usize] >= LIMB
    }
    pub fn wound(&mut self, l: Limb, dmg: f32, log: &mut Log) {
        if l == Limb::Body || self.lame(l) {
            return;
        }
        self.limbs[l as usize] += dmg * self.soft() * if self.perk(Perk::Bones) > 0 { 0.5 } else { 1.0 };
        if self.lame(l) {
            log.say(format!("Þú ert með {}.", ["lamað höfuð", "lamaðan handlegg", "lamaðan fót"][l as usize]));
        }
    }
    /// A blow or a bullet, somewhere on you. `luck` 0 to 1 says where.
    pub fn struck(&mut self, dmg: f32, luck: f32, log: &mut Log) {
        let l = if luck < 0.15 { Limb::Head } else if luck < 0.4 { Limb::Arm } else if luck < 0.65 { Limb::Leg } else { Limb::Body };
        self.wound(l, dmg, log);
        self.hurt(dmg);
    }

    /// Is this drug working?
    pub fn on(&self, i: Item) -> bool {
        self.drugs.contains_key(&i)
    }
    /// Hooked on it, and it is not working.
    pub fn craves(&self, i: Item) -> bool {
        self.hooked.contains(&i) && !self.on(i)
    }
    /// How long one works for you, seconds.
    pub fn lasts(&self, i: Item) -> f32 {
        match i.def().usage {
            Use::Drug(t, _) => t * if self.perk(Perk::Chemist) > 1 { 2.0 } else { 1.0 },
            _ => 0.0,
        }
    }
    pub fn swallow(&mut self, i: Item, luck: f32, log: &mut Log) {
        let Use::Drug(_, risk) = i.def().usage else { return };
        let (old, whole) = (self.max_hp(), self.lasts(i));
        self.drugs.insert(i, whole);
        self.hp += self.max_hp() - old;
        if luck < risk && self.hooked.insert(i) {
            log.say(format!("Þú ánetjast: {}.", i.def().name));
        }
    }
    /// Let time work on them.
    pub fn sober(&mut self, dt: f32) {
        self.drugs.retain(|_, t| {
            *t -= dt;
            *t > 0.0
        });
    }
    /// Times something that a drug changes: while it works, and while you miss it.
    pub fn high(&self, i: Item, on: f32, off: f32) -> f32 {
        if self.on(i) { on } else if self.craves(i) { off } else { 1.0 }
    }
    /// What works on you, what you miss and what is broken, in words.
    pub fn state(&self) -> String {
        let on = self.drugs.iter().map(|(i, t)| format!("{} {:.0} s", i.def().name, t.ceil()));
        let off = self.hooked.iter().filter(|i| self.craves(**i)).map(|i| format!("FRÁHVARF: {}", i.def().name));
        let lame = Limb::ALL.into_iter().filter(|l| self.lame(*l)).map(|l| format!("LAMAÐ: {}", l.name()));
        on.chain(off).chain(lame).collect::<Vec<_>>().join("   ").to_uppercase()
    }
}
/// What it does, for the inventory.
pub fn effect(i: Item) -> &'static str {
    match i {
        Item::Iodine => "HÁLF GEISLUN",
        Item::Morphine => "-25 % MEIÐSLI",
        Item::Berserk => "+25 % SKAÐI",
        Item::Steroids => "+50 LÍF  +25 KG",
        Item::Steam => "HÆGIR Á ÖLLU",
        Item::Cocaine => "+20 % HRAÐI  ÞOL KEMUR FYRR AFTUR",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drugs_work_then_wear_off() {
        let (mut pl, mut log) = (Player::new(&crate::world::make().0), Log::default());
        let gun = Item::Pistol.weapon().unwrap();
        let all = |pl: &Player| [pl.exposed(), pl.soft(), pl.damage(&gun), pl.max_hp(), pl.carry()];
        let plain = all(&pl);
        let drugs = [Item::Iodine, Item::Morphine, Item::Berserk, Item::Steroids, Item::Steam, Item::Cocaine];
        // Never unlucky, then always.
        drugs.iter().for_each(|i| pl.swallow(*i, 1.0, &mut log));
        assert_eq!(all(&pl), [0.5, 0.75, 30.0, 150.0, 105.0]);
        assert!(pl.hp == 150.0 && pl.hooked.is_empty());
        pl.sober(1000.0);
        assert_eq!(all(&pl), plain);
        drugs.iter().for_each(|i| pl.swallow(*i, 0.0, &mut log));
        assert!(!pl.craves(Item::Berserk) && pl.on(Item::Berserk));
        pl.sober(1000.0);
        assert_eq!(all(&pl), [1.0, 1.25, 18.0, 100.0, 55.0]);
        assert!(!pl.hooked.contains(&Item::Iodine));
    }
    #[test]
    fn limbs_give_way() {
        let (mut pl, mut log) = (Player::new(&crate::world::make().0), Log::default());
        for _ in 0..4 {
            assert!(!pl.lame(Limb::Leg));
            pl.struck(10.0, 0.5, &mut log);
        }
        assert!(pl.lame(Limb::Leg) && !pl.lame(Limb::Arm) && pl.hp == 60.0 && log.0.len() == 1);
    }
}
