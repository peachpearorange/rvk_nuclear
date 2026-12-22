//! Robots are put together from four parts: those that roam the city, and those you build yourself.
use crate::items::Item::{self, *};
use crate::npc::{Stats, Who};
use crate::perks::Perk;
use crate::player::Player;
use crate::prelude::*;
use serde::{Deserialize, Serialize};

pub struct Part {
    pub name: &'static str,
    pub model: &'static str,
    /// What it is good for.
    pub info: &'static str,
    /// How much of the perk it takes to make one.
    pub rank: u8,
    pub needs: &'static [(Item, u32)],
}
const fn p(name: &'static str, model: &'static str, info: &'static str, rank: u8, needs: &'static [(Item, u32)]) -> Part {
    Part { name, model, info, rank, needs }
}
pub const SLOTS: [(&str, [Part; 3]); 4] = [
    ("UNDIRVAGN", [
        p("Fætur", "bot_feet", "Hægir.", 0, &[(Steel, 6), (Screws, 4), (Oil, 2)]),
        p("Belti", "bot_tracks", "Aðeins hraðari og þola meira.", 1, &[(Steel, 12), (Screws, 6), (Oil, 3)]),
        p("Svifbúnaður", "bot_hover", "Hraðastur.", 2, &[(Steel, 4), (Copper, 6), (Circuitry, 3)]),
    ]),
    ("BÚKUR", [
        p("Grind", "bot_light", "Létt og fljót, þolir lítið.", 0, &[(Steel, 5), (Screws, 4)]),
        p("Ketill", "bot_body", "Þolir sitt af hverju.", 1, &[(Steel, 10), (Screws, 6), (Copper, 2)]),
        p("Brynvörn", "bot_heavy", "Þung og hæg, þolir mest.", 2, &[(Steel, 20), (Screws, 8), (Adhesive, 2)]),
    ]),
    ("HÖFUÐ", [
        p("Hjálmur", "bot_dome", "Sér meðallangt.", 0, &[(Steel, 3), (Glass, 1), (Circuitry, 2)]),
        p("Linsa", "bot_lens", "Sér lengst.", 2, &[(Steel, 2), (Glass, 4), (Circuitry, 3)]),
        p("Kastari", "bot_lamp", "Sér skammt en lýsir upp myrkrið.", 1, &[(Steel, 3), (Glass, 3), (Copper, 3)]),
    ]),
    ("ARMAR", [
        p("Leysir", "bot_laser", "Hægur og langdrægur.", 2, &[(Glass, 3), (Copper, 4), (Circuitry, 4)]),
        p("Naglabyssa", "bot_nails", "Hröð en veik.", 0, &[(Steel, 6), (Screws, 8), (Oil, 1)]),
        p("Sagir", "bot_saws", "Rífa í sundur það sem er nálægt.", 1, &[(Steel, 8), (Screws, 4), (Copper, 2)]),
    ]),
];

/// Which part is in each slot.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Bot(pub [u8; 4]);
impl Bot {
    pub const GUARD: Bot = Bot([0, 1, 0, 0]);
    pub const ROAD: Bot = Bot([1, 2, 2, 1]);
    pub const MAIL: Bot = Bot([2, 0, 1, 1]);
    pub const FISH: Bot = Bot([0, 0, 0, 2]);
    /// All that anyone can make.
    pub const PLAIN: Bot = Bot([0, 0, 0, 1]);

    pub fn parts(self) -> [&'static Part; 4] {
        [0, 1, 2, 3].map(|i| &SLOTS[i].1[self.0[i] as usize])
    }
    pub fn name(self) -> &'static str {
        match self {
            Bot::GUARD => "Varðvélmenni",
            Bot::ROAD => "Vegavélmenni",
            Bot::MAIL => "Póstvélmenni",
            Bot::FISH => "Flökunarvélmenni",
            crate::cellars::WARD => "Vörðurinn",
            _ => "Vélmenni",
        }
    }
    /// The colour it was painted.
    pub fn tint(self) -> Vec3 {
        match self {
            Bot::ROAD => Vec3::new(1.7, 0.95, 0.3),
            Bot::MAIL => Vec3::new(1.7, 0.45, 0.4),
            Bot::FISH => Vec3::new(1.3, 1.5, 1.6),
            _ => Vec3::ONE,
        }
    }
    pub fn tracks(self) -> bool {
        self.0[0] == 1
    }
    pub fn hovers(self) -> bool {
        self.0[0] == 2
    }
    pub fn lamp(self) -> bool {
        self.0[2] == 2
    }
    pub fn laser(self) -> bool {
        self.0[3] == 0
    }
    pub fn saws(self) -> bool {
        self.0[3] == 2
    }
    pub fn stats(self) -> Stats {
        let [legs, body, head, arms] = self.0.map(usize::from);
        let (damage, delay, shoots) = [(11.0, 1.5, 26.0), (6.0, 0.7, 20.0), (15.0, 1.0, 0.0)][arms];
        Stats {
            hp: [60.0, 100.0, 60.0][legs] + [20.0, 110.0, 200.0][body],
            damage,
            speed: [2.0, 2.6, 3.0][legs] * [1.8, 1.0, 0.8][body],
            sight: [32.0, 45.0, 24.0][head],
            shoots,
            delay,
            radius: 0.5,
            height: if self.hovers() { 2.0 } else { 1.9 },
        }
    }
}

