//! Builds and streams the visible, solid world.
//!
//! Far away, every building is a cheap shell with painted windows, all made at startup. Within
//! NEAR metres the chunk is swapped for full ruins with interiors, collision, furniture and loot.
use crate::blast::*;
use crate::buildings::*;
use crate::city::*;
use crate::details::{self, Placed};
use crate::distance::{self, Detail, Growth, Room};
use crate::geo::*;
use crate::items::*;
use crate::landmarks::*;
use crate::npc::{Kind, Spawn};
use crate::Game;
use crate::gfx::{Gfx, Light, Of, Pixels, png};
use crate::prelude::*;
use crate::kit::{At, vehicle};
use crate::streets::{self, Thing};
use crate::town;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const CHUNK: f32 = 80.0;
const NEAR: f32 = 110.0;
const PROPS: f32 = 45.0;

enum Outdoor {
    Lamp { p: Vec2, yaw: f32, state: f32 },
    Tree { p: Vec2, size: f32 },
    Prop(Prop, Option<(Vec2, f32)>),
    Car { p: Vec2, yaw: f32 },
    Growth(Growth),
    Street(Thing),
    Stand(crate::city::Thing),
    /// Two metres of garden wall, or of fence.
    Wall { a: Vec2, b: Vec2, fence: bool },
}
#[derive(Default)]
struct ChunkInfo {
    buildings: Vec<usize>,
    outdoor: Vec<Outdoor>,
    scenes: Vec<Placed>,
    far: Vec<usize>,
    near: Option<(usize, Vec<Light>)>,
    props: Vec<Prop>,
    sleepers: Vec<Spawn>,
    homes: Vec<crate::homes::Fill>,
}
#[derive(Default)]
pub struct Chunks {
    map: HashMap<IVec2, ChunkInfo>,
    pub taken: HashSet<u64>,
    /// Furniture and loot close enough to draw and use.
    pub props: Vec<Prop>,
    /// What else is in the homes, as far as it can be seen.
    pub things: Vec<crate::homes::Thing>,
    pub wait: f32,
    /// A chunk that is being built, how many of its houses are, and what they came to.
    half: Option<(IVec2, usize, Built)>,
    /// Lights of the landmarks, which are never unloaded.
    lights: Vec<Light>,
    /// True once everything near the player is built.
    pub settled: bool,
}

/// Ground-cover mask on the CPU, for keeping trees off roads.
pub struct Cover {
    pub img: Pixels,
    all: Area,
    /// Only the old map is there yet, see `Phase`.
    early: AtomicBool,
    /// Rubble thrown around damaged buildings, on the terrain grid.
    debris: Vec<f32>,
    row: usize,
    step: f32,
    /// Ground that settlements keep clear.
    pub kept: Vec<details::Kept>,
    /// Settlements that may be up on a roof.
    pub lived: Vec<Vec2>,
}
impl Cover {
    pub fn see(&self, city: &City, ph: &Phase) {
        city.see(ph);
        self.early.store(ph.first, Relaxed);
    }
    fn load(city: &City) -> Cover {
        let img = png(include_bytes!("../assets/city/ground.png"));
        Cover { img, all: city.all(), early: AtomicBool::new(false), debris: vec![], row: 0, step: 1.0, kept: vec![], lived: vec![] }
    }
    fn strew(&mut self, city: &City, blast: &Blast) {
        let (nx, nz, st, from) = (city.nx, city.nz, city.step, self.all.lo);
        let mut debris = vec![0.0f32; nx * nz];
        for (b, d) in city.buildings.iter().zip(&blast.damage) {
            if d.amount < 0.3 {
                continue;
            }
            let r = (b.area / 3.0).sqrt() + 5.0 + d.amount * 3.0;
            let lo = ((b.centre - r - from) / st).max(Vec2::ZERO).as_uvec2();
            let hi = ((b.centre + r - from) / st).as_uvec2().min(UVec2::new(nx as u32 - 1, nz as u32 - 1));
            for j in lo.y..=hi.y {
                for i in lo.x..=hi.x {
                    let p = Vec2::new(i as f32, j as f32) * st + from;
                    let k = &mut debris[j as usize * nx + i as usize];
                    *k = k.max(d.amount.min(1.1) * (1.25 - p.distance(b.centre) / r).clamp(0.0, 1.0));
                }
            }
        }
        // The ground in Skrot is trodden bare.
        for j in 0..nz {
            for i in 0..nx {
                if (Vec2::new(i as f32, j as f32) * st + from).distance(town::centre(city)) < 34.0 {
                    debris[j * nx + i] = 0.42;
                }
            }
        }
        (self.debris, self.row, self.step) = (debris, nx, st);
    }
    pub fn kept(&self, p: Vec2, by: f32) -> bool {
        self.kept.iter().any(|k| k.covers(p, by))
    }
    /// How much of the city lies in pieces here, 0 to 1.1.
    pub fn debris(&self, p: Vec2) -> f32 {
        let q = ((p - self.all.lo) / self.step).max(Vec2::ZERO).as_uvec2();
        self.debris.get(q.y as usize * self.row + q.x as usize).copied().unwrap_or(0.0)
    }
    /// (road, paved, green)
    pub fn at(&self, p: Vec2) -> Vec3 {
        let p = if self.early.load(Relaxed) { p.clamp(OLD.lo, OLD.hi - 0.1) } else { p };
        let s = Vec2::new(self.img.w as f32, self.img.h as f32);
        let q = ((p - self.all.lo) / self.all.size() * s).clamp(Vec2::ZERO, s - 1.0).as_uvec2();
        let c = &self.img.rgba[((q.y * self.img.w + q.x) * 4) as usize..];
        Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0
    }
}

