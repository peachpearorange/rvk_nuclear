//! What drugs, broken limbs, wounds, hunger, thirst, tiredness and killing do to you.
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

/// Hours you can go without food, drink and sleep before you feel it, and with an open wound before it goes bad.
const FOOD: f32 = 36.0;
const DRINK: f32 = 24.0;
const SLEEP: f32 = 30.0;
const CLEAN: f32 = 12.0;
/// Hours of sleep that make a full night, in a bed and on a mattress.
const BED: f32 = 8.0;
pub const MATTRESS: f32 = 12.0;
/// Kills for each step of adrenaline, how many steps there are, and what each adds to the damage you do.
const KILLS: u32 = 5;
const STEPS: u32 = 10;
const STEP: f32 = 0.05;
/// Share of blows that leave an open wound.
const CUTS: f32 = 0.15;

const THIRST: &str = "Þorstinn sækir á. Þú ert lengur að ná andanum.";

/// Hours since you last ate, drank and slept, and since you got an open wound.
#[derive(Default, Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Needs {
    pub food: f32,
    pub drink: f32,
    pub sleep: f32,
    pub wound: Option<f32>,
    pub infected: bool,
}
impl Needs {
    pub fn hungry(&self) -> bool {
        self.food >= FOOD
    }
    pub fn thirsty(&self) -> bool {
        self.drink >= DRINK
    }
    pub fn tired(&self) -> bool {
        self.sleep >= SLEEP
    }
    /// Let hours pass.
    pub fn pass(&mut self, h: f32, log: &mut Log) {
        let was = *self;
        self.food += h;
        self.drink += h;
        self.sleep += h;
        if let Some(w) = &mut self.wound {
            *w += h;
            if *w >= CLEAN {
                (self.wound, self.infected) = (None, true);
            }
        }
        for (now, before, text) in [
            (self.hungry(), was.hungry(), "Hungrið sverfur að. Þú þolir minna."),
            (self.thirsty(), was.thirsty(), THIRST),
            (self.tired(), was.tired(), "Þreytan sækir á. Höndin skelfur."),
            (self.infected, was.infected, "Sárið er sýkt. Þú þarft sýklalyf."),
        ] {
            if now && !before {
                log.say(text);
            }
        }
    }
    /// Sleep this long, before the hours pass. Naps add up. True once you have slept enough.
    pub fn rest(&mut self, h: f32, bed: bool) -> bool {
        let left = (self.sleep.min(SLEEP) - h * SLEEP / if bed { BED } else { MATTRESS }).max(0.0);
        self.sleep = left - h;
        left == 0.0
    }
    /// What clears the radiation out of you takes the water with it.
    pub fn dry(&mut self, log: &mut Log) {
        let h = (DRINK - self.drink).max(0.0);
        self.drink += h;
        if h > 0.0 {
            log.say(THIRST);
        }
    }
    /// Close a wound. Does nothing for one that has gone bad.
    pub fn bind(&mut self) -> bool {
        self.wound.take().is_some()
    }
    /// Share of your health that hunger and infection leave you.
    pub fn vigour(&self) -> f32 {
        (if self.hungry() { 0.75 } else { 1.0 }) * if self.infected { 0.7 } else { 1.0 }
    }
}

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
        // Other digits of the same dice.
        if (luck * 97.0).fract() < CUTS && self.needs.wound.is_none() && !self.needs.infected {
            self.needs.wound = Some(0.0);
            log.say("Þú ert með opið sár. Það þarf að binda um það.");
        }
    }

    /// Steps of adrenaline.
    fn steps(&self) -> u32 {
        self.rush / KILLS
    }
    /// Times the damage you do.
    pub fn surge(&self) -> f32 {
        1.0 + STEP * self.steps() as f32
    }
    /// One more kill.
    pub fn stir(&mut self) {
        self.rush = (self.rush + 1).min(KILLS * STEPS);
    }
    /// Sleep takes a step for every hour, and two at least.
    pub fn calm(&mut self, h: u32) {
        self.rush = self.rush.saturating_sub(KILLS * h.max(2));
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
        let n = &self.needs;
        let needs = [(n.hungry(), "HUNGUR"), (n.thirsty(), "ÞORSTI"), (n.tired(), "ÞREYTA"), (n.wound.is_some(), "OPIÐ SÁR"), (n.infected, "SÝKING")];
        let rush = (self.steps() > 0).then(|| format!("ADRENALÍN +{:.0} %", (self.surge() - 1.0) * 100.0));
        rush.into_iter().chain(on).chain(off).chain(lame).chain(needs.into_iter().filter(|s| s.0).map(|s| s.1.to_string())).collect::<Vec<_>>().join("   ").to_uppercase()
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
    fn needs_come_and_go() {
        let (mut pl, mut log) = (Player::new(&crate::world::make().0), Log::default());
        pl.needs.pass(23.0, &mut log);
        assert!(log.0.is_empty() && pl.state().is_empty());
        pl.needs.pass(14.0, &mut log);
        assert!(log.0.len() == 3 && pl.max_hp() == 75.0);
        assert_eq!(pl.state(), "HUNGUR   ÞORSTI   ÞREYTA");
        for left in [22.5, 0.0] {
            let h = if left > 0.0 { 2.0 } else { 6.0 };
            assert_eq!(pl.needs.rest(h, true), left == 0.0);
            pl.needs.pass(h, &mut log);
            assert!(pl.needs.sleep == left && !pl.needs.tired());
        }
        // Twelve naps on a mattress are as good as a night in a bed.
        pl.needs.sleep = 30.0;
        let done: Vec<bool> = (0..12).map(|_| {
            let done = pl.needs.rest(1.0, false);
            pl.needs.pass(1.0, &mut log);
            done
        }).collect();
        assert!(done[11] && !done[10], "{done:?}");
        pl.needs = Needs::default();
        pl.needs.dry(&mut log);
        assert!(pl.needs.thirsty());
        pl.needs = Needs::default();
        // A wound that is seen to is harmless, one that isn't goes bad.
        (0..200).for_each(|i| pl.struck(0.0, i as f32 / 200.0, &mut log));
        assert_eq!(pl.state(), "OPIÐ SÁR");
        assert!(pl.needs.bind() && !pl.needs.bind());
        pl.needs.wound = Some(0.0);
        pl.needs.pass(12.0, &mut log);
        assert!(pl.needs.infected && !pl.needs.bind() && pl.max_hp() == 70.0);
        // Nor does all of it together kill.
        pl.needs.pass(1000.0, &mut log);
        assert!(pl.max_hp() > 50.0);
    }
    #[test]
    fn killing_stirs_and_sleep_calms() {
        let mut pl = Player::new(&crate::world::make().0);
        (0..4).for_each(|_| pl.stir());
        assert!(pl.surge() == 1.0 && pl.state().is_empty());
        pl.stir();
        assert_eq!(pl.state(), "ADRENALÍN +5 %");
        (0..100).for_each(|_| pl.stir());
        assert_eq!(pl.surge(), 1.5);
        pl.calm(1);
        assert_eq!(pl.surge(), 1.4);
        pl.calm(8);
        assert_eq!(pl.surge(), 1.0);
    }
    #[test]
    fn a_med_kit_takes_its_time() {
        let (mut pl, mut log) = (Player::new(&crate::world::make().0), Log::default());
        (pl.hp, pl.mend) = (20.0, 60.0);
        pl.live(1.0, &mut log);
        assert_eq!((pl.hp, pl.mend), (20.0 + crate::player::MEND, 60.0 - crate::player::MEND));
        pl.live(60.0, &mut log);
        assert_eq!((pl.hp, pl.mend), (80.0, 0.0));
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