/// What it takes to build this, or to change what you have into it.
pub fn cost(plan: Bot, have: Option<Bot>) -> Vec<(Item, u32)> {
    let mut all: Vec<(Item, u32)> = vec![];
    for (i, n) in (0..4).filter(|&s| have.is_none_or(|h| h.0[s] != plan.0[s])).flat_map(|s| plan.parts()[s].needs) {
        match all.iter_mut().find(|a| a.0 == *i) {
            Some(a) => a.1 += n,
            None => all.push((*i, *n)),
        }
    }
    all
}
impl Player {
    /// Why the bench will not do it, if it will not.
    pub fn stops(&self) -> Option<&'static str> {
        let have = self.bot();
        if have.is_some_and(|h| h.1.distance(self.pos) > 12.0) {
            return Some("VÉLMENNIÐ ÞITT ER EKKI HÉR");
        }
        if have.is_some_and(|h| h.0 == self.plan) {
            return Some("SVONA ER ÞAÐ NÚNA");
        }
        self.plan.parts().iter().any(|p| p.rank > self.perk(Perk::Builder)).then_some("ÞÚ KANNT EKKI AÐ SMÍÐA ALLA HLUTANA")
    }
    /// Put it together, or change it. True if there was enough of everything.
    pub fn assemble(&mut self) -> bool {
        let need = cost(self.plan, self.bot().map(|b| b.0));
        if self.stops().is_some() || need.iter().any(|(i, n)| self.bag.count(*i) < *n) {
            return false;
        }
        need.iter().for_each(|(i, n)| _ = self.bag.take(*i, *n));
        match self.friends.iter_mut().find(|f| f.who.is_bot()) {
            Some(f) => f.who = Who::Bot(self.plan),
            None => {
                self.call(Who::Bot(self.plan), true);
                let p = self.behind();
                self.friends.iter_mut().filter(|f| f.who.is_bot()).for_each(|f| (f.at, f.home) = (p, p));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_part_counts() {
        let of = |b: Bot| {
            let s = b.stats();
            [s.hp, s.damage, s.speed, s.sight, s.shoots, s.delay]
        };
        // The guard is what it was before there were others.
        assert_eq!(of(Bot::GUARD), [170.0, 11.0, 2.0, 32.0, 26.0, 1.5]);
        for slot in 0..4 {
            for other in [0, 2] {
                let mut b = Bot([1; 4]);
                b.0[slot] = other;
                assert!(of(b) != of(Bot([1; 4])), "{slot} {other}");
            }
        }
    }
    #[test]
    fn built_and_rebuilt() {
        let mut pl = Player::new(&crate::world::make().0);
        assert!(!pl.assemble());
        for (i, n) in cost(Bot::PLAIN, None) {
            pl.bag.add(i, n);
        }
        assert!(pl.assemble() && pl.bot().is_some_and(|b| b.0 == Bot::PLAIN) && pl.bag.count(Steel) == 0);
        // The same again is nothing to do, better parts take knowing how, and only what is new costs anything.
        assert!(pl.stops().is_some());
        pl.plan = Bot([1, 0, 0, 1]);
        pl.bag.add(Steel, 12);
        pl.bag.add(Screws, 6);
        pl.bag.add(Oil, 3);
        assert!(!pl.assemble());
        pl.perks.insert(Perk::Builder, 1);
        assert!(pl.assemble() && pl.friends.len() == 1 && pl.bag.count(Steel) == 0);
        pl.pos.x += 50.0;
        pl.plan = Bot::PLAIN;
        assert!(pl.stops().is_some());
    }
}