/// The whole city, bombed.
pub fn make() -> (City, Blast, Cover) {
    let mut city = City::load();
    let mut cover = Cover::load(&city);
    city.refine();
    crate::campus::level(&mut city);
    let mut blast = simulate(&mut city);
    // Glass does not stand up to this, whatever the sums say.
    let harpa = city.named("Harpa");
    blast.damage[harpa].amount = 1.6;
    // Cast to last, and nobody would know the place without it.
    for i in crate::parts::all(&city).into_iter().chain([city.named("Aðalbygging")]) {
        blast.damage[i].amount = blast.damage[i].amount.min(0.4);
    }
    town::dig(&mut city);
    cover.strew(&city, &blast);
    city.index_buildings();
    pile(&mut city, harpa);
    crate::cellars::dig(&mut city, &blast);
    for (i, (name, _)) in crate::cellars::HOUSES.iter().enumerate() {
        let p = city.cellars[i].mid();
        city.places.insert((*name).into(), [p.x, -p.z]);
    }
    for name in crate::quest::PARTS.map(|p| p.1).into_iter().chain([crate::stories::FINDS[0].1, "Hljómskálinn"]) {
        let c = city.buildings[city.named(name)].centre;
        city.places.insert(name.into(), [c.x, -c.y]);
    }
    let c = crate::garage::door(&city, &blast).0;
    city.places.insert(crate::garage::NAME.into(), [c.x, -c.y]);
    for (name, p) in [(crate::stories::ROOF, crate::stories::HELGI.1), (crate::stories::WATCH, crate::stories::geiri(&city))] {
        city.places.insert(name.into(), [p.x, -p.y]);
    }
    let c = crate::stories::third(&city);
    city.places.insert(crate::stories::THIRD.into(), [c.x, -c.y]);
    (city, blast, cover)
}
/// Nothing was left standing here.
fn blast_pit(blast: &Blast, p: Vec2) -> bool {
    p.distance(blast.zero) < blast.crater_r * 2.0
}
/// Turn a building into a hill of itself.
fn pile(city: &mut City, i: usize) {
    let from = city.lo();
    let poly = &city.buildings[i].poly;
    for (k, h) in city.height.iter_mut().enumerate() {
        let p = Vec2::new((k % city.nx) as f32, (k / city.nx) as f32) * city.step + from;
        if inside(poly, p) {
            let t = (edge(poly, p) / 19.0).min(1.0);
            *h += 9.0 * t * (2.0 - t) * (0.55 + 0.75 * noise(p / 8.0, 5)) + 1.1 * noise(p / 3.1, 6);
        }
    }
}
pub fn chunk_of(p: Vec2) -> IVec2 {
    (p / CHUNK).floor().as_ivec2()
}
pub fn chunk_id(c: IVec2) -> u32 {
    ((c.x + 512) as u32) << 16 | (c.y + 512) as u32
}

