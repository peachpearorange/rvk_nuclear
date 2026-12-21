//! Scraps of paper people left behind.
use crate::city::Rng;
use crate::details::Faction;
use Faction::*;

pub struct Note {
    who: Option<Faction>,
    pub title: &'static str,
    pub body: &'static str,
}
const fn n(who: Option<Faction>, title: &'static str, body: &'static str) -> Note {
    Note { who, title, body }
}
pub const NOTES: &[Note] = &[
    n(None, "SCHOOL EXERCISE BOOK", "Day 3. Pabbi says the sirens were a test. He put the mattresses against the window anyway.\n\nDay 6. The snow is grey. We are not allowed to taste it. I tasted it.\n\nDay 11. My hair is coming out and Pabbi says it's just the cold."),
    n(None, "NOTE UNDER A STONE", "Jón,\n\nWaited nine days. Took the children and your mother's car as far as it will go. If the road at Mosfellsbær is shut we walk.\n\nThe key is where the key always is.\n\nR."),
    n(None, "HOSPITAL ROTA, REVERSE SIDE", "Ran out of iodine Tuesday. Ran out of morphine Wednesday. Ran out of doctors Friday.\n\nThe ones who feel better on the third day don't get better. Don't tell them. Give them the window beds."),
    n(None, "CIVIL DEFENCE BULLETIN 14", "REMAIN INDOORS. DO NOT DRINK FROM OPEN WATER.\n\nThe Coast Guard vessel TÝR will collect survivors from the Old Harbour at noon on the 4th.\n\n(handwritten) It did not. We stood there till dark. Four hundred of us, all being polite about it."),
    n(None, "SHOPPING LIST", "Candles\nBatteries x2\nMilk\nThe good liquorice\n\n(different pen, years later) I found this in my coat. I read it every night. Nobody has said 'the good liquorice' in eleven years."),
    n(None, "GRAVEDIGGER'S TALLY", "Dug 61. After 40 I stopped asking names, after 50 I stopped making crosses. The ground is warm in places it has no business being warm.\n\nSomebody will have to do mine. The spade is a good spade."),
    n(None, "SOLDIER'S NOTEBOOK", "They gave six of us a tent and a line on a map. Nobody passes south, nobody passes north. Nobody told us what the line was for.\n\nLet a woman with a pram through at 3 a.m. Then everyone. Then I went and sat down."),
    n(None, "RADIO LOG", "02:10 Static.\n02:40 Static.\n03:15 A man reading football results, in Danish.\n03:16 Static.\n\nThat is the last voice on any band. I have left it switched on for nineteen years."),
    n(None, "ON THE BACK OF A RECEIPT", "They come in when it's quiet, not when it's dark. Keep something ticking. A clock, a tap, anything.\n\nWe stopped winding ours to save the spring."),
    n(Some(Tollmen), "TOLLMEN'S LEDGER", "One man, no goods: turned back.\nTwo women, soup: soup kept, women let through.\nHill people, x4, armed: waved.\nMan who said he was the mayor: he was. Charged double.\n\nBoss says count everyone. Boss doesn't say what the count is for."),
    n(Some(Tollmen), "ORDERS, NAILED TO A POST", "1. Nobody shoots before asking.\n2. Everybody asks before eating.\n3. Nobody goes south of the pond, not for cans, not for a bet.\n4. If the robots at the concert hall start singing AGAIN leave them alone. Haukur."),
    n(Some(Tollmen), "UNFINISHED LETTER", "Sigrún,\n\nYou'd not know me now. I was in your third-form class. You gave me a B for a poem about a whale.\n\nI collect tolls. I'd like to stop. Is there room on the hill for"),
    n(Some(Ember), "THE EMBER'S CATECHISM", "What is under the city?\nA warmth.\nWho lit it?\nNo one lit it. It was waiting to be uncovered.\nWhy do we burn?\nWe do not burn. We thaw."),
    n(Some(Ember), "PALE WRITING ON BLACK CARD", "It was one note the first year. Now it is a chord.\n\nI have counted the clicks and written them down, and when you lay the pages side by side the pages are the same page."),
    n(Some(Ember), "TORN PAGE", "Brother Ari walked to the bottom on midwinter night. We heard him laughing until morning. When he came up he was very tall, and he did not know the word for 'door'."),
    n(Some(Hill), "GARDEN BOARD", "BED 1: rutabaga, slow\nBED 2: potatoes, two eyes only. If three eyes, burn\nBED 3: kale. Kale does not care about the apocalypse\n\nWhoever is moving the gnome: please stop. It isn't funny when I find it facing my window."),
    n(Some(Hill), "PINNED TO A DOOR", "RULES OF THE HILL\n\nEveryone eats. Everyone digs. No one goes to look at the hole.\n\nIf you hear the organ at night, that's Bjarki. If you hear it and Bjarki is beside you, wake Sigrún."),
    n(Some(Shore), "SKIPPER'S LOG", "Cod: 14. Haddock: 6. One thing with hands: put back.\n\nThe lights came round the point at 04:00, same as every night. They slow down when they pass us. I've started leaving one of ours on. It seems rude not to."),
    n(Some(Shore), "NET TAG", "PROPERTY OF THE GRANDI BOATS\n\nTake a fish if you're hungry. Leave a bolt if you've got one. If you cut this net I will know you by your knots."),
];

/// Usually something written by whoever holds these streets.
pub fn pick(who: Option<Faction>, r: &mut Rng) -> usize {
    let own: Vec<usize> = (0..NOTES.len()).filter(|&i| NOTES[i].who == who).collect();
    let any: Vec<usize> = (0..NOTES.len()).filter(|&i| NOTES[i].who.is_none()).collect();
    let theirs = who.is_some() && r.chance(0.6);
    *r.pick(if theirs { &own } else { &any })
}
