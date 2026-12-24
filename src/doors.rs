//! Doors, and which of them are locked. Undamaged houses that nobody needs to get into are often locked, with boards
//! over the windows on the ground floor. In the others, rooms with nothing in them are.
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::npc::{Act, Npc};
use crate::prelude::*;
use crate::sound::Sound;
use crate::world::Chunks;
use crate::Game;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Latch {
    /// From the side it faces. From the other it can be opened.
    Locked,
    Shut,
    Open,
}
const WIDE: f32 = 1.1;
const FRONTS: [&str; 3] = ["front_door_red", "front_door_green", "front_door_brown"];

/// Where two cells meet: storey, whether the line between them runs along w, which line, and how far along it.
pub type Seam = (i32, bool, i32, i32);
/// What a house needs to know to be locked up once all else is in it.
#[derive(Default)]
pub struct Frame {
    /// Whole pieces of the walls between rooms.
    pub walls: HashSet<Seam>,
    /// Doorways in them: the middle at floor level, and the way the wall runs.
    pub gates: Vec<(Seam, Vec3, Vec2)>,
    /// Windows on the ground floor: either side, bottom and top, the way out.
    pub windows: Vec<(Vec2, Vec2, f32, f32, Vec2)>,
    /// What homes are furnished along: outer walls, inner ones, and places that are taken.
    pub panels: Vec<Panel>,
    pub bits: Vec<Bit>,
    pub kept: Vec<Vec3>,
}
/// A storey of a panel of the outer wall, along its inside.
pub struct Panel {
    pub edge: usize,
    pub s: i32,
    pub a: Vec2,
    pub b: Vec2,
    pub out: Vec2,
    /// Not broken off, nor blown out.
    pub whole: bool,
    pub door: bool,
    /// From, to (metres from a), sill and head of the window.
    pub hole: Option<[f32; 4]>,
}
/// A cell's length of a wall between rooms.
pub struct Bit {
    pub seam: Seam,
    pub a: Vec2,
    pub b: Vec2,
    pub whole: bool,
    pub gate: bool,
}

impl Prop {
    /// The middle of a door.
    pub fn leaf(&self) -> Vec3 {
        self.pos + Quat::from_rotation_y(self.yaw) * Vec3::new(WIDE / 2.0 * self.scale, 1.05, 0.0)
    }
}
/// A door whose middle is at m, facing `out`.
fn door(id: u64, model: &'static str, m: Vec3, out: Vec2, latch: Latch) -> Prop {
    // The way in from the street is wider.
    let scale = if model == "door" { 1.0 } else { 1.2 / WIDE };
    let along = Vec2::new(out.y, -out.x);
    Prop { id, model, scale, pos: m - up(along * WIDE / 2.0 * scale, 0.0), yaw: out.x.atan2(out.y), kind: PropKind::Door(latch), usage: String::new() }
}
/// Boards across a window.
pub fn board(out: &mut Built, p: Vec2, q: Vec2, l: f32, t: f32, side: Vec2, k: f32) {
    for n in 0..4 {
        let y = l + 0.2 + n as f32 * (t - l - 0.3) / 3.5;
        let tilt = (k * 97.0 * (n + 1) as f32).sin() * 0.09;
        out.g(Mat::Planks).bar(up(p + side * 0.05, y - tilt), up(q + side * 0.05, y + tilt), 0.07, Vec3::splat(0.55));
    }
    out.shapes.push(Shape::Wall { a: p, b: q, y0: l, y1: t });
}

