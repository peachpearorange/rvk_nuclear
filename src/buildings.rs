//! Turns a footprint + damage into a ruin you can walk through.
//!
//! One smooth "how much is left standing here" field drives everything (walls, floors, roof,
//! rubble), so a collapsed corner is collapsed all the way up instead of being random holes.
use crate::doors::{self, Frame};
use crate::blast::*;
use crate::city::*;
use crate::computers;
use crate::details;
use crate::geo::*;
use crate::items::*;
use crate::kit::*;
use crate::notes::NOTES;
use crate::npc::{Kind, Spawn};
use crate::stories;
use crate::world::Cover;
use crate::prelude::*;

pub const STOREY: f32 = 3.0;
pub const CELL: f32 = 1.7; // floor grid; two cells make a flight of stairs
const PANEL: f32 = 2.6; // wall panel width
const THICK: f32 = 0.24;
/// Floors lie this far above the tops of the walls they rest on, so the two never flicker.
const LIFT: f32 = 0.01;


#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PropKind {
    Scenery,
    Container,
    Item(Item),
    Bench,
    /// Where robots are put together.
    RobotBench,
    Bed,
    RadBarrel,
    Note(usize),
    /// A page, and maybe a disk in the drive, whose id is one higher.
    Computer(usize, Option<usize>),
    Disk(usize),
    /// Hinged where it is, reaching along its +x.
    Door(crate::doors::Latch),
}
#[derive(Clone)]
pub struct Prop {
    pub id: u64,
    pub model: &'static str,
    pub scale: f32,
    pub pos: Vec3,
    pub yaw: f32,
    pub kind: PropKind,
    pub usage: String,
}

#[derive(Default)]
pub struct Built {
    /// Closed surfaces, then two-sided ones.
    pub geo: [Geo; 2],
    /// Things too small to be worth a shadow.
    pub small: [Geo; 2],
    pub lights: Vec<(Vec3, Vec3, f32)>,
    pub shapes: Vec<Shape>,
    pub props: Vec<Prop>,
    /// Where somebody stands.
    pub people: Vec<Vec3>,
    /// Dormant creatures.
    pub sleepers: Vec<Spawn>,
    /// What fills the homes, and can't be used for anything.
    pub homes: Vec<crate::homes::Fill>,
    /// For the walkability tests: (doorway, outward) and (foot of stairs, direction, height).
    #[cfg(test)]
    pub doors: Vec<(Vec2, Vec2)>,
    #[cfg(test)]
    pub stairs: Vec<(Vec2, Vec2, f32)>,
    /// Rooms that can be walked to in houses that aren't locked, how many are left with doors locked, and locked houses.
    #[cfg(test)]
    pub rooms: (usize, usize, usize),
    /// Cells of the rooms that are locked.
    #[cfg(test)]
    pub shut: Vec<(i32, i32, i32)>,
}
impl Built {
    pub fn g(&mut self, m: Mat) -> &mut Geo {
        self.geo[m.two_sided() as usize].m(m)
    }
    pub fn small(&mut self, m: Mat) -> &mut Geo {
        self.small[m.two_sided() as usize].m(m)
    }
    /// Solid box, visible and collidable. `yaw` turns about +y.
    pub fn solid(&mut self, m: Mat, c: Vec3, h: Vec3, yaw: f32, col: Vec3) {
        self.g(m).block(c, h, Quat::from_rotation_y(yaw), col);
        self.g(m).blocks.pop();
        self.shapes.push(Shape::Box { at: c.xz(), half: h.xz(), rot: yaw_rot(yaw), y0: c.y - h.y, y1: c.y + h.y });
    }
}
pub fn yaw_rot(yaw: f32) -> Vec2 {
    Vec2::new(yaw.cos(), -yaw.sin())
}
pub fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

struct Edge {
    /// From the outer corner to the inner one, at either end.
    ina: Vec2,
    inb: Vec2,
    a: Vec2,
    b: Vec2,
    out: Vec2,
    n: usize,
    /// How high the wall still stands at each panel, metres above the ground floor.
    tops: Vec<f32>,
}
impl Edge {
    fn at(&self, i: usize) -> Vec2 {
        self.a.lerp(self.b, i as f32 / self.n as f32)
    }
}

pub struct Plan<'a> {
    pub b: &'a Building,
    pub seed: u64,
    pub d: Damage,
    to_zero: Vec2,
    pub y0: f32,
    pub full: f32,
    edges: Vec<Edge>,
    /// The middle of each door and the way out, known before the stairs are placed.
    ways: Vec<(Vec2, Vec2)>,
    pub locked: bool,
    /// First cell and size of the grid the next two are on.
    grid: [i32; 4],
    /// Which slabs stay up, level after level from the first floor to the roof. Empty when nothing has fallen.
    floors: Vec<bool>,
    /// How much of what was over each cell came down only because nothing held it up.
    shed: Vec<f32>,
    // local frame along the longest wall
    pub o: Vec2,
    pub u: Vec2,
    pub w: Vec2,
    lo: Vec2,
    hi: Vec2,
    pub gable: bool,
    tint: Vec3,
    /// The ground floor.
    base: Vec3,
    trim: Vec3,
    roof_tint: Vec3,
    skin: Mat,
    base_skin: Mat,
    win: Win,
    dorm: u32,
    pub shop: bool,
    pub balconies: bool,
}

/// "#rgb" or "#rrggbb"
fn hex(c: &str) -> Option<Vec3> {
    let c = c.strip_prefix('#')?;
    let n = c.len() / 3;
    let f = |i: usize| u8::from_str_radix(c.get(i * n..(i + 1) * n)?, 16).ok().map(|v| if n == 1 { v as f32 / 15.0 } else { v as f32 / 255.0 });
    Some(Vec3::new(f(0)?, f(1)?, f(2)?))
}
/// As it looks from the street, to what thirty years of salt wind have left of it.
pub fn paint(c: &str) -> Vec3 {
    let c = hex(c).unwrap_or(Vec3::splat(0.6)).powf(2.2).max(Vec3::splat(0.02));
    c.lerp(Vec3::splat(c.element_sum() / 3.0), 0.12) * 0.8
}
// For the buildings nobody looked at: the colours of those that were, about as often.
const IRON: [&str; 17] = ["#e4e2da", "#dcd9cc", "#cfccc0", "#b5b5b5", "#a9a9a5", "#9ca3a9", "#a32a2c", "#a8322e", "#8c3a28", "#2c4a38", "#3f5a42", "#2b2c2f", "#35608a", "#56687a", "#c08a45", "#d9c27a", "#bcc7b4"];
pub const CONCRETE: [&str; 18] = ["#e8e6e0", "#e8e6e0", "#e6e4de", "#dcdad2", "#dcdad2", "#dedbd4", "#dcd0b4", "#dcd0b4", "#cfc3a8", "#b9b9b6", "#b5ada2", "#8d8a80", "#6a645e", "#7fae7c", "#d9b566", "#a9bfd8", "#a8483a", "#5a5f66"];
pub const ROOFS: [&str; 9] = ["#4a4d52", "#55585c", "#2a2c2e", "#8a8d90", "#a9adae", "#8a3a30", "#a83a3a", "#5f7a6a", "#6a4438"];

