//! The baked map of central Reykjavik (see tools/bake_city.py) and small shared maths helpers.
//! World axes: +x east, +y up, +z SOUTH. 2D positions are Vec2(x, z).
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use crate::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;

/// How the walls are pierced.
#[derive(Deserialize, Clone, Copy, PartialEq)]
pub enum Win {
    /// A white frame with a cross of bars.
    Cross,
    Wide,
    /// One band along the whole floor.
    Ribbon,
    Slim,
    /// Glass from floor to ceiling.
    Glass,
    /// Tall, with a round top.
    Arch,
    /// A bare wall.
    Blank,
}
/// What was noted about a real building in tools/looks.txt. Colours are "#rrggbb".
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Look {
    pub win: Option<Win>,
    pub trim: Option<String>,
    pub roof: Option<String>,
    /// The ground floor, if painted differently.
    pub base: Option<String>,
    /// Dormers on each side of the roof.
    pub dorm: Option<u32>,
    /// Clad in planks, not iron.
    pub boards: bool,
    pub shop: bool,
    pub bal: bool,
    /// The roof slopes at the ends too.
    pub hip: bool,
    /// Mouldings under the eaves and between the storeys.
    pub cornice: bool,
    /// Dressed stone in courses.
    pub stone: bool,
    /// Other windows on the ground floor, and at the top.
    pub low: Option<Win>,
    pub top: Option<Win>,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Statue,
    Bust,
    Stone,
    Sculpture,
    Bench,
    Flag,
}
/// Something that the map says is standing about.
#[derive(Deserialize, Clone)]
pub struct Thing {
    pub kind: Sort,
    pub at: Vec2Json,
    /// Which way it looks, in degrees east of north.
    pub turn: f32,
    pub name: Option<String>,
}
#[derive(Deserialize)]
pub struct Building {
    pub ring: Vec<Vec2Json>,
    pub levels: u32,
    pub roof: String,
    pub mat: String,
    #[serde(rename = "use")]
    pub usage: String,
    pub base: f32,
    pub low: f32,
    pub name: Option<String>,
    pub colour: Option<String>,
    #[serde(default)]
    pub look: Look,
    /// What it was used for, on signs, and where along the front.
    #[serde(default)]
    pub signs: Vec<(String, f32, f32)>,
    /// Not on the map from the start. Left out where dice are rolled for every building, so that saved games still fit.
    #[serde(default)]
    pub added: bool,
    #[serde(skip)]
    pub poly: Vec<Vec2>,
    #[serde(skip)]
    pub centre: Vec2,
    #[serde(skip)]
    pub area: f32,
}
type Vec2Json = [f32; 2];

#[derive(Deserialize)]
pub struct Road {
    pub w: f32,
    pub pts: Vec<Vec2Json>,
}
#[derive(Deserialize)]
pub struct Lake {
    pub level: f32,
    pub ring: Vec<Vec2Json>,
}

/// A garden wall or a fence.
#[derive(Deserialize)]
pub struct Wall {
    pub kind: String,
    pub pts: Vec<Vec2Json>,
}
#[derive(Deserialize)]
struct Core {
    buildings: usize,
    roads: usize,
}
#[derive(Clone, Copy, Default)]
pub struct Area {
    pub lo: Vec2,
    pub hi: Vec2,
}
impl Area {
    pub fn size(&self) -> Vec2 {
        self.hi - self.lo
    }
    /// In it, and this far from its edge.
    pub fn holds(&self, p: Vec2, by: f32) -> bool {
        p.cmpgt(self.lo + by).all() && p.cmplt(self.hi - by).all()
    }
}
/// The map was made in two goes. Whatever is left to chance is decided for the first map first, just as before
/// there was more, so nothing in it moves and saved games stay true.
pub struct Phase {
    pub first: bool,
    pub areas: Vec<Area>,
    pub buildings: std::ops::Range<usize>,
    pub roads: std::ops::Range<usize>,
}
impl Phase {
    pub fn holds(&self, p: Vec2, by: f32) -> bool {
        self.areas.iter().any(|a| a.holds(p, by))
    }
    /// The first phase has all that lies in the old map, the second one the rest.
    pub fn owns(&self, p: Vec2) -> bool {
        OLD.holds(p, 0.0) == self.first
    }
}
pub const OLD: Area = Area { lo: Vec2::new(-1300.0, -1380.0), hi: Vec2::new(1300.0, 1380.0) };

