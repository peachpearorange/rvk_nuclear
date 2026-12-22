//! Turns a footprint + damage into a ruin you can walk through.
//!
//! One smooth "how much is left standing here" field drives everything (walls, floors, roof,
//! rubble), so a collapsed corner is collapsed all the way up instead of being random holes.
use crate::blast::*;
use crate::city::*;
use crate::details;
use crate::geo::*;
use crate::items::*;
use crate::kit::*;
use crate::world::Cover;
use crate::prelude::*;

pub const STOREY: f32 = 3.0;
const CELL: f32 = 1.7; // floor grid; two cells make a flight of stairs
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
    Bed,
    RadBarrel,
    Note(usize),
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
    /// For the walkability tests: (doorway, outward) and (foot of stairs, direction, height).
    #[cfg(test)]
    pub doors: Vec<(Vec2, Vec2)>,
    #[cfg(test)]
    pub stairs: Vec<(Vec2, Vec2, f32)>,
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
    b: &'a Building,
    seed: u64,
    d: Damage,
    to_zero: Vec2,
    y0: f32,
    full: f32,
    edges: Vec<Edge>,
    // local frame along the longest wall
    o: Vec2,
    u: Vec2,
    w: Vec2,
    lo: Vec2,
    hi: Vec2,
    gable: bool,
    tint: Vec3,
    roof_tint: Vec3,
    skin: Mat,
}