/// Decide what goes where. Returns the chunks and every scene.
pub fn lay_out(city: &City, blast: &Blast, cover: &Cover, church: &Church, sites: &Sites) -> (Chunks, Vec<Placed>) {
    let mut chunks = Chunks::default();
    for (i, b) in city.buildings.iter().enumerate() {
        if !matches!(b.name.as_deref(), Some("Hallgrímskirkja" | "Harpa")) {
            chunks.map.entry(chunk_of(b.centre)).or_default().buildings.push(i);
        }
    }
    scatter(city, blast, cover, church, sites, &mut chunks);
    let keep_off = |p: Vec2| p.distance(church.at(0.0, 30.0)) < 44.0 || p.distance(blast.zero) < blast.crater_r * 1.3 || p.distance(city.place("Sólfar")) < 11.0 || sites.taken(p) || town::taken(city, p) || p.distance(kiosk_at(city)) < 7.0;
    let mut scenes = details::plan(city, blast, cover, &keep_off);
    // Afterwards, so that the others keep their numbers in saved games.
    scenes.retain(|s| s.p.distance(sites.speaker) > 9.0 && !crate::campus::taken(city, s.p));
    info!("{} scenes", scenes.len());
    let (lo, hi) = (chunk_of(city.all().lo), chunk_of(city.all().hi));
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            chunks.map.entry(IVec2::new(x, y)).or_default(); // clutter goes everywhere
        }
    }
    let art: Vec<_> = city.things.iter().filter(|t| crate::statues::is_art(t) && !blast_pit(blast, v(&t.at)) && city.building_at(v(&t.at)).is_none()).collect();
    scenes.retain(|s| !art.iter().any(|t| v(&t.at).distance(s.p) < s.scene.radius().min(4.0) + 2.0));
    // Cars and trees from the walled streets went into the walls and the fires.
    let mut kept = details::kept(&scenes);
    kept.push(details::Kept::stage(church));
    kept.push(details::Kept::round(sites.speaker, 3.0));
    kept.push(details::Kept::round(sites.workshop.0, 7.0));
    kept.extend(art.iter().map(|t| details::Kept::round(v(&t.at), 2.0)));
    for c in chunks.map.values_mut() {
        c.outdoor.retain(|o| {
            let p = match o {
                Outdoor::Car { p, .. } | Outdoor::Tree { p, .. } => *p,
                Outdoor::Prop(q, _) => q.pos.xz(),
                Outdoor::Lamp { p, .. } => return city.building_at(*p).is_none(),
                _ => return true,
            };
            city.building_at(p).is_none() && !kept.iter().any(|k| k.covers(p, 1.5)) && !crate::campus::taken(city, p)
        });
    }
    // Last of all, so that everything else stays where it was: more cars, and what has grown since.
    let mut room = Room::default();
    room.take(sites.workshop.0, 7.0);
    scenes.iter().for_each(|s| room.take(s.p, s.scene.radius() + 1.5));
    for o in chunks.map.values().flat_map(|c| &c.outdoor) {
        match o {
            Outdoor::Car { p, yaw } => room.take_car(*p, *yaw),
            Outdoor::Prop(q, _) => room.take(q.pos.xz(), if q.model == "covered_car" { 2.3 } else { 0.5 }),
            Outdoor::Lamp { p, .. } | Outdoor::Tree { p, .. } => room.take(*p, 0.4),
            Outdoor::Street(t) => room.take(t.place(), 0.4),
            Outdoor::Growth(_) | Outdoor::Stand(_) | Outdoor::Wall { .. } => {}
        }
    }
    for t in &city.things {
        let p = v(&t.at);
        if crate::statues::is_art(t) && art.iter().any(|a| std::ptr::eq(*a, t)) || !crate::statues::is_art(t) && !blast_pit(blast, p) && city.building_at(p).is_none() && !kept.iter().any(|k| k.covers(p, 1.0)) && room.free(p, crate::statues::radius(t)) {
            room.take(p, crate::statues::radius(t));
            chunks.map.entry(chunk_of(p)).or_default().outdoor.push(Outdoor::Stand(t.clone()));
        }
    }
    let free = |p: Vec2| city.water(p).is_none() && p.distance(blast.zero) > blast.crater_r * 1.5 && p.distance(church.at(0.0, 14.0)) > 34.0 && !town::taken(city, p) && !sites.taken(p) && p.distance(city.place("Sólfar")) > 11.0 && p.distance(kiosk_at(city)) > 7.0 && !crate::campus::taken(city, p) && !kept.iter().any(|k| k.covers(p, 1.5));
    let cars = distance::park(city, blast, cover, &mut room, &|p| free(p) && city.building_at(p).is_none());
    let trees = distance::grow(city, blast, cover, &mut room, &free);
    info!("{} more cars, {} trees", cars.len(), trees.len());
    for (p, yaw) in cars {
        chunks.map.entry(chunk_of(p)).or_default().outdoor.push(Outdoor::Car { p, yaw });
    }
    for t in trees {
        chunks.map.entry(chunk_of(t.p)).or_default().outdoor.push(Outdoor::Growth(t));
    }
    for h in &city.hedges {
        for s in h.windows(2) {
            let (a, b) = (v(&s[0]), v(&s[1]));
            for k in 0..(a.distance(b) / 0.9) as i32 {
                let p = a + (b - a).normalize() * (k as f32 + 0.5) * 0.9;
                if free(p) && city.building_at(p).is_none() && room.free(p, 0.3) {
                    chunks.map.entry(chunk_of(p)).or_default().outdoor.push(Outdoor::Growth(Growth { p, kind: distance::Tree::Willow, h: 1.0 + 0.5 * noise(p, 12) }));
                }
            }
        }
    }
    let mut r = Rng::new(1918);
    for w in &city.walls {
        let fence = w.kind == "fence";
        for s in w.pts.windows(2) {
            let (a, b) = (v(&s[0]), v(&s[1]));
            let n = (a.distance(b) / 2.0).round().max(1.0);
            for k in 0..n as i32 {
                let (a, b) = (a.lerp(b, k as f32 / n), a.lerp(b, (k + 1) as f32 / n));
                let p = (a + b) / 2.0;
                // What the blast and the years have left.
                let down = overpressure(p.distance(blast.zero)) * 0.08 + if fence { 0.3 } else { 0.05 };
                if !r.chance(down) && free(p) && [a, p, b].iter().all(|q| city.building_at(*q).is_none() && cover.at(*q).x < 0.3) && room.free(p, 0.7) {
                    chunks.map.entry(chunk_of(p)).or_default().outdoor.push(Outdoor::Wall { a, b, fence });
                }
            }
        }
    }
    for s in &scenes {
        chunks.map.entry(chunk_of(s.p)).or_default().scenes.push(s.clone());
    }
    (chunks, scenes)
}

