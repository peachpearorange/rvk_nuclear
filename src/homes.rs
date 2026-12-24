//! What people had at home, and in shops, offices, cafés, bars and hotels (`work`). Every room that can be got into is given a use, and then the things that go with
//! it: along the walls, in the middle, on the walls, on whatever has a top, and on the floor, where much of it has
//! ended up. Nothing is put where it would keep you from getting from one door of a room to another.
//!
//! What can be searched or slept in is a `Prop`, as everywhere else. All the rest is a `Thing`, which is only looked at,
//! and is not drawn when it is too small or too well hidden to be seen.
mod work;
use crate::buildings::*;
use crate::city::*;
use crate::doors::{Bit, Frame, Rooms};
use crate::geo::*;
use crate::items::loot_item;
use crate::player::RADIUS;
use crate::prelude::*;
use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone)]
pub struct Thing {
    pub model: &'static str,
    pub pos: Vec3,
    pub turn: Quat,
    pub tint: Vec3,
    /// How far off it can still be made out.
    pub reach: f32,
    room: usize,
}
/// A window or a doorway to the outside: its middle, half its size, and the way out.
struct Hole {
    room: usize,
    c: Vec3,
    half: Vec2,
    out: Vec2,
}
/// All the things in one home.
pub struct Fill {
    house: usize,
    lo: Vec3,
    hi: Vec3,
    pub things: Vec<Thing>,
    holes: Vec<Hole>,
    /// Rooms open to the storeys above and below.
    open: HashSet<usize>,
}
/// The reach of furniture.
const LARGE: f32 = 45.0;
impl Fill {
    /// What can be seen from here. In other houses only through a window or doorway.
    pub fn show<'a>(&'a self, city: &City, eye: Vec3, far: f32, out: &mut Vec<&'a Thing>) {
        if eye.distance(eye.clamp(self.lo, self.hi)) > far {
            return;
        }
        let poly = &city.buildings[self.house].poly;
        let home = inside(poly, eye.xz()) || edge(poly, eye.xz()) < 1.0;
        let storey = |y: f32| ((y - self.lo.y + 0.1) / STOREY).floor() as i32;
        for t in &self.things {
            // A little further, as it takes a moment until this is asked again.
            if t.pos.distance_squared(eye) > (t.reach.min(far) + 1.5).powi(2) {
                continue;
            }
            let seen = if home {
                    // On the same storey, or where one can see up or down.
                    storey(t.pos.y) == storey(eye.y) || self.open.contains(&t.room)
                } else {
                    // Furniture may show through the next room as well.
                    self.holes.iter().filter(|h| h.room == t.room || t.reach >= LARGE && storey(h.c.y) == storey(t.pos.y)).any(|h| {
                        let (a, b) = ((eye - h.c).xz().dot(h.out), (t.pos - h.c).xz().dot(h.out));
                        a > 0.0 && {
                            let p = eye.lerp(t.pos, a / (a - b).max(1e-3)) - h.c;
                            p.y.abs() < h.half.y + 0.7 && p.xz().perp_dot(h.out).abs() < h.half.x + 0.7
                        }
                    })
                };
            if seen {
                out.push(t);
            }
        }
    }
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.things.len()
    }
}

/// A piece of furniture: half its width and depth, its height, and the height of its top if things can stand on it.
struct Ware(&'static str, f32, f32, f32, f32);
const WARES: &[Ware] = &[
    Ware("counter", 0.302, 0.31, 0.9, 0.9), Ware("sink_unit", 0.302, 0.31, 0.9, 0.0), Ware("fridge", 0.31, 0.33, 1.5, 0.0), Ware("stove", 0.36, 0.32, 0.9, 0.0), Ware("dining_table", 0.7, 0.42, 0.74, 0.74),
    Ware("chair", 0.22, 0.27, 0.9, 0.0), Ware("toilet", 0.21, 0.35, 0.8, 0.0), Ware("basin", 0.28, 0.22, 0.95, 0.0), Ware("bathtub", 0.8, 0.37, 0.7, 0.0), Ware("washing_machine", 0.31, 0.3, 0.85, 0.85), Ware("wardrobe", 0.53, 0.3, 1.95, 0.0),
    Ware("drawers", 0.42, 0.23, 0.85, 0.85), Ware("nightstand", 0.23, 0.2, 0.5, 0.5), Ware("double_bed", 0.77, 1.0, 0.9, 0.0), Ware("bed", 0.98, 0.45, 0.9, 0.0), Ware("sideboard", 0.8, 0.22, 0.565, 0.565), Ware("table", 0.9, 0.33, 0.55, 0.55),
    Ware("desk", 1.0, 0.48, 0.79, 0.79), Ware("sofa", 0.8, 0.4, 0.8, 0.0), Ware("armchair", 0.43, 0.42, 1.0, 0.0), Ware("bookshelf", 0.7, 0.29, 2.06, 0.0), Ware("shelf", 0.51, 0.15, 2.08, 0.0), Ware("cabinet", 0.61, 0.33, 1.2, 1.16),
    Ware("bin", 0.3, 0.3, 0.9, 0.0), Ware("floor_lamp", 0.2, 0.2, 1.6, 0.0), Ware("house_plant", 0.2, 0.2, 1.0, 0.0), Ware("umbrella_stand", 0.13, 0.13, 0.8, 0.0), Ware("television", 0.32, 0.24, 0.46, 0.0), Ware("cardboard_box", 0.3, 0.25, 0.35, 0.0),
    Ware("suitcase", 0.36, 0.15, 0.5, 0.0), Ware("plastic_crate", 0.3, 0.22, 0.3, 0.0), Ware("broom", 0.16, 0.05, 1.35, 0.0),
    Ware("gondola", 0.61, 0.2, 1.5, 0.0), Ware("shop_counter", 0.83, 0.32, 0.92, 0.92), Ware("clothes_rail", 0.73, 0.26, 1.46, 0.0), Ware("mannequin", 0.26, 0.2, 1.75, 0.0), Ware("shopping_trolley", 0.52, 0.28, 1.0, 0.0),
    Ware("drinks_cooler", 0.36, 0.33, 1.96, 0.0), Ware("display_case", 0.61, 0.27, 1.02, 0.0), Ware("bar_stool", 0.18, 0.18, 0.78, 0.0), Ware("salon_chair", 0.31, 0.4, 1.1, 0.0), Ware("record_bin", 0.6, 0.29, 0.95, 0.0),
    Ware("swivel_chair", 0.28, 0.28, 1.0, 0.0), Ware("filing_cabinet", 0.24, 0.31, 1.32, 1.32), Ware("copier", 0.54, 0.46, 1.3, 0.0), Ware("water_cooler", 0.17, 0.21, 1.35, 0.0), Ware("meeting_table", 1.21, 0.53, 0.74, 0.74),
    Ware("partition", 0.81, 0.06, 1.42, 0.0), Ware("wastebasket", 0.15, 0.15, 0.31, 0.0),
    Ware("cafe_table", 0.345, 0.345, 0.74, 0.74), Ware("bar_counter", 0.8, 0.32, 1.08, 1.08), Ware("back_bar", 0.8, 0.18, 2.06, 0.0), Ware("booth", 0.7, 0.3, 1.15, 0.0), Ware("pastry_case", 0.6, 0.31, 1.27, 0.0), Ware("steel_table", 0.8, 0.34, 0.9, 0.9),
    Ware("keg", 0.2, 0.2, 0.57, 0.0), Ware("jukebox", 0.41, 0.33, 1.48, 0.0), Ware("speaker", 0.3, 0.27, 1.2, 0.0), Ware("luggage_cart", 0.52, 0.3, 1.74, 0.0),
];
fn ware(name: &str) -> &'static Ware {
    WARES.iter().find(|w| w.0 == name).unwrap_or_else(|| panic!("ware {name}"))
}
/// How far off things that aren't furniture can be made out: some 150 times their size.
fn reach(model: &str) -> f32 {
    match model {
        "mug" | "tumbler" | "bowl" | "jar" | "candle" | "carton" | "flour_bag" | "shoes" | "toilet_roll" | "toothbrushes" | "soap_bottle" => 9.0,
        "photo" | "photo_stand" | "folded_clothes" | "calendar" | "wastebasket" | "coffee_machine" | "paper_tray" | "plate" | "plates" | "pot_plant" | "kettle" | "wine_bottle" | "open_book" | "glass_shards" | "broken_plate" => 14.0,
        "beer_taps" | "dartboard" | "books_row" | "binders_row" | "typewriter" | "cash_register" | "shopping_basket" | "books_pile" | "magazines" | "telephone" | "teddy" | "vase" | "cereal_box" | "knife_block" | "pan" | "towels" | "blocks" | "papers" | "plaster_bits" | "table_lamp" => 20.0,
        "keg" | "bar_stool" | "sale_poster" | "swivel_chair" | "portrait" | "wall_clock" | "laundry" | "mirror" | "towel_rail" | "broom" | "umbrella_stand" | "chair" | "nightstand" | "suitcase" | "cardboard_box" | "plastic_crate" | "television" | "pendant" => 32.0,
        "menu_board" | "key_rack" | "disco_ball" | "notice_board" | "whiteboard" | "water_cooler" | "rug" | "runner" | "painting" | "coat_rack" | "wall_cupboard" | "floor_lamp" | "house_plant" | "radiator" | "bin" => 38.0,
        _ => LARGE,
    }
}

