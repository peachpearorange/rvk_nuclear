//! Modelling with clay: capsules, balls and boxes that melt into each other, turned into a smooth mesh.
use crate::geo::*;
use crate::gfx::Rigged;
use crate::prelude::*;

#[derive(Clone)]
pub struct Blob {
    a: Vec3,
    b: Vec3,
    ra: f32,
    rb: f32,
    /// Stretch along the axes.
    s: Vec3,
    /// Half size and rotation, for boxes; `ra` is then the rounding.
    slab: Option<(Vec3, Quat)>,
    /// How far it melts into its neighbours.
    pub k: f32,
    pub cut: bool,
    pub bone: u8,
    pub col: Vec3,
}
impl Blob {
    fn dist(&self, p: Vec3) -> f32 {
        if let Some((h, q)) = self.slab {
            let d = (q.inverse() * (p - self.a)).abs() - h + self.ra;
            return d.max(Vec3::ZERO).length() + d.max_element().min(0.0) - self.ra;
        }
        let (p, a, b) = (p / self.s, self.a / self.s, self.b / self.s);
        let ab = b - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let v = p - a - ab * t;
        let l = v.length().max(1e-6);
        // Divide by the slope, so stretched shapes still measure true distance near their surface.
        (l - self.ra - (self.rb - self.ra) * t) / (v / l / self.s).length()
    }
    pub fn scale(&mut self, f: f32, to: Vec3) {
        // Stretched shapes are measured from the origin, so moving them only shifts a and b.
        (self.a, self.b) = (self.a * f + to, self.b * f + to);
        self.k *= f;
        if let Some((h, _)) = &mut self.slab {
            *h *= f;
            self.ra *= f;
        } else if self.ra == 1.0 && self.rb == 1.0 {
            self.s *= f;
        } else {
            (self.ra, self.rb) = (self.ra * f, self.rb * f);
        }
    }
    pub fn k(&mut self, k: f32) -> &mut Blob {
        self.k = k;
        self
    }
    pub fn col(&mut self, c: Vec3) -> &mut Blob {
        self.col = c;
        self
    }
    /// Flatten a limb to this share of its height, to make a roll of it.
    pub fn slim(&mut self, k: f32) {
        (self.s.y, self.a.y, self.b.y) = (self.s.y * k, self.a.y, self.b.y);
    }
    pub fn on(&mut self, bone: u8) -> &mut Blob {
        self.bone = bone;
        self
    }
    /// Take material away instead of adding it.
    pub fn cut(&mut self) -> &mut Blob {
        self.cut = true;
        self
    }
    pub fn s(&mut self, x: f32, y: f32, z: f32) -> &mut Blob {
        self.s = Vec3::new(x, y, z);
        self
    }
}