/// Hand the permanent parts of the world to the renderer: terrain, water, landmarks and the distant city.
pub fn setup(g: &mut Game, gfx: &mut Gfx) {
    let Game { city, blast, cover, church, sites, solids, chunks, .. } = g;
    let from = city.lo();
    let none = Geo::default();
    let (nx, nz, st) = (city.nx, city.nz, city.step);
    let h = |i: i32, j: i32| city.height[j.clamp(0, nz as i32 - 1) as usize * nx + i.clamp(0, nx as i32 - 1) as usize];
    const T: usize = 64;
    for cz in 0..nz.div_ceil(T) {
        for cx in 0..nx.div_ceil(T) {
            let (x0, z0) = (cx * T, cz * T);
            let (x1, z1) = ((x0 + T).min(nx - 1), (z0 + T).min(nz - 1));
            if x1 <= x0 || z1 <= z0 {
                continue;
            }
            let mut g = Geo::default();
            for j in z0..=z1 {
                for i in x0..=x1 {
                    let p = Vec2::new(i as f32, j as f32) * st + from;
                    let (a, b) = (i as i32, j as i32);
                    let n = Vec3::new(h(a - 1, b) - h(a + 1, b), 2.0 * st, h(a, b - 1) - h(a, b + 1)).normalize();
                    let q = p.distance(blast.zero) / blast.crater_r;
                    let scorch = (1.0 - (q - 0.9) / 3.5).clamp(0.0, 0.92);
                    let debris = cover.debris[j * nx + i].max((1.4 - q * 0.45).clamp(0.0, 0.8));
                    g.vert(up(p, h(a, b)), n, Vec3::X, Vec2::ZERO, Vec3::new(scorch, debris, 0.0));
                }
            }
            let w = (x1 - x0 + 1) as u32;
            for j in 0..(z1 - z0) as u32 {
                for i in 0..(x1 - x0) as u32 {
                    let k = j * w + i;
                    g.idx.extend([k, k + w, k + 1, k + 1, k + w, k + w + 1]);
                }
            }
            // Not where a cellar is: cut round it, and leave out what is inside.
            for c in &city.cellars {
                let (tris, old) = (std::mem::take(&mut g.idx), g.v.clone());
                for t in tris.chunks_exact(3) {
                    let v = [t[0], t[1], t[2]].map(|i| old[i as usize]);
                    let q = v.map(|v| Vec3::from(v.pos));
                    if q.iter().all(|p| p.xz().distance(c.room[0]) > 20.0) {
                        g.idx.extend(t);
                        continue;
                    }
                    let up_at = |p: Vec2| {
                        let (a, b) = ((q[1] - q[0]).xz(), (q[2] - q[0]).xz());
                        let (s, t) = ((p - q[0].xz()).perp_dot(b) / a.perp_dot(b), a.perp_dot(p - q[0].xz()) / a.perp_dot(b));
                        up(p, q[0].y + (q[1].y - q[0].y) * s + (q[2].y - q[0].y) * t)
                    };
                    // Outside the first wall; inside that but outside the second; and so on.
                    let mut rest = q.map(|p| p.xz()).to_vec();
                    for k in 0..4 {
                        let (a, b) = (c.room[k], c.room[(k + 1) % 4]);
                        let mut n = (b - a).perp().normalize();
                        if n.dot(c.mid().xz() - a) < 0.0 {
                            n = -n;
                        }
                        let out = clip(&rest, &[(n, n.dot(a))]);
                        for i in 1..out.len().max(1) - 1 {
                            for p in [out[0], out[i], out[i + 1]] {
                                g.idx.push(g.v.len() as u32);
                                g.v.push(Vertex { pos: up_at(p).into(), ..v[0] });
                            }
                        }
                        rest = clip(&rest, &[(-n, -n.dot(a))]);
                    }
                }
            }
            // For the distance: every fourth point, with a skirt that hides the gaps along the edge.
            const S: usize = 4;
            let mut low = Geo::default();
            let xs: Vec<usize> = (x0..x1).step_by(S).chain([x1]).collect();
            let zs: Vec<usize> = (z0..z1).step_by(S).chain([z1]).collect();
            let at = |i: usize, j: usize| g.v[(zs[j] - z0) * w as usize + xs[i] - x0];
            let quad = |low: &mut Geo, v: [Vertex; 4]| {
                let k = low.v.len() as u32;
                low.v.extend(v);
                low.idx.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3]);
            };
            let down = |mut v: Vertex| {
                v.pos[1] -= 4.0;
                v
            };
            let (n, m) = (xs.len() - 1, zs.len() - 1);
            for j in 0..m {
                for i in 0..n {
                    quad(&mut low, [at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1)]);
                }
            }
            for i in 0..n {
                for (a, b) in [(at(i, m), at(i + 1, m)), (at(i + 1, 0), at(i, 0))] {
                    quad(&mut low, [a, down(a), b, down(b)]);
                }
            }
            for j in 0..m {
                for (a, b) in [(at(0, j), at(0, j + 1)), (at(n, j + 1), at(n, j))] {
                    quad(&mut low, [a, down(a), b, down(b)]);
                }
            }
            gfx.add_static([&g, &low, &none, &none], Of::Ground, true);
        }
    }

    // ---- water: the sea, and Tjörnin and friends
    let mut g = Geo::of(Mat::Water);
    let blue = srgb(0.13, 0.16, 0.13);
    let s = 60000.0;
    g.quad([Vec3::new(-s, 0.0, s), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, -s), Vec3::new(-s, 0.0, -s)], [Vec2::ZERO; 4], blue);
    let (nx, st) = city.wet_grid;
    for (j, row) in city.wet.chunks(nx).enumerate() {
        // Squares of one lake side by side make one strip.
        let mut i = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] > 0 {
                let (a, b) = (Vec2::new(i as f32, j as f32) * st + from, Vec2::new((i + run.len()) as f32, j as f32 + 1.0) * st + from);
                let y = city.lakes[run[0] as usize - 1].level;
                g.quad([Vec3::new(a.x, y, b.y), Vec3::new(b.x, y, b.y), Vec3::new(b.x, y, a.y), Vec3::new(a.x, y, a.y)], [Vec2::ZERO; 4], blue);
            }
            i += run.len();
        }
    }
    gfx.add_static([&g, &none, &none, &none], Of::Things, false);

    let land = distance::Land::new(city);
    for g in distance::suburbs(city, &land, blast).iter().chain([&land.mesh()]) {
        gfx.add_static([&none, g, &none, &none], Of::Things, false);
    }

    // Landmarks are few and must show on the skyline, so they are always at full detail.
    for build in [&(|b: &mut Built| church.build(city, b)) as &dyn Fn(&mut Built), &|b: &mut Built| sun_voyager(city, b), &|b: &mut Built| sites.build(city, b), &|b: &mut Built| town::build(city, blast, b), &|b: &mut Built| kiosk(city, b), &|b: &mut Built| glass_hill(city, b), &|b: &mut Built| crate::parts::build(city, b), &|b: &mut Built| crate::campus::build(city, b), &|b: &mut Built| crate::timemachine::build(city, sites.machine, b), &|b: &mut Built| crate::intro::build(city, church, b), &|b: &mut Built| crate::stories::build(city, sites, b), &|b: &mut Built| crate::garage::build(city, sites.workshop, b)] {
        let mut b = Built::default();
        build(&mut b);
        gfx.add_static([&b.geo[0], &b.geo[1], &b.small[0], &b.small[1]], Of::Things, true);
        b.shapes.into_iter().for_each(|s| solids.add(0, s));
        solids.harden(city, 0, b.geo.iter());
        chunks.lights.extend(b.lights.into_iter().map(lamp));
        for p in b.props {
            chunks.map.entry(chunk_of(p.pos.xz())).or_default().props.push(p);
        }
    }

    // ---- distant city
    let mut far = [0; 3];
    for c in chunks.map.values_mut() {
        let mut g = Geo::of(Mat::Facade);
        c.buildings.iter().for_each(|&i| Plan::new(city, blast, i).far(city, cover, &mut g));
        g.mat = Mat::Paint;
        // Two versions of all that stands between the houses.
        let mut dots = [(); 2].map(|_| Geo::of(Mat::Paint));
        for (g, detail) in dots.iter_mut().zip([Detail::Far, Detail::Faint]) {
            // Bark and leaves are different materials in the same mesh.
            let mut leaf = Geo::of(Mat::Leaf);
            for o in &c.outdoor {
                match o {
                    Outdoor::Car { p, yaw } => distance::far_car(city, g, *p, *yaw, detail),
                    Outdoor::Growth(t) => t.build(city.ground(t.p), g, &mut leaf, detail),
                    Outdoor::Lamp { p, state, .. } if *state <= 6.0 && detail == Detail::Far => g.bar(up(*p, city.ground(*p)), lamp_top(city, blast, *p, *state), 0.08, Vec3::new(0.12, 0.09, 0.07)),
                    _ => {}
                }
            }
            let k = g.v.len() as u32;
            g.v.extend(leaf.v);
            g.idx.extend(leaf.idx.iter().map(|i| i + k));
        }
        for o in &c.outdoor {
            if let Outdoor::Stand(t) = o {
                crate::statues::far(t, city, &mut g);
            }
        }
        for (n, g) in far.iter_mut().zip([&g, &dots[0], &dots[1]]) {
            *n += g.idx.len() / 3;
        }
        if !g.is_empty() {
            c.far.push(gfx.add_static([&none, &g, &none, &none], Of::Things, true));
        }
        if !dots[0].is_empty() {
            c.far.push(gfx.add_static([&none, &dots[0], &none, &dots[1]], Of::Dots, true));
        }
    }
    info!("{far:?} triangles in distant houses, and in what is between them near and far");
}