impl<'a> Plan<'a> {
    pub fn new(city: &'a City, blast: &Blast, i: usize) -> Plan<'a> {
        let b = &city.buildings[i];
        let mut r = Rng::new(i as u64);
        let d = blast.damage[i];
        let n = b.poly.len();
        let e = (0..n).max_by(|&x, &y| b.poly[x].distance(b.poly[(x + 1) % n]).total_cmp(&b.poly[y].distance(b.poly[(y + 1) % n]))).unwrap();
        let u = (b.poly[(e + 1) % n] - b.poly[e]).normalize();
        let w = u.perp();
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        for p in &b.poly {
            let l = Vec2::new((*p - b.centre).dot(u), (*p - b.centre).dot(w));
            lo = lo.min(l);
            hi = hi.max(l);
        }
        let mut l = Rng::new(i as u64 + 0x100c);
        let wood = b.mat == "iron";
        let skin = if b.look.boards { Mat::Planks } else if wood { Mat::Iron } else { Mat::Plaster };
        let burnt = if d.burned { 0.45 } else { 1.0 };
        let tint = paint(b.colour.as_deref().unwrap_or(if wood { *l.pick(&IRON) } else { *l.pick(&CONCRETE) })) * burnt;
        let mut plan = Plan {
            b,
            seed: i as u64,
            d,
            to_zero: (blast.zero - b.centre).normalize_or_zero(),
            y0: b.base + 0.12,
            full: b.levels as f32 * STOREY,
            edges: vec![],
            ways: vec![],
            locked: false,
            grid: [0; 4],
            floors: vec![],
            shed: vec![],
            o: b.centre,
            u,
            w,
            lo,
            hi,
            gable: b.roof == "gable",
            tint,
            base: b.look.base.as_deref().map_or(tint, |c| paint(c) * burnt),
            trim: paint(b.look.trim.as_deref().unwrap_or(if wood && l.chance(0.2) { *l.pick(&["#2c4038", "#7a2a2a", "#2a3f6a", "#3a3a3a"]) } else { "#f4f4f0" })),
            roof_tint: paint(b.look.roof.as_deref().unwrap_or(*l.pick(&ROOFS))),
            skin,
            base_skin: if b.look.base.is_some() { Mat::Plaster } else { skin },
            win: b.look.win.unwrap_or(if wood {
                Win::Cross
            } else if matches!(&*b.usage, "office" | "hotel" | "medical" | "school") {
                *l.pick(&[Win::Ribbon, Win::Wide, Win::Cross])
            } else if b.levels > 3 || b.area > 350.0 {
                *l.pick(&[Win::Wide, Win::Wide, Win::Cross])
            } else {
                *l.pick(&[Win::Cross, Win::Cross, Win::Wide])
            }),
            dorm: b.look.dorm.unwrap_or(if b.look.win.is_none() && b.levels > 1 && l.chance(0.35) { 1 + (l.u() % 3) as u32 } else { 0 }),
            shop: b.look.shop || matches!(&*b.usage, "shop" | "food"),
            balconies: b.look.bal || b.look.win.is_none() && b.levels > 3 && b.usage == "home" && l.chance(0.6),
        };
        for k in 0..n {
            let (a, c) = (b.poly[k], b.poly[(k + 1) % n]);
            let len = a.distance(c);
            if len < 0.15 {
                continue;
            }
            let m = ((len / PANEL).round() as usize).max(1);
            let dir = (c - a) / len;
            let tops = (0..m)
                .map(|j| {
                    let t = plan.standing(a.lerp(c, (j as f32 + 0.5) / m as f32)) * plan.full;
                    if t > plan.full - 0.4 { plan.full } else { (t + r.range(-0.7, 0.7)).max(if r.chance(0.6) { r.range(0.2, 1.1) } else { 0.0 }) }
                })
                .collect();
            plan.edges.push(Edge { ina: Vec2::ZERO, inb: Vec2::ZERO, a, b: c, out: Vec2::new(-dir.y, dir.x), n: m, tops });
        }
        // Walls meet on the diagonal, so that neither shows through the other.
        let outs: Vec<Vec2> = plan.edges.iter().map(|e| e.out).collect();
        let n = outs.len();
        let corner = |a: Vec2, b: Vec2| -(a + b) * THICK / (1.0 + a.dot(b)).max(0.4);
        for (k, e) in plan.edges.iter_mut().enumerate() {
            (e.ina, e.inb) = (corner(outs[(k + n - 1) % n], e.out), corner(e.out, outs[(k + 1) % n]));
        }
        plan.ways = plan.fronts(city);
        plan.settle();
        plan.locked = plan.lockable(city);
        plan
    }
    /// Take away what nothing would hold up, until what is left could stand for thirty years.
    fn settle(&mut self) {
        let levels = self.b.levels as i32;
        let (i0, i1, j0, j1) = self.range(CELL);
        let (w, h) = (i1 - i0, j1 - j0);
        let cells: Vec<(i32, i32)> = (j0..j1).flat_map(|j| (i0..i1).map(move |i| (i, j))).collect();
        let left: Vec<f32> = cells.iter().map(|c| self.standing(self.cell_mid(c.0, c.1, CELL)) * self.full).collect();
        let mut floors: Vec<bool> = (1..=levels).flat_map(|s| left.iter().map(move |l| *l >= s as f32 * STOREY - if s == levels { 0.2 } else { 0.7 })).collect();
        if floors.iter().all(|f| *f) && self.edges.iter().flat_map(|e| &e.tops).all(|t| *t >= self.full) {
            return;
        }
        let size = cells.len();
        let index = |(i, j): (i32, i32)| (i >= i0 && i < i1 && j >= j0 && j < j1).then(|| ((j - j0) * w + i - i0) as usize);
        let mut within: Vec<bool> = cells.iter().map(|c| inside(&self.b.poly, self.cell_mid(c.0, c.1, CELL))).collect();
        // Which cells rest on which panels, in order round the house.
        let mut rests: Vec<(usize, usize, Vec<(usize, f32)>)> = vec![];
        for (ei, e) in self.edges.iter().enumerate() {
            for i in 0..e.n {
                let (a, b) = (e.at(i) - e.out * 0.08, e.at(i + 1) - e.out * 0.08);
                let on: Vec<(usize, f32)> = (0..=8).map(|k| k as f32 / 8.0).filter_map(|x| index(self.cell_at(a.lerp(b, x))).map(|c| (c, x))).collect();
                on.iter().for_each(|c| within[c.0] = true);
                rests.push((ei, i, on));
            }
        }
        // Slivers of a cell that neither found: they rest on the nearest panel.
        for x in 0..size {
            let q = if within[x] { vec![] } else { self.cell_poly(cells[x].0, cells[x].1, None, CELL) };
            if q.len() < 3 {
                continue;
            }
            within[x] = true;
            let m = q.iter().sum::<Vec2>() / q.len() as f32;
            let line = |r: &(usize, usize, Vec<(usize, f32)>)| (self.edges[r.0].at(r.1), self.edges[r.0].at(r.1 + 1));
            let near = rests.iter_mut().min_by(|a, b| {
                let far = |r| { let (p, q) = line(r); edge(&[p, q], m) };
                far(a).total_cmp(&far(b))
            });
            if let Some(r) = near {
                let (p, q) = line(r);
                r.2.push((x, ((m - p).dot(q - p) / p.distance_squared(q)).clamp(0.0, 1.0)));
            }
        }
        // Rafters lean on each other, from wall to wall over the ridge: a band of roof is there or it is not.
        let mut bands: Vec<Vec<usize>> = vec![];
        if self.gable {
            for i in i0..i1 {
                let row: Vec<usize> = (j0..j1).filter_map(|j| index((i, j))).collect();
                bands.extend(row.split(|x| !within[*x]).filter(|b| !b.is_empty()).map(|b| b.to_vec()));
            }
            let roof = &mut floors[(levels - 1) as usize * size..];
            for b in &bands {
                let stays = b.iter().filter(|x| roof[**x]).count() * 10 >= b.len() * 6;
                b.iter().for_each(|x| roof[*x] = stays);
            }
        }
        let before = floors.clone();
        // The walls between rooms carry too: the two cells on either side, and the storey.
        let stairs = self.stairs();
        let mut inner: Vec<(i32, usize, usize)> = vec![];
        for p in self.rooms(stairs) {
            for t in (p.lo..p.hi).filter(|t| !p.by_stairs(*t, stairs)) {
                if let (Some(a), Some(b)) = (index(p.side(t, 0)), index(p.side(t, 1))) && [a, b].iter().all(|x| self.whole(cells[*x].0, cells[*x].1)) {
                    let m = (self.cell_mid(cells[a].0, cells[a].1, CELL) + self.cell_mid(cells[b].0, cells[b].1, CELL)) / 2.0;
                    if self.hugs(m, if p.vert { self.w } else { self.u }) {
                        continue;
                    }
                    inner.extend((0..levels).filter(|s| !self.missing(&p, *s, t) && (*s > 0 || self.mound(m) <= 0.3)).map(|s| (s, a, b)));
                }
            }
        }
        // A wall can only rise so fast from a gap; taller buildings have more of a frame to hold it.
        let steep = (1.2 + 0.3 * levels as f32).min(4.0);
        let mut tops: Vec<f32> = self.edges.iter().flat_map(|e| e.tops.iter().copied()).collect();
        let mids: Vec<Vec2> = rests.iter().map(|r| self.edges[r.0].at(r.1).lerp(self.edges[r.0].at(r.1 + 1), 0.5)).collect();
        let n = tops.len();
        for _ in 0..12 {
            let was = (tops.clone(), floors.clone());
            for k in 0..n * 2 {
                for (a, b) in [(k % n, (k + 1) % n), ((n * 2 - k) % n, (n * 2 - k - 1) % n)] {
                    tops[b] = tops[b].min(tops[a] + steep * mids[a].distance(mids[b]));
                }
            }
            // Where along its broken edge each cell finds the wall, and how high.
            let mut t = tops.iter();
            self.edges.iter_mut().flat_map(|e| &mut e.tops).for_each(|top| *top = *t.next().unwrap());
            let reach: Vec<(usize, f32)> = rests.iter().flat_map(|(ei, i, on)| {
                let crest = self.crest(*ei, *i);
                on.iter().map(|&(c, x)| (c, level(&crest, x))).collect::<Vec<_>>()
            }).collect();
            for s in 1..=levels {
                let (below, here) = floors.split_at_mut((s - 1) as usize * size);
                let here = &mut here[..size];
                let under = |c: usize| s == 1 || below[(s - 2) as usize * size + c];
                let mut held = vec![false; size];
                reach.iter().filter(|r| r.1 >= s as f32 * STOREY - 0.35).for_each(|r| held[r.0] = true);
                let outer = held.clone();
                inner.iter().filter(|(l, a, b)| *l == s - 1 && under(*a) && under(*b)).for_each(|(_, a, b)| (held[*a], held[*b]) = (true, true));
                if s == levels && self.gable {
                    bands.iter().filter(|b| !(held[b[0]] && held[b[b.len() - 1]])).flatten().for_each(|x| here[*x] = false);
                    continue;
                }
                loop {
                    // How far it is to something that carries, this way; only over slab that is still there.
                    let far = |c: (i32, i32), d: (i32, i32)| (0..40).map(|k| (k, index((c.0 + d.0 * k, c.1 + d.1 * k)))).take_while(|(_, x)| x.is_some_and(|x| within[x] && here[x])).find(|(_, x)| held[x.unwrap()]).map(|(k, _)| k);
                    let fall: Vec<usize> = (0..size).filter(|&x| within[x] && here[x]).filter(|&x| {
                        let c = cells[x];
                        ![((1, 0), w <= h), ((0, 1), h <= w)].iter().any(|&(d, short)| match (far(c, d), far(c, (-d.0, -d.1))) {
                            (Some(a), Some(b)) => a.min(b) <= 1 || a + b <= 5 || short && [(a, d), (b, (-d.0, -d.1))].iter().all(|(n, d)| index((c.0 + d.0 * n, c.1 + d.1 * n)).is_some_and(|x| outer[x])),
                            (Some(a), None) | (None, Some(a)) => a <= 1,
                            _ => false,
                        })
                    }).collect();
                    if fall.is_empty() {
                        break;
                    }
                    fall.iter().for_each(|x| here[*x] = false);
                }
                // A small patch on nothing but a wall between rooms would tip over.
                let mut seen = vec![false; size];
                for first in 0..size {
                    if seen[first] || !within[first] || !here[first] {
                        continue;
                    }
                    let mut patch = vec![first];
                    seen[first] = true;
                    let mut k = 0;
                    while k < patch.len() {
                        let c = cells[patch[k]];
                        for n in [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().filter_map(|d| index((c.0 + d.0, c.1 + d.1))) {
                            if !seen[n] && within[n] && here[n] {
                                seen[n] = true;
                                patch.push(n);
                            }
                        }
                        k += 1;
                    }
                    if patch.len() < 12 && !patch.iter().any(|x| outer[*x]) {
                        patch.iter().for_each(|x| here[*x] = false);
                    }
                }
            }
            // With no floor to brace it, a wall keeps a storey and a half at most.
            for (k, (_, _, on)) in rests.iter().enumerate() {
                let brace = (1..=levels).rev().find(|s| on.iter().any(|c| floors[(s - 1) as usize * size + c.0])).unwrap_or(0);
                tops[k] = tops[k].min((brace as f32 + 1.5) * STOREY);
            }
            if was == (tops.clone(), floors.clone()) {
                break;
            }
        }
        self.shed = (0..size).map(|c| (0..levels as usize).filter(|s| before[s * size + c] && !floors[s * size + c]).count() as f32 / levels as f32).collect();
        self.floors = floors;
        self.grid = [i0, j0, w, h];
    }
    /// The top of a wall panel, from one end (0) to the other (1), above the ground floor. It meets those beside it.
    fn crest(&self, ei: usize, i: usize) -> Vec<(f32, f32)> {
        let (e, full) = (&self.edges[ei], self.full);
        let top = e.tops[i];
        if top >= full {
            return vec![(0.0, full), (1.0, full)];
        }
        let end = |ei: usize, i: usize| {
            let e = &self.edges[ei];
            let before = &self.edges[(ei + self.edges.len() - 1) % self.edges.len()];
            let (a, b) = (if i > 0 { e.tops[i - 1] } else { *before.tops.last().unwrap() }, e.tops[i]);
            if a.max(b) >= full {
                return full + self.roof(e.at(i));
            }
            let m = (a + b) / 2.0;
            m + (Rng::new(self.seed * 733 + ei as u64 * 211 + i as u64).f() - 0.5) * m.min(1.0)
        };
        let (l, r) = (end(ei, i), if i + 1 < e.n { end(ei, i + 1) } else { end((ei + 1) % self.edges.len(), 0) });
        let mut q = Rng::new(self.seed * 739 + ei as u64 * 223 + i as u64);
        let mut between = |x: f32, a: f32, b: f32| {
            let m = (a + b) / 2.0;
            (x + q.range(-0.1, 0.1), (m + q.range(-0.4, 0.4) * m.min(1.0) + (a - b).abs() * q.range(-0.25, 0.25)).max(0.0))
        };
        let (p, s) = (between(0.24, l, top), between(0.76, top, r));
        vec![(0.0, l), p, (0.5, top), s, (1.0, r)]
    }
    /// Fraction of the building's height still standing at p.
    fn standing(&self, p: Vec2) -> f32 {
        let size = (self.hi - self.lo).length() * 0.5;
        let facing = (p - self.o).dot(self.to_zero) / size;
        let d = self.d.amount + (noise(p / 5.5, self.seed) - 0.5) * 0.75 + facing * 0.16;
        let x = ((d - 0.58) / 0.6).clamp(0.0, 1.0);
        1.0 - x * x * (3.0 - 2.0 * x)
    }
    fn world(&self, l: Vec2) -> Vec2 {
        self.o + self.u * l.x + self.w * l.y
    }
    /// Where the grid of cells starts along `w`.
    pub fn mid(&self) -> f32 {
        self.mid_w()
    }
    fn mid_w(&self) -> f32 {
        (self.lo.y + self.hi.y) / 2.0
    }
    fn rise(&self) -> f32 {
        ((self.hi.y - self.lo.y) * 0.36).min(3.6)
    }
    /// Roof surface above the wall top.
    fn roof(&self, p: Vec2) -> f32 {
        if !self.gable {
            return 0.0;
        }
        let half = (self.hi.y - self.lo.y) / 2.0;
        let mut deep = half - ((p - self.o).dot(self.w) - self.mid_w()).abs();
        if self.b.look.hip {
            let x = (p - self.o).dot(self.u);
            deep = deep.min(x - self.lo.x).min(self.hi.x - x);
        }
        self.rise() * (deep / half).max(0.0)
    }
    pub fn cell_poly(&self, i: i32, j: i32, extra: Option<(Vec2, f32)>, size: f32) -> Vec<Vec2> {
        let (x, y) = (i as f32 * size, self.mid_w() + j as f32 * size);
        let (c, d) = (self.u.dot(self.o), self.w.dot(self.o));
        let mut planes = vec![(-self.u, -x - c), (self.u, x + size + c), (-self.w, -y - d), (self.w, y + size + d)];
        planes.extend(extra);
        clip(&self.b.poly, &planes)
    }
    pub fn cell_mid(&self, i: i32, j: i32, size: f32) -> Vec2 {
        self.world(Vec2::new((i as f32 + 0.5) * size, self.mid_w() + (j as f32 + 0.5) * size))
    }
    pub fn corners(&self, i: i32, j: i32) -> [Vec2; 4] {
        [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| self.world(Vec2::new((i + a) as f32 * CELL, self.mid_w() + (j + b) as f32 * CELL)))
    }
    pub fn range(&self, size: f32) -> (i32, i32, i32, i32) {
        let m = self.mid_w();
        ((self.lo.x / size).floor() as i32, (self.hi.x / size).ceil() as i32, ((self.lo.y - m) / size).floor() as i32, ((self.hi.y - m) / size).ceil() as i32)
    }

    /// Cheap version for the distance: outer walls with painted-on windows, and the roof.
    pub fn far(&self, city: &City, cover: &Cover, g: &mut Geo) {
        let y0 = self.y0;
        let c = self.tint * 0.64;
        let blank = [Vec2::splat(0.03); 4];
        // The shader draws a different window every 32 storeys.
        let style = |kind: f32, n: f32, s: f32| [Vec2::new(0.0, s + kind * 32.0), Vec2::new(n, s + kind * 32.0), Vec2::new(n, kind * 32.0), Vec2::new(0.0, kind * 32.0)];
        let win = match self.win { Win::Arch => Win::Slim, w => w } as u32 as f32;
        for (ei, e) in self.edges.iter().enumerate() {
            // Storeys with no window, as a house is in the way.
            let shut: Vec<f32> = (0..e.n).map(|i| ((self.walled(city, ei, i) - 1.2) / STOREY).ceil().clamp(0.0, self.b.levels as f32)).collect();
            let mut i = 0;
            while i < e.n {
                let mut k = i + 1;
                while k < e.n && e.tops[i] >= self.full && e.tops[k] >= self.full && shut[k] == shut[i] {
                    k += 1;
                }
                let (a, b, top) = (e.at(i), e.at(k), e.tops[i]);
                let crest = self.crest(ei, i);
                let s = (crest.iter().fold(f32::MAX, |t, c| c.1.min(t)) / STOREY).floor();
                let wide = e.a.distance(e.b) / e.n as f32 > 1.7 && self.win != Win::Blank;
                let n = (k - i) as f32;
                let (low, high) = if wide { (style(if self.shop { 5.0 } else { win }, n, 1.0), style(win, n, s - 1.0)) } else { (blank, blank) };
                let face = |g: &mut Geo, lo: f32, hi: f32, uv, c: Vec3| {
                    if hi - lo > 0.05 {
                        g.quad([up(a, y0 + lo), up(b, y0 + lo), up(b, y0 + hi), up(a, y0 + hi)], uv, c)
                    }
                };
                face(g, self.b.low - y0 - 0.6, 0.0, blank, self.foot() * 0.64);
                let shut = shut[i].min(s);
                face(g, 0.0, s.min(1.0) * STOREY, if shut > 0.0 { blank } else { low }, self.base * 0.64);
                face(g, STOREY, shut * STOREY, blank, c);
                let high = if wide { style(win, n, s - shut.max(1.0)) } else { high };
                face(g, shut.max(1.0) * STOREY, s * STOREY, high, c);
                for w in crest.windows(2).filter(|_| top < self.full) {
                    let (p, q, y) = (a.lerp(b, w[0].0), a.lerp(b, w[1].0), y0 + s * STOREY);
                    g.quad([up(p, y), up(q, y), up(q, y0 + w[1].1), up(p, y0 + w[0].1)], blank, c);
                }
                if self.gable && top >= self.full {
                    self.gable_end(g, a, b, c, true);
                }
                i = k;
            }
        }
        let rc = if self.gable { self.roof_tint * 0.64 } else { Vec3::splat(0.2) };
        self.dormers(|kind, p| g.fan(p, &[Vec2::splat(0.03); 5][..p.len()], [c, rc, c * 0.1][kind]));
        // The shader lays iron sheets on pitched roofs and tar on flat ones.
        let kind = Vec2::new(0.03, if self.gable { 6.0 } else { 7.0 } * 32.0 + 0.03);
        for (m, c, h, col) in self.up_on_the_roof(cover) {
            g.mat = Mat::Facade;
            for f in [[4, 5, 7, 6], [1, 0, 2, 3], [5, 1, 3, 7], [0, 4, 6, 2], [6, 7, 3, 2]] {
                let q = Quat::from_rotation_y(-self.u.to_angle());
                g.fan(&f.map(|k| c + q * (h * Vec3::new((k & 1) as f32 * 2.0 - 1.0, (k >> 1 & 1) as f32 * 2.0 - 1.0, (k >> 2) as f32 * 2.0 - 1.0))), &blank, col * if m == Mat::Rust { 0.45 } else { 0.64 });
            }
        }
        let size = if self.floors.is_empty() && !self.b.look.hip { 1000.0 } else { CELL * 2.0 };
        let (i0, i1, j0, j1) = if size > 100.0 { (-1, 1, -1, 1) } else { self.range(size) };
        let top = y0 + self.full;
        for i in i0..i1 {
            for j in j0..j1 {
                let q = self.cell_poly(i, j, None, size);
                if q.len() < 3 {
                    continue;
                }
                let levels = self.b.levels as i32;
                let most = |s: &i32| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter(|(a, b)| self.has(*s, i * 2 + a, j * 2 + b)).count() > 1;
                let s = if size > 100.0 { levels } else { (1..=levels).rev().find(most).unwrap_or(0) };
                if s == levels {
                    far_poly(g, &q, |p| top + self.roof(p), rc, kind);
                } else if s > 0 {
                    far_poly(g, &q, |_| y0 + s as f32 * STOREY, Vec3::splat(0.12), kind * Vec2::X + Vec2::Y * 224.03);
                } else {
                    let y = y0 + self.mound(self.cell_mid(i, j, size));
                    far_poly(g, &q, |_| y, Vec3::splat(0.13), Vec2::new(0.03, 224.03));
                }
            }
        }
    }

    /// Chimneys on pitched roofs; on flat ones a hut over the stairs, ducts and an aerial. Material, middle, half size and colour.
    fn up_on_the_roof(&self, cover: &Cover) -> Vec<(Mat, Vec3, Vec3, Vec3)> {
        let mut r = Rng::new(self.seed + 0x4007);
        let mut all = vec![];
        if cover.lived.iter().any(|p| p.distance(self.b.centre) < 26.0 || inside(&self.b.poly, *p)) {
            return all;
        }
        let holds = |p: Vec2, by: f32| {
            let c = self.cell_at(p);
            self.standing(p) > 0.98 && (-1..2).all(|i| (-1..2).all(|j| self.has(self.b.levels as i32, c.0 + i, c.1 + j))) && inside(&self.b.poly, p) && edge(&self.b.poly, p) > by
        };
        let top = self.y0 + self.full;
        let (size, mid) = (self.hi - self.lo, self.mid_w());
        if self.gable {
            let ends = if size.x > 11.0 && r.chance(0.5) { 2 } else { r.chance(0.75) as u32 };
            for k in 0..ends {
                let p = self.world(Vec2::new(self.lo.x + size.x * (0.22 + 0.5 * k as f32 + r.range(0.0, 0.12)), mid + r.range(-0.5, 0.5)));
                let h = r.range(0.7, 1.15);
                if holds(p, 1.0) {
                    all.push((Mat::Concrete, up(p, top + self.rise() + h - 0.7), Vec3::new(0.42, h, 0.32), if r.chance(0.3) { Vec3::new(0.32, 0.17, 0.12) } else { self.tint.lerp(Vec3::splat(0.4), 0.6) }));
                }
            }
            return all;
        }
        let spot = |r: &mut Rng, by: f32| (0..6).map(|_| self.world(self.lo + size * Vec2::new(r.range(0.1, 0.9), r.range(0.1, 0.9)))).find(|p| holds(*p, by));
        if self.b.levels > 2 && self.b.area > 160.0 {
            if let Some(p) = spot(&mut r, 2.6) {
                all.push((Mat::Concrete, up(p, top + 1.25), Vec3::new(1.9, 1.3, 1.4), self.tint * 0.9));
                all.push((Mat::Rust, up(p, top + 4.2), Vec3::new(0.05, 1.8, 0.05), Vec3::splat(0.3)));
                all.push((Mat::Rust, up(p, top + 5.4), Vec3::new(0.7, 0.03, 0.03), Vec3::splat(0.3)));
            }
        }
        for _ in 0..(self.b.area / 90.0).clamp(1.0, 9.0) as u32 {
            let h = Vec3::new(r.range(0.3, 1.1), r.range(0.25, 0.6), r.range(0.3, 0.7));
            if let Some(p) = spot(&mut r, 1.3).filter(|p| all.iter().all(|a: &(Mat, Vec3, Vec3, Vec3)| a.1.xz().distance(*p) > a.2.x + h.x + 0.3)) {
                all.push((*r.pick(&[Mat::Rust, Mat::Rust, Mat::Concrete]), up(p, top + h.y - 0.05), h, Vec3::splat(r.range(0.25, 0.6))));
            }
        }
        all
    }
    /// The windows of a storey.
    fn win_at(&self, s: i32) -> Win {
        let l = &self.b.look;
        l.low.filter(|_| s == 0).or(l.top.filter(|_| s == self.b.levels as i32 - 1)).unwrap_or(self.win)
    }
    /// What shows of the foundation.
    fn foot(&self) -> Vec3 {
        if self.skin == Mat::Plaster { self.base * 0.7 } else { Vec3::splat(0.3) }
    }
    /// Little windows with a gable of their own, sticking out of the roof. `f` gets every surface
    /// and what it is: 0 wall, 1 roof, 2 pane.
    fn dormers(&self, mut f: impl FnMut(usize, &[Vec3])) {
        let (half, long, rise) = ((self.hi.y - self.lo.y) / 2.0, self.hi.x - self.lo.x, self.rise());
        let n = self.dorm.min((long / 2.6) as u32);
        // Distance behind the eaves, half the width, and how high the front starts and ends.
        let (t, w, low) = (0.5, 0.85, rise * 0.5 / half);
        let high = (low + 1.5).min(rise - 0.45);
        if !self.gable || high - low < 0.9 {
            return;
        }
        let ridge = high + 0.4;
        for side in [-1.0, 1.0] {
            for i in 0..n {
                let x = self.lo.x + long * (i as f32 + 0.5) / n as f32;
                let at = |dx: f32, d: f32| self.world(Vec2::new(x + dx * side, self.mid_w() + side * (half - d)));
                if ![at(-w, 0.2), at(w, 0.2), at(0.0, half * 0.8)].iter().all(|p| inside(&self.b.poly, *p) && self.standing(*p) > 0.98 && { let c = self.cell_at(*p); (-1..2).all(|k| self.has(self.b.levels as i32, c.0 + k, c.1)) }) {
                    continue;
                }
                let p = |dx: f32, d: f32, y: f32| up(at(dx, d), self.y0 + self.full + y);
                let (b, r) = (high / rise * half, ridge / rise * half);
                f(0, &[p(-w, t, low), p(w, t, low), p(w, t, high), p(0.0, t, ridge), p(-w, t, high)]);
                f(0, &[p(-w, t, low), p(-w, t, high), p(-w, b, high)]);
                f(0, &[p(w, t, low), p(w, b, high), p(w, t, high)]);
                f(1, &[p(-w, t, high), p(0.0, t, ridge), p(0.0, r, ridge), p(-w, b, high)]);
                f(1, &[p(w, t, high), p(w, b, high), p(0.0, r, ridge), p(0.0, t, ridge)]);
                f(2, &[p(-0.5, t - 0.03, low + 0.3), p(0.5, t - 0.03, low + 0.3), p(0.5, t - 0.03, high - 0.05), p(-0.5, t - 0.03, high - 0.05)]);
            }
        }
    }

    /// Wall between the eaves and a pitched roof.
    fn gable_end(&self, g: &mut Geo, a: Vec2, b: Vec2, col: Vec3, blank: bool) {
        let y = self.y0 + self.full;
        let (wa, wb) = ((a - self.o).dot(self.w) - self.mid_w(), (b - self.o).dot(self.w) - self.mid_w());
        let mut p = vec![up(a, y), up(b, y), up(b, y + self.roof(b))];
        if wa * wb < 0.0 {
            let m = a.lerp(b, wa / (wa - wb));
            p.push(up(m, y + self.roof(m)));
        }
        p.push(up(a, y + self.roof(a)));
        if p[2..].iter().all(|q| q.y - y < 0.05) {
            return;
        }
        let uv: Vec<Vec2> = p.iter().map(|q| if blank { Vec2::splat(0.03) } else { Vec2::new(q.xz().distance(a) / 2.0, -(q.y - y) / 2.0) }).collect();
        g.fan(&p, &uv, col);
    }

    /// Rubble depth on the ground floor.
    pub fn mound(&self, p: Vec2) -> f32 {
        let mut lost = (1.15 - self.standing(p) * 1.7).clamp(0.0, 1.0);
        if !self.shed.is_empty() {
            let c = self.cell_at(p - (self.u + self.w) * CELL / 2.0);
            let f = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().filter_map(|(a, b)| self.slot(c.0 + a, c.1 + b)).map(|k| self.shed[k]).sum::<f32>() / 4.0;
            lost = lost.max(f);
        }
        lost * (0.55 * self.b.levels as f32 + 0.4).min(3.2) * (0.35 + 1.1 * noise(p / 2.6, self.seed + 1)) * (edge(&self.b.poly, p) / 2.4).clamp(0.06, 1.0)
    }

    /// Is all of this cell inside?
    pub fn whole(&self, i: i32, j: i32) -> bool {
        self.corners(i, j).iter().all(|c| inside(&self.b.poly, *c))
    }
    /// Would stairs here be in the way of someone coming in through a door?
    fn bars(&self, i: i32, j: i32) -> bool {
        let half = Vec2::new(CELL, CELL / 2.0);
        let mid = self.corners(i, j)[0] + self.u * half.x + self.w * half.y;
        self.ways.iter().any(|(m, out)| {
            (1..=6).any(|k| {
                let d = *m - *out * k as f32 * 0.3 - mid;
                let d = Vec2::new(d.dot(self.u), d.dot(self.w)).abs() - half;
                d.max(Vec2::ZERO).length() < 0.65
            })
        })
    }
    /// The first of the two cells the stairs take up.
    pub fn stairs(&self) -> Option<(i32, i32)> {
        if self.b.levels < 2 {
            return None;
        }
        let (i0, i1, j0, j1) = self.range(CELL);
        let mut second = None;
        for j in j0..j1 {
            for i in i0..i1 {
                if (0..4).all(|k| self.whole(i + k, j)) && ((0..4).all(|k| self.whole(i + k, j + 1)) || (0..4).all(|k| self.whole(i + k, j - 1))) {
                    if !self.bars(i + 1, j) {
                        return Some((i + 1, j));
                    }
                    second = second.or(Some((i + 1, j)));
                }
            }
        }
        second
    }
    /// Is there a floor here at this level? (level 0 = ground, `levels` = roof)
    pub fn has(&self, s: i32, i: i32, j: i32) -> bool {
        s == 0 || s <= self.b.levels as i32 && (self.floors.is_empty() || self.slot(i, j).is_some_and(|k| self.floors[(s - 1) as usize * (self.grid[2] * self.grid[3]) as usize + k]))
    }
    fn slot(&self, i: i32, j: i32) -> Option<usize> {
        let [i0, j0, w, h] = self.grid;
        (i >= i0 && i < i0 + w && j >= j0 && j < j0 + h).then(|| ((j - j0) * w + i - i0) as usize)
    }
    /// Where the corner at the start of a cell has gone, if the slab is broken there.
    fn brink(&self, s: i32, i: i32, j: i32, stairs: Option<(i32, i32)>) -> Option<Vec2> {
        if self.floors.is_empty() {
            return None;
        }
        let round = [(i - 1, j - 1), (i, j - 1), (i, j), (i - 1, j)];
        let up = round.map(|c| self.has(s, c.0, c.1));
        let n = up.iter().filter(|u| **u).count();
        let p = self.corners(i, j)[0];
        let roof = s == self.b.levels as i32;
        if n == 0 || n == 4 || !roof && stairs.is_some_and(|(a, b)| round.iter().any(|c| c.1 == b && (c.0 == a || c.0 == a + 1))) || !inside(&self.b.poly, p) || edge(&self.b.poly, p) < 0.3 {
            return None;
        }
        let mut r = Rng::new(self.seed * 397 + (s * 1_000_003 + i * 1009 + j + 5_000_000) as u64);
        let odd = |what: bool| round[up.iter().position(|u| *u == what).unwrap()];
        let to = |c: (i32, i32), k: f32| p.lerp(self.cell_mid(c.0, c.1, CELL), k);
        let mut q = match n {
            1 => to(odd(true), r.range(0.25, 0.7)),
            3 => to(odd(false), r.range(0.1, 0.55)),
            _ => p + self.u * r.range(-0.42, 0.42) + self.w * r.range(-0.42, 0.42),
        };
        if roof && self.gable && j == 0 {
            q -= self.w * (q - p).dot(self.w);
        }
        Some(q)
    }
    /// The outline of a slab, and which sides of it are free: the one from each point to the next.
    fn outline(&self, s: i32, i: i32, j: i32, q: &[Vec2], stairs: Option<(i32, i32)>) -> Vec<(Vec2, bool)> {
        let k = self.corners(i, j);
        let gone = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|c| self.brink(s, c.0, c.1, stairs));
        let to = |p: Vec2| k.iter().position(|c| c.distance_squared(p) < 4e-4).and_then(|n| gone[n]).unwrap_or(p);
        let roof = s == self.b.levels as i32;
        let mut r = Rng::new(self.seed * 401 + (s * 1_000_003 + i * 1009 + j + 5_000_000) as u64);
        let mut line = vec![];
        for (n, &a) in q.iter().enumerate() {
            let b = q[(n + 1) % q.len()];
            let side = [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate().find(|(n, _)| {
                let (c, d) = (k[*n], (k[(n + 1) % 4] - k[*n]).perp() / CELL);
                (a - c).dot(d).abs() < 0.01 && (b - c).dot(d).abs() < 0.01
            }).map(|x| x.1);
            let m = a.lerp(b, 0.5);
            let shaft = side.is_some_and(|d| !roof && stairs.is_some_and(|(x, y)| j + d.1 == y && (i + d.0 == x || i + d.0 == x + 1)));
            let broken = !shaft && side.is_some_and(|d| !self.has(s, i + d.0, j + d.1) && inside(&self.b.poly, m + (self.u * d.0 as f32 + self.w * d.1 as f32) * 0.1));
            line.push((to(a), broken || shaft));
            if let Some(d) = side && broken && a.distance(b) > 0.8 {
                let off = if roof && self.gable && (j == 0 && d.1 < 0 || j == -1 && d.1 > 0) { 0.0 } else { r.range(-0.35, 0.3) };
                line.push((to(a).lerp(to(b), r.range(0.3, 0.7)) + (self.u * d.0 as f32 + self.w * d.1 as f32) * off, true));
            }
        }
        line
    }
    /// The cell a place is in.
    pub fn cell_at(&self, p: Vec2) -> (i32, i32) {
        (((p - self.o).dot(self.u) / CELL).floor() as i32, (((p - self.o).dot(self.w) - self.mid_w()) / CELL).floor() as i32)
    }
    /// Every wall panel: its ends, the way it faces and how high it still stands.
    pub fn panels(&self) -> impl Iterator<Item = (Vec2, Vec2, Vec2, f32)> {
        self.edges.iter().enumerate().flat_map(move |(ei, e)| (0..e.n).map(move |i| (e.at(i), e.at(i + 1), e.out, self.crest(ei, i).iter().fold(0.0, |t, c| c.1.max(t)))))
    }

    /// Middle of each door and the way it faces.
    pub fn fronts(&self, city: &City) -> Vec<(Vec2, Vec2)> {
        let mut r = Rng::new(self.seed + 1000);
        r.f(); // where `near` has got to when it picks the doors
        self.doors(city, &mut r).into_iter().map(|(e, i)| (self.edges[e].at(i).lerp(self.edges[e].at(i + 1), 0.5), self.edges[e].out)).collect()
    }
    /// Edge and panel of each door.
    /// The middle of the front door, and the way out.
    pub fn front(&self, city: &City) -> (Vec2, Vec2) {
        let mut r = Rng::new(self.seed + 1000);
        r.f();
        let (e, i) = self.doors(city, &mut r)[0];
        let e = &self.edges[e];
        (e.at(i).lerp(e.at(i + 1), 0.5), e.out)
    }
    fn doors(&self, city: &City, r: &mut Rng) -> Vec<(usize, usize)> {
        // ---- doors: where the ground outside is nearest floor level and no neighbour is in the way
        let mut doors: Vec<(f32, usize, usize)> = vec![];
        for (ei, e) in self.edges.iter().enumerate() {
            if e.a.distance(e.b) / (e.n as f32) < 1.5 {
                continue;
            }
            for i in 0..e.n {
                let m = e.at(i).lerp(e.at(i + 1), 0.5);
                let p = m + e.out * 1.3;
                if city.building_at(p).is_none() && city.building_at(m + e.out * 3.0).is_none() && city.water(p).is_none() {
                    doors.push(((self.y0 - city.ground(p)).abs() + if i > 0 && i + 1 < e.n { 0.0 } else { 0.4 } + r.f() * 0.3, ei, i));
                }
            }
        }
        doors.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut open: Vec<(usize, usize)> = doors.first().map(|d| (d.1, d.2)).into_iter().collect();
        if self.b.area > 120.0 {
            open.extend(doors.iter().find(|d| d.1 != open[0].0).map(|d| (d.1, d.2)));
        }
        open
    }

    /// Blown out: the opening swallows the whole panel. `k` is its luck. Not low down in a house that is locked.
    fn gone(&self, s: i32, k: f32) -> bool {
        !(s == 0 && self.locked) && self.d.amount > 0.35 && k > 1.0 - (self.d.amount - 0.3) * 0.35
    }
    /// Up to this height over the ground floor another house stands right in front of a panel, so that it never had a window.
    fn walled(&self, city: &City, ei: usize, i: usize) -> f32 {
        let e = &self.edges[ei];
        let mut high = 0.0f32;
        for (x, far) in [0.15, 0.5, 0.85].iter().flat_map(|x| [0.4, 1.4, 2.5].map(|f| (*x, f))) {
            if let Some(b) = city.building_at(e.at(i).lerp(e.at(i + 1), x) + e.out * far).filter(|b| *b as u64 != self.seed) {
                let b = &city.buildings[b];
                high = high.max(b.base + 0.12 + b.levels as f32 * STOREY - self.y0);
            }
        }
        high
    }
    fn luck(&self, ei: usize, i: usize, s: i32) -> f32 {
        Rng::new(self.seed * 911 + ei as u64 * 131 + i as u64 * 17 + s as u64).f()
    }
    fn lowest(&self, ei: usize, i: usize) -> f32 {
        self.crest(ei, i).iter().fold(f32::MAX, |a, c| a.min(c.1))
    }
    /// Does the wall over this door still reach over it?
    pub fn stands(&self, m: Vec2) -> bool {
        self.edges.iter().enumerate().any(|(ei, e)| (0..e.n).any(|i| e.at(i).lerp(e.at(i + 1), 0.5).distance(m) < 0.05 && self.lowest(ei, i) > 2.2))
    }
    /// Locked and boarded up: no way in on the ground floor, and nothing in it that anyone is sent for.
    fn lockable(&self, city: &City) -> bool {
        Rng::new(self.seed * 71 + 5).chance(0.8)
            && self.b.name.is_none()
            && self.b.usage != "workshop"
            && !self.ways.is_empty()
            && !city.cellars.iter().any(|c| c.house as u64 == self.seed)
            && self.edges.iter().enumerate().all(|(ei, e)| (0..e.n).all(|i| self.lowest(ei, i) >= STOREY - 0.01))
    }

    pub fn near(&self, city: &City, blast: &Blast, cover: &Cover, out: &mut Built) {
        let had = (out.props.len(), out.sleepers.len());
        let mut frame = Frame::default();
        self.raise(city, blast, cover, out, &mut frame);
        let rooms = doors::rooms(self, &frame);
        // A locked house has nobody to look at it.
        let mut home = (self.homely() && !self.locked).then(|| crate::homes::Home::new(self, city, &frame, &rooms, had, out));
        if let Some(h) = &mut home {
            h.furnish(out, |k| !self.bare(k));
        }
        let shut = doors::hang(self, city, &frame, &rooms, had, out);
        if let Some(mut h) = home {
            h.furnish(out, |k| self.bare(k) && !shut.contains(&k));
            h.finish(out);
        }
    }
    /// Left empty for as long as it isn't known whether the door to it is locked: some rooms have to be.
    fn bare(&self, room: usize) -> bool {
        Rng::new(self.seed * 1031 + room as u64).chance(0.3)
    }
    /// Furnished by homes.rs.
    fn homely(&self) -> bool {
        matches!(&*self.b.usage, "home" | "shop" | "office" | "food" | "bar" | "hotel") && ![Some(stories::BED.1), Some(stories::CELL_FOUR.1)].contains(&self.b.name.as_deref())
    }
    fn raise(&self, city: &City, blast: &Blast, cover: &Cover, out: &mut Built, frame: &mut Frame) {
        let who = details::faction(city, blast, self.o);
        let mut r = Rng::new(self.seed + 1000);
        let y0 = self.y0;
        let soot = if self.d.burned { 0.35 } else { 0.8 };
        let inner = Vec3::new(0.62, 0.6, 0.52) * soot * r.range(0.8, 1.0);
        let grey = Vec3::splat(0.5) * soot;
        let levels = self.b.levels as i32;

        let open = self.doors(city, &mut r);

        // ---- stairs: four full cells in a row (landing, two of stairs, landing) with room to walk round
        let (i0, i1, j0, j1) = self.range(CELL);
        let whole = |i: i32, j: i32| self.whole(i, j);
        let stairs = self.stairs();
        let cellar = city.cellars.iter().any(|c| c.house as u64 == self.seed);
        let is_stair = |i: i32, j: i32| stairs.is_some_and(|(a, b)| j == b && (i == a || i == a + 1));
        let has = |s: i32, i: i32, j: i32| self.has(s, i, j);

        // What was here before, each sign on the nearest panel that faces the open and has none.
        let mut signs: std::collections::HashMap<(usize, usize), &str> = default();
        for (name, x, y) in &self.b.signs {
            let p = v(&[*x, *y]);
            let free = self.edges.iter().enumerate().flat_map(|(k, e)| (0..e.n).map(move |i| (k, i, e.at(i), e.at(i + 1), e.out))).filter(|(k, i, a, b, out)| {
                a.distance(*b) > 2.0 && !signs.contains_key(&(*k, *i)) && city.building_at(a.lerp(*b, 0.5) + *out * 2.5).is_none()
            });
            if let Some(s) = free.min_by(|a, b| a.2.lerp(a.3, 0.5).distance(p).total_cmp(&b.2.lerp(b.3, 0.5).distance(p))) {
                signs.insert((s.0, s.1), name);
            }
        }

        // ---- walls
        for (ei, e) in self.edges.iter().enumerate() {
            let inn = -e.out * THICK;
            for i in 0..e.n {
                let (a, b) = (e.at(i), e.at(i + 1));
                let (ia, ib) = (if i == 0 { e.ina } else { inn }, if i + 1 == e.n { e.inb } else { inn });
                let w = a.distance(b);
                let top = e.tops[i];
                let crest = self.crest(ei, i);
                let (least, most) = crest.iter().fold((f32::MAX, 0.0f32), |(a, b), c| (a.min(c.1), b.max(c.1)));
                let door = open.contains(&(ei, i));
                // foundation
                self.wall(out, Mat::Plaster, a, b, [ia, ib], self.b.low - 0.6 - y0, 0.0, self.foot(), inner, grey, true);
                // Down a slope there is a cellar, with windows of its own.
                let m = a.lerp(b, 0.5);
                let tall = -(city.ground(m + e.out * 0.4) - y0) - 0.35;
                if w > 1.7 && tall > 0.6 && Rng::new(self.seed * 919 + ei as u64 * 137 + i as u64).chance(0.85) && city.building_at(m + e.out * 1.5).is_none() {
                    let (wide, tall) = if self.shop && tall > 1.7 { (w / 2.0 - 0.2, tall.min(2.4) / 2.0) } else { (0.6, tall.min(1.1) / 2.0) };
                    let (u, n) = (up((b - a) / w, 0.0), up(e.out, 0.0));
                    let c = up(m, y0 - 0.25 - tall) + n * 0.01;
                    let p = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| c + u * wide * x + Vec3::Y * tall * y);
                    out.g(Mat::Gloss).face(p[0], p[1], p[2], p[3], Vec3::splat(0.012));
                    let g = out.small(Mat::Planks);
                    let col = self.trim * (0.4 + 0.6 * soot);
                    (0..4).for_each(|k| g.bar(p[k], p[(k + 1) % 4], 0.04, col));
                    g.bar(c - Vec3::Y * tall, c + Vec3::Y * tall, 0.025, col);
                }
                let walled = self.walled(city, ei, i);
                let mut s = 0;
                while s < levels && (s as f32) * STOREY < most - 0.05 {
                    let y = s as f32 * STOREY;
                    let win = self.win_at(s);
                    // Broken off in this storey, or whole?
                    let torn = least < y + STOREY - 0.01;
                    let h = (least - y).clamp(0.0, STOREY);
                    // Seen from above? Not with more wall on it.
                    let open_top = least < y + STOREY + 0.05;
                    let k = self.luck(ei, i, s);
                    let (skin, tint) = if s == 0 { (self.base_skin, self.base) } else { (self.skin, self.tint) };
                    let open = |far: f32| city.building_at(a.lerp(b, 0.5) + e.out * far).is_none();
                    let front = self.shop && s == 0 && open(2.5);
                    let (ww, sill, head) = if door && s == 0 {
                        (1.2, 0.0, 2.15)
                    } else if walled > y + 1.2 {
                        (0.0, 0.0, 0.0)
                    } else if win == Win::Glass {
                        (w - 0.25, 0.1, 2.9)
                    } else if front && w > 1.4 {
                        (w - 0.4, 0.4, 2.55)
                    } else if win == Win::Blank || w < 1.7 || k < 0.14 && win != Win::Ribbon {
                        (0.0, 0.0, 0.0)
                    } else {
                        match win {
                            Win::Wide => ((w - 0.7).min(1.9), 0.95, 2.35),
                            Win::Ribbon => (w - 0.16, 0.95, 2.35),
                            Win::Slim => (0.8, 0.55, 2.6),
                            Win::Arch => (1.15, 0.7, 2.6),
                            Win::Blank => (0.0, 0.0, 0.0),
                            _ => (1.25, 0.95, 2.3),
                        }
                    };
                    let gone = self.gone(s, k) && !door;
                    frame.panels.push(doors::Panel { edge: ei, s, a: a + ia, b: b + ib, out: e.out, whole: !torn && !gone, door: door && s == 0, hole: (ww > 0.0).then(|| { let x = (a + ia).distance(a - e.out * THICK); [w / 2.0 - ww / 2.0 - x, w / 2.0 + ww / 2.0 - x, sill, head] }) });
                    if torn {
                        let hole = (ww > 0.0).then_some([0.5 - ww / w / 2.0, 0.5 + ww / w / 2.0, sill, head]);
                        self.torn(out, skin, [a, b], [ia, ib], s, &crest, hole, [tint, inner, grey]);
                    }
                    if let Some(name) = signs.get(&(ei, i)).filter(|_| s == 0 && !torn && !gone) {
                        let mut q = Rng::new(self.seed * 83 + ei as u64 * 139 + i as u64 * 11);
                        crate::streets::shop_front(out, &mut q, up(a, y0), up((b - a) / w, 0.0), up(e.out, 0.0), w, Some(name));
                    }
                    if torn && ww > 0.0 {
                    } else if gone {
                        self.blown(out, skin, [a, b], [ia, ib], y, self.seed * 947 + ei as u64 * 131 + i as u64 * 17 + s as u64, [tint, inner, grey]);
                    } else if ww == 0.0 {
                        if !(door && s == 0) {
                            if !torn {
                                self.wall(out, skin, a, b, [ia, ib], y, y + h, tint, inner, grey, open_top);
                            }
                            if w > 1.6 && h > 1.4 {
                                let (u, n) = (up((b - a) / w, 0.0), up(e.out, 0.0));
                                let mut q = Rng::new(self.seed * 77 + ei as u64 * 131 + i as u64 * 7 + s as u64);
                                let words = (s == 0 && open(1.5) && h > 2.5 && q.chance(0.3)).then_some(who);
                                details::wall(out, &mut q, up(a, y0 + y), u, n, w, h, self.d.amount, skin == Mat::Plaster, words);
                                if q.chance(0.12) && h > 2.5 {
                                    // someone counting days
                                    let c = up(b + inn, y0 + y + 1.6) - n * 0.012 - u * 0.4;
                                    let days = "|||| ".repeat(3 + (q.u() % 5) as usize);
                                    write(out.g(Mat::Paint), &mut q, days.trim_end(), c, -u, Vec3::Y, 0.13, w - 0.8, Vec3::splat(0.03));
                                }
                            }
                        }
                    } else {
                        let (p, q) = (a.lerp(b, 0.5 - ww / w / 2.0), a.lerp(b, 0.5 + ww / w / 2.0));
                        let q2 = q;
                        self.wall(out, skin, a, p, [ia, inn], y, y + h, tint, inner, grey, open_top);
                        self.wall(out, skin, q, b, [inn, ib], y, y + h, tint, inner, grey, open_top);
                        if sill > 0.0 {
                            self.between(out, skin, p, q, [inn; 2], y, y + sill, tint, inner, grey, true);
                        }
                        self.between(out, skin, p, q, [inn; 2], y + head, y + h, tint, inner, grey, open_top);
                        // cracks run from the corners of openings; higher up they are too thin to see
                        if s < 5 && skin == Mat::Plaster && h >= STOREY {
                            let mut q = Rng::new(self.seed * 79 + ei as u64 * 137 + i as u64 * 11 + s as u64);
                            let (u, n) = (up((b - a) / w, 0.0), up(e.out * 0.012, 0.0));
                            for (c, sx, yy, sy) in [(p, -1.0, head, 1.0), (q2, 1.0, head, 1.0), (p, -1.0, sill, -1.0), (q2, 1.0, sill, -1.0)] {
                                if q.chance(0.08 + self.d.amount * 0.45) {
                                    let len = q.range(0.4, 1.0);
                                    crack(out.small(Mat::Paint), &mut q, up(c, y0 + y + yy) + n, u, Vec3::Y, Vec2::new(sx * 0.7, sy), len, 0.018);
                                }
                            }
                        }
                        if front && h >= STOREY && w > 1.8 {
                            let mut q = Rng::new(self.seed * 83 + ei as u64 * 139 + i as u64 * 11);
                            let (o, u, n) = (up(a, y0 + y), up((b - a) / w, 0.0), up(e.out, 0.0));
                            if !door && !gone && q.chance(0.6) {
                                crate::streets::shop_front(out, &mut q, o, u, n, w, None);
                            }
                        }
                        if win == Win::Arch && !(door && s == 0) && !front {
                            // Fill the corners above a half circle, with a moulding round it.
                            let (c, r, u) = (p.lerp(q, 0.5), ww / 2.0, (q - p) / ww);
                            let at = |i: i32, r: f32, o: f32| { let a = i as f32 * std::f32::consts::PI / 10.0; up(c + u * a.cos() * r + e.out * o, y0 + y + head - ww / 2.0 + a.sin() * r) };
                            for (from, side) in [(0, 1.0), (5, -1.0)] {
                                let corner = |o: f32| up(c + u * r * side + e.out * o, y0 + y + head);
                                for i in from..from + 5 {
                                    let t = [corner(0.0), at(i + 1, r, 0.0), at(i, r, 0.0)];
                                    let uv = t.map(|t| Vec2::new(t.xz().distance(a), -t.y) / 2.0);
                                    let t = if (t[1] - t[0]).cross(t[2] - t[0]).dot(up(e.out, 0.0)) > 0.0 { t } else { [t[0], t[2], t[1]] };
                                    out.g(skin).fan(&t, &uv, tint);
                                    let back = [t[0], t[2], t[1]].map(|t| t - up(e.out * THICK, 0.0));
                                    out.g(Mat::Plaster).fan(&back, &uv, inner);
                                }
                            }
                            (0..10).for_each(|i| out.g(Mat::Concrete).bar(at(i, r + 0.09, 0.02), at(i + 1, r + 0.09, 0.02), 0.07, tint * 1.15));
                        }
                        // head of the opening
                        let g = out.g(Mat::Concrete);
                        let (l, t) = (y0 + y + sill, y0 + y + head);
                        g.face(up(p + inn, t), up(q + inn, t), up(q, t), up(p, t), grey);
                        if !door && !gone {
                            // What is left of the window: bars, and on wooden houses a casing round them.
                            let turn = Quat::from_rotation_y(-(b - a).y.atan2((b - a).x));
                            let dark = win == Win::Glass || front && win != Win::Cross;
                            let col = if dark && self.b.look.trim.is_none() { Vec3::splat(0.04) } else { self.trim * (0.4 + 0.6 * soot) };
                            let (c, wide, tall) = (p.lerp(q, 0.5) + e.out * 0.03, p.distance(q) / 2.0, (t - l) / 2.0);
                            let u = (q - p).normalize_or_zero();
                            let g = out.small(Mat::Planks);
                            let mut slat = |x: f32, y: f32, hx: f32, hy: f32, back: f32, hz: f32| {
                                let m = up(c + u * x - e.out * back, l + tall + y);
                                if back <= 0.0 {
                                    return g.block(m, Vec3::new(hx, hy, hz), turn, col);
                                }
                                // Set back in the wall, only the front of a bar can be made out, and its back on the lower floors.
                                for s in [1.0, -1.0].into_iter().filter(|f| *f > 0.0 || s < 5) {
                                    let (x, y, z) = (up(u * hx * s, 0.0), Vec3::Y * hy, up(e.out * hz * s, 0.0));
                                    g.face(m - x - y + z, m + x - y + z, m + x + y + z, m - x + y + z, col);
                                }
                            };
                            if skin == Mat::Plaster || front {
                                for s in [-1.0, 1.0] {
                                    slat(s * (wide - 0.035), 0.0, 0.035, tall, 0.12, 0.03);
                                    slat(0.0, s * (tall - 0.035), wide, 0.035, 0.12, 0.03);
                                }
                            } else {
                                slat(-wide - 0.05, 0.0, 0.065, tall + 0.1, 0.0, 0.035);
                                slat(wide + 0.05, 0.0, 0.065, tall + 0.1, 0.0, 0.035);
                                slat(0.0, tall + 0.07, wide + 0.16, 0.08, -0.01, 0.045);
                                slat(0.0, -tall - 0.04, wide + 0.14, 0.045, -0.02, 0.07);
                            }
                            // The bars, unless they are gone: (across, up, half width, half height).
                            let bars: &[[f32; 4]] = match win {
                                _ if front => &[[0.0, 0.62, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                                Win::Cross => &[[0.0, 0.35, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                                Win::Wide => &[[-0.4, 0.0, 0.0, 1.0], [-0.7, 0.4, 0.3, 0.0]],
                                Win::Ribbon => &[[0.0, 0.0, 0.0, 1.0], [0.5, 0.45, 0.5, 0.0]],
                                Win::Slim => &[[0.0, 0.4, 1.0, 0.0], [0.0, -0.3, 1.0, 0.0]],
                                Win::Arch => &[[0.0, 0.3, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                                Win::Blank => &[],
                                Win::Glass => &[[0.0, 0.0, 0.0, 1.0], [0.0, -0.35, 1.0, 0.0], [0.0, 0.35, 1.0, 0.0]],
                            };
                            for [x, y, hx, hy] in bars.iter().filter(|_| k < 0.8) {
                                slat(x * wide, y * tall, (hx * wide).max(0.028), (hy * tall).max(0.028), 0.12, 0.025);
                            }
                        }
                        if self.balconies && s > 0 && !gone && h >= STOREY && (0.45..0.9).contains(&k) && self.d.amount < 0.6 && open(2.5) && { let c = self.cell_at(m - e.out * 0.9); has(s, c.0, c.1) } {
                            // A slab with a parapet round it.
                            let (u, y) = ((b - a) / w * 0.12, y0 + y);
                            let (a, b, o) = (a + u, b - u, e.out * 1.1);
                            let g = out.g(Mat::Concrete);
                            g.face(up(a, y), up(a + o, y), up(b + o, y), up(b, y), grey);
                            g.face(up(b, y - 0.18), up(b + o, y - 0.18), up(a + o, y - 0.18), up(a, y - 0.18), grey);
                            for (p, q) in [(a, a + o), (a + o, b + o), (b + o, b)] {
                                let g = out.g(Mat::Concrete);
                                let n = up((q - p).perp().normalize() * 0.08, 0.0);
                                let n = if n.dot(up((a + b + o) / 2.0 - p, 0.0)) > 0.0 { n } else { -n };
                                let (p0, q0, p1, q1) = (up(p, y - 0.18), up(q, y - 0.18), up(p, y + 0.95), up(q, y + 0.95));
                                g.face(p0, q0, q1, p1, tint);
                                g.face(q0 + n, p0 + n, p1 + n, q1 + n, tint);
                                g.face(p1, q1, q1 + n, p1 + n, tint);
                                let half = Vec3::new(p.distance(q) / 2.0, 0.565, 0.04);
                                let yaw = -(q - p).y.atan2((q - p).x);
                                out.shapes.push(Shape::Box { at: (p + q) / 2.0 + n.xz() / 2.0, half: half.xz(), rot: yaw_rot(yaw), y0: y - 0.18, y1: y + 0.95 });
                            }
                            let mid = (a + b + o) / 2.0;
                            out.shapes.push(Shape::Box { at: mid, half: Vec2::new(a.distance(b) / 2.0, 0.55), rot: yaw_rot(-(b - a).y.atan2((b - a).x)), y0: y - 0.18, y1: y });
                        }
                        if !door && s < 2 && k > 0.3 && k < 0.42 {
                            // boarded up
                            doors::board(out, p, q, l, t, e.out, k);
                        } else if !door && s == 0 {
                            frame.windows.push((p, q, l, t, e.out));
                        }
                    }
                    s += 1;
                }
                if self.b.look.cornice && top >= self.full {
                    let (mid, turn) = (a.lerp(b, 0.5), Quat::from_rotation_y(-(b - a).to_angle()));
                    for (h, deep, tall) in (1..levels).map(|s| (s as f32 * STOREY, 0.07, 0.1)).chain([(self.full - 0.12, 0.3, 0.14), (self.full - 0.4, 0.15, 0.1)]) {
                        out.g(Mat::Concrete).block(up(mid + e.out * deep / 2.0, y0 + h), Vec3::new(w / 2.0 + if i == 0 || i + 1 == e.n { deep / 2.0 } else { 0.0 }, tall, deep / 2.0 + 0.01), turn, self.tint * 1.15);
                    }
                }
                if self.gable && top >= self.full {
                    self.gable_end(out.g(self.skin), a, b, self.tint, false);
                    self.gable_end(out.g(Mat::Planks), b + ib, a + ia, inner * 0.7, false);
                }
            }
        }

        self.dormers(|kind, p| {
            let uv: Vec<Vec2> = p.iter().map(|q| Vec2::new(q.x + q.z, -q.y) / 2.0).collect();
            let (mat, col) = [(self.skin, self.tint), (Mat::Iron, self.roof_tint * soot.max(0.5) * 1.2), (Mat::Gloss, Vec3::splat(0.02))][kind];
            out.g(mat).fan(p, &uv, col);
            if kind == 2 {
                let bar = |g: &mut Geo, a: Vec3, b: Vec3| g.bar(a, b, 0.035, self.trim);
                (0..4).for_each(|i| bar(out.small(Mat::Planks), p[i], p[(i + 1) % 4]));
                bar(out.small(Mat::Planks), (p[0] + p[1]) / 2.0, (p[2] + p[3]) / 2.0);
            }
        });

        for (m, c, h, col) in self.up_on_the_roof(cover) {
            out.solid(m, c, h, -self.u.to_angle(), col * soot.max(0.5));
        }

        // ---- floors, ceilings, rubble and roof
        let floor_mat = if self.b.mat == "iron" { Mat::Planks } else { Mat::Floor };
        for i in i0..i1 {
            for j in j0..j1 {
                let q = self.cell_poly(i, j, None, CELL);
                if q.len() < 3 {
                    continue;
                }
                let c = self.cell_mid(i, j, CELL);
                // ground floor, or the rubble on top of it
                let k = self.corners(i, j);
                let hs = k.map(|p| if is_stair(i, j) { 0.0 } else { self.mound(p) });
                if cellar && is_stair(i, j) {
                    continue;
                }
                if hs.iter().fold(0.0f32, |a, b| a.max(*b)) < 0.12 {
                    out.g(floor_mat).poly(&q, |_| y0 + LIFT, true, Vec3::splat(0.7) * soot);
                    out.shapes.push(Shape::Tile { p: q.clone(), c: y0, g: Vec2::ZERO });
                } else {
                    // two sloped triangles
                    let diag = (k[2] - k[0]).perp().normalize();
                    for (n, t) in [(diag, [0, 1, 2]), (-diag, [0, 2, 3])] {
                        let sign = if n.dot(k[t[0]] + k[t[1]] + k[t[2]] - k[0] * 3.0) > 0.0 { -1.0 } else { 1.0 };
                        let q = self.cell_poly(i, j, Some((n * sign, (n * sign).dot(k[0]))), CELL);
                        if q.len() < 3 {
                            continue;
                        }
                        let (p0, h0) = (k[t[0]], hs[t[0]]);
                        let (e1, e2) = (k[t[1]] - p0, k[t[2]] - p0);
                        let (d1, d2) = (hs[t[1]] - h0, hs[t[2]] - h0);
                        let det = e1.perp_dot(e2);
                        let g = Vec2::new(d1 * e2.y - d2 * e1.y, d2 * e1.x - d1 * e2.x) / det;
                        let c0 = y0 + 0.02 + h0 - g.dot(p0);
                        out.g(Mat::Rubble).poly(&q, |p| c0 + g.dot(p), true, Vec3::splat(0.6) * soot.max(0.5));
                        out.shapes.push(Shape::Tile { p: q, c: c0, g });
                    }
                }
                // wreckage on the rubble
                let deep = hs.iter().sum::<f32>() / 4.0;
                if deep > 0.25 {
                    let mut q = Rng::new(self.seed * 613 + (i * 97 + j + 50_000) as u64);
                    for _ in 0..2 + (deep * 1.5) as i32 {
                        let l = Vec2::new(q.f(), q.f());
                        let p = k[0] + (k[1] - k[0]) * l.x + (k[3] - k[0]) * l.y;
                        if !inside(&self.b.poly, p) {
                            continue;
                        }
                        let h = if l.x > l.y { hs[0] + (hs[1] - hs[0]) * l.x + (hs[2] - hs[1]) * l.y } else { hs[0] + (hs[3] - hs[0]) * l.y + (hs[2] - hs[3]) * l.x };
                        let at = up(p, y0 + h);
                        let d = up(Vec2::from_angle(q.range(0.0, 6.28)), q.range(0.1, 0.9)).normalize();
                        let len = q.range(0.6, 2.2);
                        match q.u() % 9 {
                            0 => {
                                let t = Quat::from_euler(EulerRot::YXZ, q.range(0.0, 6.28), q.range(0.15, 0.7), q.range(-0.3, 0.3));
                                out.g(Mat::Concrete).block(at + Vec3::Y * 0.12, Vec3::new(q.range(0.4, 1.3), 0.1, q.range(0.5, 1.5)), t, grey);
                            }
                            1 => out.g(Mat::Planks).bar(at - d * 0.3, at + d * len, 0.06, Vec3::splat(0.45) * soot),
                            2 => out.g(Mat::Rust).bar(at - d * 0.2, at + d * len, 0.014, Vec3::splat(0.5)),
                            3 => {
                                let t = Quat::from_euler(EulerRot::YXZ, q.range(0.0, 6.28), q.range(-0.4, 0.4), q.range(-0.3, 0.3));
                                out.g(Mat::Iron).block(at + Vec3::Y * 0.15, Vec3::new(q.range(0.4, 0.9), 0.012, q.range(0.6, 1.4)), t, self.roof_tint * 1.6);
                            }
                            n => {
                                let s = q.range(0.08, 0.4);
                                let c = if n == 4 { self.tint } else { grey * 0.9 };
                                chunk(out.g(Mat::Concrete), &mut q, at + Vec3::Y * s * 0.2, Vec3::new(s, s * 0.6, s * 0.8), c);
                            }
                        }
                    }
                }
                for s in 1..=levels {
                    if !has(s, i, j) || (is_stair(i, j) && s < levels) {
                        continue;
                    }
                    let y = y0 + s as f32 * STOREY;
                    let roof = s == levels;
                    let line = self.outline(s, i, j, &q, stairs);
                    let q: Vec<Vec2> = line.iter().map(|l| l.0).collect();
                    // Whole squares in a row are drawn as one.
                    let plain = |j: i32| whole(i, j) && has(s, i, j) && (roof || !is_stair(i, j)) && [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].iter().all(|c| self.brink(s, c.0, c.1, stairs).is_none());
                    let pitched = roof && self.gable;
                    // A pitched roof folds at the ridge.
                    let next = |j: i32| plain(j) && plain(j + 1) && !(pitched && (j == -1 || self.b.look.hip));
                    if !next(j - 1) || !plain(j) {
                        let end = if plain(j) { (j..).find(|&j| !next(j)).unwrap() } else { j };
                        let far = self.corners(i, end);
                        let q = if plain(j) { &[k[0], k[1], far[2], far[3]][..] } else { &q };
                        if pitched {
                            out.g(Mat::Iron).poly(q, |p| y + self.roof(p) + 0.06, true, self.roof_tint * soot.max(0.5) * 1.2);
                            out.g(Mat::Planks).poly(q, |p| y + self.roof(p), false, Vec3::splat(0.4) * soot);
                        } else {
                            out.g(if roof { Mat::Concrete } else { floor_mat }).poly(q, |_| y + LIFT, true, Vec3::splat(0.6) * soot);
                            out.g(Mat::Plaster).poly(q, |_| y - 0.2, false, inner * 0.8);
                        }
                    }
                    if pitched {
                        let m = self.cell_mid(i, j, CELL);
                        let ends = self.b.look.hip.then(|| [self.u, -self.u].into_iter().find(|d| self.roof(m + *d * 0.05) > self.roof(m) + 1e-4)).flatten();
                        let g = if let Some(d) = ends { d * self.rise() / ((self.hi.y - self.lo.y) / 2.0) } else { (if m.dot(self.w) - self.o.dot(self.w) > self.mid_w() { -1.0 } else { 1.0 }) * self.rise() / ((self.hi.y - self.lo.y) / 2.0) * self.w };
                        out.shapes.push(Shape::Tile { p: q.clone(), c: y + self.roof(c) - g.dot(c), g });
                        continue;
                    }
                    out.shapes.push(Shape::Tile { p: q.clone(), c: y, g: Vec2::ZERO });
                    // broken edges
                    for n in 0..line.len() {
                        if line[n].1 {
                            let (a, b) = (q[n], q[(n + 1) % q.len()]);
                            let (a, b) = if (b - a).perp().dot(a.lerp(b, 0.5) - c) > 0.0 { (a, b) } else { (b, a) };
                            out.g(Mat::Concrete).face(up(a, y - 0.2), up(b, y - 0.2), up(b, y), up(a, y), grey);
                            if self.b.mat != "iron" && a.distance(b) > 0.3 && r.chance(0.3) {
                                // bent rebar
                                let m = a.lerp(b, r.f());
                                let d = (m - c).normalize_or_zero();
                                out.g(Mat::Rust).bar(up(m, y - 0.1), up(m + d * r.range(0.3, 0.8), y - r.range(0.0, 0.5)), 0.012, Vec3::splat(0.5));
                            }
                        }
                    }
                }
            }
        }
        if let Some((i, j)) = stairs {
            let dir = self.u;
            let (a, side) = (self.corners(i, j)[0], self.w * CELL);
            for s in -(cellar as i32)..levels - 1 {
                if s >= 0 && !(has(s, i - 1, j) && has(s + 1, i + 2, j)) {
                    break;
                }
                let y = y0 + s as f32 * STOREY;
                let run = CELL * 2.0;
                #[cfg(test)]
                out.stairs.push((a + side / 2.0, dir, y));
                for n in 0..12 {
                    let (t0, t1) = (n as f32 / 12.0, (n + 1) as f32 / 12.0);
                    let (p, q) = (a + dir * run * t0, a + dir * run * t1);
                    let h = y + STOREY * t1;
                    let mid = p.lerp(q, 0.5) + side / 2.0;
                    let yaw = (-dir.y).atan2(dir.x);
                    if n % 2 == 0 {
                        for e in [Vec2::ZERO, side] {
                            out.shapes.push(Shape::Wall { a: p + e, b: p + e + dir * run / 6.0, y0: h - 0.5, y1: h - 0.2 });
                        }
                    }
                    out.g(Mat::Planks).block(up(mid, h - 0.13), Vec3::new(run / 24.0, 0.13, CELL / 2.0 - 0.05), Quat::from_rotation_y(yaw), Vec3::splat(0.6) * soot);
                }
                let g = dir * STOREY / run;
                out.shapes.push(Shape::Tile { p: vec![a, a + dir * run, a + dir * run + side, a + side], c: y - g.dot(a), g });
            }
        }

        // ---- front steps: a ramp from each door down to the street
        for &(ei, i) in &open {
            let e = &self.edges[ei];
            let m = e.at(i).lerp(e.at(i + 1), 0.5);
            #[cfg(test)]
            out.doors.push((m, e.out));
            let drop = |d: f32| y0 - city.ground(m + e.out * d);
            if drop(0.8) < 0.3 {
                continue;
            }
            let mut len = 1.0;
            while drop(len) > len * 0.8 && len < 7.0 {
                len += 0.5;
            }
            let (t, y1) = (e.out.perp() * 0.9, city.ground(m + e.out * len) - 0.1);
            let g = e.out * (y1 - y0) / len;
            let p = [m - t, m + t, m + t + e.out * len, m - t + e.out * len];
            let col = Vec3::splat(0.55);
            out.g(Mat::Concrete).poly(&p, |q| y0 + g.dot(q - m), true, col);
            for (a, b) in [(p[1], p[2]), (p[3], p[0]), (p[2], p[3])] {
                let f = |q: Vec2| y0 + g.dot(q - m);
                out.g(Mat::Concrete).face(up(b, f(b) - 6.0), up(a, f(a) - 6.0), up(a, f(a)), up(b, f(b)), col);
            }
            out.shapes.push(Shape::Tile { p: p.to_vec(), c: y0 - g.dot(m), g });
        }

        // ---- what fell outwards, and what is left of the garden
        let fronts: Vec<(Vec2, Vec2)> = open.iter().map(|&(ei, i)| (self.edges[ei].at(i).lerp(self.edges[ei].at(i + 1), 0.5), self.edges[ei].out)).collect();
        let mut fallen = Rng::new(self.seed + 31);
        for e in &self.edges {
            for i in 0..e.n {
                let lost = 1.0 - e.tops[i] / self.full;
                let m = e.at(i).lerp(e.at(i + 1), 0.5);
                if lost < 0.25 || !fallen.chance(0.25 + lost * 0.35) || fronts.iter().any(|(d, _)| d.distance(m) < 4.5) {
                    continue;
                }
                let rad = fallen.range(1.3, 2.0) + lost * 0.9;
                let p = m + e.out * rad * fallen.range(0.45, 0.8);
                if city.building_at(p).is_none() && city.building_at(m + e.out * (rad * 1.5 + 1.0)).is_none() && city.water(p).is_none() && !cover.kept(p, rad) {
                    let high = (0.35 + 0.28 * self.full / STOREY * lost).min(1.7) * fallen.range(0.7, 1.2);
                    heap(city, out, &mut fallen, p, rad, high, self.tint.lerp(Vec3::splat(0.42), 0.75));
                }
            }
        }
        if self.b.area < 420.0 && self.d.amount < 1.1 && fallen.chance(0.65) {
            let g = fallen.range(3.2, 5.5);
            let c = [(self.lo.x - g, self.lo.y - g), (self.hi.x + g, self.lo.y - g), (self.hi.x + g, self.hi.y + g), (self.lo.x - g, self.hi.y + g)].map(|(x, y)| self.world(Vec2::new(x, y)));
            details::fence(out, &mut fallen, city, cover, c, &fronts);
        }

        // ---- inner walls: the same rooms on every floor
        let mut inner_walls: Vec<(i32, Vec2, Vec2)> = vec![];
        {
            let node = |vert: bool, line: i32, t: i32| {
                let (x, y) = if vert { (line, t) } else { (t, line) };
                self.world(Vec2::new(x as f32 * CELL, self.mid_w() + y as f32 * CELL))
            };
            for p in self.rooms(stairs) {
                let side = |t: i32, k: i32| p.side(t, k);
                let cells: Vec<i32> = (p.lo..p.hi).filter(|t| (0..2).all(|k| whole(side(*t, k).0, side(*t, k).1))).collect();
                // Without room for a door there can be no wall.
                let Some(&door) = cells.get(((r.f() * 0.6 + 0.2) * cells.len() as f32) as usize) else { continue };
                for s in 0..levels {
                    for t in p.lo..p.hi {
                        // It stands on both sides, and carries one at least.
                        let stands = |t: i32| [0, 1].iter().all(|k| has(s, side(t, *k).0, side(t, *k).1)) && [0, 1].iter().any(|k| has(s + 1, side(t, *k).0, side(t, *k).1));
                        if !stands(t) || self.missing(&p, s, t) {
                            continue;
                        }
                        // Room to get on and off the stairs.
                        if p.by_stairs(t, stairs) {
                            continue;
                        }
                        let (mut a, mut b) = (node(p.vert, p.line, t), node(p.vert, p.line, t + 1));
                        let d = (b - a) / CELL;
                        // The outer cells end inside the outer wall.
                        match (inside(&self.b.poly, a), inside(&self.b.poly, b)) {
                            (true, true) => {}
                            (false, false) => continue,
                            (left, _) => {
                                let (mut x, mut y) = if left { (a, b) } else { (b, a) };
                                for _ in 0..12 {
                                    let m = x.lerp(y, 0.5);
                                    if inside(&self.b.poly, m) { x = m } else { y = m }
                                }
                                let end = x - if left { d } else { -d } * 0.1;
                                if left { b = end } else { a = end }
                                if (b - a).dot(d) < 0.05 {
                                    continue;
                                }
                            }
                        }
                        let m = a.lerp(b, 0.5);
                        // Not right behind an outer wall, nor in front of a way in.
                        let near = |p: Vec2, a: Vec2, b: Vec2| p.distance(a.lerp(b, ((p - a).dot(b - a) / a.distance_squared(b).max(1e-6)).clamp(0.0, 1.0)));
                        if self.mound(m) > 0.3 && s == 0
                            || !inside(&self.b.poly, m)
                            || self.hugs(m, d)
                            || s == 0 && open.iter().any(|&(ei, i)| [0.6, 1.3].iter().any(|k| near(self.edges[ei].at(i).lerp(self.edges[ei].at(i + 1), 0.5) - self.edges[ei].out * k, a, b) < 0.75))
                        {
                            continue;
                        }
                        let (lo, hi) = (s as f32 * STOREY, (s + 1) as f32 * STOREY - 0.2);
                        let n = d.perp() * 0.05;
                        let col = inner * if self.b.usage == "office" { 1.0 } else { 0.85 };
                        let mut bit = |a: Vec2, b: Vec2, lo: f32| self.wall(out, Mat::Plaster, a + n, b + n, [n * -2.0; 2], lo, hi, col, col, col, false);
                        let seam = (s, p.vert, p.line, t);
                        if t == door {
                            frame.gates.push((seam, up(m, y0 + lo), d));
                            frame.bits.push(doors::Bit { seam, a, b, whole: true, gate: true });
                            bit(a, m - d * 0.55, lo);
                            bit(m + d * 0.55, b, lo);
                            bit(m - d * 0.55, m + d * 0.55, lo + 2.1);
                            let g = out.g(Mat::Concrete);
                            let (a, b, y) = (m - d * 0.55, m + d * 0.55, y0 + lo + 2.1);
                            g.face(up(a - n, y), up(b - n, y), up(b + n, y), up(a + n, y), col);
                            // casing
                            let turn = Quat::from_rotation_y(-d.y.atan2(d.x));
                            for x in [-0.55, 0.55] {
                                out.small(Mat::Paint).block(up(m + d * x, y0 + lo + 1.05), Vec3::new(0.035, 1.05, 0.075), turn, Vec3::splat(0.3) * soot);
                            }
                            out.small(Mat::Paint).block(up(m, y), Vec3::new(0.62, 0.04, 0.075), turn, Vec3::splat(0.3) * soot);
                        } else {
                            frame.walls.insert(seam);
                            // Broken down where the next bit of it is gone.
                            let ends = [-1, 1].map(|k| (p.lo..p.hi).contains(&(t + k)) && [0, 1].iter().all(|n| inside(&self.b.poly, self.cell_mid(side(t + k, *n).0, side(t + k, *n).1, CELL))) && !stands(t + k));
                            frame.bits.push(doors::Bit { seam, a, b, whole: ends == [false; 2], gate: false });
                            if ends == [false; 2] {
                                // Corners overlap a little, so that none stays open.
                                bit(a - d * 0.04, b + d * 0.04, lo);
                            } else {
                                let mut q = Rng::new(self.seed * 1019 + ((p.line * 211 + t) * 32 + s * 2 + p.vert as i32 + 5_000_000) as u64);
                                let mut end = |gone: bool| if gone { [q.range(0.1, 0.35), q.range(0.45, 0.8)] } else { [1.0, 1.0] };
                                let (l, r) = (end(ends[0]), end(ends[1]));
                                let line = [(-0.02, l[0]), (0.2, l[1]), (0.42, 1.0), (0.58, 1.0), (0.8, r[1]), (1.02, r[0])];
                                for w in line.windows(2) {
                                    let at = [a.lerp(b, w[0].0) + n, a.lerp(b, w[1].0) + n];
                                    self.piece(out, Mat::Plaster, at, [n * -2.0; 2], [lo; 2], [lo + (hi - lo) * w[0].1, lo + (hi - lo) * w[1].1], [w[0].0 < 0.0, w[1].0 > 1.0, true, false], [col; 3]);
                                }
                            }
                        }
                        inner_walls.push((s, a, b));
                    }
                }
            }
        }

        // ---- furniture against the walls, loot on it
        let mut furnished: Vec<(&Furniture, Vec3, f32)> = vec![];
        let mut n = 0u64;
        let mut id = || {
            n += 1;
            self.seed * 4096 + n
        };
        for s in 0..levels {
            let y = y0 + s as f32 * STOREY;
            let mut count = 0;
            for (ei, e) in self.edges.iter().enumerate().filter(|_| !self.homely() || self.locked) {
                let yaw = (-e.out.x).atan2(-e.out.y);
                for i in 0..e.n {
                    let m = e.at(i).lerp(e.at(i + 1), 0.5);
                    let p = m - e.out * 0.75;
                    let (ci, cj) = (((p - self.o).dot(self.u) / CELL).floor() as i32, (((p - self.o).dot(self.w) - self.mid_w()) / CELL).floor() as i32);
                    let blocked = open.contains(&(ei, i)) && s == 0 || stairs.is_some_and(|(a, b)| (cj - b).abs() <= 1 && ci >= a - 2 && ci <= a + 3);
                    if blocked || count >= 9 || self.crest(ei, i).iter().any(|c| c.1 < (s as f32 + 0.8) * STOREY) || !inside(&self.b.poly, p) || !has(s, ci, cj) || self.mound(p) > 0.1 && s == 0 || !r.chance(0.42) {
                        continue;
                    }
                    let burned = self.d.burned && r.chance(0.5);
                    if burned {
                        continue;
                    }
                    let f = r.pick(furniture(&self.b.usage));
                    if f.half.x * 2.0 > e.a.distance(e.b) {
                        continue;
                    }
                    let c = m - e.out * (THICK + 0.06 + f.half.y);
                    if inner_walls.iter().any(|(l, a, b)| *l == s && c.distance(a.lerp(*b, ((c - *a).dot(*b - *a) / a.distance_squared(*b)).clamp(0.0, 1.0))) < f.half.x + 0.1) {
                        continue;
                    }
                    count += 1;
                    let pos = up(m - e.out * (THICK + 0.06 + f.half.y), y);
                    out.shapes.push(Shape::Box { at: pos.xz(), half: f.half, rot: yaw_rot(yaw), y0: y, y1: y + f.height });
                    out.props.push(Prop { id: id(), model: f.model, scale: f.scale, pos, yaw, kind: f.kind, usage: self.b.usage.clone() });
                    furnished.push((f, pos, yaw));
                    if f.surface > 0.0 {
                        for k in 0..2 {
                            if r.chance(0.55) {
                                let item = loot_item(&self.b.usage, &mut r);
                                let along = Vec2::new(yaw.cos(), -yaw.sin()) * f.half.x * (k as f32 - 0.5) * 0.9;
                                out.props.push(item_prop(id(), item, pos + up(along, f.surface), r.range(0.0, 6.28)));
                            }
                        }
                    }
                }
            }
            // somebody's last night, or last month
            for n in 0..(self.b.area / 160.0).ceil().min(4.0) as u64 {
                let (i, j) = (i0 + (r.f() * (i1 - i0) as f32) as i32, j0 + (r.f() * (j1 - j0) as f32) as i32);
                let room = |a: i32, b: i32| whole(i + a, j + b) && has(s, i + a, j + b) && !is_stair(i + a, j + b);
                if r.chance(0.4) && room(0, 0) && room(1, 0) && room(-1, 0) && room(0, 1) && room(0, -1) && !(s == 0 && self.corners(i, j).iter().any(|c| self.mound(*c) > 0.1)) {
                    let p = self.cell_mid(i, j, CELL);
                    frame.kept.push(up(p, y));
                    details::indoors(out, city, &mut r, up(p, y), (1 << 45) | self.seed << 16 | (s as u64) << 10 | n << 6, who);
                }
            }
            // odds and ends on the floor
            for _ in 0..(self.b.area / 40.0).ceil().min(6.0) as i32 {
                let (i, j) = (i0 + (r.f() * (i1 - i0) as f32) as i32, j0 + (r.f() * (j1 - j0) as f32) as i32);
                if whole(i, j) && has(s, i, j) && !is_stair(i, j) && r.chance(0.4) {
                    let p = self.cell_mid(i, j, CELL);
                    let y = if s == 0 { y + self.corners(i, j).iter().map(|c| self.mound(*c)).sum::<f32>() / 4.0 } else { y };
                    let item = loot_item(&self.b.usage, &mut r);
                    out.props.push(item_prop(id(), item, up(p, y + 0.02), r.range(0.0, 6.28)));
                }
            }
        }
        self.leftovers(&furnished, [i0, i1, j0, j1], out);
        crate::cellars::build(self, city, out);
        // What the stories need, just inside the door or on top of what is left.
        let name = self.b.name.as_deref().unwrap_or("");
        let (o, d) = open.first().map_or((self.b.centre, Vec2::X), |&(ei, i)| (self.edges[ei].at(i).lerp(self.edges[ei].at(i + 1), 0.5), -self.edges[ei].out));
        // Nothing lying over it.
        let clear = |out: &Built, p: Vec2| inside(&self.b.poly, p) && !out.geo.iter().chain(&out.small).flat_map(|g| &g.blocks).any(|(c, h, _)| (c.y - y0 - self.mound(p)).abs() < 2.0 && c.xz().distance(p) < h.length() + 0.25);
        let notes = || NOTES.iter().enumerate().filter(|(_, n)| !name.is_empty() && n.place == name).map(|n| n.0);
        let paper = |n: usize, pos: Vec3| Prop { id: (1 << 40) + 3700 + n as u64, model: "clipboard", scale: 1.0, pos, yaw: 0.4, kind: PropKind::Note(n), usage: String::new() };
        let mut used: Vec<Vec2> = vec![];
        let mut spot = |out: &Built| {
            let p = (3..20).flat_map(|k| [0.0, 0.5, -0.5, 1.0, -1.0].map(|a| o + Vec2::from_angle(a).rotate(d) * k as f32 * 0.4)).find(|p| clear(out, *p) && used.iter().all(|u| u.distance(*p) > 0.7)).unwrap_or(o + d * 1.7);
            used.push(p);
            up(p, y0 + self.mound(p) + 0.03)
        };
        for item in stories::finds(self.b) {
            let p = spot(out);
            out.props.push(item_prop((1 << 40) + 90 + item as u64, item, p, 0.4));
        }
        if name != stories::BED.1 && name != stories::CELL_FOUR.1 {
            notes().for_each(|n| out.props.push(paper(n, spot(out))));
            return;
        }
        // Places on the ground floor with room all round, those furthest in first.
        let mut roomy: Vec<Vec2> = (i0..i1).flat_map(|i| (j0..j1).map(move |j| (i, j))).filter(|&(i, j)| [(0, 0), (-1, 0), (0, -1), (-1, -1)].iter().all(|(a, b)| whole(i + a, j + b) && !is_stair(i + a, j + b))).map(|(i, j)| self.corners(i, j)[0]).collect();
        roomy.retain(|p| self.mound(*p) < 0.05 && clear(out, *p) && out.props.iter().all(|q| q.pos.y > y0 + STOREY - 0.5 || matches!(q.kind, PropKind::Item(_)) || q.pos.xz().distance(*p) > 1.4) && inner_walls.iter().all(|(s, a, b)| *s > 0 || edge(&[*a, *b], *p) > 1.1));
        roomy.sort_by(|a, b| b.distance(o).total_cmp(&a.distance(o)));
        let Some(&p) = roomy.first() else { return };
        if name == stories::BED.1 {
            out.props.retain(|q| !(matches!(q.kind, PropKind::Item(_)) && q.pos.xz().distance(p) < 1.2 && q.pos.y < y0 + STOREY - 0.5));
            let (half, yaw) = (Vec2::new(0.96, 0.43), -self.u.to_angle());
            out.shapes.push(Shape::Box { at: p, half, rot: yaw_rot(yaw), y0, y1: y0 + 0.5 });
            out.props.push(Prop { id: stories::BED.0, model: "bed", scale: 1.0, pos: up(p, y0), yaw, kind: PropKind::Bed, usage: String::new() });
            notes().for_each(|n| out.props.push(paper(n, up(p - self.u * 0.62, y0 + 0.62))));
        } else {
            out.sleepers.push(Spawn { id: stories::CELL_FOUR.0, kind: Kind::Draugur, at: up(p, y0) });
            // Far enough off to be fetched without waking him.
            if let Some(q) = roomy.iter().filter(|q| q.distance(p) > 8.0).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))) {
                for k in 0..3u64 {
                    out.props.push(item_prop(stories::CELL_FOUR.0 + 1 + k, Item::RadFlush, up(*q + Vec2::from_angle(k as f32 * 2.1) * 0.2, y0 + 0.02), k as f32));
                }
            }
        }
    }

    /// The walls between the rooms, the same on every floor.
    fn rooms(&self, stairs: Option<(i32, i32)>) -> Vec<Part> {
        let mut parts = vec![];
        if self.b.area > 40.0 && self.b.usage != "workshop" {
            let mut r = Rng::new(self.seed + 0x3011);
            let (i0, i1, j0, j1) = self.range(CELL);
            let hall = matches!(&*self.b.usage, "shop" | "food" | "bar" | "church");
            let big = if hall { 6 } else { 3 + (r.u() % 2) as i32 };
            let (w, h) = (i1 - i0, j1 - j0);
            if !hall && w.min(h) >= 6 && w.max(h) >= 8 {
                // A corridor down the middle, with rooms off it.
                let vert = h > w;
                let (lo, hi, a, b) = if vert { (j0, j1, i0, i1) } else { (i0, i1, j0, j1) };
                // Beside the stairs, when it can be.
                let mut mid = (a + b) / 2;
                if let Some((_, y)) = stairs && !vert {
                    mid = if y + 2 <= b - 2 { y + 1 } else { y - 1 };
                    mid = mid.clamp(a + 2, b - 3);
                }
                for (line, x, y) in [(mid, a, mid), (mid + 1, mid + 1, b)] {
                    let mut at = lo;
                    while at < hi {
                        let mut to = at + 3 + (r.u() % 2) as i32;
                        if hi - to < 3 {
                            to = hi;
                        }
                        parts.push(Part { vert, line, lo: at, hi: to });
                        if to < hi {
                            parts.push(Part { vert: !vert, line: to, lo: x, hi: y });
                        }
                        let q = if vert { [x, y, at, to] } else { [at, to, x, y] };
                        divide(&mut r, &mut parts, q, 5);
                        at = to;
                    }
                }
            } else {
                divide(&mut r, &mut parts, [i0, i1, j0, j1], big);
            }
        }
        parts
    }
    /// Would a wall here, along d, be right behind an outer one?
    fn hugs(&self, m: Vec2, d: Vec2) -> bool {
        self.edges.iter().any(|e| e.out.dot(d).abs() < 0.7 && edge(&[e.a, e.b], m) < 0.8)
    }
    /// Has this bit of a wall between rooms been knocked down?
    fn missing(&self, p: &Part, s: i32, t: i32) -> bool {
        self.d.amount > 0.4 && Rng::new(self.seed * 1013 + ((p.line * 211 + t) * 32 + s * 2 + p.vert as i32 + 5_000_000) as u64).chance(self.d.amount * 0.3)
    }

    /// Computers and disks on the tables, and whatever sleeps on the floors. These have dice of their own, so that
    /// nothing else moves.
    fn leftovers(&self, furnished: &[(&Furniture, Vec3, f32)], [i0, i1, j0, j1]: [i32; 4], out: &mut Built) {
        let mut r = self.screens(furnished, out);
        // One kind to a house, on one floor.
        if self.b.area < 45.0 || !r.chance(0.3) {
            return;
        }
        let kind = *r.pick(&[Kind::Spider, Kind::Spider, Kind::Beetle, Kind::Beetle, Kind::Draugur]);
        let s = (r.u() % self.b.levels.min(3) as u64) as i32;
        let stairs = self.stairs();
        let mut beds = vec![];
        for k in 0..1 + r.u() % 3 {
            let spot = (0..12).map(|_| (i0 + (r.f() * (i1 - i0) as f32) as i32, j0 + (r.f() * (j1 - j0) as f32) as i32)).find(|&(i, j)| {
                !beds.contains(&(i, j)) && self.whole(i, j) && self.has(s, i, j) && self.has(s + 1, i, j) && !stairs.is_some_and(|(a, b)| j == b && (a - 1..=a + 2).contains(&i)) && !(s == 0 && self.corners(i, j).iter().any(|c| self.mound(*c) > 0.1))
            });
            if let Some((i, j)) = spot {
                beds.push((i, j));
                out.sleepers.push(Spawn { id: 1 << 48 | self.seed << 4 | k, kind, at: up(self.cell_mid(i, j, CELL), self.y0 + s as f32 * STOREY) });
            }
        }
    }

    /// Computers and disks, for `leftovers`. Returns its dice.
    pub fn screens(&self, furnished: &[(&Furniture, Vec3, f32)], out: &mut Built) -> Rng {
        let mut r = Rng::new(self.seed * 77 + 1983);
        let mut id = 1u64 << 47 | self.seed << 12;
        let (known, often) = (computers::known(self.b), match &*self.b.usage {
            "home" => 0.09,
            "food" | "bar" | "church" | "shop" | "hotel" => 0.25,
            _ => 0.4,
        });
        let mut screens = 0;
        for &(f, pos, yaw) in furnished.iter().filter(|f| f.0.half.x >= 0.9 && f.0.surface > 0.0) {
            id += 2;
            let at = |x: f32, z: f32| pos + Quat::from_rotation_y(yaw) * Vec3::new(x, f.surface, z);
            if r.chance(often) || known && screens == 0 {
                let disk = r.chance(0.4).then(|| computers::disk(self.b, &mut r));
                // Clear the desk for it.
                out.props.retain(|p| !(matches!(p.kind, PropKind::Item(_)) && p.pos.distance(at(0.0, 0.0)) < f.half.x));
                out.props.push(Prop { id, model: "terminal", scale: 1.0, pos: at(r.range(-0.25, 0.25), 0.02 - (0.33 - f.half.y).max(0.0)), yaw: yaw + r.range(-0.2, 0.2), kind: PropKind::Computer(computers::page(self.b, screens > 0, &mut r), disk), usage: String::new() });
                screens += 1;
            } else if r.chance(often * 0.45) {
                out.props.push(Prop { id, model: "floppy", scale: 1.3, pos: at(r.range(-0.1, 0.1), f.half.y * 0.45), yaw: r.range(0.0, 6.28), kind: PropKind::Disk(computers::disk(self.b, &mut r)), usage: String::new() });
            }
        }
        r
    }

    /// Wall slab with collision, `inn` thick at either end; the side it starts from is on the right of a to b. Heights are relative to the ground floor.
    #[allow(clippy::too_many_arguments)]
    fn wall(&self, out: &mut Built, m: Mat, a: Vec2, b: Vec2, inn: [Vec2; 2], lo: f32, hi: f32, co: Vec3, ci: Vec3, cap: Vec3, open_top: bool) {
        if hi - lo < 0.02 || a.distance_squared(b) < 1e-4 {
            return;
        }
        let (l, h) = (self.y0 + lo, self.y0 + hi);
        let (a2, b2) = (a + inn[0], b + inn[1]);
        let g = out.g(Mat::Concrete);
        g.face(up(b, l), up(b2, l), up(b2, h), up(b, h), cap);
        g.face(up(a2, l), up(a, l), up(a, h), up(a2, h), cap);
        self.between(out, m, a, b, inn, lo, hi, co, ci, cap, open_top);
    }
    /// A piece of wall whose top and bottom may slope: heights at a and at b. Says which of its narrow sides show: a, b, top, bottom.
    #[allow(clippy::too_many_arguments)]
    fn piece(&self, out: &mut Built, m: Mat, [a, b]: [Vec2; 2], inn: [Vec2; 2], lo: [f32; 2], hi: [f32; 2], show: [bool; 4], [co, ci, cap]: [Vec3; 3]) {
        if (hi[0] - lo[0]).max(hi[1] - lo[1]) < 0.03 || a.distance_squared(b) < 1e-4 {
            return;
        }
        let (l, h) = (lo.map(|y| self.y0 + y), hi.map(|y| self.y0 + y));
        let (a2, b2) = (a + inn[0], b + inn[1]);
        let o = (a.x + a.y) * 0.37;
        let pane = |g: &mut Geo, p: Vec2, q: Vec2, l: [f32; 2], h: [f32; 2], col: Vec3| {
            let u = p.distance(q) / 2.0;
            let v = |y: f32| (self.y0 - y) / 2.0;
            g.quad([up(p, l[0]), up(q, l[1]), up(q, h[1]), up(p, h[0])], [Vec2::new(o, v(l[0])), Vec2::new(o + u, v(l[1])), Vec2::new(o + u, v(h[1])), Vec2::new(o, v(h[0]))], col);
        };
        pane(out.g(m), a, b, l, h, co);
        pane(out.g(Mat::Plaster), b2, a2, [l[1], l[0]], [h[1], h[0]], ci);
        let g = out.g(Mat::Concrete);
        if show[0] {
            g.face(up(a2, l[0]), up(a, l[0]), up(a, h[0]), up(a2, h[0]), cap);
        }
        if show[1] {
            g.face(up(b, l[1]), up(b2, l[1]), up(b2, h[1]), up(b, h[1]), cap);
        }
        if show[2] {
            g.face(up(a, h[0]), up(b, h[1]), up(b2, h[1]), up(a2, h[0]), cap);
        }
        if show[3] {
            g.face(up(a2, l[0]), up(b2, l[1]), up(b, l[1]), up(a, l[0]), cap);
        }
        out.shapes.push(Shape::Wall { a: a + inn[0] / 2.0, b: b + inn[1] / 2.0, y0: (l[0] + l[1]) / 2.0, y1: (h[0] + h[1]) / 2.0 });
    }
    /// The storey of a panel in which it has broken off, with what is left round its opening: from, to, sill and head.
    #[allow(clippy::too_many_arguments)]
    fn torn(&self, out: &mut Built, m: Mat, [a, b]: [Vec2; 2], [ia, ib]: [Vec2; 2], s: i32, crest: &[(f32, f32)], hole: Option<[f32; 4]>, col: [Vec3; 3]) {
        let y = s as f32 * STOREY;
        let most = if s + 1 == self.b.levels as i32 { 99.0 } else { STOREY };
        let top = |x: f32| (level(crest, x) - y).clamp(0.0, most);
        let mut xs: Vec<f32> = crest.iter().map(|c| c.0).chain(hole.iter().flat_map(|h| [h[0], h[1]])).collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup_by(|a, b| *a - *b < 0.01);
        // Where it is whole, or all gone, there is nothing to divide.
        let mut n = 1;
        while n + 1 < xs.len() {
            let t = [xs[n - 1], xs[n], xs[n + 1]].map(top);
            if !hole.is_some_and(|h| (h[0] - xs[n]).abs().min((h[1] - xs[n]).abs()) < 0.011) && (t.iter().all(|t| *t >= most) || t.iter().all(|t| *t <= 0.0)) {
                xs.remove(n);
            } else {
                n += 1;
            }
        }
        // Nothing stays over an opening unless both sides of it do.
        let over = |[p, q, _, head]: [f32; 4]| xs.iter().filter(|x| **x >= p - 0.01 && **x <= q + 0.01).all(|x| top(*x) > head + 0.2);
        let inn = ia.lerp(ib, 0.5).normalize_or_zero() * THICK;
        let within = |x: f32| hole.is_some_and(|h| x > h[0] && x < h[1]);
        for w in xs.windows(2) {
            let (p, q, mid) = (w[0], w[1], (w[0] + w[1]) / 2.0);
            let at = [a.lerp(b, p), a.lerp(b, q)];
            let ins = [if p <= 0.0 { ia } else { inn }, if q >= 1.0 { ib } else { inn }];
            let t = [top(p), top(q)];
            let free = t[0].min(t[1]) < most - 0.01;
            let mut bit = |lo: f32, t: [f32; 2], show: [bool; 4]| self.piece(out, m, at, ins, [y + lo; 2], t.map(|t| y + t.max(lo)), show, col);
            if within(mid) {
                let [_, _, sill, head] = hole.unwrap();
                bit(0.0, t.map(|t| t.min(sill)), [false, false, true, false]);
                if over(hole.unwrap()) {
                    bit(head, t, [false, false, free, true]);
                }
            } else {
                bit(0.0, t, [within(p - 0.02), within(q + 0.02), free, false]);
            }
        }
    }
    /// A storey of a panel with a hole blown through it.
    #[allow(clippy::too_many_arguments)]
    fn blown(&self, out: &mut Built, m: Mat, [a, b]: [Vec2; 2], [ia, ib]: [Vec2; 2], y: f32, seed: u64, col: [Vec3; 3]) {
        let mut r = Rng::new(seed);
        let inn = ia.lerp(ib, 0.5).normalize_or_zero() * THICK;
        let (l, h) = (r.range(0.4, 2.3), r.range(0.4, 2.3));
        let (from, to) = (r.range(0.03, 0.3), r.range(0.7, 0.97));
        // Across, and how far up it starts and ends.
        let p = [
            (0.0, l, l), (from, l, l),
            (from + r.range(0.03, 0.22), r.range(0.2, 0.9), r.range(1.7, 2.8)),
            (to - r.range(0.03, 0.2), r.range(0.2, 1.1), r.range(1.8, 2.8)),
            (to, h, h), (1.0, h, h),
        ];
        for (n, w) in p.windows(2).enumerate() {
            let at = [a.lerp(b, w[0].0), a.lerp(b, w[1].0)];
            let ins = [if n == 0 { ia } else { inn }, if n == 4 { ib } else { inn }];
            if n == 0 || n == 4 {
                self.piece(out, m, at, ins, [y; 2], [y + STOREY; 2], [false; 4], col);
            } else {
                self.piece(out, m, at, ins, [y; 2], [y + w[0].1, y + w[1].1], [false, false, true, false], col);
                self.piece(out, m, at, ins, [y + w[0].2, y + w[1].2], [y + STOREY; 2], [false, false, false, true], col);
            }
        }
    }
    /// The same with other walls against both ends, so that those can be left out.
    #[allow(clippy::too_many_arguments)]
    fn between(&self, out: &mut Built, m: Mat, a: Vec2, b: Vec2, inn: [Vec2; 2], lo: f32, hi: f32, co: Vec3, ci: Vec3, cap: Vec3, open_top: bool) {
        if hi - lo < 0.02 {
            return;
        }
        let (l, h) = (self.y0 + lo, self.y0 + hi);
        out.g(m).face(up(a, l), up(b, l), up(b, h), up(a, h), co);
        if self.b.look.stone && lo >= 0.0 && a.distance(b) > 0.05 {
            // Mortar between the courses, and between every other stone of each.
            let (o, u, len) = ((b - a).perp().normalize() * -0.008, (b - a).normalize(), a.distance(b));
            let (from, g) = (a.dot(u), out.small(Mat::Paint));
            for k in (lo / 0.42).floor() as i32..(hi / 0.42).ceil() as i32 {
                let (y0, y1) = (k as f32 * 0.42, (k + 1) as f32 * 0.42);
                if y0 > lo && y0 + 0.02 < hi {
                    let [p, q] = [a + o, b + o];
                    g.face(up(p, self.y0 + y0), up(q, self.y0 + y0), up(q, self.y0 + y0 + 0.02), up(p, self.y0 + y0 + 0.02), co * 2.2);
                }
                let shift = (k & 1) as f32 * 0.45;
                for i in ((from - shift) / 0.9).ceil() as i32..=((from + len - shift - 0.02) / 0.9).floor() as i32 {
                    let p = a + u * (i as f32 * 0.9 + shift - from) + o;
                    let (y0, y1) = (self.y0 + y0.max(lo), self.y0 + y1.min(hi));
                    g.face(up(p, y0), up(p + u * 0.02, y0), up(p + u * 0.02, y1), up(p, y1), co * 2.2);
                }
            }
        }
        let (a2, b2) = (a + inn[0], b + inn[1]);
        out.g(Mat::Plaster).face(up(b2, l), up(a2, l), up(a2, h), up(b2, h), ci);
        if open_top {
            out.g(Mat::Concrete).face(up(a, h), up(b, h), up(b2, h), up(a2, h), cap);
        }
        out.shapes.push(Shape::Wall { a: a + inn[0] / 2.0, b: b + inn[1] / 2.0, y0: l, y1: h });
    }
}

/// How high a broken edge is at x.
fn level(crest: &[(f32, f32)], x: f32) -> f32 {
    let k = crest.windows(2).position(|c| x <= c[1].0 + 1e-5).unwrap_or(crest.len() - 2);
    let (p, q) = (crest[k], crest[k + 1]);
    p.1 + (q.1 - p.1) * ((x - p.0) / (q.0 - p.0)).clamp(0.0, 1.0)
}

/// A wall between rooms, along a line of the grid of cells.
struct Part {
    vert: bool,
    line: i32,
    lo: i32,
    hi: i32,
}
impl Part {
    /// The cells on either side of it, `t` along.
    fn side(&self, t: i32, k: i32) -> (i32, i32) {
        if self.vert { (self.line - k, t) } else { (t, self.line - k) }
    }
    /// In the way of getting on and off the stairs?
    fn by_stairs(&self, t: i32, stairs: Option<(i32, i32)>) -> bool {
        let p = self;
        stairs.is_some_and(|(a, b)| if p.vert { p.line >= a - 1 && p.line <= a + 3 && (t - b).abs() <= 1 } else { p.line >= b && p.line <= b + 1 && t >= a - 1 && t <= a + 2 || (p.line == b - 1 || p.line == b + 2) && (t == a - 1 || t == a + 2) })
    }
}
/// Split a block of cells (x from, to, y from, to) into rooms no more than `big` cells long.
fn divide(r: &mut Rng, parts: &mut Vec<Part>, [x0, x1, y0, y1]: [i32; 4], big: i32) {
    let (w, h) = (x1 - x0, y1 - y0);
    if w.max(h) <= big || w.max(h) < 4 {
        return;
    }
    let vert = w > h || w == h && r.chance(0.5);
    let (lo, hi) = if vert { (x0, x1) } else { (y0, y1) };
    let line = lo + 2 + (r.f() * (hi - lo - 3) as f32) as i32;
    let (a, b) = if vert {
        parts.push(Part { vert, line, lo: y0, hi: y1 });
        ([x0, line, y0, y1], [line, x1, y0, y1])
    } else {
        parts.push(Part { vert, line, lo: x0, hi: x1 });
        ([x0, x1, y0, line], [x0, x1, line, y1])
    };
    divide(r, parts, a, big);
    divide(r, parts, b, big);
}

pub fn far_poly(g: &mut Geo, p: &[Vec2], y: impl Fn(Vec2) -> f32, c: Vec3, kind: Vec2) {
    let flat: Vec<f32> = p.iter().flat_map(|v| [v.x, v.y]).collect();
    for t in earcutr::earcut(&flat, &[], 2).unwrap_or_default().chunks_exact(3) {
        let mut q = [p[t[0]], p[t[1]], p[t[2]]];
        if (q[1] - q[0]).perp_dot(q[2] - q[0]) > 0.0 {
            q.swap(1, 2);
        }
        g.fan(&q.map(|v| up(v, y(v))), &[kind; 3], c);
    }
}

pub fn item_prop(id: u64, item: Item, pos: Vec3, yaw: f32) -> Prop {
    let d = item.def();
    Prop { id, model: d.model, scale: d.scale, pos: pos + Vec3::Y * d.lift, yaw, kind: PropKind::Item(item), usage: String::new() }
}

pub struct Furniture {
    pub model: &'static str,
    pub half: Vec2,
    pub height: f32,
    pub scale: f32,
    /// Height items can sit at, 0 = none.
    pub surface: f32,
    pub kind: PropKind,
}
const fn f(model: &'static str, x: f32, z: f32, height: f32, surface: f32, kind: PropKind) -> Furniture {
    Furniture { model, half: Vec2::new(x, z), height, scale: 1.0, surface, kind }
}
use PropKind::{Bed, Bench, Container, Scenery};
const HOME: &[Furniture] = &[
    f("armchair", 0.42, 0.4, 1.0, 0.0, Scenery),
    f("sofa", 0.78, 0.35, 0.8, 0.0, Scenery),
    f("table", 0.9, 0.33, 0.55, 0.55, Scenery),
    f("table", 0.9, 0.33, 0.55, 0.55, Scenery),
    f("shelf", 0.5, 0.14, 2.08, 0.0, Scenery),
    f("cabinet", 0.6, 0.35, 1.2, 0.0, Container),
    f("cabinet", 0.6, 0.35, 1.2, 0.0, Container),
    f("bookshelf", 0.69, 0.29, 2.06, 0.0, Scenery),
    f("stove", 0.36, 0.3, 0.86, 0.86, Container),
    f("bed", 0.96, 0.43, 0.5, 0.0, Bed),
    f("television", 0.3, 0.24, 0.46, 0.0, Scenery),
    f("bin", 0.31, 0.28, 0.9, 0.0, Container),
];
/// What can be searched, slept in or worked at in a furnished home. See homes.rs.
pub const USED: &[Furniture] = &[
    f("fridge", 0.31, 0.33, 1.5, 0.0, Container),
    f("stove", 0.36, 0.3, 0.86, 0.86, Container),
    f("cabinet", 0.6, 0.35, 1.2, 0.0, Container),
    f("wardrobe", 0.53, 0.3, 1.95, 0.0, Container),
    f("drawers", 0.42, 0.23, 0.85, 0.85, Container),
    f("bin", 0.31, 0.28, 0.9, 0.0, Container),
    f("bed", 0.96, 0.43, 0.5, 0.0, Bed),
    f("double_bed", 0.77, 1.0, 0.5, 0.0, Bed),
    f("desk", 1.0, 0.48, 0.79, 0.79, Container),
    f("table", 0.9, 0.33, 0.55, 0.55, Scenery),
    f("shop_counter", 0.83, 0.32, 0.92, 0.92, Container),
    f("bar_counter", 0.8, 0.32, 1.08, 1.08, Container),
    f("drinks_cooler", 0.36, 0.33, 1.96, 0.0, Container),
    f("filing_cabinet", 0.24, 0.31, 1.32, 1.32, Container),
];
/// The end of a counter, for a computer to stand on.
pub static TILL: Furniture = f("shop_counter", 0.9, 0.32, 0.92, 0.92, Container);
const OFFICE: &[Furniture] = &[
    f("desk", 1.0, 0.48, 0.79, 0.79, Container),
    f("desk", 1.0, 0.48, 0.79, 0.79, Container),
    f("chair", 0.22, 0.28, 0.9, 0.0, Scenery),
    f("shelf", 0.5, 0.14, 2.08, 0.0, Scenery),
    f("bookshelf", 0.69, 0.29, 2.06, 0.0, Scenery),
    f("bin", 0.31, 0.28, 0.9, 0.0, Container),
];
const WORK: &[Furniture] = &[
    f("tool_chest", 0.36, 0.18, 0.4, 0.0, Container),
    f("tool_chest", 0.36, 0.18, 0.4, 0.0, Container),
    f("workbench", 0.66, 0.38, 0.96, 0.0, Bench),
    f("workbench", 0.66, 0.38, 0.96, 0.0, Bench),
    f("barrel", 0.28, 0.28, 0.87, 0.0, Scenery),
    f("crate", 0.41, 0.21, 0.34, 0.34, Container),
    f("desk", 1.0, 0.48, 0.79, 0.79, Container),
    f("tyre", 0.3, 0.1, 0.5, 0.0, Scenery),
];
const FOOD: &[Furniture] = &[
    f("table", 0.9, 0.33, 0.55, 0.55, Scenery),
    f("table", 0.9, 0.33, 0.55, 0.55, Scenery),
    f("chair", 0.22, 0.28, 0.9, 0.0, Scenery),
    f("stove", 0.36, 0.3, 0.86, 0.86, Container),
    f("cabinet", 0.6, 0.35, 1.2, 0.0, Container),
    f("bin", 0.31, 0.28, 0.9, 0.0, Container),
];
pub fn furniture(usage: &str) -> &'static [Furniture] {
    match usage {
        "workshop" => WORK,
        "food" | "bar" => FOOD,
        "office" | "school" | "police" | "medical" | "church" => OFFICE,
        _ => HOME,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{HEIGHT, RADIUS, slide};
    use std::collections::HashSet;

    #[test]
    fn houses_have_computers_and_sleepers() {
        let (city, blast, mut cover) = crate::world::make();
        let (church, sites) = (crate::landmarks::Church::new(&city), crate::landmarks::Sites::find(&city, &blast));
        let (_, scenes) = crate::world::lay_out(&city, &blast, &cover, &church, &sites);
        cover.kept = details::kept(&scenes);
        let (mut screens, mut full, mut disks, mut asleep, mut named) = (0, 0, 0, 0, 0);
        let mut ids = HashSet::new();
        for (i, b) in city.buildings.iter().enumerate() {
            let mut out = Built::default();
            Plan::new(&city, &blast, i).near(&city, &blast, &cover, &mut out);
            for p in &out.props {
                match p.kind {
                    PropKind::Computer(_, d) => {
                        screens += 1;
                        named += (computers::known(b)) as i32;
                        full += d.is_some() as i32;
                        assert!(ids.insert(p.id) && ids.insert(p.id + 1));
                    }
                    PropKind::Disk(_) => {
                        disks += 1;
                        assert!(ids.insert(p.id));
                    }
                    _ => {}
                }
            }
            for s in &out.sleepers {
                asleep += 1;
                assert!(ids.insert(s.id) && inside(&b.poly, s.at.xz()));
            }
        }
        println!("{screens} computers ({named} in well-known places, {full} with a disk in), {disks} loose disks, {asleep} asleep");
        assert!(screens > 200 && full > 60 && disks > 60 && asleep > 500 && named > 4);
    }

    /// Every slab can be followed to a wall, inner or outer, and no wall towers over what is beside it.
    #[test]
    fn ruins_hold_themselves_up() {
        let (city, blast, _) = crate::world::make();
        let (mut slabs, mut fell, mut adrift, mut towers, mut panels) = (0, 0, 0, 0, 0);
        for i in 0..city.buildings.len() {
            let p = Plan::new(&city, &blast, i);
            let levels = p.b.levels as i32;
            fell += (p.shed.iter().sum::<f32>() * levels as f32).round() as i32;
            let tops: Vec<(Vec2, f32)> = p.edges.iter().flat_map(|e| (0..e.n).map(|i| (e.at(i).lerp(e.at(i + 1), 0.5), e.tops[i]))).collect();
            panels += tops.len();
            for (k, a) in tops.iter().enumerate() {
                let b = tops[(k + 1) % tops.len()];
                towers += ((a.1 - b.1).abs() > 4.0 * a.0.distance(b.0) + 0.01) as i32;
            }
            if p.floors.is_empty() {
                continue;
            }
            let (i0, i1, j0, j1) = p.range(CELL);
            let rooms = p.rooms(p.stairs());
            for s in 1..=levels {
                let here: HashSet<(i32, i32)> = (i0..i1).flat_map(|i| (j0..j1).map(move |j| (i, j))).filter(|c| p.has(s, c.0, c.1) && inside(&p.b.poly, p.cell_mid(c.0, c.1, CELL))).collect();
                slabs += here.len();
                let mut todo: Vec<(i32, i32)> = here.iter().copied().filter(|c| {
                    let m = p.cell_mid(c.0, c.1, CELL);
                    p.panels().any(|(a, b, _, top)| top > s as f32 * STOREY - 0.4 && edge(&[a, b], m) < CELL * 1.5) || rooms.iter().any(|r| (r.lo..r.hi).any(|t| r.side(t, 0) == *c || r.side(t, 1) == *c))
                }).collect();
                let mut seen: HashSet<(i32, i32)> = todo.iter().copied().collect();
                while let Some(c) = todo.pop() {
                    for d in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                        let n = (c.0 + d.0, c.1 + d.1);
                        if here.contains(&n) && seen.insert(n) {
                            todo.push(n);
                        }
                    }
                }
                adrift += here.len() - seen.len();
            }
        }
        println!("{slabs} slabs in damaged houses, {fell} more came down for want of support, {adrift} adrift; {towers} towers in {panels} panels");
        assert!(adrift == 0 && towers == 0 && slabs > 20_000);
    }

    /// Looks at what was built: under every piece of slab that hangs together there is a wall that reaches it.
    #[test]
    fn no_slab_floats() {
        let (city, blast, cover) = crate::world::make();
        let (mut pieces, mut afloat) = (0, 0);
        for i in (0..city.buildings.len()).step_by(4) {
            let p = Plan::new(&city, &blast, i);
            if p.floors.is_empty() {
                continue;
            }
            let mut b = Built::default();
            p.near(&city, &blast, &cover, &mut b);
            let walls: Vec<(Vec2, Vec2, f32, f32)> = b.shapes.iter().filter_map(|s| if let Shape::Wall { a, b, y0, y1 } = s { Some((*a, *b, *y0, *y1)) } else { None }).collect();
            let (i0, i1, j0, j1) = p.range(CELL);
            for s in 1..=p.b.levels as i32 {
                let y = p.y0 + s as f32 * STOREY;
                let carried: HashSet<(i32, i32)> = walls.iter().filter(|w| w.2 < y - 0.3 && w.3 > y - 0.6).flat_map(|w| (0..=6).map(|k| w.0.lerp(w.1, k as f32 / 6.0)).flat_map(|m| [p.u, -p.u, p.w, -p.w].map(|d| p.cell_at(m + d * 0.25)))).collect();
                let mut left: HashSet<(i32, i32)> = (i0..i1).flat_map(|i| (j0..j1).map(move |j| (i, j))).filter(|c| p.has(s, c.0, c.1) && p.cell_poly(c.0, c.1, None, CELL).len() > 2).collect();
                while let Some(&c) = left.iter().next() {
                    let (mut todo, mut held, mut n) = (vec![c], false, 0);
                    left.remove(&c);
                    while let Some(c) = todo.pop() {
                        n += 1;
                        held |= carried.contains(&c);
                        todo.extend([(1, 0), (0, 1), (-1, 0), (0, -1)].iter().map(|d| (c.0 + d.0, c.1 + d.1)).filter(|c| left.remove(c)));
                    }
                    pieces += 1;
                    if !held {
                        afloat += 1;
                        println!("afloat: building {i} at {:.0}, level {s} of {}, {n} cells", p.cell_mid(c.0, c.1, CELL), p.b.levels);
                    }
                }
            }
        }
        println!("{afloat} of {pieces} pieces of slab afloat");
        assert!(afloat * 200 < pieces);
    }

    /// Walk a body straight, following the ground, and return where it ends up.
    fn walk(city: &City, solids: &Solids, mut p: Vec3, dir: Vec2, dist: f32) -> Vec3 {
        for _ in 0..(dist / 0.07) as i32 {
            p = slide(city, solids, p, dir * 0.07, RADIUS, HEIGHT);
            p.y = solids.floor(city, p.xz(), p.y + 0.5).max(p.y - 0.15);
        }
        p
    }

    #[test]
    fn doors_and_stairs_are_walkable() {
        let (city, blast, cover) = crate::world::make();
        let (mut doors, mut doors_ok, mut stairs, mut stairs_ok, mut no_door) = (0, 0, 0, 0, 0);
        for i in (0..city.buildings.len()).step_by(3) {
            if blast.damage[i].amount > 0.5 || city.buildings[i].area < 40.0 {
                continue;
            }
            let mut b = Built::default();
            Plan::new(&city, &blast, i).near(&city, &blast, &cover, &mut b);
            if b.rooms.2 > 0 {
                continue;
            }
            let mut solids = Solids::default();
            b.shapes.into_iter().for_each(|s| solids.add(1, s));
            solids.harden(&city, 1, b.geo.iter());
            no_door += b.doors.is_empty() as i32;
            for (m, out) in b.doors {
                let p = m + out * 1.0;
                let y0 = city.buildings[i].base + 0.12;
                let end = walk(&city, &solids, up(p, solids.floor(&city, p, y0 + 0.5)), -out, 1.9);
                doors += 1;
                doors_ok += (inside(&city.buildings[i].poly, end.xz()) && (end.y - y0).abs() < 1.5) as i32;
            }
            for (a, dir, y) in b.stairs {
                let end = walk(&city, &solids, up(a - dir * 0.5, y), dir, 4.6);
                stairs += 1;
                stairs_ok += (end.y > y + STOREY - 0.1) as i32;
            }
        }
        println!("doors {doors_ok}/{doors} (none: {no_door}), stairs {stairs_ok}/{stairs}");
        assert!(doors > 250 && stairs > 100);
        assert!(doors_ok * 100 >= doors * 95, "doors {doors_ok}/{doors}");
        assert!(stairs_ok * 100 >= stairs * 95, "stairs {stairs_ok}/{stairs}");
    }

    /// Nobody walks in and straight into the stairs, unless there is no other place for them.
    #[test]
    fn stairs_keep_clear_of_doors() {
        let (city, blast, _) = crate::world::make();
        let (mut all, mut before, mut now) = (0, 0, 0);
        for i in 0..city.buildings.len() {
            let mut p = Plan::new(&city, &blast, i);
            let Some((a, b)) = p.stairs() else { continue };
            all += 1;
            now += p.bars(a, b) as i32;
            let ways = std::mem::take(&mut p.ways);
            let (a, b) = p.stairs().unwrap();
            p.ways = ways;
            before += p.bars(a, b) as i32;
        }
        println!("stairs in front of a door in {now} of {all} houses, {before} if they took the first place that fits");
        assert!(now * 50 < all, "{now} of {all}");
    }

    /// Every room that isn't locked can be walked into from one of the front doors.
    #[test]
    fn rooms_have_ways_in() {
        let (city, blast, cover) = crate::world::make();
        let (mut all, mut reached, mut walls) = (0, 0, 0);
        for i in (0..city.buildings.len()).step_by(11) {
            if blast.damage[i].amount > 0.5 || city.buildings[i].area < 60.0 {
                continue;
            }
            let mut b = Built::default();
            let plan = Plan::new(&city, &blast, i);
            plan.near(&city, &blast, &cover, &mut b);
            let mut solids = Solids::default();
            b.shapes.into_iter().for_each(|s| solids.add(1, s));
            if b.rooms.2 > 0 {
                continue;
            }
            let (i0, i1, j0, j1) = plan.range(CELL);
            let y = plan.y0;
            let whole: HashSet<(i32, i32)> = (i0..i1).flat_map(|i| (j0..j1).map(move |j| (i, j))).filter(|&(i, j)| !b.shut.contains(&(0, i, j)) && inside(&plan.b.poly, plan.cell_mid(i, j, CELL)) && solids.floor(&city, plan.cell_mid(i, j, CELL), y + 0.6) < y + 0.3).collect();
            // Four steps to a cell, so that there is a way round the furniture.
            const PART: f32 = CELL / 4.0;
            let cell = |c: (i32, i32)| (c.0.div_euclid(4), c.1.div_euclid(4));
            let far = |c: &(i32, i32), p: Vec2| plan.cell_mid(c.0, c.1, PART).distance(p);
            let mut todo: Vec<(i32, i32)> = b.doors.iter().map(|(m, out)| *m - *out * 0.8).filter_map(|p| (i0 * 4..i1 * 4).flat_map(|i| (j0 * 4..j1 * 4).map(move |j| (i, j))).filter(|c| whole.contains(&cell(*c))).min_by(|a, b| far(a, p).total_cmp(&far(b, p)))).collect();
            let mut steps: HashSet<(i32, i32)> = todo.iter().copied().collect();
            while let Some(c) = todo.pop() {
                for (x, z) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                    let n = (c.0 + x, c.1 + z);
                    if whole.contains(&cell(n)) && !steps.contains(&n) {
                        let (p, q) = (plan.cell_mid(c.0, c.1, PART), plan.cell_mid(n.0, n.1, PART));
                        if walk(&city, &solids, up(p, y), (q - p).normalize(), PART).xz().distance(q) < 0.15 {
                            steps.insert(n);
                            todo.push(n);
                        } else {
                            walls += 1;
                        }
                    }
                }
            }
            let seen: HashSet<(i32, i32)> = steps.into_iter().map(cell).collect();
            if seen.len() *10 < whole.len()*9 { println!("BAD {i} {}/{} {:?}", seen.len(), whole.len(), whole.difference(&seen).take(12).collect::<Vec<_>>()); }
            all += whole.len();
            reached += seen.len();
        }
        println!("reached {reached} of {all} cells, {walls} blocked steps");
        assert!(reached * 100 >= all * 93, "{reached}/{all}");
    }

    /// No window looks into the house next door.
    #[test]
    fn windows_look_out() {
        let (city, blast, cover) = crate::world::make();
        let (mut all, mut bad) = (0, 0);
        for i in 0..city.buildings.len() {
            let plan = Plan::new(&city, &blast, i);
            let mut frame = Frame::default();
            plan.raise(&city, &blast, &cover, &mut Built::default(), &mut frame);
            for p in frame.panels.iter().filter(|p| !p.door) {
                let Some([from, to, sill, _]) = p.hole else { continue };
                let m = p.a.lerp(p.b, (from + to) / 2.0 / p.a.distance(p.b)) + p.out * (THICK + 0.5);
                let y = plan.y0 + p.s as f32 * STOREY + sill.max(1.2);
                all += 1;
                bad += city.building_at(m).is_some_and(|b| b != i && city.buildings[b].base + city.buildings[b].levels as f32 * STOREY > y + 0.2) as i32;
            }
        }
        println!("{bad} of {all} windows look into another house");
        assert!(bad == 0);
    }
}