#[derive(Clone)]
pub struct Clay {
    pub blobs: Vec<Blob>,
    /// Applied to whatever is added next.
    pub bone: u8,
    pub col: Vec3,
    pub k: f32,
    /// Bumps: height, and how many per metre along each axis.
    pub rough: (f32, Vec3),
    /// Width over which vertices are shared between bones.
    pub bend: f32,
}
impl Clay {
    pub fn new(col: Vec3) -> Clay {
        Clay { blobs: vec![], bone: 0, col, k: 0.03, rough: (0.0, Vec3::ONE), bend: 0.07 }
    }
    fn add(&mut self, b: Blob) -> &mut Blob {
        self.blobs.push(b);
        self.blobs.last_mut().unwrap()
    }
    /// Tapered limb from a to b.
    pub fn cap(&mut self, a: [f32; 3], b: [f32; 3], ra: f32, rb: f32) -> &mut Blob {
        self.add(Blob { a: a.into(), b: b.into(), ra, rb, s: Vec3::ONE, slab: None, k: self.k, cut: false, bone: self.bone, col: self.col })
    }
    pub fn ball(&mut self, c: [f32; 3], r: [f32; 3]) -> &mut Blob {
        self.cap(c, c, 1.0, 1.0).s(r[0], r[1], r[2])
    }
    pub fn slab(&mut self, c: [f32; 3], h: [f32; 3], round: f32, q: Quat) -> &mut Blob {
        let b = self.cap(c, c, round, round);
        b.slab = Some((h.into(), q));
        b
    }
    /// Where something thrown from p along d comes to rest on it.
    pub fn drop(&self, mut p: Vec3, d: Vec3) -> Vec3 {
        for _ in 0..40 {
            let s = self.dist(p);
            if s < 1e-4 {
                break;
            }
            p += d * s * 0.9;
        }
        p
    }
    /// Straight out from the surface.
    pub fn slope(&self, p: Vec3) -> Vec3 {
        let g = |a: Vec3| self.dist(p + a * 0.002) - self.dist(p - a * 0.002);
        Vec3::new(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Y)
    }
    /// Grow by f about the origin and move there.
    pub fn placed(mut self, f: f32, to: Vec3, bone: u8) -> Clay {
        for b in &mut self.blobs {
            b.scale(f, to);
            b.bone = bone;
        }
        self.rough.0 *= f;
        self.rough.1 /= f;
        self
    }
    pub fn dist(&self, p: Vec3) -> f32 {
        let mut d = f32::MAX;
        for b in &self.blobs {
            let e = b.dist(p);
            if b.cut {
                let h = (0.5 - 0.5 * (d + e) / b.k).clamp(0.0, 1.0);
                d = d + (-e - d) * h + b.k * h * (1.0 - h);
            } else if d == f32::MAX {
                d = e;
            } else {
                let h = (0.5 + 0.5 * (d - e) / b.k).clamp(0.0, 1.0);
                d = d + (e - d) * h - b.k * h * (1.0 - h);
            }
        }
        if self.rough.0 > 0.0 && d < 0.1 {
            d += (noise3(p * self.rough.1) - 0.5) * 2.0 * self.rough.0;
        }
        d
    }
    /// Only what makes a difference within r of p.
    fn within(&self, p: Vec3, r: f32) -> Clay {
        let ds: Vec<f32> = self.blobs.iter().map(|b| b.dist(p)).collect();
        let min = self.blobs.iter().zip(&ds).filter(|b| !b.0.cut).map(|b| *b.1).fold(f32::MAX, f32::min);
        // Stretched shapes measure up to a third too far.
        let blobs = self.blobs.iter().zip(&ds).filter(|(b, d)| **d < 1.35 * if b.cut { b.k - min + 2.0 * r + self.rough.0 } else { min.max(0.0) + 2.0 * r + b.k.max(self.bend) * 1.5 } + 0.01).map(|(b, _)| b.clone()).collect();
        Clay { blobs, ..*self }
    }
    /// Turn it into triangles about `step` across. `paint` gets each point and its clay colour.
    pub fn mesh(&self, out: &mut Rigged, step: f32, mat: Mat, paint: &dyn Fn(Vec3, Vec3) -> Vec3) {
        let step = step * out.detail.max(1.0);
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for b in self.blobs.iter().filter(|b| !b.cut) {
            let r = b.slab.map_or(b.s * b.ra.max(b.rb), |(h, _)| Vec3::splat(h.length()));
            lo = lo.min(b.a.min(b.b) - r);
            hi = hi.max(b.a.max(b.b) + r);
        }
        let pad = step * 2.0 + self.rough.0;
        lo -= pad;
        const B: usize = 4;
        let n = ((hi + pad - lo) / step / B as f32).ceil().as_uvec3().to_array().map(|v| v as usize * B + 1);
        let id = |x: usize, y: usize, z: usize| (z * n[1] + y) * n[0] + x;
        let at = |x: usize, y: usize, z: usize| lo + Vec3::new(x as f32, y as f32, z as f32) * step;
        // Whole blocks far from the surface are only marked in or out. The others keep just the clay that reaches them.
        let mut f = vec![f32::NAN; n[0] * n[1] * n[2]];
        let blocks = n.map(|n| (n - 1) / B);
        let mut near: Vec<Option<Clay>> = vec![None; blocks[0] * blocks[1] * blocks[2]];
        for z in (0..n[2] - 1).step_by(B) {
            for y in (0..n[1] - 1).step_by(B) {
                for x in (0..n[0] - 1).step_by(B) {
                    let half = B as f32 / 2.0 * step;
                    let c = self.dist(at(x, y, z) + half);
                    let far = c.abs() > half * 2.4 + self.rough.0;
                    let part = (!far).then(|| self.within(at(x, y, z) + half, half * 2.2));
                    for k in z..=z + B {
                        for j in y..=y + B {
                            for i in x..=x + B {
                                let v = &mut f[id(i, j, k)];
                                if far {
                                    if v.is_nan() {
                                        *v = c;
                                    }
                                } else if v.is_nan() || v.abs() > half * 2.4 {
                                    *v = part.as_ref().unwrap().dist(at(i, j, k));
                                }
                            }
                        }
                    }
                    near[(z / B * blocks[1] + y / B) * blocks[0] + x / B] = part;
                }
            }
        }
        // One vertex in every cell the surface passes through.
        let mut vert = vec![u32::MAX; f.len()];
        for z in 0..n[2] - 1 {
            for y in 0..n[1] - 1 {
                for x in 0..n[0] - 1 {
                    let c: [f32; 8] = std::array::from_fn(|i| f[id(x + (i & 1), y + (i >> 1 & 1), z + (i >> 2))]);
                    let inside = c.iter().filter(|v| **v < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut m) = (Vec3::ZERO, 0.0);
                    for i in 0..8usize {
                        for a in [1usize, 2, 4] {
                            let j = i | a;
                            if i & a == 0 && (c[i] < 0.0) != (c[j] < 0.0) {
                                let o = |i: usize| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32);
                                sum += o(i).lerp(o(j), c[i] / (c[i] - c[j]));
                                m += 1.0;
                            }
                        }
                    }
                    let p = at(x, y, z) + sum / m * step;
                    let part = near[(z / B * blocks[1] + y / B) * blocks[0] + x / B].as_ref().unwrap_or(self);
                    vert[id(x, y, z)] = part.vertex(out, p, step, mat, paint);
                }
            }
        }
        let idx = &mut out.geo.idx;
        for z in 1..n[2] - 1 {
            for y in 1..n[1] - 1 {
                for x in 1..n[0] - 1 {
                    let here = f[id(x, y, z)] < 0.0;
                    for (there, q) in [
                        (f[id(x + 1, y, z)], [id(x, y - 1, z - 1), id(x, y, z - 1), id(x, y, z), id(x, y - 1, z)]),
                        (f[id(x, y + 1, z)], [id(x - 1, y, z - 1), id(x - 1, y, z), id(x, y, z), id(x, y, z - 1)]),
                        (f[id(x, y, z + 1)], [id(x - 1, y - 1, z), id(x, y - 1, z), id(x, y, z), id(x - 1, y, z)]),
                    ] {
                        if here == (there < 0.0) {
                            continue;
                        }
                        let [a, b, c, d] = q.map(|i| vert[i]);
                        if here { idx.extend([a, b, c, a, c, d]) } else { idx.extend([a, c, b, a, d, c]) }
                    }
                }
            }
        }
    }
    fn vertex(&self, out: &mut Rigged, p: Vec3, step: f32, mat: Mat, paint: &dyn Fn(Vec3, Vec3) -> Vec3) -> u32 {
        let e = step * 0.6;
        let g = |a: Vec3| self.dist(p + a * e) - self.dist(p - a * e);
        let n = Vec3::new(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Y);
        // Creases see less sky.
        let open = (self.dist(p + n * step * 3.0) / (step * 3.0)).clamp(0.0, 1.0);
        // Colour and bones come from whatever is closest.
        let ds: Vec<f32> = self.blobs.iter().map(|b| if b.cut { f32::MAX } else { b.dist(p) }).collect();
        let min = ds.iter().copied().fold(f32::MAX, f32::min);
        let (mut col, mut sum) = (Vec3::ZERO, 0.0);
        for (b, d) in self.blobs.iter().zip(&ds) {
            let c = (-(d - min) / (b.k * 0.35).max(0.002)).exp();
            col += b.col * c;
            sum += c;
        }
        out.bone.push(self.grip(&ds, min));
        out.geo.mat = mat;
        out.geo.vert(p, n, Vec3::X, Vec2::new(p.x + p.z, p.y) / 2.0, paint(p, col / sum) * (0.45 + 0.55 * open))
    }
    /// The two bones that move a point, given how far it is from each piece.
    fn grip(&self, ds: &[f32], min: f32) -> [u8; 4] {
        let mut bones = [0.0f32; 32];
        for (b, d) in self.blobs.iter().zip(ds) {
            let w = (1.0 - (d - min) / self.bend).max(0.0);
            bones[b.bone as usize] = bones[b.bone as usize].max(w * w);
        }
        let mut order: Vec<u8> = (0..32).collect();
        order.sort_by(|a, b| bones[*b as usize].total_cmp(&bones[*a as usize]));
        let (a, b) = (order[0], order[1]);
        let share = bones[b as usize] / (bones[a as usize] + bones[b as usize]);
        [a, b, (share * 255.0) as u8, 0]
    }
    /// Sew a band onto the surface along a path outside it, moving as the surface does.
    pub fn lay(&self, out: &mut Rigged, path: &[Vec3], wide: f32, thick: f32, mat: Mat, col: Vec3) {
        // Seams are lost at a distance.
        if out.detail > 1.5 && wide < 0.012 {
            return;
        }
        // Points well away are in front of, behind or beside the body and go straight in, past the arms. Others go to what is nearest.
        let mut trunk = self.clone();
        trunk.blobs.retain(|b| !(3..=8).contains(&b.bone));
        let on: Vec<(Vec3, Vec3)> = path.iter().map(|p| {
            let flat = p.with_y(0.0);
            let dir = if (flat.length() - 0.4).abs() < 0.0015 { -flat.normalize() } else if p.z.abs() > 0.25 { -Vec3::Z * p.z.signum() } else if p.x.abs() > 0.399 { -Vec3::X * p.x.signum() } else { Vec3::ZERO };
            if dir != Vec3::ZERO {
                let q = trunk.drop(*p, dir);
                return (q, trunk.slope(q));
            }
            let mut p = *p;
            for _ in 0..12 {
                p -= self.slope(p) * self.dist(p) * 0.9;
            }
            (p, self.slope(p))
        }).collect();
        let k = out.geo.v.len() as u32;
        out.geo.mat = mat;
        for (i, (p, n)) in on.iter().enumerate() {
            let d = (on[(i + 1).min(on.len() - 1)].0 - on[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
            let s = d.cross(*n).normalize_or(Vec3::X);
            let ds: Vec<f32> = self.blobs.iter().map(|b| if b.cut { f32::MAX } else { b.dist(*p) }).collect();
            let grip = self.grip(&ds, ds.iter().copied().fold(f32::MAX, f32::min));
            let (w, e) = (wide / 2.0, (wide * 0.12).min(0.0015));
            for (x, y, m) in [(-w, -0.004, -s), (-w, thick - e, (*n - s).normalize()), (-w + e, thick, *n), (w - e, thick, *n), (w, thick - e, (*n + s).normalize()), (w, -0.004, s)] {
                let q = *p + s * x + *n * y;
                out.geo.vert(q, m, s, Vec2::new(q.x + q.z, q.y) / 2.0, col);
                out.bone.push(grip);
            }
        }
        for i in 0..on.len() as u32 - 1 {
            for j in 0..5 {
                let a = k + i * 6 + j;
                out.geo.idx.extend([a, a + 1, a + 6, a + 1, a + 7, a + 6]);
            }
        }
        // Ends, with faces of their own.
        for (a, flip) in [(k as usize, true), (k as usize + (on.len() - 1) * 6, false)] {
            let e = out.geo.v.len() as u32;
            let d = (on[1].0 - on[0].0, on[on.len() - 1].0 - on[on.len() - 2].0);
            let n = snorm(if flip { -d.0 } else { d.1 }.normalize_or(Vec3::Y));
            out.geo.v.extend_from_within(a..a + 6);
            out.geo.v[e as usize..].iter_mut().for_each(|v| v.nor = n);
            out.bone.extend_from_within(a..a + 6);
            for j in 1..5 {
                out.geo.idx.extend(if flip { [e, e + j + 1, e + j] } else { [e, e + j, e + j + 1] });
            }
        }
    }
}

pub fn noise3(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let i = i.as_ivec3();
    let h = |x: i32, y: i32, z: i32| {
        let mut h = (i.x + x).wrapping_mul(374761393) ^ (i.y + y).wrapping_mul(668265263) ^ (i.z + z).wrapping_mul(1274126177);
        h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1103515245);
        ((h ^ ((h as u32) >> 16) as i32) & 0xffff) as f32 / 65535.0
    };
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let s = |z: i32| l(l(h(0, 0, z), h(1, 0, z), u.x), l(h(0, 1, z), h(1, 1, z), u.x), u.y);
    l(s(0), s(1), u.z)
}