/// Which room each cell (storey, i, j) belongs to, and how many rooms there are.
pub struct Rooms {
    pub of: HashMap<(i32, i32, i32), usize>,
    pub n: usize,
}
/// Room to stand, and to walk from one to the next. Slivers along the outer walls go with whatever is beside them.
fn fits(plan: &Plan, a: Vec2, b: Vec2) -> bool {
    [0.5, 0.35, 0.65, 0.2, 0.8].iter().map(|k| a.lerp(b, *k)).any(|p| inside(&plan.b.poly, p) && edge(&plan.b.poly, p) > 0.6)
}
fn clear(plan: &Plan, i: i32, j: i32) -> bool {
    let c = plan.corners(i, j);
    fits(plan, c[0], c[2]) || fits(plan, c[1], c[3])
}
fn next_to(s: i32, i: i32, j: i32) -> [(i32, i32, Seam); 4] {
    [(i - 1, j, (s, true, i, j)), (i + 1, j, (s, true, i + 1, j)), (i, j - 1, (s, false, j, i)), (i, j + 1, (s, false, j + 1, i))]
}
pub fn rooms(plan: &Plan, f: &Frame) -> Rooms {
    // Which cells make a room: flood each storey up to the walls and doorways.
    let gates: HashSet<Seam> = f.gates.iter().map(|g| g.0).collect();
    let (i0, i1, j0, j1) = plan.range(CELL);
    let levels = plan.b.levels as i32;
    let here = |s: i32, i: i32, j: i32| i >= i0 && i < i1 && j >= j0 && j < j1 && (s == 0 || plan.has(s, i, j)) && (plan.whole(i, j) || plan.cell_poly(i, j, None, CELL).len() > 2);
    let through = |seam: Seam| {
        let c = if seam.1 { plan.corners(seam.2, seam.3) } else { plan.corners(seam.3, seam.2) };
        fits(plan, c[0], if seam.1 { c[3] } else { c[1] })
    };
    let beside = |s: i32, i: i32, j: i32| next_to(s, i, j).into_iter().filter(|c| !f.walls.contains(&c.2) && !gates.contains(&c.2));
    let clear = |i: i32, j: i32| clear(plan, i, j);
    let (mut room, mut rooms) = (HashMap::new(), 0);
    for s in 0..levels {
        for i in i0..i1 {
            for j in j0..j1 {
                if room.contains_key(&(s, i, j)) || !here(s, i, j) || !clear(i, j) {
                    continue;
                }
                let mut todo = vec![(i, j)];
                while let Some((i, j)) = todo.pop() {
                    if room.insert((s, i, j), rooms).is_some() {
                        continue;
                    }
                    for (a, b, seam) in beside(s, i, j) {
                        if !room.contains_key(&(s, a, b)) && here(s, a, b) && clear(a, b) && through(seam) {
                            todo.push((a, b));
                        }
                    }
                }
                rooms += 1;
            }
        }
    }
    for (s, i, j) in (0..levels).flat_map(|s| (i0..i1).flat_map(move |i| (j0..j1).map(move |j| (s, i, j)))) {
        if !room.contains_key(&(s, i, j)) && here(s, i, j) && let Some(k) = beside(s, i, j).filter(|c| clear(c.0, c.1)).find_map(|c| room.get(&(s, c.0, c.1)).copied()) {
            room.insert((s, i, j), k);
        }
    }
    Rooms { of: room, n: rooms }
}

