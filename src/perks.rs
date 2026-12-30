//! Perks, and the experience that pays for them. There are no other numbers to raise.
use crate::body::Limb;
use crate::items::{Item, Use, Weapon};
use crate::npc::{Kind, Npc, Who};
use crate::player::{Log, Player};
use crate::quest::Mark;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Perk {
    // fighting
    Guns, Reload, Headshot, Melee, Berserk, Explosives, Ambush, Frenzy, Throw, Hunter, Anomaly, Lucky, Deadly, Cripple,
    // body
    Tough, Life, Stamina, Carry, Climb, Cat, Reaper, Light, Pack, Bones,
    // survival
    RadResist, Seal, Glow, Stomach, Medic, Animals, Beauty, Anatomy, Cannibal, Chemist,
    // cunning
    Scrapper, Ammo, Gunsmith, Armourer, Robots, Builder, Finder, Explorer, Quiet, Learner, Haggle, Watch,
}
use Perk::*;

pub struct Def {
    pub perk: Perk,
    pub name: &'static str,
    /// Perks that have to come first, and how far.
    pub needs: &'static [(Perk, u8)],
    /// What each level does.
    pub levels: &'static [&'static str],
}
const fn d(perk: Perk, name: &'static str, needs: &'static [(Perk, u8)], levels: &'static [&'static str]) -> Def {
    Def { perk, name, needs, levels }
}
/// The sections of the menu.
pub const BRANCHES: [(&str, &[Def]); 4] = [
    ("BARDAGI", &[
        d(Guns, "Skotfimi", &[], &["Byssur valda 20 % meiri skaða.", "Byssur valda 40 % meiri skaða.", "Byssur valda 60 % meiri skaða."]),
        d(Reload, "Snögg handtök", &[(Guns, 1)], &["Það tekur þriðjungi styttri tíma að hlaða byssu.", "Það tekur helmingi styttri tíma að hlaða byssu."]),
        d(Headshot, "Dauðafæri", &[(Guns, 2)], &["Höfuðskot valda þreföldum skaða í stað tvöfalds."]),
        d(Lucky, "Heppnishögg", &[], &["10 % högga og skota verða að heppnishöggum, sem valda tvöföldum skaða. Annars eru þau 5 %.", "15 % högga og skota verða að heppnishöggum."]),
        d(Deadly, "Banahögg", &[(Lucky, 1)], &["Heppnishögg valda þreföldum skaða í stað tvöfalds."]),
        d(Cripple, "Beinbrjótur", &[], &["Þú lamar höfuð, handleggi og fætur með helmingi minni skaða."]),
        d(Melee, "Barsmíð", &[], &["Þú slærð og stingur 25 % fastar.", "Þú slærð og stingur 50 % fastar.", "Þú slærð og stingur 75 % fastar."]),
        d(Berserk, "Berserksgangur", &[(Melee, 2), (Tough, 1)], &["Þegar minna en þriðjungur er eftir af lífinu slærðu tvöfalt fastar og meiðist helmingi minna."]),
        d(Frenzy, "Vígamóður", &[(Melee, 2)], &["Þú slærð 30 % hraðar."]),
        d(Hunter, "Veiðimennska", &[], &["50 % meiri skaði á refi, köngulær og járnsmiði."]),
        d(Explosives, "Sprengjur", &[], &["Þú getur búið til handsprengjur, og þær valda 40 % meiri skaða.", "Handsprengjur ná 40 % lengra.", "Þínar eigin sprengjur skaða þig ekki."]),
        d(Throw, "Kastarmur", &[(Explosives, 1)], &["Þú kastar handsprengjum 50 % fastar."]),
        d(Anomaly, "Keðjuverkun", &[(Explosives, 3), (Glow, 1)], &["Þegar lífið fer niður í 20 verður kjarnasprenging í þér. Hún drepur flest í kring, en ekki þig."]),
        d(Ambush, "Launvíg", &[(Quiet, 1)], &["Laumuárás með byssu margfaldar skaðann með 2,5 og með barefli eða blaði með 4.", "Laumuárás með byssu margfaldar skaðann með 3 og með barefli eða blaði með 5.", "Laumuárás með byssu margfaldar skaðann með 3,5 og með barefli eða blaði með 10."]),
    ]),
    ("LÍKAMI", &[
        d(Tough, "Harka", &[], &["Allt sem meiðir þig meiðir 10 % minna.", "Allt sem meiðir þig meiðir 20 % minna.", "Allt sem meiðir þig meiðir 30 % minna."]),
        d(Life, "Lífseigja", &[], &["Hámarkslíf hækkar um 20.", "Hámarkslíf hækkar um 40."]),
        d(Bones, "Stálbein", &[(Tough, 1)], &["Höfuð, handleggir og fætur þola tvöfalt meira áður en þau lamast."]),
        d(Stamina, "Úthald", &[], &["Þú getur hlaupið 50 % lengur.", "Þú getur hlaupið tvöfalt lengur."]),
        d(Reaper, "Dauðasprettur", &[(Stamina, 1)], &["Þú færð allt úthaldið aftur þegar þú fellir einhvern."]),
        d(Light, "Léttfeti", &[(Stamina, 1)], &["Þú ferð 10 % hraðar þegar þú ert ekki í brynju."]),
        d(Carry, "Burðarjálkur", &[], &["Þú berð 25 kg í viðbót.", "Þú berð 50 kg í viðbót."]),
        d(Pack, "Nurlari", &[(Carry, 1)], &["Hlutir sem eru 1 kg eða léttari vega helmingi minna."]),
        d(Climb, "Klifur", &[], &["Þú kemst upp á það sem er allt að 2,7 m hátt.", "Þú kemst upp á það sem er allt að 3,3 m hátt."]),
        d(Cat, "Kattarfætur", &[(Climb, 1)], &["Þú meiðir þig ekki þegar þú dettur."]),
    ]),
    ("LÍFSBJÖRG", &[
        d(RadResist, "Geislaþol", &[], &["Þú tekur í þig fjórðungi minni geislun.", "Þú tekur í þig helmingi minni geislun."]),
        d(Seal, "Selshamur", &[(RadResist, 1)], &["Sjór og vötn geisla þig ekki og hægja ekki á þér."]),
        d(Glow, "Glóð í æðum", &[(RadResist, 2)], &["Geislun græðir sárin. Því meiri, því hraðar."]),
        d(Beauty, "Fegurðarblundur", &[(RadResist, 1)], &["Öll geislun hverfur þegar þú sefur."]),
        d(Stomach, "Stálmagi", &[], &["Helmingi minni geislun úr mat.", "Engin geislun úr mat."]),
        d(Cannibal, "Mannát", &[(Stomach, 1)], &["Þú getur étið lík af fólki. Læðstu að því og ýttu á E. Þú færð 25 líf."]),
        d(Medic, "Skyndihjálp", &[], &["Sjúkrakassar lækna 50 % meira.", "Sjúkrakassar lækna tvöfalt meira."]),
        d(Anatomy, "Líffærafræði", &[(Medic, 1)], &["Þú sérð hve mikið líf er eftir í þeim sem þú miðar á."]),
        d(Chemist, "Lyfjagerð", &[(Medic, 1)], &["Þú getur búið til morfín, berserk, stera og gufu.", "Öll lyf virka tvöfalt lengur."]),
        d(Animals, "Dýravinur", &[(Quiet, 1)], &["Refir láta þig í friði ef þú lætur þá í friði.", "Köngulær og járnsmiðir líka."]),
    ]),
    ("KÆNSKA", &[
        d(Scrapper, "Skrotari", &[], &["Þú getur tekið drasl í sundur hvar sem er. Veldu það í hlutalistanum.", "Einu fleira af hverju efni úr öllu drasli."]),
        d(Ammo, "Skotfæragerð", &[(Scrapper, 1)], &["Tvöfalt fleiri skot úr sama efni."]),
        d(Gunsmith, "Byssusmiður", &[(Scrapper, 1)], &["Þú getur smíðað veiðiriffil, haglabyssu og hríðskotabyssu."]),
        d(Armourer, "Brynjusmiður", &[(Scrapper, 1), (Tough, 1)], &["Þú getur smíðað brynplötur og skotheld vesti.", "Hver brynplata ver 16 % í stað 12 %."]),
        d(Robots, "Vélamál", &[(Scrapper, 1)], &["Þú getur slökkt á vélmennum ef þú kemst alveg að þeim, og þú skaðar þau 25 % meira."]),
        d(Builder, "Vélmennasmíð", &[(Robots, 1)], &["Þú getur smíðað belti, ketil, kastara og sagir á vélmenni.", "Þú getur líka smíðað svifbúnað, brynvörn, linsu og leysi."]),
        d(Finder, "Fundvísi", &[], &["Einn hlutur í viðbót í hverri hirslu.", "Tveir hlutir í viðbót í hverri hirslu."]),
        d(Explorer, "Landkönnuður", &[(Finder, 1)], &["Kortið sýnir merka staði sem þú hefur ekki fundið."]),
        d(Haggle, "Prútt", &[], &["Þú borgar minna og færð meira fyrir það sem þú selur.", "Þú borgar enn minna og færð enn meira."]),
        d(Learner, "Námfýsi", &[], &["10 % meiri reynsla.", "20 % meiri reynsla.", "30 % meiri reynsla."]),
        d(Watch, "Á verði", &[], &["Áttavitinn sýnir óvini í kring."]),
        d(Quiet, "Létt skref", &[], &["Þegar þú læðist sjá óvinir þig á fjórðungi styttra færi.", "Þegar þú læðist sjá óvinir þig á helmingi styttra færi og sofandi vakna ekki við þig.", "Þú læðist jafn hratt og þú gengur."]),
    ]),
];
pub fn def(p: Perk) -> &'static Def {
    BRANCHES.iter().flat_map(|b| b.1).find(|d| d.perk == p).expect("perk")
}
pub fn roman(n: usize) -> &'static str {
    ["", "I", "II", "III"][n]
}