/// Street furniture, wrecks, trees and roadside junk.
fn scatter(city: &City, blast: &Blast, cover: &Cover, church: &Church, sites: &Sites, chunks: &mut Chunks) {
    let mut r = Rng::new(4242);
    let mut n = 1u64 << 41;
    let put = |chunks: &mut Chunks, p: Vec2, o: Outdoor| chunks.map.entry(chunk_of(p)).or_default().outdoor.push(o);
    let free = |p: Vec2| city.building_at(p).is_none() && city.water(p).is_none() && p.distance(blast.zero) > blast.crater_r * 1.5 && p.distance(church.at(0.0, 30.0)) > 42.0 && !town::taken(city, p) && !sites.taken(p);
    let psi = |p: Vec2| overpressure(p.distance(blast.zero));
    let all = streets::junctions(city);
    let crossing: std::collections::HashSet<IVec2> = all.iter().map(|j| (j.0 / 14.0).round().as_ivec2()).collect();
    let mut signs = Rng::new(77);
    for ph in city.phases() {
    cover.see(city, &ph);
    let here: Vec<_> = all.iter().filter(|j| ph.owns(j.0)).cloned().collect();
    for t in streets::plan(&here, &mut signs, |p| (p - blast.zero).normalize() * (psi(p) / 9.0).powi(2)) {
        if free(t.place()) && cover.debris(t.place()) < 0.6 {
            put(chunks, t.place(), Outdoor::Street(t));
        }
    }
    for road in &city.roads[ph.roads.clone()] {
        let pts: Vec<Vec2> = road.pts.iter().map(v).collect();
        let (mut lamp, mut car) = (r.range(5.0, 25.0), r.range(5.0, 40.0));
        let (mut dash, mut board, mut pole) = (0.0, signs.range(20.0, 260.0), None::<Vec3>);
        for s in pts.windows(2) {
            let len = s[0].distance(s[1]);
            let dir = (s[1] - s[0]) / len.max(0.01);
            let mut t = 0.0;
            while t < len {
                let m = s[0] + dir * t;
                let yaw = dir.x.atan2(dir.y);
                lamp -= 2.0;
                car -= 2.0;
                dash -= 2.0;
                board -= 2.0;
                if dash < 0.0 && road.w > 7.5 && free(m) && !crossing.contains(&(m / 14.0).round().as_ivec2()) {
                    dash = 6.0;
                    put(chunks, m, Outdoor::Street(Thing::Dash { p: m, d: dir }));
                }
                if board < 0.0 && road.w > 7.5 {
                    let p = m - dir.perp() * (road.w / 2.0 + 5.0);
                    if free(p) && psi(p) < 9.0 && (0..8).all(|i| free(p + Vec2::from_angle(i as f32 * 0.785) * 3.5)) {
                        board = signs.range(150.0, 320.0);
                        put(chunks, p, Outdoor::Street(Thing::Billboard { p, d: dir }));
                    }
                }
                if lamp < 0.0 {
                    lamp = 32.0;
                    let p = m + dir.perp() * (road.w / 2.0 + 0.8);
                    if free(p) {
                        let state = psi(p) * r.range(0.5, 1.5);
                        put(chunks, p, Outdoor::Lamp { p, yaw: yaw + 1.57, state });
                        // People have strung wires from lamp to lamp.
                        let top = (state <= 6.0).then(|| lamp_top(city, blast, p, state));
                        if let (Some(a), Some(b)) = (pole, top) && a.distance(b) < 45.0 && signs.chance(0.8) {
                            put(chunks, a.xz(), Outdoor::Street(Thing::Wire { a: a - Vec3::Y * 0.2, b: b - Vec3::Y * 0.2, cut: signs.chance(0.2) }));
                        }
                        pole = top;
                    }
                }
                if car < 0.0 {
                    car = r.range(9.0, 60.0);
                    let p = m + dir.perp() * (road.w / 2.0 - 1.2) * if r.chance(0.5) { 1.0 } else { -1.0 };
                    if free(p) && road.w > 5.0 && signs.chance(0.55) {
                        put(chunks, p, Outdoor::Car { p, yaw: yaw + signs.range(-0.15, 0.15) + if signs.chance(0.5) { 3.1416 } else { 0.0 } });
                    } else if free(p) && road.w > 5.0 {
                        n += 1;
                        let (model, half, h) = if r.chance(0.4) { ("covered_car", Vec2::new(0.9, 2.2), 1.4) } else { *r.pick(&[("rad_barrel", Vec2::splat(0.32), 0.93), ("trash_bag", Vec2::splat(0.25), 0.3), ("tyre", Vec2::splat(0.3), 0.3), ("crate", Vec2::new(0.41, 0.21), 0.34)]) };
                        let kind = match model {
                            "rad_barrel" => PropKind::RadBarrel,
                            "crate" => PropKind::Container,
                            _ => PropKind::Scenery,
                        };
                        let lift = if model == "covered_car" { 0.0 } else if model == "tyre" { 0.3 } else { 0.0 };
                        let prop = Prop { id: n, model, scale: 1.0, pos: up(p, city.ground(p) + lift), yaw: yaw + r.range(-0.25, 0.25), kind, usage: "workshop".into() };
                        put(chunks, p, Outdoor::Prop(prop, Some((half, h))));
                    }
                }
                t += 2.0;
            }
        }
    }
    // Mapped street trees, plus garden and park trees (common all over the old town).
    let mut trees: Vec<Vec2> = city.trees.iter().map(v).filter(|p| ph.owns(*p)).collect();
    for b in city.buildings[ph.buildings.clone()].iter().filter(|b| !b.added) {
        if r.chance(0.3) {
            trees.push(b.centre + Vec2::from_angle(r.range(0.0, 6.28)) * (b.area.sqrt() * 0.7 + r.range(2.0, 6.0)));
        }
    }
    for park in &city.parks {
        let q: Vec<Vec2> = park.iter().map(v).collect();
        if q.iter().all(|p| ph.owns(*p) == ph.first) != ph.first {
            continue;
        }
        for _ in 0..(area(&q) / 420.0) as usize {
            trees.push(*r.pick(&q) * 0.5 + *r.pick(&q) * 0.5 + Vec2::new(r.range(-15.0, 15.0), r.range(-15.0, 15.0)));
        }
    }
    for p in trees {
        if free(p) && cover.at(p).x < 0.3 && cover.at(p).y < 0.5 {
            put(chunks, p, Outdoor::Tree { p, size: r.range(0.7, 1.3) });
        }
    }
    }
}