/// Half the width of a way through that takes no squeezing.
const WIDE: f32 = RADIUS + 0.12;
const STEP: f32 = CELL / 8.0;
/// So many points away, one is surely out in the open.
const FAR: usize = 300;
/// A stretch of wall that a room can be furnished along. All in the frame of the house, along `u` and `w`.
struct Run {
    s: i32,
    room: usize,
    o: Vec2,
    d: Vec2,
    /// Into the room.
    n: Vec2,
    len: f32,
    /// From, to, sill and head of windows.
    wins: Vec<[f32; 4]>,
}
/// Something that stands somewhere, or a place to keep clear: between two heights over the floor.
#[derive(Clone, Copy)]
struct Spot {
    c: Vec2,
    half: Vec2,
    /// The way its width goes.
    d: Vec2,
    y: [f32; 2],
}
impl Spot {
    fn hits(&self, o: &Spot) -> bool {
        if self.y[0] >= o.y[1] || o.y[0] >= self.y[1] {
            return false;
        }
        let gap = o.c - self.c;
        [self.d, self.d.perp(), o.d, o.d.perp()].iter().all(|x| {
            let r = |s: &Spot| s.half.x * s.d.dot(*x).abs() + s.half.y * s.d.perp().dot(*x).abs();
            gap.dot(*x).abs() < r(self) + r(o) - 0.005
        })
    }
}
/// All that is in the way on a storey, by the 2 m square it reaches into.
#[derive(Default)]
struct Taken(HashMap<(i32, i32), Vec<Spot>>);
impl Taken {
    fn squares(c: &Spot) -> impl Iterator<Item = (i32, i32)> + use<> {
        let r = c.half.x * c.d.abs() + c.half.y * c.d.perp().abs();
        let (lo, hi) = (((c.c - r) / 2.0).floor().as_ivec2(), ((c.c + r) / 2.0).floor().as_ivec2());
        (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| (x, y)))
    }
    fn push(&mut self, c: Spot) {
        Taken::squares(&c).for_each(|k| self.0.entry(k).or_default().push(c));
    }
    fn hits(&self, c: &Spot) -> bool {
        Taken::squares(c).any(|k| self.0.get(&k).is_some_and(|v| v.iter().any(|t| t.hits(c))))
    }
    fn remove(&mut self, c: &Spot) {
        Taken::squares(c).for_each(|k| self.0.entry(k).or_default().retain(|t| t.c != c.c || t.half != c.half));
    }
}
struct Storey {
    /// The room of every point of the grid, or none where nothing can stand.
    room: Vec<Option<u16>>,
    /// Metres to the nearest wall, no more than one.
    wall: Vec<f32>,
    walk: Vec<bool>,
    taken: Taken,
    /// Containers so far, and loose things to take.
    full: i32,
    loot: i32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Room {
    Hall,
    Living,
    Kitchen,
    Bath,
    Bedroom,
    Child,
    Study,
    Store,
    /// All there is.
    Studio,
    // And at work:
    Shop(work::Trade),
    Stock,
    Toilet,
    Lobby,
    Passage,
    Office,
    Meeting,
    Archive,
    /// The kitchen of somewhere to eat.
    Galley,
    Guest,
}
impl Room {
    fn work(self) -> bool {
        use Room::*;
        matches!(self, Shop(_) | Stock | Toilet | Lobby | Passage | Office | Meeting | Archive | Galley | Guest)
    }
}

pub struct Home<'a> {
    plan: &'a Plan<'a>,
    r: Rng,
    id: u64,
    /// First point of the grid, and its size.
    grid: [i32; 4],
    storeys: Vec<Storey>,
    runs: Vec<Run>,
    /// Which of them are in each room.
    walls: Vec<Vec<usize>>,
    uses: Vec<(i32, Room)>,
    /// What each storey was used for.
    usage: Vec<&'static str>,
    /// The points of the grid in each room.
    nodes: Vec<Vec<usize>>,
    /// For finding a way: when each point was last come to.
    seen: Vec<u32>,
    turn: u32,
    /// Places in each room that must stay in reach of one another.
    ways: Vec<Vec<usize>>,
    fill: Fill,
    desks: Vec<(&'static Furniture, Vec3, f32)>,
    /// How much lies about broken.
    mess: f32,
    soot: Vec3,
    /// Containers to a storey, and things to take.
    most: [i32; 2],
}

/// Something put down, for other things to be put on or beside.
#[derive(Clone, Copy)]
struct Put {
    s: i32,
    room: usize,
    spot: Spot,
    /// Its middle at floor level, and its turn, in the world.
    pos: Vec3,
    yaw: f32,
    top: f32,
}

impl<'a> Home<'a> {
    pub fn new(plan: &'a Plan, city: &City, f: &Frame, rooms: &Rooms, had: (usize, usize), out: &Built) -> Home<'a> {
        let (i0, i1, j0, j1) = plan.range(CELL);
        let grid = [i0 * 8, j0 * 8, (i1 - i0) * 8 + 1, (j1 - j0) * 8 + 1];
        let local = |p: Vec2| Vec2::new((p - plan.o).dot(plan.u), (p - plan.o).dot(plan.w) - plan.mid());
        let turn = |d: Vec2| Vec2::new(d.dot(plan.u), d.dot(plan.w));
        let levels = plan.b.levels as i32;
        let stairs = plan.stairs();
        let count = (grid[2] * grid[3]) as usize;
        let at = |k: usize| Vec2::new((grid[0] + k as i32 % grid[2]) as f32, (grid[1] + k as i32 / grid[2]) as f32) * STEP;
        // The outer walls are the same on every storey.
        let middle = |i: i32, j: i32| plan.cell_mid(i, j, CELL);
        let size = ((i1 - i0) as usize, (j1 - j0) as usize);
        // Well inside, the walls are too far off to matter.
        let deep: Vec<bool> = (0..size.0 * size.1).map(|k| middle(i0 + (k % size.0) as i32, j0 + (k / size.0) as i32)).map(|p| inside(&plan.b.poly, p) && edge(&plan.b.poly, p) > 2.5).collect();
        // Which cell a point is in.
        let cell = |k: usize| (k % grid[2] as usize / 8, k / grid[2] as usize / 8);
        let outer: Vec<f32> = (0..count).map(|k| {
            let c = cell(k);
            if c.0 < size.0 && c.1 < size.1 && deep[c.1 * size.0 + c.0] {
                return 1.0;
            }
            let p = at(k);
            let p = plan.o + plan.u * p.x + plan.w * (p.y + plan.mid());
            if inside(&plan.b.poly, p) { edge(&plan.b.poly, p) - 0.24 } else { -1.0 }
        }).collect();
        let mut storeys: Vec<Storey> = (0..levels)
            .map(|s| {
                let mut wall: Vec<f32> = outer.iter().map(|w| w.min(1.0)).collect();
                for b in f.bits.iter().filter(|b| b.seam.0 == s) {
                    let (a, e) = (local(b.a), local(b.b));
                    let (lo, hi) = (((a.min(e) - 1.05) / STEP).floor().as_ivec2(), ((a.max(e) + 1.05) / STEP).ceil().as_ivec2());
                    let parts = if b.gate { let (m, d) = ((a + e) / 2.0, (e - a).normalize_or_zero() * 0.55); [(a, m - d), (m + d, e)] } else { [(a, e); 2] };
                    for y in lo.y.max(grid[1])..=hi.y.min(grid[1] + grid[3] - 1) {
                        for x in lo.x.max(grid[0])..=hi.x.min(grid[0] + grid[2] - 1) {
                            let k = ((y - grid[1]) * grid[2] + x - grid[0]) as usize;
                            let p = Vec2::new(x as f32, y as f32) * STEP;
                            for (a, e) in parts {
                                let t = ((p - a).dot(e - a) / (e - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                                wall[k] = wall[k].min(p.distance(a.lerp(e, t)) - 0.05);
                            }
                        }
                    }
                }
                // Floors broken nearby end somewhere in the next cell.
                let whole = |i: i32, j: i32| if s == 0 { plan.corners(i, j).iter().all(|p| plan.mound(*p) < 0.12) } else { (-1..=1).all(|a| (-1..=1).all(|b| plan.has(s, i + a, j + b) || !inside(&plan.b.poly, plan.cell_mid(i + a, j + b, CELL)))) };
                let sound: Vec<Option<u16>> = (0..size.0 * size.1).map(|k| (i0 + (k % size.0) as i32, j0 + (k / size.0) as i32)).map(|c| (whole(c.0, c.1) && !stairs.is_some_and(|(a, b)| c.1 == b && (c.0 == a || c.0 == a + 1))).then(|| rooms.of.get(&(s, c.0, c.1)).map(|r| *r as u16)).flatten()).collect();
                let room: Vec<Option<u16>> = (0..count).map(|k| { let c = cell(k); if outer[k] > 0.0 && c.0 < size.0 && c.1 < size.1 { sound[c.1 * size.0 + c.0] } else { None } }).collect();
                let walk = (0..count).map(|k| room[k].is_some() && wall[k] > WIDE).collect();
                Storey { room, wall, walk, taken: default(), full: 0, loot: 0 }
            })
            .collect();

        // ---- walls
        let mut runs: Vec<Run> = vec![];
        let room_at = |s: i32, p: Vec2| {
            let c = (p / CELL).floor().as_ivec2();
            rooms.of.get(&(s, c.x, c.y)).copied()
        };
        let mut wall = |s: i32, a: Vec2, d: Vec2, n: Vec2, len: f32, win: Option<[f32; 4]>, solid: bool| {
            let steps = (len / 0.1).round().max(1.0) as i32;
            for k in 0..steps {
                let t = (k as f32 + 0.5) / steps as f32 * len;
                let Some(room) = room_at(s, a + d * t + n * 0.2).filter(|_| solid) else { continue };
                let (from, w) = (a + d * (t - 0.5 * len / steps as f32), len / steps as f32);
                // Goes on from the last bit?
                if let Some(r) = runs.last_mut() && r.s == s && r.room == room && r.d.dot(d) > 0.999 && (r.o + r.d * r.len).distance(from) < 0.06 {
                    r.len += w;
                } else {
                    runs.push(Run { s, room, o: from, d, n, len: w, wins: vec![] });
                }
                if let Some([p, q, sill, head]) = win && t >= p - 0.05 && t <= q + 0.05 {
                    let r = runs.last_mut().unwrap();
                    let x = r.len;
                    match r.wins.last_mut() {
                        Some(l) if (l[1] - (x - w)).abs() < 0.02 && l[2] == sill => l[1] = x,
                        _ => r.wins.push([x - w, x, sill, head]),
                    }
                }
            }
        };
        let mut panels: Vec<_> = f.panels.iter().collect();
        panels.sort_by_key(|p| (p.s, p.edge)); // stable: along each edge they stay in order
        for p in &panels {
            let (a, b) = (local(p.a), local(p.b));
            wall(p.s, a, (b - a).normalize_or_zero(), -turn(p.out), a.distance(b), p.hole, p.whole && !p.door);
        }
        let mut bits: Vec<&Bit> = f.bits.iter().collect();
        bits.sort_by_key(|b| b.seam);
        for side in [1.0, -1.0] {
            for b in &bits {
                let (a, e) = (local(b.a), local(b.b));
                let d = (e - a).normalize_or_zero();
                let n = d.perp() * side;
                if b.gate {
                    let l = a.distance(e) / 2.0 - 0.6;
                    wall(b.seam.0, a + n * 0.05, d, n, l, None, b.whole);
                    wall(b.seam.0, e - d * l + n * 0.05, d, n, l, None, b.whole);
                } else {
                    wall(b.seam.0, a + n * 0.05, d, n, a.distance(e), None, b.whole);
                }
            }
        }
        runs.retain(|r| r.len > 0.25);

        // ---- places that stay clear, and that have to be got to
        let near = |s: i32, p: Vec2, room: Option<usize>, st: &[Storey]| {
            let st = &st[s as usize];
            let c = (p / STEP).round().as_ivec2() - IVec2::new(grid[0], grid[1]);
            let about = (-4..=4).flat_map(|y| (-4..=4).map(move |x| (c.x + x, c.y + y))).filter(|(x, y)| *x >= 0 && *y >= 0 && *x < grid[2] && *y < grid[3]).map(|(x, y)| (y * grid[2] + x) as usize);
            about.filter(|k| st.walk[*k] && room.is_none_or(|r| st.room[*k] == Some(r as u16))).min_by(|a, b| at(*a).distance_squared(p).total_cmp(&at(*b).distance_squared(p)))
        };
        let mut ways = vec![vec![]; rooms.n];
        let mut way = |s: i32, p: Vec2, storeys: &[Storey]| {
            if let Some(k) = near(s, p, room_at(s, p), storeys) && let Some(r) = storeys[s as usize].room[k] {
                ways[r as usize].push(k);
            }
        };
        let mut gates = vec![0; rooms.n];
        for (seam, m, d) in &f.gates {
            let (m, d) = (local(m.xz()), turn(*d));
            storeys[seam.0 as usize].taken.push(Spot { c: m, half: Vec2::new(0.6, 1.0), d, y: [0.0, 2.2] });
            for k in [0.5, -0.5] {
                way(seam.0, m + d.perp() * k, &storeys);
                if let Some(r) = room_at(seam.0, m + d.perp() * k) {
                    gates[r] += 1;
                }
            }
        }
        let mut entry = HashSet::new();
        for (m, o) in plan.fronts(city) {
            let (m, o) = (local(m), turn(o));
            storeys[0].taken.push(Spot { c: m - o * 0.6, half: Vec2::new(0.7, 0.8), d: o.perp(), y: [0.0, 2.2] });
            way(0, m - o * 0.7, &storeys);
            entry.extend(room_at(0, m - o * 0.7));
        }
        let mut open = HashSet::new();
        if let Some((i, j)) = stairs {
            for s in 0..levels {
                for i in [i - 1, i + 2] {
                    let c = (Vec2::new(i as f32, j as f32) + 0.5) * CELL;
                    storeys[s as usize].taken.push(Spot { c, half: Vec2::splat(CELL / 2.0), d: Vec2::X, y: [0.0, 2.2] });
                    way(s, c, &storeys);
                    open.extend(rooms.of.get(&(s, i, j)));
                    entry.extend(rooms.of.get(&(s, i, j)));
                }
            }
        }
        let storey = |y: f32| (((y - plan.y0 + 0.3) / STOREY) as i32).clamp(0, levels - 1);
        let mut keep = |p: Vec3, r: f32| storeys[storey(p.y) as usize].taken.push(Spot { c: local(p.xz()), half: Vec2::splat(r), d: Vec2::X, y: [0.0, 2.2] });
        out.props[had.0..].iter().for_each(|p| keep(p.pos, if matches!(p.kind, PropKind::Item(_)) { 0.2 } else { 0.5 }));
        out.sleepers[had.1..].iter().for_each(|p| keep(p.at, 0.8));
        f.kept.iter().for_each(|p| keep(*p, 1.2));
        // Where a floor has fallen in, the rooms on either side of it are seen from each other.
        for (&(s, i, j), r) in &rooms.of {
            if s > 0 && [(1, 0), (0, 1), (-1, 0), (0, -1)].iter().any(|d| !plan.has(s, i + d.0, j + d.1) && inside(&plan.b.poly, plan.cell_mid(i + d.0, j + d.1, CELL))) || s + 1 < levels && !plan.has(s + 1, i, j) {
                open.insert(*r);
            }
        }

        // ---- what each room is
        let mut size = vec![(0, 0, IVec2::MAX, IVec2::MIN); rooms.n];
        for (&(s, i, j), r) in &rooms.of {
            let z = &mut size[*r];
            *z = (s, z.1 + 1, z.2.min(IVec2::new(i, j)), z.3.max(IVec2::new(i, j)));
        }
        let mut r = Rng::new(plan.seed * 1033 + 7);
        let mut uses: Vec<(i32, Room)> = size.iter().map(|z| (z.0, Room::Store)).collect();
        // One home to a storey or more in a block of flats, one over all of them in a house.
        let flats = levels > 3 || plan.b.area > 220.0;
        let usage: Vec<&str> = (0..levels).map(|s| work::usage(plan, s)).collect();
        // The lowest storey that is lived on.
        let first = usage.iter().position(|u| *u == "home").unwrap_or(0) as i32;
        for s in 0..levels {
            let mut left: Vec<usize> = (0..rooms.n).filter(|k| size[*k].0 == s).collect();
            left.sort_by_key(|k| (-size[*k].1, *k));
            // Long and narrow, or where one comes in.
            let hall = |k: usize| {
                let z = size[k].3 - size[k].2 + 1;
                z.min_element() <= 1 && gates[k] > 1 || gates[k] > 3 || entry.contains(&k) && size[k].1 <= 6 && gates[k] > 0
            };
            if usage[s as usize] != "home" && !left.is_empty() {
                work::deal(plan, s, &mut r, left, |k| size[k].1, &entry, hall).into_iter().for_each(|(k, what)| uses[k].1 = what);
                continue;
            }
            if left.len() == 1 {
                uses[left[0]].1 = if flats || levels == first + 1 { Room::Studio } else if s == first { Room::Living } else { Room::Bedroom };
                continue;
            }
            left.retain(|k| {
                if hall(*k) {
                    uses[*k].1 = Room::Hall;
                }
                !hall(*k)
            });
            let homes = if flats { left.len().div_ceil(6) } else { 1 };
            let baths = if left.len() > 2 || s > first && left.len() > 1 { homes } else { 0 };
            for _ in 0..baths.min(left.len()) {
                // Not where one comes in from the street.
                let n = left.iter().rposition(|k| !entry.contains(k)).unwrap_or(left.len() - 1);
                uses[left.remove(n)].1 = Room::Bath;
            }
            let day: &[Room] = if flats || s == first { &[Room::Living, Room::Kitchen] } else { &[] };
            let night = [Room::Bedroom, *r.pick(&[Room::Child, Room::Bedroom, Room::Study]), *r.pick(&[Room::Child, Room::Study]), Room::Store];
            for (n, k) in left.into_iter().enumerate() {
                let n = n / homes;
                uses[k].1 = if n < day.len() { day[n] } else { night[(n - day.len()) % 4] };
            }
        }
        let holes = panels
            .iter()
            .filter_map(|p| {
                let l = p.a.distance(p.b);
                let [from, to, sill, head] = if p.whole { p.hole? } else { [0.0, l, 0.0, STOREY] };
                let m = p.a.lerp(p.b, (from + to) / 2.0 / l.max(0.01));
                Some(Hole { room: room_at(p.s, local(m) - turn(p.out) * 0.2)?, c: up(m, plan.y0 + p.s as f32 * STOREY + (sill + head) / 2.0), half: Vec2::new(to - from, head - sill) / 2.0, out: p.out })
            })
            .collect();
        let (lo, hi) = plan.b.poly.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        let mut nodes = vec![vec![]; rooms.n];
        storeys.iter().for_each(|st| st.room.iter().enumerate().for_each(|(k, r)| if let Some(r) = r { nodes[*r as usize].push(k) }));
        // Corners that nobody can get to from the doors don't count.
        for (r, ways) in ways.iter().enumerate() {
            let Some(&first) = ways.first() else { continue };
            let st = &mut storeys[size[r].0 as usize];
            let room = &st.room;
            let flood = |walk: &[bool]| {
                let mut got = HashSet::from([first]);
                let mut todo = vec![first];
                while let Some(k) = todo.pop() {
                    let w = grid[2] as usize;
                    todo.extend([k.wrapping_sub(1), k + 1, k.wrapping_sub(w), k + w].into_iter().filter(|n| walk.get(*n) == Some(&true) && room[*n] == Some(r as u16) && got.insert(*n)));
                }
                got
            };
            let mut got = flood(&st.walk);
            if !ways.iter().all(|k| got.contains(k)) {
                // One has to squeeze through somewhere as it is. That must stay open too.
                nodes[r].iter().for_each(|k| st.walk[*k] = st.wall[*k] > RADIUS + 0.02);
                got = flood(&st.walk);
            }
            nodes[r].iter().filter(|k| !got.contains(k) && !ways.contains(k)).for_each(|k| st.walk[*k] = false);
        }
        let mut walls = vec![vec![]; rooms.n];
        runs.iter().enumerate().for_each(|(k, r)| walls[r.room].push(k));
        Home {
            plan,
            r,
            id: 1 << 53 | plan.seed << 12,
            grid,
            storeys,
            runs,
            walls,
            uses,
            usage,
            nodes,
            seen: vec![0; count],
            turn: 0,
            ways,
            fill: Fill { house: plan.seed as usize, lo: up(lo, plan.y0), hi: up(hi, plan.y0 + levels as f32 * STOREY), things: vec![], holes, open },
            desks: vec![],
            mess: 0.12 + plan.d.amount * 0.5,
            soot: Vec3::splat(if plan.d.burned { 0.4 } else { 0.85 }),
            most: [(1 + plan.b.area as i32 / 90).min(3), (plan.b.area as i32 / 90).clamp(1, 2)],
        }
    }

    fn at(&self, k: usize) -> Vec2 {
        Vec2::new((self.grid[0] + k as i32 % self.grid[2]) as f32, (self.grid[1] + k as i32 / self.grid[2]) as f32) * STEP
    }
    fn node(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x - self.grid[0], y - self.grid[1]);
        (x >= 0 && y >= 0 && x < self.grid[2] && y < self.grid[3]).then(|| (y * self.grid[2] + x) as usize)
    }
    fn world(&self, p: Vec2) -> Vec2 {
        self.plan.o + self.plan.u * p.x + self.plan.w * (p.y + self.plan.mid())
    }
    /// Points of the grid no further from a spot than `more`.
    fn under(&self, c: Spot, more: f32) -> impl Iterator<Item = usize> + '_ {
        let r = c.half.x * c.d.abs() + c.half.y * c.d.perp().abs() + more;
        let (lo, hi) = (((c.c - r) / STEP).ceil().as_ivec2(), ((c.c + r) / STEP).floor().as_ivec2());
        (lo.y..=hi.y).flat_map(move |y| (lo.x..=hi.x).map(move |x| (x, y))).filter_map(move |(x, y)| {
            let p = Vec2::new(x as f32, y as f32) * STEP - c.c;
            let q = (Vec2::new(p.dot(c.d), p.dot(c.d.perp())).abs() - c.half).max(Vec2::ZERO);
            (q.length() <= more).then(|| self.node(x, y)).flatten()
        })
    }
    /// Is there room for it, inside the room and clear of all else?
    fn free(&self, s: i32, room: usize, c: Spot) -> bool {
        let st = &self.storeys[s as usize];
        let corner = |x: f32, y: f32| c.c + c.d * c.half.x * x + c.d.perp() * c.half.y * y;
        !st.taken.hits(&c) && [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 0.0)].iter().all(|(x, y)| {
            // The point of the grid next to it on the inside.
            let p = ((corner(*x, *y) - (corner(*x, *y) - c.c).clamp_length_max(STEP * 0.7)) / STEP).round().as_ivec2();
            self.node(p.x, p.y).is_some_and(|k| st.room[k] == Some(room as u16))
        }) && self.under(c, 0.0).all(|k| st.room[k] == Some(room as u16) && st.wall[k] > 0.0)
    }
    /// Put something solid there, unless that would cut the room in two. As one can walk from anywhere in it to anywhere
    /// else to begin with, it is enough to look at what is round about.
    fn settle(&mut self, s: i32, room: usize, spots: &[Spot], front: Option<Vec2>) -> bool {
        let mut gone: Vec<usize> = spots.iter().flat_map(|c| self.under(*c, WIDE)).collect();
        let w = self.grid[2] as usize;
        let near = |k: usize| [k.wrapping_sub(1), k + 1, k.wrapping_sub(w), k + w];
        // To this it must be possible to walk up.
        let front = front.map(|p| (p / STEP).round().as_ivec2()).map(|p| [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)].map(|d| self.node(p.x + d.0, p.y + d.1)));
        let st = &mut self.storeys[s as usize];
        gone.retain(|k| std::mem::take(&mut st.walk[*k]));
        let goal = front.map(|f| f.into_iter().flatten().find(|k| st.walk[*k] && st.room[*k] == Some(room as u16)));
        let ok = goal != Some(None) && self.ways[room].iter().all(|k| st.walk[*k]) && {
            // Which parts has what lies around it fallen into? Each is followed for a while.
            let (mut parts, mut open): (Vec<Vec<usize>>, i32) = (vec![], 0);
            let old = self.turn;
            for k in gone.iter().flat_map(|k| near(*k)) {
                if st.walk.get(k) != Some(&true) || st.room[k] != Some(room as u16) || self.seen[k] > old {
                    continue;
                }
                self.turn += 1;
                let mut part = vec![k];
                self.seen[k] = self.turn;
                let (mut i, mut joined) = (0, false);
                while i < part.len() && part.len() < FAR && !joined {
                    for n in near(part[i]) {
                        if st.walk.get(n) == Some(&true) && st.room[n] == Some(room as u16) {
                            // Come upon one that was not followed to its end.
                            joined |= self.seen[n] > old && self.seen[n] != self.turn;
                            if self.seen[n] <= old {
                                self.seen[n] = self.turn;
                                part.push(n);
                            }
                        }
                    }
                    i += 1;
                }
                if !joined {
                    open += (part.len() >= FAR) as i32;
                    parts.push(part);
                }
            }
            parts.sort_by_key(|p| std::cmp::Reverse(p.len()));
            // A nook that nobody needs to get into can be lost.
            let lost = parts.iter().skip(1).all(|p| p.len() < 40 && !p.iter().any(|k| self.ways[room].contains(k) || goal == Some(Some(*k))));
            if open < 2 && lost {
                parts.iter().skip(1).flatten().for_each(|k| st.walk[*k] = false);
            }
            open < 2 && lost
        };
        if ok {
            self.ways[room].extend(goal.flatten());
            spots.iter().for_each(|c| st.taken.push(*c));
        } else {
            gone.into_iter().for_each(|k| st.walk[k] = true);
        }
        ok
    }
    fn y(&self, s: i32) -> f32 {
        self.plan.y0 + s as f32 * STOREY + 0.01
    }
    fn thing(&mut self, room: usize, model: &'static str, pos: Vec3, turn: Quat, tint: Vec3) {
        self.fill.things.push(Thing { model, pos, turn, tint: tint * self.soot, reach: reach(model), room });
    }
    fn any_tint(&mut self) -> Vec3 {
        *self.r.pick(&[Vec3::ONE, Vec3::new(0.85, 0.9, 1.0), Vec3::new(1.05, 0.92, 0.8), Vec3::new(0.75, 0.78, 0.72), Vec3::new(1.1, 1.05, 0.95)])
    }

