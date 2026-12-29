//! What people do with their day: about by day, by the fire in the evening, asleep at night, under a roof in foul
//! weather. Raiders too, but for those on watch. And what people say as you walk by.
use crate::body::Limb;
use crate::buildings::{PropKind, up};
use crate::city::City;
use crate::geo::Solids;
use crate::items::Item;
use crate::npc::*;
use crate::paths::Search;
use crate::player::{HEIGHT, Player};
use crate::prelude::*;
use crate::traces::covered;
use crate::weather::{Sky, Weather};
use crate::world::Chunks;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Want {
    #[default]
    Day,
    Fire,
    Sleep,
    Shelter,
}
/// What someone of this kind and number wants to do now.
pub fn want(kind: Kind, id: u64, hour: f32, foul: bool) -> Want {
    match kind {
        // On watch, on duty, or busy with something greater.
        Kind::Survivor(Who::Kari | Who::Geiri | Who::Isleifur | Who::Halldor | Who::Suit(_) | Who::Bot(_)) => return Want::Day,
        Kind::Raider if id % 3 == 0 => return Want::Day,
        Kind::Raider | Kind::Survivor(_) => {}
        _ => return Want::Day,
    }
    // Not all at once.
    let hour = (hour - (id % 97) as f32 / 97.0 * 1.5).rem_euclid(24.0);
    if !(6.0..22.0).contains(&hour) {
        Want::Sleep
    } else if foul {
        Want::Shelter
    } else if hour > 18.5 {
        Want::Fire
    } else {
        Want::Day
    }
}

/// All it takes to find a place and get there.
pub struct Surroundings<'a> {
    pub city: &'a City,
    pub solids: &'a Solids,
    pub chunks: &'a Chunks,
    pub hour: f32,
    /// Rain, or worse.
    pub foul: bool,
    pub others: &'a [(u64, Vec2)],
    /// Places that people have chosen.
    pub taken: Vec<(u64, Vec3)>,
    pub now: f32,
    pub dt: f32,
}
pub fn foul(sky: &Weather) -> bool {
    sky.air.rain > 0.5 || sky.sky == Sky::RadStorm
}

/// Metres anyone goes for a fire or a roof.
const REACH: f32 = 12.0;
/// A place for it near home, and which way to face there.
fn place(n: &Npc, want: Want, w: &Surroundings) -> Option<(Vec3, f32)> {
    let (city, solids) = (w.city, w.solids);
    let home = n.home();
    let wide = if want == Want::Sleep { 1.9 } else { 0.9 };
    let fits = |p: Vec2| {
        let y = solids.floor(city, p, home.y + 0.6);
        let at = up(p, y);
        ((y - home.y).abs() < 0.5 && city.water(p).is_none_or(|w| y > w) && solids.push_out(p, y, HEIGHT, 0.35, 0.2).distance(p) < 0.02).then_some(at)
    };
    let free = |p: Vec2| fits(p).filter(|at| (p.distance(home.xz()) < 0.1 || solids.sees(city, home + Vec3::Y * 0.9, *at + Vec3::Y * 0.9)) && w.taken.iter().all(|(id, t)| *id == n.id || t.distance(*at) > wide));
    let fire = w.chunks.fires().filter(|f| f.distance(home) < REACH && (f.y - home.y).abs() < 1.0).min_by(|a, b| a.distance(home).total_cmp(&b.distance(home)));
    let own = (n.id % 8) as f32;
    let ring = |c: Vec2, r: f32| (0..8).map(move |i| c + Vec2::from_angle((i as f32 + own) * std::f32::consts::FRAC_PI_4) * r);
    let near = || std::iter::once(home.xz()).chain((1..=8).flat_map(move |i| ring(home.xz(), i as f32 * REACH / 8.0)));
    match want {
        Want::Day => None,
        Want::Fire => {
            let f = fire?;
            [1.2, 1.7].into_iter().flat_map(|r| ring(f.xz(), r)).find_map(free).map(|p| (p, (f.x - p.x).atan2(f.z - p.z)))
        }
        Want::Shelter => near().filter_map(free).find(|p| covered(solids, *p)).map(|p| (p, n.yaw)),
        Want::Sleep => {
            // Room to lie down: people lie on their backs, feet the way they faced.
            let bed = |at: Vec3| {
                if fire.is_some_and(|f| f.distance(at) < 1.6) {
                    return None;
                }
                (0..4).map(|k| (k as f32 + own * 0.1) * std::f32::consts::FRAC_PI_2).find(|a| {
                    let d = Vec2::new(a.sin(), a.cos());
                    [-0.9, -0.45, 0.45, 0.9].into_iter().all(|r| fits(at.xz() + d * r).is_some_and(|q| (q.y - at.y).abs() < 0.12))
                }).map(|a| (at, a))
            };
            let all: Vec<(Vec3, f32)> = near().filter_map(free).filter_map(bed).collect();
            all.iter().find(|b| covered(solids, b.0)).or(all.first()).copied()
        }
    }
}

