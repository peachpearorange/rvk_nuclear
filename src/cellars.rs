//! Cellars under three houses, where people who built robots for fun had their workshops.
use crate::Game;
use crate::blast::Blast;
use crate::buildings::*;
use crate::city::*;
use crate::creatures;
use crate::details::Kit;
use crate::geo::*;
use crate::gfx::Scene;
use crate::items::Item;
use crate::kit::At;
use crate::npc::{Act, Kind};
use crate::prelude::*;
use crate::robots::Bot;

/// Whose they were, and which house.
pub const HOUSES: [(&str, usize); 3] = [("Vélakjallari Hreins", 3232), ("Vélakjallari Addýjar", 4844), ("Vélakjallari Sturlu", 826)];
/// What their pages and notes are filed under, so that they turn up nowhere else.
pub const FILE: &str = "kjallari";
/// Sturla's guard, still on.
pub const WARD: Bot = Bot([0, 2, 0, 1]);
/// Size of the room in cells, along the stairs and across. The stairs take up the second and third along one side.
const SIZE: (i32, i32) = (6, 3);

/// A robot that will not move again.
struct Dud {
    bot: Bot,
    /// Without legs.
    half: bool,
    at: Vec3,
    yaw: f32,
    act: Act,
    clock: f32,
}
pub struct Cellar {
    pub house: usize,
    pub room: [Vec2; 4],
    /// Height of its floor.
    pub y: f32,
    /// In the front garden, and the way it looks.
    pub front: (Vec2, Vec2),
    duds: Vec<Dud>,
}
impl Cellar {
    /// Local x runs along the stairs from their foot, z across.
    fn at<'a>(&self, city: &'a City) -> At<'a> {
        let u = (self.room[1] - self.room[0]).normalize();
        At { city, p: self.room.iter().sum::<Vec2>() / 4.0, yaw: (-u.y).atan2(u.x), level: Some(self.y) }
    }
    pub fn mid(&self) -> Vec3 {
        up(self.room.iter().sum::<Vec2>() / 4.0, self.y)
    }
}

/// Make room under the houses, once nothing will move them any more.
pub fn dig(city: &mut City, blast: &Blast) {
    city.cellars = HOUSES
        .iter()
        .enumerate()
        .map(|(k, &(_, house))| {
            let plan = Plan::new(city, blast, house);
            let (i, j) = plan.stairs().expect("stairs to put more stairs under");
            let c = |a: i32, b: i32, n: usize| plan.corners(i - 1 + a, j + b)[n];
            let room = [c(0, 0, 0), c(SIZE.0 - 1, 0, 1), c(SIZE.0 - 1, SIZE.1 - 1, 2), c(0, SIZE.1 - 1, 3)];
            let mut c = Cellar { house, room, y: plan.y0 - STOREY, front: plan.front(city), duds: vec![] };
            let (at, (p, out)) = (c.at(city), c.front);
            let beside = p + out * 1.1 + out.perp() * 1.5;
            c.duds = vec![
                // One to greet you at the door, one unfinished, one that never worked.
                Dud { bot: [Bot::GUARD, Bot([0, 0, 1, 0]), Bot([1, 1, 2, 1])][k], half: false, at: up(beside, city.ground(beside)), yaw: out.x.atan2(out.y), act: Act::Idle, clock: k as f32 },
                Dud { bot: [Bot([1, 1, 1, 2]), Bot([0, 0, 0, 0]), Bot([0, 2, 2, 2])][k], half: true, at: at.g(-0.6, -0.25, 1.75), yaw: at.yaw + std::f32::consts::PI, act: Act::Idle, clock: 2.0 },
                Dud { bot: [Bot([0, 0, 2, 1]), Bot([2, 0, 0, 2]), Bot([0, 1, 1, 0])][k], half: false, at: at.g(3.9, 0.0, -1.2), yaw: at.yaw - 1.9, act: Act::Die, clock: 9.0 },
            ];
            c
        })
        .collect();
}

