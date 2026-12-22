//! Small settlements built onto the ruins: camps on flat roofs, floors laid where the old ones fell in, and
//! shacks stacked against a house wall. Ramps lead up to all of them.
use crate::blast::*;
use crate::buildings::*;
use crate::city::*;
use crate::details::{Folk, Kit, Placed, Spot, cloth};
use crate::geo::*;
use crate::items::*;
use crate::kit::*;
use crate::prelude::*;
use crate::town::{COLOURS, deck, furnish, room};
use std::collections::HashSet;

type Cell = (i32, i32);
const AROUND: [Cell; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
/// Length of one ramp, and of the landing at its end.
const RUN: f32 = 6.5;
const LAND: f32 = 1.3;
const NONE: Vec2 = Vec2::ZERO;
use PropKind::{Container, Scenery};

fn facing(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

/// One floor of a building that people have moved onto.
pub struct Nest<'a> {
    plan: Plan<'a>,
    /// Which floor; as many as there are levels is the roof.
    s: i32,
    y: f32,
    /// Nearest to the way in first.
    cells: Vec<Cell>,
    /// Middle of the wall panel the ramp comes up to, and the way out over it.
    gate: Vec2,
    out: Vec2,
    /// The ramp goes to the right (1) or left (-1), seen from the building.
    dir: f32,
    flights: i32,
    city: &'a City,
}
impl<'a> Nest<'a> {
    fn foot(&self) -> At<'a> {
        At { city: self.city, p: self.gate, yaw: facing(self.out), level: Some(0.0) }
    }
    /// What the ramp stands on: middle, and which way is out.
    pub fn ground(&self) -> (Vec2, f32) {
        (self.foot().xz(self.dir * (LAND / 2.0 + RUN / 2.0), 1.4), facing(self.out))
    }
    pub fn find(city: &'a City, blast: &Blast, b: usize, roof: bool) -> Option<Nest<'a>> {
        let (house, hurt) = (&city.buildings[b], blast.damage[b].amount);
        let levels = house.levels as i32;
        let fit = if roof { hurt < 0.5 && levels <= 4 } else { (0.4..1.2).contains(&hurt) };
        if !fit || !(70.0..1100.0).contains(&house.area) || house.name.is_some() {
            return None;
        }
        let plan = Plan::new(city, blast, b);
        if plan.balconies || plan.shop || roof && plan.gable {
            return None;
        }
        let doors = plan.fronts(city);
        let panels: Vec<_> = plan.panels().collect();
        let floors = if roof { levels..=levels } else { 1..=levels.min(2) };
        for s in floors.rev() {
            let y = plan.y0 + s as f32 * STOREY;
            let open = plan.open(s, roof);
            for (a, b, out, top) in &panels {
                let (a, b, out, top) = (*a, *b, *out, *top);
                let m = a.lerp(b, 0.5);
                let first = plan.cell_at(m - out * 0.9);
                let low = top <= s as f32 * STOREY + 0.3;
                if a.distance(b) < 1.5 || !open.contains(&first) || !low || roof && !plan.has(s, first.0, first.1) {
                    continue;
                }
                let cells = spread(&open, first, if roof { 80 } else { 45 });
                if cells.len() < 14 {
                    continue;
                }
                for dir in [1.0, -1.0] {
                    let at = At { city, p: m, yaw: facing(out), level: None };
                    let clear = (-2..=20).all(|i| {
                        [0.3, 1.2, 2.1, 3.0].iter().all(|z| {
                            let p = at.xz(dir * i as f32 * 0.5, *z);
                            city.building_at(p).is_none() && city.water(p).is_none() && (city.ground(p) - city.ground(m + out)).abs() < 1.2
                        })
                    }) && doors.iter().all(|d| {
                        let q = at.local(d.0);
                        q.y.abs() > 3.0 || !(-1.8..10.5).contains(&(q.x * dir))
                    });
                    let up = y - city.ground(m + out);
                    if clear && up > 1.5 {
                        return Some(Nest { plan, s, y, cells, gate: m, out, dir, flights: (up / 3.3).ceil() as i32, city });
                    }
                }
            }
        }
        None
    }
}
impl Plan<'_> {
    /// Cells of a floor that lie open to the sky: a roof with its holes, or where the floor or the one above fell in.
    fn open(&self, s: i32, roof: bool) -> HashSet<Cell> {
        let (i0, i1, j0, j1) = self.range(CELL);
        let stairs = self.stairs();
        let top = s == self.b.levels as i32;
        (i0..i1).flat_map(|i| (j0..j1).map(move |j| (i, j))).filter(|&(i, j)| {
            let m = self.cell_mid(i, j, CELL);
            inside(&self.b.poly, m) && edge(&self.b.poly, m) > 0.5
                && if roof {
                    self.has(s, i, j) || AROUND.iter().any(|(a, b)| self.has(s, i + a, j + b))
                } else {
                    !stairs.is_some_and(|(a, b)| j == b && (i == a || i == a + 1)) && !(self.has(s, i, j) && (top || self.has(s + 1, i, j))) && self.mound(m) < s as f32 * STOREY - 0.3
                }
        }).collect()
    }
}
/// Everything that hangs together with `first`, nearest first.
fn spread(open: &HashSet<Cell>, first: Cell, most: usize) -> Vec<Cell> {
    let mut all = vec![first];
    let mut seen = HashSet::from([first]);
    let mut i = 0;
    while i < all.len() && all.len() < most {
        for (a, b) in AROUND {
            let c = (all[i].0 + a, all[i].1 + b);
            if open.contains(&c) && seen.insert(c) {
                all.push(c);
            }
        }
        i += 1;
    }
    all
}