/// Go about it for a moment. False if there is nothing in particular to do.
pub fn live(n: &mut Npc, w: &Surroundings, route: &mut Option<Search>) -> bool {
    n.up = (n.up - w.dt).max(0.0);
    let want = if n.up > 0.0 { Want::Day } else { want(n.kind, n.id, w.hour, w.foul) };
    if want != n.want || n.fresh {
        (n.want, n.spot, n.trip) = (want, place(n, want, w), 0.0);
        n.route.clear();
        if n.fresh && let Some((p, yaw)) = n.spot {
            // Nobody saw them get there.
            (n.pos, n.yaw, n.trip) = (p, yaw, 0.0);
        }
        n.fresh = false;
        if want != Want::Sleep && n.nap {
            n.nap = false;
            n.act(Act::Idle);
            return true;
        }
    }
    if n.nap {
        return true;
    }
    let Some((p, yaw)) = n.spot else { return false };
    if p.xz().distance(n.pos.xz()) > 0.3 {
        n.trip += w.dt;
        if n.trip < 30.0 {
            n.seek(p, 1.3, false, w.others, w.city, w.solids, route, w.now, w.dt);
            return true;
        }
        // This will have to do.
        n.spot = Some((n.pos, yaw));
    }
    n.face(yaw, w.dt);
    match want {
        Want::Fire => n.act(Act::Sit),
        Want::Sleep => {
            n.nap = true;
            n.act(Act::Sleep);
        }
        _ => n.act(Act::Idle),
    }
    true
}

impl Chunks {
    /// Fires near enough to be there at all.
    pub fn fires(&self) -> impl Iterator<Item = Vec3> {
        self.within(|p| p.model == "fire_pit" && p.kind == PropKind::Scenery).map(|p| p.pos)
    }
}

