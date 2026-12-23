//! What thirty-one years of people left behind: who holds which streets, the small scenes that
//! show how they lived and died, and the clutter that fills the ground between buildings.
use crate::blast::*;
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::items::*;
use crate::kit::*;
use crate::notes;
use crate::settle;
use crate::world::{CHUNK, Cover, chunk_id};
use crate::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Faction {
    /// Raiders who tax every street around Austurvöllur and Hlemmur.
    Tollmen,
    /// People who moved to the crater to be near it.
    Ember,
    /// Sigrún's people, gardening on the church hill.
    Hill,
    /// Fishers in the beached trawler at Grandi.
    Shore,
}
use Faction::*;
impl Faction {
    pub fn paint(f: Option<Faction>) -> Vec3 {
        match f {
            Some(Tollmen) => Vec3::new(0.36, 0.02, 0.01),
            Some(Ember) => Vec3::new(0.35, 0.42, 0.04),
            Some(Hill) => Vec3::new(0.6, 0.6, 0.55),
            Some(Shore) => Vec3::new(0.05, 0.2, 0.4),
            None => Vec3::splat(0.03),
        }
    }
}
/// Whose ground is this?
pub fn faction(city: &City, blast: &Blast, p: Vec2) -> Option<Faction> {
    let near = |n: &str, r: f32| city.place(n).distance(p) < r + 40.0 * (noise(p / 60.0, 8) - 0.5);
    if near("Hallgrímskirkja", 230.0) {
        Some(Hill)
    } else if p.distance(blast.zero) < 430.0 {
        Some(Ember)
    } else if near("Austurvöllur", 260.0) || near("Hlemmur", 190.0) {
        Some(Tollmen)
    } else if near("Grandi", 330.0) {
        Some(Shore)
    } else {
        None
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    // across a road
    Barricade,
    Pileup,
    // anywhere open
    Camp,
    Graves,
    Garden,
    Shack,
    Checkpoint,
    Shrine,
    Cairn,
    FishRack,
    Containers,
    Wreck,
    Heap,
    LastStand,
    Dump,
    Tower,
    Playground,
    Rocks,
    Laundry,
    Boat,
    /// A street between walls: people's, and raiders'.
    Hamlet,
    Stockade,
    // built onto a house, see settle.rs
    Roost,
    Loft,
    Row,
}
/// Who is at home in a settlement.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Folk {
    Settlers,
    Raiders,
    Nobody,
}
use Spot::*;
impl Spot {
    pub fn radius(self) -> f32 {
        match self {
            Hamlet | Stockade => 11.0,
            Roost | Loft | Row => 5.0,
            Checkpoint | Containers => 7.0,
            Garden | Shrine | Boat => 5.5,
            Barricade | Pileup | Graves | Shack | FishRack | Heap | Tower | Playground | Laundry => 4.5,
            Camp | Wreck | Dump | Rocks => 3.5,
            Cairn | LastStand => 2.0,
        }
    }
}
#[derive(Clone)]
pub struct Placed {
    pub scene: Spot,
    pub p: Vec2,
    pub yaw: f32,
    /// From house to house, for things that block roads.
    pub width: f32,
    /// Half the length of the ground it keeps clear, `width` wide; 0 for everything small.
    pub half: i32,
    pub folk: Folk,
    /// The house it is built onto.
    pub on: usize,
    pub who: Option<Faction>,
    pub id: u64,
}

/// Ground that a settlement keeps clear.
pub struct Kept {
    p: Vec2,
    yaw: f32,
    half: Vec2,
}
impl Kept {
    /// The street where the opening is filmed.
    pub fn stage(church: &crate::landmarks::Church) -> Kept {
        let (p, yaw) = crate::intro::stage(church);
        Kept { p: p - church.axis * 5.0, yaw, half: Vec2::new(4.0, 15.0) }
    }
    pub fn round(p: Vec2, half: f32) -> Kept {
        Kept { p, yaw: 0.0, half: Vec2::splat(half) }
    }
    pub fn covers(&self, p: Vec2, by: f32) -> bool {
        let (s, c) = self.yaw.sin_cos();
        let d = p - self.p;
        Vec2::new(d.x * c - d.y * s, d.x * s + d.y * c).abs().cmplt(self.half + by).all()
    }
}
pub fn kept(scenes: &[Placed]) -> Vec<Kept> {
    scenes.iter().filter(|s| s.half > 0).map(|s| Kept { p: s.p, yaw: s.yaw, half: Vec2::new(s.width / 2.0, s.half as f32) }).collect()
}

