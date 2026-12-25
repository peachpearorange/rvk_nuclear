//! Small stories tied to particular places: the fifth record, the way into Harpa, the sleeper in Bjarnaborg what lies in Tjörnin, and Lúlli's customers.
use crate::Game;
use crate::blast::Blast;
use crate::buildings::*;
use crate::city::*;
use crate::details::Kit;
use crate::geo::*;
use crate::items::Item;
use crate::kit::At;
use crate::landmarks::Sites;
use crate::npc::{Act, Kind, Npc, Population, Who};
use crate::player::Mode;
use crate::prelude::*;
use crate::quest::{Mark, PARTS};
use crate::sound::Sound;

/// What lies in which building. Two of the same need two lines.
pub const FINDS: [(Item, &str); 2] = [(Item::Record, "Safnahúsið"), (Item::Ticket, "Þjóðleikhúsið")];
/// Everything that lies just inside the door of this building.
pub fn finds(b: &Building) -> impl Iterator<Item = Item> {
    PARTS.iter().chain(&FINDS).filter(|p| b.name.as_deref() == Some(p.1)).map(|p| p.0)
}

/// The bed that is only his while somebody else sleeps in it, and where he lies otherwise.
pub const BED: (u64, &str) = ((1 << 40) + 3600, "Bjarnaborg");
pub const CELL_FOUR: (u64, &str) = ((1 << 40) + 3610, "Hegningarhúsið");
/// You slept here: he is up, unless someone has met him.
pub fn wake(pop: &mut Population, npcs: &mut Vec<Npc>, bed: &Prop, you: Vec3, floor: f32) {
    let id = CELL_FOUR.0;
    if bed.id != BED.0 || pop.dead.contains(&id) || npcs.iter().any(|n| n.id == id) {
        return;
    }
    pop.live.insert(id);
    // On the other side of the bed.
    let p = bed.pos.xz() * 2.0 - you.xz();
    let p = bed.pos.xz() + (p - bed.pos.xz()).normalize_or(Vec2::X) * 1.1;
    let to = you.xz() - p;
    let mut he = Npc::posed(Kind::Survivor(Who::Halldor), up(p, floor), to.x.atan2(to.y), Act::Idle, 0.0);
    he.id = id;
    npcs.push(he);
}

/// The third one, in Tjörnin. It has no name until you have stood beside it.
pub const THIRD: &str = "NR 3";
pub fn third(city: &City) -> Vec2 {
    city.place("Tjörnin") + Vec2::new(105.0, -10.0)
}
/// How far off the console thinks you are.
pub fn drift(g: &Game) -> Vec2 {
    let to = third(&g.city) - g.pl.pos.xz();
    if g.pl.marks.contains(&Mark::Beside) { Vec2::ZERO } else { to * (1.0 - to.length() / 260.0).max(0.0) }
}

/// Marteinn's gramophone and loudspeaker beside what was Hljómskálinn, and the thing in the water.
pub fn build(city: &City, sites: &Sites, out: &mut Built) {
    let mut k = Kit { at: At { city, p: sites.speaker, yaw: 0.0, level: None }, r: Rng::new(1922), out, id: (1 << 40) + 3650, who: None };
    k.prop("desk", 0.0, 0.0, 0.0, PropKind::Scenery, Vec2::new(1.0, 0.48), 0.79);
    k.lift("turntable", 0.1, 0.79, 0.0, 0.0, PropKind::Scenery, Vec2::ZERO, 0.0, 1.0);
    k.deco("chair", 0.2, -1.1, 0.0);
    k.bar(Mat::Rust, [1.7, -0.3, 0.0], [1.7, 3.0, 0.0], 0.05, Vec3::splat(0.35));
    k.lift("horn", 1.7, 3.0, 0.0, 0.0, PropKind::Scenery, Vec2::ZERO, 0.0, 1.0);
    k.bar(Mat::Paint, [0.4, 0.82, 0.0], [1.7, 0.05, 0.1], 0.012, Vec3::splat(0.03));
    k.bar(Mat::Paint, [1.7, 0.05, 0.1], [1.75, 3.0, 0.05], 0.012, Vec3::splat(0.03));

    let p = third(city);
    let mut k = Kit { at: At { city, p, yaw: 0.0, level: None }, r: Rng::new(3), out, id: (1 << 40) + 3680, who: None };
    let y = city.water(p).unwrap_or(city.ground(p));
    crate::town::shell(&mut k, crate::kit::Xf { o: up(p, y - 0.9), q: Quat::from_rotation_y(2.0) * Quat::from_rotation_x(0.9) }, THIRD);
}
/// Lúlli keeps shop under the sign of an old pharmacy on Laugavegur.
pub fn lulli(city: &City, blast: &Blast) -> Vec3 {
    let road = city.place("Laugavegur");
    let signs = (0..city.buildings.len()).flat_map(|i| city.buildings[i].signs.iter().filter(|s| s.0 == "APÓTEK").map(move |s| (i, v(&[s.1, s.2]))));
    let (i, sign) = signs.min_by(|a, b| a.1.distance(road).total_cmp(&b.1.distance(road))).expect("pharmacy");
    let p = sign + Plan::new(city, blast, i).front(city).1 * 3.0;
    up(p, city.ground(p) + 0.1)
}
/// Two of those he delivers to: a settler on a roof, by number, and a Tollman out of sight of the others.
pub const HELGI: (Who, Vec2) = (Who::Settler(110), Vec2::new(544.0, -110.5));
pub const ROOF: &str = "Þakið hans Helga";
pub const WATCH: &str = "Bakvaktin";
pub fn geiri(city: &City) -> Vec2 {
    city.place("Hlemmur") + Vec2::new(20.0, -116.0)
}