/// Hard-surface parts, added to one bone of a model.
impl Rigged {
    /// Mark everything added since as belonging to `bone`.
    pub fn bind(&mut self, bone: u8) {
        self.bone.resize(self.geo.v.len(), [bone, 0, 0, 0]);
    }
    fn sides(&self, n: usize) -> usize {
        ((n as f32 / self.detail.max(1.0)) as usize).max(n.min(4))
    }
    /// Turned on a lathe: (radius, distance along the axis from `o`). Smooth unless two points share a place.
    pub fn lathe(&mut self, mat: Mat, o: Vec3, axis: Vec3, prof: &[[f32; 2]], n: usize, col: Vec3) {
        let q = Quat::from_rotation_arc(Vec3::Y, axis.normalize());
        let n = self.sides(n);
        self.geo.mat = mat;
        let seg = |i: usize| (Vec2::from(prof[i + 1]) - Vec2::from(prof[i])).normalize_or_zero();
        let out = |t: Vec2| Vec2::new(t.y, -t.x);
        for i in 0..prof.len() - 1 {
            let (a, b) = (Vec2::from(prof[i]), Vec2::from(prof[i + 1]));
            if a.distance_squared(b) < 1e-10 {
                continue;
            }
            // Edges sharper than about 40 degrees stay sharp.
            let me = seg(i);
            let mix = |o: Option<Vec2>| out(o.filter(|o| o.dot(me) > 0.75).map_or(me, |o| (o + me).normalize()));
            let (na, nb) = (mix((i > 0).then(|| seg(i - 1))), mix((i + 2 < prof.len()).then(|| seg(i + 1))));
            let k = self.geo.v.len() as u32;
            for j in 0..=n {
                let t = j as f32 / n as f32;
                let (s, c) = (t * std::f32::consts::TAU).sin_cos();
                for (p, m) in [(a, na), (b, nb)] {
                    let v = |r: f32, y: f32| q * Vec3::new(c * r, y, s * r);
                    self.geo.vert(o + v(p.x, p.y), v(m.x, m.y), q * Vec3::new(-s, 0.0, c), Vec2::new(t * p.x.max(0.05) * 3.0, p.y / 2.0), col);
                }
            }
            for j in 0..n as u32 {
                let k = k + j * 2;
                self.geo.idx.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3]);
            }
        }
    }
    /// Round pipe through points.
    pub fn pipe(&mut self, mat: Mat, path: &[Vec3], r: f32, n: usize, col: Vec3) {
        self.geo.mat = mat;
        let n = self.sides(n);
        let k0 = self.geo.v.len() as u32;
        let mut side = Vec3::ZERO;
        for (i, p) in path.iter().enumerate() {
            let t = (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
            side = if i == 0 { t.any_orthonormal_vector() } else { (side - t * side.dot(t)).normalize_or(t.any_orthonormal_vector()) };
            let up = t.cross(side);
            for j in 0..=n {
                let (s, c) = (j as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
                let d = side * c + up * s;
                self.geo.vert(*p + d * r, d, t, Vec2::new(j as f32 / n as f32 * r * 3.0, i as f32 * 0.1), col);
            }
        }
        let w = n as u32 + 1;
        for i in 0..path.len() as u32 - 1 {
            for j in 0..n as u32 {
                let k = k0 + i * w + j;
                self.geo.idx.extend([k, k + 1, k + w, k + 1, k + w + 1, k + w]);
            }
        }
        for (p, d) in [(0, -1.0f32), (path.len() - 1, 1.0)] {
            let base = p as u32 * w + k0;
            let t = (path[path.len() - 1] - path[path.len() - 2]) * d.max(0.0) + (path[0] - path[1]) * (-d).max(0.0);
            let c = self.geo.vert(path[p], t.normalize_or(Vec3::Y), Vec3::X, Vec2::ZERO, col);
            for j in 0..n as u32 {
                let (a, b) = (base + j, base + j + 1);
                // The rim is shared with the side, which rounds the end a little.
                self.geo.idx.extend(if d > 0.0 { [c, a, b] } else { [c, b, a] });
            }
        }
    }
    /// Box with bevelled edges.
    pub fn slab(&mut self, mat: Mat, c: Vec3, h: Vec3, bevel: f32, q: Quat, col: Vec3) {
        self.geo.mat = mat;
        let far = self.detail > 1.5;
        let b = if far { 0.0 } else { bevel.min(h.min_element() * 0.99) };
        let i = h - b;
        // Point near corner `s`, pushed out to the face along axis `a`.
        let p = |s: Vec3, a: usize| {
            let mut v = i * s;
            v[a] = h[a] * s[a];
            c + q * v
        };
        let mut face = |pts: &[Vec3], n: Vec3, col: Vec3| {
            let m = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            let mut pts = pts.to_vec();
            if m.dot(q * n) < 0.0 {
                pts.reverse();
            }
            let (u, v) = (n.any_orthonormal_vector(), n.cross(n.any_orthonormal_vector()));
            let uv: Vec<Vec2> = pts.iter().map(|p| Vec2::new((q.inverse() * (*p - c)).dot(u), (q.inverse() * (*p - c)).dot(v)) / 2.0).collect();
            self.geo.fan(&pts, &uv, col);
        };
        for a in 0..3 {
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            for s in [-1.0f32, 1.0] {
                let k = |x: f32, y: f32| {
                    let mut t = Vec3::ZERO;
                    (t[a], t[u], t[v]) = (s, x, y);
                    t
                };
                let mut n = Vec3::ZERO;
                n[a] = s;
                face(&[p(k(-1.0, -1.0), a), p(k(1.0, -1.0), a), p(k(1.0, 1.0), a), p(k(-1.0, 1.0), a)], n, col);
                // Bevels, shared with the next axis. Worn lighter.
                for t in [-1.0f32, 1.0].into_iter().filter(|_| !far) {
                    let e = |w: f32| k(t, w);
                    let mut n = Vec3::ZERO;
                    (n[a], n[u]) = (s, t);
                    face(&[p(e(-1.0), a), p(e(1.0), a), p(e(1.0), u), p(e(-1.0), u)], n, col * 1.15);
                }
            }
        }
        for s in 0..if far { 0 } else { 8 } {
            let s = Vec3::new((s & 1) as f32, (s >> 1 & 1) as f32, (s >> 2) as f32) * 2.0 - 1.0;
            face(&[p(s, 0), p(s, 1), p(s, 2)], s, col * 1.15);
        }
    }
}