/// Experience for a place found, and for a quest done.
pub const PLACE: u32 = 40;
pub const QUEST: u32 = 200;
impl Kind {
    pub fn xp(self) -> u32 {
        match self {
            Kind::Fox | Kind::Spider | Kind::Beetle => 15,
            Kind::Draugur => 20,
            Kind::Ember | Kind::Raider | Kind::Survivor(Who::Lulli) => 25,
            Kind::Robot(_) => 50,
            Kind::Haugbui => 100,
            Kind::Survivor(_) | Kind::Horse | Kind::Sheep => 0,
        }
    }
}
/// Level, how far into it, and how long it is. Each takes a little more than the last.
pub fn level(mut xp: u32) -> (u32, u32, u32) {
    let (mut n, mut long) = (1, 100);
    while xp >= long {
        xp -= long;
        n += 1;
        long += 25;
    }
    (n, xp, long)
}

impl Player {
    /// How far you have taken a perk, 0 if not at all.
    pub fn perk(&self, p: Perk) -> u8 {
        self.perks.get(&p).copied().unwrap_or(0)
    }
    /// One perk level for every level after the first.
    pub fn points(&self) -> u32 {
        (level(self.xp).0 - 1).saturating_sub(self.perks.values().map(|n| *n as u32).sum())
    }
    /// Is there more of it to take, and has what it needs come first?
    pub fn open(&self, d: &Def) -> bool {
        (self.perk(d.perk) as usize) < d.levels.len() && d.needs.iter().all(|(p, n)| self.perk(*p) >= *n)
    }
    pub fn choose(&mut self, d: &Def) -> bool {
        let ok = self.points() > 0 && self.open(d);
        if ok {
            let old = self.max_hp();
            *self.perks.entry(d.perk).or_default() += 1;
            self.hp += self.max_hp() - old;
        }
        ok
    }
    /// What you get out of this much experience.
    pub fn worth(&self, xp: u32) -> u32 {
        xp * (10 + self.perk(Learner) as u32) / 10
    }
    pub fn learn(&mut self, xp: u32, log: &mut Log) {
        let old = level(self.xp).0;
        self.xp += self.worth(xp);
        let new = level(self.xp).0;
        if new > old {
            log.say(format!("STIG {new}. Þú getur valið þér hæfileika. [P]"));
        }
    }
    /// You have killed something, or switched it off.
    pub fn fell(&mut self, k: Kind, log: &mut Log) {
        if k.grazes() {
            return; // no feat
        }
        log.say(format!("{} liggur í valnum. +{} reynsla", k.name(), self.worth(k.xp())));
        if self.perk(Reaper) > 0 {
            (self.ap, self.spent) = (100.0, false);
        }
        self.learn(k.xp(), log);
        if k == Kind::Survivor(Who::Lulli) {
            self.marks.insert(Mark::LulliDead);
        }
    }