#[derive(Deserialize)]
pub struct City {
    /// North-west and south-east corner of the map.
    lo: [f32; 2],
    hi: [f32; 2],
    /// What the first map had, before the strips east and south of it.
    core: Core,
    pub step: f32,
    pub buildings: Vec<Building>,
    pub roads: Vec<Road>,
    pub lakes: Vec<Lake>,
    /// Which lake covers each square of the survey, counted from 1; 0 for none.
    #[serde(skip)]
    pub wet: Vec<u8>,
    /// Squares in a row of `wet`, and the size of one.
    #[serde(skip)]
    pub wet_grid: (usize, f32),
    pub trees: Vec<Vec2Json>,
    pub parks: Vec<Vec<Vec2Json>>,
    pub places: HashMap<String, Vec2Json>,
    pub things: Vec<Thing>,
    pub hedges: Vec<Vec<Vec2Json>>,
    pub walls: Vec<Wall>,
    #[serde(skip)]
    pub nx: usize,
    #[serde(skip)]
    pub nz: usize,
    /// Terrain heights, row 0 = north edge.
    #[serde(skip)]
    pub height: Vec<f32>,
    #[serde(skip)]
    pub grid: BuildingGrid,
    /// Only the old map is there yet, see `Phase`.
    #[serde(skip)]
    early: AtomicBool,
    #[serde(skip)]
    pub cellars: Vec<crate::cellars::Cellar>,
    #[serde(skip)]
    pub bank: Vec<crate::campus::Bank>,
}

/// Map file coordinates are (east, north).
pub fn v(p: &Vec2Json) -> Vec2 {
    Vec2::new(p[0], -p[1])
}

impl City {
    pub fn lo(&self) -> Vec2 {
        self.lo.into()
    }
    pub fn all(&self) -> Area {
        Area { lo: self.lo.into(), hi: self.hi.into() }
    }
    pub fn phases(&self) -> [Phase; 2] {
        let (Area { lo, hi }, b, r) = (self.all(), self.core.buildings, self.core.roads);
        [
            Phase { first: true, areas: vec![OLD], buildings: 0..b, roads: 0..r },
            Phase { first: false, areas: vec![Area { lo: Vec2::new(OLD.hi.x, lo.y), hi }, Area { lo: Vec2::new(lo.x, OLD.hi.y), hi: Vec2::new(OLD.hi.x, hi.y) }], buildings: b..self.buildings.len(), roads: r..self.roads.len() },
        ]
    }
    pub fn load() -> City {
        let mut c: City = serde_json::from_str(include_str!("../assets/city/city.json")).expect("city.json");
        for b in &mut c.buildings {
            b.poly = b.ring.iter().map(v).collect();
            b.area = area(&b.poly);
            b.centre = b.poly.iter().sum::<Vec2>() / b.poly.len() as f32;
        }
        let size = c.all().size() / c.step;
        (c.nx, c.nz) = (size.x as usize + 1, size.y as usize + 1);
        let raw = include_bytes!("../assets/city/terrain.bin");
        c.height = vec![0.0; c.nx * c.nz];
        for (i, h) in raw.chunks_exact(2).enumerate() {
            let row = c.nz - 1 - i / c.nx; // the file starts at the south edge
            c.height[row * c.nx + i % c.nx] = i16::from_le_bytes([h[0], h[1]]) as f32 / 100.0;
        }
        c.settle_lakes();
        c
    }
    /// The survey guessed water levels, some of them above the banks. Lower every lake until the ground
    /// holds it on all sides, and note the squares it covers: any with a corner in the lake.
    fn settle_lakes(&mut self) {
        let (nx, nz, lo) = (self.nx, self.nz, self.lo());
        let rings: Vec<Vec<Vec2>> = self.lakes.iter().map(|l| l.ring.iter().map(v).collect()).collect();
        let bed: Vec<Option<usize>> = (0..nx * nz).map(|i| Vec2::new((i % nx) as f32, (i / nx) as f32) * self.step + lo).map(|p| rings.iter().position(|r| inside(r, p))).collect();
        self.wet = vec![0; nx * nz];
        self.wet_grid = (nx, self.step);
        let old: Vec<f32> = self.lakes.iter().map(|l| l.level).collect();
        // Lakes that touch share a level, which may take a few rounds to pass along.
        for _ in 0..self.lakes.len() {
            for j in 0..nz - 1 {
                for i in 0..nx - 1 {
                    let k = j * nx + i;
                    let corners = [k, k + 1, k + nx, k + nx + 1];
                    let Some(l) = corners.iter().find_map(|c| bed[*c]) else { continue };
                    self.wet[k] = l as u8 + 1;
                    for c in corners {
                        let most = match bed[c] {
                            Some(m) => self.lakes[m].level,
                            None => self.height[c] - 0.15,
                        };
                        self.lakes[l].level = self.lakes[l].level.min(most);
                    }
                }
            }
        }
        for (h, l) in self.height.iter_mut().zip(&bed) {
            *h += l.map_or(0.0, |l| self.lakes[l].level - old[l]);
        }
    }
    /// The lake whose sheet of water lies here, though it may be under the bank.
    pub fn lake(&self, p: Vec2) -> Option<&Lake> {
        let (nx, step) = self.wet_grid;
        let c = ((p - self.lo()) / step).floor().max(Vec2::ZERO).as_usizevec2();
        let k = *self.wet.get(c.y * nx + c.x.min(nx - 1))?;
        self.lakes.get((k as usize).checked_sub(1)?)
    }
    /// The survey is a 5 m grid. Double it, for craters and the like.
    pub fn refine(&mut self) {
        let (nx, nz, step) = (self.nx * 2 - 1, self.nz * 2 - 1, self.step / 2.0);
        let h = (0..nx * nz).map(|k| self.ground(Vec2::new((k % nx) as f32, (k / nx) as f32) * step + self.lo())).collect();
        (self.nx, self.nz, self.step, self.height) = (nx, nz, step, h);
    }
    pub fn place(&self, name: &str) -> Vec2 {
        v(&self.places[name])
    }
    /// Same triangle split as the terrain mesh, so feet and props meet the visible ground.
    pub fn ground(&self, p: Vec2) -> f32 {
        if let Some(c) = self.cellars.iter().find(|c| c.room[0].distance_squared(p) < 200.0 && inside(&c.room, p)) {
            return c.y - 0.1;
        }
        let p = if self.early.load(Relaxed) { p.clamp(OLD.lo, OLD.hi - 0.005) } else { p };
        let fx = ((p.x - self.lo[0]) / self.step).clamp(0.0, self.nx as f32 - 1.001);
        let fz = ((p.y - self.lo[1]) / self.step).clamp(0.0, self.nz as f32 - 1.001);
        let (i, j) = (fx as usize, fz as usize);
        let (u, w) = (fx - i as f32, fz - j as f32);
        let h = |a: usize, b: usize| self.height[(j + b) * self.nx + i + a];
        if u + w < 1.0 {
            h(0, 0) + (h(1, 0) - h(0, 0)) * u + (h(0, 1) - h(0, 0)) * w
        } else {
            h(1, 1) + (h(0, 1) - h(1, 1)) * (1.0 - u) + (h(1, 0) - h(1, 1)) * (1.0 - w)
        }
    }
    /// Water surface height at p, if p is over water.
    pub fn water(&self, p: Vec2) -> Option<f32> {
        if self.ground(p) < 0.0 {
            return Some(0.0);
        }
        self.lake(p).map(|l| l.level).filter(|l| self.ground(p) < *l)
    }
}

