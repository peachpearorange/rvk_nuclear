//! Heads: faces shaped by sliders, eyes, and hair, brows and beards made of strips of strands.
use crate::city::Rng;
use crate::geo::*;
use crate::gfx::Rigged;
use crate::prelude::*;
use crate::sculpt::*;

const fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
/// Where the point between the eyes is on a standing body. The skin in world.wgsl knows it too.
pub const EYES: Vec3 = v3(0.0, 1.652, 0.008);
pub const PALE: Vec3 = v3(0.52, 0.34, 0.25);
// Bones of anyone on two legs.
const CHEST: u8 = 1;
const HEAD: u8 = 2;

/// A face. Sliders go from -1 to 1 with 0 in the middle, `old` and `stubble` from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub skin: Vec3,
    pub eye: Vec3,
    pub wide: f32,
    pub long: f32,
    pub jaw: f32,
    pub chin: f32,
    /// Cheekbones, and flesh on the cheeks.
    pub cheek: f32,
    pub full: f32,
    pub brow: f32,
    pub nose: f32,
    pub nostril: f32,
    /// A bump on the bridge of the nose, or a dip.
    pub hump: f32,
    pub lips: f32,
    pub mouth: f32,
    pub apart: f32,
    pub big: f32,
    /// Outer corners of the eyes up or down.
    pub slant: f32,
    pub ears: f32,
    pub old: f32,
    pub stubble: f32,
}
impl Face {
    pub const fn new(skin: Vec3, eye: Vec3) -> Face {
        Face { skin, eye, wide: 0.0, long: 0.0, jaw: 0.0, chin: 0.0, cheek: 0.0, full: 0.0, brow: 0.0, nose: 0.0, nostril: 0.0, hump: 0.0, lips: 0.0, mouth: 0.0, apart: 0.0, big: 0.0, slant: 0.0, ears: 0.0, old: 0.0, stubble: 0.0 }
    }
    /// Lower parts move down in a long face.
    fn low(&self, y: f32) -> f32 {
        y * (1.0 + 0.08 * self.long)
    }
    /// The head without its eyes. They sit at the origin and look along +z.
    pub fn clay(&self) -> Clay {
        let f = self;
        let y = |v: f32| f.low(v);
        let w = 1.0 + 0.055 * f.wide;
        let mut c = Clay::new(f.skin);
        c.k = 0.03;
        c.ball([0.0, 0.045, -0.012], [0.074 * w, 0.08, 0.094]);
        c.ball([0.0, 0.04, 0.03], [0.06 * w, 0.05, 0.053]);
        c.ball([0.0, y(-0.032), 0.028], [0.053 * w + f.jaw * 0.003, 0.066 * (1.0 + 0.08 * f.long), 0.054]);
        c.cap([0.0, -0.06, -0.012], [0.0, -0.2, -0.03], 0.051 + f.jaw * 0.005, 0.061 + f.jaw * 0.006).k(0.03);
        for s in [-1.0, 1.0] {
            // Jaw, then cheekbone, then the flesh between them.
            c.cap([s * (0.051 * w + f.jaw * 0.006), y(-0.047), 0.002], [s * (0.017 + f.jaw * 0.006), y(-0.092), 0.058 + f.chin * 0.002], 0.0175 + f.jaw * 0.0015, 0.0145).k(0.028);
            c.ball([s * (0.043 * w + f.cheek * 0.002), -0.02, 0.05 + f.cheek * 0.002], [0.0215 + f.cheek * 0.002, 0.014, 0.021 + f.cheek * 0.002]).k(0.026);
            c.ball([s * 0.03, y(-0.047), 0.049], [0.0235 + f.full * 0.0055, 0.031 + f.full * 0.004, 0.0275 + f.full * 0.0035]).k(0.03);
            if f.full < -0.2 {
                // Hollow below the cheekbone.
                c.ball([s * 0.056, y(-0.047), 0.058], [0.012, 0.02, 0.018]).cut().k(0.03);
            }
            if f.old > 0.3 {
                // Folds from the nose to the corners of the mouth.
                c.cap([s * 0.0205, -0.033, 0.096], [s * 0.031, y(-0.062), 0.0885], 0.0012 + 0.0012 * f.old, 0.0016 + 0.0014 * f.old).cut().k(0.008);
            }
            let ex = 0.031 + f.apart * 0.0022;
            c.cap([s * 0.047, 0.0175 - f.slant * 0.001, 0.066 + f.brow * 0.002], [s * 0.014, 0.018, 0.0805 + f.brow * 0.003], 0.0085 + f.brow * 0.0025, 0.0085 + f.brow * 0.0025).k(0.018);
            c.ball([s * ex, -0.001, 0.0965], [0.0175, 0.0115, 0.0185]).cut().k(0.008);
            // Bags under the eyes.
            c.cap([s * (ex - 0.009), -0.0125, 0.0835], [s * (ex + 0.009), -0.012, 0.079], 0.0025 + 0.0016 * f.old, 0.0022 + 0.0014 * f.old).k(0.007);
            // Ears: a shell with a rim, and a lobe.
            let e = 1.0 + 0.16 * f.ears;
            let x = 0.075 * w;
            c.ball([s * (x + 0.002), -0.006, -0.012], [0.0075, 0.03 * e, 0.0185 * e]).k(0.007);
            c.cap([s * (x + 0.004 + 0.003 * f.ears.max(0.0)), 0.018 * e, -0.004], [s * (x + 0.008 + 0.005 * f.ears.max(0.0)), 0.006, -0.027 * e], 0.0035, 0.003).k(0.005);
            c.ball([s * (x + 0.0105), -0.003, -0.009], [0.0065, 0.017 * e, 0.0105 * e]).cut().k(0.005);
            c.ball([s * (x - 0.002), -0.031 * e, -0.006], [0.0055, 0.0075, 0.0065]).k(0.005);
        }
        c.ball([0.0, y(-0.095) - f.chin * 0.001, 0.064 + f.chin * 0.0035], [0.0185 + f.jaw * 0.005, 0.015 + f.chin * 0.002, 0.0165]).k(0.022);
        let (nz, ny) = (0.1015 + f.nose * 0.006, -0.03 - f.nose * 0.003);
        c.cap([0.0, 0.009, 0.0825 + f.hump * 0.001], [0.0, ny, nz], 0.0066, 0.0085 + f.nostril * 0.0018).k(0.012);
        if f.hump > 0.0 {
            c.ball([0.0, -0.009, 0.0925 + f.nose * 0.003], [0.0056, 0.009, 0.0045 + f.hump * 0.0035]).k(0.008);
        } else {
            c.ball([0.0, -0.01, 0.107 + f.nose * 0.003], [0.01, 0.011, 0.0055 - f.hump * 0.002]).cut().k(0.012);
        }
        for s in [-1.0, 1.0] {
            c.ball([s * (0.0102 + f.nostril * 0.0024), ny - 0.0045, nz - 0.0095], [0.0062 + f.nostril * 0.0012, 0.0062, 0.0088]).k(0.006);
            c.ball([s * (0.0064 + f.nostril * 0.0012), ny - 0.0115, nz - 0.001], [0.0028 + f.nostril * 0.0004, 0.0026, 0.0042]).cut().k(0.003).col(f.skin * 0.25);
        }
        c.ball([0.0, y(-0.062), 0.063], [0.034, 0.023, 0.026]).k(0.022);
        let lip = f.skin * v3(0.88, 0.64, 0.6);
        let (wide, full) = (1.0 + 0.14 * f.mouth, 1.0 + 0.32 * f.lips - 0.2 * f.old);
        for s in [-1.0, 1.0] {
            // A bow above, one full curve below, and the line between them.
            c.cap([s * 0.0262 * wide, y(-0.0618), 0.0795], [s * 0.0045, y(-0.0612) + 0.0034 * full, 0.0892], 0.0014, 0.0034 * full).k(0.005).col(lip);
            c.cap([s * 0.0235 * wide, y(-0.0638), 0.0797], [0.0, y(-0.0634) - 0.004 * full, 0.0882], 0.0014, 0.0045 * full).k(0.005).col(lip);
        }
        for s in [-1.0, 1.0] {
            c.cap([s * 0.0265 * wide, y(-0.0632), 0.0845], [s * 0.014, y(-0.0619), 0.0905], 0.0006, 0.0008).cut().k(0.0022).col(f.skin * 0.3);
            c.cap([s * 0.014, y(-0.0619), 0.0905], [0.0, y(-0.0624), 0.0932], 0.0008, 0.0008).cut().k(0.0022).col(f.skin * 0.2);
        }
        c
    }
    fn eye_at(&self, s: f32) -> Vec3 {
        v3(s * (0.031 + self.apart * 0.0022), -0.001, 0.0735)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Bald,
    /// Cropped or longer, growing out from the crown.
    Short,
    /// Combed to both sides of a parting this far from the middle.
    Parted(f32),
    /// Combed back.
    Back,
    /// Straight out, every way at once.
    Wild,
    /// Shaved at the sides.
    Mohawk,
    /// A ring round a bald head.
    Ring,
    // drawn to the back of the head
    Bun,
    Tail,
    Braid,
    /// Two braids.
    Plaits,
}
/// Hair, brows and beard.
#[derive(Clone, Copy, Debug)]
pub struct Hair {
    pub col: Vec3,
    pub style: Style,
    /// Metres.
    pub long: f32,
    /// How far it stands out at the root, how it curls, and how unkempt it is: 0 to 1.
    pub lift: f32,
    pub curl: f32,
    pub mess: f32,
    /// How far the hairline has drawn back, 0 to 1.
    pub thin: f32,
    /// Metres; 0 for none.
    pub beard: f32,
    pub lip: f32,
    /// Lower edge of what is worn on the head: no hair above it.
    pub hat: Option<f32>,
}
impl Hair {
    pub const fn new(col: Vec3, style: Style, long: f32) -> Hair {
        Hair { col, style, long, lift: 0.15, curl: 0.0, mess: 0.2, thin: 0.0, beard: 0.0, lip: 0.0, hat: None }
    }
    /// Does the scalp grow hair here? `q` is from between the eyes.
    fn grows(&self, q: Vec3) -> bool {
        // Hairline: turn from straight ahead, and height.
        let a = q.x.abs().atan2(q.z + 0.012);
        const LINE: [(f32, f32); 8] = [(0.0, 0.072), (0.55, 0.066), (0.9, 0.038), (1.15, 0.022), (1.35, -0.005), (1.75, 0.0), (2.2, -0.045), (3.2, -0.066)];
        let i = LINE.iter().rposition(|l| l.0 <= a).unwrap_or(0).min(LINE.len() - 2);
        let (l, h) = (LINE[i], LINE[i + 1]);
        let line = l.1 + (h.1 - l.1) * ((a - l.0) / (h.0 - l.0)).min(1.0) + self.thin * 0.035 * (1.0 - (a - 0.55).abs() / 0.7).max(0.35 * (1.0 - a)).max(0.0);
        let ear = (1.3..1.95).contains(&a) && q.y < 0.022;
        q.y > line && !ear && self.hat.is_none_or(|h| q.y < h) && match self.style {
            Style::Bald => false,
            Style::Mohawk => q.x.abs() < 0.021,
            Style::Ring => q.y < 0.05,
            _ => true,
        }
    }
    /// Is this where a beard grows?
    fn bearded(&self, q: Vec3, face: &Face) -> bool {
        let a = q.x.abs().atan2(q.z + 0.012);
        let y = q.y / (1.0 + 0.08 * face.long);
        let cheek = if a > 1.0 { -0.012 - (1.35 - a) * 0.09 } else { -0.043 - (1.0 - a) * 0.012 };
        let mouth = q.x.abs() < 0.029 && (-0.0745..-0.05).contains(&y);
        (y < cheek && y > -0.125 && a < 1.42 && !mouth && q.z > -0.005 && self.beard > 0.0) || (self.lip > 0.0 && q.x.abs() < 0.031 && (-0.0545..-0.0455).contains(&y) && q.z > 0.05)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub face: Face,
    pub hair: Hair,
}
/// Everybody's face is dealt from their number. The sliders seldom reach their ends.
pub fn dealt(n: u64, woman: bool) -> Look {
    let mut r = Rng::new(n * 7919 + 77);
    let mut s = |mid: f32, spread: f32| (mid + spread * (r.f() + r.f() + r.f() - 1.5) * 1.15).clamp(-1.2, 1.2);
    let sex = if woman { -1.0 } else { 1.0 };
    let mut face = Face {
        wide: s(0.1 * sex, 1.0), long: s(0.15 * sex, 1.0), jaw: s(0.45 * sex, 0.8), chin: s(0.25 * sex, 1.0), cheek: s(0.0, 1.1), full: s(0.0, 1.2), brow: s(0.5 * sex, 0.6),
        nose: s(0.1 * sex, 1.1), nostril: s(0.1 * sex, 1.0), hump: s(0.0, 1.2), lips: s(-0.25 * sex, 1.0), mouth: s(0.0, 1.0), apart: s(0.0, 1.0), big: s(-0.3 * sex, 0.8), slant: s(0.0, 1.0), ears: s(0.1 * sex, 1.0),
        ..Face::new(PALE, Vec3::ZERO)
    };
    // Most are pale; some are not.
    let dark = if r.chance(0.25) { r.range(0.35, 1.0) } else { 0.0 };
    face.skin = PALE.lerp(v3(0.13, 0.068, 0.042), dark) * v3(1.0, r.range(0.84, 0.95), r.range(0.8, 0.95));
    face.old = r.f() * r.f() * 1.1;
    face.eye = if dark > 0.0 { v3(0.09, 0.045, 0.02) } else { *r.pick(&[v3(0.1, 0.2, 0.32), v3(0.13, 0.2, 0.22), v3(0.1, 0.17, 0.08), v3(0.16, 0.1, 0.035), v3(0.18, 0.23, 0.27)]) };
    let col = if face.old > 0.6 { Vec3::splat(r.range(0.22, 0.45)) * v3(1.0, 0.97, 0.9) } else if dark > 0.0 { v3(0.018, 0.014, 0.012) } else { *r.pick(&[v3(0.34, 0.23, 0.1), v3(0.2, 0.12, 0.05), v3(0.09, 0.05, 0.025), v3(0.26, 0.085, 0.025), v3(0.03, 0.022, 0.018), v3(0.42, 0.33, 0.18)]) };
    use Style::*;
    let part = r.range(0.008, 0.03) * if r.chance(0.5) { 1.0 } else { -1.0 };
    let (style, long) = if woman {
        [(Parted(part), 0.3), (Bun, 0.1), (Parted(0.0), 0.17), (Tail, 0.26), (Braid, 0.3), (Short, 0.07), (Plaits, 0.26), (Back, 0.2), (Wild, 0.12), (Mohawk, 0.07)][(n % 10) as usize]
    } else {
        [(Short, 0.035), (Parted(part), 0.08), (Bald, 0.0), (Back, 0.13), (Wild, 0.09), (Ring, 0.035), (Mohawk, 0.09), (Short, 0.014), (Parted(part), 0.2), (Tail, 0.2)][(n % 10) as usize]
    };
    let mut hair = Hair { lift: r.range(0.05, 0.4), curl: if r.chance(0.4) { r.range(0.3, 1.0) } else { 0.0 }, mess: r.range(0.1, 0.6), thin: if woman { 0.0 } else { face.old * r.f() + r.range(0.0, 0.3) }, ..Hair::new(col, style, long) };
    if !woman {
        face.stubble = r.f();
        match r.u() % 4 {
            0 => (hair.beard, hair.lip) = (r.range(0.02, 0.1), 0.014),
            1 => (hair.beard, hair.lip) = (0.008, 0.008),
            2 => hair.lip = 0.02,
            _ => {}
        }
    }
    Look { face, hair }
}

/// Skin, eyes and hair. The hair goes into `open`.
pub fn head(m: &mut Rigged, open: &mut Rigged, look: &Look) {
    let (f, h) = (look.face, look.hair);
    let clay = f.clay();
    let from = m.geo.v.len();
    clay.clone().placed(1.0, EYES, HEAD).mesh(m, 0.0032, Mat::Skin, &|p, c| {
        let q = p - EYES;
        // Ruddy nose, cheeks and ears.
        let x = q.x.abs();
        let red = (1.0 - q.distance(v3(0.0, -0.03, 0.1)) / 0.045).max(0.0) + (1.0 - v3(x, q.y, q.z).distance(v3(0.042, -0.03, 0.068)) / 0.032).max(0.0) * 0.8 + (1.0 - v3(x, q.y, q.z).distance(v3(0.085, 0.0, -0.01)) / 0.035).max(0.0) * 0.8;
        let mut c = c * v3(1.0 + 0.1 * red, 1.0 - 0.16 * red, 1.0 - 0.18 * red) * (0.93 + 0.14 * noise3(q * 42.0));
        // Tired eyes.
        c *= Vec3::ONE - v3(0.3, 0.36, 0.3) * (0.6 + 0.4 * f.old) * (1.0 - v3(x, q.y, 0.0).distance(v3(0.031, -0.006, 0.0)) / 0.021).clamp(0.0, 1.0);
        let shaved = h.style == Style::Mohawk && Hair { style: Style::Short, ..h }.grows(q);
        // Roots colour the skin, less towards the edge.
        let roots = [v3(0.0, 0.0, 0.0), v3(0.004, 0.003, 0.0), v3(-0.004, 0.003, 0.0), v3(0.0, -0.005, 0.0), v3(0.0, -0.002, 0.005)].iter().filter(|o| h.grows(q + **o) || h.bearded(q + **o, &f)).count() as f32 / 5.0;
        c.lerp(h.col * 0.7, (roots * 0.9f32).max(if shaved { 0.3 } else { 0.0 }))
    });
    m.geo.v[from..].iter_mut().for_each(|v| v.uv = [10.0 + f.stubble, f.old]);
    for s in [-1.0, 1.0] {
        eye(m, EYES + f.eye_at(s), 1.0, s, &f, 0.0);
    }
    m.bind(HEAD);
    comb(open, &clay, &f, &h);
}

/// Ball and lids. `kind` is 0 for the living, 1 for the blind and 2 for burning ones.
pub fn eye(m: &mut Rigged, o: Vec3, f: f32, s: f32, face: &Face, kind: f32) {
    let r = 0.0126 * f;
    // The part that shows, with places on it measured from the pupil in half turns, so the shader can draw it sharp.
    m.geo.mat = Mat::Eye;
    const N: usize = 8;
    let k = m.geo.v.len() as u32;
    let gaze = Quat::from_rotation_y(s * -0.05);
    for j in 0..=N {
        for i in 0..=N {
            let (a, b) = ((i as f32 / N as f32 - 0.5) * 2.7, (j as f32 / N as f32 - 0.5) * 1.9);
            let n = gaze * v3(a.sin() * b.cos(), b.sin(), a.cos() * b.cos());
            // The cornea bulges.
            let bulge = 1.0 + 0.05 * (1.0 - (a * a + b * b) / 0.3).max(0.0);
            m.geo.vert(o + n * r * bulge, n, Vec3::X, Vec2::new(a + 8.0 * kind, b), face.eye);
        }
    }
    let w = N as u32 + 1;
    for q in (0..N as u32).flat_map(|j| (0..N as u32).map(move |i| k + j * w + i)) {
        m.geo.idx.extend([q, q + 1, q + w, q + 1, q + w + 1, q + w]);
    }
    // Lids: two shells over the ball, dark along the lashes, with a fold above.
    for (top, line) in [(true, (0.33 + face.big * 0.07) * if kind == 0.0 { 1.0 - 0.18 * face.old } else { 1.2 }), (false, -0.31 - face.big * 0.03)] {
        const N: usize = 12;
        let k = m.geo.v.len() as u32;
        m.geo.mat = Mat::Skin;
        for i in 0..=N {
            let a = (i as f32 / N as f32 - 0.5) * 2.6;
            let out = a * s;
            // Highest towards the nose above, lowest towards the ear below; the outer corner as the slider says.
            let edge = line * (1.0 - (a / 1.3).powi(2)).max(0.0).powf(0.6) * (1.0 - 0.14 * out * line.signum()) + 0.06 * face.slant * out - 0.03;
            for j in 0..5 {
                let e = edge + (if top { 1.3 } else { -1.3 } - edge) * [0.0, 0.05, 0.28, 0.5, 1.0][j];
                let n = v3(a.sin() * e.cos(), e.sin(), a.cos() * e.cos());
                let r = r * if top { [1.06, 1.15, 1.17, 1.09, 1.1] } else { [1.04, 1.11, 1.12, 1.1, 1.06] }[j];
                let shade = if top { [0.05, 0.45, 0.8, 0.5, 0.85] } else { [0.35, 0.8, 0.85, 0.8, 0.85] }[j];
                m.geo.vert(o + n * r, n, Vec3::X, Vec2::ZERO, face.skin * shade * v3(1.0, 0.94, 0.94));
            }
        }
        for i in 0..N as u32 {
            for j in 0..4 {
                let q = k + i * 5 + j;
                m.geo.idx.extend(if top { [q, q + 5, q + 1, q + 1, q + 5, q + 6] } else { [q, q + 1, q + 5, q + 1, q + 6, q + 5] });
            }
        }
    }
}

/// Hair in tufts, with bare skin between them.
pub fn patchy(m: &mut Rigged, clay: &Clay, h: &Hair) {
    m.geo.mat = Mat::Hair;
    let r = &mut Rng::new(11);
    let far = m.detail > 1.5;
    for i in 0..if far { 60 } else { 190 } {
        let y = 1.0 - 1.4 * i as f32 / if far { 60.0 } else { 190.0 };
        let a = i as f32 * 2.39996;
        let d = v3(a.cos() * (1.0 - y * y).max(0.0).sqrt(), y, a.sin() * (1.0 - y * y).max(0.0).sqrt());
        let root = clay.drop(v3(0.0, 0.035, -0.012) + d * 0.3, -d);
        if !h.grows(root) || noise3(root * 38.0) < 0.47 {
            continue;
        }
        let up = clay.slope(root);
        let flat = (root - v3(0.0, 0.12, -0.045)).reject_from(up).normalize_or(Vec3::NEG_Y);
        lock(m, clay, h.col, &Lock { root, dir: (flat + up * 0.2).normalize(), long: h.long * r.range(0.4, 1.1), wide: if far { 0.018 } else { 0.01 }, n: 8.0, fall: 0.6, curl: 0.1, mess: h.mess, off: 0.003, to: None, steps: 6 }, r);
    }
}

/// How one strip of hair grows.
struct Lock {
    root: Vec3,
    dir: Vec3,
    long: f32,
    /// Width in metres and number of strands.
    wide: f32,
    n: f32,
    /// Pull of the ground, 0 to 1.
    fall: f32,
    curl: f32,
    mess: f32,
    /// How far it keeps from the skin.
    off: f32,
    /// Drawn towards this point.
    to: Option<Vec3>,
    steps: usize,
}
/// Grow all the hair on this head.
fn comb(m: &mut Rigged, clay: &Clay, f: &Face, h: &Hair) {
    m.geo.mat = Mat::Hair;
    let far = m.detail > 1.5;
    let r = &mut Rng::new((h.long * 1e4) as u64 + (f.jaw.abs() * 1e4) as u64);
    // Strands lie on the head, the neck and the shoulders.
    let mut body = clay.clone();
    body.cap([-0.13, -0.235, -0.022], [0.13, -0.235, -0.022], 0.085, 0.085).k(0.05);
    body.cap([0.0, -0.3, -0.02], [0.0, -0.5, -0.01], 0.15, 0.16).k(0.05);
    let mid = v3(0.0, 0.035, -0.012);
    let gather = matches!(h.style, Style::Bun | Style::Tail | Style::Braid).then_some(if h.style == Style::Bun { v3(0.0, 0.06, -0.112) } else { v3(0.0, 0.02, -0.112) });
    let more = if far { 0.3 } else { 1.0 };
    let wide = if far { 2.1 } else { 1.0 };
    if h.style != Style::Bald {
        let n = (h.long / 0.05).clamp(0.75, 1.0) * 760.0 * more;
        for i in 0..n as usize {
            let y = 1.0 - 1.45 * (i as f32 + 0.5) / n;
            let a = i as f32 * 2.39996;
            let d = v3(a.cos() * (1.0 - y * y).max(0.0).sqrt(), y, a.sin() * (1.0 - y * y).max(0.0).sqrt());
            let root = clay.drop(mid + d * 0.3, -d);
            if !h.grows(root) {
                continue;
            }
            let up = clay.slope(root);
            let crown = v3(0.0, 0.12, -0.045);
            let way = match h.style {
                Style::Parted(x) => v3((root.x - x).signum(), 0.0, -0.35),
                Style::Back => v3(root.x * 3.0, 0.1, -1.0),
                Style::Mohawk => v3(0.0, 0.6, -0.4),
                Style::Plaits => v3(root.x.signum(), -0.7, -0.5),
                _ => root - crown,
            };
            let to = gather.or((h.style == Style::Plaits).then_some(v3(root.x.signum() * 0.078, -0.03, -0.045)));
            let way = if let (Some(t), false) = (to, h.style == Style::Plaits) { t - root } else { way };
            let flat = way.reject_from(up).normalize_or(Vec3::NEG_Y);
            let lift = match h.style {
                Style::Wild => 1.0,
                Style::Mohawk => 1.4,
                _ if gather.is_some() => 0.03,
                _ => h.lift * (1.3 - 4.0 * h.long).max(0.25),
            };
            let to = to.map(|t| t + v3(r.range(-0.012, 0.012), r.range(-0.012, 0.012), 0.0));
            let any = v3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
            // Short in the neck and at the temples, unless it is worn long.
            let crop = if h.long < 0.1 { 0.45 + 0.55 * ((root.y + 0.04) / 0.1).clamp(0.0, 1.0) } else { 1.0 };
            let crop = if h.style == Style::Short && root.z > 0.03 { crop.min(0.042 / h.long) } else { crop };
            lock(m, &body, h.col, &Lock {
                root,
                dir: (flat * (1.0 - lift * 0.6) + up * (lift + 0.12) + any * h.mess * 0.4).normalize(),
                long: to.map_or(h.long * crop * if h.style == Style::Mohawk { 1.0 - 4.0 * root.z.max(0.0) } else { 1.0 }, |t| t.distance(root) * 1.5),
                wide: 0.0125 * wide,
                n: 9.0,
                fall: if matches!(h.style, Style::Wild | Style::Mohawk) { 0.05 } else { 0.55 },
                curl: h.curl,
                mess: h.mess,
                off: 0.002 + 0.006 * r.f() + (h.long * 0.03).min(0.006),
                to,
                steps: if far { 4 } else { ((if to.is_some() { 0.2 } else { h.long } / 0.022) as usize).clamp(4, 11) },
            }, r);
        }
    }
    // What hangs from where it is tied.
    match (h.style, gather) {
        (Style::Bun, Some(p)) => {
            for i in 0..(70.0 * more) as usize {
                let axis = v3(r.range(-0.6, 0.6), r.range(-0.6, 0.6), r.range(-1.0, 1.0)).normalize();
                let (u, v) = axis.any_orthonormal_pair();
                let (a0, size) = (i as f32 * 2.4, r.range(0.03, 0.036));
                let line: Vec<(Vec3, Vec3)> = (0..=6).map(|k| a0 + k as f32 * 0.35).map(|a| u * a.cos() + v * a.sin()).map(|n| (p + v3(0.0, 0.012, -0.016) + n * size, n)).collect();
                strip(m, &line, 0.012 * wide, 8.0, h.col * r.range(0.6, 1.2), r);
            }
        }
        (Style::Tail, Some(p)) => {
            for _ in 0..(80.0 * more) as usize {
                let out = v3(r.range(-0.35, 0.35), r.range(-0.2, 0.3), -1.0).normalize();
                lock(m, &body, h.col, &Lock { root: p + v3(r.range(-0.012, 0.012), r.range(-0.01, 0.01), 0.0), dir: out, long: h.long * r.range(0.8, 1.05), wide: 0.012 * wide, n: 8.0, fall: 0.55, curl: h.curl, mess: h.mess * 0.6, off: 0.012, to: None, steps: if far { 5 } else { 9 } }, r);
            }
        }
        (Style::Braid, Some(p)) => braid(m, h, r, &[p, p + v3(0.01, -0.05, -0.012), v3(0.045, -0.13, -0.09), v3(0.095, -0.17, -0.02), v3(0.1, -0.2, 0.06), v3(0.09, -0.2 - h.long * 0.55, 0.125)], more),
        (Style::Plaits, _) => {
            for s in [-1.0, 1.0] {
                braid(m, h, r, &[v3(s * 0.078, -0.03, -0.045), v3(s * 0.09, -0.08, -0.035), v3(s * 0.1, -0.15, 0.01), v3(s * 0.095, -0.2, 0.06), v3(s * 0.085, -0.2 - h.long * 0.5, 0.125)], more);
            }
        }
        _ => {}
    }
    // Brows: short hairs that lean outwards.
    let dark = if h.col.x > 0.2 { h.col * 0.55 } else { h.col * 0.9 };
    for s in [-1.0, 1.0] {
        for i in 0..if far { 5 } else { 17 } {
            let t = (i as f32 + 0.5) / if far { 5.0 } else { 17.0 };
            let (x, y) = (0.0125 + 0.036 * t + f.apart * 0.001, 0.0195 + 0.0062 * (t * 2.35).sin() + f.slant * 0.002 * t + f.brow * -0.0012);
            let root = clay.drop(v3(s * x, y + r.range(-0.0016, 0.0012), 0.2), Vec3::NEG_Z);
            let up = clay.slope(root);
            let dir = v3(s * (0.35 + 0.65 * t), 0.75 - 1.15 * t, 0.0).reject_from(up).normalize();
            let line: Vec<(Vec3, Vec3)> = [0.0, 0.5, 1.0].map(|k| (root - dir * 0.002 + dir * 0.0095 * k + up * (0.0006 + 0.0012 * k * (1.0 + f.old)), up)).into();
            strip(m, &line, 0.0058 * wide * (1.15 - 0.5 * t), 7.0, dark, r);
        }
    }
    if h.beard > 0.0 || h.lip > 0.0 {
        let n = 420.0 * more;
        let mid = v3(0.0, f.low(-0.06), 0.015);
        for i in 0..n as usize {
            let y = 0.75 - 1.7 * (i as f32 + 0.5) / n;
            let a = i as f32 * 2.39996;
            let d = v3(a.cos() * (1.0 - y * y).max(0.0).sqrt(), y, a.sin() * (1.0 - y * y).max(0.0).sqrt());
            if d.z < -0.35 {
                continue;
            }
            let root = clay.drop(mid + d * 0.25, -d);
            if !h.bearded(root, f) {
                continue;
            }
            let up = clay.slope(root);
            let lip = root.y > f.low(-0.056) && root.x.abs() < 0.032;
            let way = if lip { v3(root.x.signum() * 0.9, -0.45, 0.0) } else { v3(root.x * 2.0, -1.0, 0.1) }.reject_from(up).normalize_or(Vec3::NEG_Y);
            // Longest at the chin.
            let long = if lip { h.lip } else { h.beard * (0.35 + 0.65 * (1.0 - (root.y - f.low(-0.1)).abs() / 0.08).clamp(0.0, 1.0)) + 0.004 };
            lock(m, &body, h.col * 0.9, &Lock { root, dir: (way + up * 0.45 + v3(r.range(-1.0, 1.0), 0.0, r.range(-1.0, 1.0)) * 0.25).normalize(), long, wide: 0.0085 * wide, n: 7.0, fall: 0.35, curl: h.curl.max(0.25), mess: 0.35, off: 0.001 + 0.003 * r.f(), to: None, steps: if long < 0.03 || far { 3 } else { 6 } }, r);
        }
    }
}
fn lock(m: &mut Rigged, body: &Clay, col: Vec3, l: &Lock, r: &mut Rng) {
    let step = l.long * r.range(0.8, 1.1) / l.steps as f32;
    let (mut p, mut dir) = (l.root, l.dir);
    let mut line = vec![(p - body.slope(p) * 0.0015, body.slope(p))];
    let (turn, size) = (r.range(0.0, 6.28), 0.0085 * l.curl);
    let bend = v3(r.range(-1.0, 1.0), r.range(-0.5, 1.0), r.range(-1.0, 1.0)) * l.mess * step * 7.0;
    for i in 0..l.steps {
        dir = match l.to {
            // Along the head, round to where it is tied.
            Some(to) => dir.lerp((to - p).reject_from(body.slope(p)).normalize_or(dir), 0.5) + (to - p) * (0.03 / (to - p).length().max(0.02)).min(1.0),
            // The longer it is the heavier it hangs.
            None => dir + Vec3::NEG_Y * l.fall * step * (22.0 + 160.0 * l.long) * if i > 0 { 1.0 } else { 0.3 } + bend,
        }.normalize_or(Vec3::NEG_Y);
        // Nobody can see through a fringe: brush it aside.
        if l.to.is_none() && l.root.y > 0.0 && p.z > 0.045 && p.y < 0.052 {
            dir = (dir + v3(p.x.signum() * 0.9, 0.0, -0.7)).normalize();
        }
        let from = p;
        p += dir * step;
        let d = body.dist(p);
        let up = body.slope(p);
        if d < l.off || l.to.is_some_and(|t| t.distance(p) > 0.045) {
            p += up * (l.off - d);
            dir = (p - from).normalize_or(dir);
        }
        // Rings, a few centimetres to a turn.
        let a = turn + (i + 1) as f32 * step * 190.0;
        let side = dir.cross(up).normalize_or(Vec3::X);
        line.push((p + (side * a.sin() + up * (0.7 + a.cos())) * size, up));
        if l.to.is_some_and(|t| t.distance(p) < step) {
            break;
        }
    }
    // Deep ones see less light.
    let c = col * r.range(0.7, 1.25) * (0.55 + 50.0 * l.off).min(1.0);
    strip(m, &line, l.wide, l.n, c, r);
}
/// A strip along points with a normal each, narrower at the tip. u counts strands, v goes from root to tip.
fn strip(m: &mut Rigged, line: &[(Vec3, Vec3)], wide: f32, n: f32, col: Vec3, r: &mut Rng) {
    let k = m.geo.v.len() as u32;
    let id = (r.u() % 32) as f32 * 32.0;
    for (i, (p, up)) in line.iter().enumerate() {
        let t = i as f32 / (line.len() - 1) as f32;
        let d = (line[(i + 1).min(line.len() - 1)].0 - line[i.saturating_sub(1)].0).normalize_or(Vec3::NEG_Y);
        let side = d.cross(*up).normalize_or(Vec3::X) * wide / 2.0 * (1.0 - 0.45 * t * t);
        // Below the chin it follows the chest.
        let low = ((-0.1 - p.y) / 0.1).clamp(0.0, 1.0);
        for (s, u) in [(-1.0, 0.0), (1.0, n)] {
            m.geo.vert(EYES + *p + side * s, *up, d, Vec2::new(id + u, t), col * (0.75 + 0.35 * t));
            m.bone.push([HEAD, CHEST, (low * 255.0) as u8, 0]);
        }
    }
    for i in 0..line.len() as u32 - 1 {
        let q = k + i * 2;
        m.geo.idx.extend([q, q + 1, q + 2, q + 1, q + 3, q + 2]);
    }
}
/// A few stiff hairs from p, for fur. In the space of the body, not the head.
pub fn tuft(m: &mut Rigged, p: Vec3, dir: Vec3, long: f32, wide: f32, col: Vec3, bone: u8, r: &mut Rng) {
    let from = m.geo.v.len();
    let up = dir.any_orthonormal_vector();
    let up = Quat::from_axis_angle(dir, r.range(0.0, 3.1)) * up;
    strip(m, &[(p - EYES, up), (p + dir * long * 0.5 - EYES, up), (p + dir * long - Vec3::Y * long * 0.12 - EYES, up)], wide, 7.0, col, r);
    // Lit as if it were part of what it grows on.
    m.geo.v[from..].iter_mut().for_each(|v| v.nor = snorm(dir));
    m.bone[from..].iter_mut().for_each(|b| *b = [bone, 0, 0, 0]);
}
/// Three bunches laid over each other.
fn braid(m: &mut Rigged, h: &Hair, r: &mut Rng, path: &[Vec3], more: f32) {
    let line = crate::models::curve(path, 14);
    let long: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    for b in 0..3 {
        for q in 0..if more < 1.0 { 2 } else { 5 } {
            let mut along = 0.0;
            let mut pts = vec![];
            for (i, p) in line.iter().enumerate() {
                along += if i > 0 { p.distance(line[i - 1]) } else { 0.0 };
                let d = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let out = v3(p.x, 0.0, p.z).reject_from(d).normalize_or(Vec3::Z);
                let side = d.cross(out);
                let a = along * 130.0 + b as f32 * 2.0944;
                let thin = 1.0 - 0.5 * (along / long).powi(3);
                let mid = *p + (side * a.sin() * 0.0085 + out * ((a * 2.0).sin() * 0.0045 + 0.004)) * thin;
                let turn = q as f32 * 1.2566;
                let n = out * turn.cos() + side * turn.sin();
                pts.push((mid + n * 0.0065 * thin, n));
            }
            strip(m, &pts, if more < 1.0 { 0.016 } else { 0.0105 }, 6.0, h.col * r.range(0.75, 1.2), r);
        }
    }
}