/// Planks from a to b, on posts, with a rail on the sides asked for.
fn flight(k: &mut Kit, a: Vec3, b: Vec3, w: f32, rails: [bool; 2], posts: bool) {
    let (city, len) = (k.at.city, a.xz().distance(b.xz()));
    k.at = At { city, p: a.xz(), yaw: facing(b.xz() - a.xz()), level: Some(0.0) };
    let col = Vec3::splat(k.r.range(0.32, 0.46));
    deck(k, Mat::Planks, -w / 2.0, w / 2.0, 0.0, len, a.y, b.y, col);
    let y = |z: f32| a.y + (b.y - a.y) * z / len;
    if (b.y - a.y).abs() > 0.8 {
        for i in 1..(len / 0.65) as i32 {
            let z = i as f32 * 0.65;
            k.out.small(Mat::Planks).bar(k.at.g(-w / 2.0, y(z) + 0.02, z), k.at.g(w / 2.0, y(z) + 0.02, z), 0.025, Vec3::splat(0.28));
        }
    }
    let n = (len / 2.2).ceil() as i32;
    for (side, rail) in [-1.0, 1.0].into_iter().zip(rails) {
        let x = side * (w / 2.0 - 0.04);
        for i in 0..=n {
            let z = len * i as f32 / n as f32;
            let foot = if posts { city.ground(k.at.xz(x, z)) - 0.2 } else { y(z) - 0.1 };
            if y(z) - foot > 0.3 || rail {
                // drawn thin enough not to need collision of its own
                let (p, q) = (k.at.g(x, foot, z), k.at.g(x, y(z) + if rail { 0.95 } else { -0.05 }, z));
                k.out.g(Mat::Planks).bar(p, q, 0.05, Vec3::splat(0.34));
                k.out.g(Mat::Planks).blocks.pop();
            }
        }
        if rail {
            k.bar(Mat::Rust, [x, y(0.0) + 0.95, 0.0], [x, y(len) + 0.95, len], 0.025, Vec3::splat(0.32));
            for i in 0..n {
                let (z0, z1) = (len * i as f32 / n as f32, len * (i + 1) as f32 / n as f32);
                let (lo, hi) = (y(z0).min(y(z1)), y(z0).max(y(z1)));
                let (p, q) = (k.at.xz(x, z0), k.at.xz(x, z1));
                k.out.shapes.push(Shape::Wall { a: p, b: q, y0: lo, y1: hi + 0.9 });
            }
        }
    }
}