pub fn area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>().abs() * 0.5
}
/// How far it is to the nearest side.
pub fn edge(poly: &[Vec2], p: Vec2) -> f32 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
            p.distance(a.lerp(b, t))
        })
        .fold(f32::MAX, f32::min)
}
pub fn inside(poly: &[Vec2], p: Vec2) -> bool {
    let mut r = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            r = !r;
        }
        j = i;
    }
    r
}

/// Small deterministic random generator (the world must come out the same every run).
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03);
        r.f();
        r
    }
    pub fn u(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn f(&mut self) -> f32 {
        (self.u() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<'a, T>(&mut self, s: &'a [T]) -> &'a T {
        &s[(self.u() % s.len() as u64) as usize]
    }
}

/// Smooth value noise in 0..1.
pub fn noise(p: Vec2, seed: u64) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let h = |x: f32, y: f32| {
        let k = ((i.x + x) as i64 as u64).wrapping_mul(0x8DA6B343) ^ ((i.y + y) as i64 as u64).wrapping_mul(0xD8163841) ^ seed.wrapping_mul(0xCB1AB31F);
        Rng(k).f()
    };
    let a = h(0.0, 0.0) + (h(1.0, 0.0) - h(0.0, 0.0)) * f.x;
    let b = h(0.0, 1.0) + (h(1.0, 1.0) - h(0.0, 1.0)) * f.x;
    a + (b - a) * f.y
}