/// How far from the middle of a street to look for its houses.
const REACH: f32 = 16.0;
/// Distance to the first house in this direction, and which one, if enough of it stands to build against.
fn front(city: &City, blast: &Blast, p: Vec2, n: Vec2) -> Option<(f32, usize)> {
    let hit = |i: i32| city.building_at(p + n * i as f32 * 0.1);
    let far = (0..=(REACH * 2.0) as i32).map(|i| i * 5).find(|&i| hit(i).is_some())?;
    let i = (far - 4..=far).find(|&i| hit(i).is_some())?;
    hit(i).filter(|&b| blast.damage[b].amount < 0.8).map(|b| (i as f32 * 0.1, b))
}
/// Middle, direction and width of the street here, from house to house.
fn across(city: &City, blast: &Blast, p: Vec2, dir: Vec2) -> Option<(Vec2, f32)> {
    let n = Vec2::new(dir.y, -dir.x); // local +x
    let (l, r) = (front(city, blast, p, -n)?.0, front(city, blast, p, n)?.0);
    Some((p + n * (r - l) / 2.0, l + r))
}
/// A stretch of street with a wall at each end, and the houses along it.
struct Street<'a> {
    at: At<'a>,
    half: i32,
    /// House fronts on the left and right, every metre from `-half` to `half`.
    sides: [Vec<Option<(f32, usize)>>; 2],
}
impl<'a> Street<'a> {
    fn new(city: &'a City, blast: &Blast, p: Vec2, yaw: f32, half: i32) -> Street<'a> {
        let at = At { city, p, yaw, level: None };
        let n = at.xz(1.0, 0.0) - p;
        let sides = [-n, n].map(|n| (-half..=half).map(|z| front(city, blast, at.xz(0.0, z as f32), n)).collect());
        Street { at, half, sides }
    }
    fn shorten(&mut self) {
        self.half -= 1;
        for s in &mut self.sides {
            s.pop();
            s.remove(0);
        }
    }
    fn front(&self, side: usize, z: i32) -> Option<f32> {
        self.sides[side][(z + self.half) as usize].map(|f| f.0)
    }
    /// Can the ends be shut and the gaps between the houses filled?
    fn fits(&self) -> bool {
        let y = |x: f32, z: i32| self.at.city.ground(self.at.xz(x, z as f32));
        let h = self.half;
        (0..2).all(|s| {
            let gap = self.sides[s].split(|f| f.is_some()).map(|g| g.len()).max().unwrap_or(0);
            let built = self.sides[s].iter().flatten().count() as i32;
            // Each end wall needs a flat piece of house to lean on.
            let flat = [-h, h].iter().all(|&e| (0..4).all(|i| matches!((self.front(s, e), self.front(s, e - e.signum() * i)), (Some(a), Some(b)) if (a - b).abs() < 1.0)));
            gap <= 12 && built * 10 >= (h * 2 + 1) * 6 && flat
        }) && (-h..=h).all(|z| (y(-3.0, z) - y(3.0, z)).abs() < 0.8 && (z + 4 > h || (y(0.0, z) - y(0.0, z + 4)).abs() < 0.5))
            && (-7..=7).all(|z| (0..2).all(|s| self.front(s, z).unwrap_or(REACH) > 4.3))
    }
    /// Places to live with the back against a house: across, along, and which side.
    fn berths(&self, city: &City, blast: &Blast) -> Vec<(f32, f32, f32)> {
        let mut houses: Vec<usize> = self.sides.iter().flatten().flatten().map(|f| f.1).collect();
        houses.sort();
        houses.dedup();
        let doors: Vec<Vec2> = houses.iter().flat_map(|&b| Plan::new(city, blast, b).fronts(city)).map(|d| self.at.local(d.0)).collect();
        let fit = |s: usize, z: i32| {
            let f: Option<Vec<f32>> = (z - 2..=z + 2).map(|z| self.front(s, z)).collect();
            let f = f?;
            let (lo, hi) = f.iter().fold((f32::MAX, 0.0f32), |(l, h), &x| (l.min(x), h.max(x)));
            let other = (z - 2..=z + 2).filter_map(|z| self.front(1 - s, z)).fold(REACH, f32::min);
            let side = s as f32 * 2.0 - 1.0;
            let door = doors.iter().any(|d| d.x * side > 0.0 && (d.y - z as f32).abs() < 2.8);
            (hi - lo < 1.2 && lo + other > 6.6 && !door).then_some((side * (lo - 1.95), z as f32, side))
        };
        let (mut all, mut s, mut last) = (vec![], 0, i32::MIN / 2);
        for z in 4 - self.half..=self.half - 4 {
            if z.abs() < 9 || z - last < 5 {
                continue;
            }
            if let Some(b) = fit(s, z).or_else(|| fit(1 - s, z)) {
                (s, last) = (if b.2 > 0.0 { 0 } else { 1 }, z);
                all.push(b);
            }
        }
        all
    }
    /// Shut both ends, with a gate in the far one, and every gap between the houses.
    /// Returns where the gate is.
    fn enclose(&self, k: &mut Kit, style: Wall, words: &[&str]) -> f32 {
        let (h, z) = (self.half, self.half as f32);
        let end = |z: i32| [self.front(0, z), self.front(1, z)].map(|f| f.unwrap_or(REACH) + 0.4);
        let (near, far) = (end(-h), end(h));
        let gate = (far[1] - far[0]) / 2.0;
        k.wall(Vec2::new(-far[0], z), Vec2::new(far[1], z), Some(gate + far[0]), style, words);
        k.wall(Vec2::new(near[1], -z), Vec2::new(-near[0], -z), None, style, words);
        for s in 0..2 {
            let side = s as f32 * 2.0 - 1.0;
            let hits: Vec<(f32, f32, usize)> = (-h..=h).zip(&self.sides[s]).filter_map(|(z, f)| f.map(|(x, b)| (x, z as f32, b))).collect();
            for w in hits.windows(2) {
                let ((x0, z0, a), (x1, z1, b)) = (w[0], w[1]);
                let deep = x0.max(x1) + 0.5;
                let solid = |x: f32, z: f32| k.at.city.building_at(self.at.xz(side * x, z)).is_some();
                // Nothing but house at the back of the gap, nor behind the corners on the way there.
                let shut = (0..=((z1 - z0) * 10.0) as i32).all(|i| solid(deep, z0 + i as f32 * 0.1)) && [(x0, z0), (x1, z1)].iter().all(|&(x, z)| (2..=((deep - x) * 10.0) as i32).all(|i| solid(x + i as f32 * 0.1, z)));
                if a == b && z1 - z0 < 1.5 && (x1 - x0).abs() < 1.5 || shut {
                    continue;
                }
                let (p, q) = (Vec2::new(side * (x0 + 0.4), z0), Vec2::new(side * (x1 + 0.4), z1));
                if s == 0 { k.wall(p, q, None, style, &[]) } else { k.wall(q, p, None, style, &[]) }
            }
        }
        gate
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Wall {
    /// Whatever was lying about, propped up.
    Scrap,
    /// The same with spikes on it.
    Toll,
    /// Too high to climb.
    High,
    /// High, with sharpened timber.
    Fort,
}

/// Decide where every scene goes. Done once at startup.
pub fn plan(city: &City, blast: &Blast, cover: &Cover, keep_off: &dyn Fn(Vec2) -> bool) -> Vec<Placed> {
    let mut r = Rng::new(871);
    let mut all: Vec<Placed> = vec![];
    let mut grid: std::collections::HashMap<IVec2, Vec<usize>> = default();
    let cell = |p: Vec2| (p / 24.0).floor().as_ivec2();
    let mut add = |all: &mut Vec<Placed>, scene: Spot, p: Vec2, yaw: f32, width: f32, half: i32| {
        // Inside somebody's walls there is no room for anything else.
        let by = scene.radius().max(half as f32) + 1.0;
        if kept(all.split_at(all.partition_point(|s| s.half > 0)).0).iter().any(|k| k.covers(p, by)) {
            return false;
        }
        for x in -1..=1 {
            for y in -1..=1 {
                for &i in grid.get(&(cell(p) + IVec2::new(x, y))).into_iter().flatten() {
                    if all[i].p.distance(p) < all[i].scene.radius() + scene.radius() + 0.5 {
                        return false;
                    }
                }
            }
        }
        grid.entry(cell(p)).or_default().push(all.len());
        all.push(Placed { scene, p, yaw, width, half, folk: Folk::Nobody, on: 0, who: faction(city, blast, p), id: (1 << 43) | (all.len() as u64) << 8 });
        true
    };
    for ph in city.phases() {
    cover.see(city, &ph);
    let clear = |p: Vec2, rad: f32| {
        let h = city.ground(p);
        ph.holds(p, 25.0)
            && !keep_off(p)
            && (0..9).all(|i| {
                let q = if i == 8 { p } else { p + Vec2::from_angle(i as f32 * 0.785) * rad };
                city.building_at(q).is_none() && city.water(q).is_none() && (city.ground(q) - h).abs() < rad * 0.28
            })
    };

    // ---- whole settlements wall off a street between its houses, so they choose first
    let mut spots: Vec<(Vec2, Vec2)> = vec![];
    for road in city.roads[ph.roads.clone()].iter().filter(|w| w.w >= 4.5) {
        for s in road.pts.windows(2) {
            let (a, b) = (v(&s[0]), v(&s[1]));
            spots.extend((0..(a.distance(b) / 4.0) as i32).map(|i| (a + (b - a).normalize() * (i as f32 * 4.0 + 2.0), (b - a).normalize())));
        }
    }
    for i in (1..spots.len()).rev() {
        spots.swap(i, r.u() as usize % (i + 1));
    }
    for (i, (p, dir)) in spots.into_iter().enumerate() {
        let who = faction(city, blast, p);
        let s = if i % 3 == 0 && matches!(who, None | Some(Tollmen)) { Stockade } else if who.is_none() || who == Some(Shore) { Hamlet } else { continue };
        if all.iter().any(|o| o.scene == s && o.p.distance(p) < 100.0) || p.distance(blast.zero) < blast.crater_r * 2.0 {
            continue;
        }
        let Some((p, _)) = across(city, blast, p, dir) else { continue };
        let dir = if r.chance(0.5) { dir } else { -dir };
        let yaw = dir.x.atan2(dir.y);
        // The street has to run straight on, not end or turn.
        let open = |q: Vec2| ph.holds(q, 25.0) && cover.at(q).x > 0.3 && !keep_off(q) && city.water(q).is_none() && city.building_at(q).is_none();
        let half = (0..=26).take_while(|&z| open(p + dir * z as f32) && open(p - dir * z as f32)).count() as i32 - 1;
        if half < 14 {
            continue;
        }
        let mut st = Street::new(city, blast, p, yaw, half);
        while st.half >= 14 {
            if st.fits() && st.berths(city, blast).len() >= 2 {
                let wide = st.sides.iter().flatten().flatten().map(|f| f.0).fold(0.0, f32::max) * 2.0;
                if add(&mut all, s, p, yaw, wide, st.half) {
                    all.last_mut().unwrap().folk = if s == Stockade { Folk::Raiders } else if who == Some(Shore) || r.chance(0.6) { Folk::Settlers } else { Folk::Nobody };
                }
                break;
            }
            st.shorten();
        }
    }
    // ---- others built onto a house: on the roof, on new floors where the old ones fell in, or against the wall
    let mut houses: Vec<usize> = ph.buildings.clone().filter(|&i| !city.buildings[i].added).collect();
    for i in (1..houses.len()).rev() {
        houses.swap(i, r.u() as usize % (i + 1));
    }
    for (i, b) in houses.iter().map(|b| (0, *b)).chain(houses.iter().flat_map(|b| [(1, *b), (2, *b), (3, *b)])) {
        let c = city.buildings[b].centre;
        let who = faction(city, blast, c);
        // Roofs with another in reach are rare, so those go first.
        let s = [Roost, Roost, Loft, Row][i];
        if who == Some(Ember) || all.iter().any(|o| o.p.distance(c) < if o.scene == s { 90.0 } else { 42.0 }) {
            continue;
        }
        let place = match s {
            Row => settle::row_at(city, blast, b).map(|(p, yaw, n)| (p, yaw, n as f32 * settle::WIDE + 0.1, 3)),
            _ => settle::Nest::find(city, blast, b, s == Roost).filter(|n| i > 0 || settle::bridge(city, blast, n, b).is_some()).map(|n| (n.ground().0, n.ground().1, 10.0, 2)),
        };
        let Some((p, yaw, wide, half)) = place else { continue };
        if keep_off(p) || keep_off(c) || !ph.holds(p, 25.0) || !add(&mut all, s, p, yaw, wide, half) {
            continue;
        }
        let new = all.last_mut().unwrap();
        new.on = b;
        new.folk = match who {
            Some(Tollmen) => Folk::Raiders,
            Some(_) => Folk::Settlers,
            None => *r.pick(&[Folk::Settlers, Folk::Settlers, Folk::Settlers, Folk::Raiders, Folk::Nobody]),
        };
    }
    // ---- on the roads
    for road in &city.roads[ph.roads.clone()] {
        let pts: Vec<Vec2> = road.pts.iter().map(v).collect();
        let mut wait = r.range(15.0, 90.0);
        for s in pts.windows(2) {
            let (len, dir) = (s[0].distance(s[1]), (s[1] - s[0]).normalize_or_zero());
            let mut t = 0.0;
            while t < len {
                t += 3.0;
                wait -= 3.0;
                let p = s[0] + dir * t;
                if wait > 0.0 || road.w < 4.5 || city.water(p).is_some() || keep_off(p) || city.building_at(p).is_some() || p.distance(blast.zero) < blast.crater_r * 2.0 {
                    continue;
                }
                let toll = faction(city, blast, p) == Some(Tollmen);
                let yaw = dir.x.atan2(dir.y);
                // Anything that shuts a street needs a house at both ends.
                let shut = across(city, blast, p, dir).filter(|s| (6.0..26.0).contains(&s.1) && !keep_off(s.0));
                if shut.is_none() && wait > -30.0 {
                    continue;
                }
                match shut {
                    Some((p, w)) if toll && r.chance(0.7) || r.chance(0.35) => add(&mut all, Barricade, p, yaw, w, 0),
                    Some((p, w)) if !toll && w > 11.0 && r.chance(0.15) => add(&mut all, Checkpoint, p, yaw, w, 0),
                    _ => add(&mut all, Pileup, p, yaw, road.w, 0),
                };
                wait = if toll { r.range(60.0, 110.0) } else { r.range(55.0, 190.0) };
            }
        }
    }
    // ---- a real graveyard fills up first
    let yard = city.place("Hólavallagarður");
    for _ in 0..if ph.first { 220 } else { 0 } {
        let p = yard + Vec2::new(r.range(-75.0, 75.0), r.range(-75.0, 75.0));
        if cover.at(p).z > 0.5 && clear(p, 3.5) {
            add(&mut all, Graves, p, 0.3, 0.0, 0);
        }
    }
    // ---- everywhere else
    for a in &ph.areas {
    let n = (a.size() / CHUNK).ceil().as_ivec2();
    for cx in 0..n.x {
        for cz in 0..n.y {
            let lo = Vec2::new(cx as f32, cz as f32) * CHUNK + a.lo;
            let mut got = 0;
            for _ in 0..40 {
                if got >= 11 {
                    break;
                }
                let p = lo + Vec2::new(r.f(), r.f()) * CHUNK;
                let c = cover.at(p);
                if c.x > 0.35 {
                    continue;
                }
                let (green, near_sea) = (c.z > 0.5, city.ground(p) < 4.5 && (0..8).any(|i| city.water(p + Vec2::from_angle(i as f32 * 0.785) * 45.0) == Some(0.0)));
                let ruin = cover.debris(p);
                let list: &[Spot] = match faction(city, blast, p) {
                    Some(Hill) => &[Garden, Garden, Laundry, Shack, Shack, Cairn, Tower, Graves, Camp, Dump, Rocks],
                    Some(Ember) => &[Shrine, Shrine, Rocks, Rocks, Camp, LastStand, Heap, Wreck, Cairn, Graves],
                    Some(Tollmen) => &[Camp, Shack, Tower, Dump, Dump, Wreck, LastStand, Containers, Heap],
                    Some(Shore) => &[FishRack, FishRack, Boat, Boat, Containers, Containers, Containers, Shack, Dump, Laundry],
                    None if ruin > 0.5 => &[Heap, Heap, Heap, Heap, Dump, LastStand, Camp, Wreck],
                    None if near_sea => &[Boat, FishRack, Rocks, Rocks, Containers, Shack, Dump, Wreck],
                    None if green => &[Graves, Rocks, Rocks, Camp, Playground, Garden, Cairn, LastStand, Wreck],
                    None => &[Wreck, Wreck, Dump, Dump, Heap, Camp, Shack, Garden, Graves, Laundry, LastStand, Containers, Cairn, Playground, Rocks],
                };
                let s = *r.pick(list);
                if clear(p, s.radius()) && add(&mut all, s, p, r.range(0.0, 6.28), 0.0, 0) {
                    got += 1;
                }
            }
        }
    }
    }
    }
    // Houses beside the old edge of the map came later.
    all.retain(|s| city.building_at(s.p).is_none() || s.half > 0);
    all
}

/// Everything needed while building one scene.
pub struct Kit<'a, 'b> {
    pub at: At<'a>,
    pub r: Rng,
    pub out: &'b mut Built,
    pub id: u64,
    pub who: Option<Faction>,
}
impl Kit<'_, '_> {
    /// Model at a local spot; `half` > 0 makes it solid.
    pub fn prop(&mut self, model: &'static str, x: f32, z: f32, turn: f32, kind: PropKind, half: Vec2, h: f32) {
        self.lift(model, x, 0.0, z, turn, kind, half, h, 1.0);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn lift(&mut self, model: &'static str, x: f32, y: f32, z: f32, turn: f32, kind: PropKind, half: Vec2, h: f32, scale: f32) {
        self.id += 1;
        let pos = self.at.g(x, y, z);
        let yaw = self.at.yaw + turn;
        if half.x > 0.0 {
            self.out.shapes.push(Shape::Box { at: pos.xz(), half, rot: yaw_rot(yaw), y0: pos.y - 0.4, y1: pos.y + h });
        }
        self.out.props.push(Prop { id: self.id, model, scale, pos, yaw, kind, usage: ["workshop", "food", "home", "medical"][(self.id % 4) as usize].into() });
    }
    pub fn deco(&mut self, model: &'static str, x: f32, z: f32, turn: f32) {
        self.prop(model, x, z, turn, PropKind::Scenery, Vec2::ZERO, 0.0);
    }
    pub fn mattress(&mut self, x: f32, z: f32) {
        self.prop("mattress", x, z, 0.0, PropKind::Bed, Vec2::ZERO, 0.0);
    }
    pub fn item(&mut self, i: Item, x: f32, y: f32, z: f32) {
        self.id += 1;
        let (pos, yaw) = (self.at.g(x, y + 0.02, z), self.r.range(0.0, 6.28));
        self.out.props.push(item_prop(self.id, i, pos, yaw));
    }
    pub fn note(&mut self, x: f32, y: f32, z: f32) {
        let k = notes::pick(self.who, &mut self.r);
        self.id += 1;
        let pos = self.at.g(x, y + 0.02, z);
        self.out.props.push(Prop { id: self.id, model: "clipboard", scale: 1.0, pos, yaw: self.at.yaw + 0.4, kind: PropKind::Note(k), usage: String::new() });
    }
    pub fn junk(&mut self, n: u32, rad: f32) {
        const J: [&str; 9] = ["trash_bag", "cardboard_box", "plastic_crate", "plastic_jerrycan", "wheel_rim", "tyre", "cement_bag", "bucket", "trash_bag"];
        for _ in 0..n {
            let q = Vec2::from_angle(self.r.range(0.0, 6.28)) * self.r.range(0.3, rad);
            let m = *self.r.pick(&J);
            let y = match m {
                "wheel_rim" => 0.2,
                "tyre" => 0.3,
                _ => 0.0,
            };
            let t = self.r.range(0.0, 6.28);
            self.lift(m, q.x, y, q.y, t, PropKind::Scenery, Vec2::ZERO, 0.0, 1.0);
        }
    }
    /// Box in the local frame, following the ground; solid.
    pub fn solid(&mut self, m: Mat, c: [f32; 3], h: [f32; 3], turn: f32, col: Vec3) {
        let p = self.at.g(c[0], c[1], c[2]);
        self.out.solid(m, p, h.into(), self.at.yaw + turn, col);
    }
    pub fn bar(&mut self, m: Mat, a: [f32; 3], b: [f32; 3], r: f32, col: Vec3) {
        let (a, b) = (self.at.g(a[0], a[1], a[2]), self.at.g(b[0], b[1], b[2]));
        self.out.g(m).bar(a, b, r, col);
    }
    /// Loose cloth or tarpaulin between four local points.
    pub fn sheet(&mut self, q: [[f32; 3]; 4], col: Vec3) {
        let q = q.map(|a| self.at.g(a[0], a[1], a[2]));
        self.out.g(Mat::Paint).face(q[0], q[1], q[2], q[3], col);
    }
    /// Tyre lying flat, holding something down.
    pub fn lay_tyre(&mut self, c: Vec3) {
        for i in 0..9 {
            let a = |i: i32| c + up(Vec2::from_angle(i as f32 * 0.698) * 0.24, 0.0);
            self.out.g(Mat::Paint).bar(a(i), a(i + 1), 0.09, Vec3::splat(0.03));
        }
    }
    /// Fire ring; lit ones glow and light their surroundings.
    pub fn fire(&mut self, x: f32, z: f32, lit: bool) {
        self.lift("fire_pit", x, 0.12, z, 0.3, PropKind::Scenery, Vec2::ZERO, 0.0, 0.8);
        let c = self.at.g(x, 0.1, z);
        for _ in 0..5 {
            let a = self.r.range(0.0, 6.28);
            let d = up(Vec2::from_angle(a) * 0.3, 0.0);
            self.out.g(Mat::Planks).bar(c + d, c - d * 0.3 + Vec3::Y * self.r.range(0.1, 0.3), 0.035, Vec3::splat(0.05));
        }
        if lit {
            for i in 0..9 {
                let a = i as f32 * 2.4;
                let d = up(Vec2::from_angle(a) * self.r.range(0.0, 0.26), self.r.range(0.0, 0.08));
                chunk(self.out.g(Mat::Glow), &mut self.r, c + d, Vec3::splat(0.06), Vec3::new(1.0, 0.22, 0.03));
            }
            self.out.lights.push((c + Vec3::Y * 0.7, srgb(1.0, 0.55, 0.22), 60_000.0));
        }
    }
    pub fn candle(&mut self, x: f32, z: f32) {
        let h = self.r.range(0.05, 0.2);
        let c = self.at.g(x, h / 2.0, z);
        self.out.g(Mat::Paint).block(c, Vec3::new(0.03, h / 2.0, 0.03), Quat::IDENTITY, Vec3::new(0.6, 0.55, 0.4));
        self.out.g(Mat::Glow).block(c + Vec3::Y * (h / 2.0 + 0.03), Vec3::new(0.01, 0.03, 0.01), Quat::IDENTITY, Vec3::new(1.0, 0.7, 0.2));
    }
    /// Sheet of scrap standing on edge, with paint on it when somebody owns this street.
    pub fn scrap(&mut self, x: f32, z: f32, w: f32, h: f32, turn: f32, words: Option<&str>) {
        let col = *self.r.pick(&[Vec3::new(0.3, 0.16, 0.1), Vec3::new(0.32, 0.32, 0.3), Vec3::new(0.12, 0.2, 0.22), Vec3::new(0.35, 0.27, 0.14)]);
        let m = *self.r.pick(&[Mat::Iron, Mat::Rust, Mat::Iron, Mat::Planks]);
        self.solid(m, [x, h / 2.0 - 0.15, z], [w / 2.0, h / 2.0 + 0.15, 0.04], turn, col);
        if let Some(t) = words {
            let q = Quat::from_rotation_y(self.at.yaw + turn);
            for s in [1.0, -1.0] {
                let (u, n) = (q * Vec3::X * s, q * Vec3::Z * s);
                let o = self.at.g(x, h - 0.1, z) - u * (w / 2.0 - 0.15) + n * 0.055;
                write(self.out.g(Mat::Paint), &mut self.r, t, o, u, Vec3::Y, 0.24, w - 0.2, Faction::paint(self.who));
            }
        }
    }
    /// Trash wall from `a` to `b` in the local frame, wherever no house is in the way. The outside
    /// is on the left. `gate` is how far along to leave an opening.
    fn wall(&mut self, a: Vec2, b: Vec2, gate: Option<f32>, style: Wall, words: &[&str]) {
        let (len, d) = (a.distance(b), (b - a).normalize_or_zero());
        let turn = (-d.y).atan2(d.x);
        let out = Vec2::new(turn.sin(), turn.cos());
        let open = |s: f32| gate.is_none_or(|g| (s - g).abs() > 1.3) && self.at.city.building_at({ let p = a + d * s; self.at.xz(p.x, p.y) }).is_none();
        let mut runs: Vec<(f32, f32)> = vec![];
        for i in 0..(len * 10.0) as i32 {
            let s = i as f32 * 0.1;
            if open(s + 0.05) {
                match runs.last_mut() {
                    Some(r) if (r.1 - s).abs() < 0.05 => r.1 = s + 0.1,
                    _ => runs.push((s, s + 0.1)),
                }
            }
        }
        let mut sign = !words.is_empty();
        for (s0, s1) in runs {
            let n = ((s1 - s0) / 1.75).ceil();
            let w = (s1 - s0) / n;
            for i in 0..n as i32 {
                let p = a + d * (s0 + (i as f32 + 0.5) * w) + out * self.r.range(-0.12, 0.12);
                let h = match style {
                    Wall::Scrap | Wall::Toll => self.r.range(1.2, 2.3),
                    Wall::High | Wall::Fort => self.r.range(2.4, 3.0),
                };
                let text = (sign && w > 1.4).then(|| *self.r.pick(words));
                sign &= text.is_none();
                self.scrap(p.x, p.y, w + 0.1, h, turn, text);
                let at = |along: f32, y: f32, o: f32| { let q = p + d * along + out * o; [q.x, y, q.y] };
                self.bar(Mat::Planks, at(0.0, 0.0, -1.1), at(0.0, h * 0.8, -0.05), 0.05, Vec3::splat(0.4));
                match style {
                    Wall::Toll => {
                        for _ in 0..2 {
                            let a = self.r.range(-0.6, 0.6) * w.min(1.0);
                            self.bar(Mat::Rust, at(a, 0.3, 0.0), at(a * 1.4, 1.2, 1.2), 0.02, Vec3::splat(0.35));
                        }
                    }
                    Wall::Fort => {
                        for a in [-0.25, 0.25] {
                            let (l, c, h) = (self.r.range(-0.12, 0.12), self.r.range(0.25, 0.42), h + self.r.range(-0.2, 0.3));
                            self.bar(Mat::Planks, at(a * w, -0.4, 0.16), at(a * w + l, h, 0.16), 0.13, Vec3::splat(c));
                            self.bar(Mat::Planks, at(a * w + l, h - 0.05, 0.16), at(a * w + l, h + 0.45, 0.16), 0.05, Vec3::splat(0.4));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    pub fn sandbags(&mut self, x: f32, z: f32, n: i32, rows: i32, turn: f32) {
        let q = Quat::from_rotation_y(turn);
        for j in 0..rows {
            for i in 0..n - (j & 1) {
                let o = q * Vec3::new((i as f32 - (n - 1 - (j & 1)) as f32 / 2.0) * 0.56, 0.0, 0.0);
                let c = self.at.g(x + o.x, 0.1 + j as f32 * 0.19, z + o.z);
                let rot = Quat::from_rotation_y(self.at.yaw + turn + self.r.range(-0.15, 0.15));
                let k = self.r.range(0.8, 1.1);
                let g = self.out.g(Mat::Paint);
                let col = Vec3::new(0.2, 0.17, 0.11) * k;
                g.block(c, Vec3::new(0.26, 0.075, 0.17), rot, col);
                g.block(c, Vec3::new(0.21, 0.105, 0.13), rot, col * 1.05);
            }
        }
        let p = self.at.g(x, 0.0, z);
        self.out.shapes.push(Shape::Box { at: p.xz(), half: Vec2::new(n as f32 * 0.28, 0.2), rot: yaw_rot(self.at.yaw + turn), y0: p.y - 0.4, y1: p.y + rows as f32 * 0.19 });
    }
    pub fn barrier(&mut self, x: f32, z: f32, turn: f32) {
        let a = At { p: self.at.xz(x, z), yaw: self.at.yaw + turn + 1.5708, ..self.at };
        let prof = [(-0.3, -0.2), (0.3, -0.2), (0.3, 0.08), (0.14, 0.3), (0.09, 0.8), (-0.09, 0.8), (-0.14, 0.3), (-0.3, 0.08)].map(|(a, b)| Vec2::new(a, b));
        a.lie(Vec2::new(1.0, 0.3)).turned(Quat::IDENTITY).prism(self.out.g(Mat::Concrete), &prof, 1.0, Vec3::splat(0.5));
        let y = self.at.city.ground(a.p);
        self.out.shapes.push(Shape::Box { at: a.p, half: Vec2::new(1.0, 0.25), rot: yaw_rot(a.yaw), y0: y - 0.5, y1: y + 0.8 });
    }
    pub fn bones(&mut self, x: f32, z: f32, turn: f32, pose: Pose) {
        let a = At { p: self.at.xz(x, z), yaw: self.at.yaw + turn, ..self.at };
        let xf = if pose == Pose::Lying { a.lie(Vec2::new(0.3, 0.8)) } else { a.flat(0.0) };
        skeleton(xf, self.out, &mut self.r, pose);
    }
    pub fn vehicle(&mut self, x: f32, z: f32, turn: f32, kind: Auto) {
        let a = At { p: self.at.xz(x, z), yaw: self.at.yaw + turn, ..self.at };
        if self.at.city.building_at(a.p).is_none() {
            vehicle(a, self.out, &mut self.r, kind);
        }
    }
    pub fn auto(&mut self) -> Auto {
        *self.r.pick(&[Auto::Car, Auto::Car, Auto::Car, Auto::Jeep, Auto::Jeep, Auto::Van])
    }
}

const NONE: Vec2 = Vec2::ZERO;
pub fn cloth(r: &mut Rng) -> Vec3 {
    *r.pick(&[Vec3::new(0.2, 0.05, 0.04), Vec3::new(0.05, 0.1, 0.17), Vec3::new(0.35, 0.33, 0.27), Vec3::new(0.14, 0.15, 0.08), Vec3::new(0.3, 0.2, 0.06)])
}
use PropKind::{Container, Scenery};

pub fn build(s: &Placed, city: &City, blast: &Blast, out: &mut Built) {
    let mut k = Kit { at: At { city, p: s.p, yaw: s.yaw, level: None }, r: Rng::new(s.id), out, id: s.id, who: s.who };
    let k = &mut k;
    let lived_in = s.who.is_some();
    match s.scene {
        Roost | Loft => settle::roost(k, s, blast),
        Row => settle::row(k, s),
        Barricade => {
            // A wall of whatever was lying about, with one gap to be charged at.
            let w = s.width / 2.0;
            let gap = k.r.range(-w * 0.4, w * 0.4);
            let toll = s.who == Some(Tollmen);
            let words: &[&str] = if toll { &["TOLLUR FRAMUNDAN", "BORGIÐ EÐA BLÆÐIÐ", "3 DÓSIR Á MANN", "OKKAR GATA", "SNÚIÐ VIÐ", "HENDUR UPP"] } else { &["LOKAÐ", "VEIKIR INNI", "FARIÐ HRINGINN", "EKKERT VATN", "BANNAÐ INN"] };
            k.wall(Vec2::new(-w - 0.4, 0.0), Vec2::new(w + 0.4, 0.0), Some(gap + w + 0.4), if toll { Wall::Toll } else { Wall::Scrap }, words);
            let (t, z) = (k.auto(), k.r.range(-3.6, -3.0));
            let side = if gap > 0.0 { -1.0 } else { 1.0 };
            if s.width > 10.0 {
                k.vehicle(side * w * 0.45, z, 1.4, t);
            }
            for i in 0..5 {
                k.lift("tyre", gap + side * 1.9, 0.1 + 0.0 * i as f32, 1.0 + i as f32 * 0.55, i as f32, Scenery, NONE, 0.0, 1.0);
            }
            k.prop("barrel", gap - side * 1.8, -1.4, 0.4, Scenery, Vec2::splat(0.28), 0.87);
            if toll {
                // something to remember them by
                let gx = gap + side * 1.7;
                k.bar(Mat::Rust, [gx, 0.0, 0.4], [gx, 3.4, 0.4], 0.05, Vec3::splat(0.4));
                k.sheet([[gx, 2.3, 0.4], [gx + side * 1.1, 2.2, 0.5], [gx + side * 1.0, 3.2, 0.3], [gx, 3.3, 0.4]], Faction::paint(s.who));
                k.bones(gap - side * 1.6, 1.2, 2.0, Pose::Sitting);
                k.prop("plastic_chair", gap - side * 2.6, -2.2, 2.6, Scenery, NONE, 0.0);
                k.fire(gap - side * 1.6, -3.2, true);
            }
        }
        Pileup => {
            for i in 0..2 + k.r.u() % 3 {
                let kind = if s.width > 6.5 && k.r.chance(0.2) { *k.r.pick(&[Auto::Bus, Auto::Truck]) } else { k.auto() };
                let (x, z, t) = (k.r.range(-0.5, 0.5) * (s.width - 1.5), i as f32 * 5.6 - 5.0 + k.r.range(-0.8, 0.8), if k.r.chance(0.5) { 0.0 } else { 3.14 } + k.r.range(-0.5, 0.5));
                k.vehicle(x, z, t, kind);
                if k.r.chance(0.4) {
                    k.deco("suitcase", x + 1.6, z + 0.5, t);
                }
            }
            if k.r.chance(0.35) {
                let x = s.width / 2.0 + 0.6;
                k.bones(x, 1.0, 0.5, Pose::Lying);
                k.bones(x + 0.6, 1.3, 0.2, Pose::Curled);
            }
            k.junk(3, 5.0);
        }
        Camp => {
            let lit = lived_in || k.r.chance(0.25);
            k.fire(0.0, 0.0, lit);
            let c = cloth(&mut k.r);
            // ridge tent
            for z in [1.7, 3.7] {
                k.bar(Mat::Planks, [-1.05, 0.0, z], [0.0, 1.45, z], 0.03, Vec3::splat(0.4));
                k.bar(Mat::Planks, [1.05, 0.0, z], [0.0, 1.45, z], 0.03, Vec3::splat(0.4));
            }
            k.sheet([[-1.1, 0.02, 1.6], [-1.1, 0.02, 3.8], [0.0, 1.46, 3.8], [0.0, 1.46, 1.6]], c);
            if k.r.chance(0.7) {
                k.sheet([[1.1, 0.02, 3.8], [1.1, 0.02, 1.6], [0.0, 1.46, 1.6], [0.0, 1.46, 3.8]], c * 0.9);
            }
            k.mattress(0.0, 2.7);
            k.prop("plastic_chair", -1.5, -0.6, 1.1, Scenery, NONE, 0.0);
            k.prop("crate", 1.6, 0.3, 0.7, Container, Vec2::new(0.41, 0.21), 0.34);
            k.item(Item::TinCan, 0.8, 0.0, -0.7);
            if k.r.chance(0.5) {
                k.item(Item::CannedFish, 0.9, 0.0, 0.8);
            }
            if k.r.chance(0.35) {
                k.note(-0.9, 0.0, 0.9);
            }
            if !lit && k.r.chance(0.5) {
                k.bones(0.0, 2.6, 3.14, Pose::Curled);
            }
            k.junk(3, 3.4);
        }
        Graves => {
            let old = city.place("Hólavallagarður").distance(s.p) < 110.0;
            for i in 0..3 {
                for j in 0..2 {
                    if k.r.chance(0.2) {
                        continue;
                    }
                    let (x, z) = (i as f32 * 1.7 - 1.7, j as f32 * 3.0 - 1.5);
                    let c = k.at.g(x, 0.02, z);
                    boulder(k.out.g(Mat::Paint), &mut k.r, c, Vec3::new(0.5, 0.26, 1.1), Vec3::new(0.085, 0.07, 0.05));
                    let t = k.r.range(-0.12, 0.12);
                    if old && k.r.chance(0.7) {
                        let h = k.r.range(0.4, 0.8);
                        k.solid(Mat::Concrete, [x, h * 0.8, z - 1.25], [0.3, h, 0.08], t, Vec3::splat(0.4));
                    } else if k.r.chance(0.75) {
                        k.bar(Mat::Planks, [x, -0.1, z - 1.2], [x + t, 1.05, z - 1.2], 0.035, Vec3::splat(0.45));
                        k.bar(Mat::Planks, [x - 0.3 + t, 0.75, z - 1.16], [x + 0.3 + t, 0.75 + t, z - 1.16], 0.03, Vec3::splat(0.45));
                    } else {
                        for n in 0..3 {
                            let c = k.at.g(x, 0.1 + n as f32 * 0.14, z - 1.2);
                            chunk(k.out.g(Mat::Concrete), &mut k.r, c, Vec3::new(0.2, 0.1, 0.16) * (1.0 - n as f32 * 0.2), Vec3::splat(0.25));
                        }
                    }
                }
            }
            if !old {
                k.lift("spade", 2.3, 0.45, 1.2, 0.5, Scenery, NONE, 0.0, 1.0);
                if k.r.chance(0.3) {
                    // the one who dug them
                    k.bones(2.9, 0.6, -1.2, Pose::Sitting);
                    k.note(2.3, 0.0, 0.2);
                }
            }
        }
        Garden => {
            let tended = s.who == Some(Hill);
            for i in 0..3 {
                let x = i as f32 * 2.1 - 2.1;
                k.solid(Mat::Planks, [x, 0.12, 0.0], [0.65, 0.16, 2.3], 0.0, Vec3::splat(0.4));
                let c = k.at.g(x, 0.29, 0.0);
                k.out.g(Mat::Paint).block(c, Vec3::new(0.58, 0.02, 2.22), yaw(s.yaw), Vec3::new(0.05, 0.035, 0.022));
                for j in 0..14 {
                    let (px, pz) = (x + if j % 2 == 0 { -0.3 } else { 0.3 }, (j / 2) as f32 * 0.62 - 1.9);
                    if !tended && k.r.chance(0.6) {
                        continue;
                    }
                    let base = k.at.g(px, 0.3, pz);
                    let col = if tended { Vec3::new(0.07, 0.17, 0.03) } else { Vec3::new(0.2, 0.15, 0.06) };
                    for n in 0..6 {
                        let d = Vec2::from_angle(n as f32 * 1.05 + j as f32);
                        k.out.small(Mat::Paint).blade(base, base + up(d * 0.16, 0.2), base + up(d.rotate(Vec2::from_angle(0.7)) * 0.13, 0.12), col * k.r.range(0.7, 1.2));
                    }
                }
            }
            // scarecrow in a hard hat, and rain barrels
            k.bar(Mat::Planks, [0.0, 0.0, 3.2], [0.0, 1.8, 3.2], 0.03, Vec3::splat(0.4));
            k.bar(Mat::Planks, [-0.6, 1.3, 3.2], [0.6, 1.35, 3.2], 0.025, Vec3::splat(0.4));
            let c = cloth(&mut k.r);
            k.sheet([[-0.55, 0.6, 3.24], [0.55, 0.6, 3.24], [0.6, 1.38, 3.24], [-0.6, 1.33, 3.24]], c);
            let h = k.at.g(0.0, 1.9, 3.2);
            boulder(k.out.g(Mat::Paint), &mut k.r, h, Vec3::new(0.16, 0.18, 0.16), Vec3::new(0.35, 0.3, 0.2));
            k.prop("barrel", 3.6, -1.5, 0.0, Scenery, Vec2::splat(0.28), 0.87);
            k.deco("bucket", 3.5, -0.6, 0.0);
            k.deco("compost_bag", -3.7, 1.2, 0.7);
            k.lift("spade", -3.4, 0.45, 0.2, 0.2, Scenery, NONE, 0.0, 1.0);
            if tended {
                k.prop("planter", -3.6, -1.6, 1.57, Scenery, Vec2::new(0.46, 0.21), 0.42);
                k.deco("gnome", 3.4, 2.4, -2.4);
            }
        }
        Shack => {
            let words = match s.who {
                Some(Hill) => "BANKIÐ FYRST",
                Some(Tollmen) => "OKKAR",
                Some(Shore) => "FISKUR FYRIR MÁLM",
                _ => *k.r.pick(&["HEIMA", "EKKERT EFTIR", "FARIÐ BURT", "JÓN + RÓSA"]),
            };
            shack(k, words, lived_in);
            k.junk(4, 4.2);
        }
        Hamlet => {
            // A few families got through the first winters here. In some streets, not the last one.
            let home = s.folk == Folk::Settlers;
            let end = if home { 3 } else { k.r.u() % 3 };
            let street = Street::new(city, blast, s.p, s.yaw, s.half);
            street.enclose(k, Wall::High, &["LOKAÐ", "VEIKIR INNI", "BANKIÐ FYRST"]);
            for (i, (x, z, side)) in street.berths(city, blast).into_iter().enumerate() {
                k.at = At { p: street.at.xz(x, z), yaw: s.yaw - side * std::f32::consts::FRAC_PI_2, ..street.at };
                let words = match (end, i) {
                    (0, 0) => "VEIK",
                    (0, 1) => "EKKI KOMA INN",
                    (1, 1) => "VIÐ BORGUÐUM",
                    (2, 0) => "FARIN Í SKROT",
                    (2, 2) => "TÓKUM GEITINA",
                    _ => *k.r.pick(&["ANNA", "JÓN + RÓSA", "HEIMA", "ÞURRKIÐ AF YKKUR"]),
                };
                shack(k, words, home);
            }
            k.at = street.at;
            k.fire(0.0, 0.0, home);
            for (x, z, t) in [(1.6, 0.3, -1.8), (-1.2, 1.2, 2.4), (0.1, -1.7, 0.0)] {
                k.prop("plastic_chair", x, z, t, Scenery, NONE, 0.0);
            }
            // a line from roof to roof, with the washing still on it
            k.bar(Mat::Rust, [-3.0, 2.3, 4.4], [3.4, 2.2, 4.0], 0.01, Vec3::splat(0.2));
            for i in 0..5 {
                let (x, c) = (i as f32 * 1.1 - 2.4, cloth(&mut k.r));
                k.sheet([[x, 1.3, 4.35], [x + 0.6, 1.25, 4.3], [x + 0.6, 2.25, 4.2], [x, 2.27, 4.25]], c);
            }
            match end {
                0 => {
                    // buried in order, until nobody was left to dig
                    for i in 0..4 {
                        let c = k.at.g(i as f32 * 1.2 - 1.8, 0.02, -4.6);
                        boulder(k.out.g(Mat::Paint), &mut k.r, c, Vec3::new(0.42, 0.24, 0.95), Vec3::new(0.085, 0.07, 0.05));
                        let x = i as f32 * 1.2 - 1.8;
                        k.bar(Mat::Planks, [x, 0.0, -5.7], [x, 0.95, -5.7], 0.03, Vec3::splat(0.45));
                        k.bar(Mat::Planks, [x - 0.26, 0.7, -5.68], [x + 0.26, 0.7, -5.68], 0.03, Vec3::splat(0.45));
                    }
                    k.bones(3.2, -4.4, 0.2, Pose::Lying);
                    k.prop("spade", 3.9, -4.2, 0.4, Scenery, NONE, 0.0);
                }
                1 => {
                    // visited by the Tollmen
                    for (x, z, t, pose) in [(2.4, 1.9, 0.6, Pose::Lying), (-2.6, -0.8, 2.2, Pose::Lying), (-3.0, 0.1, 1.0, Pose::Curled), (0.6, 3.0, 3.0, Pose::Lying)] {
                        k.bones(x, z, t, pose);
                    }
                    k.scrap(0.0, -4.4, 2.6, 1.9, 0.0, Some("3 DÓSIR VANTAR"));
                    k.prop("ammo_box", 1.4, -2.6, 0.3, Container, NONE, 0.0);
                }
                3 => {
                    for (x, z) in [(1.4, 1.6), (-1.7, 0.2), (0.6, -2.2), (0.8, 8.0)] {
                        let p = k.at.g(x, 0.05, z);
                        k.out.people.push(p);
                    }
                    for x in [-1.2, 0.4] {
                        k.prop("planter", x, -4.6, 0.0, Scenery, Vec2::new(0.46, 0.21), 0.42);
                    }
                }
                _ => {
                    // packed and gone
                    for (x, z) in [(3.0, 1.6), (3.5, 1.0), (-2.9, -1.4)] {
                        k.deco("suitcase", x, z, x);
                    }
                    k.prop("hand_truck", -3.0, 1.0, 0.7, Scenery, NONE, 0.0);
                }
            }
            k.note(0.9, 0.0, 0.9);
            k.junk(6, 3.8);
            k.prop("workbench", -3.4, 3.2, 2.3, PropKind::Bench, Vec2::new(0.66, 0.38), 0.96);
        }
        Stockade => {
            // Raiders' fort: a street shut with sharpened timber and car doors, round a fire.
            let street = Street::new(city, blast, s.p, s.yaw, s.half);
            let gate = street.enclose(k, Wall::Fort, &["OKKAR"]);
            let z = s.half as f32 + 0.8;
            for side in [-1.0, 1.0] {
                // what is left of people who did not pay
                let x = gate + side * 2.0;
                k.bar(Mat::Rust, [x, 0.0, z], [x, 2.3, z], 0.04, Vec3::splat(0.35));
                let c = k.at.g(x, 2.4, z);
                chunk(k.out.g(Mat::Paint), &mut k.r, c, Vec3::new(0.09, 0.12, 0.11), Vec3::new(0.5, 0.45, 0.34));
                k.sheet([[x, 1.2, z], [x + side * 0.9, 1.1, z + 0.1], [x + side * 0.8, 2.0, z - 0.1], [x, 2.1, z]], Faction::paint(Some(Tollmen)));
            }
            k.fire(0.0, 0.0, true);
            for (i, (x, z, side)) in street.berths(city, blast).into_iter().enumerate() {
                k.at = At { p: street.at.xz(x, z), yaw: s.yaw - side * std::f32::consts::FRAC_PI_2, ..street.at };
                let c = cloth(&mut k.r);
                // lean-to of canvas against the house
                k.sheet([[-1.2, 0.05, -1.6], [1.2, 0.05, -1.6], [1.2, 1.7, -0.1], [-1.2, 1.7, -0.1]], c);
                k.bar(Mat::Planks, [-1.2, 0.0, -0.1], [-1.2, 1.75, -0.1], 0.04, Vec3::splat(0.4));
                k.bar(Mat::Planks, [1.2, 0.0, -0.1], [1.2, 1.75, -0.1], 0.04, Vec3::splat(0.4));
                if i == 1 {
                    k.prop("military_crate", 0.0, -0.8, 0.0, Container, Vec2::new(0.35, 0.25), 0.4);
                }
            }
            k.at = street.at;
            k.prop("ammo_box", 1.8, 1.4, 0.4, Container, NONE, 0.0);
            k.prop("tool_chest", 3.7, 2.6, -1.5, Container, Vec2::new(0.4, 0.25), 0.9);
            k.prop("sofa", -1.9, 0.6, 1.6, Scenery, Vec2::new(0.9, 0.4), 0.7);
            k.note(-1.2, 0.0, 1.6);
            k.bones(-3.4, 3.0, 0.5, Pose::Sitting);
            k.junk(7, 3.8);
            k.prop("workbench", -3.5, -1.6, 1.3, PropKind::Bench, Vec2::new(0.66, 0.38), 0.96);
        }
        Checkpoint => {
            // The first week: someone in uniform tried to hold a line here.
            // Concrete from house to house, with one way through.
            for side in [-1.0, 1.0] {
                let n = ((s.width / 2.0 - 0.9) / 2.05) as i32;
                for i in 0..n {
                    let (z, t) = (k.r.range(-0.15, 0.15), k.r.range(-0.08, 0.08));
                    k.barrier(side * (s.width / 2.0 - 1.0 - i as f32 * 2.05), z, t);
                }
            }
            k.barrier(0.4, 3.0, 0.2);
            k.sandbags(-3.0, -2.4, 5, 5, 0.0);
            k.sandbags(-4.5, -3.4, 4, 4, 1.57);
            k.vehicle(3.6, -3.8, 1.2, Auto::Truck);
            // field tent, half down
            let c = Vec3::new(0.12, 0.14, 0.08);
            for (x, z, h) in [(-3.5, 3.0, 2.2), (-0.8, 3.0, 0.9), (-3.5, 5.6, 2.1), (-0.8, 5.6, 2.0)] {
                k.bar(Mat::Rust, [x, 0.0, z], [x, h, z], 0.03, Vec3::splat(0.4));
            }
            k.sheet([[-3.6, 2.2, 2.9], [-0.7, 0.9, 2.9], [-0.7, 2.0, 5.7], [-3.6, 2.1, 5.7]], c);
            k.sheet([[-3.6, 0.1, 5.7], [-0.7, 0.1, 5.7], [-0.7, 2.0, 5.7], [-3.6, 2.1, 5.7]], c * 0.8);
            k.prop("bed", -2.2, 5.1, 0.0, PropKind::Bed, Vec2::new(0.95, 0.4), 0.5);
            k.bones(-2.2, 4.0, 1.4, Pose::Lying);
            k.prop("military_crate", -3.0, 3.6, 0.2, Container, Vec2::new(0.35, 0.25), 0.4);
            k.prop("med_kit", -1.4, 3.9, 0.2, Scenery, NONE, 0.0);
            k.deco("generator", 0.6, 5.0, 0.6);
            k.item(Item::PistolAmmo, -3.2, 0.0, -3.2);
            k.item(Item::MedKit, -2.4, 0.0, 3.4);
            k.bones(-3.4, -3.1, 3.0, Pose::Sitting);
            k.scrap(1.6, 0.6, 2.4, 1.5, 0.1, Some("QUARANTINE LINE - NO ONE PASSES"));
            k.note(-2.7, 0.0, -3.0);
        }
        Shrine => {
            // Níðstöng: the old scorn-pole, a horse's head on a stake, turned to face the crater.
            let to = blast.zero - s.p;
            let face = to.x.atan2(to.y) - s.yaw;
            k.bar(Mat::Planks, [0.0, -0.2, 0.0], [0.05, 2.5, 0.0], 0.05, Vec3::splat(0.35));
            k.lift("horse_head", 0.05, 2.45, 0.0, face, Scenery, NONE, 0.0, 1.7);
            for i in 0..9 {
                let a = i as f32 * 0.698;
                let (x, z) = (a.cos() * 3.4, a.sin() * 3.4);
                let h = k.r.range(0.5, 1.3);
                let c = k.at.g(x, h * 0.7, z);
                boulder(k.out.g(Mat::Concrete), &mut k.r, c, Vec3::new(0.32, h, 0.28), Vec3::splat(0.13));
                k.out.shapes.push(Shape::Box { at: c.xz(), half: Vec2::splat(0.24), rot: Vec2::X, y0: c.y - 1.5, y1: c.y + h * 0.9 });
                let n = Vec3::new(-(k.at.xz(x, z) - s.p).x, 0.0, -(k.at.xz(x, z) - s.p).y).normalize();
                let u = Vec3::Y.cross(n);
                let rune = *k.r.pick(&["ᛉ", "ᚦ", "ᛟ", "ᚺ"]);
                write(k.out.g(Mat::Glow), &mut k.r, rune, c + n * 0.36 + Vec3::Y * 0.35 - u * 0.1, u, Vec3::Y, 0.32, 9.0, Vec3::new(0.45, 0.8, 0.08));
                k.candle(x * 0.82, z * 0.82);
                k.candle(x * 0.7 + 0.1, z * 0.74);
            }
            for (x, z) in [(0.7, 0.5), (-0.6, 0.6), (0.0, -0.8)] {
                k.candle(x, z);
            }
            k.prop("rad_barrel", 1.0, -0.6, 0.0, PropKind::RadBarrel, Vec2::splat(0.32), 0.93);
            let g = k.at.g(0.5, 1.2, 0.2);
            k.out.lights.push((g, srgb(0.6, 1.0, 0.25), 45_000.0));
            for i in 0..3 {
                let a = 0.6 + i as f32 * 2.0;
                k.bones(a.cos() * 2.2, a.sin() * 2.2, 1.57 - a + 3.14, Pose::Curled);
            }
            k.item(Item::RadFlush, -0.4, 0.0, -0.5);
            k.note(0.3, 0.0, 0.9);
        }
        Cairn => {
            // Varða: travellers have marked safe ways with these for a thousand years.
            for i in 0..16 {
                let t = i as f32 / 16.0;
                let d = Vec2::from_angle(i as f32 * 2.4) * 0.42 * (1.0 - t);
                let c = k.at.g(d.x, t * 1.35, d.y);
                chunk(k.out.g(Mat::Concrete), &mut k.r, c, Vec3::new(0.26, 0.13, 0.22) * (1.15 - t * 0.6), Vec3::splat(0.17));
            }
            let p = k.at.g(0.0, 0.6, 0.0);
            k.out.shapes.push(Shape::Box { at: p.xz(), half: Vec2::splat(0.4), rot: Vec2::X, y0: p.y - 1.0, y1: p.y + 0.7 });
            k.bar(Mat::Planks, [0.0, 1.0, 0.0], [0.1, 2.6, 0.0], 0.025, Vec3::splat(0.5));
            k.sheet([[0.1, 2.1, 0.0], [0.8, 2.0, 0.1], [0.75, 2.4, -0.05], [0.1, 2.5, 0.0]], Vec3::new(0.45, 0.2, 0.03));
            if k.r.chance(0.5) {
                k.item(Item::Rations, 0.6, 0.0, 0.3);
            }
        }
        FishRack => {
            // Hjallur: stockfish drying in the wind.
            for x in [-2.4, 0.0, 2.4] {
                for s in [-1.0, 1.0] {
                    k.bar(Mat::Planks, [x, 0.0, s * 1.1], [x, 2.3, -s * 0.1], 0.045, Vec3::splat(0.42));
                }
            }
            for (y, z) in [(2.2, 0.0), (1.45, 0.42), (1.45, -0.42)] {
                k.bar(Mat::Planks, [-2.7, y, z], [2.7, y, z], 0.03, Vec3::splat(0.42));
                for i in 0..13 {
                    if k.r.chance(if s.who == Some(Shore) { 0.1 } else { 0.7 }) {
                        continue;
                    }
                    let (x, l) = (i as f32 * 0.4 - 2.4, k.r.range(0.4, 0.62));
                    let c = Vec3::new(0.38, 0.32, 0.2) * k.r.range(0.7, 1.1);
                    k.sheet([[x, y - l, z], [x + 0.06, y - l + 0.02, z + 0.05], [x + 0.11, y - 0.12, z], [x + 0.03, y, z]], c);
                    k.sheet([[x - 0.05, y - l - 0.05, z], [x + 0.1, y - l - 0.05, z], [x + 0.04, y - l + 0.08, z], [x, y - l + 0.08, z]], c);
                }
            }
            k.prop("barrel", 3.3, 0.8, 0.0, Scenery, Vec2::splat(0.28), 0.87);
            k.prop("plastic_crate", 3.2, -0.3, 0.3, Scenery, NONE, 0.0);
            k.item(Item::CannedFish, 3.2, 0.26, -0.3);
            k.deco("bucket", -3.2, 0.6, 0.0);
        }
        Containers => {
            let open = k.r.chance(0.6);
            let a = At { p: k.at.xz(-1.5, 0.0), ..k.at };
            container(a, k.out, &mut k.r, 0.0, open);
            let b = At { p: k.at.xz(1.6, 0.6), yaw: s.yaw + 0.08, ..k.at };
            container(b, k.out, &mut k.r, 0.0, false);
            if k.r.chance(0.5) {
                let c = At { p: k.at.xz(0.3, -0.4), yaw: s.yaw + 0.25, ..k.at };
                container(c, k.out, &mut k.r, 2.62, false);
            }
            if open {
                k.prop("bed", -1.95, -1.6, 1.57, PropKind::Bed, Vec2::new(0.95, 0.4), 0.5);
                k.prop("military_crate", -1.0, -2.4, 0.0, Container, Vec2::new(0.35, 0.25), 0.4);
                k.prop("tool_chest", -0.7, -0.9, -1.57, Container, Vec2::new(0.36, 0.18), 0.4);
                if k.r.chance(0.5) {
                    k.bones(-1.5, -0.4, 0.0, Pose::Sitting);
                    k.note(-1.1, 0.08, 0.3);
                }
            }
            k.junk(4, 6.0);
        }
        Wreck => {
            let a = if k.r.chance(0.12) { Auto::Truck } else { k.auto() };
            k.vehicle(0.0, 0.0, 0.0, a);
            if k.r.chance(0.3) {
                k.prop("tool_chest", 1.7, 1.0, 1.2, Container, Vec2::new(0.36, 0.18), 0.4);
            }
            k.junk(2, 3.2);
        }
        Heap => {
            let (rad, h) = (k.r.range(2.0, 3.8), k.r.range(0.7, 1.7));
            heap(city, k.out, &mut k.r, s.p, rad, h, Vec3::splat(0.45));
            if k.r.chance(0.25) {
                k.item(*Rng::new(s.id).pick(&[Item::Wrench, Item::Drill, Item::CircuitBoard, Item::Jerrycan]), rad + 0.3, 0.0, 0.0);
            }
        }
        LastStand => {
            let (a, b) = *k.r.pick(&[(Pose::Lying, Pose::Curled), (Pose::Sitting, Pose::Sitting), (Pose::Curled, Pose::Curled)]);
            k.bones(0.0, 0.0, 0.0, a);
            if k.r.chance(0.6) {
                k.bones(0.55, 0.1, -0.2, b);
            }
            let i = *k.r.pick(&[Item::MedKit, Item::PistolAmmo, Item::Camera, Item::CassettePlayer, Item::RubberDuck, Item::Rations]);
            k.item(i, -0.6, 0.0, 0.4);
            k.deco("suitcase", 1.1, -0.5, 0.8);
            if k.r.chance(0.45) {
                k.note(-0.5, 0.0, -0.3);
            }
        }
        Dump => {
            k.junk(13, 2.6);
            k.prop("utility_box", 1.8, -1.6, 0.3, Scenery, Vec2::new(0.26, 0.2), 1.12);
            k.deco("hand_truck", -2.0, 0.6, 1.0);
            if k.r.chance(0.5) {
                k.prop("television", 0.6, 1.8, 2.0, Scenery, NONE, 0.0);
            }
            if k.r.chance(0.4) {
                k.deco("wheelchair", -1.6, -1.8, 2.4);
            }
            k.prop("bin", 0.0, 0.0, 0.4, Container, Vec2::new(0.31, 0.28), 0.9);
            let i = loot_item("workshop", &mut k.r);
            k.item(i, 1.2, 0.0, 0.8);
        }
        Tower => {
            // watchtower from scaffold pipe
            let h = 5.2;
            for x in [-1.1, 1.1] {
                for z in [-1.1, 1.1] {
                    k.solid(Mat::Rust, [x, h / 2.0 - 0.2, z], [0.05, h / 2.0 + 0.6, 0.05], 0.0, Vec3::splat(0.4));
                    for y in [0.2, 2.4] {
                        k.bar(Mat::Rust, [x, y, z], [-x, y + 2.1, z], 0.025, Vec3::splat(0.35));
                        k.bar(Mat::Rust, [x, y, z], [x, y + 2.1, -z], 0.025, Vec3::splat(0.35));
                    }
                }
            }
            let c = k.at.g(0.0, h, 0.0);
            let q = yaw(s.yaw);
            k.out.g(Mat::Planks).block(c, Vec3::new(1.4, 0.05, 1.4), q, Vec3::splat(0.4));
            for (x, z, w, d) in [(-1.35, 0.0, 0.03, 1.4), (1.35, 0.0, 0.03, 1.4), (0.0, 1.35, 1.4, 0.03)] {
                k.out.g(Mat::Iron).block(c + q * Vec3::new(x, 0.5, z), Vec3::new(w, 0.45, d), q, Vec3::new(0.3, 0.2, 0.14));
            }
            k.out.g(Mat::Iron).block(c + Vec3::Y * 2.1, Vec3::new(1.6, 0.03, 1.6), q * Quat::from_rotation_x(0.12), Vec3::new(0.28, 0.16, 0.1));
            for i in 0..14 {
                k.bar(Mat::Rust, [-0.25, i as f32 * 0.38, -1.25], [0.25, i as f32 * 0.38, -1.25], 0.015, Vec3::splat(0.4));
            }
            let p = Faction::paint(s.who);
            let f = |x: f32, y: f32| c + q * Vec3::new(1.2 + x, 2.1 + y, 1.2);
            k.out.g(Mat::Rust).bar(f(0.0, 0.0), f(0.0, 1.8), 0.02, Vec3::splat(0.4));
            k.out.g(Mat::Paint).face(f(0.0, 0.9), f(1.0, 0.8), f(0.95, 1.6), f(0.0, 1.75), p);
            k.sandbags(0.0, 2.2, 4, 4, 0.0);
            k.junk(2, 3.5);
        }
        Playground => {
            let c = Vec3::new(0.35, 0.12, 0.05);
            for x in [-1.8, 1.8] {
                for z in [-0.9, 0.9] {
                    k.bar(Mat::Rust, [x, 0.0, z], [x, 2.3, 0.0], 0.04, c);
                }
            }
            k.bar(Mat::Rust, [-1.8, 2.3, 0.0], [1.8, 2.3, 0.0], 0.04, c);
            for (x, broke) in [(-0.9, false), (0.7, true)] {
                k.bar(Mat::Rust, [x, 2.3, 0.0], [x, 0.5, 0.15], 0.01, Vec3::splat(0.3));
                k.bar(Mat::Rust, [x + 0.45, 2.3, 0.0], [x + 0.45, if broke { 1.3 } else { 0.5 }, 0.15], 0.01, Vec3::splat(0.3));
                k.bar(Mat::Planks, [x - 0.02, 0.5, 0.15], [x + 0.47, if broke { 0.05 } else { 0.5 }, 0.15], 0.05, Vec3::splat(0.35));
            }
            // slide
            k.sheet([[2.9, 0.15, 2.3], [3.4, 0.15, 2.3], [3.4, 1.7, -0.2], [2.9, 1.7, -0.2]], Vec3::new(0.3, 0.25, 0.06));
            for x in [2.9, 3.4] {
                k.bar(Mat::Rust, [x, 0.0, -0.3], [x, 2.2, -0.3], 0.03, c);
            }
            k.bones(-0.6, 0.6, 0.0, Pose::Sitting);
            k.item(Item::RubberDuck, -1.4, 0.0, 0.9);
        }
        Rocks => {
            // A back of bedrock or two, and what has come loose from them.
            for i in 0..5 {
                let bed = i < 2;
                let q = Vec2::from_angle(k.r.range(0.0, 6.28)) * k.r.range(0.0, 1.0) * if bed { 1.6 } else { 3.2 };
                let h = Vec3::new(k.r.range(0.8, 1.2), k.r.range(0.3, 0.55), k.r.range(0.6, 1.0)) * if bed { 1.9 } else { 0.42 };
                let c = k.at.g(q.x, h.y * 0.1, q.y);
                if bed {
                    outcrop(k.out.g(Mat::Concrete), &mut k.r, c, h, Vec3::new(0.24, 0.245, 0.25));
                } else {
                    rock(k.out.g(Mat::Concrete), &mut k.r, c, h, Vec3::new(0.15, 0.155, 0.165));
                }
                k.out.shapes.push(Shape::Box { at: c.xz(), half: Vec2::splat(h.x.min(h.z) * 0.62), rot: Vec2::X, y0: c.y - 1.0, y1: c.y + h.y * 0.8 });
            }
        }
        Laundry => {
            for z in [-3.2, 3.2] {
                k.bar(Mat::Planks, [0.0, 0.0, z], [0.0, 2.2, z], 0.05, Vec3::splat(0.4));
            }
            k.bar(Mat::Rust, [0.0, 2.1, -3.2], [0.0, 1.9, 0.0], 0.008, Vec3::splat(0.2));
            k.bar(Mat::Rust, [0.0, 1.9, 0.0], [0.0, 2.1, 3.2], 0.008, Vec3::splat(0.2));
            let mut z = -2.8f32;
            while z < 2.6 {
                let (w, h, c) = (k.r.range(0.4, 1.1), k.r.range(0.5, 1.2), cloth(&mut k.r));
                let b = k.r.range(-0.25, 0.25);
                let y = 1.92 + 0.02 * z.abs() * z.abs();
                k.sheet([[b, y - h, z], [b * 0.8, y - h, z + w], [0.0, y, z + w], [0.0, y, z]], c * 1.3);
                z += w + k.r.range(0.1, 0.5);
            }
            k.prop("bucket", 0.8, 0.6, 0.0, Scenery, NONE, 0.0);
            k.prop("plastic_chair", 1.5, -0.8, 1.0, Scenery, NONE, 0.0);
            k.deco("plastic_crate", 0.9, 1.4, 0.4);
        }
        Boat => {
            let c = *k.r.pick(&[Vec3::new(0.4, 0.4, 0.38), Vec3::new(0.08, 0.17, 0.3), Vec3::new(0.35, 0.08, 0.05)]);
            let l = k.r.range(2.6, 4.2);
            let roll = *k.r.pick(&[0.35, -0.35, 0.1]);
            let x = k.at.lie(Vec2::new(1.0, 2.5)).turned(Quat::from_rotation_z(roll));
            hull(x, k.out, l, c);
            if k.r.chance(0.5) {
                k.prop("lifebuoy", 2.2, 1.0, 0.0, Scenery, NONE, 0.0);
            }
            if k.r.chance(0.4) {
                k.lift("buoy", -2.6, 0.5, 1.4, 0.0, Scenery, Vec2::splat(0.4), 1.4, 1.0);
            }
            k.prop("plastic_crate", 1.9, -1.4, 0.4, Scenery, NONE, 0.0);
        }
    }
}

/// Lean-to: three walls of scrap under a sloped tin roof, with a bed, a stove and a box.
fn shack(k: &mut Kit, words: &str, lived_in: bool) {
    // lean-to: three walls of scrap, sloped tin roof
    for (x, z, w, t) in [(-1.6, 0.0, 3.0, 1.5708), (1.6, 0.0, 3.0, 1.5708), (0.0, -1.5, 3.2, 0.0)] {
        k.scrap(x, z, w, 2.15, t, None);
    }
    k.scrap(-1.05, 1.5, 1.1, 2.0, 0.0, Some(words));
    let q = [k.at.g(-1.9, 2.0, 1.9), k.at.g(1.9, 2.0, 1.9), k.at.g(1.9, 2.55, -1.8), k.at.g(-1.9, 2.55, -1.8)];
    k.out.g(Mat::Iron).face(q[0], q[1], q[2], q[3], Vec3::new(0.3, 0.17, 0.1));
    k.out.g(Mat::Iron).face(q[1], q[0], q[3], q[2], Vec3::new(0.15, 0.1, 0.08));
    let n = (q[1] - q[0]).cross(q[2] - q[0]);
    let g = -n.xz() / n.y;
    k.out.shapes.push(Shape::Tile { p: q.map(|v| v.xz()).to_vec(), c: q[0].y - g.dot(q[0].xz()), g });
    for i in 0..4 {
        let c = k.at.g(i as f32 * 0.9 - 1.4, 2.4, (i % 2) as f32 - 0.6);
        chunk(k.out.g(Mat::Concrete), &mut k.r, c, Vec3::splat(0.14), Vec3::splat(0.4));
    }
    k.prop("bed", -0.5, -0.95, 0.0, PropKind::Bed, Vec2::new(0.95, 0.4), 0.5);
    k.prop("barrel_stove", 1.15, 0.6, -1.57, Scenery, Vec2::splat(0.3), 0.86);
    k.bar(Mat::Rust, [1.15, 0.8, 0.6], [1.15, 3.1, 0.6], 0.06, Vec3::splat(0.25));
    k.prop("military_crate", 1.1, -0.9, -1.57, Container, Vec2::new(0.35, 0.25), 0.4);
    if lived_in {
        k.lift("lantern", 0.5, 0.17, 0.3, 0.0, Scenery, NONE, 0.0, 1.0);
        let l = k.at.g(0.5, 1.0, 0.3);
        k.out.lights.push((l, srgb(1.0, 0.65, 0.3), 25_000.0));
    } else if k.r.chance(0.5) {
        k.bones(0.4, -0.2, 0.3, Pose::Sitting);
    }
    if k.r.chance(0.6) {
        k.note(0.2, 0.0, 0.5);
    }
}
/// Rubbish that makes a place look lived in.
pub fn scenery(k: &mut Kit, rad: f32) {
    k.at.level = None;
    k.junk(8, rad);
}

/// Grass, stones, bricks, splinters and litter over one chunk of ground.
pub fn clutter(c: IVec2, city: &City, blast: &Blast, cover: &Cover, out: &mut Built) {
    let mut r = Rng::new(chunk_id(c) as u64 ^ 0xC1077E5);
    let lo = c.as_vec2() * CHUNK;
    let mut id = (1u64 << 44) | (chunk_id(c) as u64) << 12;
    // Kerb stones, wherever the street still has its edge.
    let here = |p: Vec2| p.cmpge(lo).all() && p.cmplt(lo + CHUNK).all();
    for road in city.roads.iter().filter(|w| w.w > 4.5) {
        for s in road.pts.windows(2) {
            let (a, b) = (v(&s[0]), v(&s[1]));
            if a.max(b).cmplt(lo - 9.0).any() || a.min(b).cmpgt(lo + CHUNK + 9.0).any() {
                continue;
            }
            let (len, d) = (a.distance(b), (b - a).normalize_or_zero());
            let turn = Quat::from_rotation_y(-d.y.atan2(d.x));
            for i in 0..(len / 1.1) as i32 {
                for side in [-1.0, 1.0] {
                    let n = d.perp() * side;
                    let p = a + d * (i as f32 + 0.5) * 1.1 + n * (road.w / 2.0 + 0.1);
                    if !here(p) || r.chance(0.1 + 0.5 * cover.debris(p)) || cover.at(p + n * 0.9).x > 0.45 || city.building_at(p).is_some() || city.water(p).is_some() || p.distance(blast.zero) < blast.crater_r * 2.2 || crate::town::taken(city, p) {
                        continue;
                    }
                    let q = turn * Quat::from_rotation_z(r.range(-0.03, 0.03)) * Quat::from_rotation_y(r.range(-0.03, 0.03));
                    out.small(Mat::Concrete).block(up(p, city.ground(p) + 0.03), Vec3::new(0.53, 0.09, 0.09), q, Vec3::splat(r.range(0.4, 0.52)));
                }
            }
        }
    }
    // The wall of blasted rock that keeps the sea off the shore road, with crushed stone along the top of it.
    if lo.x + CHUNK > city.place("Harpa").x + 60.0 && lo.y < 60.0 {
        const APART: f32 = 1.2;
        let mut r = Rng::new(chunk_id(c) as u64 ^ 0x5EA);
        let n = (CHUNK / APART) as i32;
        let sea = |p: Vec2, far: f32| (0..8).any(|k| city.ground(p + Vec2::from_angle(k as f32 * 0.785) * far) < -1.0);
        for i in 0..n {
            for j in 0..n {
                let at = lo + (Vec2::new(i as f32, j as f32) + 0.5) * APART;
                let y = city.ground(at);
                if !(-0.9..3.6).contains(&y) || !sea(at, 8.5) || cover.at(at).x.max(cover.at(at).y) > 0.3 || city.building_at(at).is_some() || at.distance(city.place("Sólfar")) < 14.0 {
                    continue;
                }
                let q = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(a, b)| { let q = at + Vec2::new(a, b) * APART; up(q, city.ground(q) + 0.04) });
                out.small(Mat::Rubble).fan(&[q[3], q[2], q[1], q[0]], &[3, 2, 1, 0].map(|i: usize| q[i].xz() / 1.6), Vec3::splat(0.2));
                if !sea(at, 7.0) {
                    continue;
                }
                let p = at + Vec2::new(r.range(-0.25, 0.25), r.range(-0.25, 0.25));
                // The largest lie at the top.
                let h = Vec3::new(r.range(0.6, 0.95), r.range(0.42, 0.7), r.range(0.5, 0.8)) * (0.75 + 0.1 * y.clamp(0.0, 3.0));
                let c = up(p, y.max(-0.4) + 0.25);
                let col = *r.pick(&[Vec3::new(0.105, 0.108, 0.115), Vec3::new(0.105, 0.108, 0.115), Vec3::new(0.122, 0.119, 0.12), Vec3::new(0.075, 0.077, 0.082), Vec3::new(0.115, 0.108, 0.104)]);
                rock(out.g(Mat::Concrete), &mut r, c, h, col);
                out.shapes.push(Shape::Box { at: p, half: h.xz() * 0.75, rot: Vec2::X, y0: c.y - 2.0, y1: c.y + h.y * 0.85 });
            }
        }
    }
    for _ in 0..11000 {
        let p = lo + Vec2::new(r.f(), r.f()) * CHUNK;
        if !city.all().holds(p, 0.0) || city.ground(p) < 0.15 || city.building_at(p).is_some() || city.water(p).is_some() {
            continue;
        }
        let m = cover.at(p);
        let ruin = cover.debris(p);
        let q = p.distance(blast.zero) / blast.crater_r;
        let y = city.ground(p);
        let bare = 1.0 - m.x.max(m.y);
        let patch = noise(p / 7.0, 31);
        let k = r.f();
        if k < 0.8 {
            // dead grass: thick in the parks, tufts along kerbs, none near the crater
            if q < 3.5 || r.f() > (0.14 + bare * (0.45 + 0.55 * m.z)) * ((patch - 0.2) * 3.0).clamp(0.0, 1.0) {
                continue;
            }
            let (tall, col) = (r.range(0.12, 0.42) * (0.7 + 0.5 * patch), Vec3::new(0.36, 0.29, 0.12).lerp(Vec3::new(0.17, 0.17, 0.06), r.f() * patch));
            let g = out.small(Mat::Paint);
            for _ in 0..8 {
                let d = Vec2::from_angle(r.range(0.0, 6.28));
                let b = up(p + d * r.range(0.0, 0.14), y - 0.03);
                let w = up(d.perp() * r.range(0.014, 0.032), 0.0);
                g.blade(b - w, b + w, b + up(d * r.range(0.05, 0.6) * tall, tall * r.range(0.6, 1.1)), col * r.range(0.7, 1.25));
            }
        } else if k < 0.965 {
            // broken city, or lava stones on open ground
            let near = ruin.max(((3.0 - q) * 0.6).clamp(0.0, 1.0));
            if r.f() > 0.1 + near * 0.9 {
                continue;
            }
            let s = r.f().powi(3) * 0.24 + 0.03;
            let at = up(p, y + s * 0.3);
            match r.u() % 10 {
                0 | 1 if near > 0.2 => {
                    let d = up(Vec2::from_angle(r.range(0.0, 6.28)), r.range(-0.05, 0.12)) * r.range(0.3, 1.1);
                    out.g(Mat::Planks).bar(at - d, at + d, r.range(0.02, 0.05), Vec3::splat(r.range(0.2, 0.45)));
                }
                2 if near > 0.2 => {
                    let q = Quat::from_euler(EulerRot::YXZ, r.range(0.0, 6.28), r.range(-0.12, 0.12), r.range(-0.1, 0.1));
                    out.g(Mat::Iron).block(at + Vec3::Y * 0.05, Vec3::new(r.range(0.3, 0.8), 0.012, r.range(0.4, 1.2)), q, *r.pick(&[Vec3::new(0.3, 0.14, 0.08), Vec3::new(0.3, 0.3, 0.28), Vec3::new(0.1, 0.18, 0.13)]));
                }
                3 | 4 if near > 0.15 => chunk(out.small(Mat::Paint), &mut r, at, Vec3::new(0.11, 0.05, 0.055), Vec3::new(0.21, 0.075, 0.04)),
                _ => {
                    let g = if s > 0.12 { out.g(Mat::Concrete) } else { out.small(Mat::Concrete) };
                    chunk(g, &mut r, at, Vec3::new(s, s * 0.65, s * 0.85), Vec3::splat(if near > 0.25 { 0.45 } else { 0.18 }));
                }
            }
        } else {
            // litter that has blown about for decades
            if r.f() > 0.25 + ruin * 0.4 {
                continue;
            }
            if r.chance(0.07) {
                id += 1;
                let m = *r.pick(&["trash_bag", "plastic_jerrycan", "cardboard_box", "plastic_crate", "tyre", "cement_bag"]);
                let h = if m == "tyre" { 0.3 } else { 0.0 };
                out.props.push(Prop { id, model: m, scale: 1.0, pos: up(p, y + h), yaw: r.range(0.0, 6.28), kind: Scenery, usage: String::new() });
            } else if r.chance(0.02) {
                id += 1;
                let i = loot_item("home", &mut r);
                out.props.push(item_prop(id, i, up(p, y + 0.02), r.range(0.0, 6.28)));
            } else {
                let (a, w) = (Vec2::from_angle(r.range(0.0, 6.28)), r.range(0.07, 0.17));
                let (u, v) = (up(a * w, r.range(0.0, 0.03)), up(a.perp() * w * 1.35, r.range(0.0, 0.04)));
                let o = up(p, y + 0.02);
                out.small(Mat::Paint).face(o - u - v, o - u + v, o + u + v, o + u - v, *r.pick(&[Vec3::splat(0.42), Vec3::new(0.4, 0.35, 0.22), Vec3::new(0.28, 0.07, 0.05), Vec3::new(0.08, 0.14, 0.24)]));
            }
        }
    }
}

/// Words people left on walls.
pub fn slogan(who: Option<Faction>, r: &mut Rng) -> &'static str {
    r.pick(match who {
        Some(Tollmen) => &["GATA TOLLARANNA", "BORGIÐ EÐA BLÆÐIÐ", "OKKAR", "KRÓNUR GILDA EKKI HÉR", "VIÐ TELJUM ALLA", "HLAUPTU"][..],
        Some(Ember) => &["HOLAN SYNGUR", "HLÝTT NIÐRI", "HLUSTIÐ", "KOMIÐ NIÐUR Í LJÓSIÐ", "ÞAÐ VALDI OKKUR", "ᛉ ᚦ ᛟ ᛉ"][..],
        Some(Hill) => &["HLÝTT GÓLF Í TURNINUM", "ALLIR VELKOMNIR", "HREINT VATN Á HÆÐINNI", "SÚPA Í RÖKKRINU", "BANKIÐ FYRST"][..],
        Some(Shore) => &["FISKUR FYRIR MÁLM", "FJARAN ER ÖRUGG", "ENGIR DRAUGAR HÉR", "HAFIÐ FÆÐIR OKKUR"][..],
        None => &["LÍK INNI", "BÚIÐ AÐ RÆNA", "MAMMA VIÐ FÓRUM NORÐUR", "FARIN TIL AKUREYRAR", "EKKERT VATN", "VEIK", "HJÁLP", "EKKI OPNA", "VIÐ BIÐUM Í 9 DAGA", "TAKK FYRIR ALLT", "JÓN KOMDU HEIM", "ÞEIR KOMA Á NÓTTUNNI", "ÞETTA REDDAST"][..],
    })
}

/// Damage and paint on one wall panel. `o` is its bottom left seen from outside.
#[allow(clippy::too_many_arguments)]
pub fn wall(out: &mut Built, r: &mut Rng, o: Vec3, u: Vec3, n: Vec3, w: f32, h: f32, hurt: f32, concrete: bool, words: Option<Option<Faction>>) {
    let o = o + n * 0.012;
    let at = |x: f32, y: f32| o + u * x + Vec3::Y * y;
    if let Some(who) = words {
        let size = r.range(0.24, 0.42);
        let (text, top) = (slogan(who, r), h - r.range(0.3, 0.8));
        write(out.g(Mat::Paint), r, text, at(0.15, top) + n * 0.006, u, Vec3::Y, size, w - 0.2, Faction::paint(who));
        return;
    }
    if !concrete {
        return;
    }
    if r.chance(hurt * 0.7) {
        // plaster gone, reinforcement showing
        let (cx, cy, rx, ry) = (r.range(0.3, 0.7) * w, r.range(0.25, 0.7) * h, r.range(0.25, 0.42) * w, r.range(0.2, 0.32) * h);
        let p: Vec<Vec2> = (0..11).map(|i| Vec2::new(cx, cy) + Vec2::from_angle(i as f32 * 0.571) * Vec2::new(rx, ry) * r.range(0.6, 1.15)).map(|p| p.clamp(Vec2::splat(0.05), Vec2::new(w - 0.05, h - 0.05))).collect();
        out.g(Mat::Rubble).fan(&p.iter().map(|p| at(p.x, p.y)).collect::<Vec<_>>(), &p.iter().map(|p| *p / 1.5).collect::<Vec<_>>(), Vec3::splat(0.34));
        for i in -2..=2 {
            let x = cx + i as f32 * rx * 0.36;
            out.g(Mat::Rust).bar(at(x, cy - ry * 0.7) + n * 0.02, at(x + r.range(-0.05, 0.05), cy + ry * 0.7) + n * 0.02, 0.009, Vec3::splat(0.4));
            let y = cy + i as f32 * ry * 0.3;
            out.g(Mat::Rust).bar(at(cx - rx * 0.7, y) + n * 0.03, at(cx + rx * 0.7, y) + n * 0.03, 0.009, Vec3::splat(0.4));
        }
    } else if r.chance(0.35 + hurt) {
        let (x, side) = (r.range(0.2, 0.8) * w, if r.chance(0.5) { 1.0 } else { -1.0 });
        let (lean, len, wide) = (side * r.range(0.0, 0.25), h * r.range(0.5, 0.95), r.range(0.012, 0.03));
        crack(out.small(Mat::Paint), r, at(x, 0.0), u, Vec3::Y, Vec2::new(lean, 1.0), len, wide);
    }
}

/// A small scene on an indoor floor, `p` with a clear metre and a half around it.
pub fn indoors(out: &mut Built, city: &City, r: &mut Rng, p: Vec3, id: u64, who: Option<Faction>) {
    let at = At { city, p: p.xz(), yaw: r.range(0.0, 6.28), level: Some(p.y) };
    let mut k = Kit { at, r: r.clone(), out, id, who };
    match r.u() % 6 {
        0 => {
            k.bones(0.0, 0.0, 0.0, Pose::Sitting);
            k.item(Item::TinCan, 0.5, 0.0, 0.3);
            k.note(-0.5, 0.0, 0.4);
        }
        1 => {
            k.bones(0.0, 0.0, 0.0, Pose::Curled);
            k.bones(0.3, 0.35, 0.3, Pose::Curled);
            k.deco("suitcase", 0.9, 0.0, 0.5);
        }
        2 => {
            // somebody camped here
            k.fire(0.0, 0.0, false);
            k.mattress(-1.1, 0.0);
            k.item(Item::CannedFish, 0.9, 0.0, 0.4);
            k.deco("plastic_chair", 1.1, -0.5, -1.2);
        }
        3 => {
            k.deco("cardboard_box", 0.4, 0.2, 0.3);
            k.junk(4, 1.2);
        }
        4 => {
            k.bones(0.0, 0.0, 0.0, Pose::Lying);
            k.item(Item::PistolAmmo, 0.6, 0.0, 0.1);
        }
        _ => {
            k.deco("spray_paint", 0.0, 0.0, 0.0);
            k.deco("bucket", 0.6, 0.3, 0.0);
            k.note(0.3, 0.0, -0.4);
        }
    }
}

/// Garden wall or fence around a house plot, mostly fallen in.
pub fn fence(out: &mut Built, r: &mut Rng, city: &City, cover: &Cover, corners: [Vec2; 4], doors: &[(Vec2, Vec2)]) {
    let kind = r.u() % 3;
    let col = *r.pick(&[Vec3::new(0.4, 0.4, 0.37), Vec3::new(0.25, 0.1, 0.07), Vec3::new(0.12, 0.2, 0.15), Vec3::new(0.35, 0.3, 0.2)]);
    for s in 0..4 {
        let (a, b) = (corners[s], corners[(s + 1) % 4]);
        let n = (a.distance(b) / 2.1).ceil() as i32;
        let yaw = (-(b - a).y).atan2((b - a).x);
        for i in 0..n {
            let (p, q) = (a.lerp(b, i as f32 / n as f32), a.lerp(b, (i + 1) as f32 / n as f32));
            let m = p.lerp(q, 0.5);
            let blocked = [p, m, q].iter().any(|&x| city.building_at(x).is_some() || cover.at(x).x > 0.3 || city.ground(x) < 0.6 || cover.kept(x, 0.5));
            let in_way = doors.iter().any(|(d, o)| (m - *d).dot(*o) > -1.0 && (m - *d).perp_dot(*o).abs() < 2.2);
            if blocked || in_way || r.chance(0.28) {
                continue;
            }
            let (y, l) = (city.ground(m), p.distance(q) / 2.0);
            match kind {
                0 => {
                    let h = if r.chance(0.3) { r.range(0.2, 0.5) } else { 0.85 };
                    out.solid(Mat::Concrete, up(m, y + h / 2.0 - 0.25), Vec3::new(l, h / 2.0 + 0.25, 0.09), yaw, Vec3::splat(0.5));
                }
                1 => {
                    let lean = if r.chance(0.35) { r.range(-0.5, 0.5) } else { 0.0 };
                    let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(lean);
                    out.g(Mat::Iron).block(up(m, y - 0.1) + q * Vec3::Y * 0.75, Vec3::new(l, 0.75, 0.015), q, col);
                    out.shapes.push(Shape::Box { at: m, half: Vec2::new(l, 0.08), rot: yaw_rot(yaw), y0: y - 0.4, y1: y + 1.3 });
                }
                _ => {
                    let q = Quat::from_rotation_y(yaw);
                    for y1 in [0.35, 0.85] {
                        out.g(Mat::Planks).block(up(m, y + y1), Vec3::new(l, 0.04, 0.02), q, col);
                    }
                    for t in 0..8 {
                        if r.chance(0.25) {
                            continue;
                        }
                        let h = r.range(0.45, 0.58);
                        out.g(Mat::Planks).block(up(m, y + h) + q * Vec3::new((t as f32 / 7.0 - 0.5) * l * 1.9, 0.0, 0.03), Vec3::new(0.05, h, 0.012), q * Quat::from_rotation_z(r.range(-0.08, 0.08)), col);
                    }
                    out.shapes.push(Shape::Box { at: m, half: Vec2::new(l, 0.06), rot: yaw_rot(yaw), y0: y - 0.4, y1: y + 1.0 });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_slogan_can_be_painted() {
        for who in [None, Some(Tollmen), Some(Ember), Some(Hill), Some(Shore)] {
            for i in 0..200 {
                let s = slogan(who, &mut Rng::new(i));
                assert!(s.chars().all(can_paint), "{s}");
            }
        }
    }
    #[test]
    fn scenes_are_dense_and_clear_of_walls() {
        let (city, blast, cover) = crate::world::make();
        let all = plan(&city, &blast, &cover, &|_| false);
        println!("{} scenes", all.len());
        let mut kinds = std::collections::BTreeMap::new();
        all.iter().for_each(|s| *kinds.entry(format!("{:?}", s.scene)).or_insert(0) += 1);
        println!("{kinds:?}");
        assert!(all.len() > 3000);
        assert_eq!(kinds.len(), 25, "every kind of scene is used");
        assert!(all.iter().all(|s| city.building_at(s.p).is_none()));
    }
    /// The only ways into a walled street are the gate and the houses.
    #[test]
    fn walled_streets_are_shut() {
        let (city, blast, cover) = crate::world::make();
        let all = plan(&city, &blast, &cover, &|_| false);
        for s in all.iter().filter(|s| matches!(s.scene, Hamlet | Stockade)) {
            let mut b = Built::default();
            build(s, &city, &blast, &mut b);
            let at = At { city: &city, p: s.p, yaw: s.yaw, level: None };
            let gate = Street::new(&city, &blast, s.p, s.yaw, s.half).enclose(&mut Kit { at, r: Rng::new(1), out: &mut Built::default(), id: 0, who: None }, Wall::High, &[]);
            let walk = |gate_shut: bool| {
                const S: f32 = 0.2;
                let free = |c: IVec2| {
                    let l = c.as_vec2() * S;
                    let p = at.xz(l.x, l.y);
                    !(gate_shut && (l.y - s.half as f32).abs() < 0.3 && (l.x - gate).abs() < 1.5) && city.building_at(p).is_none()
                        && !b.shapes.iter().any(|w| matches!(w, Shape::Box { at, half, rot, .. } if { let d = p - *at; d.dot(*rot).abs() < half.x + 0.1 && d.dot(rot.perp()).abs() < half.y + 0.1 }))
                };
                let start = IVec2::new(0, 10);
                let (mut seen, mut todo) = (std::collections::HashSet::from([start]), vec![start]);
                while let Some(c) = todo.pop() {
                    if c.y.abs() as f32 * S > s.half as f32 + 2.0 || c.x.abs() as f32 * S > REACH + 3.0 {
                        return Some(at.xz(c.x as f32 * S, c.y as f32 * S));
                    }
                    todo.extend([IVec2::X, IVec2::Y, -IVec2::X, -IVec2::Y].map(|d| c + d).into_iter().filter(|c| free(*c) && seen.insert(*c)));
                }
                None
            };
            assert_eq!(walk(true), None, "{:?} at {} leaks", s.scene, s.p);
            assert!(walk(false).is_some(), "{:?} at {} has no way in", s.scene, s.p);
        }
    }
    /// Whatever stops you must be there to see.
    #[test]
    fn no_invisible_walls() {
        let (city, blast, cover) = crate::world::make();
        let all = plan(&city, &blast, &cover, &|_| false);
        let mut seen = std::collections::HashMap::new();
        let mut bad = std::collections::BTreeMap::new();
        for s in &all {
            let n = seen.entry(format!("{:?}{:?}", s.scene, s.who)).or_insert(0);
            *n += 1;
            if *n > 6 {
                continue;
            }
            let mut b = Built::default();
            build(s, &city, &blast, &mut b);
            let tris: Vec<[Vec3; 3]> = b.geo.iter().chain(&b.small).flat_map(|g| g.idx.chunks_exact(3).map(|t| [0, 1, 2].map(|k| Vec3::from(g.v[t[k] as usize].pos)))).collect();
            for shape in &b.shapes {
                let Shape::Box { at, half, rot, y0, y1 } = shape else { continue };
                if b.props.iter().any(|p| p.pos.xz().distance(*at) < 0.5) {
                    continue; // a model stands here
                }
                let (u, w) = if half.x > half.y { (*rot * half.x, rot.perp() * (half.y + 0.4)) } else { (rot.perp() * half.y, *rot * (half.x + 0.4)) };
                // Over the bonnet of a car there is only a window, so look lower too.
                let open = [0.4, 0.9].map(|h| (y1 - 0.12).min(city.ground(*at).max(*y0) + h).max(*y0)).map(|y| (0..9).filter(|i| {
                    let (o, d) = (up(*at + u * (*i as f32 / 4.0 - 1.0) * 0.95 - w, y), up(w * 2.0, 0.0));
                    !tris.iter().any(|[a, b, c]| {
                        let (e, f) = (*b - *a, *c - *a);
                        let h = d.cross(f);
                        let k = e.dot(h);
                        if k.abs() < 1e-9 {
                            return false;
                        }
                        let s = o - *a;
                        let (x, q) = (s.dot(h) / k, s.cross(e));
                        let y = d.dot(q) / k;
                        x >= 0.0 && y >= 0.0 && x + y <= 1.0 && (0.0..1.0).contains(&(f.dot(q) / k))
                    })
                }).count());
                if open.iter().all(|n| *n > 4) {
                    *bad.entry(format!("{:?} half {half:.1} tall {:.1}", s.scene, y1 - y0)).or_insert(0) += 1;
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
    #[test]
    fn there_are_workbenches() {
        let (city, blast, cover) = crate::world::make();
        let mut b = Built::default();
        plan(&city, &blast, &cover, &|_| false).iter().filter(|s| matches!(s.scene, Stockade | Hamlet)).for_each(|s| build(s, &city, &blast, &mut b));
        let camps = b.props.iter().filter(|p| p.kind == PropKind::Bench).count();
        let mut b = Built::default();
        let shops = (0..city.buildings.len()).filter(|&i| city.buildings[i].usage == "workshop").inspect(|&i| Plan::new(&city, &blast, i).near(&city, &blast, &cover, &mut b)).count();
        let inside = b.props.iter().filter(|p| p.kind == PropKind::Bench).count();
        println!("benches: {camps} in camps, {inside} in {shops} workshops");
        assert!(camps > 40 && inside > 100);
    }
    #[test]
    fn machine_parts_can_be_reached() {
        let (city, blast, cover) = crate::world::make();
        for (item, name) in crate::quest::PARTS {
            let mut b = Built::default();
            Plan::new(&city, &blast, city.named(name)).near(&city, &blast, &cover, &mut b);
            let p = b.props.iter().find(|p| p.kind == PropKind::Item(item)).expect(name).pos;
            let mut solids = Solids::default();
            b.shapes.into_iter().for_each(|s| solids.add(1, s));
            solids.harden(&city, 1, b.geo.iter());
            let floor = solids.floor(&city, p.xz(), p.y + 0.6);
            let free = solids.push_out(p.xz(), floor, 1.7, 0.35, 0.5).distance(p.xz());
            println!("{name}: {p:.1}, floor {floor:.1}, pushed {free:.2}");
            assert!((p.y - floor).abs() < 0.4 && free < 1.2, "{name}");
        }
    }
    /// Chunks are built one per frame while walking, so none may be slow or huge.
    #[test]
    fn chunks_stay_affordable() {
        let (city, blast, cover) = crate::world::make();
        let all = plan(&city, &blast, &cover, &|_| false);
        let (mut slow, mut big, mut sum, mut n) = (0.0f32, 0, 0, 0);
        for x in (-16..16).step_by(3) {
            for y in (-17..17).step_by(3) {
                let c = IVec2::new(x, y);
                let here = |p: Vec2| (p / CHUNK).floor().as_ivec2() == c;
                let t = std::time::Instant::now();
                let mut b = Built::default();
                (0..city.buildings.len()).filter(|&i| here(city.buildings[i].centre)).for_each(|i| Plan::new(&city, &blast, i).near(&city, &blast, &cover, &mut b));
                all.iter().filter(|s| here(s.p)).for_each(|s| build(s, &city, &blast, &mut b));
                clutter(c, &city, &blast, &cover, &mut b);
                let tris: usize = b.geo.iter().chain(&b.small).map(|g| g.triangles()).sum();
                (slow, big, sum, n) = (slow.max(t.elapsed().as_secs_f32() * 1000.0), big.max(tris), sum + tris, n + 1);
            }
        }
        println!("slowest chunk {slow:.0} ms, largest {big} triangles, average {}", sum / n);
        assert!(big < 250_000);
    }
}
