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
pub fn remark(pl: &Player, sky: &Weather, lamp: bool, dice: f32) -> &'static str {
    let night = !(6.0..19.0).contains(&sky.hour);
    let has = |w: fn(&Who) -> bool| pl.friends.iter().any(|f| f.follows && w(&f.who));
    let gun = pl.weapon.weapon().is_some_and(|w| w.ammo.is_some());
    // What there is to see, before the small talk.
    let seen = [
        (sky.sky == Sky::RadStorm, "Inn með þig! Stormurinn er skollinn á."),
        (pl.hp < pl.max_hp() * 0.4, "Þér blæðir. Láttu líta á þetta."),
        (!pl.away && gun, "Settu byssuna niður. Hér skýtur enginn neinn."),
        (!pl.away && !gun, "Hvað ætlarðu að gera við þetta?"),
        (pl.lame(Limb::Leg), "Þú haltrar. Er fóturinn brotinn?"),
        (pl.rads > 300.0, "Þú lyktar eins og gígurinn. Ekki koma nær."),
        (pl.wear.contains(&Item::GasMask), "Taktu grímuna af þér svo ég sjái framan í þig."),
        (has(|w| w.is_bot()), "Er þetta vélmenni með þér? Haltu því frá mér."),
        (has(|w| *w == Who::Hekla), "Er þetta ekki ein af Tollurunum?"),
        (lamp && !night, "Þú gleymdir að slökkva ljósið."),
        (lamp && night, "Ekki lýsa beint í augun á mér."),
        (pl.sneak, "Ég sé þig alveg."),
    ];
    let seen: Vec<&str> = seen.into_iter().filter(|s| s.0).map(|s| s.1).collect();
    let small: &[&str] = match sky.sky {
        _ if night && sky.sky == Sky::Clear => &["Norðurljósin eru falleg í kvöld.", "Komdu að eldinum. Það er kalt í kvöld."],
        _ if night => &["Það er ekki óhætt að vera á ferli í myrkrinu.", "Komdu að eldinum. Það er kalt í kvöld."],
        Sky::Rain => &["Enn rignir. Ekkert þak í þessari borg er þétt.", "Farðu inn úr rigningunni."],
        Sky::Snow => &["Sporin þín sjást í snjónum. Mundu það.", "Það snjóar. Þá heyrist minna í öllu."],
        Sky::Fog => &["Í svona þoku heyrir maður í þeim áður en maður sér þá.", "Farðu varlega í þokunni."],
        _ => &["Ég heyrði skot í nótt.", "Fylgstu með hröfnunum. Þeir finna alltaf þá dauðu.", "Það er gott veður í dag. Það endist ekki.", "Refirnir eru farnir að koma nær á nóttunni."],
    };
    let pick = |l: &[&'static str], k: f32| l[(k * l.len() as f32) as usize % l.len()];
    // Mostly about you, if there is anything about you.
    if !seen.is_empty() && dice < 0.7 { pick(&seen, dice / 0.7) } else { pick(small, dice.fract() * 7.3 % 1.0) }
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