/// Buildings bucketed for "what is here?" lookups.
pub type BuildingGrid = HashMap<IVec2, Vec<usize>>;
impl City {
    /// While a part of the map is laid out, only what belongs to it and the parts before it is there.
    pub fn see(&self, ph: &Phase) {
        self.early.store(ph.first, Relaxed);
    }
    pub fn index_buildings(&mut self) {
        for i in 0..self.buildings.len() {
            // Refit to the final terrain, so floors sit clear of the ground mesh.
            let hi = self.fit(i).1;
            self.dig(i, hi - 0.05);
            let lo = self.fit(i).0;
            let b = &mut self.buildings[i];
            (b.base, b.low) = (hi, lo);
            let (min, max) = b.poly.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let (min, max) = ((min / 20.0).floor().as_ivec2(), (max / 20.0).floor().as_ivec2());
            for x in min.x..=max.x {
                for y in min.y..=max.y {
                    self.grid.entry(IVec2::new(x, y)).or_default().push(i);
                }
            }
        }
    }
    pub fn named(&self, name: &str) -> usize {
        self.buildings.iter().position(|b| b.name.as_deref() == Some(name)).expect("a building with that name")
    }
    /// Lowest and highest ground along a building's walls.
    fn fit(&self, i: usize) -> (f32, f32) {
        let b = &self.buildings[i];
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        let n = b.poly.len();
        for k in 0..n {
            let (p, q) = (b.poly[k], b.poly[(k + 1) % n]);
            for s in 0..=(p.distance(q) / 2.0) as usize {
                for r in [p, p.lerp(b.centre, 0.5)] {
                    let h = self.ground(r + (q - p).normalize_or_zero() * s as f32 * 2.0);
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
            }
        }
        (lo, hi)
    }
    /// Keep the ground under a building below `top`, or hills come up through the floor.
    fn dig(&mut self, i: usize, top: f32) {
        let (from, step) = (self.lo(), self.step);
        let poly = &self.buildings[i].poly;
        let (min, max) = poly.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
        let (lo, hi) = (((min - from) / step).max(Vec2::ZERO).as_uvec2(), ((max - from) / step).max(Vec2::ZERO).as_uvec2());
        for z in lo.y as usize..=(hi.y as usize).min(self.nz - 1) {
            for x in lo.x as usize..=(hi.x as usize).min(self.nx - 1) {
                if inside(poly, Vec2::new(x as f32, z as f32) * step + from) {
                    let h = &mut self.height[z * self.nx + x];
                    *h = h.min(top);
                }
            }
        }
    }
    pub fn building_at(&self, p: Vec2) -> Option<usize> {
        self.grid.get(&(p / 20.0).floor().as_ivec2())?.iter().copied().take_while(|&i| i < self.core.buildings || !self.early.load(Relaxed)).find(|&i| inside(&self.buildings[i].poly, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A sheet of water must run into the ground, not end in the open.
    #[test]
    fn banks_hold_the_water() {
        let old: City = serde_json::from_str(include_str!("../assets/city/city.json")).unwrap();
        let (city, _, _) = crate::world::make();
        for (a, b) in old.lakes.iter().zip(&city.lakes) {
            println!("level {:.2} -> {:.2}", a.level, b.level);
        }
        let ((nx, st), lo) = (city.wet_grid, city.lo());
        let level = |i: i32, j: i32| city.lake(Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * st + lo).map(|l| l.level);
        let mut edges = 0;
        for j in 1..(city.wet.len() / nx) as i32 - 1 {
            for i in 1..nx as i32 - 1 {
                let Some(y) = level(i, j) else { continue };
                for (di, dj, a, b) in [(-1, 0, (0, 0), (0, 1)), (1, 0, (1, 0), (1, 1)), (0, -1, (0, 0), (1, 0)), (0, 1, (0, 1), (1, 1))] {
                    if level(i + di, j + dj) == Some(y) {
                        continue;
                    }
                    edges += 1;
                    let at = |(x, z): (i32, i32)| Vec2::new((i + x) as f32, (j + z) as f32) * st + lo;
                    for t in 0..=8 {
                        let p = at(a).lerp(at(b), t as f32 / 8.0);
                        assert!(city.ground(p) > y, "water at {y} ends in the open at {p}, ground {}", city.ground(p));
                    }
                }
            }
        }
        assert!(edges > 100);
    }
    #[test]
    fn no_hills_indoors() {
        let (city, _, _) = crate::world::make();
        let (mut bad, mut all) = (0, 0);
        // Harpa is a hill, and has no indoors.
        for b in city.buildings.iter().filter(|b| b.name.as_deref() != Some("Harpa")) {
            let (min, max) = b.poly.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            for x in min.x as i32..=max.x as i32 {
                for z in min.y as i32..=max.y as i32 {
                    let p = Vec2::new(x as f32, z as f32);
                    if inside(&b.poly, p) {
                        all += 1;
                        bad += (city.ground(p) > b.base + 0.05) as u32;
                    }
                }
            }
        }
        println!("{bad} of {all} square metres of floor are under the ground");
        assert!(bad * 1000 < all, "{bad} of {all}");
    }
}