/// The way up to a nest: ramps back and forth along the wall.
fn climb<'a>(k: &mut Kit<'a, '_>, n: &Nest<'a>) {
    let f = n.foot();
    let lane = |l: i32| 0.72 + 1.3 * l as f32;
    let far = LAND / 2.0 + RUN;
    // The last ramp comes in along the wall; before that they take turns.
    let start = if n.flights % 2 == 1 { far } else { LAND / 2.0 };
    let foot = f.xz(n.dir * start, lane((n.flights - 1) % 2));
    let y0 = f.city.ground(foot) - 0.04;
    for i in 0..n.flights {
        let l = (n.flights - 1 - i) % 2;
        let (y, y1) = (y0 + (n.y - y0) * i as f32 / n.flights as f32, y0 + (n.y - y0) * (i + 1) as f32 / n.flights as f32);
        let (a, b) = if l == 0 { (far, LAND / 2.0) } else { (LAND / 2.0, far) };
        let rails = if (l == 1) == (n.dir > 0.0) { [true, false] } else { [false, true] };
        // Rail on the outside only: the wall, or the other ramp, is on the inside.
        let rails = if n.flights == 1 || l == 1 { rails } else { [false; 2] };
        let rails = if n.flights == 1 { [n.dir < 0.0, n.dir > 0.0] } else { rails };
        flight(k, up(f.xz(n.dir * a, lane(l)), y), up(f.xz(n.dir * b, lane(l)), y1), 1.22, rails, true);
        // the landing
        let deep = if n.flights > 1 { 2.65 } else { 1.35 };
        let mid = if b > a { b + LAND / 2.0 } else { 0.0 };
        k.at = f;
        let (x0, x1) = (n.dir * mid - LAND / 2.0, n.dir * mid + LAND / 2.0);
        let inner = if i + 1 == n.flights { -0.3 } else { 0.1 };
        deck(k, Mat::Planks, x0, x1, inner, deep, y1, y1, Vec3::splat(0.38));
        for x in [x0 + 0.06, x1 - 0.06] {
            let p = k.at.g(x, 0.0, deep - 0.06).xz();
            k.out.g(Mat::Planks).bar(up(p, f.city.ground(p) - 0.2), up(p, y1 + 0.95), 0.05, Vec3::splat(0.34));
            k.out.g(Mat::Planks).blocks.pop();
        }
        let end = if (n.dir > 0.0) == (b > a) { x1 } else { x0 };
        for (p, q) in [((x0, deep), (x1, deep)), ((end, 0.1), (end, deep))] {
            k.bar(Mat::Rust, [p.0, y1 + 0.95, p.1], [q.0, y1 + 0.95, q.1], 0.025, Vec3::splat(0.32));
            let (a, b) = (k.at.xz(p.0, p.1), k.at.xz(q.0, q.1));
            k.out.shapes.push(Shape::Wall { a, b, y0: y1 - 0.1, y1: y1 + 0.9 });
        }
    }
}