    // What perks do to numbers.
    fn frenzy(&self) -> bool {
        self.perk(Berserk) > 0 && self.hp < self.max_hp() / 3.0
    }
    pub fn damage(&self, w: &Weapon) -> f32 {
        w.damage * self.high(Item::Berserk, 1.25, 0.75) * if w.ammo.is_some() { 1.0 + 0.2 * self.perk(Guns) as f32 } else { (1.0 + 0.25 * self.perk(Melee) as f32) * if self.frenzy() { 2.0 } else { 1.0 } * if self.lame(Limb::Arm) { 0.5 } else { 1.0 } }
    }
    /// How often a hit does more than usual, and how many times as much.
    pub fn luck(&self) -> (f32, f32) {
        (0.05 + 0.05 * self.perk(Lucky) as f32, if self.perk(Deadly) > 0 { 3.0 } else { 2.0 })
    }
    /// Times the damage to limbs.
    pub fn breaks(&self) -> f32 {
        if self.perk(Cripple) > 0 { 2.0 } else { 1.0 }
    }
    /// Times the damage, when you sneak up on someone who has not noticed.
    pub fn ambush(&self, n: &Npc, w: &Weapon) -> f32 {
        let k = if w.ammo.is_some() { [2.0, 2.5, 3.0, 3.5] } else { [2.0, 4.0, 5.0, 10.0] };
        if self.sneak && n.alert == 0.0 { k[self.perk(Ambush) as usize] } else { 1.0 }
    }
    /// Times the damage, to this kind.
    pub fn against(&self, k: Kind) -> f32 {
        match k {
            Kind::Fox | Kind::Spider | Kind::Beetle if self.perk(Hunter) > 0 => 1.5,
            Kind::Robot(_) if self.perk(Robots) > 0 => 1.25,
            _ => 1.0,
        }
    }
    /// Seconds from one shot or blow to the next.
    pub fn pace(&self, w: &Weapon) -> f32 {
        if w.ammo.is_none() && self.perk(Frenzy) > 0 { w.delay / 1.3 } else { w.delay }
    }
    /// Metres a second that a grenade leaves the hand.
    pub fn throw(&self) -> f32 {
        if self.perk(Throw) > 0 { 21.0 } else { 14.0 }
    }
    /// What one of these weighs to you, and everything you carry.
    pub fn heft(&self, i: Item) -> f32 {
        let w = i.def().weight;
        if self.perk(Pack) > 0 && w <= 1.0 { w / 2.0 } else { w }
    }
    pub fn load(&self) -> f32 {
        self.bag.0.iter().map(|(i, n)| self.heft(*i) * *n as f32).sum()
    }
    /// Damage at the centre of a grenade, and how far it reaches.
    pub fn blast(&self) -> (f32, f32) {
        let k = |on: bool| if on { 1.4 } else { 1.0 };
        (crate::effects::BLAST_DAMAGE * k(self.perk(Explosives) > 0), crate::effects::BLAST * k(self.perk(Explosives) > 1))
    }
    /// Share of a blow that gets through skin and armour.
    pub fn soft(&self) -> f32 {
        (1.0 - self.armour()) * (1.0 - 0.1 * self.perk(Tough) as f32) * if self.frenzy() { 0.5 } else { 1.0 } * self.high(Item::Morphine, 0.75, 1.25)
    }
    /// Share of a blow that one plate stops.
    pub fn plate(&self) -> f32 {
        if self.perk(Armourer) > 1 { 0.16 } else { 0.12 }
    }
    pub fn carry(&self) -> f32 {
        80.0 + 25.0 * self.perk(Carry) as f32 + if self.on(Item::Steroids) { 25.0 } else if self.craves(Item::Steroids) { -25.0 } else { 0.0 } + self.clothes().map(|w| w.carry).sum::<f32>()
    }
    /// Seconds to reload.
    pub fn handling(&self) -> f32 {
        1.6 * [1.0, 0.67, 0.5][self.perk(Reload) as usize]
    }
    /// Share of radiation that gets into you.
    pub fn exposed(&self) -> f32 {
        (1.0 - 0.25 * self.perk(RadResist) as f32) * self.high(Item::Iodine, 0.5, 1.0) * (1.0 - self.clothes().map(|w| w.seal).sum::<f32>())
    }
    /// Share of the usual distance at which you are noticed, by someone who faces you or not.
    pub fn noticed(&self, faced: bool) -> f32 {
        // Half as far in the dark.
        let light = 0.5 + 0.5 * self.lit;
        if !self.sneak {
            return light;
        }
        light * 0.5 * (1.0 - 0.25 * self.perk(Quiet).min(2) as f32) * if faced { 1.0 } else { 0.25 } * self.clothes().map(|w| w.seen).product::<f32>()
    }
    /// Highest thing you can climb, metres.
    pub fn climbs(&self) -> f32 {
        2.1 + 0.6 * self.perk(Climb) as f32
    }
    /// Does this kind leave you alone until you hurt it?
    pub fn friends(&self, k: Kind) -> bool {
        match k {
            Kind::Fox => self.perk(Animals) > 0,
            Kind::Spider | Kind::Beetle => self.perk(Animals) > 1,
            _ => false,
        }
    }
    /// Health and rads from something you swallow or bandage yourself with.
    pub fn dose(&self, i: Item) -> (f32, f32) {
        match i.def().usage {
            Use::Aid(h, r) => (h * (1.0 + 0.5 * self.perk(Medic) as f32), r),
            Use::Food(h, r) => (h, r * (1.0 - 0.5 * self.perk(Stomach) as f32)),
            _ => (0.0, 0.0),
        }
    }
    /// How many one round at the workbench makes.
    pub fn makes(&self, (i, n): (Item, u32)) -> u32 {
        if matches!(i.def().usage, Use::Ammo) && self.perk(Ammo) > 0 { n * 2 } else { n }
    }
    /// Extra of each material out of every piece of junk.
    pub fn thrift(&self) -> u32 {
        (self.perk(Scrapper) > 1) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn someone() -> Player {
        Player::new(&crate::world::make().0)
    }
    #[test]
    fn every_perk_can_be_had() {
        let mut pl = someone();
        let all: Vec<&Def> = BRANCHES.iter().flat_map(|b| b.1).collect();
        let total: usize = all.iter().map(|d| d.levels.len()).sum();
        while level(pl.xp).0 as usize <= total {
            pl.xp += 100;
        }
        for d in &all {
            assert_eq!(all.iter().filter(|e| e.perk == d.perk).count(), 1, "{}", d.name);
            assert!(d.needs.iter().all(|(p, n)| *n as usize <= def(*p).levels.len()), "{}", d.name);
            assert_eq!(pl.open(d), d.needs.is_empty(), "{}", d.name);
        }
        // Again and again through the list, until nothing more opens.
        let mut n = 0;
        while let Some(d) = all.iter().find(|d| pl.open(d)) {
            assert!(pl.choose(d));
            n += 1;
        }
        assert_eq!(n, total);
    }
    #[test]
    fn a_level_buys_one() {
        assert_eq!((level(0), level(99), level(100), level(225)), ((1, 0, 100), (1, 99, 100), (2, 0, 125), (3, 0, 150)));
        let (mut pl, mut log) = (someone(), Log::default());
        assert!(!pl.choose(def(Guns)));
        pl.learn(100, &mut log);
        assert!(log.0.len() == 1 && !pl.choose(def(Reload)) && pl.choose(def(Guns)) && !pl.choose(def(Guns)));
    }
    #[test]
    fn sneaking_up_pays() {
        let (mut pl, gun, bar) = (someone(), Item::Pistol.weapon().unwrap(), Item::Crowbar.weapon().unwrap());
        let mut n = Npc::posed(Kind::Raider, glam::Vec3::ZERO, 0.0, crate::npc::Act::Idle, 0.0);
        assert_eq!(pl.ambush(&n, &gun), 1.0);
        pl.sneak = true;
        assert_eq!((pl.ambush(&n, &gun), pl.noticed(true), pl.noticed(false)), (2.0, 0.5, 0.125));
        pl.perks.insert(Ambush, 3);
        assert_eq!((pl.ambush(&n, &gun), pl.ambush(&n, &bar)), (3.5, 10.0));
        n.alert = 1.0;
        assert_eq!(pl.ambush(&n, &bar), 1.0);
    }
    #[test]
    fn nothing_changes_without_perks_and_everything_with() {
        let mut pl = someone();
        pl.sneak = true;
        let gun = Item::Pistol.weapon().unwrap();
        pl.bag.add(Item::ArmourPlate, 1);
        pl.worn = true;
        let all = |pl: &Player| {
            [pl.damage(&gun), pl.damage(&Item::Crowbar.weapon().unwrap()), pl.blast().0, pl.blast().1, pl.soft(), pl.carry(), pl.handling(), pl.exposed(), pl.noticed(true), pl.climbs(), pl.max_hp(), pl.dose(Item::MedKit).0, pl.dose(Item::Rations).1, pl.makes((Item::RifleAmmo, 5)) as f32, pl.pace(&Item::Crowbar.weapon().unwrap()), pl.throw(), pl.heft(Item::MedKit), pl.against(Kind::Fox), pl.against(Kind::Robot(crate::robots::Bot::GUARD)), pl.worth(20) as f32, pl.luck().0, pl.luck().1, pl.breaks(), pl.lasts(Item::Steam), pl.price(Item::MedKit).0 as f32, pl.price(Item::MedKit).1 as f32]
        };
        let plain = all(&pl);
        assert_eq!(plain, [24.0, 22.0, 150.0, 7.5, 0.88, 80.0, 1.6, 1.0, 0.5, 2.1, 100.0, 60.0, 6.0, 5.0, 0.55, 14.0, 1.0, 1.0, 1.0, 20.0, 0.05, 2.0, 1.0, 10.0, 60.0, 20.0]);
        pl.perks = BRANCHES.iter().flat_map(|b| b.1).map(|d| (d.perk, d.levels.len() as u8)).collect();
        for (i, (a, b)) in plain.iter().zip(all(&pl)).enumerate() {
            assert!(*a != b, "{i}: {a}");
        }
        pl.sneak = false;
        assert_eq!(pl.noticed(false), 1.0);
        // Angry when nearly dead.
        let calm = pl.soft();
        pl.hp = 20.0;
        assert_eq!(pl.soft(), calm * 0.5);
    }
}
