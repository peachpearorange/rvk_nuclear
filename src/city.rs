//! The baked map of central Reykjavik (see tools/bake_city.py) and small shared maths helpers.
//! World axes: +x east, +y up, +z SOUTH. 2D positions are Vec2(x, z).
use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;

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

#[derive(Deserialize, Resource)]
pub struct City {
    pub half: [f32; 2],
    pub step: f32,
    pub buildings: Vec<Building>,
    pub roads: Vec<Road>,
    pub lakes: Vec<Lake>,
    pub trees: Vec<Vec2Json>,
    pub parks: Vec<Vec<Vec2Json>>,
    pub places: HashMap<String, Vec2Json>,
    #[serde(skip)]
    pub nx: usize,
    #[serde(skip)]
    pub nz: usize,
    /// Terrain heights, row 0 = north edge.
    #[serde(skip)]
    pub height: Vec<f32>,
    #[serde(skip)]
    pub grid: BuildingGrid,
}

/// Map file coordinates are (east, north).
pub fn v(p: &Vec2Json) -> Vec2 {
    Vec2::new(p[0], -p[1])
}

impl City {
    pub fn load() -> City {
        let mut c: City = serde_json::from_str(include_str!("../assets/city/city.json")).expect("city.json");
        for b in &mut c.buildings {
            b.poly = b.ring.iter().map(v).collect();
            b.area = area(&b.poly);
            b.centre = b.poly.iter().sum::<Vec2>() / b.poly.len() as f32;
        }
        c.nx = (2.0 * c.half[0] / c.step) as usize + 1;
        c.nz = (2.0 * c.half[1] / c.step) as usize + 1;
        let raw = include_bytes!("../assets/city/terrain.bin");
        c.height = vec![0.0; c.nx * c.nz];
        for (i, h) in raw.chunks_exact(2).enumerate() {
            let row = c.nz - 1 - i / c.nx; // the file starts at the south edge
            c.height[row * c.nx + i % c.nx] = i16::from_le_bytes([h[0], h[1]]) as f32 / 100.0;
        }
        c
    }
    pub fn place(&self, name: &str) -> Vec2 {
        v(&self.places[name])
    }
    /// Same triangle split as the terrain mesh, so feet and props meet the visible ground.
    pub fn ground(&self, p: Vec2) -> f32 {
        let fx = ((p.x + self.half[0]) / self.step).clamp(0.0, self.nx as f32 - 1.001);
        let fz = ((p.y + self.half[1]) / self.step).clamp(0.0, self.nz as f32 - 1.001);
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
        self.lakes.iter().find(|l| self.ground(p) < l.level && inside_json(&l.ring, p)).map(|l| l.level)
    }
}

fn inside_json(r: &[Vec2Json], p: Vec2) -> bool {
    inside(&r.iter().map(v).collect::<Vec<_>>(), p)
}
pub fn area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>().abs() * 0.5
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
    pub fn index_buildings(&mut self) {
        for i in 0..self.buildings.len() {
            // Refit to the final terrain, so floors sit clear of the ground mesh.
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
            let (min, max) = b.poly.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let b = &mut self.buildings[i];
            (b.base, b.low) = (hi, lo);
            let (min, max) = ((min / 20.0).floor().as_ivec2(), (max / 20.0).floor().as_ivec2());
            for x in min.x..=max.x {
                for y in min.y..=max.y {
                    self.grid.entry(IVec2::new(x, y)).or_default().push(i);
                }
            }
        }
    }
    pub fn building_at(&self, p: Vec2) -> Option<usize> {
        self.grid.get(&(p / 20.0).floor().as_ivec2())?.iter().copied().find(|&i| inside(&self.buildings[i].poly, p))
    }
}
