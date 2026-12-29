//! Portraits. The living have a lofted skull with feature-aligned rows.
//! Dimensions inside the portrait modeller are millimetres. The origin is
//! between the eyes; d increases down the face. The rest of the game uses metres.
use crate::city::Rng;
use crate::geo::*;
use crate::gfx::Rigged;
use crate::prelude::*;
use crate::sculpt::*;

const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
pub const EYES: Vec3 = v3(0.0, 1.652, 0.008);
pub const PALE: Vec3 = v3(0.52, 0.34, 0.25);
const HEAD: u8 = 2;
const CHEST: u8 = 1;
const PI: f32 = std::f32::consts::PI;
const TAU: f32 = std::f32::consts::TAU;

fn sat(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
fn sm(a: f32, b: f32, x: f32) -> f32 {
    let t = sat((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn bell(x: f32, width: f32) -> f32 {
    let t = x / width;
    (-t * t).exp()
}
fn oval(x: f32, y: f32, w: f32, h: f32) -> f32 {
    let a = x / w;
    let b = y / h;
    (-a * a - b * b).exp()
}
fn unit(x: Vec3, fallback: Vec3) -> Vec3 {
    x.normalize_or(fallback)
}

#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub skin: Vec3,
    pub eye: Vec3,
    pub wide: f32,
    pub long: f32,
    pub jaw: f32,
    pub chin: f32,
    pub cheek: f32,
    pub full: f32,
    pub brow: f32,
    pub nose: f32,
    pub nostril: f32,
    pub hump: f32,
    pub lips: f32,
    pub mouth: f32,
    pub apart: f32,
    pub big: f32,
    pub slant: f32,
    pub ears: f32,
    pub old: f32,
    pub stubble: f32,
    /// Resting attitude of the corners of the mouth, and their asymmetry.
    pub set: f32,
    pub quirk: f32,
    /// Extra distance under the nose in mm, and separation of relaxed lips.
    pub philtrum: f32,
    pub parted: f32,
    /// Shape of the brow, independently of the weight of the brow bone.
    pub arch: f32,
    /// Tendency to freckle.
    pub freckles: f32,
}
impl Face {
    pub const fn new(skin: Vec3, eye: Vec3) -> Face {
        Face {
            skin, eye, wide: 0.0, long: 0.0, jaw: 0.0, chin: 0.0,
            cheek: 0.0, full: 0.0, brow: 0.0, nose: 0.0, nostril: 0.0,
            hump: 0.0, lips: 0.0, mouth: 0.0, apart: 0.0, big: 0.0,
            slant: 0.0, ears: 0.0, old: 0.0, stubble: 0.0, set: 0.0,
            quirk: 0.0, philtrum: 0.0, parted: 0.0, arch: 0.0, freckles: 0.2,
        }
    }
    fn ex(&self) -> f32 {
        31.1 + 1.65 * self.apart + 0.85 * self.jaw
    }
    fn ew(&self) -> f32 {
        14.05 + self.big * 0.73 - self.old
    }
    fn mw(&self) -> f32 {
        26.2 + self.mouth * 6.2 + self.wide * 1.15
    }
    fn depth(&self, d: f32) -> f32 {
        // Most of the difference in length is below the cheekbones.
        // Leave the eye line and the equipment reference untouched.
        d + (self.long * 0.102 - 0.046) * (d - 6.0).max(0.0)
            + self.philtrum * sm(36.0, 59.0, d) * (1.0 - sm(68.0, 109.0, d))
            + (self.chin * 1.9 - 0.8 * self.full) * sm(68.0, 108.0, d)
    }
    fn mouth_line(&self, x: f32) -> f32 {
        let f = self;
        let a = (x.abs() / f.mw()).min(1.35);
        let side = (x / f.mw()).clamp(-1.0, 1.0);
        let end = sm(0.16 - 0.2 * f.set, 1.1, a);
        let cupid = (0.45 + 0.24 * f.lips - 0.24 * f.old)
            * (bell(x, 4.7) - 0.68 * bell(x.abs() - 8.0, 5.6));
        let attitude = (-4.25 * f.set + 0.31 * f.old) * end
            + 2.38 * f.quirk * side * (0.72 + 0.28 * end);
        let turn = -0.86 * f.set * bell(a - 0.97, 0.14);
        62.0 + cupid + attitude.clamp(-7.5, 7.5) + turn
    }
    fn brow_line(&self, x: f32, s: f32) -> f32 {
        let t = sat((x - self.ex() + 19.0) / 40.0);
        let arch = (PI * t.powf(1.3 + 0.39 * self.arch)).sin();
        -12.7 - (3.65 + 2.7 * self.arch) * arch
            + self.brow * 2.1 + self.old * 1.3
            - (self.slant * 3.6 - 2.25 * self.brow) * t
            + 2.05 * self.quirk * s * (0.68 + 0.32 * arch)
            + 2.5 * sm(0.75, 1.0, t)
    }
    /// The clay version is still needed for Ember's ash and damaged skin.
    pub fn clay(&self) -> Clay {
        let mut c = Clay::new(self.skin);
        c.k = 0.026;
        let w = 1.0 + self.wide * 0.055;
        c.ball([0.0, 0.04, -0.012], [0.074 * w, 0.085, 0.094]);
        c.ball([0.0, 0.005, 0.025], [0.066 * w, 0.078, 0.058]);
        c.ball([0.0, -0.047, 0.021], [0.059 * w, 0.054, 0.059]);
        c.cap([0.0, -0.055, -0.014], [0.0, -0.2, -0.03], 0.051, 0.061);
        c.ball([0.0, -0.092, 0.058], [0.026, 0.018, 0.022]).k(0.018);
        c.ball([0.0, -0.061, 0.062], [0.032, 0.021, 0.026]).k(0.02);
        for s in [-1.0, 1.0] {
            c.cap([s * 0.059, -0.045, 0.002], [s * 0.02, -0.09, 0.055], 0.011, 0.016).k(0.026);
            c.ball([s * 0.043, -0.021, 0.047], [0.022, 0.017, 0.025]).k(0.021);
            if self.full < -0.2 {
                c.ball([s * 0.058, -0.048, 0.063], [0.013, 0.02, 0.018]).cut().k(0.022);
            }
            c.cap([s * 0.048, 0.015, 0.065], [s * 0.014, 0.016, 0.08], 0.009, 0.009).k(0.016);
            c.ball([s * 0.031, -0.001, 0.097], [0.017, 0.012, 0.02]).cut().k(0.007);
            c.ball([s * 0.071, -0.005, -0.01], [0.009, 0.03, 0.016]).k(0.01);
        }
        let z = 0.101 + self.nose * 0.006;
        c.cap([0.0, 0.009, 0.082], [0.0, -0.031, z], 0.006, 0.008).k(0.012);
        for s in [-1.0, 1.0] {
            c.ball([s * 0.01, -0.035, z - 0.008], [0.006, 0.006, 0.009]).k(0.005);
            c.ball([s * 0.007, -0.041, z - 0.002], [0.0035, 0.003, 0.005]).cut().k(0.003);
            c.cap([s * 0.025, -0.062, 0.08], [0.0, -0.059, 0.089], 0.001, 0.003).k(0.005).col(self.skin * v3(0.8, 0.55, 0.5));
            c.cap([s * 0.024, -0.064, 0.08], [0.0, -0.067, 0.088], 0.001, 0.0035).k(0.005).col(self.skin * v3(0.9, 0.65, 0.6));
        }
        c.cap([-0.023, -0.063, 0.085], [0.023, -0.063, 0.085], 0.001, 0.001).cut().k(0.003);
        c
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Bald,
    Short,
    Parted(f32),
    Back,
    Wild,
    Mohawk,
    Ring,
    Bun,
    Tail,
    Braid,
    Plaits,
}
#[derive(Clone, Copy, Debug)]
pub struct Hair {
    pub col: Vec3,
    pub style: Style,
    pub long: f32,
    pub lift: f32,
    pub curl: f32,
    pub mess: f32,
    pub thin: f32,
    pub beard: f32,
    pub lip: f32,
    pub hat: Option<f32>,
}
impl Hair {
    pub const fn new(col: Vec3, style: Style, long: f32) -> Hair {
        Hair {
            col, style, long, lift: 0.15, curl: 0.0, mess: 0.2,
            thin: 0.0, beard: 0.0, lip: 0.0, hat: None,
        }
    }
    /// Height of the hairline, including the cut around each ear.
    fn hairline(&self, angle: f32) -> f32 {
        let a = angle.abs();
        let controls: &[(f32, f32)] = &[
            (0.0, 65.0), (0.18, 67.5), (0.46, 67.0), (0.69, 59.0),
            (0.85, 47.0), (1.04, 32.0), (1.16, 14.0), (1.25, -5.0),
            (1.33, 3.0), (1.43, 20.0), (1.62, 24.0), (1.8, 19.0),
            (1.95, -12.0), (2.22, -39.0), (2.65, -51.0), (3.15, -55.0),
        ];
        let mut y = -55.0;
        for w in controls.windows(2) {
            if a <= w[1].0 {
                let t = (a - w[0].0) / (w[1].0 - w[0].0);
                y = mix(w[0].1, w[1].1, mix(t, sm(0.0, 1.0, t), 0.22));
                break;
            }
        }
        let mut line = y + self.thin * (10.0 * bell(a, 0.7)
            + 30.0 * bell(a - 0.62, 0.38));
        // A few centimetres of fringe are pressed down by the band of
        // a cap. This is also the pigment bed for the swept forelocks.
        if let (Some(hat), Style::Parted(part)) = (self.hat, self.style) {
            let part = part * 10.0;
            let pressed = hat * 1000.0 - 13.0
                - 8.0 * sm(0.15, 0.9, a)
                + 4.0 * bell(angle - part, 0.17);
            line = mix(line, line.min(pressed), 1.0 - sm(0.82, 1.21, a));
        }
        line + 1.15 * (angle * 13.0 + 0.7).sin()
            + 0.65 * (angle * 28.0).sin()
    }
    fn cover(&self, angle: f32, p: Vec3, living: bool) -> f32 {
        if self.style == Style::Bald {
            return 0.0;
        }
        let y = p.y;
        let (low, high) = if living { (-7.0, 6.0) } else { (-5.5, 6.5) };
        let mut k = sm(low, high, y - self.hairline(angle));
        match self.style {
            Style::Ring => {
                k *= 1.0 - sm(38.0, 48.0, y + 13.0 * angle.cos());
                k *= sm(0.85, 1.3, angle.abs());
            }
            Style::Mohawk => {
                k *= 1.0 - sm(15.0, 21.0, p.x.abs());
                k *= sm(-42.0, -30.0, y);
            }
            _ => {}
        }
        k
    }
    fn tied(&self) -> bool {
        matches!(self.style, Style::Bun | Style::Braid | Style::Tail | Style::Plaits)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub face: Face,
    pub hair: Hair,
}

/// A different stream for men and women, even when they share a haircut number.
pub fn dealt(n: u64, woman: bool) -> Look {
    let mut r = Rng::new(n.wrapping_mul(7919).wrapping_add(if woman { 77 } else { 51269 }));
    let sex = if woman { -1.0 } else { 1.0 };
    let mut s = |mid: f32, spread: f32| {
        (mid + spread * (r.f() + r.f() + r.f() - 1.5) * 1.3).clamp(-1.15, 1.15)
    };
    let mut face = Face {
        wide: s(0.12 * sex, 0.95), long: s(0.12 * sex, 1.1),
        jaw: s(0.43 * sex, 0.82), chin: s(0.18 * sex, 1.0),
        cheek: s(-0.08 * sex, 1.0), full: s(0.0, 1.05),
        brow: s(0.48 * sex, 0.65), nose: s(0.16 * sex, 1.0),
        nostril: s(0.12 * sex, 1.0), hump: s(0.0, 1.1),
        lips: s(-0.24 * sex, 1.0), mouth: s(0.0, 0.96),
        apart: s(0.0, 0.94), big: s(-0.22 * sex, 0.88),
        slant: s(0.0, 1.05), ears: s(0.1 * sex, 1.0),
        set: s(-0.06, 0.78), quirk: s(0.0, 0.8), arch: s(-0.25 * sex, 0.85),
        ..Face::new(PALE, Vec3::ZERO)
    };
    let dark = if r.chance(0.22) { r.range(0.38, 1.0) } else { 0.0 };
    face.skin = PALE.lerp(v3(0.13, 0.068, 0.042), dark)
        * v3(r.range(0.9, 1.02), r.range(0.84, 0.99), r.range(0.8, 0.99));
    face.old = r.range(0.02, 1.0);
    face.freckles = r.f().powi(2) * (1.0 - dark * 0.7);
    face.eye = if dark > 0.1 {
        v3(0.075, 0.035, 0.014)
    } else {
        *r.pick(&[
            v3(0.085, 0.17, 0.24), v3(0.12, 0.18, 0.19),
            v3(0.09, 0.135, 0.07), v3(0.13, 0.069, 0.026),
            v3(0.16, 0.21, 0.23), v3(0.09, 0.12, 0.13),
        ])
    };
    let natural = if dark > 0.25 {
        v3(0.021, 0.014, 0.011)
    } else {
        *r.pick(&[
            v3(0.31, 0.21, 0.095), v3(0.18, 0.105, 0.045),
            v3(0.075, 0.038, 0.018), v3(0.23, 0.073, 0.021),
            v3(0.029, 0.019, 0.014), v3(0.39, 0.295, 0.16),
        ])
    };
    let grey = sm(0.46, 1.0, face.old) * r.range(0.55, 1.0);
    let col = natural.lerp(v3(0.38, 0.365, 0.32), grey);
    use Style::*;
    let part = r.range(0.007, 0.027) * if r.chance(0.5) { 1.0 } else { -1.0 };
    let (style, long) = if woman {
        [
            (Parted(part), 0.28), (Bun, 0.1), (Parted(0.0), 0.165),
            (Tail, 0.25), (Braid, 0.3), (Short, 0.063),
            (Plaits, 0.25), (Back, 0.19), (Wild, 0.085), (Mohawk, 0.064),
        ][(n % 10) as usize]
    } else {
        [
            (Short, 0.032), (Parted(part), 0.078), (Bald, 0.0),
            (Back, 0.118), (Wild, 0.072), (Ring, 0.04),
            (Mohawk, 0.073), (Short, 0.014), (Parted(part), 0.19),
            (Tail, 0.19),
        ][(n % 10) as usize]
    };
    let mut hair = Hair {
        lift: r.range(0.08, 0.42),
        curl: if r.chance(0.42) { r.range(0.23, 0.85) } else { 0.06 },
        mess: r.range(0.07, 0.48),
        thin: if woman { face.old * 0.15 } else { face.old * r.f() + r.range(0.0, 0.22) },
        ..Hair::new(col, style, long)
    };
    if !woman {
        face.stubble = r.range(0.08, 0.95);
        match r.u() % 5 {
            0 => (hair.beard, hair.lip) = (r.range(0.025, 0.085), 0.015),
            1 => (hair.beard, hair.lip) = (0.009, 0.009),
            2 => hair.lip = 0.018,
            _ => {}
        }
    }
    face.philtrum = r.range(-3.8, 4.5);
    face.parted = r.f().powi(3);
    Look { face, hair }
}

// --------------------------------------------------------------------------- skull

/// Horizontal sections: level, half width, depth at the side, front and back.
/// The lower sections move forward as the jaw leaves the neck. A separate
/// continuous neck intersects the underside rather than stretching the chin
/// all the way to the back of the skull.
const SECTIONS: &[[f32; 5]] = &[
    [-125.0, 0.05, -15.0, -14.94, -15.06],
    [-123.0, 16.0, -15.0, 5.0, -36.0],
    [-118.0, 30.0, -15.0, 23.0, -54.0],
    [-109.0, 44.5, -15.0, 42.5, -73.0],
    [-96.0, 57.0, -14.5, 58.0, -87.0],
    [-80.0, 66.8, -13.7, 71.5, -98.0],
    [-62.0, 72.4, -12.3, 79.0, -104.0],
    [-45.0, 74.4, -10.5, 82.8, -106.0],
    [-28.0, 73.8, -8.5, 85.1, -104.5],
    [-16.0, 72.4, -7.0, 86.0, -102.0],
    [-5.0, 71.5, -5.8, 83.3, -99.5],
    [5.0, 71.4, -4.5, 82.4, -96.0],
    [17.0, 72.0, -3.1, 83.1, -90.5],
    [29.0, 71.2, -1.7, 84.1, -84.5],
    [42.0, 69.0, 0.5, 84.4, -76.0],
    [54.0, 66.6, 3.2, 85.3, -66.5],
    [63.0, 64.3, 7.0, 84.7, -56.0],
    [70.0, 61.2, 12.0, 82.6, -47.0],
    [78.0, 55.4, 21.0, 79.1, -32.0],
    [86.0, 47.1, 31.0, 79.5, -13.0],
    [94.0, 38.0, 42.0, 81.2, 9.0],
    [101.0, 30.1, 50.0, 79.5, 27.0],
    [106.0, 22.0, 55.0, 75.6, 38.0],
    [109.7, 12.2, 58.0, 69.3, 47.0],
    [111.0, 0.05, 58.5, 58.56, 58.44],
];

/// Nonuniform cubic interpolation. The control values are actual landmarks.
fn profile(d: f32) -> [f32; 4] {
    let last = SECTIONS.len() - 1;
    let i = SECTIONS.partition_point(|r| r[0] <= d).saturating_sub(1).min(last - 1);
    let a = SECTIONS[i.saturating_sub(1)];
    let b = SECTIONS[i];
    let c = SECTIONS[i + 1];
    let e = SECTIONS[(i + 2).min(last)];
    let step = c[0] - b[0];
    let t = sat((d - b[0]) / step);
    let t2 = t * t;
    let t3 = t2 * t;
    std::array::from_fn(|j| {
        let j = j + 1;
        let m = (c[j] - a[j]) * step / (c[0] - a[0]);
        let n = (e[j] - b[j]) * step / (e[0] - b[0]);
        (2.0 * t3 - 3.0 * t2 + 1.0) * b[j]
            + (t3 - 2.0 * t2 + t) * m
            + (3.0 * t2 - 2.0 * t3) * c[j]
            + (t3 - t2) * n
    })
}

#[derive(Clone, Copy)]
struct Section {
    w: f32,
    side: f32,
    front: f32,
    back: f32,
    flat: f32,
}
impl Face {
    fn section(&self, d: f32) -> Section {
        let [width, side, mut front, back] = profile(d);
        let jaw = sm(25.0, 74.0, d);
        let heel = sm(64.0, 105.0, d);
        let cheek = bell(d - 22.0, 18.0);
        let flesh = bell(d - 49.0, 26.0);
        let end = sm(111.0, 98.0, d);
        let face_width = sm(-40.0, 20.0, d);
        // Keep the vault within the hat, but let the zygoma, angle of
        // the jaw and the width of the chin vary quite independently.
        // Scaling the last rows rather than adding an offset leaves
        // a rounded end even on a broad, square jaw.
        let breadth = 1.0 + self.wide * (0.048 + 0.058 * face_width)
            + jaw * (0.013 + 0.096 * self.jaw)
            + heel * (0.094 + 0.077 * self.jaw + 0.076 * self.chin);
        let mut w = width * breadth;
        w += end * ((1.25 + self.cheek * 3.25) * cheek
            + self.full * 3.7 * flesh
            + (0.45 + self.old * 1.65) * bell(d - 72.0, 14.0));
        let chin = (self.chin * 4.9 - 1.9) * bell(d - 95.0, 17.0);
        front += chin * end + self.full * 1.55 * flesh
            + self.brow * 1.9 * bell(d + 15.0, 14.0);
        let flat = 0.19 + 0.052 * self.wide
            + self.jaw * 0.127 * jaw + self.full * 0.043 * flesh
            + 0.055 * heel;
        Section { w: w.max(0.04), side, front, back, flat }
    }
    fn base(&self, a: f32, d: f32) -> Vec3 {
        let r = self.section(d);
        let (sn, cs) = a.sin_cos();
        let z = if cs > 0.0 {
            r.side + (r.front - r.side) * cs * (1.0 + r.flat * sn * sn)
        } else {
            r.side + (r.side - r.back) * cs
        };
        let mut p = v3(r.w * sn, -self.depth(d), z);
        let low = sm(61.0, 105.0, d);
        p.y -= self.chin * 0.85 * low;
        p.x += (0.85 + self.quirk * 1.65) * low;
        p
    }
    fn angle(&self, x: f32, d: f32) -> f32 {
        (x / self.section(d).w).clamp(-0.9999, 0.9999).asin()
    }
}

#[derive(Clone, Copy)]
struct Point {
    p: Vec3,
    c: Vec3,
    uv: Vec2,
}
fn skin_point(p: Vec3, c: Vec3, uv: Vec2) -> Point {
    Point { p, c, uv }
}

/// A rectangular patch. Increasing row crossed with increasing column is
/// the outward normal. Use unit chords so tight edge loops don't get lost
/// to their much larger neighbours.
fn sheet(
    m: &mut Rigged,
    cols: usize,
    rows: usize,
    wrap: bool,
    flip: bool,
    mut point: impl FnMut(usize, usize) -> Point,
) {
    let mut grid = Vec::with_capacity(cols * rows);
    for j in 0..rows {
        for i in 0..cols {
            grid.push(point(i, j));
        }
    }
    let k = m.geo.v.len() as u32;
    let index = |i: usize, j: usize| j * cols + i;
    for j in 0..rows {
        for i in 0..cols {
            let q = grid[index(i, j)];
            let l = if i == 0 && wrap { cols - 1 } else { i.saturating_sub(1) };
            let r = if i + 1 == cols && wrap { 0 } else { (i + 1).min(cols - 1) };
            let tangent = |a: Vec3, b: Vec3| {
                (q.p - a).normalize_or_zero() + (b - q.p).normalize_or_zero()
            };
            let u = tangent(grid[index(l, j)].p, grid[index(r, j)].p);
            let v = tangent(
                grid[index(i, j.saturating_sub(1))].p,
                grid[index(i, (j + 1).min(rows - 1))].p,
            );
            let n = unit(v.cross(u), Vec3::Z) * if flip { -1.0 } else { 1.0 };
            // Estimate the blocked sky from the actual displaced surface.
            // Search along the two grid axes at increasing radii. A high
            // horizon above a point blocks more light than one below it.
            let mut blocked = 0.0;
            if cols > 100 && q.p.z > 32.0 {
                for (di, dj, weight) in [(1, 0, 0.22), (-1, 0, 0.22), (0, 1, 0.14), (0, -1, 0.42)] {
                    let mut horizon = 0.0_f32;
                    for step in [2, 5, 11, 19] {
                        let x = (i as i32 + di * step).rem_euclid(cols as i32) as usize;
                        let y = (j as i32 + dj * step).clamp(0, rows as i32 - 1) as usize;
                        let ray = grid[index(x, y)].p - q.p;
                        let dist2 = ray.length_squared();
                        let slope = n.dot(ray) / (dist2 + 1.0).sqrt();
                        horizon = horizon.max(slope * (1.0 - sat(dist2 / 1600.0)));
                    }
                    blocked += weight * horizon;
                }
            }
            let pigment = q.c * (Vec3::ONE - v3(0.78, 0.87, 0.92) * blocked);
            m.geo.vert(EYES + q.p * 0.001, n, unit(u, Vec3::X), q.uv, pigment);
        }
    }
    for j in 0..rows - 1 {
        for i in 0..if wrap { cols } else { cols - 1 } {
            let next = (i + 1) % cols;
            let a = k + index(i, j) as u32;
            let b = k + index(i, j + 1) as u32;
            let c = k + index(next, j + 1) as u32;
            let d = k + index(next, j) as u32;
            if flip {
                m.geo.idx.extend([a, c, b, a, d, c]);
            } else {
                m.geo.idx.extend([a, b, c, a, c, d]);
            }
        }
    }
}

struct Portrait<'a> {
    f: &'a Face,
    h: &'a Hair,
    eye_width: f32,
    seed: f32,
}
impl<'a> Portrait<'a> {
    fn new(f: &'a Face, h: &'a Hair) -> Self {
        Self {
            f, h,
            eye_width: f.section(1.0).w,
            seed: f.nose * 1.73 + f.wide * 2.51 + f.quirk * 5.37 + f.apart * 3.13,
        }
    }

    fn skin_uv(&self, stubble: f32) -> Vec2 {
        // Leave a guard interval on BOTH sides of the packed value.
        // Even a constant integer attribute can interpolate just below
        // that integer in the rasterizer. Zero whiskers must stay zero.
        let freckle = (sat(self.f.freckles) * 7.0).round();
        Vec2::new(12.375 + freckle * 2.0 + sat(stubble), sat(self.f.old))
    }

    /// The same function supplies the border of the eye and its two lids.
    /// t runs from tear duct to outer canthus.
    fn opening(&self, t: f32, s: f32, lower: bool) -> f32 {
        let f = self.f;
        let t = t.clamp(-1.0, 1.0);
        let arc = (1.0 - t * t).max(0.0).powf(0.74 - 0.16 * f.big + 0.13 * f.brow);
        let corner = 1.25 - (0.81 + 2.6 * f.slant) * t
            + 0.35 * f.quirk * s * (1.0 - t);
        if lower {
            corner + (3.38 + 0.46 * f.big - 0.28 * f.old - 0.79 * f.set.max(0.0))
                * arc * (1.0 + 0.18 * t)
        } else {
            corner - (4.48 + 0.63 * f.big - 0.86 * f.old - 0.35 * f.brow + (0.21 + 0.38 * f.quirk) * s)
                * arc * (1.0 - (0.21 - 0.2 * f.arch) * t)
        }
    }
    fn cornea(&self, t: f32, d: f32) -> f32 {
        let f = self.f;
        let y = d - 0.55;
        78.1 + 0.45 * f.big - 0.65 * f.brow
            - t * t * (7.7 + 3.4 * t)
            - 0.032 * y * y
            + 0.52 * oval(t, y, 0.43, 5.6)
    }
    /// A shadow painted into the growing area keeps the beard continuous
    /// when the individual strands become smaller than pixels.
    fn beard_masks(&self, x: f32, d: f32, a: f32) -> (f32, f32) {
        let f = self.f;
        let u = x / f.mw();
        let top = 52.0 - 11.0 * sm(0.38, 1.06, a) - 25.0 * sm(1.0, 1.38, a);
        let edge = sm(top - 4.5, top + 5.5, d) * (1.0 - sm(1.29, 1.56, a));
        // d is measured BEFORE the lip rows are bent around the smile.
        // Leave an almond-shaped opening, with two lighter hollows either
        // side of the tuft immediately below the lower lip.
        let y = d - 62.0;
        let radius_sq = u * u + (y / 9.2).powi(2);
        let surround = sm(0.72, 1.38, radius_sq);
        let hollow = oval(u - 0.52, y - 9.0, 0.28, 4.9);
        let chin = sm(64.0, 69.5, d);
        let beard = edge * surround * (1.0 - 0.75 * hollow)
            * chin.max(sm(0.69, 1.08, u));
        let lip = sm(42.8 + 2.4 * bell(x, 5.0) + 6.0 * u * u, 50.0 + 6.0 * u * u, d)
            * (1.0 - sm(54.0 + 5.2 * u * u, 57.8 + 5.2 * u * u, d))
            * (1.0 - sm(0.86, 1.16, u));
        (beard, lip)
    }

    /// A column through the face. The two halves of the sheet meet at
    /// d=1 except inside the eye openings. Only the lens fills that gap.
    fn sample(&self, a: f32, d: f32, lower: bool) -> Point {
        let f = self.f;
        let h = self.h;
        let mut p = f.base(a, d);
        let mut c = f.skin;
        let mut whiskers = 0.0;
        let s = if a < 0.0 { -1.0 } else { 1.0 };
        let aa = a.abs();
        let face = 1.0 - sm(1.16, 1.54, aa);
        let x = p.x.abs();
        let x0 = self.eye_width * a.sin().abs();
        let age = f.old;

        if face > 0.0 && d > -86.0 && d < 110.5 {
            let mut z = 0.0;
            let mut shade = 1.0;
            let dx = x - f.ex();

            // The malar plane starts below the outside of the eye.
            // Its lower margin is rounded on full cheeks, cut on lean ones.
            let malar = oval(x - 42.0, d - 23.0 - 1.8 * s * f.quirk, 21.0, 14.5);
            let cheek = oval(x - 36.0, d - 39.0, 22.0, 21.0);
            let hollow = oval(x - 50.0, d - 47.0, 14.0, 17.0);
            z += (2.6 + f.cheek * 2.2) * malar
                + (0.8 + f.full * 2.65) * cheek
                - (1.45 - 2.6 * f.full + 1.65 * age) * hollow;
            z += (1.3 + 2.4 * f.jaw) * oval(x - 50.0, d - 66.0, 15.0, 19.0);
            z += 1.5 * age * oval(x - 38.0, d - 73.0, 12.0, 13.0);
            z -= 1.55 * oval(x - 58.0, d + 6.0, 11.0, 18.0);
            shade -= (0.065 + 0.075 * age - 0.04 * f.full) * hollow;
            shade -= 0.075 * oval(x - 59.0, d + 6.0, 12.0, 20.0);

            // Orbits, brow bone, glabella. Avoid a continuous horizontal
            // ridge across the nose; the brow turns back at the temple.
            let brow_y = f.brow_line(x, s);
            let orbit = oval(dx, d - 0.5, 19.0, 12.5);
            let ridge = oval(x - 29.0, d - brow_y - 1.5, 23.5, 8.0);
            z -= (4.7 + 1.4 * f.brow + 0.65 * age) * orbit;
            z += (3.6 + 1.85 * f.brow) * ridge;
            z += (1.9 + f.brow) * oval(x, d + 13.0, 11.0, 12.0);
            shade -= 0.26 * orbit + (0.17 + 0.1 * f.brow) * oval(dx, d + 6.0, 20.0, 8.0);
            let eye_bag = oval(dx - 0.5, d - 12.0, 15.5, 5.6);
            let trough_y = 12.2 + 3.1 * bell(dx - 2.0, 10.0) - 0.17 * dx;
            let trough = oval(dx, d - trough_y, 16.5, 1.6 + age * 0.65);
            z += (0.65 + 1.65 * age) * eye_bag;
            z -= (0.3 + 0.95 * age) * trough;
            shade -= (0.08 + 0.12 * age) * eye_bag + (0.065 + 0.13 * age) * trough;
            c *= Vec3::ONE - v3(0.07, 0.17, 0.11) * eye_bag;

            // Bridge, tip and wings. The tip has a distinct lower return,
            // and the nostrils are dents on that returning surface.
            let nose_d = d - (2.7 * f.nose + 0.65 * age) * bell(d - 34.0, 20.0);
            let drift = (0.51 + 1.35 * f.quirk) * bell(nose_d - 25.0, 19.0);
            let nx = (p.x - drift).abs();
            let width = 1.0 + 0.14 * f.nostril;
            // One continuous dorsal profile, not a second nose stacked
            // onto the bridge. The cartilage gets wider before it turns
            // under, so the tip reads as a round volume in three quarters.
            let tip_level = 32.6 + 0.95 * f.hump + 0.65 * age;
            let rise = sm(-20.0, tip_level + 2.5, nose_d);
            let turn = sat((nose_d - tip_level - 0.5) / 9.4);
            let underside = 1.0 - sm(0.0, 1.0, 0.56 * turn + 0.44 * turn * turn);
            let projection = 20.1 + 4.2 * f.nose + 0.5 * f.hump;
            let dorsal = projection * rise
                + 1.35 * bell(nose_d + 3.0, 9.0)
                + 2.65 * f.hump * bell(nose_d - 12.0, 10.2)
                + (1.55 + 0.65 * f.nostril) * bell(nose_d - tip_level, 6.8);
            let cartilage = sm(12.0, 31.5, nose_d) * (1.0 - sm(35.8, 42.0, nose_d));
            let ridge_w = 7.95 + 3.9 * cartilage + 1.53 * f.nostril;
            let section = 0.75 * bell(nx, ridge_w)
                + 0.25 * bell(nx, ridge_w * 1.72);
            let nose_z = dorsal * underside * section;
            z += nose_z;
            // Fleshy wings share some of the bridge volume. Only their
            // surplus is added, avoiding the three-spiked silhouette.
            let wing_x = 11.5 * width;
            let wing = oval(nx - wing_x, nose_d - 35.0, 5.7 * width, 5.65);
            z += (9.65 + 1.5 * f.nostril - 0.54 * nose_z).max(2.1) * wing;
            let alar = oval(nx - 16.8 * width, nose_d - 36.0, 1.95, 5.35);
            z -= 1.15 * alar;
            // The septum is lower than the alae. Nostrils lie below the
            // widest section, with a warm rim and an occluded interior.
            z += 1.65 * oval(nx, nose_d - 40.3, 3.65, 3.6);
            let hole_y = 39.0 + 0.32 * f.hump - 0.21 * (nx - 7.6 * width);
            let hole = oval(nx - 7.6 * width, nose_d - hole_y, 3.54 * width, 1.84);
            let under = oval(nx, nose_d - 40.9, 14.0, 3.6);
            z -= 2.25 * hole;
            p.y -= face * (1.05 * bell(nx, 4.1) - 1.05 * wing)
                * bell(nose_d - 39.0, 6.0);
            shade *= 1.0 - 0.28 * alar;
            shade *= 1.0 - 0.28 * under;
            shade *= 1.0 - 0.16 * oval(nx - 10.0, nose_d - 17.0, 5.4, 16.0);
            shade *= 1.0 - 0.13 * oval(nx, nose_d - 44.0, 16.0, 6.5);
            shade *= 1.0 - 0.94 * sm(0.075, 0.72, hole);
            c *= Vec3::ONE - v3(0.06, 0.21, 0.19) * hole;

            // Philtrum and the folds which separate the muzzle from the
            // cheeks. The folds turn outwards, then in towards the chin.
            let phil = oval(x - 4.1, d - 49.0, 1.9, 6.6);
            z += 1.25 * phil - 0.85 * oval(x, d - 49.6, 2.35, 6.6);
            shade -= 0.085 * oval(x, d - 50.0, 2.2, 6.2);
            let along = sat((d - 35.0) / 34.0);
            let line = 16.1 * width + (f.mw() + 5.0 - 16.1 * width)
                * (1.0 - (1.0 - along).powf(1.55));
            let fold = bell(x - line, 1.65 + 0.6 * age)
                * sm(34.0, 41.0, d) * (1.0 - sm(58.0, 74.0, d));
            let fold_mass = bell(x - line - 4.4, 5.5)
                * sm(35.0, 43.0, d) * (1.0 - sm(58.0, 73.0, d));
            let severity = (0.35 + 1.5 * age + 0.18 * f.full).max(0.18);
            z += severity * (0.75 * fold_mass - 1.15 * fold);
            shade *= 1.0 - (0.095 + 0.18 * age) * fold;

            // The face is built with rows at the actual vermilion border,
            // peaks, wet line, and sulcus. Compress those rows as the lips
            // run out at the corners, rather than drawing a straight slit.
            let u = x / f.mw();
            let centre = 1.0 - sm(0.23, 1.06, u);
            let lip_area = 1.0 - sm(0.78, 1.055, u);
            let lip_d = d - 62.0;
            let fullness = (1.0 + 0.42 * f.lips - 0.18 * age).clamp(0.52, 1.45);
            let cupid = 1.0 + 0.14 * bell(x - 5.9, 3.5) - 0.14 * bell(x, 2.7);
            let yscale = mix(1.0, fullness * (0.39 + 0.61 * centre)
                * if lip_d < 0.0 { cupid } else { 1.0 }, lip_area);
            // Spread large corner movements over enough rows to avoid
            // folding the surrounding skin back over the lip.
            let follow = (1.0 - sm(6.25, 24.5, lip_d.abs()))
                * (1.0 - sm(1.01, 1.53, u));
            // Let the centre part while the commissures stay closed.
            let gap = 0.08 * f.parted * (1.0 - sm(0.08, 0.85, u));
            let lip_shift = lip_d.clamp(-6.25, 6.25) * (yscale - 1.0)
                + 1.08 * gap * (lip_d / 0.72).clamp(-1.0, 1.0);
            p.y -= face * follow * (f.mouth_line(p.x) - 62.0 + lip_shift);
            let top = bell(lip_d + 2.8, 2.55);
            let bottom = bell(lip_d - 3.7, 3.42);
            let slit = bell(lip_d, 1.07);
            let rim = bell(lip_d + 5.8, 1.05);
            let vermilion = (sm(-6.1, -4.75, lip_d) * (1.0 - sm(5.2, 7.4, lip_d)))
                * lip_area;
            let upper = 1.0 - sm(-0.7, 0.8, lip_d);
            let lip_z = (3.55 * top + 3.85 * bottom + 0.46 * rim) * fullness;
            z += lip_z * lip_area * (0.57 + 0.43 * centre);
            z += 0.95 * oval(x, lip_d, 18.0, 8.0);
            z -= (0.12 + gap) * slit * (1.0 - sm(0.9, 1.08, u));
            let corner = oval(x - f.mw(), lip_d + 0.25, 2.8, 2.0);
            z -= 1.42 * corner;
            shade *= 1.0 - 0.5 * corner;
            let smile = (f.set - 0.42 * f.quirk * s).max(0.0);
            let dimple = oval(x - f.mw() - 3.0, lip_d + 0.9, 3.0, 4.2);
            z -= 1.2 * smile * dimple;
            z += 1.25 * smile * oval(x - f.mw() - 7.0, lip_d + 8.5, 9.5, 10.0);
            shade *= 1.0 - 0.13 * smile * dimple;
            let lip_tint = v3(0.93, 0.53, 0.52).lerp(v3(0.81, 0.43, 0.42), upper);
            c *= Vec3::ONE.lerp(lip_tint, vermilion * (1.0 - 0.19 * age));
            shade *= 1.0 - 0.14 * upper * vermilion;
            let seam = (1.0 - sm(0.03, 0.68, lip_d.abs())) * (1.0 - sm(0.88, 1.085, u));
            c = c.lerp(f.skin * v3(0.26, 0.092, 0.081), seam);
            let sulcus = oval(x, d - 72.8, 18.0, 3.6);
            z -= (1.3 + 0.75 * f.chin) * sulcus;
            z += (1.3 + 0.85 * f.chin) * oval(x - 7.0, d - 92.0, 14.0, 11.0);
            z -= 0.7 * oval(x, d - 94.0, 3.1, 6.5) * (0.6 + 0.4 * f.jaw);
            shade -= 0.17 * sulcus;
            let marionette = oval(x - f.mw() - 2.5, d - 72.0, 2.6, 8.0);
            z -= 0.95 * age * marionette;
            shade -= 0.12 * age * marionette;

            p.z += face * z;

            // Match both sides of the eye opening exactly. The rest of the
            // lid rolls over the lens and recedes into the orbital crease.
            let t = (x0 - f.ex()) / f.ew();
            let at = t.abs();
            let inside = at < 0.99998;
            let t1 = t.clamp(-1.0, 1.0);
            let eye_band = 1.0 - sm(1.0, 1.38, at);
            let q = (d - 1.0).abs();
            if q < 19.0 && eye_band > 0.0 {
                let edge = self.opening(t1, s, lower);
                let eyelid = if inside { edge } else { self.opening(t.signum(), s, false) };
                let reach = if lower { 17.5 } else { 16.5 };
                let pull = (1.0 - sm(0.0, reach, q)) * eye_band;
                p.y -= (eyelid - 1.0) * pull;
                let roll = if lower {
                    0.75 * bell(q - 1.6, 2.4) - 0.13 * bell(q - 4.7, 1.25)
                } else {
                    1.44 * bell(q - 2.25, 3.25) - 0.53 * bell(q - 6.1, 1.35)
                };
                let zd = self.cornea(t1, eyelid);
                // Both lid edges and the lens share their end position.
                // The thickness rolls forward only outside the aperture.
                let target = zd + roll * sm(0.0, 1.2, q)
                    - if lower { 0.115 * q } else { 0.14 * q };
                let fit = (1.0 - sm(1.7, if lower { 12.5 } else { 13.5 }, q)) * eye_band;
                p.z = mix(p.z, target, fit);
                let taper = 1.0 - sm(0.77, 1.1, at);
                let crease = if lower {
                    bell(q - 4.9, 1.25) * (0.12 + 0.12 * age)
                } else {
                    bell(q - 6.0, 1.3) * (0.25 + 0.12 * age)
                };
                shade *= 1.0 - crease * taper;
                let edge_color = if lower {
                    f.skin * v3(0.67, 0.34, 0.29)
                } else {
                    v3(0.023, 0.013, 0.01).lerp(h.col * 0.2, 0.28)
                };
                let edge_width = if lower { 1.28 } else { 1.85 + 0.31 * f.big };
                let lining = (1.0 - sm(0.13, edge_width, q)) * (1.0 - sm(0.9, 1.04, at));
                c = c.lerp(edge_color, lining * if lower { 0.84 } else { 0.98 });
                let duct = oval(t + 0.92, q, 0.145, 2.25);
                c = c.lerp(f.skin * v3(0.76, 0.3, 0.27), duct * 0.8);
            }

            // The brow has a pigment bed as well as individual hairs.
            let bt = (x - f.ex() + 19.0) / 40.0;
            let brow_shape = sm(-0.04, 0.12, bt) * (1.0 - sm(0.72, 1.05, bt));
            let thickness = (2.65 + 0.65 * f.brow - 0.5 * age) * (1.12 - 0.5 * sat(bt));
            let brow_mask = bell(d - brow_y, thickness.max(1.0)) * brow_shape;
            c = c.lerp(self.brow_color() * 0.84, 0.68 * brow_mask);

            // Colour zones, not just a uniform noise over pale clay.
            let red = 0.35 * malar + 0.24 * cheek
                + 0.87 * oval(nx, nose_d - 32.0, 16.0, 14.0)
                + 0.24 * oval(x, d - 90.0, 23.0, 12.0);
            c *= Vec3::ONE + v3(0.085, -0.175, -0.194) * red * face;
            c *= Vec3::ONE + v3(-0.04, -0.025, 0.025)
                * oval(dx, d - 4.0, 20.0, 12.0);
            shade -= 0.07 * sm(48.0, 69.0, x) * sm(-25.0, 25.0, d);
            c *= mix(1.0, shade.clamp(0.09, 1.08), face);

            let (beard, moustache) = self.beard_masks(x, d, aa);
            whiskers = f.stubble * beard.max(moustache);
            let roots = (if h.beard > 0.0 { beard } else { 0.0 })
                .max(if h.lip > 0.0 { moustache } else { 0.0 });
            c = c.lerp(h.col * 0.65, 0.91 * roots);
            if h.lip > 0.0 {
                let cast = oval(x, d - 58.1, f.mw() * 0.96, 4.3);
                c *= 1.0 - 0.18 * cast;
            }
            if h.beard > 0.0 {
                let cast = oval(x, d - 72.0, f.mw() * 0.89, 5.2);
                c *= 1.0 - 0.15 * cast;
            }
        }
        // Feather the pigment slightly below the swept roots. Keep the
        // long locks anchored above that transition.
        let swept = matches!(h.style, Style::Parted(_)) || h.tied() || h.style == Style::Back;
        let hair = h.cover(a, p + Vec3::Y * if swept { 6.0 } else { 0.0 }, true);
        let shaved = if h.style == Style::Mohawk {
            sm(-4.0, 4.0, p.y - h.hairline(a)) * 0.31
        } else {
            0.0
        };
        let variation = noise3(p * 0.036 + v3(self.seed, 0.0, 3.0));
        c *= 0.94 + 0.12 * variation;
        c = c.lerp(h.col * (0.52 + 0.24 * variation), (hair * 0.99).max(shaved));
        let uv = self.skin_uv(whiskers);
        skin_point(p, c, uv)
    }

    fn brow_color(&self) -> Vec3 {
        let h = self.h;
        let dark = h.col * if h.col.x > 0.15 { 0.43 } else { 0.72 };
        dark.lerp(v3(0.05, 0.029, 0.017), 0.18)
    }

    fn angles(&self, far: bool) -> Vec<f32> {
        let f = self.f;
        let mut half = vec![0.0];
        let mut add = |to: f32, n: usize| {
            let from = *half.last().unwrap();
            for j in 1..=n {
                half.push(mix(from, to, j as f32 / n as f32));
            }
        };
        let a = |x: f32| (x / self.eye_width).asin();
        add(a(f.ex() - f.ew()), if far { 7 } else { 16 });
        // Uniform in x inside the eye, with exact corner vertices.
        let n = if far { 8 } else { 22 };
        for i in 1..=n {
            let t = i as f32 / n as f32;
            add(a(f.ex() - f.ew() + 2.0 * f.ew() * t), 1);
        }
        add(PI * 0.5, if far { 7 } else { 15 });
        add(PI, if far { 10 } else { 11 });
        let mut full: Vec<f32> = half[1..].iter().rev().map(|a| -*a).collect();
        full.extend_from_slice(&half[..half.len() - 1]);
        full
    }
    fn face_mesh(&self, m: &mut Rigged, far: bool) {
        let angles = self.angles(far);
        let top: &[f32] = if far {
            &[-125.0, -121.0, -112.0, -100.0, -85.0, -68.0, -51.0, -36.0,
                -26.0, -19.0, -14.0, -10.0, -6.0, -3.0, -0.3, 1.0]
        } else {
            &[-125.0, -124.4, -123.0, -120.5, -117.0, -112.0, -106.0,
                -100.0, -93.0, -86.0, -79.0, -72.0, -65.0, -59.0, -53.0,
                -47.0, -41.0, -36.0, -31.0, -27.0, -23.0, -20.0, -17.5,
                -15.0, -12.8, -10.8, -9.0, -7.5, -6.0, -5.0, -4.0, -3.0,
                -2.0, -1.2, -0.45, 0.15, 0.62, 1.0]
        };
        let bottom: &[f32] = if far {
            &[1.0, 2.2, 4.5, 7.0, 11.0, 15.0, 20.0, 25.0, 29.0, 32.0,
                35.0, 37.0, 38.8, 40.5, 43.0, 48.0, 52.0, 56.0, 59.0,
                60.9, 62.0, 63.1, 65.5, 68.5, 72.0, 77.0, 84.0, 91.0,
                98.0, 104.0, 108.0, 111.0]
        } else {
            &[1.0, 1.4, 1.9, 2.5, 3.3, 4.2, 5.2, 6.2, 7.5, 9.0, 10.5,
                12.0, 13.5, 15.0, 17.0, 19.0, 21.0, 23.0, 25.0, 27.0,
                28.5, 30.0, 31.5, 33.0, 34.3, 35.5, 36.5, 37.3, 38.0,
                38.7, 39.4, 40.2, 41.1, 42.2, 43.5, 45.0, 46.5, 48.0,
                49.5, 51.0, 52.5, 54.0, 55.0, 55.8, 56.6, 57.4, 58.3,
                59.2, 60.0, 60.8, 61.3, 61.72, 61.81, 61.89, 61.92, 62.0, 62.3, 62.75, 63.3,
                64.1, 65.0, 66.0, 67.0, 68.0, 69.0, 70.3, 71.8, 73.5,
                75.5, 78.0, 81.0, 84.0, 87.0, 90.0, 93.0, 96.0, 99.0,
                101.5, 104.0, 106.0, 107.8, 109.3, 110.3, 111.0]
        };
        m.geo.mat = Mat::Skin;
        for (rows, lower) in [(top, false), (bottom, true)] {
            sheet(m, angles.len(), rows.len(), true, false, |i, j| {
                self.sample(angles[i], rows[j], lower)
            });
        }
        // Share normals across the equator everywhere except the free lid edges.
        let start = m.geo.v.len() - angles.len() * (top.len() + bottom.len());
        let last_top = start + (top.len() - 1) * angles.len();
        let first_bottom = last_top + angles.len();
        for (i, a) in angles.iter().enumerate() {
            let x = self.eye_width * a.sin().abs();
            if a.abs() < PI * 0.5 && (x - self.f.ex()).abs() < self.f.ew() - 0.01 {
                continue;
            }
            let normal = |n: [i8; 4]| v3(n[0] as f32, n[1] as f32, n[2] as f32);
            let n = unit(normal(m.geo.v[last_top + i].nor) + normal(m.geo.v[first_bottom + i].nor), Vec3::Z);
            m.geo.v[last_top + i].nor = snorm(n);
            m.geo.v[first_bottom + i].nor = snorm(n);
        }
        // The spare signed bytes in the normal and tangent carry the lid
        // travel and jaw weight. Both skins meet at the same point on the
        // cornea, even when the two eyes have different apertures.
        for (j, &d) in top.iter().chain(bottom).enumerate() {
            for (i, &a) in angles.iter().enumerate() {
                if a.abs() > 1.55 { continue; }
                let v = &mut m.geo.v[start + j * angles.len() + i];
                let x = v.pos[0].abs() * 1000.0;
                if (d - 1.0).abs() < 16.0 {
                    let t = (self.eye_width * a.sin().abs() - self.f.ex()) / self.f.ew();
                    if t.abs() < 1.0 {
                        let s = a.signum();
                        let height = self.opening(t, s, true) - self.opening(t, s, false);
                        let travel = if j < top.len() { -0.76 } else { 0.24 };
                        let falloff = 1.0 - sm(0.0, 15.0, (d - 1.0).abs());
                        v.nor[3] = (height * travel * falloff * 10.0).round() as i8;
                    }
                } else if d > 57.0 {
                    let lip = sm(61.72, 62.3, d) * (1.0 - sm(0.36, 1.03, x / self.f.mw()));
                    v.tan[1] = (127.0 * bell(d - 62.0, 0.36) * (1.0 - sm(0.7, 1.0, x / self.f.mw()))) as i8;
                    // A short strip just below the upper lip catches light on the incisors.
                    let tooth = bell(d - 61.85, 0.058) * (1.0 - sm(10.0, 19.0, x));
                    v.tan[2] = (127.0 * tooth) as i8;
                    let jaw = mix(lip, 0.76 - 0.28 * a.abs(), sm(65.0, 90.0, d));
                    v.tan[3] = (127.0 * jaw) as i8;
                }
            }
        }
        for s in [-1.0, 1.0] {
            self.lens(m, s, far);
        }
    }

    fn lens(&self, m: &mut Rigged, s: f32, far: bool) {
        let f = self.f;
        let across = if far { 8 } else { 22 };
        let down = if far { 3 } else { 8 };
        let k = m.geo.v.len() as u32;
        m.geo.mat = Mat::Eye;
        for j in 0..=down {
            let v = j as f32 / down as f32;
            for i in 0..=across {
                let t = -1.0 + 2.0 * i as f32 / across as f32;
                let x = s * (f.ex() + f.ew() * t);
                let d = mix(self.opening(t, s, false), self.opening(t, s, true), v);
                let z = self.cornea(t, d);
                let p = v3(x, -d, z);
                // A spherical lighting normal, independent of the topology
                // of the aperture. UV is the iris plane in eye radii.
                let u = s * (t * f.ew() / 12.65 + 0.027);
                let w = (0.03 - d) / 12.65;
                let n = unit(v3(u, w, (1.0 - (u * u + w * w) * 0.7).max(0.12).sqrt()), Vec3::Z);
                let visibility = (0.19 + 0.81 * sm(0.0, 0.74, v))
                    * (1.0 - 0.18 * sm(0.83, 1.0, v));
                m.geo.vert(EYES + p * 0.001, n, Vec3::X * visibility, Vec2::new(u, w), f.eye);
                let shut = mix(self.opening(t, s, false), self.opening(t, s, true), 0.76);
                m.geo.v.last_mut().unwrap().nor[3] = ((d - shut) * 10.0).round() as i8;
            }
        }
        let w = across as u32 + 1;
        for j in 0..down as u32 {
            for i in 0..across as u32 {
                let q = k + j * w + i;
                if s > 0.0 {
                    m.geo.idx.extend([q, q + w, q + 1, q + 1, q + w, q + w + 1]);
                } else {
                    m.geo.idx.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
                }
            }
        }
    }

    fn neck(&self, m: &mut Rigged, far: bool) {
        let f = self.f;
        // Top is hidden in the jaw; bottom is inside the torso.
        let rings: &[[f32; 4]] = &[
            [35.0, 45.0, 49.0, -17.0],
            [50.0, 50.5, 52.0, -17.0],
            [68.0, 51.5, 51.5, -17.5],
            [84.0, 50.0, 50.5, -18.0],
            [101.0, 48.0, 49.0, -19.5],
            [120.0, 48.0, 49.0, -22.0],
            [142.0, 50.0, 51.0, -24.0],
            [167.0, 56.0, 56.0, -26.0],
            [193.0, 62.0, 60.0, -28.0],
            [225.0, 59.0, 55.0, -28.0],
        ];
        let n = if far { 16 } else { 40 };
        m.geo.mat = Mat::Skin;
        sheet(m, n, rings.len(), true, false, |i, j| {
            let [d, width, radius, z] = rings[j];
            let a = TAU * i as f32 / n as f32;
            let strength = 1.0 + f.jaw * 0.065 + f.full * 0.035;
            let (sn, cs) = a.sin_cos();
            let tendon = 4.7 * bell(sn.abs() - (0.9 - (d - 65.0) * 0.005), 0.14)
                * cs.max(0.0) * bell(d - 115.0, 55.0);
            let p = v3(sn * width * strength, -d, z + cs * radius * strength + tendon);
            let shadow = 0.36 + 0.54 * sm(76.0, 153.0, d);
            skin_point(p, f.skin * shadow, self.skin_uv(0.0))
        });
    }

    fn ear(&self, m: &mut Rigged, s: f32, far: bool) {
        let f = self.f;
        let n = if far { 14 } else { 34 };
        let e = 1.0 + 0.14 * f.ears;
        // Hair drawn over the ears presses the pinna
        // against the head, especially the soft lower part.
        let tucked = self.h.style == Style::Plaits || matches!(self.h.style, Style::Parted(_));
        let base_x = f.section(5.0).w + if tucked { -4.7 } else { 1.9 };
        let origin = v3(s * base_x, -6.0, -7.5);
        let u = unit(v3(s * (0.44 + 0.075 * f.ears), 0.0, -0.91), Vec3::NEG_Z);
        let normal = unit(v3(s * 0.91, 0.0, 0.44 + 0.075 * f.ears), Vec3::X);
        // Concha, antihelix, scapha, helix, turned edge and underside.
        let rings: &[[f32; 3]] = if far {
            &[[0.0, 0.0, 0.48], [0.45, 3.6, 0.8], [0.72, 2.0, 0.7],
                [0.9, 7.0, 1.0], [1.0, 3.5, 0.9], [0.83, -5.0, 0.7], [0.0, -9.0, 0.65]]
        } else {
            &[[0.0, -1.4, 0.39], [0.2, -0.6, 0.48], [0.34, 1.0, 0.63],
                [0.46, 4.5, 0.91], [0.55, 4.9, 0.98], [0.64, 2.7, 0.77],
                [0.73, 2.0, 0.73], [0.79, 4.7, 0.9], [0.86, 7.1, 1.02],
                [0.93, 7.2, 1.0], [0.99, 5.3, 0.95], [1.0, 2.0, 0.87],
                [0.95, -1.9, 0.81], [0.78, -5.8, 0.76], [0.48, -8.1, 0.74],
                [0.0, -10.0, 0.69]]
        };
        m.geo.mat = Mat::Skin;
        sheet(m, n, rings.len(), true, s < 0.0, |i, j| {
            let a = TAU * i as f32 / n as f32;
            let (y, x) = a.sin_cos();
            let [r, out, shade] = rings[j];
            let lobe = sm(0.45, 0.94, -y);
            let xx = (x * (15.3 + 1.6 * y - 2.8 * lobe) + 3.9 * y) * e * r;
            let yy = y * (30.8 + 1.5 * y) * e * r;
            let tragus = 4.7 * oval(x * r + 0.55, y * r + 0.12, 0.22, 0.3);
            let fold = 2.1 * oval(x * r - 0.1, y * r - 0.43, 0.16, 0.34);
            let out = mix(out + tragus + fold, 4.8 + 1.4 * r, 0.68 * lobe * sm(0.0, 0.7, r));
            // Keep the bowl outside the skull, even with a wide cheekbone.
            let out = out + (1.0 - sm(0.36, 0.8, r)) * (2.2 + 1.8 * f.cheek.max(0.0));
            let mut p = origin + u * xx + Vec3::Y * yy + normal * out;
            if tucked {
                p.x -= s * (1.4 + 2.9 * lobe);
                p.y += 1.7 * lobe;
            }
            let c = f.skin * v3(1.0, 0.77, 0.73) * mix(shade, 0.92, lobe * 0.55);
            skin_point(p, c, self.skin_uv(0.0))
        });
    }

    /// Position and normal on the portrait, for facial hair. Sampling the
    /// same surface prevents the old floating moustaches and eyebrows.
    fn root(&self, a: f32, d: f32) -> (Vec3, Vec3) {
        let p = self.sample(a, d, d > 1.0).p;
        let u = self.sample(a + 0.009, d, d > 1.0).p
            - self.sample(a - 0.009, d, d > 1.0).p;
        let v = self.sample(a, d + 0.55, d + 0.55 > 1.0).p
            - self.sample(a, d - 0.55, d - 0.55 > 1.0).p;
        (p * 0.001, unit(v.cross(u), Vec3::Z))
    }
}

pub fn head(m: &mut Rigged, open: &mut Rigged, look: &Look) {
    let portrait = Portrait::new(&look.face, &look.hair);
    let far = m.detail > 1.5;
    portrait.neck(m, far);
    portrait.face_mesh(m, far);
    for s in [-1.0, 1.0] {
        portrait.ear(m, s, far);
    }
    m.bind(HEAD);
    open.detail = m.detail;
    let f = &look.face;
    let seed = (f.nose.to_bits() as u64)
        ^ ((f.jaw.to_bits() as u64) << 17)
        ^ ((f.quirk.to_bits() as u64) << 7)
        ^ 0x738b;
    let mut rng = Rng::new(seed);
    open.geo.mat = Mat::Hair;
    portrait.scalp(open, &mut rng, far);
    portrait.brows(open, &mut rng, far);
    portrait.beard(open, &mut rng, far);
    if !far { portrait.lashes(open, &mut rng); }
}

// --------------------------------------------------------------------------- hair

/// A negative count preserves the old hair material for the dead.
/// The width is tapered in geometry as
/// well as at individual strand ends in the shader.
fn strip(m: &mut Rigged, line: &[(Vec3, Vec3)], wide: f32, count: f32, col: Vec3, r: &mut Rng) {
    ribbon(m, line, wide, count, col, r, true);
}

/// Portrait cards carry coordinates across the entire lock as well as
/// the number of fibres. Fur retains its original coordinate convention.
fn ribbon(m: &mut Rigged, line: &[(Vec3, Vec3)], wide: f32, count: f32, col: Vec3, r: &mut Rng, portrait: bool) {
    if line.len() < 2 {
        return;
    }
    let k = m.geo.v.len() as u32;
    let id = (r.u() % 128) as f32;
    let mut previous = Vec3::ZERO;
    for (i, &(p, up)) in line.iter().enumerate() {
        let t = i as f32 / (line.len() - 1) as f32;
        let d = unit(line[(i + 1).min(line.len() - 1)].0 - line[i.saturating_sub(1)].0, Vec3::NEG_Y);
        let mut side = unit(d.cross(up), if previous == Vec3::ZERO { d.any_orthonormal_vector() } else { previous });
        if previous.dot(side) < 0.0 {
            side = -side;
        }
        previous = side;
        let taper = if portrait {
            (0.73 + 0.27 * sm(0.0, 0.22, t)) * (1.0 - 0.83 * t * t * t)
        } else {
            1.0 - 0.67 * t * t
        };
        let width = wide * 0.5 * taper;
        let low = sm(0.108, 0.212, -p.y);
        for (s, u) in [(-1.0, 0.0), (1.0, 1.0)] {
            let n = unit(up + side * (if portrait { 0.095 } else { 0.22 } * s), up);
            let (uv, lightness) = if portrait {
                // Keep both coordinates well inside their two-unit band.
                (Vec2::new(-(2.0 * id + 1.5 + u), (count.abs().round() * 2.0 + 0.5 + t) * count.signum()),
                    if count < 0.0 { 0.91 + 0.11 * sm(0.0, 0.55, t) } else { 0.975 + 0.035 * sm(0.0, 0.55, t) })
            } else {
                (Vec2::new(id * 32.0 + count * u, t), 0.75 + 0.3 * sm(0.0, 0.7, t))
            };
            m.geo.vert(EYES + p + side * (width * s), n, d, uv, col * lightness);
            m.bone.push([HEAD, CHEST, (low * 255.0) as u8, 0]);
        }
    }
    for i in 0..line.len() as u32 - 1 {
        let q = k + i * 2;
        m.geo.idx.extend([q, q + 1, q + 2, q + 1, q + 3, q + 2]);
    }
}

impl Portrait<'_> {
    // Small fans rooted on the mobile upper rim. Use the same displacement
    // as the lid, so the fringe follows a blink without another bone.
    fn lashes(&self, m: &mut Rigged, rng: &mut Rng) {
        let f = self.f;
        for side in [-1.0, 1.0] {
            for j in 0..24 {
                let t = -0.79 + (j as f32 + rng.f()) * 0.073;
                let d = self.opening(t, side, false);
                let height = self.opening(t, side, true) - d;
                let p = v3(side * (f.ex() + f.ew() * t), -d + 0.45, self.cornea(t, d) + 0.13);
                let len = rng.range(3.1, 6.7) * (0.86 + 0.27 * t);
                let line = [0.0, 0.45, 1.0].map(|u| {
                    let offset = v3(side * (0.28 + t * 0.43), 0.58 * u - 0.12, 0.91);
                    ((p + offset * (len * u)) * 0.001, Vec3::Y)
                });
                let start = m.geo.v.len();
                strip(m, &line, 0.00092, 2.0, self.brow_color() * 0.45, rng);
                for v in &mut m.geo.v[start..] {
                    v.nor[3] = (-7.6 * height).round() as i8;
                }
            }
        }
    }

    fn brows(&self, m: &mut Rigged, r: &mut Rng, far: bool) {
        let f = self.f;
        for s in [-1.0, 1.0] {
            let n = if far { 9 } else { 34 };
            let color = self.brow_color();
            for i in 0..n {
                let t = (i as f32 + 0.5) / n as f32;
                let x = f.ex() - 18.1 + 37.4 * t;
                let y = f.brow_line(x, s);
                let spread = (1.17 + 0.21 * f.brow) * (1.0 - 0.48 * t)
                    * (0.68 + 0.32 * sm(0.0, 0.12, t));
                let jitter = r.range(-1.42, 1.24) * spread;
                let run = r.range(4.8, 8.1) * (0.65 + 0.55 * t);
                let rise = r.range(1.6, 3.5) * (1.0 - 1.1 * t);
                let mut line = Vec::with_capacity(4);
                for j in 0..4 {
                    let k = j as f32 / 3.0;
                    let xx = x + run * (k - 0.22);
                    let d = y + jitter - rise * k
                        + (f.brow_line(xx, s) - y) * k;
                    let (p, up) = self.root(self.f.angle(s * xx, d), d);
                    let out = 0.00035 + k * 0.0011 + 0.0006 * (k * PI).sin();
                    line.push((p + up * out, up));
                }
                strip(m, &line, (if far { 0.0052 } else { 0.00245 }) * spread,
                    3.0, color * r.range(0.72, 1.28), r);
            }
        }
    }

    fn beard(&self, m: &mut Rigged, r: &mut Rng, far: bool) {
        let f = self.f;
        let h = self.h;
        if h.beard > 0.0 {
            let rows = if far { 7 } else { 16 };
            let cols = if far { 14 } else { 34 };
            for j in 0..rows {
                let d = 23.0 + 83.0 * (j as f32 + r.range(0.15, 0.85)) / rows as f32;
                for i in 0..cols {
                    let a = ((i as f32 + r.range(0.05, 0.95)) / cols as f32 - 0.5) * 2.94;
                    let x = f.base(a, d).x.abs();
                    let mask = self.beard_masks(x, d, a.abs()).0;
                    if mask < 0.1 || !r.chance(mask) {
                        continue;
                    }
                    if d < 69.0 && x < f.mw() * (1.02 - 0.25 * sm(62.0, 69.0, d)) {
                        continue;
                    }
                    let (root, skin_n) = self.root(a, d);
                    let comb_n = unit(v3(a.sin(), -0.38 * sm(86.0, 107.0, d), a.cos()), Vec3::Z);
                    let normal = unit(comb_n.lerp(skin_n, 0.27), comb_n);
                    let chin = sm(40.0, 99.0, d) * (1.0 - 0.36 * sm(0.6, 1.48, a.abs()));
                    let len = (h.beard * (0.28 + 0.76 * chin) + 0.0035) * r.range(0.77, 1.16);
                    let n = if far { 3 } else if len < 0.024 { 4 } else { 7 };
                    let bend = r.range(-0.34, 0.34);
                    let phase = r.range(0.0, TAU);
                    let mut line = Vec::with_capacity(n + 1);
                    let out = (0.0015 + 0.14 * len) * r.range(0.6, 1.3);
                    let side = unit(Vec3::Y.cross(normal), Vec3::X);
                    for j in 0..=n {
                        let t = j as f32 / n as f32;
                        let curl = (phase + t * len * 170.0).sin() * h.curl * 0.0035 * t;
                        let gravity = v3(
                            -root.x * (1.6 * chin) + bend * 0.55,
                            -1.0,
                            0.08 - 0.16 * t,
                        );
                        let p = root + gravity * (t * len)
                            + normal * (out * sm(0.0, 0.5, t) + 0.0003)
                            + side * curl;
                        line.push((p, unit(normal.lerp(v3(a.sin(), 0.0, a.cos()), t * 0.6), normal)));
                    }
                    // A lock is not a single grey hair. Keep its average
                    // close to its neighbours; the shader resolves fibres.
                    let col = h.col * r.range(0.64, 0.98);
                    strip(m, &line, if far { 0.021 } else { 0.0103 }, 8.0, col, r);
                }
            }
            // Short, close-growing whiskers bridge the sulcus into the
            // longer chin hair. Follow the lip surface even on a crooked smile.
            let tufts = if far { 12 } else { 40 };
            for i in 0..tufts {
                let u = 2.0 * ((i as f32 + r.f()) / tufts as f32) - 1.0;
                let x = f.mw() * u;
                let d = 69.5 - 6.1 * u.powi(4) + 2.3 * bell(u.abs() - 0.5, 0.23) + r.range(-0.9, 1.0);
                let start = self.sample(f.angle(x, d), d, true).p;
                let up = unit(v3(u * 0.48, -0.12, 1.0), Vec3::Z);
                let run = v3(u * 0.31 + r.range(-0.16, 0.16), -1.0, 0.04)
                    * r.range(10.0, 17.0);
                let line = [0.0, 0.3, 0.62, 1.0].map(|q| {
                    ((start + run * q + up * (0.2 + 4.0 * sm(0.0, 0.7, q))) * 0.001, up)
                });
                strip(m, &line, if far { 0.01 } else { 0.0049 }, 5.0, h.col * r.range(0.55, 0.96), r);
            }
        }

        if h.lip > 0.0 {
            // Sweep a moustache over the lip instead of following each
            // fold of skin with the hair. Its centre is trimmed above
            // the mouth; the longer ends can turn past the corners.
            let rows = if far { 2 } else { 3 };
            let n = if far { 8 } else { 20 };
            let length = h.lip * 1000.0;
            for s in [-1.0, 1.0] {
                for j in 0..rows {
                    for i in 0..n {
                        let t = (i as f32 + r.range(0.1, 0.9)) / n as f32;
                        let x = 0.7 + t * f.mw() * 0.91;
                        let row = (j as f32 + r.range(0.1, 0.85)) / rows as f32;
                        let d = 46.3 + 2.7 * t + 5.1 * row;
                        let len = length * r.range(0.91, 1.06);
                        let run = len * (0.22 + 0.36 * t);
                        let end_x = x + run;
                        let end_u = end_x / f.mw();
                        let corner = sm(0.61, 1.09, end_u);
                        let trim = 59.3 + 1.6 * row + 0.6 * t
                            + corner * (5.6 + 0.29 * len);
                        let end_d = (d + len * (1.04 + 0.21 * t)).min(trim);
                        let start = self.sample(f.angle(s * x, d), d, true).p;
                        let end = self.sample(f.angle(s * end_x, end_d), end_d, true).p;
                        let up0 = unit(v3(s * x * 0.017, -0.06, 1.0), Vec3::Z);
                        let up1 = unit(v3(s * end_x * 0.018, -0.13, 1.0), Vec3::Z);
                        let lift = 2.6 + 1.25 * row + 0.045 * len;
                        let mut line = Vec::with_capacity(6);
                        for k in 0..=5 {
                            let q = k as f32 / 5.0;
                            let up = unit(up0.lerp(up1, q), Vec3::Z);
                            let mut p = start.lerp(end, q);
                            p.x += s * 0.75 * (q * PI).sin();
                            p.y += 1.1 * (q * PI).sin();
                            p += up * (0.18 + lift * sm(0.0, 0.65, q)
                                + 1.65 * (q * PI).sin());
                            line.push((p * 0.001, up));
                        }
                        strip(m, &line, if far { 0.0085 } else { 0.0046 }, 7.0,
                            h.col * r.range(0.64, 0.93), r);
                    }
                }
            }
        }
    }

    /// Unit sphere coordinates for a scalp. Above the temples, equal area
    /// on the sphere is approximately equal area on the head. Below them,
    /// latitude becomes an arc length so the groom can continue to the nape.
    fn scalp_position(&self, dir: Vec3) -> (Vec3, Vec3, f32) {
        let y = if dir.y >= 0.0 {
            39.0 + 86.0 * dir.y
        } else {
            39.0 + 94.0 * dir.y.clamp(-1.0, 1.0).asin()
        };
        let a = dir.x.atan2(dir.z);
        let p = self.f.base(a, -y);
        let up = unit(v3(dir.x * 1.12, dir.y.max(-0.38), dir.z * 0.89), Vec3::Y);
        (p * 0.001, up, a)
    }

    fn tie(&self, side: f32) -> Option<Vec3> {
        match self.h.style {
            Style::Bun => Some(v3(0.0, 0.041, -0.115)),
            Style::Tail => Some(v3(0.0, 0.02, -0.115)),
            Style::Braid => Some(v3(0.0, 0.004, -0.11)),
            Style::Plaits => Some(v3(side * 0.078, -0.032, -0.048)),
            _ => None,
        }
    }

    fn scalp(&self, m: &mut Rigged, r: &mut Rng, far: bool) {
        let h = self.h;
        if h.style == Style::Bald {
            return;
        }
        // Only a narrow strip of the sphere contributes to the mohawk.
        let n = match h.style {
            Style::Mohawk => if far { 490 } else { 1760 },
            Style::Parted(_) if h.long > 0.21 && !far => 520,
            _ => if far { 195 } else { 696 },
        };
        let wide = if far { 0.025 } else if h.style == Style::Mohawk { 0.009 } else { 0.0119 };
        for i in 0..n {
            let y = 1.0 - 1.82 * (i as f32 + 0.5) / n as f32;
            let a = i as f32 * 2.399963 + self.seed;
            let rad = (1.0 - y * y).sqrt();
            let root_dir = v3(rad * a.sin(), y, rad * a.cos());
            let (root, normal, angle) = self.scalp_position(root_dir);
            let mask = h.cover(angle, root * 1000.0, true);
            if mask < 0.12 || !r.chance(mask)
                || h.hat.is_some_and(|height| root.y > height - 0.001)
            {
                continue;
            }
            let sign = if root.x < 0.0 { -1.0 } else { 1.0 };
            let phase = r.range(0.0, TAU);
            let jitter = v3(r.range(-1.0, 1.0), r.range(-0.45, 0.45), r.range(-1.0, 1.0));
            let mut line = Vec::with_capacity(17);
            // Upright locks expose their narrow roots in silhouette.
            // Start their taper under the skin so they are already full
            // width where they emerge from the shaved scalp.
            if h.style == Style::Mohawk {
                line.push((root - normal * 0.004, normal));
            }
            line.push((root - normal * 0.0006, normal));
            let depth = r.range(0.0036, 0.0075);
            let curl = h.curl * r.range(0.0015, 0.006);
            let near_front = sm(0.0, 0.06, root.z);
            let top = sm(0.004, 0.096, root.y);
            let hat = h.hat;

            if let Some(tie) = self.tie(sign) {
                let dest = unit(v3(tie.x / 0.078, (tie.y - 0.039) / 0.094, (tie.z + 0.012) / 0.098), Vec3::NEG_Z);
                let arc = root_dir.dot(dest).clamp(-0.9999, 0.9999).acos();
                let mut tangent = unit(dest - root_dir * root_dir.dot(dest), Vec3::Y);
                // Combing straight backwards from the forehead goes over
                // the crown, not diagonally down across the ears.
                if root.z > 0.025 && h.style != Style::Plaits {
                    tangent = unit(tangent + Vec3::Y * 0.82, tangent);
                    tangent = unit(tangent.reject_from(root_dir), tangent);
                }
                let steps = if far { 5 } else { ((arc * 5.2) as usize).clamp(5, 15) };
                let offset = jitter * 0.005;
                for j in 1..=steps {
                    let q = j as f32 / steps as f32;
                    let guide = root_dir * (arc * q).cos() + tangent * (arc * q).sin();
                    let d = unit(guide.lerp(dest, sm(0.28, 1.0, q)), dest);
                    let (p, up, _) = self.scalp_position(d);
                    let side = unit(d.cross(tangent), Vec3::X);
                    let lift = (depth + 0.003 * top + curl * (q * 12.0 + phase).sin())
                        * sm(0.0, 0.2, q);
                    let mut p = p + up * lift + side * (0.002 * h.mess * (phase + q * 7.0).sin());
                    p = p.lerp(tie + offset, sm(0.75, 1.0, q));
                    if h.style != Style::Plaits {
                        self.over_ear(&mut p);
                    } else {
                        self.cover_ear(&mut p);
                    }
                    if let Some(height) = hat {
                        p.y = p.y.min(height - 0.001);
                    }
                    line.push((p, up));
                }
            } else if h.style == Style::Mohawk || h.style == Style::Wild {
                let hawk = h.style == Style::Mohawk;
                let extent = if hawk {
                    h.long * (0.46 + 0.54 * top) * (1.0 - 0.35 * near_front)
                } else {
                    h.long * (0.32 + 0.32 * top)
                } * r.range(0.71, 1.08);
                let direction = if hawk {
                    unit(v3(-root.x * 9.0, 0.89, -0.48) + normal * 0.33 + jitter * 0.19 * h.mess, Vec3::Y)
                } else {
                    unit(normal * 0.68 + v3(0.15, 0.4, -0.67) + jitter * (0.18 + 0.29 * h.mess), normal)
                };
                let steps = if far { 3 } else { 6 };
                for j in 1..=steps {
                    let q = j as f32 / steps as f32;
                    let mut p = root + direction * (extent * q)
                        + normal * (0.006 * (PI * q).sin())
                        + Vec3::NEG_Y * (q * q * extent * if hawk { 0.12 } else { 0.28 });
                    p += jitter * (curl * (phase + 6.5 * q).sin() * q);
                    if let Some(height) = hat {
                        p.y = p.y.min(height - 0.002);
                    }
                    line.push((p, unit(normal + direction * 0.14, normal)));
                }
            } else {
                let crop = if h.long < 0.11 {
                    0.48 + 0.52 * sm(-0.033, 0.072, root.y)
                } else { 1.0 };
                let mut len = h.long * crop * r.range(0.81, 1.13);
                if h.style == Style::Short && root.z > 0.026 {
                    len = len.min(0.039);
                }
                let steps = if far { 5 } else { ((len / 0.015) as usize).clamp(4, 16) };
                let step = len / steps as f32;
                let mut d = root_dir;
                let mut free: Option<(Vec3, Vec3)> = None;
                let part_side = match h.style {
                    Style::Parted(x) => if root.x < x { -1.0 } else { 1.0 },
                    _ => sign,
                };
                let wave = r.range(-0.19, 0.19) * (0.35 + h.mess);
                let mut last_up = normal;
                for j in 1..=steps {
                    let q = j as f32 / steps as f32;
                    let (mut p, up) = if let Some((last, travel)) = free {
                        let mut dir = unit(travel.lerp(Vec3::NEG_Y, 0.32), Vec3::NEG_Y);
                        let mut p = last + dir * step;
                        // Hair falls over the shoulders rather than through the neck.
                        if p.y < -0.12 {
                            let shoulder = sm(-0.12, -0.22, p.y);
                            let out = unit(v3(p.x, 0.0, p.z + 0.025), Vec3::NEG_Z);
                            let need = 0.083 + shoulder * 0.075;
                            let dist = v3(p.x, 0.0, p.z + 0.025).length();
                            if dist < need {
                                p += out * (need - dist);
                                dir = unit(p - last, dir);
                            }
                        }
                        free = Some((p, dir));
                        (p, last_up)
                    } else {
                        let way = match h.style {
                            Style::Parted(_) => {
                                let sweep = if hat.is_some() {
                                    sm(0.38, 0.78, d.z)
                                } else {
                                    0.0
                                };
                                v3(
                                    part_side * (1.0 - 0.45 * q + 0.46 * sweep),
                                    -0.16 - 0.95 * q - 0.56 * (1.0 - d.y) + 0.61 * sweep,
                                    -0.25 - 0.45 * d.z.max(0.0) - 0.27 * sweep,
                                )
                            }
                            Style::Back => v3(d.x * 0.22, -0.15 - q * 0.65, -1.0),
                            Style::Ring => v3(0.0, -0.82, -0.78),
                            _ => d - v3(0.08, 0.94, -0.35),
                        };
                        let mut dir = unit(way.reject_from(d), Vec3::NEG_Y);
                        dir = unit((dir + jitter * (0.13 * h.mess)).reject_from(d), dir);
                        d = unit(d + dir * (step / 0.088), d);
                        let (p, up, _) = self.scalp_position(d);
                        if p.y < -0.006 && (p.z < 0.034 || p.x.abs() > 0.049) {
                            let travel = unit(v3(dir.x * 0.34, -1.0, dir.z * 0.35 + wave), Vec3::NEG_Y);
                            free = Some((p, travel));
                        }
                        last_up = up;
                        (p, up)
                    };
                    let over = sm(0.0, 0.18, q);
                    let volume = depth + 0.013 * h.lift * top
                        + 0.0025 * top * (PI * q).sin();
                    let ripple = curl * (phase + q * len * 115.0).sin();
                    let side = unit(Vec3::Y.cross(up), Vec3::X);
                    p += up * ((volume + ripple * 0.65) * over)
                        + side * ((ripple + wave * q * 0.018) * over);
                    match h.style {
                        Style::Parted(_) => self.cover_ear(&mut p),
                        Style::Back => self.over_ear(&mut p),
                        _ => {}
                    }
                    if let Some(height) = hat {
                        p.y = p.y.min(height - 0.0015);
                    }
                    line.push((p, up));
                }
            }
            // Colour belongs to the whole groom. Individual cards should
            // not be identifiable by a rectangle of a different colour.
            let col = h.col * r.range(0.96, 1.04) * (0.91 + depth * 4.0);
            strip(m, &line, wide * r.range(0.9, 1.1), 9.0, col, r);
        }
        if h.hat.is_none() && (h.tied() || matches!(h.style, Style::Back | Style::Parted(_))) {
            self.hairline(m, r, far);
        }
        if let (Some(height), Style::Parted(part)) = (h.hat, h.style) {
            self.fringe(m, r, far, height, part);
        }
        if h.style == Style::Plaits {
            self.side_sweep(m, r, far);
        }
        if h.tied() {
            self.tied_hair(m, r, far);
        }
    }

    /// A broad envelope over the pinna keeps loose locks from
    /// intersecting its outer rim.
    fn cover_ear(&self, p: &mut Vec3) {
        let ear_y = (p.y + 0.006) / 0.043;
        let ear_z = (p.z + 0.008) / 0.035;
        let ear = (1.0 - ear_y * ear_y - ear_z * ear_z).max(0.0);
        let outside = self.eye_width * 0.001 + 0.005 + 0.009 * ear.sqrt();
        let mask = sm(0.0, 0.22, ear) * sm(0.036, 0.063, p.x.abs());
        p.x = p.x.signum() * mix(p.x.abs(), p.x.abs().max(outside), mask);
    }

    /// Lift swept locks over the upper rim of the ear. The ends of
    /// the sideburns can stay low in front of it.
    fn over_ear(&self, p: &mut Vec3) {
        let ear = bell(p.z + 0.009, 0.022) * sm(0.042, 0.066, p.x.abs());
        let y = 0.032 + 0.005 * self.f.ears;
        p.y += (y - p.y).max(0.0) * sm(0.06, 0.74, ear);
    }

    /// Fine hairs at the leading edge. Sample more densely on the
    /// steep arc at the temple. Sweep back into the longer locks.
    fn hairline(&self, m: &mut Rigged, r: &mut Rng, far: bool) {
        let h = self.h;
        let n = if far { 28 } else { 98 };
        for s in [-1.0, 1.0] {
            for i in 0..n {
                let t = (i as f32 + r.f()) / n as f32;
                let a = s * (1.8 * t - 0.5 * t * t);
                let y = h.hairline(a) + r.range(-3.1, 3.3);
                let length = r.range(17.0, 39.0);
                let temple = sm(0.45, 1.2, a.abs());
                let sweep = match h.style {
                    Style::Parted(part) => (a - part * 11.0).signum() * 0.81,
                    Style::Plaits => s * (0.71 + 0.22 * temple),
                    _ => s * (0.26 + 0.46 * temple),
                } + r.range(-0.23, 0.23);
                let rise = match h.style {
                    Style::Plaits => 0.07 - 0.41 * temple,
                    Style::Parted(_) => 0.42 - 0.64 * temple,
                    _ => 0.91 - 0.26 * temple - 0.29 * sweep.abs(),
                };
                let lift = r.range(1.7, 4.7);
                let wisp = r.chance(0.43);
                let line = [0.0, 0.19, 0.45, 0.72, 1.0].map(|q| {
                    let angle = a + q * length * sweep / 77.0;
                    let bow = 2.5 * (q * PI).sin() * sweep;
                    let d = -(y + q * length * rise + bow).min(121.0);
                    let up = unit(v3(angle.sin() * 1.15, (-d - 39.0) / 78.0, angle.cos()), Vec3::Y);
                    let p = self.f.base(angle, d) + up * (-0.19 + lift * sm(0.0, 0.68, q));
                    let mut p = p * 0.001;
                    if matches!(h.style, Style::Parted(_) | Style::Plaits) {
                        self.cover_ear(&mut p);
                    } else {
                        self.over_ear(&mut p);
                    }
                    (p, up)
                });
                let width = if far { 0.011 } else if wisp { 0.0017 } else { 0.0043 };
                strip(m, &line, width, if wisp { 2.0 } else { 4.0 },
                    h.col * r.range(0.83, 1.11), r);
            }
        }
    }

    /// Shorter locks pressed flat under a hat. They break free at
    /// the temples instead of starting abruptly behind the ears.
    fn fringe(&self, m: &mut Rigged, r: &mut Rng, far: bool, height: f32, part: f32) {
        let n = if far { 7 } else { 22 };
        for s in [-1.0, 1.0] {
            for i in 0..n {
                let t = (i as f32 + r.range(0.1, 0.9)) / n as f32;
                let start = part * 11.0 + s * (0.02 + 0.91 * t);
                let run = 0.21 + r.range(0.11, 0.29);
                let depth = r.range(0.0018, 0.0048);
                let fall = r.range(0.009, 0.016) + 0.012 * t;
                let mut line = Vec::with_capacity(7);
                for j in 0..=6 {
                    let q = j as f32 / 6.0;
                    let a = start + s * run * q;
                    let y = height - 0.0015 - fall * q
                        - 0.009 * t * t * q * q;
                    let mut p = self.f.base(a, -1000.0 * y) * 0.001;
                    let up = unit(v3(a.sin(), 0.19, a.cos()), Vec3::Z);
                    p += up * (0.0004 + depth * sm(0.0, 0.5, q));
                    p.y = p.y.min(height - 0.001);
                    line.push((p, up));
                }
                strip(m, &line, if far { 0.018 } else { 0.009 },
                    9.0, self.h.col * r.range(0.91, 1.04), r);
            }
        }
    }

    /// The layer that passes from the temple across the ear into each
    /// plait. It is a continuous curved fan, following the ear envelope.
    fn side_sweep(&self, m: &mut Rigged, r: &mut Rng, far: bool) {
        let n = if far { 6 } else { 17 };
        let width = self.f.section(6.0).w * 0.001;
        for s in [-1.0, 1.0] {
            let tie = self.tie(s).unwrap_or(Vec3::ZERO);
            for i in 0..n {
                let t = (i as f32 + r.range(0.12, 0.88)) / n as f32;
                let start_angle = s * (0.77 + 0.65 * t);
                let start_height = 0.055 + 0.018 * t;
                let start = self.f.base(start_angle, -start_height * 1000.0) * 0.001;
                let low = -0.033 + 0.024 * t;
                let outer = width + r.range(0.010, 0.014);
                let controls = [
                    start,
                    v3(s * (width + 0.003), 0.034 + 0.013 * t, 0.037 - 0.031 * t),
                    v3(s * outer, 0.005 + 0.013 * t, 0.014 - 0.027 * t),
                    v3(s * (outer + 0.001), low * 0.52, -0.002 - 0.022 * t),
                    v3(s * (width + 0.01), low, -0.018 - 0.016 * t),
                    tie + v3(s * 0.002, 0.003 * (t - 0.5), 0.0),
                ];
                let path = crate::models::curve(&controls, if far { 2 } else { 3 });
                let line: Vec<_> = path.iter().map(|p| {
                    let up = unit(v3(s, 0.14, (p.z + 0.007) * 9.0), Vec3::X * s);
                    (*p, up)
                }).collect();
                strip(m, &line, if far { 0.021 } else { 0.0115 },
                    10.0, self.h.col * r.range(0.92, 1.045), r);
            }
        }
    }

    fn tied_hair(&self, m: &mut Rigged, r: &mut Rng, far: bool) {
        let h = self.h;
        let p = self.tie(1.0).unwrap_or(Vec3::ZERO);
        match h.style {
            Style::Bun => {
                let centre = p + v3(0.0, 0.012, -0.017);
                let n = if far { 17 } else { 62 };
                for i in 0..n {
                    let a = i as f32 * 2.399963;
                    let axis = unit(v3(a.sin() * 0.53, a.cos() * 0.53, 1.0), Vec3::Z);
                    let (u, v) = axis.any_orthonormal_pair();
                    let mut line = Vec::new();
                    let radius = r.range(0.028, 0.038);
                    for j in 0..=9 {
                        let t = j as f32 / 9.0;
                        let ang = a + t * 3.2;
                        let dir = u * ang.cos() + v * ang.sin();
                        let offset = dir * radius + axis * (0.013 * (t * PI).sin());
                        line.push((centre + offset, unit(offset, dir)));
                    }
                    strip(m, &line, if far { 0.026 } else { 0.014 }, 10.0, h.col * r.range(0.9, 1.07), r);
                }
            }
            Style::Tail => {
                for _ in 0..if far { 20 } else { 68 } {
                    let offset = v3(r.range(-0.014, 0.014), r.range(-0.008, 0.009), r.range(-0.01, 0.01));
                    let swing = r.range(-0.032, 0.032);
                    let length = h.long * r.range(0.83, 1.07);
                    let mut line = Vec::new();
                    for i in 0..=10 {
                        let t = i as f32 / 10.0;
                        let wave = (t * 12.0 + swing * 50.0).sin();
                        let q = p + offset * (1.0 + 0.45 * t)
                            + v3(swing * t + wave * h.curl * 0.006, -length * t,
                                -0.038 * sm(0.0, 0.26, t) - 0.025 * sm(0.45, 0.9, t));
                        let up = unit(v3(offset.x, 0.0, offset.z - 0.004), Vec3::NEG_Z);
                        line.push((q, up));
                    }
                    strip(m, &line, if far { 0.023 } else { 0.011 }, 9.0, h.col * r.range(0.88, 1.08), r);
                }
            }
            Style::Braid => {
                braid(m, h, r, &[
                    p, v3(0.012, -0.055, -0.105), v3(0.05, -0.117, -0.093),
                    v3(0.092, -0.16, -0.045), v3(0.107, -0.185, 0.046),
                    v3(0.096, -0.217, 0.115), v3(0.085, -0.195 - h.long * 0.51, 0.143),
                ], far);
            }
            Style::Plaits => {
                for s in [-1.0, 1.0] {
                    braid(m, h, r, &[
                        self.tie(s).unwrap_or(p), v3(s * 0.087, -0.082, -0.036),
                        v3(s * 0.099, -0.14, 0.001), v3(s * 0.107, -0.181, 0.068),
                        v3(s * 0.094, -0.219, 0.116), v3(s * 0.084, -0.205 - h.long * 0.48, 0.14),
                    ], far);
                }
            }
            _ => {}
        }
    }
}

fn braid(m: &mut Rigged, h: &Hair, r: &mut Rng, path: &[Vec3], far: bool) {
    let line = crate::models::curve(path, if far { 5 } else { 13 });
    let length: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    for bunch in 0..3 {
        for strand in 0..if far { 2 } else { 5 } {
            let mut along = 0.0;
            let mut pts = Vec::with_capacity(line.len());
            let mut last_side = Vec3::X;
            for (i, &p) in line.iter().enumerate() {
                if i > 0 {
                    along += p.distance(line[i - 1]);
                }
                let d = unit(line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)], Vec3::NEG_Y);
                let side = unit(last_side.reject_from(d), d.any_orthonormal_vector());
                last_side = side;
                let out = unit(side.cross(d), Vec3::Z);
                let a = along * 113.0 + bunch as f32 * TAU / 3.0;
                let thin = 1.0 - 0.59 * (along / length.max(0.001)).powi(3);
                let mid = p + (side * (a.sin() * 0.0092) + out * ((a * 2.0).sin() * 0.0052)) * thin;
                let turn = strand as f32 * if far { PI } else { TAU / 5.0 };
                let n = out * turn.cos() + side * turn.sin();
                pts.push((mid + n * 0.0068 * thin, n));
            }
            strip(m, &pts, if far { 0.019 } else { 0.0115 }, 8.0, h.col * r.range(0.86, 1.09), r);
        }
    }
}

// --------------------------------------------------------------------------- other creatures

/// Blind and burning eyes still fit the clay sockets of the dead.
/// Their UV bands are distinct from the living portrait lenses.
pub fn eye(m: &mut Rigged, o: Vec3, f: f32, s: f32, face: &Face, kind: f32) {
    let r = 0.0126 * f;
    let n = if m.detail > 1.5 { 6usize } else { 10usize };
    m.geo.mat = Mat::Eye;
    let k = m.geo.v.len() as u32;
    let gaze = Quat::from_rotation_y(s * -0.035);
    for j in 0..=n {
        for i in 0..=n {
            let a = (i as f32 / n as f32 - 0.5) * 2.7;
            let b = (j as f32 / n as f32 - 0.5) * 1.9;
            let normal = gaze * v3(a.sin() * b.cos(), b.sin(), a.cos() * b.cos());
            let bulge = 1.0 + 0.05 * (1.0 - (a * a + b * b) / 0.3).max(0.0);
            m.geo.vert(o + normal * (r * bulge), normal, Vec3::X, Vec2::new(a + 8.0 * kind, b), face.eye);
        }
    }
    let w = n as u32 + 1;
    for j in 0..n as u32 {
        for i in 0..n as u32 {
            let q = k + j * w + i;
            m.geo.idx.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
        }
    }
    for (top, line) in [(true, 0.4 + face.big * 0.07), (false, -0.34 - face.big * 0.03)] {
        let k = m.geo.v.len() as u32;
        m.geo.mat = Mat::Skin;
        for i in 0..=n {
            let a = (i as f32 / n as f32 - 0.5) * 2.6;
            let outer = a * s;
            let edge = line * (1.0 - (a / 1.3).powi(2)).max(0.0).powf(0.64)
                * (1.0 - 0.15 * outer * line.signum()) + 0.06 * face.slant * outer - 0.03;
            for j in 0..5 {
                let e = mix(edge, if top { 1.3 } else { -1.3 }, [0.0, 0.055, 0.28, 0.52, 1.0][j]);
                let normal = v3(a.sin() * e.cos(), e.sin(), a.cos() * e.cos());
                let radius = r * if top { [1.06, 1.15, 1.17, 1.09, 1.1] } else { [1.04, 1.11, 1.12, 1.1, 1.06] }[j];
                let shade = if top { [0.08, 0.45, 0.8, 0.5, 0.85] } else { [0.35, 0.8, 0.85, 0.8, 0.85] }[j];
                m.geo.vert(o + normal * radius, normal, Vec3::X, Vec2::ZERO, face.skin * shade * v3(1.0, 0.94, 0.94));
            }
        }
        for i in 0..n as u32 {
            for j in 0..4 {
                let q = k + i * 5 + j;
                m.geo.idx.extend(if top {
                    [q, q + 5, q + 1, q + 1, q + 5, q + 6]
                } else {
                    [q, q + 1, q + 5, q + 1, q + 6, q + 5]
                });
            }
        }
    }
}

/// Sparse surviving hair on a clay skull.
pub fn patchy(m: &mut Rigged, clay: &Clay, h: &Hair) {
    m.geo.mat = Mat::Hair;
    let r = &mut Rng::new(11);
    let far = m.detail > 1.5;
    let n = if far { 60 } else { 190 };
    for i in 0..n {
        let y = 1.0 - 1.4 * i as f32 / n as f32;
        let a = i as f32 * 2.39996;
        let rad = (1.0 - y * y).max(0.0).sqrt();
        let d = v3(a.cos() * rad, y, a.sin() * rad);
        let root = clay.drop(v3(0.0, 0.035, -0.012) + d * 0.3, -d);
        let angle = root.x.atan2(root.z + 0.012);
        if h.cover(angle, root * 1000.0, false) < 0.5 || noise3(root * 38.0) < 0.47 {
            continue;
        }
        let up = clay.slope(root);
        let flat = unit((root - v3(0.0, 0.12, -0.045)).reject_from(up), Vec3::NEG_Y);
        let mut dir = unit(flat + up * 0.22, flat);
        let length = h.long * r.range(0.4, 1.1);
        let mut p = root;
        let mut line = vec![(root - up * 0.001, up)];
        let steps = if far { 4 } else { 7 };
        let random = v3(r.range(-1.0, 1.0), 0.0, r.range(-1.0, 1.0)) * h.mess;
        for _ in 0..steps {
            dir = unit(dir + Vec3::NEG_Y * 0.31 + random * 0.08, Vec3::NEG_Y);
            p += dir * (length / steps as f32);
            let normal = clay.slope(p);
            let dist = clay.dist(p);
            if dist < 0.003 {
                p += normal * (0.003 - dist);
            }
            line.push((p, normal));
        }
        strip(m, &line, if far { 0.018 } else { 0.01 }, -8.0, h.col * r.range(0.65, 1.2), r);
    }
}

/// Fur cards are also used by clothes and four-legged creatures.
pub fn tuft(m: &mut Rigged, p: Vec3, dir: Vec3, long: f32, wide: f32, col: Vec3, bone: u8, r: &mut Rng) {
    let from = m.geo.v.len();
    let up = dir.any_orthonormal_vector();
    let up = Quat::from_axis_angle(dir, r.range(0.0, 3.1)) * up;
    ribbon(m, &[
        (p - EYES, up),
        (p + dir * long * 0.5 - EYES, up),
        (p + dir * long - Vec3::Y * long * 0.12 - EYES, up),
    ], wide, 7.0, col, r, false);
    m.geo.v[from..].iter_mut().for_each(|v| v.nor = snorm(dir));
    m.bone[from..].iter_mut().for_each(|b| *b = [bone, 0, 0, 0]);
}