/// Lay the missing floor, wall it, and put up shacks. `gates` are the places people come in.
fn dwell<'a>(k: &mut Kit<'a, '_>, n: &Nest<'a>, folk: Folk, gates: &[Vec2], shacks: usize) {
    let (plan, city) = (&n.plan, n.city);
    let all: HashSet<Cell> = n.cells.iter().copied().collect();
    let roof = n.s == plan.b.levels as i32;
    let y = n.y;
    let flat = |p: Vec2, yaw: f32| At { city, p, yaw, level: Some(y + 0.02) };
    let mid = |c: Cell| plan.cell_mid(c.0, c.1, CELL);
    let yaw = facing(plan.w);
    // ---- the floor
    // Out to the walls, over the slivers of cells that nobody could stand on.
    let sliver = |c: Cell| !inside(&plan.b.poly, mid(c)) || edge(&plan.b.poly, mid(c)) <= 0.5;
    let mut floor = n.cells.clone();
    let mut laid = all.clone();
    for c in &n.cells {
        for i in 0..9 {
            let c = (c.0 + i % 3 - 1, c.1 + i / 3 - 1);
            if sliver(c) && laid.insert(c) {
                floor.push(c);
            }
        }
    }
    for (i, j) in floor.into_iter().filter(|c| !plan.has(n.s, c.0, c.1)) {
        let q = plan.cell_poly(i, j, None, CELL);
        if q.len() < 3 {
            continue;
        }
        let (m, c) = (*k.r.pick(&[Mat::Planks, Mat::Planks, Mat::Planks, Mat::Iron, Mat::Rust]), k.r.range(0.3, 0.48));
        k.out.g(m).poly(&q, |_| y + 0.015, true, Vec3::splat(c));
        k.out.g(Mat::Planks).poly(&q, |_| y - 0.1, false, Vec3::splat(c * 0.6));
        for e in 0..q.len() {
            let (a, b) = (q[e], q[(e + 1) % q.len()]);
            for (a, b) in [(a, b), (b, a)] {
                k.out.g(Mat::Planks).face(up(a, y - 0.1), up(b, y - 0.1), up(b, y + 0.015), up(a, y + 0.015), Vec3::splat(c * 0.7));
            }
        }
        k.out.shapes.push(Shape::Tile { p: q, c: y, g: Vec2::ZERO });
        if (i + j) % 2 == 0 && plan.whole(i, j) {
            let p = plan.corners(i, j)[0];
            k.out.g(Mat::Planks).bar(up(p, plan.y0 + (n.s - roof as i32) as f32 * STOREY * roof as i32 as f32 - 0.1), up(p, y - 0.05), 0.07, Vec3::splat(0.34));
        }
    }
    // ---- shacks, each on four cells, as long as everything can still be reached
    let shut_in = |c: Cell| gates.iter().any(|g| mid(c).distance(*g) < 2.3);
    let mut free: HashSet<Cell> = all.iter().copied().filter(|c| plan.whole(c.0, c.1) || shut_in(*c)).collect();
    let mut order: Vec<Cell> = n.cells.clone();
    for i in (1..order.len()).rev() {
        order.swap(i, k.r.u() as usize % (i + 1));
    }
    let mut fronts = vec![];
    for c in order {
        if fronts.len() >= shacks {
            break;
        }
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| (c.0 + a, c.1 + b));
        if !four.iter().all(|c| free.contains(c) && plan.whole(c.0, c.1) && !shut_in(*c)) {
            continue;
        }
        let mut left = free.clone();
        four.iter().for_each(|c| _ = left.remove(c));
        let turn = k.r.u() as usize;
        let door = (0..4).map(|i| AROUND[(i + turn) % 4]).map(|d| {
            let two = [(0, 0), (1, 1)].map(|(a, b): Cell| match d {
                (1, _) => (c.0 + 2, c.1 + b),
                (-1, _) => (c.0 - 1, c.1 + b),
                (_, 1) => (c.0 + a, c.1 + 2),
                _ => (c.0 + a, c.1 - 1),
            });
            (d, two)
        }).find(|(_, two)| two.iter().all(|c| left.contains(c)));
        let Some((d, two)) = door else { continue };
        let start = *left.iter().filter(|c| shut_in(**c)).min().unwrap_or(&two[0]);
        if spread(&left, start, 999).len() < left.len() {
            continue;
        }
        free = left;
        let p = plan.corners(c.0, c.1)[2];
        let out = plan.u * d.0 as f32 + plan.w * d.1 as f32;
        k.at = At { level: Some(y + 0.03), ..flat(p, facing(out)) };
        let words = match folk {
            Folk::Settlers => *k.r.pick(&["HEIMA", "SÚPA", "", "BANKIÐ FYRST", "VELKOMIN", ""]),
            Folk::Raiders => *k.r.pick(&["OKKAR", "", "BANNAÐ INN"]),
            Folk::Nobody => "",
        };
        room(k, 3.1, 2.8, true, words);
        furnish(k, 60 + fronts.len(), 3.1);
        if folk != Folk::Nobody {
            let l = k.at.g(0.3, 1.0, -0.6);
            k.out.lights.push((l, srgb(1.0, 0.65, 0.3), 20_000.0));
        }
        fronts.push(two[0]);
    }
    // ---- trash walls where one could fall
    let low = |m: Vec2| gates.iter().all(|g| m.distance(*g) > 1.9);
    let wall = |k: &mut Kit<'a, '_>, a: Vec2, b: Vec2, out: Vec2| {
        let m = a.lerp(b, 0.5) - out * 0.12;
        let h = if k.r.chance(0.4) { k.r.range(1.6, 2.3) } else { k.r.range(0.8, 1.1) };
        k.at = flat(m, facing(out));
        let words = (h > 1.6 && k.r.chance(0.25)).then(|| match folk {
            Folk::Settlers => *k.r.pick(&["ALLIR VELKOMNIR", "ÞETTA REDDAST"]),
            Folk::Raiders => "OKKAR",
            Folk::Nobody => "FARIN",
        });
        k.scrap(0.0, 0.0, a.distance(b) + 0.06, h, 0.0, words);
    };
    for (a, b, out, top) in plan.panels() {
        let m = a.lerp(b, 0.5);
        if all.contains(&plan.cell_at(m - out * 0.9)) && top < n.s as f32 * STOREY + 0.8 && low(m) {
            wall(k, a, b, out);
        }
    }
    for &(i, j) in &n.cells {
        let c = plan.corners(i, j);
        for (e, (a, b)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
            let next = (i + a, j + b);
            let (p, q) = (c[e], c[(e + 1) % 4]);
            if !all.contains(&next) && inside(&plan.b.poly, mid(next)) && inside(&plan.b.poly, p) && inside(&plan.b.poly, q) && !plan.has(n.s, next.0, next.1) && low(p.lerp(q, 0.5)) {
                wall(k, p, q, plan.u * a as f32 + plan.w * b as f32);
            }
        }
    }
    // ---- a fire with people round it
    let open: Vec<Cell> = n.cells.iter().copied().filter(|c| free.contains(c) && plan.whole(c.0, c.1)).collect();
    let around = |c: Cell| AROUND.iter().map(move |(a, b)| (c.0 + a, c.1 + b));
    let Some(&hearth) = open.iter().filter(|c| !shut_in(**c)).max_by_key(|c| around(**c).filter(|c| free.contains(c)).count() * 100 + open.iter().position(|x| x == *c).unwrap().min(20)) else { return };
    k.at = flat(mid(hearth), yaw);
    k.fire(0.0, 0.0, folk != Folk::Nobody);
    k.item(Item::TinCan, 0.6, 0.0, 0.5);
    let mut spots: Vec<Cell> = around(hearth).filter(|c| free.contains(c)).collect();
    spots.extend(fronts.iter().copied().filter(|c| !around(hearth).any(|h| h == *c)));
    if folk == Folk::Nobody {
        k.bones(0.9, 0.5, 1.0, Pose::Sitting);
        k.note(-0.6, 0.0, 0.7);
    } else {
        for c in spots.iter().take(2 + shacks / 2) {
            k.out.people.push(up(mid(*c), y + 0.05));
        }
    }
    for (x, z, t) in [(0.8, -0.8, -0.6), (-0.8, 0.8, 2.6)] {
        k.prop("plastic_chair", x, z, t, Scenery, NONE, 0.0);
    }
    // ---- stores along the edges, and new roof over some of it
    let edge_of = |c: Cell| around(c).filter(|c| free.contains(c)).count() <= 2;
    let kinds = [("military_crate", Vec2::new(0.35, 0.25), 0.4, Container), ("barrel", Vec2::splat(0.28), 0.87, Scenery), ("workbench", Vec2::new(0.66, 0.38), 0.96, PropKind::Bench), ("crate", Vec2::new(0.41, 0.21), 0.34, Container)];
    let mut stock = kinds.iter();
    for &c in &open {
        if c == hearth || spots.contains(&c) || shut_in(c) {
            continue;
        }
        if edge_of(c) && let Some((m, half, h, kind)) = stock.next() {
            let to = around(c).find(|c| !free.contains(c)).unwrap();
            let d = plan.u * (to.0 - c.0) as f32 + plan.w * (to.1 - c.1) as f32;
            k.at = flat(mid(c) + d * 0.38, facing(-d));
            k.prop(m, 0.0, 0.0, 0.0, *kind, *half, *h);
        } else if !roof && !plan.has(n.s + 1, c.0, c.1) && k.r.chance(0.65) {
            k.at = flat(mid(c), yaw);
            let (t, col) = (k.r.range(-0.15, 0.15), *k.r.pick(&COLOURS));
            deck(k, Mat::Iron, -0.95, 0.95, -0.95, 0.95, 2.65 + t, 2.65 - t, col);
            k.bar(Mat::Planks, [-0.8, 0.0, -0.8], [-0.8, 2.62 + t * 0.8, -0.8], 0.05, Vec3::splat(0.34));
        }
    }
}