fn lamp_top(city: &City, blast: &Blast, p: Vec2, state: f32) -> Vec3 {
    up(p + (p - blast.zero).normalize() * (state / 6.0).powi(2) * 2.5, city.ground(p) + 6.5)
}

fn outdoor(o: &Outdoor, city: &City, blast: &Blast, out: &mut Built) {
    match o {
        Outdoor::Lamp { p, yaw, state } => {
            let y = city.ground(*p);
            let c = Vec3::splat(0.5);
            let away = (*p - blast.zero).normalize();
            let side = Vec2::new(yaw.sin(), yaw.cos());
            if *state > 6.0 {
                // flattened, pointing away from the blast
                out.g(Mat::Rust).bar(up(*p, y + 0.1), up(*p + away * 6.5, city.ground(*p + away * 6.5) + 0.15), 0.07, c);
                return;
            }
            let top = lamp_top(city, blast, *p, *state);
            out.g(Mat::Rust).bar(up(*p, y - 0.3), top, 0.07, c);
            out.g(Mat::Rust).bar(top, top + up(side * 1.4, 0.15), 0.04, c);
            out.g(Mat::Rust).block(top + up(side * 1.5, 0.1), Vec3::new(0.12, 0.06, 0.3), Quat::from_rotation_y(*yaw), c);
            out.shapes.push(Shape::Box { at: *p, half: Vec2::splat(0.08), rot: Vec2::X, y0: y - 0.3, y1: y + 5.0 });
        }
        Outdoor::Tree { p, size } => {
            let y = city.ground(*p) - 0.2;
            let psi = overpressure(p.distance(blast.zero));
            let away = (*p - blast.zero).normalize();
            let mut r = Rng::new(p.x.to_bits() as u64 ^ (p.y.to_bits() as u64) << 20);
            // The strongest trees stay up to about 10 psi; below that they lean.
            let dir = if psi * r.range(0.7, 1.3) > 10.0 { up(away, 0.06) } else { up(away * psi * 0.05, 1.0) }.normalize();
            let c = Vec3::new(0.2, 0.17, 0.14) * if psi > 4.0 { 0.45 } else { 1.0 };
            branch(out.g(Mat::Bark), &mut r, up(*p, y), dir, 2.4 * size, 0.1 * size, 3, c);
            if dir.y > 0.5 {
                out.shapes.push(Shape::Box { at: *p, half: Vec2::splat(0.12), rot: Vec2::X, y0: y, y1: y + 4.0 });
            }
        }
        Outdoor::Wall { a, b, fence } => {
            let (ya, yb, d) = (city.ground(*a), city.ground(*b), (*b - *a).normalize());
            let (mid, len, y, q) = ((*a + *b) / 2.0, a.distance(*b), (ya + yb) / 2.0, Quat::from_rotation_y(-d.to_angle()));
            let mut r = Rng::new((mid.x.to_bits() as u64) << 20 ^ mid.y.to_bits() as u64);
            let top = if *fence {
                // Boards on two rails, some of them gone; one colour along the whole fence.
                let c = [Vec3::new(0.2, 0.075, 0.05), Vec3::new(0.3, 0.28, 0.24), Vec3::new(0.13, 0.1, 0.075)][(noise(mid / 60.0, 5) * 2.99) as usize];
                let g = out.g(Mat::Planks);
                g.block(up(*a, ya + 0.55), Vec3::new(0.05, 0.75, 0.05), q, c * 0.8);
                for h in [0.35, 0.95] {
                    g.bar(up(*a, ya + h), up(*b, yb + h), 0.03, c * 0.8);
                }
                let n = (len / 0.17) as i32;
                for i in 0..n {
                    if r.chance(0.85) {
                        let t = (i as f32 + 0.5) / n as f32;
                        g.block(up(a.lerp(*b, t) + d.perp() * 0.04, ya + (yb - ya) * t + 0.62), Vec3::new(0.065, 0.58, 0.012), q * Quat::from_rotation_z(r.range(-0.04, 0.04)), c * r.range(0.8, 1.15));
                    }
                }
                1.2
            } else {
                let c = [Vec3::new(0.62, 0.6, 0.54), Vec3::new(0.5, 0.49, 0.46), Vec3::new(0.6, 0.54, 0.42)][(noise(mid / 60.0, 5) * 2.99) as usize];
                let h = 0.95;
                // Steps down a slope as one piece after another.
                let y = ya.max(yb);
                out.g(Mat::Plaster).block(up(mid, y - 0.2), Vec3::new(len / 2.0, h + 0.2, 0.09), q, c);
                out.g(Mat::Concrete).block(up(mid, y + h + 0.04), Vec3::new(len / 2.0, 0.04, 0.13), q, Vec3::splat(0.42));
                h + 0.08
            };
            out.shapes.push(Shape::Box { at: mid, half: Vec2::new(len / 2.0, 0.09), rot: yaw_rot(-d.to_angle()), y0: y - 1.0, y1: ya.max(yb) + top });
        }
        Outdoor::Car { p, yaw } => {
            let (mut r, kind) = distance::car(*p);
            vehicle(At { city, p: *p, yaw: *yaw, level: None }, out, &mut r, kind);
        }
        Outdoor::Growth(t) => {
            let [solid, open] = &mut out.geo;
            t.build(city.ground(t.p), solid.m(Mat::Bark), open.m(Mat::Leaf), Detail::Fine);
        }
        Outdoor::Street(t) => streets::build(t, city, out),
        Outdoor::Stand(t) => crate::statues::build(t, city, out),
        Outdoor::Prop(p, solid) => {
            if let Some((half, h)) = solid {
                out.shapes.push(Shape::Box { at: p.pos.xz(), half: *half, rot: yaw_rot(p.yaw), y0: p.pos.y - 0.3, y1: p.pos.y + h });
            }
            out.props.push(p.clone());
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn branch(g: &mut Geo, r: &mut Rng, a: Vec3, dir: Vec3, len: f32, w: f32, depth: u32, c: Vec3) {
    let b = a + dir * len;
    // Boughs carry on from where they fork, and end in a point.
    let end = if depth == 0 { 0.15 } else { 0.65 };
    g.limb(&[(a, w * 1.15), (a.lerp(b, 0.5) + dir.any_orthonormal_vector() * len * 0.03, w * (1.15 + end) / 2.0), (b, w * end)], if depth > 1 { 9 } else { 5 }, Bark::Bare, 5.0, c);
    if depth == 0 {
        return;
    }
    for _ in 0..3 {
        let d = (dir + Vec3::new(r.range(-0.9, 0.9), r.range(-0.2, 0.6), r.range(-0.9, 0.9))).normalize();
        let (from, l) = (a.lerp(b, r.range(0.6, 1.0)), len * r.range(0.5, 0.75));
        branch(g, r, from, d, l, w * 0.5, depth - 1, c);
    }
}

/// Lights are given in lumens.
fn lamp((at, color, lumens): (Vec3, Vec3, f32)) -> Light {
    Light { at, color: color * lumens / 12500.0, range: 14.0, torch: false }
}

fn dist_to_chunk(p: Vec2, c: IVec2) -> f32 {
    let lo = c.as_vec2() * CHUNK;
    p.distance(p.clamp(lo, lo + CHUNK))
}

/// Swap distant shells for full ruins as the player approaches, and back.
pub fn stream(g: &mut Game, gfx: &mut Gfx) {
    let Game { city, blast, cover, solids, chunks, pl, dt, pop, .. } = g;
    let p = pl.pos.xz();
    let mut next: Option<(f32, IVec2)> = None;
    for (&c, info) in chunks.map.iter_mut() {
        let d = dist_to_chunk(p, c);
        if d > NEAR + 25.0 {
            if let Some((s, _)) = info.near.take() {
                gfx.remove_static(s);
                solids.remove_chunk(chunk_id(c));
                info.sleepers.clear();
                info.homes.clear();
                info.props.iter().for_each(|p| crate::doors::unfit(solids, p));
                info.props.retain(|p| p.id >> 40 == 1); // landmark props are permanent
                for &f in &info.far {
                    gfx.show_static(f, true);
                }
            }
        } else if d < NEAR && info.near.is_none() && next.is_none_or(|n| d < n.0) {
            next = Some((d, c));
        }
    }
    chunks.settled = next.is_none() && chunks.half.is_none();
    if chunks.half.is_none() {
        chunks.half = next.map(|(_, c)| (c, 0, Built::default()));
    }
    // A few houses a frame keep the hitch small, unless it is right here.
    if let Some((c, done, b)) = &mut chunks.half {
        let info = &chunks.map[&*c];
        let mut floor = 0.0;
        while *done < info.buildings.len() && (floor < 500.0 || dist_to_chunk(p, *c) < 30.0) {
            let i = info.buildings[*done];
            Plan::new(city, blast, i).near(city, blast, cover, b);
            floor += city.buildings[i].area * city.buildings[i].levels as f32;
            *done += 1;
        }
    }
    if chunks.half.as_ref().is_some_and(|(c, done, _)| *done == chunks.map[c].buildings.len()) {
        let (c, _, mut b) = chunks.half.take().unwrap();
        let info = chunks.map.get_mut(&c).unwrap();
        for o in &info.outdoor {
            outdoor(o, city, blast, &mut b);
        }
        for s in &info.scenes {
            details::build(s, city, blast, &mut b);
        }
        details::clutter(c, city, blast, cover, &mut b);
        b.shapes.into_iter().for_each(|s| solids.add(chunk_id(c), s));
        solids.harden(city, chunk_id(c), b.geo.iter());
        let s = gfx.add_static([&b.geo[0], &b.geo[1], &b.small[0], &b.small[1]], Of::Things, true);
        info.near = Some((s, b.lights.into_iter().map(lamp).collect()));
        // Not among people, nor where you start.
        info.sleepers = b.sleepers.into_iter().filter(|s| s.at.xz().distance(pop.start) > 60.0 && !pop.spawns.iter().any(|o| matches!(o.kind, Kind::Survivor(_)) && o.at.distance(s.at) < 30.0)).collect();
        b.props.iter().for_each(|p| crate::doors::fit(solids, p));
        info.props.extend(b.props);
        info.homes = b.homes;
        for &f in &info.far {
            gfx.show_static(f, false);
        }
    }
    chunks.wait -= *dt;
    if chunks.wait <= 0.0 {
        chunks.wait = 0.2;
        let taken = &chunks.taken;
        chunks.props = chunks.map.iter().filter(|(c, _)| dist_to_chunk(p, **c) < PROPS).flat_map(|(_, i)| &i.props).filter(|q| q.pos.distance(pl.pos) < PROPS && !taken.contains(&q.id)).cloned().collect();
        let mut seen = vec![];
        chunks.map.values().flat_map(|i| &i.homes).for_each(|h| h.show(city, pl.eye(), PROPS, &mut seen));
        // Equal ones side by side, for drawing.
        seen.sort_by_key(|t| t.model);
        chunks.things = seen.into_iter().cloned().collect();
    }
}

impl Chunks {
    /// Props of a sort, wherever they are built.
    pub fn within(&self, which: impl Fn(&Prop) -> bool) -> impl Iterator<Item = &Prop> {
        self.map.values().flat_map(|c| &c.props).filter(move |p| which(p))
    }
    /// Where everything of this kind is in the houses close by, and how it is turned. For tests.
    pub fn all(&self, model: &str) -> Vec<(Vec3, Quat)> {
        let props = self.map.values().flat_map(|c| &c.props).filter(|p| p.model == model && !p.usage.is_empty()).map(|p| (p.pos, Quat::from_rotation_y(p.yaw)));
        self.map.values().flat_map(|c| &c.homes).flat_map(|h| &h.things).filter(|t| t.model == model).map(|t| (t.pos, t.turn)).chain(props).collect()
    }
    /// Both copies of a thing: the one that stays and the one close by.
    pub fn every(&mut self, id: u64) -> impl Iterator<Item = &mut Prop> {
        self.map.values_mut().flat_map(|c| &mut c.props).chain(&mut self.props).filter(move |p| p.id == id)
    }
    /// Everything that has grown since.
    pub fn trees(&self) -> Vec<Growth> {
        self.map.values().flat_map(|c| &c.outdoor).filter_map(|o| if let Outdoor::Growth(t) = o { Some(*t) } else { None }).collect()
    }
    /// Where trees stand that have not come back to life, for tests.
    pub fn dead(&self) -> Vec<Vec2> {
        self.map.values().flat_map(|c| &c.outdoor).filter_map(|o| if let Outdoor::Tree { p, .. } = o { Some(*p) } else { None }).collect()
    }
    pub fn sleepers(&self) -> impl Iterator<Item = &Spawn> {
        self.map.values().flat_map(|i| &i.sleepers)
    }
    pub fn lights(&self) -> impl Iterator<Item = &Light> {
        self.lights.iter().chain(self.map.values().filter_map(|i| i.near.as_ref()).flat_map(|n| &n.1))
    }
    /// Put the pump controller on what is left of Harpa.
    pub fn add_quest_item(&mut self, city: &City) {
        let c = city.buildings[city.named("Harpa")].centre;
        let p = up(c, city.ground(c) + 0.14);
        self.map.entry(chunk_of(c)).or_default().props.push(item_prop((1 << 40) + 99, Item::PumpController, p, 0.4));
    }
}