/// Hang the doors of a house, of which everything from `had` on is. Returns the rooms that are locked.
pub fn hang(plan: &Plan, city: &City, f: &Frame, rooms: &Rooms, had: (usize, usize), out: &mut Built) -> HashSet<usize> {
    let mut r = Rng::new(plan.seed * 57 + 11);
    let mut n = 1u64 << 51 | plan.seed << 12;
    let mut id = || {
        n += 1;
        n
    };
    let locked = plan.locked;
    let kept = |p: f32, r: &mut Rng| r.chance(p - plan.d.amount * 0.7);
    let fronts = plan.fronts(city);
    let colour = *r.pick(&FRONTS);
    for (m, o) in &fronts {
        if locked || kept(1.0, &mut r) && plan.mound(*m - *o * 0.6) < 0.1 && plan.stands(*m) {
            out.props.push(door(id(), colour, up(*m - *o * 0.1, plan.y0), *o, if locked { Latch::Locked } else { Latch::Shut }));
        }
    }
    if locked {
        // Whoever was asleep in there could never get out.
        out.sleepers.truncate(had.1);
    }

    let gates: HashSet<Seam> = f.gates.iter().map(|g| g.0).collect();
    let beside = |s: i32, i: i32, j: i32| next_to(s, i, j).into_iter().filter(|c| !f.walls.contains(&c.2) && !gates.contains(&c.2));
    let clear = |i: i32, j: i32| clear(plan, i, j);
    let (room, rooms) = (&rooms.of, rooms.n);
    let levels = plan.b.levels as i32;
    let cell = |p: Vec3| {
        let (i, j) = plan.cell_at(p.xz());
        (((p.y - plan.y0 + 0.3) / STOREY).floor() as i32, i, j)
    };
    let find = |p: Vec3| room.get(&cell(p)).copied();
    // What lies along the wall may be got at from any room beside it.
    let around = |p: Vec3| {
        let (s, i, j) = cell(p);
        let more = if clear(i, j) { vec![] } else { beside(s, i, j).filter_map(|c| room.get(&(s, c.0, c.1)).copied()).collect() };
        find(p).into_iter().chain(more)
    };
    let sides = |g: &Seam| {
        let c = |k: i32| if g.1 { (g.0, g.2 - k, g.3) } else { (g.0, g.3, g.2 - k) };
        Some((*room.get(&c(0))?, *room.get(&c(1))?)).filter(|(a, b)| a != b)
    };
    let mut ways = vec![vec![]; rooms];
    for (a, b) in f.gates.iter().filter_map(|g| sides(&g.0)) {
        ways[a].push(b);
        ways[b].push(a);
    }
    // Where you come in, and where there is something for you.
    let mut from: HashSet<usize> = fronts.iter().filter_map(|(m, o)| find(up(*m - *o * 0.7, plan.y0))).collect();
    let mut want: HashSet<usize> = out.props[had.0.min(out.props.len())..].iter().filter(|p| !matches!(p.kind, PropKind::Scenery | PropKind::Door(_))).flat_map(|p| around(p.pos)).collect();
    want.extend(out.sleepers[had.1.min(out.sleepers.len())..].iter().flat_map(|s| around(s.at)));
    if let Some((i, j)) = plan.stairs() {
        for s in 0..levels {
            let on = (i - 1..=i + 2).filter_map(|i| room.get(&(s, i, j)).copied());
            if s == 0 { want.extend(on) } else { from.extend(on) }
        }
    }
    let reach = |shut: &HashSet<usize>| {
        let (mut seen, mut todo) = (HashSet::new(), from.iter().copied().collect::<Vec<_>>());
        while let Some(a) = todo.pop() {
            if seen.insert(a) {
                todo.extend(ways[a].iter().filter(|b| !shut.contains(b)));
            }
        }
        seen
    };
    let mut shut = HashSet::new();
    want = &want & &reach(&shut);
    // Not where anyone is sent for something.
    let sent = plan.b.name.is_some() || city.cellars.iter().any(|c| c.house as u64 == plan.seed);
    for a in reach(&shut).into_iter().filter(|a| !sent && !want.contains(a) && !from.contains(a)).collect::<std::collections::BTreeSet<_>>() {
        shut.insert(a);
        if !want.is_subset(&reach(&shut)) {
            shut.remove(&a);
        }
    }
    for (g, m, d) in &f.gates {
        let Some((a, b)) = sides(g) else { continue };
        let side = d.perp();
        // `perp` of a line along w points to lower i, of one along u to higher j.
        let to_a = if g.1 { -side } else { side };
        match (shut.contains(&a), shut.contains(&b)) {
            (true, true) => {}
            (true, false) => out.props.push(door(id(), "door", *m, -to_a, Latch::Locked)),
            (false, true) => out.props.push(door(id(), "door", *m, to_a, Latch::Locked)),
            _ if kept(0.8, &mut r) => out.props.push(door(id(), "door", *m, side, Latch::Shut)),
            _ => {}
        }
    }
    for &(p, q, l, t, o) in &f.windows {
        let m = p.lerp(q, 0.5);
        if (locked || find(up(m - o * 0.7, plan.y0)).is_some_and(|a| shut.contains(&a))) && city.building_at(m + o * 0.6).is_none() {
            board(out, p, q, l, t, o, r.f());
        }
    }
    #[cfg(test)]
    {
        out.rooms.0 += if locked { 0 } else { reach(&default()).len() };
        out.rooms.1 += if locked { 0 } else { reach(&shut).len() };
        out.rooms.2 += locked as usize;
        out.shut.extend(shut.iter().flat_map(|a| room.iter().filter(move |c| c.1 == a).map(|c| *c.0)));
    }
    shut
}