/// Seconds before anyone says anything again, and before the same person does.
pub const HUSH: f32 = 25.0;
pub const SAID: f32 = 240.0;
/// Something to say to you as you walk by. `dice` from 0 to 1.
pub fn remark(who: Who, pl: &Player, sky: &Weather, lamp: bool, dice: f32) -> &'static str {
    use crate::quest::Mark;
    let night = !(6.0..19.0).contains(&sky.hour);
    let has = |w: fn(&Who) -> bool| pl.friends.iter().any(|f| f.follows && w(&f.who));
    let marked = |m| pl.marks.contains(&m);
    let gun = pl.weapon.weapon().is_some_and(|w| w.ammo.is_some());
    let pick = |l: &[&'static str], k: f32| l[(k * l.len() as f32) as usize % l.len()];

    // These two have particular reasons not to call out to strangers.
    match who {
        Who::Halldor => return pick(&[
            "Það var gott að fá að standa aðeins.",
            "Ég var alveg búinn að gleyma hvað gólfið brakar.",
            "Þú mátt alveg sofa lengur mín vegna.",
        ], dice),
        Who::Geiri => return if marked(Mark::Teacher) {
            "Átta. Hún mundi meira að segja eftir einkunninni."
        } else if has(|w| *w == Who::Hekla) {
            "Hekla? Ekki veifa. Ég sé þig alveg."
        } else {
            pick(&["Ekki líta í áttina að Hlemmi.", "Ég sá þig ekki. Haltu áfram.", "Lágt, ef þú ætlar að segja eitthvað."], dice)
        },
        _ => {}
    }

    if sky.sky == Sky::RadStorm {
        return pick(&[
            "Komdu þér undir þak! Heyrirðu ekki í mælinum?",
            "Inn með þig! Það er að skella á.",
            "Ekki bíða eftir að þetta gangi yfir. Farðu inn!",
        ], dice);
    }

    let seen = [
        (pl.hp < pl.max_hp() * 0.4, "Bíddu við. Þér blæðir í gegnum fötin."),
        (!pl.away && gun, "Viltu beina hlaupinu eitthvað annað?"),
        (!pl.away && !gun, "Það er óþarfi að hafa þetta á lofti hérna."),
        (pl.lame(Limb::Leg), "Þú stígur varla í fótinn. Má ekki líta á hann?"),
        (pl.rads > 300.0, "Það fer allt að tifa þegar þú kemur nálægt."),
        (pl.wear.contains(&Item::GasMask), "Ég heyri illa í þér í gegnum grímuna."),
        (has(|w| w.is_bot()), "Ég vona að vélin þín viti að við erum vinir."),
        (has(|w| *w == Who::Hekla), "Er þetta hún Hekla? Ég hélt hún væri enn hjá Tollurunum."),
        (lamp && !night, "Það er dagur. Þú getur sparað ljósið."),
        (lamp && night, "Æ, ekki beint í augun á mér."),
        (pl.sneak, "Það brakar í öllu hérna. Ég heyrði í þér."),
    ];
    let seen: Vec<&str> = seen.into_iter().filter(|s| s.0).map(|s| s.1).collect();
    if !seen.is_empty() && dice < 0.45 {
        return pick(&seen, dice / 0.45);
    }

    // Let the same people sound like themselves outside a conversation.
    let own: &[&str] = match who {
        Who::Sigrun if marked(Mark::Laundry) => &[
            "Ég fann aftur lykt af sápu í morgun.",
            "Ég á hreint lak handa þér ef þig vantar.",
        ],
        Who::Sigrun if marked(Mark::NoSigrun) => &[
            "Ég þarf að minna Bjarka á fimmtudaginn.",
            "Það má alveg vekja mig ef það er eitthvað.",
        ],
        Who::Sigrun => &[
            "Heyrðu, má ég... Æ, ég ætlaði ekki að trufla þig.",
            "Það er alltaf pláss fyrir einn í viðbót.",
            "Láttu mig vita ef þig vantar að vera í friði.",
        ],
        Who::Bjarki if pl.hp < pl.max_hp() * 0.75 => &[
            "Komdu aðeins hingað. Ég vil sjá þetta sár.",
            "Þetta hefði nú mátt sýna mér fyrr.",
        ],
        Who::Bjarki => &[
            "Mundu að bursta. Já, mér er alvara.",
            "Ég á ennþá nokkra græna plástra.",
            "Ef Sigrún spyr þá er ég í mat.",
        ],
        Who::Una => &[
            "Nú sé ég bara annað skipið.",
            "Stundum er bjartara undir sjónum en yfir honum.",
            "Sestu ef þú vilt. Ég þarf ekkert að tala.",
        ],
        Who::Stella => &[
            "Stígðu ekki í lykkjuna á kaðlinum.",
            "Það er komið líf í sjóinn aftur.",
            "Ég læt eitt ljós loga fram á morgun.",
        ],
        Who::Gunnar => &[
            "Þetta er ágætis mold. Ég hef séð hana verri.",
            "Nú er refurinn aftur farinn að raða rófunum.",
            "Það er óþarfi að standa í beðinu.",
        ],
        Who::Kari => &[
            "Þú manst reglurnar. Eða það segjum við.",
            "Það á víst að fara að endurskoða hliðið.",
            "Hafðu augun hjá þér ef þú ferð að Hlemmi.",
        ],
        Who::Ragna => &[
            "Ég er að hugsa um að boða til fundar.",
            "Mig vantar eina sæmilega löm ef þú rekst á slíka.",
            "Það er enginn búinn að sækja um starfið enn.",
        ],
        Who::Otto if marked(Mark::Third) => &[
            "Nú heyri ég alla þrjá tónana.",
            "Það er þessi þögn á eftir sem ég skil ekki.",
        ],
        Who::Otto => &[
            "Uss. Nú kemur það aftur.",
            "Hún er volg ennþá.",
            "Ég er ekkert að gera við hana. Bara að hlusta.",
        ],
        Who::Disa => &[
            "Þú mátt alveg sitja hérna án þess að kaupa neitt.",
            "Ef einhver spyr þá er þetta kaffihús.",
            "Ég myndi nú ekki segja nei við einum kaffibolla.",
        ],
        Who::Isleifur => &[
            "Hvað er klukkan hjá þér? Svona upp á sekúndu.",
            "Ég ætla að prófa einu sinni enn að reikna þetta.",
            "Klukkan sjö. Ekki mínútu seinna.",
        ],
        Who::Marteinn if marked(Mark::Played) => &[
            "Hlustaðu. Nú fer hann að tala um veðrið.",
            "Það er dálítið suð í lokin. Það á að vera þarna.",
        ],
        Who::Marteinn if marked(Mark::Dance) => &[
            "Og til hliðar. Og saman.",
            "Þú ert að ganga í takt. Tókstu eftir því?",
        ],
        Who::Marteinn => &[
            "Ég held að nálin eigi eftir að endast okkur.",
            "Einn, tveir, þrír. Einn, tveir, þrír.",
        ],
        Who::Hekla => &[
            "Ef þú ætlar langt máttu láta mig vita.",
            "Kári sér um hliðið. Ég stend bara hérna.",
        ],
        Who::Thordis => &[
            "Við gerum við flest. Það má alltaf semja um greiðslurnar.",
            "Ég tek við kvörtunum hérna.",
        ],
        Who::Lulli => &[
            "Bíddu aðeins. Ég er að telja.",
            "Það er opið. Það er alltaf opið.",
            "Ef þetta er út af reikningi getum við talað saman.",
        ],
        w if w == crate::stories::HELGI.0 => &[
            "Ekki líta niður. Það er betra að horfa beint fram.",
            "Ég sé alveg niður á götu héðan.",
        ],
        _ => &[],
    };
    if !own.is_empty() && (seen.is_empty() && dice < 0.7 || !seen.is_empty() && dice < 0.85) {
        return pick(own, (dice * 7.3).fract());
    }

    let small: &[&str] = match sky.sky {
        Sky::Rain => &[
            "Það lekur alltaf á nýjum stað.",
            "Komdu inn úr rigningunni ef þú vilt.",
            "Maður hefði átt að hengja út í gær.",
        ],
        Sky::Snow => &[
            "Það er hægt að elta þig alla leið heim í þessu færi.",
            "Það heyrist svo lítið í þeim þegar það snjóar.",
            "Nú sést loksins hvað fer hér um á nóttunni.",
        ],
        Sky::Fog => &[
            "Í svona þoku treysti ég frekar eyrunum.",
            "Það er stutt í næstu vörðu. Þótt hún sjáist ekki.",
        ],
        _ if night && sky.sky == Sky::Clear => &[
            "Sástu norðurljósin áðan?",
            "Komdu nær eldinum. Það er farið að kólna.",
            "Það er skrýtið hvað maður sér langt á svona kvöldum.",
        ],
        _ if night => &[
            "Þú mátt alveg bíða hérna eftir að birti.",
            "Ég hélt allir væru komnir heim.",
            "Það er einhver á ferli hérna. Fyrir utan þig, meina ég.",
        ],
        _ => &[
            "Heyrðirðu líka skothríðina í nótt?",
            "Krummarnir eru búnir að finna eitthvað.",
            "Góðan daginn. Það er nú hægt að segja það í dag.",
            "Ég sá ref á leiðinni hingað. Sá mig líka.",
        ],
    };
    pick(small, (dice * 7.3).fract())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_day_has_its_order() {
        let settler = Kind::Survivor(Who::Settler(1));
        for id in 0..200 {
            assert_eq!([3.0, 12.0, 20.2].map(|h| want(settler, id, h, false)), [Want::Sleep, Want::Day, Want::Fire]);
            assert_eq!([3.0, 12.0, 20.2].map(|h| want(settler, id, h, true)), [Want::Sleep, Want::Shelter, Want::Shelter]);
        }
        // Someone is always on watch.
        assert!((0..9).any(|id| want(Kind::Raider, id, 3.0, false) == Want::Day) && (0..9).any(|id| want(Kind::Raider, id, 3.0, false) == Want::Sleep));
        assert_eq!(want(Kind::Survivor(Who::Kari), 5, 3.0, false), Want::Day);
        assert_eq!(want(Kind::Draugur, 5, 3.0, false), Want::Day);
    }
}