/// Walls, stairs' end and everything the owner left.
pub fn build(plan: &Plan, city: &City, out: &mut Built) {
    let Some((n, c)) = city.cellars.iter().enumerate().find(|(_, c)| c.house as u64 == plan.seed) else { return };
    let (at, grey) = (c.at(city), Vec3::splat(0.42));
    let half = Vec2::new(SIZE.0 as f32, SIZE.1 as f32) * CELL / 2.0;
    out.g(Mat::Concrete).poly(&c.room, |_| c.y, true, grey * 0.9);
    out.shapes.push(Shape::Tile { p: c.room.to_vec(), c: c.y, g: Vec2::ZERO });
    for (x, z, w, d) in [(0.0, half.y + 0.1, half.x + 0.2, 0.1), (0.0, -half.y - 0.1, half.x + 0.2, 0.1), (half.x + 0.1, 0.0, 0.1, half.y), (-half.x - 0.1, 0.0, 0.1, half.y)] {
        out.solid(Mat::Concrete, at.g(x, STOREY / 2.0 - 0.1, z), Vec3::new(w, STOREY / 2.0 - 0.1, d), at.yaw, grey);
    }
    // The floor above, seen from below, with a hole for the stairs.
    let (a, b) = (-half.x + CELL, -half.x + CELL * 3.0);
    for (x0, x1, z0, z1) in [(-half.x, half.x, -half.y + CELL, half.y), (-half.x, a, -half.y, -half.y + CELL), (b, half.x, -half.y, -half.y + CELL)] {
        out.g(Mat::Concrete).block(at.g((x0 + x1) / 2.0, STOREY - 0.11, (z0 + z1) / 2.0), Vec3::new((x1 - x0) / 2.0, 0.1, (z1 - z0) / 2.0), Quat::from_rotation_y(at.yaw), grey * 1.1);
    }

    let house = c.house as u64;
    let mut k = Kit { at, r: Rng::new(house), out, id: 1 << 49 | house << 8, who: None };
    let pi = std::f32::consts::PI;
    k.prop("robot_bench", -0.6, 1.75, pi, PropKind::RobotBench, Vec2::new(0.62, 0.5), 0.2);
    k.prop("desk", 2.6, 2.0, pi, PropKind::Container, Vec2::new(1.0, 0.48), 0.79);
    k.lift("terminal", 2.8, 0.79, 2.0, pi, PropKind::Computer(crate::computers::filed(n), None), Vec2::ZERO, 0.0, 1.0);
    k.deco("chair", 2.5, 1.1, 0.4);
    k.prop("shelf", -3.2, 2.2, pi, PropKind::Container, Vec2::new(0.45, 0.2), 1.7);
    k.prop("tool_chest", -1.9, 2.2, pi, PropKind::Container, Vec2::new(0.35, 0.18), 0.8);
    k.prop("workbench", 4.55, 1.0, -pi / 2.0, PropKind::Bench, Vec2::new(0.66, 0.38), 0.96);
    k.prop("generator", 4.4, -0.3, -pi / 2.0, PropKind::Scenery, Vec2::ZERO, 0.0);
    k.deco("crate", 2.3, -2.1, 0.1);
    k.deco("tyre", 3.1, -2.2, 0.0);
    for (i, x, y, z) in [(Item::Circuitry, 1.9, 0.79, 2.0), (Item::Copper, 2.2, 0.79, 2.2), (Item::Steel, 0.6, 0.0, 2.1), (Item::Screws, 0.8, 0.0, 1.7), (Item::Oil, -4.4, 0.0, 2.1), (Item::CircuitBoard, 2.3, 0.36, -2.1), (Item::Glass, 0.9, 0.0, 2.3)] {
        k.item(i, x, y, z);
    }
    let paper = crate::notes::filed(n);
    // The lamp over the work still burns.
    let lamp = k.at.g(-0.6, 2.62, 0.9);
    k.out.g(Mat::Glow).block(lamp, Vec3::new(0.5, 0.02, 0.05), Quat::from_rotation_y(at.yaw), Vec3::new(1.5, 1.4, 1.1));
    k.out.lights.push((lamp - Vec3::Y * 0.25, srgb(1.0, 0.9, 0.7), 160_000.0));
    let (p, o) = c.front;
    let p = p + o * 1.7 + o.perp() * 1.5;
    k.id += 1;
    let id = k.id;
    out.props.push(Prop { id, model: "clipboard", scale: 1.0, pos: up(p, city.ground(p) + 0.03), yaw: 0.4, kind: PropKind::Note(paper), usage: String::new() });
}