pub fn roost(k: &mut Kit, s: &Placed, blast: &Blast) {
    let city = k.at.city;
    let Some(n) = Nest::find(city, blast, s.on, s.scene == Spot::Roost) else { return };
    climb(k, &n);
    let mut gates = vec![n.gate];
    let over = if s.scene == Spot::Roost { bridge(city, blast, &n, s.on) } else { None };
    if let Some((o, from, to)) = over {
        flight(k, up(from, n.y + 0.03), up(to, o.y + 0.03), 1.3, [true; 2], false);
        gates.push(from);
        dwell(k, &o, s.folk, &[to], 1);
    }
    let shacks = (n.cells.len() / 16).clamp(1, 4);
    dwell(k, &n, s.folk, &gates, shacks);
}
/// Another roof close enough to lay planks to.
pub fn bridge<'a>(city: &'a City, blast: &Blast, n: &Nest, own: usize) -> Option<(Nest<'a>, Vec2, Vec2)> {
    for (a, b, out, _) in n.plan.panels() {
        let m = a.lerp(b, 0.5);
        if m.distance(n.gate) < 5.0 || a.distance(b) < 1.5 || !n.cells.contains(&n.plan.cell_at(m - out * 0.9)) {
            continue;
        }
        let Some(d) = (3..=48).map(|i| i as f32 * 0.25).find(|d| city.building_at(m + out * *d).is_some()) else { continue };
        let (p, i) = (m + out * d, city.building_at(m + out * d).unwrap());
        let house = &city.buildings[i];
        if i == own || house.name.is_some() || blast.damage[i].amount > 0.5 || house.area < 70.0 {
            continue;
        }
        let plan = Plan::new(city, blast, i);
        let (s, y) = (house.levels as i32, plan.y0 + plan.full);
        let first = plan.cell_at(p + out * 0.9);
        let open = plan.open(s, true);
        if plan.gable || (y - n.y).abs() > d * 0.5 || !open.contains(&first) || !plan.has(s, first.0, first.1) {
            continue;
        }
        let cells = spread(&open, first, 40);
        if cells.len() >= 14 {
            return Some((Nest { plan, s, y, cells, gate: p, out: -out, dir: 1.0, flights: 0, city }, m - out * 0.3, p + out * 0.3));
        }
    }
    None
}