/// Where Marteinn stands.
pub fn stand(city: &City, sites: &Sites) -> Vec3 {
    let p = sites.speaker + Vec2::new(-1.5, 0.4);
    up(p, city.ground(p))
}

/// What the loudspeaker plays, as loud as it is from here.
pub fn step(g: &mut Game) {
    if g.mode == Mode::Intro {
        return;
    }
    let far = g.pl.pos.xz().distance(g.sites.speaker);
    let loud = if g.mode.live() { 0.6 / (1.0 + far * 0.07) * (1.0 - far / 140.0).max(0.0) } else { 0.0 };
    for (m, s) in [(Mark::Played, Sound::Tower), (Mark::Dance, Sound::Radio)] {
        g.snd.set(s, if g.pl.marks.contains(&m) { loud } else { 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    /// Everything these stories need is where it should be, and you can walk to it from the street.
    #[test]
    fn everything_can_be_reached() {
        let (city, blast, cover) = crate::world::make();
        for name in ["Safnahúsið", "Þjóðleikhúsið", BED.1, CELL_FOUR.1] {
            let mut b = Built::default();
            Plan::new(&city, &blast, city.named(name)).near(&city, &blast, &cover, &mut b);
            let mut want: Vec<Vec3> = b.props.iter().filter(|p| matches!(p.kind, PropKind::Item(i) if FINDS.iter().any(|f| f.0 == i)) || matches!(p.kind, PropKind::Note(n) if !crate::notes::NOTES[n].place.is_empty()) || p.id == BED.0 || (CELL_FOUR.0..CELL_FOUR.0 + 9).contains(&p.id)).map(|p| p.pos).collect();
            want.extend(b.sleepers.iter().filter(|s| s.id == CELL_FOUR.0).map(|s| s.at));
            assert_eq!(want.len(), match name { "Safnahúsið" => 1, "Þjóðleikhúsið" | "Bjarnaborg" => 2, _ => 4 }, "{name}");
            let mut solids = Solids::default();
            b.shapes.into_iter().for_each(|s| solids.add(1, s));
            solids.harden(&city, 1, b.geo.iter());
            // Walk in from every door in steps of 25 cm.
            let key = |p: Vec3| (p * Vec3::new(4.0, 1.0, 4.0)).round().as_ivec3();
            let (mut seen, mut todo) = (HashSet::new(), VecDeque::new());
            for (p, o) in &b.doors {
                let p = *p + *o * 1.2;
                todo.push_back(up(p, solids.floor(&city, p, city.ground(p) + 1.5)));
            }
            let mid = city.buildings[city.named(name)].centre;
            let mut near = vec![f32::MAX; want.len()];
            while let Some(p) = todo.pop_front() {
                if !seen.insert(key(p)) || p.xz().distance(mid) > 45.0 {
                    continue;
                }
                want.iter().zip(&mut near).for_each(|(w, n)| *n = n.min(w.distance(p)));
                for d in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                    let q = crate::player::slide(&city, &solids, p, d * 0.25, 0.35, 1.75);
                    let y = solids.floor(&city, q.xz(), q.y + 0.5);
                    todo.push_back(q.with_y(y));
                }
            }
            println!("{name}: {near:.1?}");
            assert!(near.iter().all(|n| *n < 1.6), "{name} {near:?}");
        }
    }
    /// Lúlli and Geiri stand in the open with nobody near who shoots, and Helgi is up on his roof.
    #[test]
    fn customers_are_where_they_should_be() {
        let (city, blast, mut cover) = crate::world::make();
        let church = crate::landmarks::Church::new(&city);
        let sites = Sites::find(&city, &blast);
        let scenes = crate::world::lay_out(&city, &blast, &cover, &church, &sites).1;
        cover.kept = crate::details::kept(&scenes);
        let start = crate::player::Player::new(&city).pos.xz();
        let all = crate::npc::populate(&city, &blast, &cover, &church, &sites, &scenes, start).spawns;
        let at = |w| all.iter().find(|s| s.kind == Kind::Survivor(w)).expect("customer").at;
        for w in [Who::Lulli, Who::Geiri] {
            let p = at(w);
            assert!(city.building_at(p.xz()).is_none() && city.water(p.xz()).is_none(), "{w:?}");
            let foe = all.iter().filter(|s| s.kind == Kind::Raider).map(|s| s.at.distance(p)).fold(f32::MAX, f32::min);
            assert!(foe > 55.0, "{w:?} {foe}");
        }
        assert!(at(Who::Lulli).xz().distance(city.place("Laugavegur")) < 40.0);
        let p = at(HELGI.0);
        assert!(p.xz().distance(HELGI.1) < 3.0 && p.y > city.ground(p.xz()) + 5.0, "{p}");
    }
    #[test]
    fn it_lies_in_the_water() {
        let city = crate::world::make().0;
        let p = third(&city);
        assert!(city.water(p).is_some_and(|w| w - city.ground(p) > 1.2));
    }
}