/// "#rgb" or "#rrggbb"
fn hex(c: &str) -> Option<Vec3> {
    let c = c.strip_prefix('#')?;
    let n = c.len() / 3;
    let f = |i: usize| u8::from_str_radix(c.get(i * n..(i + 1) * n)?, 16).ok().map(|v| if n == 1 { v as f32 / 15.0 } else { v as f32 / 255.0 });
    Some(Vec3::new(f(0)?, f(1)?, f(2)?))
}
fn tint(b: &Building, r: &mut Rng) -> Vec3 {
    if let Some(c) = b.colour.as_deref().and_then(hex) {
        return c.powf(2.2).max(Vec3::splat(0.05));
    }
    // Reykjavik: brightly painted corrugated iron, pale rendered concrete.
    const IRON: [[f32; 3]; 9] = [[0.45, 0.07, 0.05], [0.08, 0.22, 0.12], [0.07, 0.16, 0.34], [0.6, 0.42, 0.1], [0.62, 0.62, 0.58], [0.62, 0.62, 0.58], [0.12, 0.13, 0.14], [0.2, 0.36, 0.4], [0.5, 0.45, 0.33]];
    const CONC: [[f32; 3]; 7] = [[0.62, 0.61, 0.57], [0.6, 0.55, 0.42], [0.45, 0.45, 0.43], [0.55, 0.47, 0.36], [0.42, 0.47, 0.47], [0.6, 0.6, 0.58], [0.5, 0.36, 0.28]];
    Vec3::from(*if b.mat == "iron" { r.pick(&IRON) } else { r.pick(&CONC) })
}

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
        let mut plan = Plan {
            b,
            seed: i as u64,
            d,
            to_zero: (blast.zero - b.centre).normalize_or_zero(),
            y0: b.base + 0.12,
            full: b.levels as f32 * STOREY,
            edges: vec![],
            o: b.centre,
            u,
            w,
            lo,
            hi,
            gable: b.roof == "gable",
            // thirty years of salt wind have dulled the paint
            tint: { let t = tint(b, &mut r); t.lerp(Vec3::splat(t.element_sum() / 3.0), 0.3) } * if d.burned { 0.4 } else { 0.75 },
            roof_tint: Vec3::from(*r.pick(&[[0.16, 0.09, 0.06], [0.2, 0.12, 0.08], [0.1, 0.1, 0.1], [0.14, 0.14, 0.13], [0.07, 0.1, 0.08], [0.2, 0.07, 0.05]])),
            skin: if b.mat == "iron" { Mat::Iron } else { Mat::Plaster },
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
        plan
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
        let w = ((p - self.o).dot(self.w) - self.mid_w()).abs() / ((self.hi.y - self.lo.y) / 2.0);
        self.rise() * (1.0 - w).max(0.0)
    }
    fn cell_poly(&self, i: i32, j: i32, extra: Option<(Vec2, f32)>, size: f32) -> Vec<Vec2> {
        let (x, y) = (i as f32 * size, self.mid_w() + j as f32 * size);
        let (c, d) = (self.u.dot(self.o), self.w.dot(self.o));
        let mut planes = vec![(-self.u, -x - c), (self.u, x + size + c), (-self.w, -y - d), (self.w, y + size + d)];
        planes.extend(extra);
        clip(&self.b.poly, &planes)
    }
    fn cell_mid(&self, i: i32, j: i32, size: f32) -> Vec2 {
        self.world(Vec2::new((i as f32 + 0.5) * size, self.mid_w() + (j as f32 + 0.5) * size))
    }
    fn corners(&self, i: i32, j: i32) -> [Vec2; 4] {
        [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(a, b)| self.world(Vec2::new((i + a) as f32 * CELL, self.mid_w() + (j + b) as f32 * CELL)))
    }
    fn range(&self, size: f32) -> (i32, i32, i32, i32) {
        let m = self.mid_w();
        ((self.lo.x / size).floor() as i32, (self.hi.x / size).ceil() as i32, ((self.lo.y - m) / size).floor() as i32, ((self.hi.y - m) / size).ceil() as i32)
    }

    /// Cheap version for the distance: outer walls with painted-on windows, and the roof.
    pub fn far(&self, g: &mut Geo) {
        let y0 = self.y0;
        let c = self.tint * 0.64;
        let blank = [Vec2::splat(0.03); 4];
        for e in &self.edges {
            let mut i = 0;
            while i < e.n {
                let mut k = i + 1;
                while k < e.n && (e.tops[k] - e.tops[i]).abs() < 0.3 {
                    k += 1;
                }
                let (a, b, top) = (e.at(i), e.at(k), e.tops[i]);
                let s = (top / STOREY).floor();
                let wide = e.a.distance(e.b) / e.n as f32 > 1.7;
                let uv = if wide { [Vec2::new(0.0, s), Vec2::new((k - i) as f32, s), Vec2::new((k - i) as f32, 0.0), Vec2::ZERO] } else { blank };
                let face = |g: &mut Geo, lo: f32, hi: f32, uv| {
                    if hi - lo > 0.05 {
                        g.quad([up(a, y0 + lo), up(b, y0 + lo), up(b, y0 + hi), up(a, y0 + hi)], uv, c)
                    }
                };
                face(g, self.b.low - y0 - 0.6, 0.0, blank);
                face(g, 0.0, s * STOREY, uv);
                face(g, s * STOREY, top, blank);
                if self.gable && top >= self.full {
                    self.gable_end(g, a, b, c, true);
                }
                i = k;
            }
        }
        let rc = if self.gable { self.roof_tint * 0.64 } else { Vec3::splat(0.2) };
        let size = if self.d.amount < 0.3 { 1000.0 } else { CELL * 2.0 };
        let (i0, i1, j0, j1) = if size > 100.0 { (-1, 1, -1, 1) } else { self.range(size) };
        let top = y0 + self.full;
        for i in i0..i1 {
            for j in j0..j1 {
                let q = self.cell_poly(i, j, None, size);
                if q.len() < 3 {
                    continue;
                }
                let s = if size > 100.0 { 1.0 } else { self.standing(self.cell_mid(i, j, size)) };
                if s > 0.93 {
                    far_poly(g, &q, |p| top + self.roof(p), rc);
                } else if s * self.full > STOREY {
                    let y = y0 + (s * self.full / STOREY).floor() * STOREY;
                    far_poly(g, &q, |_| y, Vec3::splat(0.12));
                } else {
                    let y = y0 + self.mound(self.cell_mid(i, j, size));
                    far_poly(g, &q, |_| y, Vec3::splat(0.13));
                }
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
    fn mound(&self, p: Vec2) -> f32 {
        let lost = (1.15 - self.standing(p) * 1.7).clamp(0.0, 1.0);
        let n = self.b.poly.len();
        let edge = (0..n)
            .map(|i| {
                let (a, b) = (self.b.poly[i], self.b.poly[(i + 1) % n]);
                let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                p.distance(a.lerp(b, t))
            })
            .fold(f32::MAX, f32::min);
        lost * (0.55 * self.b.levels as f32 + 0.4).min(3.2) * (0.35 + 1.1 * noise(p / 2.6, self.seed + 1)) * (edge / 2.4).clamp(0.06, 1.0)
    }

    pub fn near(&self, city: &City, blast: &Blast, cover: &Cover, out: &mut Built) {
        let who = details::faction(city, blast, self.o);
        let mut r = Rng::new(self.seed + 1000);
        let y0 = self.y0;
        let soot = if self.d.burned { 0.35 } else { 0.8 };
        let inner = Vec3::new(0.62, 0.6, 0.52) * soot * r.range(0.8, 1.0);
        let grey = Vec3::splat(0.5) * soot;
        let levels = self.b.levels as i32;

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
                    doors.push(((y0 - city.ground(p)).abs() + if i > 0 && i + 1 < e.n { 0.0 } else { 0.4 } + r.f() * 0.3, ei, i));
                }
            }
        }
        doors.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut open: Vec<(usize, usize)> = doors.first().map(|d| (d.1, d.2)).into_iter().collect();
        if self.b.area > 120.0 {
            open.extend(doors.iter().find(|d| d.1 != open[0].0).map(|d| (d.1, d.2)));
        }

        // ---- stairs: four full cells in a row (landing, two of stairs, landing) with room to walk round
        let (i0, i1, j0, j1) = self.range(CELL);
        let whole = |i: i32, j: i32| self.corners(i, j).iter().all(|c| inside(&self.b.poly, *c));
        let mut stairs = None;
        if levels > 1 {
            'find: for j in j0..j1 {
                for i in i0..i1 {
                    if (0..4).all(|k| whole(i + k, j)) && ((0..4).all(|k| whole(i + k, j + 1)) || (0..4).all(|k| whole(i + k, j - 1))) {
                        stairs = Some((i + 1, j));
                        break 'find;
                    }
                }
            }
        }
        let is_stair = |i: i32, j: i32| stairs.is_some_and(|(a, b)| j == b && (i == a || i == a + 1));
        // Is there a floor here at this level? (level 0 = ground, `levels` = roof)
        let intact = |s: i32, i: i32, j: i32| s == 0 || self.standing(self.cell_mid(i, j, CELL)) * self.full >= s as f32 * STOREY - if s == levels { 0.2 } else { 0.7 };

        // A slab needs neighbours to hang on to, or it would float.
        let has = |s: i32, i: i32, j: i32| intact(s, i, j) && (s == 0 || [(0, -1), (1, 0), (0, 1), (-1, 0)].iter().filter(|(a, b)| intact(s, i + a, j + b)).count() > 2);

        // ---- walls
        for (ei, e) in self.edges.iter().enumerate() {
            let inn = -e.out * THICK;
            let mut named = false;
            for i in 0..e.n {
                let (a, b) = (e.at(i), e.at(i + 1));
                let (ia, ib) = (if i == 0 { e.ina } else { inn }, if i + 1 == e.n { e.inb } else { inn });
                let w = a.distance(b);
                let top = e.tops[i];
                let door = open.contains(&(ei, i));
                // foundation
                self.wall(out, self.skin, a, b, [ia, ib], self.b.low - 0.6 - y0, 0.0, self.tint * 0.7, inner, grey);
                let mut s = 0;
                while (s as f32) * STOREY < top - 0.05 {
                    let y = s as f32 * STOREY;
                    let h = (top - y).min(STOREY);
                    let k = Rng::new(self.seed * 911 + ei as u64 * 131 + i as u64 * 17 + s as u64).f();
                    let tall_glass = self.b.mat == "glass";
                    let (ww, sill, head) = if door && s == 0 {
                        (1.2, 0.0, 2.15)
                    } else if tall_glass {
                        (w - 0.25, 0.1, 2.9)
                    } else if w < 1.7 || k < 0.14 {
                        (0.0, 0.0, 0.0)
                    } else if self.b.usage == "shop" && s == 0 || self.b.usage == "food" && s == 0 {
                        (w - 0.6, 0.5, 2.4)
                    } else {
                        (1.25, 0.95, 2.3)
                    };
                    // Blown out: the opening swallows the whole panel.
                    let gone = self.d.amount > 0.35 && k > 1.0 - (self.d.amount - 0.3) * 0.35 && !door;
                    if gone && h >= STOREY {
                        self.wall(out, self.skin, a, b, [ia, ib], y, y + 0.5 + k * 0.3, self.tint, inner, grey);
                    } else if ww == 0.0 || h < head + 0.1 {
                        if !(door && s == 0) {
                            self.wall(out, self.skin, a, b, [ia, ib], y, y + h, self.tint, inner, grey);
                            if w > 1.6 && h > 1.4 {
                                let (u, n) = (up((b - a) / w, 0.0), up(e.out, 0.0));
                                let mut q = Rng::new(self.seed * 77 + ei as u64 * 131 + i as u64 * 7 + s as u64);
                                let open = city.building_at(a.lerp(b, 0.5) + e.out * 1.5).is_none();
                                let words = (s == 0 && open && h > 2.5 && q.chance(0.3)).then_some(who);
                                details::wall(out, &mut q, up(a, y0 + y), u, n, w, h, self.d.amount, self.skin == Mat::Plaster, words);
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
                        self.wall(out, self.skin, a, p, [ia, inn], y, y + h, self.tint, inner, grey);
                        self.wall(out, self.skin, q, b, [inn, ib], y, y + h, self.tint, inner, grey);
                        if sill > 0.0 {
                            self.wall(out, self.skin, p, q, [inn; 2], y, y + sill, self.tint, inner, grey);
                        }
                        self.wall(out, self.skin, p, q, [inn; 2], y + head, y + h, self.tint, inner, grey);
                        // cracks run from the corners of openings
                        if self.skin == Mat::Plaster && !tall_glass && h >= STOREY {
                            let mut q = Rng::new(self.seed * 79 + ei as u64 * 137 + i as u64 * 11 + s as u64);
                            let (u, n) = (up((b - a) / w, 0.0), up(e.out * 0.012, 0.0));
                            for (c, sx, yy, sy) in [(p, -1.0, head, 1.0), (q2, 1.0, head, 1.0), (p, -1.0, sill, -1.0), (q2, 1.0, sill, -1.0)] {
                                if q.chance(0.08 + self.d.amount * 0.45) {
                                    let len = q.range(0.4, 1.0);
                                    crack(out.small(Mat::Paint), &mut q, up(c, y0 + y + yy) + n, u, Vec3::Y, Vec2::new(sx * 0.7, sy), len, 0.018);
                                }
                            }
                        }
                        if s == 0 && matches!(&*self.b.usage, "shop" | "food") && h >= STOREY && w > 1.8 && city.building_at(a.lerp(b, 0.5) + e.out * 2.5).is_none() {
                            let mut q = Rng::new(self.seed * 83 + ei as u64 * 139 + i as u64 * 11);
                            let (o, u, n) = (up(a, y0 + y), up((b - a) / w, 0.0), up(e.out, 0.0));
                            if !named && w > 2.0 {
                                let name = *q.pick(&crate::streets::SHOPS);
                                crate::streets::shop_front(out, &mut q, o, u, n, w, Some(name));
                                named = true;
                            }
                            if !door && !gone && q.chance(0.6) {
                                crate::streets::shop_front(out, &mut q, o, u, n, w, None);
                            }
                        }
                        // head of the opening
                        let g = out.g(Mat::Concrete);
                        let (l, t) = (y0 + y + sill, y0 + y + head);
                        g.face(up(p + inn, t), up(q + inn, t), up(q, t), up(p, t), grey);
                        if self.skin == Mat::Iron && !door && !gone {
                            // White wooden casings, and what is left of the sash.
                            let turn = Quat::from_rotation_y(-(b - a).y.atan2((b - a).x));
                            let white = Vec3::splat(0.85 + 0.1 * k) * (0.4 + 0.6 * soot);
                            let (c, wide, tall) = (p.lerp(q, 0.5) + e.out * 0.03, p.distance(q) / 2.0, (t - l) / 2.0);
                            let u = (q - p).normalize_or_zero();
                            let g = out.small(Mat::Planks);
                            let mut slat = |x: f32, y: f32, hx: f32, hy: f32, back: f32, hz: f32| g.block(up(c + u * x - e.out * back, l + tall + y), Vec3::new(hx, hy, hz), turn, white);
                            slat(-wide - 0.05, 0.0, 0.065, tall + 0.1, 0.0, 0.035);
                            slat(wide + 0.05, 0.0, 0.065, tall + 0.1, 0.0, 0.035);
                            slat(0.0, tall + 0.07, wide + 0.16, 0.08, -0.01, 0.045);
                            slat(0.0, -tall - 0.04, wide + 0.14, 0.045, -0.02, 0.07);
                            if k < 0.75 {
                                slat(0.0, tall * 0.35, wide, 0.03, 0.1, 0.025);
                                slat(0.0, if k < 0.5 { 0.0 } else { tall * 0.67 }, 0.028, if k < 0.5 { tall } else { tall * 0.33 }, 0.1, 0.025);
                            }
                        }
                        if tall_glass {
                            // Harpa's steel honeycomb, glass long gone
                            let o = e.out * 0.15;
                            let (c, st) = ((l + t) / 2.0, Vec3::splat(0.25));
                            let m = p.lerp(q, 0.5) + o;
                            for (x, yy) in [(p, l), (q, l), (p, t), (q, t)] {
                                out.g(Mat::Rust).bar(up(x + o, yy), up(m + (x - p.lerp(q, 0.5)) * 0.4, c), 0.06, st);
                            }
                        } else if !door && s < 2 && k > 0.3 && k < 0.42 {
                            // boarded up
                            for n in 0..4 {
                                let yy = l + 0.2 + n as f32 * (head - sill - 0.3) / 3.5;
                                let tilt = (k * 97.0 * (n + 1) as f32).sin() * 0.09;
                                out.g(Mat::Planks).bar(up(p + e.out * 0.05, yy - tilt), up(q + e.out * 0.05, yy + tilt), 0.07, Vec3::splat(0.55));
                            }
                            out.shapes.push(Shape::Wall { a: p, b: q, y0: l, y1: t });
                        }
                    }
                    s += 1;
                }
                if self.gable && top >= self.full {
                    self.gable_end(out.g(self.skin), a, b, self.tint, false);
                    self.gable_end(out.g(Mat::Planks), b + ib, a + ia, inner * 0.7, false);
                }
            }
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
                    if roof && self.gable {
                        out.g(Mat::Iron).poly(&q, |p| y + self.roof(p) + 0.06, true, self.roof_tint * soot.max(0.5) * 1.2);
                        out.g(Mat::Planks).poly(&q, |p| y + self.roof(p), false, Vec3::splat(0.4) * soot);
                        let g = if self.cell_mid(i, j, CELL).dot(self.w) - self.o.dot(self.w) > self.mid_w() { -1.0 } else { 1.0 } * self.rise() / ((self.hi.y - self.lo.y) / 2.0) * self.w;
                        out.shapes.push(Shape::Tile { p: q.clone(), c: y + self.roof(c) - g.dot(c), g });
                        continue;
                    }
                    out.g(if roof { Mat::Concrete } else { floor_mat }).poly(&q, |_| y + LIFT, true, Vec3::splat(0.6) * soot);
                    out.g(Mat::Plaster).poly(&q, |_| y - 0.2, false, inner * 0.8);
                    out.shapes.push(Shape::Tile { p: q.clone(), c: y, g: Vec2::ZERO });
                    // broken edges
                    for (n, (di, dj)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
                        if whole(i, j) && (!has(s, i + di, j + dj) || is_stair(i + di, j + dj)) {
                            let (a, b) = (k[n], k[(n + 1) % 4]);
                            out.g(Mat::Concrete).face(up(b, y - 0.2), up(a, y - 0.2), up(a, y), up(b, y), grey);
                            out.g(Mat::Concrete).face(up(a, y - 0.2), up(b, y - 0.2), up(b, y), up(a, y), grey);
                            if !is_stair(i + di, j + dj) && r.chance(0.4) {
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
            for s in 0..levels - 1 {
                if !(has(s, i - 1, j) && has(s + 1, i + 2, j)) {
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
                if city.building_at(p).is_none() && city.building_at(m + e.out * (rad * 1.5 + 1.0)).is_none() && city.water(p).is_none() {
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
        if self.b.area > 40.0 && self.b.usage != "workshop" && self.b.mat != "glass" {
            let mut parts = vec![];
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
            let node = |vert: bool, line: i32, t: i32| {
                let (x, y) = if vert { (line, t) } else { (t, line) };
                self.world(Vec2::new(x as f32 * CELL, self.mid_w() + y as f32 * CELL))
            };
            for p in parts {
                let side = |t: i32, k: i32| if p.vert { (p.line - k, t) } else { (t, p.line - k) };
                let cells: Vec<i32> = (p.lo..p.hi).filter(|t| (0..2).all(|k| whole(side(*t, k).0, side(*t, k).1))).collect();
                // Without room for a door there can be no wall.
                let Some(&door) = cells.get(((r.f() * 0.6 + 0.2) * cells.len() as f32) as usize) else { continue };
                for s in 0..levels {
                    for t in p.lo..p.hi {
                        let ((x, y), (x2, y2)) = (side(t, 0), side(t, 1));
                        if !(has(s, x, y) && has(s, x2, y2) && has(s + 1, x, y) && has(s + 1, x2, y2)) || self.d.amount > 0.4 && r.chance(self.d.amount * 0.3) {
                            continue;
                        }
                        // Room to get on and off the stairs.
                        if stairs.is_some_and(|(a, b)| if p.vert { p.line >= a - 1 && p.line <= a + 3 && (t - b).abs() <= 1 } else { p.line >= b && p.line <= b + 1 && t >= a - 1 && t <= a + 2 || (p.line == b - 1 || p.line == b + 2) && (t == a - 1 || t == a + 2) }) {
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
                            || self.edges.iter().any(|e| e.out.dot(d).abs() < 0.7 && near(m, e.a, e.b) < 0.8)
                            || s == 0 && open.iter().any(|&(ei, i)| [0.6, 1.3].iter().any(|k| near(self.edges[ei].at(i).lerp(self.edges[ei].at(i + 1), 0.5) - self.edges[ei].out * k, a, b) < 0.75))
                        {
                            continue;
                        }
                        let (lo, hi) = (s as f32 * STOREY, (s + 1) as f32 * STOREY - 0.2);
                        let n = d.perp() * 0.05;
                        let col = inner * if self.b.usage == "office" { 1.0 } else { 0.85 };
                        let mut bit = |a: Vec2, b: Vec2, lo: f32| self.wall(out, Mat::Plaster, a - n, b - n, [n * 2.0; 2], lo, hi, col, col, col);
                        if t == door {
                            bit(a, m - d * 0.55, lo);
                            bit(m + d * 0.55, b, lo);
                            bit(m - d * 0.55, m + d * 0.55, lo + 2.1);
                            let g = out.g(Mat::Concrete);
                            let (a, b, y) = (m - d * 0.55, m + d * 0.55, y0 + lo + 2.1);
                            g.face(up(a + n, y), up(b + n, y), up(b - n, y), up(a - n, y), col);
                            // casing
                            let turn = Quat::from_rotation_y(-d.y.atan2(d.x));
                            for x in [-0.55, 0.55] {
                                out.small(Mat::Paint).block(up(m + d * x, y0 + lo + 1.05), Vec3::new(0.035, 1.05, 0.075), turn, Vec3::splat(0.3) * soot);
                            }
                            out.small(Mat::Paint).block(up(m, y), Vec3::new(0.62, 0.04, 0.075), turn, Vec3::splat(0.3) * soot);
                        } else {
                            // Corners overlap a little, so that none stays open.
                            bit(a - d * 0.04, b + d * 0.04, lo);
                        }
                        inner_walls.push((s, a, b));
                    }
                }
            }
        }

        // ---- furniture against the walls, loot on it
        let mut n = 0u64;
        let mut id = || {
            n += 1;
            self.seed * 4096 + n
        };
        for s in 0..levels {
            let y = y0 + s as f32 * STOREY;
            let mut count = 0;
            for (ei, e) in self.edges.iter().enumerate() {
                let yaw = (-e.out.x).atan2(-e.out.y);
                for i in 0..e.n {
                    let m = e.at(i).lerp(e.at(i + 1), 0.5);
                    let p = m - e.out * 0.75;
                    let (ci, cj) = (((p - self.o).dot(self.u) / CELL).floor() as i32, (((p - self.o).dot(self.w) - self.mid_w()) / CELL).floor() as i32);
                    let blocked = open.contains(&(ei, i)) && s == 0 || stairs.is_some_and(|(a, b)| (cj - b).abs() <= 1 && ci >= a - 2 && ci <= a + 3);
                    if blocked || count >= 9 || e.tops[i] < (s as f32 + 0.8) * STOREY || !inside(&self.b.poly, p) || !has(s, ci, cj) || self.mound(p) > 0.1 && s == 0 || !r.chance(0.42) {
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
    }

    /// Wall slab with collision, `inn` thick at either end. Heights are relative to the ground floor.
    #[allow(clippy::too_many_arguments)]
    fn wall(&self, out: &mut Built, m: Mat, a: Vec2, b: Vec2, inn: [Vec2; 2], lo: f32, hi: f32, co: Vec3, ci: Vec3, cap: Vec3) {
        if hi - lo < 0.02 || a.distance_squared(b) < 1e-4 {
            return;
        }
        let (l, h) = (self.y0 + lo, self.y0 + hi);
        out.g(m).face(up(a, l), up(b, l), up(b, h), up(a, h), co);
        let (a2, b2) = (a + inn[0], b + inn[1]);
        out.g(Mat::Plaster).face(up(b2, l), up(a2, l), up(a2, h), up(b2, h), ci);
        let g = out.g(Mat::Concrete);
        g.face(up(a, h), up(b, h), up(b2, h), up(a2, h), cap);
        g.face(up(b, l), up(b2, l), up(b2, h), up(b, h), cap);
        g.face(up(a2, l), up(a, l), up(a, h), up(a2, h), cap);
        out.shapes.push(Shape::Wall { a: a + inn[0] / 2.0, b: b + inn[1] / 2.0, y0: l, y1: h });
    }
}

/// A wall between rooms, along a line of the grid of cells.
struct Part {
    vert: bool,
    line: i32,
    lo: i32,
    hi: i32,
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

fn far_poly(g: &mut Geo, p: &[Vec2], y: impl Fn(Vec2) -> f32, c: Vec3) {
    let flat: Vec<f32> = p.iter().flat_map(|v| [v.x, v.y]).collect();
    for t in earcutr::earcut(&flat, &[], 2).unwrap_or_default().chunks_exact(3) {
        let mut q = [p[t[0]], p[t[1]], p[t[2]]];
        if (q[1] - q[0]).perp_dot(q[2] - q[0]) > 0.0 {
            q.swap(1, 2);
        }
        g.fan(&q.map(|v| up(v, y(v))), &[Vec2::splat(0.03); 3], c);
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
        for i in (0..city.buildings.len()).step_by(7) {
            if blast.damage[i].amount > 0.5 || city.buildings[i].area < 40.0 {
                continue;
            }
            let mut b = Built::default();
            Plan::new(&city, &blast, i).near(&city, &blast, &cover, &mut b);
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
        assert!(doors > 300 && stairs > 100);
        assert!(doors_ok * 100 >= doors * 95, "doors {doors_ok}/{doors}");
        assert!(stairs_ok * 100 >= stairs * 95, "stairs {stairs_ok}/{stairs}");
    }

    /// Every room can be walked into from the front door.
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
            let Some((door, out)) = b.doors.first().copied() else { continue };
            let (i0, i1, j0, j1) = plan.range(CELL);
            let y = plan.y0;
            let whole: HashSet<(i32, i32)> = (i0..i1).flat_map(|i| (j0..j1).map(move |j| (i, j))).filter(|&(i, j)| inside(&plan.b.poly, plan.cell_mid(i, j, CELL)) && solids.floor(&city, plan.cell_mid(i, j, CELL), y + 0.6) < y + 0.3).collect();
            let start = door - out * 1.2;
            let Some(&first) = whole.iter().min_by(|a, b| plan.cell_mid(a.0, a.1, CELL).distance(start).total_cmp(&plan.cell_mid(b.0, b.1, CELL).distance(start))) else { continue };
            let (mut seen, mut todo) = (HashSet::from([first]), vec![first]);
            while let Some(c) = todo.pop() {
                for (x, z) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                    let n = (c.0 + x, c.1 + z);
                    if whole.contains(&n) && !seen.contains(&n) {
                        let (p, q) = (plan.cell_mid(c.0, c.1, CELL), plan.cell_mid(n.0, n.1, CELL));
                        if walk(&city, &solids, up(p, y), (q - p).normalize(), CELL + 0.1).xz().distance(q) < 0.6 {
                            seen.insert(n);
                            todo.push(n);
                        } else {
                            walls += 1;
                        }
                    }
                }
            }
            all += whole.len();
            reached += seen.len();
        }
        println!("reached {reached} of {all} cells, {walls} blocked steps");
        assert!(reached * 100 >= all * 93, "{reached}/{all}");
    }
}
