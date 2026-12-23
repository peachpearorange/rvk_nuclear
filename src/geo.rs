//! Mesh building and collision: the two things every piece of world geometry needs.
use crate::city::*;
use crate::prelude::*;
use std::collections::HashMap;

/// What a surface is made of. Must match `surface()` in world.wgsl.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mat {
    // photo textures
    #[default]
    Plaster,
    Iron,
    Concrete,
    Planks,
    Floor,
    Rust,
    Rubble,
    /// Plain and two-sided: loose cloth, grass, bones, paint.
    Paint,
    /// Unlit and two-sided: embers, candles, runes.
    Glow,
    /// Far-away walls with a window in every panel.
    Facade,
    Water,
    // patterns made in the shader, for models
    /// Painted sheet metal, chipped down to rust.
    Metal,
    Cloth,
    Skin,
    Plastic,
    /// Dark and glossy: glass, lenses, eyes.
    Gloss,
    /// Bare worn steel.
    Steel,
    Leather,
    /// Sprigs cut out of leaves.png, lit from outside the crown whichever side you see.
    Leaf,
    /// Hills and mountains beyond the map.
    Land,
    /// Trunks and boughs made by `Geo::limb`.
    Bark,
    /// Strips of strands, cut out by the shader. See heads.rs.
    Hair,
    /// Measured from the pupil.
    Eye,
    /// Woollens, with the stitches they are made of.
    Knit,
    /// The skin of what should not be walking.
    Flesh,
    Fur,
}
/// Which tree it comes from. Must match `bark()` in world.wgsl.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bark {
    Birch,
    Willow,
    Spruce,
    Poplar,
    Rowan,
    /// Long dead: the bark has fallen off.
    Bare,
}
impl Mat {
    pub fn two_sided(self) -> bool {
        matches!(self, Mat::Paint | Mat::Glow | Mat::Facade | Mat::Leaf)
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nor: [i8; 4],
    pub tan: [i8; 4],
    pub uv: [f32; 2],
    /// Square root of half the linear colour, then the material.
    pub col: [u8; 4],
}
pub fn snorm(v: Vec3) -> [i8; 4] {
    [(v.x * 127.0) as i8, (v.y * 127.0) as i8, (v.z * 127.0) as i8, 0]
}

#[derive(Default, Clone)]
pub struct Geo {
    pub v: Vec<Vertex>,
    pub idx: Vec<u32>,
    pub mat: Mat,
    /// Every block, bar and boulder: centre, half-size, rotation. `Solids::harden` makes them bump into you.
    pub blocks: Vec<(Vec3, Vec3, Quat)>,
}

impl Geo {
    pub fn of(mat: Mat) -> Geo {
        Geo { mat, ..default() }
    }
    pub fn m(&mut self, mat: Mat) -> &mut Geo {
        self.mat = mat;
        self
    }
    pub fn vert(&mut self, p: Vec3, n: Vec3, t: Vec3, uv: Vec2, c: Vec3) -> u32 {
        let c = (c / 2.0).max(Vec3::ZERO).min(Vec3::ONE).powf(0.5) * 255.0;
        self.v.push(Vertex { pos: p.to_array(), nor: snorm(n), tan: snorm(t), uv: uv.to_array(), col: [c.x as u8, c.y as u8, c.z as u8, self.mat as u8] });
        self.v.len() as u32 - 1
    }
    /// Quad a-b-c-d, counter-clockwise from the visible side; a-b is the texture's u direction.
    pub fn quad(&mut self, q: [Vec3; 4], uv: [Vec2; 4], c: Vec3) {
        self.fan(&q, &uv, c);
    }
    /// Convex polygon, counter-clockwise from the visible side.
    pub fn fan(&mut self, q: &[Vec3], uv: &[Vec2], c: Vec3) {
        let n = (1..q.len() - 1).map(|i| (q[i] - q[0]).cross(q[i + 1] - q[0])).sum::<Vec3>().normalize_or_zero();
        let t = (q[1] - q[0]).normalize_or_zero();
        let k = self.v.len() as u32;
        for (p, u) in q.iter().zip(uv) {
            self.vert(*p, n, t, *u, c);
        }
        for i in 1..q.len() as u32 - 1 {
            self.idx.extend([k, k + i, k + i + 1]);
        }
    }
    /// Grass blade: lit as if it faced the sky, whichever side you see.
    pub fn blade(&mut self, a: Vec3, b: Vec3, tip: Vec3, c: Vec3) {
        let k = self.v.len() as u32;
        for (p, s) in [(a, 0.45), (b, 0.45), (tip, 1.1)] {
            self.vert(p, Vec3::Y, Vec3::X, Vec2::ZERO, c * s);
        }
        self.idx.extend([k, k + 1, k + 2]);
    }
    /// Quad textured in metres (2 m per repeat).
    pub fn face(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Vec3) {
        let (u, w) = (a.distance(b) / 2.0, a.distance(d) / 2.0);
        let o = (a.x + a.z) * 0.37 + a.y * 0.11;
        self.quad([a, b, c, d], [Vec2::new(o, 0.0), Vec2::new(o + u, 0.0), Vec2::new(o + u, -w), Vec2::new(o, -w)], col);
    }
    /// Box from centre, half-size and rotation.
    pub fn block(&mut self, c: Vec3, h: Vec3, r: Quat, col: Vec3) {
        self.blocks.push((c, h, r));
        let p = |x: f32, y: f32, z: f32| c + r * (h * Vec3::new(x, y, z));
        let (o, i) = (1.0, -1.0);
        self.face(p(i, i, o), p(o, i, o), p(o, o, o), p(i, o, o), col);
        self.face(p(o, i, i), p(i, i, i), p(i, o, i), p(o, o, i), col);
        self.face(p(o, i, o), p(o, i, i), p(o, o, i), p(o, o, o), col);
        self.face(p(i, i, i), p(i, i, o), p(i, o, o), p(i, o, i), col);
        self.face(p(i, o, o), p(o, o, o), p(o, o, i), p(i, o, i), col);
        self.face(p(i, i, i), p(o, i, i), p(o, i, o), p(i, i, o), col);
    }
    /// Square bar between two points.
    pub fn bar(&mut self, a: Vec3, b: Vec3, r: f32, col: Vec3) {
        let d = b - a;
        self.block((a + b) / 2.0, Vec3::new(r, r, d.length() / 2.0), Quat::from_rotation_arc(Vec3::Z, d.normalize_or(Vec3::Z)), col);
    }
    /// Round trunk or bough through points with a radius each. `from` is how far along the tree it starts, in metres:
    /// the foot of a trunk has rougher bark. The pattern needs the turn round it, and metres along.
    pub fn limb(&mut self, line: &[(Vec3, f32)], sides: u32, bark: Bark, from: f32, col: Vec3) {
        let first = self.v.len() as u32;
        let mut along = from;
        let mut side = (line[line.len() - 1].0 - line[0].0).any_orthogonal_vector().normalize_or(Vec3::X);
        for (i, (p, r)) in line.iter().enumerate() {
            let d = (line[(i + 1).min(line.len() - 1)].0 - line[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
            side = side.reject_from(d).normalize_or(d.any_orthonormal_vector());
            if i > 0 {
                let (a, w) = (line[i - 1].0, line[i - 1].1.max(*r));
                along += a.distance(*p);
                self.blocks.push(((a + *p) / 2.0, Vec3::new(w, w, a.distance(*p) / 2.0), Quat::from_rotation_arc(Vec3::Z, (*p - a).normalize_or(Vec3::Z))));
            }
            for k in 0..=sides {
                let t = k as f32 / sides as f32;
                let n = Quat::from_axis_angle(d, t * std::f32::consts::TAU) * side;
                self.vert(*p + n * *r, n, d.cross(n), Vec2::new(t, bark as u32 as f32 * 64.0 + along), col);
            }
        }
        for i in 0..line.len() as u32 - 1 {
            for k in 0..sides {
                let a = first + i * (sides + 1) + k;
                self.idx.extend([a, a + 1, a + sides + 2, a, a + sides + 2, a + sides + 1]);
            }
        }
    }
    /// Flat (or planar) polygon with a height function, facing up or down. Handles concave outlines.
    pub fn poly(&mut self, p: &[Vec2], y: impl Fn(Vec2) -> f32, up: bool, col: Vec3) {
        let flat: Vec<f32> = p.iter().flat_map(|v| [v.x, v.y]).collect();
        let Ok(tri) = earcutr::earcut(&flat, &[], 2) else { return };
        for t in tri.chunks_exact(3) {
            let mut q = [p[t[0]], p[t[1]], p[t[2]]];
            // Positive perp_dot in (x, z) is clockwise seen from above.
            if ((q[1] - q[0]).perp_dot(q[2] - q[0]) > 0.0) == up {
                q.swap(1, 2);
            }
            self.fan(&q.map(|v| Vec3::new(v.x, y(v), v.y)), &q.map(|v| v / 2.0), col);
        }
    }
    #[cfg(test)]
    pub fn triangles(&self) -> usize {
        self.idx.len() / 3
    }
    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }
}

/// Clip a (possibly concave) polygon to the convex region where every (normal, offset) has n.p <= o.
pub fn clip(poly: &[Vec2], planes: &[(Vec2, f32)]) -> Vec<Vec2> {
    let mut p = poly.to_vec();
    for &(n, o) in planes {
        let mut q = Vec::with_capacity(p.len() + 4);
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let (da, db) = (n.dot(a) - o, n.dot(b) - o);
            if da <= 0.0 {
                q.push(a);
            }
            if (da < 0.0) != (db < 0.0) && (da - db).abs() > 1e-6 {
                q.push(a + (b - a) * (da / (da - db)));
            }
        }
        p = q;
        if p.len() < 3 {
            return vec![];
        }
    }
    p.dedup_by(|a, b| a.distance_squared(*b) < 1e-5);
    if p.len() < 3 { vec![] } else { p }
}

// ------------------------------------------------------------------------------------ collision

#[derive(Clone)]
pub enum Shape {
    /// Upright wall from a to b.
    Wall { a: Vec2, b: Vec2, y0: f32, y1: f32 },
    /// Walkable polygon on the plane y = c + g.p (floors, stairs, roofs, rubble).
    Tile { p: Vec<Vec2>, c: f32, g: Vec2 },
    /// Upright box, rotated by `rot` (cos, sin).
    Box { at: Vec2, half: Vec2, rot: Vec2, y0: f32, y1: f32 },
    /// A door that isn't locked: it stops you and what is seen and shot, but creatures come through (see `doors`).
    Door { at: Vec2, half: Vec2, rot: Vec2, y0: f32, y1: f32 },
    /// The same, but only for bodies: too rough a fit to stop bullets and glances.
    Loose { at: Vec2, half: Vec2, rot: Vec2, y0: f32, y1: f32 },
}

const CELL: f32 = 4.0;
const WALL_R: f32 = 0.13;

#[derive(Default)]
pub struct Solids {
    grid: HashMap<IVec2, Vec<(u32, Shape)>>,
    chunks: HashMap<u32, Vec<IVec2>>,
}

/// How to get a circle out of a box, if it is in it.
fn out_of(p: Vec2, at: Vec2, half: Vec2, rot: Vec2, radius: f32) -> Option<Vec2> {
    let l = rot.conj_mul(p - at);
    let d = l - l.clamp(-half, half);
    let len = d.length();
    let out = if len > 1e-4 && len < radius {
        d / len * (radius - len)
    } else if len <= 1e-4 {
        let e = half - l.abs();
        if e.x < e.y { Vec2::new((e.x + radius) * l.x.signum(), 0.0) } else { Vec2::new(0.0, (e.y + radius) * l.y.signum()) }
    } else {
        return None;
    };
    Some(rot.rotate(out))
}
impl Solids {
    pub fn add(&mut self, chunk: u32, s: Shape) {
        let (lo, hi) = match &s {
            Shape::Wall { a, b, .. } => (a.min(*b), a.max(*b)),
            Shape::Tile { p, .. } => p.iter().fold((p[0], p[0]), |(l, h), v| (l.min(*v), h.max(*v))),
            Shape::Box { at, half, .. } | Shape::Loose { at, half, .. } | Shape::Door { at, half, .. } => (*at - half.length(), *at + half.length()),
        };
        let (lo, hi) = (((lo - 0.2) / CELL).floor().as_ivec2(), ((hi + 0.2) / CELL).floor().as_ivec2());
        for x in lo.x..=hi.x {
            for y in lo.y..=hi.y {
                let c = IVec2::new(x, y);
                self.grid.entry(c).or_default().push((chunk, s.clone()));
                self.chunks.entry(chunk).or_default().push(c);
            }
        }
    }
    /// Collision for loose blocks and beams that stand in the way between knee and head. Tilted ones are cut into
    /// short upright boxes. Call this once the chunk's floors are in.
    pub fn harden<'a>(&mut self, city: &City, chunk: u32, geo: impl Iterator<Item = &'a Geo>) {
        let mut new = vec![];
        for (c, h, r) in geo.flat_map(|g| &g.blocks) {
            // Nails, wires and paper don't stop anyone.
            if h.max_element() < 0.3 || h.element_sum() - h.max_element() - h.min_element() < 0.02 {
                continue;
            }
            let n = if (*r * Vec3::Y).y.abs() > 0.999 { glam::IVec3::ONE } else { (*h * 2.0 / 0.5).ceil().as_ivec3().max(glam::IVec3::ONE) };
            let axes = [*r * Vec3::X, *r * Vec3::Y, *r * Vec3::Z];
            let part = *h / n.as_vec3();
            let long = (0..3).max_by(|a, b| (axes[*a].xz().length() * h[*a]).total_cmp(&(axes[*b].xz().length() * h[*b]))).unwrap();
            let u = axes[long].xz().normalize_or(Vec2::X);
            let size = |d: Vec3| (0..3).map(|k| axes[k].dot(d).abs() * part[k]).sum::<f32>();
            let half = Vec2::new(size(Vec3::new(u.x, 0.0, u.y)), size(Vec3::new(-u.y, 0.0, u.x)));
            let tall = size(Vec3::Y);
            for i in 0..n.x * n.y * n.z {
                let k = glam::IVec3::new(i % n.x, i / n.x % n.y, i / n.x / n.y);
                let p = *c + *r * (part * (k * 2 + 1 - n).as_vec3());
                let floor = self.floor(city, p.xz(), p.y + tall + 0.1);
                if p.y + tall - floor > 0.5 && p.y - tall - floor < 1.8 {
                    new.push(Shape::Loose { at: p.xz(), half, rot: u, y0: p.y - tall, y1: p.y + tall });
                }
            }
        }
        new.into_iter().for_each(|s| self.add(chunk, s));
    }
    pub fn remove_chunk(&mut self, chunk: u32) {
        for c in self.chunks.remove(&chunk).unwrap_or_default() {
            if let Some(v) = self.grid.get_mut(&c) {
                v.retain(|(k, _)| *k != chunk);
                if v.is_empty() {
                    self.grid.remove(&c);
                }
            }
        }
    }
    fn at(&self, c: IVec2) -> impl Iterator<Item = &Shape> {
        self.grid.get(&c).into_iter().flatten().map(|(_, s)| s)
    }
    /// Highest walkable surface at p that is not above `top`.
    pub fn floor(&self, city: &City, p: Vec2, top: f32) -> f32 {
        let mut y = city.ground(p);
        for s in self.at((p / CELL).floor().as_ivec2()) {
            let h = match s {
                Shape::Tile { p: poly, c, g } if inside(poly, p) => c + g.dot(p),
                Shape::Box { at, half, rot, y1, .. } | Shape::Loose { at, half, rot, y1, .. } => {
                    let l = rot.conj_mul(p - *at);
                    if l.x.abs() < half.x && l.y.abs() < half.y { *y1 } else { continue }
                }
                // Walls have a top too.
                Shape::Wall { a, b, y1, .. } if *y1 <= top && *y1 > y => {
                    let t = ((p - *a).dot(*b - *a) / a.distance_squared(*b).max(1e-6)).clamp(0.0, 1.0);
                    if p.distance(a.lerp(*b, t)) < WALL_R { *y1 } else { continue }
                }
                _ => continue,
            };
            if h <= top && h > y {
                y = h;
            }
        }
        y
    }
    /// A floor, stair or ramp somewhere between `y0` and `y1` at p.
    pub fn slab(&self, p: Vec2, y0: f32, y1: f32) -> bool {
        self.at((p / CELL).floor().as_ivec2()).any(|s| matches!(s, Shape::Tile { p: poly, c, g } if (y0..y1 + 0.2).contains(&(c + g.dot(p))) && inside(poly, p)))
    }
    /// Lowest ceiling above `y` at p.
    pub fn ceiling(&self, p: Vec2, y: f32) -> f32 {
        let mut r = f32::MAX;
        for s in self.at((p / CELL).floor().as_ivec2()) {
            if let Shape::Tile { p: poly, c, g } = s {
                let h = c + g.dot(p) - 0.2;
                if h > y && h < r && inside(poly, p) {
                    r = h;
                }
            }
        }
        r
    }
    /// Push a standing cylinder out of doors that are shut.
    pub fn stop(&self, mut p: Vec2, feet: f32, height: f32, radius: f32) -> Vec2 {
        let (lo, hi) = (((p - radius) / CELL).floor().as_ivec2(), ((p + radius) / CELL).floor().as_ivec2());
        for c in (lo.x..=hi.x).flat_map(|x| (lo.y..=hi.y).map(move |y| IVec2::new(x, y))) {
            for s in self.at(c) {
                if let Shape::Door { at, half, rot, y0, y1 } = s && *y0 < feet + height && *y1 > feet {
                    p += out_of(p, *at, *half, *rot, radius).unwrap_or_default();
                }
            }
        }
        p
    }
    /// Push a standing cylinder out of walls and boxes. Things lower than `feet + step` are stepped over.
    pub fn push_out(&self, mut p: Vec2, feet: f32, height: f32, radius: f32, step: f32) -> Vec2 {
        for _ in 0..3 {
            let mut moved = false;
            let (lo, hi) = (((p - radius) / CELL).floor().as_ivec2(), ((p + radius) / CELL).floor().as_ivec2());
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for s in self.at(IVec2::new(x, y)) {
                        match s {
                            Shape::Wall { a, b, y0, y1 } if *y0 < feet + height && *y1 > feet + step => {
                                let ab = *b - *a;
                                let t = ((p - *a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                                let d = p - (*a + ab * t);
                                let (l, r) = (d.length(), radius + WALL_R);
                                if l < r {
                                    p += if l > 1e-4 { d / l } else { ab.perp().normalize_or_zero() } * (r - l);
                                    moved = true;
                                }
                            }
                            Shape::Box { at, half, rot, y0, y1 } | Shape::Loose { at, half, rot, y0, y1 } if *y0 < feet + height && *y1 > feet + step => {
                                let Some(out) = out_of(p, *at, *half, *rot, radius) else { continue };
                                p += out;
                                moved = true;
                            }
                            _ => {}
                        }
                    }
                }
            }
            if !moved {
                break;
            }
        }
        p
    }
    /// Distance to the first solid thing along a ray.
    pub fn ray(&self, city: &City, o: Vec3, d: Vec3, max: f32) -> Option<f32> {
        let mut best = max;
        let (o2, d2) = (o.xz(), d.xz());
        let test = |s: &Shape, best: &mut f32| match s {
            Shape::Wall { a, b, y0, y1 } => {
                let ab = *b - *a;
                let den = d2.perp_dot(ab);
                if den.abs() < 1e-6 {
                    return;
                }
                let t = (*a - o2).perp_dot(ab) / den;
                let u = (*a - o2).perp_dot(d2) / den;
                let y = o.y + d.y * t;
                if t > 0.0 && t < *best && (0.0..=1.0).contains(&u) && y > *y0 && y < *y1 {
                    // The shape is the middle of the wall; stop at its face.
                    *best = (t - WALL_R * ab.length() / den.abs()).max(t * 0.5);
                }
            }
            Shape::Tile { p, c, g } => {
                let den = d.y - g.dot(d2);
                if den.abs() < 1e-6 {
                    return;
                }
                let t = (c + g.dot(o2) - o.y) / den;
                if t > 0.0 && t < *best && inside(p, o2 + d2 * t) {
                    *best = t;
                }
            }
            Shape::Loose { .. } => {}
            Shape::Box { at, half, rot, y0, y1 } | Shape::Door { at, half, rot, y0, y1 } => {
                let (lo, ld) = (rot.conj_mul(o2 - *at), rot.conj_mul(d2));
                let (ro, rd) = (Vec3::new(lo.x, o.y - (y0 + y1) / 2.0, lo.y), Vec3::new(ld.x, d.y, ld.y));
                let h = Vec3::new(half.x, (y1 - y0) / 2.0, half.y);
                let (a, b) = ((-h - ro) / rd, (h - ro) / rd);
                let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
                if near > 0.0 && near < far && near < *best {
                    *best = near;
                }
            }
        };
        // Walk the grid cells the ray passes through.
        let mut c = (o2 / CELL).floor().as_ivec2();
        let step = IVec2::new(if d2.x < 0.0 { -1 } else { 1 }, if d2.y < 0.0 { -1 } else { 1 });
        let next = |c: i32, s: i32, o: f32, d: f32| if d.abs() < 1e-6 { f32::MAX } else { ((c + (s > 0) as i32) as f32 * CELL - o) / d };
        let mut t = Vec2::new(next(c.x, step.x, o2.x, d2.x), next(c.y, step.y, o2.y, d2.y));
        let dt = Vec2::new(CELL / d2.x.abs().max(1e-6), CELL / d2.y.abs().max(1e-6));
        loop {
            for s in self.at(c) {
                test(s, &mut best);
            }
            let m = t.min_element();
            if m > best {
                break;
            }
            if t.x < t.y {
                c.x += step.x;
                t.x += dt.x;
            } else {
                c.y += step.y;
                t.y += dt.y;
            }
        }
        let under = |t: f32| (o + d * t).y < city.ground((o + d * t).xz());
        let mut t = 0.0;
        while t < best {
            let (mut a, mut b) = (t, (t + 0.75).min(best));
            t += 0.75;
            if under(b) {
                for _ in 0..7 {
                    let m = (a + b) / 2.0;
                    if under(m) { b = m } else { a = m }
                }
                best = a;
                break;
            }
        }
        (best < max).then_some(best)
    }
    /// Which way the surface faces that a ray hits at distance t. None at an edge.
    pub fn normal(&self, city: &City, o: Vec3, d: Vec3, t: f32) -> Option<Vec3> {
        let (u, v) = d.any_orthonormal_pair();
        let hit = |e: Vec3| self.ray(city, o + e * 0.03, d, t + 0.4).filter(|s| (s - t).abs() < 0.3).map(|s| o + e * 0.03 + d * s);
        let (a, b, c) = (o + d * t, hit(u)?, hit(v)?);
        let n = (b - a).cross(c - a).normalize_or_zero();
        (n != Vec3::ZERO).then_some(if n.dot(d) > 0.0 { -n } else { n })
    }
    /// Is there a clear line between two points?
    pub fn sees(&self, city: &City, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        let l = d.length();
        l < 0.1 || self.ray(city, a, d / l, l - 0.3).is_none()
    }
}

trait ConjMul {
    fn conj_mul(self, v: Vec2) -> Vec2;
}
impl ConjMul for Vec2 {
    /// Rotate v by the inverse of this rotation.
    fn conj_mul(self, v: Vec2) -> Vec2 {
        Vec2::new(self.x * v.x + self.y * v.y, self.x * v.y - self.y * v.x)
    }
}