/// The robots standing and lying about.
pub fn show(g: &Game, s: &mut Scene, model: &mut dyn FnMut(&'static str, bool) -> usize) {
    let mut bones = vec![];
    for d in g.city.cellars.iter().flat_map(|c| &c.duds).filter(|d| d.at.distance(g.pl.pos) < 90.0) {
        bones.clear();
        creatures::pose(Kind::Robot(d.bot), d.act, d.clock, (d.act, d.clock), 0.0, &mut bones);
        let at = Mat4::from_rotation_translation(Quat::from_rotation_y(d.yaw), d.at);
        bones.iter_mut().for_each(|b| *b = at * *b);
        for p in d.bot.parts().into_iter().skip(d.half as usize) {
            s.add(model(p.model, d.at.distance(s.eye) > 14.0), d.at + Vec3::Y, 2.0, &bones, Vec3::ONE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::Solids;
    use std::collections::{HashSet, VecDeque};

    /// From the street, in through the door, down the stairs and up to everything there.
    #[test]
    fn every_cellar_can_be_reached() {
        let (city, blast, cover) = crate::world::make();
        for c in &city.cellars {
            let mut b = Built::default();
            Plan::new(&city, &blast, c.house).near(&city, &blast, &cover, &mut b);
            assert!(c.y > 1.0 && c.room.iter().all(|p| inside(&city.buildings[c.house].poly, *p)));
            let want: Vec<Vec3> = b.props.iter().filter(|p| p.id >> 49 == 1 && !matches!(p.kind, PropKind::Scenery)).map(|p| p.pos).collect();
            let mut solids = Solids::default();
            b.shapes.into_iter().for_each(|s| solids.add(1, s));
            solids.harden(&city, 1, b.geo.iter());
            let key = |p: Vec3| (p * Vec3::new(4.0, 1.0, 4.0)).round().as_ivec3();
            let (mut seen, mut todo) = (HashSet::new(), VecDeque::new());
            let (p, o) = b.doors[0];
            assert!(b.doors.iter().any(|d| d.0.distance(c.front.0) < 0.1));
            let p = p + o * 1.2;
            todo.push_back(up(p, solids.floor(&city, p, city.ground(p) + 1.5)));
            let mut near = vec![f32::MAX; want.len()];
            let mut back = false;
            while let Some(p) = todo.pop_front() {
                if !seen.insert(key(p)) || p.distance(c.mid()) > 25.0 {
                    continue;
                }
                want.iter().zip(&mut near).for_each(|(w, n)| *n = n.min(w.distance(p)));
                for d in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                    let q = crate::player::slide(&city, &solids, p, d * 0.25, 0.35, 1.75);
                    let y = solids.floor(&city, q.xz(), q.y + 0.5);
                    // Back up again, not only down.
                    back |= p.y < c.y + 1.4 && y > c.y + 1.4;
                    todo.push_back(q.with_y(y));
                }
            }
            println!("{}: {near:.1?}", c.house);
            assert!(back && near.iter().all(|n| *n < 1.7), "{} {near:?}", c.house);
        }
    }
}