    /// Stand it at `t` along a wall, facing the room. `slack` is how far off the wall it is.
    fn place(&mut self, out: &mut Built, run: usize, name: &'static str, t: f32, slack: f32) -> Option<Put> {
        let w = ware(name);
        let r = &self.runs[run];
        let (s, room, n) = (r.s, r.room, r.n);
        if t < w.1 || t > r.len - w.1 || r.wins.iter().any(|x| x[0] < t + w.1 && x[1] > t - w.1 && x[2] < w.3 - 0.05) {
            return None;
        }
        let c = r.o + r.d * t + n * (0.015 + slack + w.2);
        self.stand(out, s, room, name, c, n)
    }
    fn stand(&mut self, out: &mut Built, s: i32, room: usize, name: &'static str, c: Vec2, n: Vec2) -> Option<Put> {
        let w = ware(name);
        let d = -n.perp();
        let spot = Spot { c, half: Vec2::new(w.1, w.2), d, y: [0.0, w.3] };
        // What can be opened has to be got at.
        let used = USED.iter().find(|f| f.model == name && f.kind != PropKind::Scenery);
        let front = (used.is_some() || matches!(name, "toilet" | "basin" | "sink_unit" | "counter" | "desk" | "shop_counter" | "bar_counter")).then(|| if name == "double_bed" { c + d * (w.1 + 0.4) } else { c + n * (w.2 + 0.4) });
        if !self.free(s, room, spot) || !self.settle(s, room, &[spot], front) {
            return None;
        }
        Some(self.set(out, s, room, name, spot, n))
    }
    /// Make it, now that there is room.
    fn set(&mut self, out: &mut Built, s: i32, room: usize, name: &'static str, spot: Spot, n: Vec2) -> Put {
        let w = ware(name);
        let (y, p, n) = (self.y(s), self.world(spot.c), self.plan.u * n.x + self.plan.w * n.y);
        let (pos, yaw) = (up(p, y), n.x.atan2(n.y));
        out.shapes.push(Shape::Box { at: p, half: spot.half, rot: yaw_rot(yaw), y0: y, y1: y + w.3 });
        let used = USED.iter().find(|f| f.model == name && f.kind != PropKind::Scenery);
        let full = self.storeys[s as usize].full;
        match used {
            Some(f) if f.kind == PropKind::Bed || full < self.most[0] => {
                self.storeys[s as usize].full += (f.kind == PropKind::Container) as i32;
                self.id += 1;
                out.props.push(Prop { id: self.id, model: name, scale: 1.0, pos, yaw, kind: f.kind, usage: self.usage[s as usize].into() });
            }
            _ => {
                let tint = self.any_tint();
                self.thing(room, name, pos, Quat::from_rotation_y(yaw), tint);
            }
        }
        if let Some(f) = USED.iter().find(|f| f.model == name && f.surface > 0.0 && f.half.x >= 0.9) {
            // Few have a computer, however large the place is.
            if self.desks.iter().filter(|d| (d.1.y - y).abs() < 1.0).count() < 4 {
                self.desks.push((f, pos, yaw));
            }
        }
        Put { s, room, spot, pos, yaw, top: w.4 }
    }
    /// Somewhere along the walls of a room.
    fn along(&mut self, out: &mut Built, room: usize, name: &'static str) -> Option<Put> {
        let mut runs: Vec<usize> = self.walls[room].iter().copied().filter(|k| self.runs[*k].len >= ware(name).1 * 2.0).collect();
        while !runs.is_empty() {
            let k = runs.swap_remove((self.r.u() % runs.len() as u64) as usize);
            let (half, len) = (ware(name).1, self.runs[k].len);
            // From a corner, or out from somewhere along it.
            let room_left = len - half * 2.0;
            let from = if self.r.chance(0.4) { 0.0 } else { self.r.f() * room_left };
            let n = (room_left / 0.2) as i32 + 1;
            for i in 0..n {
                let t = half + (from + i as f32 * 0.2) % (room_left + 0.001);
                if let Some(p) = self.place(out, k, name, t, 0.0) {
                    return Some(p);
                }
            }
        }
        None
    }
    /// The first place in the middle of the floor with room for all of it: (name, off to the side, off to the front,
    /// facing) each, the first one in the middle. The roomiest places are tried first.
    fn middle(&mut self, out: &mut Built, room: usize, s: i32, set: &[(&'static str, Vec2, f32)]) -> Option<Vec<Put>> {
        let st = &self.storeys[s as usize];
        // Not every point of a large room.
        let mut spots: Vec<usize> = self.nodes[room].iter().copied().step_by(1 + self.nodes[room].len() / 2500).filter(|k| st.wall[*k] > 0.8 && st.walk[*k]).collect();
        let mid = spots.iter().map(|k| self.at(*k)).sum::<Vec2>() / spots.len().max(1) as f32;
        spots.sort_by(|a, b| self.at(*a).distance_squared(mid).total_cmp(&self.at(*b).distance_squared(mid)));
        let first = self.r.chance(0.5);
        for k in spots.into_iter().step_by(3).take(60) {
            for d in if first { [Vec2::X, Vec2::Y] } else { [Vec2::Y, Vec2::X] } {
                let all = self.group(out, s, room, set, self.at(k), d);
                if all.is_some() {
                    return all;
                }
            }
        }
        None
    }
    /// All of it at once, the first one there and the others as `middle` says.
    fn group(&mut self, out: &mut Built, s: i32, room: usize, set: &[(&'static str, Vec2, f32)], c: Vec2, d: Vec2) -> Option<Vec<Put>> {
        let all: Vec<(Spot, Vec2)> = set.iter().map(|(name, o, a)| {
            let (w, n) = (ware(name), Vec2::from_angle(*a).rotate(d.perp()));
            (Spot { c: c + d * o.x + d.perp() * o.y, half: Vec2::new(w.1, w.2), d: -n.perp(), y: [0.0, w.3] }, n)
        }).collect();
        let spots: Vec<Spot> = all.iter().map(|a| a.0).collect();
        (all.iter().all(|a| self.free(s, room, a.0)) && self.settle(s, room, &spots, None)).then(|| set.iter().zip(all).map(|(p, (spot, n))| self.set(out, s, room, p.0, spot, n)).collect())
    }
    /// From the ceiling, where there is one.
    fn pend(&mut self, s: i32, room: usize, name: &'static str, p: Vec2) {
        let c = self.plan.cell_at(p);
        if (s + 1 < self.plan.b.levels as i32 || !self.plan.gable) && self.plan.has(s + 1, c.0, c.1) {
            self.thing(room, name, up(p, self.y(s) + STOREY - 0.22), Quat::IDENTITY, Vec3::ONE);
        }
    }
    /// Hang something on a wall, its middle at that height. (Half width, half height, how far it sticks out.)
    fn hang(&mut self, room: usize, name: &'static str, size: [f32; 3], high: f32) -> bool {
        for _ in 0..10 {
            let runs: Vec<usize> = self.walls[room].iter().copied().filter(|k| self.runs[*k].len > size[0] * 2.0 + 0.1).collect();
            if runs.is_empty() {
                return false;
            }
            let k = *self.r.pick(&runs);
            let t = self.r.range(size[0] + 0.05, self.runs[k].len - size[0] - 0.05);
            if self.pin(k, name, t, size, high) {
                return true;
            }
        }
        false
    }
    fn pin(&mut self, run: usize, name: &'static str, t: f32, size: [f32; 3], high: f32) -> bool {
        let r = &self.runs[run];
        let (s, room, n) = (r.s, r.room, r.n);
        if t < size[0] || t > r.len - size[0] || r.wins.iter().any(|x| x[0] < t + size[0] + 0.05 && x[1] > t - size[0] - 0.05 && x[2] < high + size[1] && x[3] > high - size[1]) {
            return false;
        }
        let c = r.o + r.d * t;
        let spot = Spot { c: c + n * (size[2] / 2.0 + 0.01), half: Vec2::new(size[0], size[2] / 2.0), d: r.d, y: [high - size[1], high + size[1]] };
        let st = &self.storeys[s as usize];
        // Clear of what is there, and with floor under it.
        let p = ((c + n * 0.3) / STEP).round().as_ivec2();
        if st.taken.hits(&spot) || self.node(p.x, p.y).is_none_or(|k| st.room[k] != Some(room as u16)) {
            return false;
        }
        self.storeys[s as usize].taken.push(spot);
        let w = self.plan.u * n.x + self.plan.w * n.y;
        // Things that were hung on a nail have slipped.
        let nailed = matches!(name, "painting" | "portrait" | "photo" | "wall_clock");
        let tilt = if nailed && self.r.chance(0.2 + self.mess) { self.r.range(-0.35, 0.35) } else if nailed { self.r.range(-0.03, 0.03) } else { 0.0 };
        let fallen = nailed && size[1] > 0.2 && self.r.chance(self.mess * 0.6);
        let turn = Quat::from_rotation_y(w.x.atan2(w.y));
        let (y, p) = (self.y(s), self.world(c));
        if fallen {
            // Down behind, leaning on the wall.
            let foot = Spot { c: c + n * 0.12, half: Vec2::new(size[0], 0.1), d: spot.d, y: [0.0, size[1] * 2.0] };
            if self.free(s, room, foot) {
                self.storeys[s as usize].taken.push(foot);
                self.thing(room, name, up(p + w * 0.09, y + size[1] * 0.98), turn * Quat::from_rotation_x(-0.2), Vec3::ONE);
                return true;
            }
        }
        self.thing(room, name, up(p + w * 0.004, y + high), turn * Quat::from_rotation_z(tilt), Vec3::ONE);
        true
    }
    /// Small things on a top, side by side. Some have fallen, and now and then one of them is worth taking.
    fn lay(&mut self, out: &mut Built, p: &Put, names: &[&'static str], loot: bool) {
        self.row(out, p, p.top, names, loot, 0.75);
    }
    fn row(&mut self, out: &mut Built, p: &Put, y: f32, names: &[&'static str], loot: bool, each: f32) {
        let n = names.len() + loot as usize;
        let mut slots: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            slots.swap(i, (self.r.u() % (i as u64 + 1)) as usize);
        }
        let half = p.spot.half - Vec2::new(0.09, 0.09);
        for (i, k) in slots.into_iter().enumerate() {
            let x = half.x * ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) + self.r.range(-0.2, 0.2) * half.x / n as f32;
            let z = self.r.range(-0.8, 0.5) * half.y.max(0.0);
            let at = |z: f32, y: f32| p.pos + Quat::from_rotation_y(p.yaw) * Vec3::new(x, y, z);
            let turn = self.r.range(-0.5, 0.5);
            let Some(name) = names.get(i) else {
                if self.r.chance(0.55) && self.storeys[p.s as usize].loot < self.most[1] {
                    self.storeys[p.s as usize].loot += 1;
                    let item = loot_item(self.usage[p.s as usize], &mut self.r);
                    self.id += 1;
                    out.props.push(item_prop(self.id, item, at(z, y), p.yaw + turn));
                }
                continue;
            };
            if !self.r.chance(each) {
                continue;
            }
            let tint = self.any_tint();
            if self.r.chance(self.mess * 0.5) {
                // On the floor in front of it, if it is in one piece at all.
                let c = p.spot.c + p.spot.d * x + p.spot.d.perp() * (p.spot.half.y + self.r.range(0.15, 0.6));
                let broken = matches!(*name, "plate" | "plates" | "bowl" | "mug" | "vase");
                let round = matches!(*name, "wine_bottle" | "jar" | "tumbler" | "mug" | "vase" | "candle" | "table_lamp" | "pot_plant" | "cereal_box");
                self.drop(p.s, p.room, if broken { "broken_plate" } else { name }, c, round && !broken);
                continue;
            }
            self.thing(p.room, name, at(z, y), Quat::from_rotation_y(p.yaw + turn), tint);
        }
    }
    /// On the floor, lying on its side if it would.
    fn drop(&mut self, s: i32, room: usize, name: &'static str, c: Vec2, side: bool) {
        if !self.free(s, room, Spot { c, half: Vec2::splat(0.1), d: Vec2::X, y: [0.0, 0.1] }) {
            return;
        }
        let q = Quat::from_rotation_y(self.r.range(0.0, TAU));
        let (q, lift) = if side { (q * Quat::from_rotation_x(FRAC_PI_2), 0.045) } else { (q, 0.0) };
        let tint = self.any_tint();
        let p = up(self.world(c), self.y(s) + lift);
        self.thing(room, name, p, q, tint);
    }
    /// Somewhere on the floor.
    fn strew(&mut self, s: i32, room: usize, name: &'static str) {
        for _ in 0..8 {
            if self.nodes[room].is_empty() {
                return;
            }
            let k = *self.r.pick(&self.nodes[room]);
            if self.storeys[s as usize].wall[k] > 0.2 {
                return self.drop(s, room, name, self.at(k), false);
            }
        }
    }
    /// A flat thing under everything else: laid where most of it is on the floor of the room.
    fn spread(&mut self, s: i32, room: usize, name: &'static str, half: Vec2, c: Vec2, d: Vec2) {
        let st = &self.storeys[s as usize];
        if self.under(Spot { c, half, d, y: [0.0, 0.1] }, 0.0).all(|k| st.room[k] == Some(room as u16) && st.wall[k] > 0.0) {
            let w = self.plan.u * d.x + self.plan.w * d.y;
            let yaw = -w.y.atan2(w.x) + self.r.range(-0.12, 0.12);
            let tint = self.any_tint();
            let p = up(self.world(c), self.y(s));
            self.thing(room, name, p, Quat::from_rotation_y(yaw), tint);
        }
    }

    /// Furnish the rooms that `which` says.
    pub fn furnish(&mut self, out: &mut Built, which: impl Fn(usize) -> bool) {
        for room in 0..self.uses.len() {
            if which(room) {
                self.room(out, room);
            }
        }
    }
    fn room(&mut self, out: &mut Built, room: usize) {
        let (s, kind) = self.uses[room];
        let area = self.nodes[room].len() as f32 * STEP * STEP;
        if area < 2.0 {
            return;
        }
        if kind.work() {
            self.work(out, room, s, kind, area);
            return self.windows(room, s, kind, area);
        }
        self.arrange(out, room, s, kind, area);
        // Where the walls between them are gone there is more than one room's worth.
        for k in 1..(area / 28.0) as usize {
            self.arrange(out, room, s, [Room::Bedroom, Room::Living, Room::Study, Room::Child][(k - 1) % 4], 20.0);
        }
        self.windows(room, s, kind, area);
    }
    fn arrange(&mut self, out: &mut Built, room: usize, s: i32, kind: Room, area: f32) {
        use Room::*;
        match kind {
            Kitchen => self.kitchen(out, room, s, true),
            Living => self.living(out, room, s, area),
            Studio => {
                self.kitchen(out, room, s, area > 14.0);
                self.bedroom(out, room, s, false);
                self.living(out, room, s, area);
            }
            Bedroom => self.bedroom(out, room, s, area > 9.0),
            Child => {
                self.along(out, room, "bed");
                if let Some(p) = self.along(out, room, "drawers") {
                    self.lay(out, &p, &["teddy", "table_lamp", "books_row"], true);
                }
                self.shelved(out, room, &["books_row", "teddy", "books_pile", "cardboard_box"]);
                self.along(out, room, "wardrobe");
                self.along(out, room, "plastic_crate");
                for name in ["blocks", "teddy", "blocks", "papers", "laundry"] {
                    self.strew(s, room, name);
                }
                self.hang(room, "photo", [0.08, 0.11, 0.03], 1.5);
            }
            Study => {
                if let Some(p) = self.along(out, room, "desk") {
                    self.lay(out, &p, &["books_pile", "telephone", "table_lamp", "papers"], true);
                    self.seat(out, &p, "chair");
                }
                for _ in 0..1 + (area > 12.0) as i32 {
                    self.along(out, room, "bookshelf");
                }
                self.shelved(out, room, &["books_row", "books_row", "books_pile", "vase", "photo_stand"]);
                self.along(out, room, "armchair");
                self.along(out, room, "floor_lamp");
                self.hang(room, "painting", [0.43, 0.32, 0.03], 1.55);
                self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.8);
                for name in ["papers", "papers", "open_book", "books_pile"] {
                    self.strew(s, room, name);
                }
            }
            Bath => {
                self.along(out, room, "bathtub");
                self.along(out, room, "toilet").map(|p| self.beside(&p, "toilet_roll"));
                if let Some(p) = self.along(out, room, "basin") {
                    self.row(out, &p, 0.872, &["toothbrushes", "soap_bottle"], false, 0.8);
                    self.over(&p, "mirror", [0.25, 0.29, 0.11], 1.5);
                }
                if let Some(p) = self.along(out, room, "washing_machine") {
                    self.lay(out, &p, &["towels", "soap_bottle"], true);
                }
                self.hang(room, "towel_rail", [0.29, 0.23, 0.1], 1.1);
                if area > 7.0 {
                    self.along(out, room, "cabinet");
                }
                for name in ["towels", "toilet_roll", "laundry"] {
                    if self.r.chance(0.5) {
                        self.strew(s, room, name);
                    }
                }
            }
            Hall => {
                self.hang(room, "coat_rack", [0.5, 0.65, 0.17], 1.6);
                self.along(out, room, "umbrella_stand");
                if let Some(p) = self.along(out, room, "nightstand") {
                    self.lay(out, &p, &["telephone", "photo_stand"], false);
                }
                if area > 6.0
                    && let Some(p) = self.along(out, room, "drawers")
                {
                    self.lay(out, &p, &["photo_stand", "vase", "candle"], true);
                    self.over(&p, "mirror", [0.25, 0.29, 0.11], 1.55);
                }
                let st = &self.storeys[s as usize];
                let clear: Vec<usize> = self.nodes[room].iter().copied().filter(|k| st.wall[*k] > 0.4).collect();
                if !clear.is_empty() {
                    let k = *self.r.pick(&clear);
                    let (c, d) = (self.at(k), if self.r.chance(0.5) { Vec2::X } else { Vec2::Y });
                    self.spread(s, room, "runner", Vec2::new(0.33, 0.85), c, d);
                }
                for _ in 0..1 + (area / 5.0) as i32 {
                    let (name, size) = *self.r.pick(&[("photo", [0.08, 0.11, 0.03]), ("portrait", [0.21, 0.28, 0.03]), ("painting", [0.43, 0.32, 0.03])]);
                    self.hang(room, name, size, 1.55);
                }
            }
            _ => {
                self.shelved(out, room, &["jar", "cardboard_box", "books_pile", "jar", "wine_bottle"]);
                self.shelved(out, room, &["jar", "jar", "towels", "wine_bottle", "cereal_box"]);
                for name in ["cardboard_box", "suitcase", "plastic_crate", "cardboard_box", "broom", "washing_machine", "bin", "cabinet"] {
                    if self.r.chance(0.7) {
                        self.along(out, room, name);
                    }
                }
            }
        }
    }
    /// Heating and curtains go with the windows, and rubbish with everything.
    fn windows(&mut self, room: usize, s: i32, kind: Room, area: f32) {
        for k in self.walls[room].clone() {
            for w in self.runs[k].wins.clone() {
                let mid = (w[0] + w[1]) / 2.0;
                if w[2] > 0.7 && w[2] < 1.2 {
                    self.pin(k, "radiator", mid, [0.55, 0.32, 0.12], 0.33);
                }
                if kind == Room::Bath || kind.work() && kind != Room::Guest || w[2] < 0.3 || self.r.chance(0.25) {
                    continue;
                }
                for (x, side) in [(w[0], -1.0), (w[1], 1.0)] {
                    // Where it doesn't hang in front of a cupboard or go into the corner.
                    let t = x + side * 0.08;
                    let r = &self.runs[k];
                    let (c, n) = (r.o + r.d * t, r.n);
                    let spot = Spot { c: c + n * 0.06, half: Vec2::new(0.18, 0.05), d: r.d, y: [0.9, 2.5] };
                    if t < 0.18 || t > r.len - 0.18 || self.r.chance(self.mess * 0.7) || self.storeys[s as usize].taken.hits(&spot) {
                        continue;
                    }
                    self.storeys[s as usize].taken.push(spot);
                    let f = self.plan.u * n.x + self.plan.w * n.y;
                    let p = up(self.world(c), self.y(s) + (w[3] + 0.12).min(2.7));
                    self.thing(room, "curtain", p, Quat::from_rotation_y(f.x.atan2(f.y)), Vec3::ONE);
                }
            }
        }
        // What has come down since.
        for _ in 0..(area * (0.08 + self.mess * 0.35)).ceil().min(20.0) as i32 {
            let name = *self.r.pick(&["plaster_bits", "plaster_bits", "papers", "glass_shards", "plaster_bits", if kind.work() { "glass_shards" } else { "books_pile" }, "wine_bottle"]);
            self.strew(s, room, name);
        }
    }
    fn kitchen(&mut self, out: &mut Built, room: usize, s: i32, table: bool) {
        // Along one wall, as long as there is room for.
        let mut runs: Vec<usize> = self.walls[room].clone();
        runs.sort_by(|a, b| self.runs[*b].len.total_cmp(&self.runs[*a].len));
        let units: &[&'static str] = if self.r.chance(0.5) { &["fridge", "counter", "sink_unit", "counter", "stove", "counter", "counter"] } else { &["counter", "counter", "stove", "counter", "sink_unit", "counter", "fridge"] };
        let mut done: HashSet<&str> = default();
        let mut tops = 0;
        for k in runs {
            let mut t = 0.03;
            while t < self.runs[k].len - 0.6 && !(done.contains("sink_unit") && done.contains("stove") && done.contains("fridge") && tops >= 3) {
                // The next one that is still wanted, or a counter.
                let Some(&name) = units.iter().find(|n| if **n == "counter" { tops < 1 + done.len() } else { !done.contains(**n) }) else { break };
                let half = ware(name).1;
                match self.place(out, k, name, t + half, 0.0) {
                    Some(p) => {
                        if name == "counter" {
                            tops += 1;
                            let two = [*self.r.pick(&["kettle", "plates", "jar", "knife_block"]), *self.r.pick(&["mug", "bowl", "tumbler", "wine_bottle", "cereal_box", "soap_bottle", "plates"])];
                            self.lay(out, &p, &two, tops % 2 == 0);
                        } else {
                            done.insert(name);
                        }
                        if name == "stove" && self.r.chance(0.7) {
                            let q = p.pos + Quat::from_rotation_y(p.yaw) * Vec3::new(0.16, 0.88, -0.1);
                            let turn = self.r.range(-2.0, 0.5);
                            let pot = *self.r.pick(&["pan", "kettle"]);
                            self.thing(room, pot, q, Quat::from_rotation_y(p.yaw + turn), Vec3::ONE);
                        }
                        if name != "fridge" {
                            self.pin(k, "wall_cupboard", t + 0.302, [0.3, 0.3, 0.33], 1.75);
                        }
                        t += half * 2.0 + 0.002;
                    }
                    None => t += 0.2,
                }
            }
        }
        if table {
            self.dine(out, room, s);
        }
        self.along(out, room, "bin");
        self.along(out, room, "broom");
        self.hang(room, "wall_clock", [0.15, 0.15, 0.04], 1.85);
        self.strew(s, room, "broken_plate");
        if self.r.chance(0.5) {
            self.strew(s, room, "cereal_box");
        }
    }
    /// A table with chairs round it, or against a wall where there is no room for that.
    fn dine(&mut self, out: &mut Built, room: usize, s: i32) {
        // Pushed in under it, which leaves more room to get past.
        let (a, b) = (0.45, std::f32::consts::PI);
        let sets: [&[(&'static str, Vec2, f32)]; 3] = [
            &[("dining_table", Vec2::ZERO, 0.0), ("chair", Vec2::new(-0.32, a), b), ("chair", Vec2::new(0.35, a + 0.04), b), ("chair", Vec2::new(-0.35, -a), 0.0), ("chair", Vec2::new(0.3, -a - 0.05), 0.0)],
            &[("dining_table", Vec2::ZERO, 0.0), ("chair", Vec2::new(-0.3, a), b), ("chair", Vec2::new(0.35, -a), 0.0)],
            &[("dining_table", Vec2::ZERO, 0.0)],
        ];
        let set = sets.iter().find_map(|set| self.middle(out, room, s, set));
        let laid = set.is_some();
        let table = set.map(|p| p[0]).or_else(|| self.along(out, room, "dining_table"));
        if let Some(p) = table {
            self.lay(out, &p, &["plate", "plate", "mug", "tumbler", "candle", "bowl"], true);
            if laid {
                self.pend(s, room, "pendant", p.pos.xz());
            }
        }
        // One of them has gone over.
        if self.r.chance(0.3 + self.mess) {
            let st = &self.storeys[s as usize];
            let spots: Vec<usize> = self.nodes[room].iter().copied().filter(|k| st.wall[*k] > 0.4).collect();
            for _ in 0..12 {
                if spots.is_empty() {
                    break;
                }
                let k = *self.r.pick(&spots);
            let c = self.at(k);
                let spot = Spot { c, half: Vec2::splat(0.4), d: Vec2::X, y: [0.0, 0.5] };
                if self.free(s, room, spot) {
                    self.storeys[s as usize].taken.push(spot);
                    let q = Quat::from_rotation_y(self.r.range(0.0, TAU)) * Quat::from_rotation_x(-FRAC_PI_2);
                    let p = up(self.world(c), self.y(s) + 0.26);
                    self.thing(room, "chair", p, q, Vec3::ONE);
                    break;
                }
            }
        }
    }
    fn living(&mut self, out: &mut Built, room: usize, s: i32, area: f32) {
        // Everything is arranged round the sofa.
        if let Some(p) = self.along(out, room, "sofa") {
            let n = p.spot.d.perp();
            self.spread(s, room, "rug", Vec2::new(1.0, 0.7), p.spot.c + n * 0.95, p.spot.d);
            for off in [0.95, 1.05, 0.88] {
                if let Some(t) = self.stand(out, s, room, "table", p.spot.c + n * off, n) {
                    self.lay(out, &t, &["magazines", "mug", "candle", "open_book"], true);
                    break;
                }
            }
            self.over(&p, "painting", [0.43, 0.32, 0.03], 1.6);
        }
        if let Some(p) = self.along(out, room, "sideboard") {
            let top = Put { top: 0.565, ..p };
            let q = Quat::from_rotation_y(p.yaw);
            let set = *self.r.pick(&["television", "television", "old_radio"]);
            self.thing(room, set, p.pos + q * Vec3::new(-0.3, 0.565, 0.0), q, Vec3::ONE);
            let half = Spot { c: p.spot.c + p.spot.d * 0.4, half: Vec2::new(0.4, 0.22), ..p.spot };
            self.lay(out, &Put { spot: half, pos: p.pos + q * Vec3::new(0.4, 0.0, 0.0), ..top }, &["photo_stand", "vase", "books_pile"], true);
        }
        self.along(out, room, "bookshelf");
        if area > 11.0 {
            self.along(out, room, "armchair");
            self.shelved(out, room, &["books_row", "vase", "photo_stand", "books_pile", "candle"]);
        }
        if area > 18.0 {
            self.dine(out, room, s);
            self.along(out, room, "cabinet");
        }
        if area > 26.0 {
            self.along(out, room, "bookshelf");
            self.along(out, room, "armchair");
        }
        self.along(out, room, "floor_lamp");
        self.along(out, room, "house_plant");
        for _ in 0..2 + (area / 9.0) as i32 {
            let (name, size) = *self.r.pick(&[("photo", [0.08, 0.11, 0.03]), ("portrait", [0.21, 0.28, 0.03]), ("painting", [0.43, 0.32, 0.03])]);
            self.hang(room, name, size, 1.6);
        }
        for name in ["magazines", "papers", "books_pile"] {
            self.strew(s, room, name);
        }
    }
    fn bedroom(&mut self, out: &mut Built, room: usize, s: i32, double: bool) {
        let bed = if double { self.along(out, room, "double_bed") } else { None }.or_else(|| self.along(out, room, "bed"));
        if let Some(p) = bed {
            for side in [-1.0, 1.0] {
                // By the head of it, against the same wall.
                let c = p.spot.c + p.spot.d * side * (p.spot.half.x + 0.27) - p.spot.d.perp() * (p.spot.half.y - 0.21);
                if let Some(t) = self.stand(out, s, room, "nightstand", c, p.spot.d.perp()) {
                    self.lay(out, &t, &[if side > 0.0 { "table_lamp" } else { "candle" }, "books_pile"], side > 0.0);
                }
            }
            self.over(&p, "painting", [0.43, 0.32, 0.03], 1.65);
            let foot = p.spot.c + p.spot.d.perp() * (p.spot.half.y + 0.45);
            self.spread(s, room, "rug", Vec2::new(1.0, 0.7), foot, p.spot.d);
        }
        self.along(out, room, "wardrobe");
        if let Some(p) = self.along(out, room, "drawers") {
            self.lay(out, &p, &["photo_stand", "vase", "candle", "books_row"], true);
            self.over(&p, "mirror", [0.25, 0.29, 0.11], 1.55);
        }
        self.along(out, room, "chair");
        self.hang(room, "portrait", [0.21, 0.28, 0.03], 1.6);
        self.hang(room, "photo", [0.08, 0.11, 0.03], 1.5);
        for name in ["laundry", "books_pile", "laundry"] {
            if self.r.chance(0.6) {
                self.strew(s, room, name);
            }
        }
    }
    /// Shelves with something on most of them.
    fn shelved(&mut self, out: &mut Built, room: usize, names: &[&'static str]) {
        if let Some(p) = self.along(out, room, "shelf") {
            for i in 1..5 {
                let two = [*self.r.pick(names), *self.r.pick(names)].map(|n| if n == "cardboard_box" { "books_row" } else { n });
                self.row(out, &p, 0.072 + i as f32 * 0.49, &two, i == 2, 0.7);
            }
        }
    }
    /// On the wall above something.
    fn over(&mut self, p: &Put, name: &'static str, size: [f32; 3], high: f32) {
        let hit = self.walls[p.room].iter().find_map(|&k| {
            let r = &self.runs[k];
            let q = p.spot.c - r.o;
            let off = q.dot(r.n);
            (r.s == p.s && r.room == p.room && r.n.dot(p.spot.d.perp()) > 0.99 && off > 0.0 && off < p.spot.half.y + 0.1 && q.dot(r.d) > 0.0 && q.dot(r.d) < r.len).then(|| (k, q.dot(r.d)))
        });
        if let Some((k, t)) = hit {
            self.pin(k, name, t, size, high);
        }
    }
    /// On the floor next to something.
    fn beside(&mut self, p: &Put, name: &'static str) {
        let c = p.spot.c + p.spot.d * (p.spot.half.x + 0.12);
        self.drop(p.s, p.room, name, c, false);
    }
    /// A chair pushed in under a desk.
    fn seat(&mut self, out: &mut Built, p: &Put, name: &'static str) {
        let n = p.spot.d.perp();
        let w = ware(name);
        let spot = Spot { c: p.spot.c + n * (p.spot.half.y + 0.02), half: Vec2::new(w.1, w.2), d: -p.spot.d, y: [0.0, w.3] };
        // The desk is no longer reached from where the chair is, but from behind it.
        self.storeys[p.s as usize].taken.remove(&p.spot);
        let way = self.ways[p.room].pop();
        if self.free(p.s, p.room, spot) && self.settle(p.s, p.room, &[spot], Some(spot.c + n * (w.2 + 0.5))) {
            self.set(out, p.s, p.room, name, spot, -n);
        } else {
            self.ways[p.room].extend(way);
        }
        self.storeys[p.s as usize].taken.push(p.spot);
    }
    /// Computers on the desks, and everything handed over.
    pub fn finish(self, out: &mut Built) {
        self.plan.screens(&self.desks, out);
        out.homes.push(self.fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what the homes hold and how long they take. Every home that can be got into is furnished, and quickly.
    #[test]
    fn homes_are_full() {
        let (city, blast, cover) = crate::world::make();
        for (usage, step) in [("home", 5), ("shop", 1), ("office", 1), ("food", 1), ("bar", 1), ("hotel", 1)] {
        let (mut homes, mut things, mut full, mut loot, mut beds, mut slow, mut all) = (0, 0, 0, 0, 0, (0, 0), 0);
        let mut empty = 0usize;
        for i in (0..city.buildings.len()).step_by(step) {
            let plan = Plan::new(&city, &blast, i);
            if city.buildings[i].usage != usage || plan.locked || blast.damage[i].amount > 0.9 {
                continue;
            }
            let mut b = Built::default();
            let t = std::time::Instant::now();
            plan.near(&city, &blast, &cover, &mut b);
            let t = t.elapsed().as_micros();
            (all, slow) = (all + t, slow.max((t, i)));
            let n = b.homes.iter().map(|h| h.count()).sum::<usize>();
            homes += 1;
            things += n;
            // Of the worst ruins there is nothing left to furnish.
            empty += (n < 15 && city.buildings[i].area > 40.0 && blast.damage[i].amount < 0.8) as usize;
            full += b.props.iter().filter(|p| p.kind == PropKind::Container).count();
            loot += b.props.iter().filter(|p| matches!(p.kind, PropKind::Item(_))).count();
            beds += b.props.iter().filter(|p| p.kind == PropKind::Bed).count();
        }
        println!("{homes} {usage}s, {:.0} things each, {empty} next to empty; {:.1} containers, {:.1} items and {:.1} beds each; {:.1} ms each, {:.0} ms for the slowest, {}", things as f32 / homes as f32, full as f32 / homes as f32, loot as f32 / homes as f32, beds as f32 / homes as f32, all as f32 / homes as f32 / 1000.0, slow.0 as f32 / 1000.0, slow.1);
        assert!(things > homes * 60 && empty * 20 < homes);
        }
    }
}