/// What it is filed under among the solids, apart from the chunks.
fn key(p: &Prop) -> u32 {
    1 << 31 | p.id as u32
}
pub fn fit(solids: &mut Solids, p: &Prop) {
    let PropKind::Door(latch) = p.kind else { return };
    solids.remove_chunk(key(p));
    let (at, half, rot, y0, y1) = (p.leaf().xz(), Vec2::new(WIDE / 2.0 * p.scale, 0.04), yaw_rot(p.yaw), p.pos.y, p.pos.y + 2.1);
    match latch {
        Latch::Locked => solids.add(key(p), Shape::Box { at, half, rot, y0, y1 }),
        Latch::Shut => solids.add(key(p), Shape::Door { at, half, rot, y0, y1 }),
        Latch::Open => {}
    }
}
pub fn unfit(solids: &mut Solids, p: &Prop) {
    if matches!(p.kind, PropKind::Door(_)) {
        solids.remove_chunk(key(p));
    }
}
/// Can it be opened from here?
pub fn stuck(p: &Prop, from: Vec3) -> bool {
    p.kind == PropKind::Door(Latch::Locked) && (from - p.pos).xz().dot(Vec2::new(p.yaw.sin(), p.yaw.cos())) > 0.0
}
/// Open it, or shut it again.
pub fn swing(chunks: &mut Chunks, solids: &mut Solids, id: u64) {
    for p in chunks.every(id) {
        let open = p.kind == PropKind::Door(Latch::Open);
        p.kind = PropKind::Door(if open { Latch::Shut } else { Latch::Open });
        p.yaw += std::f32::consts::FRAC_PI_2 * if open { -1.0 } else { 1.0 };
        fit(solids, p);
    }
}
/// Creatures and people push doors open as they come to them.
pub fn step(g: &mut Game) {
    let Game { chunks, solids, npcs, snd, pl, .. } = g;
    let at = |n: &Npc, p: &Prop| n.hp > 0.0 && n.act != Act::Sleep && n.pos.distance(p.leaf() - Vec3::Y * 1.05) < 0.95;
    let open: Vec<(u64, f32)> = chunks.props.iter().filter(|p| p.kind == PropKind::Door(Latch::Shut) && npcs.iter().any(|n| at(n, p))).map(|p| (p.id, p.pos.distance(pl.pos))).collect();
    for (id, far) in open {
        swing(chunks, solids, id);
        snd.play(Sound::Click, 0.4 / (1.0 + far * 0.2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{HEIGHT, RADIUS, slide};

    /// Nobody gets into a locked house, and no lock elsewhere keeps you from anything on the ground floor.
    #[test]
    fn locks_keep_out_and_nothing_else_does() {
        let (city, blast, cover) = crate::world::make();
        let (mut all, mut into, mut things, mut lost) = (Built::default(), 0, 0, 0);
        let (mut houses, mut whole) = (0, 0);
        for i in (0..city.buildings.len()).step_by(3) {
            let plan = Plan::new(&city, &blast, i);
            let mut b = Built::default();
            plan.near(&city, &blast, &cover, &mut b);
            houses += 1;
            whole += (blast.damage[i].amount < 0.35) as i32;
            all.rooms = (all.rooms.0 + b.rooms.0, all.rooms.1 + b.rooms.1, all.rooms.2 + b.rooms.2);
            if blast.damage[i].amount > 0.35 || plan.b.area < 40.0 {
                continue;
            }
            let locked = b.rooms.2 > 0;
            let mut solids = Solids::default();
            b.shapes.drain(..).for_each(|s| solids.add(1, s));
            solids.harden(&city, 1, b.geo.iter());
            // A house may lean on the next one, which then has the wall between them.
            for k in if locked { 0..plan.b.poly.len() } else { 0..0 } {
                let (p, q) = (plan.b.poly[k], plan.b.poly[(k + 1) % plan.b.poly.len()]);
                let m = (p + q) / 2.0;
                if let Some(next) = [1.0, -1.0].iter().filter_map(|s| city.building_at(m + (q - p).perp().normalize_or_zero() * 0.6 * *s)).find(|n| *n != i) {
                    let mut b = Built::default();
                    Plan::new(&city, &blast, next).near(&city, &blast, &cover, &mut b);
                    b.shapes.drain(..).for_each(|s| solids.add(2, s));
                }
            }
            let mut found = [0, 0];
            // Long steps miss some of the narrow doorways, so before anything is given up for lost it is looked for in shorter ones.
            for fine in [1.0, 2.0] {
                // Once with every door inside unlocked, and once as it is.
                found = [0, 0];
                for (k, bare) in [true, false].into_iter().enumerate() {
                    if bare && locked {
                        continue;
                    }
                    b.props.iter().filter(|_| !bare).for_each(|p| fit(&mut solids, p));
                    let mut todo: Vec<Vec3> = b.doors.iter().map(|(p, o)| *p + *o * 1.2).map(|p| up(p, solids.floor(&city, p, plan.y0 + 0.5))).collect();
                    if todo.is_empty() {
                        continue;
                    }
                    let mut near: Vec<(Vec3, f32)> = b.props.iter().filter(|p| !matches!(p.kind, PropKind::Scenery | PropKind::Door(_)) && (p.pos.y - plan.y0).abs() < 1.5 && inside(&plan.b.poly, p.pos.xz())).map(|p| (p.pos, f32::MAX)).collect();
                    let mut seen = HashSet::new();
                    let mut inside_it = false;
                    while let Some(p) = todo.pop() {
                        if !seen.insert((p * Vec3::new(3.0 * fine, 1.0, 3.0 * fine)).round().as_ivec3()) || edge(&plan.b.poly, p.xz()) > 3.0 && !inside(&plan.b.poly, p.xz()) {
                            continue;
                        }
                        inside_it |= inside(&plan.b.poly, p.xz()) && edge(&plan.b.poly, p.xz()) > 0.5 && (p.y - plan.y0).abs() < 1.0;
                        near.iter_mut().for_each(|n| n.1 = n.1.min(n.0.distance(p)));
                        for d in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                            let q = slide(&city, &solids, p, d * 0.33 / fine, RADIUS, HEIGHT);
                            todo.push(q.with_y(solids.floor(&city, q.xz(), q.y + 0.5)));
                        }
                    }
                    if locked {
                        into += inside_it as i32;
                    } else {
                        found[k] = near.iter().filter(|n| n.1 < 1.9).count();
                        things += (bare && fine == 1.0) as usize * found[k];
                    }
                }
                if found[0] <= found[1] {
                    break;
                }
            }
            lost += found[0].saturating_sub(found[1]);
        }
        println!("{} of {houses} houses locked ({whole} whole); in the rest {} rooms can be got to, {} are left open; {into} locked ones got into; {lost} of {things} things to find were locked away", all.rooms.2, all.rooms.0, all.rooms.1);
        assert!(into == 0 && lost * 20 < things, "{into} {lost}/{things}");
    }
}