/// A stack of shacks leaning on a house: rooms on the ground, more on top, a walkway and a ramp.
pub const WIDE: f32 = 3.4;
const DEEP: f32 = 2.8;
const FRONT: f32 = 4.35;
const UP: f32 = 2.72;
/// Where one fits against this house: the middle of its back, its direction and how many rooms.
pub fn row_at(city: &City, blast: &Blast, b: usize) -> Option<(Vec2, f32, i32)> {
    let house = &city.buildings[b];
    if blast.damage[b].amount > 0.7 || house.levels < 2 || house.name.is_some() {
        return None;
    }
    let plan = Plan::new(city, blast, b);
    if plan.balconies || plan.shop {
        return None;
    }
    let doors = plan.fronts(city);
    let n = house.poly.len();
    for i in 0..n {
        let (a, c) = (house.poly[i], house.poly[(i + 1) % n]);
        let (len, d) = (a.distance(c), (c - a).normalize_or_zero());
        let out = Vec2::new(-d.y, d.x);
        let rooms = (((len - 0.4) / WIDE) as i32).min(5);
        if rooms < 3 {
            continue;
        }
        let w = rooms as f32 * WIDE;
        let steps = ((len - w) / 1.5) as i32;
        for j in 0..=steps {
            let m = a + d * (w / 2.0 + 0.1 + j as f32 * 1.5);
            let at = At { city, p: m, yaw: facing(out), level: None };
            let x = (w / 2.0) as i32 + 1;
            let mut lo_hi = (f32::MAX, f32::MIN);
            let clear = (-x..=x).all(|x| {
                [0.3, 1.5, 3.0, 4.5, 6.0].iter().all(|z| {
                    let p = at.xz(x as f32, *z);
                    let g = city.ground(p);
                    lo_hi = (lo_hi.0.min(g), lo_hi.1.max(g));
                    city.building_at(p).is_none() && city.water(p).is_none()
                })
            });
            let door = doors.iter().any(|p| {
                let q = at.local(p.0);
                q.y.abs() < 1.0 && q.x.abs() < w / 2.0 + 0.9
            });
            if clear && !door && lo_hi.1 - lo_hi.0 < 0.42 {
                return Some((at.xz(0.0, 2.8), at.yaw, rooms));
            }
        }
    }
    None
}
pub fn row(k: &mut Kit, s: &Placed) {
    let city = k.at.city;
    let own = At { city, p: k.at.xz(0.0, -2.8), yaw: s.yaw, level: None };
    let rooms = (s.width / WIDE) as i32;
    let w = rooms as f32 * WIDE / 2.0;
    let y = (-(w as i32)..=w as i32).flat_map(|x| [0.3, 1.5, 3.0].map(|z| city.ground(own.xz(x as f32, z)))).fold(f32::MIN, f32::max) + 0.05;
    let flat = At { level: Some(y), ..own };
    let home = |i: i32, up: f32| At { p: own.xz((i as f32 + 0.5) * WIDE - w, 0.15 + DEEP / 2.0), level: Some(y + up), ..own };
    k.at = flat;
    k.solid(Mat::Planks, [0.0, -0.35, 0.15 + DEEP / 2.0], [w - 0.02, 0.33, DEEP / 2.0], 0.0, Vec3::splat(0.3));
    let empty = (k.r.u() % rooms as u64) as i32;
    for i in 0..rooms {
        for floor in 0..2 {
            // One place upstairs is left open, as a terrace.
            if floor == 1 && i == empty {
                continue;
            }
            k.at = home(i, if floor == 0 { 0.0 } else { UP + 0.03 });
            let words = if k.r.chance(0.5) { "" } else if s.folk == Folk::Settlers { *k.r.pick(&["HEIMA", "SÚPA", "ANNA", "RÚM 2 DÓSIR", "MÁLMUR"]) } else if s.folk == Folk::Raiders { "OKKAR" } else { "VEIK" };
            room(k, WIDE - 0.1, DEEP, floor == 1, words);
            let what = if floor == 0 && i == 1 { 1 } else { 60 + i as usize + floor };
            if what == 1 {
                k.prop("workbench", 0.0, -0.9, 0.0, PropKind::Bench, Vec2::new(0.66, 0.38), 0.96);
            } else {
                furnish(k, what, WIDE - 0.1);
            }
            if s.folk != Folk::Nobody && (i + floor as i32) % 2 == 0 {
                let l = k.at.g(0.3, 1.1, -0.5);
                k.out.lights.push((l, srgb(1.0, 0.65, 0.3), 20_000.0));
            }
        }
    }
    // ---- the floor of the upper storey, and the walkway in front of it
    k.at = flat;
    let end = if k.r.chance(0.5) { 1.0 } else { -1.0 };
    for i in 0..rooms {
        let (x, c) = (i as f32 * WIDE - w, Vec3::splat(k.r.range(0.32, 0.46)));
        deck(k, Mat::Planks, x, x + WIDE, 0.1, FRONT, UP, UP, c);
    }
    for i in 0..=rooms {
        let x = (i as f32 * WIDE - w).clamp(-w + 0.06, w - 0.06);
        let p = k.at.xz(x, FRONT - 0.06);
        k.out.g(Mat::Planks).bar(up(p, city.ground(p) - 0.2), up(p, y + UP + 0.95), 0.07, Vec3::splat(0.34));
    }
    // ramp down along the front
    let (top, foot) = (w - LAND, w - LAND - RUN);
    let (x0, x1) = (end * w, end * top);
    deck(k, Mat::Planks, x0.min(x1), x0.max(x1), FRONT, FRONT + 1.25, UP, UP, Vec3::splat(0.38));
    let rail = |k: &mut Kit, a: (f32, f32), b: (f32, f32)| {
        k.bar(Mat::Rust, [a.0, UP + 0.95, a.1], [b.0, UP + 0.95, b.1], 0.025, Vec3::splat(0.32));
        let (a, b) = (k.at.xz(a.0, a.1), k.at.xz(b.0, b.1));
        k.out.shapes.push(Shape::Wall { a, b, y0: y + UP - 0.1, y1: y + UP + 0.9 });
    };
    rail(k, (-end * w, FRONT), (end * top, FRONT));
    rail(k, (-end * w, DEEP + 0.2), (-end * w, FRONT));
    rail(k, (end * w, DEEP + 0.2), (end * w, FRONT + 1.25));
    rail(k, (end * top, FRONT + 1.25), (end * w, FRONT + 1.25));
    for x in [x0, x1] {
        let p = flat.xz(x, FRONT + 1.2);
        k.out.g(Mat::Planks).bar(up(p, city.ground(p) - 0.2), up(p, y + UP + 0.95), 0.05, Vec3::splat(0.34));
    }
    let (a, b) = (flat.xz(end * foot, FRONT + 0.63), flat.xz(end * top, FRONT + 0.63));
    flight(k, up(a, city.ground(a) - 0.04), up(b, y + UP), 1.22, [end > 0.0, end < 0.0], true);
    // ---- on the terrace, and out in front
    k.at = home(empty, UP + 0.02);
    k.fire(0.0, 0.0, s.folk != Folk::Nobody);
    k.prop("plastic_chair", -1.0, -0.6, 1.0, Scenery, NONE, 0.0);
    k.prop("barrel", 1.2, -1.0, 0.0, Scenery, Vec2::splat(0.28), 0.87);
    let c = [k.at.g(-1.6, 2.3, 1.2), k.at.g(1.6, 2.1, 1.2)];
    k.out.g(Mat::Rust).bar(c[0], c[1], 0.01, Vec3::splat(0.2));
    for i in 0..4 {
        let (x, col) = (i as f32 * 0.8 - 1.5, cloth(&mut k.r));
        k.sheet([[x, 1.35, 1.2], [x + 0.5, 1.35, 1.2], [x + 0.5, 2.15, 1.2], [x, 2.2, 1.2]], col);
    }
    if s.folk == Folk::Nobody {
        k.bones(0.8, 0.8, 1.0, Pose::Sitting);
        k.note(-0.7, 0.0, 0.7);
    } else {
        for (x, z) in [(1.0, 0.3), (-0.4, -1.0)] {
            let p = k.at.g(x, 0.05, z);
            k.out.people.push(p);
        }
        let p = own.xz(-end * (w - 1.0), FRONT + 0.8);
        k.out.people.push(up(p, city.ground(p) + 0.05));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::details;
    use crate::player::{HEIGHT, RADIUS, slide};

    /// Whoever lives up there can be visited on foot.
    #[test]
    fn everyone_can_be_visited() {
        let (city, blast, mut cover) = crate::world::make();
        let all = details::plan(&city, &blast, &cover, &|_| false);
        cover.kept = details::kept(&all);
        cover.lived = crate::distance::lived_in(&all);
        let (mut people, mut met, mut count) = (0, 0, std::collections::BTreeMap::new());
        for s in all.iter().filter(|s| s.half > 0) {
            *count.entry(format!("{:?} {:?}", s.scene, s.folk)).or_insert(0) += 1;
        }
        println!("{count:#?}");
        let bridges: Vec<_> = all.iter().filter(|s| s.scene == Spot::Roost).filter(|s| bridge(&city, &blast, &Nest::find(&city, &blast, s.on, true).unwrap(), s.on).is_some()).map(|s| (s.p.round(), s.folk)).collect();
        println!("bridges: {bridges:?}");
        let jobs: Vec<&Placed> = all.iter().filter(|s| s.half > 0 && s.scene != Spot::Stockade && s.folk != Folk::Nobody).collect();
        let part = jobs.len().div_ceil(4);
        let missed: Vec<(usize, Vec<String>)> = std::thread::scope(|t| {
            let runs: Vec<_> = jobs.chunks(part).map(|jobs| t.spawn(|| visit(jobs, &city, &blast, &cover))).collect();
            runs.into_iter().map(|r| r.join().unwrap()).collect()
        });
        for (n, m) in missed {
            people += n;
            met += n - m.len();
            m.iter().for_each(|m| println!("{m}"));
        }
        println!("{met} of {people} people can be reached");
        assert!(people > 200 && met * 100 >= people * 97, "{met}/{people}");
    }
    fn visit(jobs: &[&Placed], city: &City, blast: &Blast, cover: &crate::world::Cover) -> (usize, Vec<String>) {
        let (mut n, mut missed) = (0, vec![]);
        for s in jobs {
            let mut b = Built::default();
            details::build(s, city, blast, &mut b);
            assert!(!b.people.is_empty(), "nobody in {:?} at {}", s.scene, s.p);
            for (i, _) in city.buildings.iter().enumerate().filter(|(_, h)| h.centre.distance(s.p) < 45.0) {
                Plan::new(city, blast, i).near(city, blast, cover, &mut b);
            }
            let mut solids = Solids::default();
            b.shapes.iter().for_each(|x| solids.add(1, x.clone()));
            solids.harden(city, 1, b.geo.iter());
            // From out in front, wherever the ground is.
            let at = At { city, p: s.p, yaw: s.yaw, level: None };
            let o = at.xz(0.0, s.half as f32 + 1.5);
            let start = up(o, solids.floor(city, o, city.ground(o) + 0.5));
            let key = |p: Vec3| (p / Vec3::new(0.3, 0.8, 0.3)).floor().as_ivec3();
            let (mut seen, mut todo) = (HashSet::from([key(start)]), vec![start]);
            let mut left: Vec<Vec3> = b.people.clone();
            n += left.len();
            while let Some(p) = todo.pop() {
                left.retain(|q| p.xz().distance(q.xz()) > 1.2 || (p.y - q.y).abs() > 0.8);
                if left.is_empty() {
                    break;
                }
                for a in 0..8 {
                    let mut q = slide(city, &solids, p, Vec2::from_angle(a as f32 * 0.7854) * 0.35, RADIUS, HEIGHT);
                    q.y = solids.floor(city, q.xz(), q.y + 0.5);
                    if q.xz().distance(s.p) < 36.0 && seen.insert(key(q)) {
                        todo.push(q);
                    }
                }
            }
            missed.extend(left.iter().map(|p| format!("{:?} at {:.0} on {}: {:.1} out of reach", s.scene, s.p, s.on, p)));
        }
        (n, missed)
    }
}
