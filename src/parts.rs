//! What the best known buildings have besides four walls and a roof: towers, spires, domes, canopies.
//! They are written down in assets/city/parts.txt, after photos.
use crate::buildings::*;
use crate::city::*;
use crate::geo::*;
use crate::landmarks::skin;
use crate::prelude::*;

const PARTS: &str = include_str!("../assets/city/parts.txt");

pub fn names() -> impl Iterator<Item = &'static str> {
    PARTS.lines().filter_map(|l| l.strip_prefix("@ ")?.split(" | ").next())
}
/// A box that narrows upwards: middle of its foot, half sizes below and above.
pub fn taper(out: &mut Built, m: Mat, at: Vec3, q: Quat, low: Vec2, high: Vec2, h: f32, col: Vec3) {
    let p = |i: usize, s: Vec2, y: f32| { let c = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i % 4]; at + q * Vec3::new(c.0 * s.x, y, c.1 * s.y) };
    let mid = at + Vec3::Y * h * 0.4;
    for i in 0..4 {
        let side = [p(i, low, 0.0), p(i + 1, low, 0.0), p(i + 1, high, h), p(i, high, h)];
        // A pyramid or a ridge has nothing at the top.
        let n = if side[2].distance(side[3]) < 0.01 { 3 } else { 4 };
        skin(out.g(m), &side[..n], mid, col);
    }
    if high.min_element() > 0.01 {
        skin(out.g(m), &[p(0, high, h), p(1, high, h), p(2, high, h), p(3, high, h)], mid, col);
    }
}

pub fn build(city: &City, out: &mut Built) {
    let (mut o, mut x, mut z, mut q) = (Vec3::ZERO, Vec2::X, Vec2::Y, Quat::IDENTITY);
    for line in PARTS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(head) = line.strip_prefix("@ ") {
            let mut w = head.split(" | ");
            let base = city.buildings[city.named(w.next().unwrap())].base;
            let c: Vec<f32> = w.next().unwrap().split_whitespace().map(|n| n.parse().unwrap()).collect();
            let (a, b) = (v(&[c[0], c[1]]), v(&[c[2], c[3]]));
            (o, x) = (up(a, base + 0.12), (b - a).normalize());
            z = x.perp();
            q = Quat::from_rotation_y(-x.to_angle());
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let (mut n, mut col, mut mat, mut times, mut face) = (vec![], Vec3::ONE, None, (1, 0.0, 0.0), 'f');
        let mut it = words[1..].iter();
        while let Some(w) = it.next() {
            if let Ok(v) = w.parse::<f32>() {
                n.push(v);
            } else if w.starts_with('#') {
                col = paint(w);
            } else if let Some(k) = w.strip_prefix('*') {
                let mut step = || it.next().unwrap().parse::<f32>().unwrap();
                times = (k.parse::<i32>().unwrap(), step(), step());
            } else {
                match *w {
                    "f" | "b" | "l" | "r" => face = w.chars().next().unwrap(),
                    "iron" => mat = Some(Mat::Iron),
                    "plaster" => mat = Some(Mat::Plaster),
                    "steel" => mat = Some(Mat::Steel),
                    "glass" => mat = Some(Mat::Gloss),
                    _ => panic!("{line}: {w}?"),
                }
            }
        }
        for k in 0..times.0 {
            let o = o + up(x * times.1 + z * times.2, 0.0) * k as f32;
            let at = |a: f32, h: f32, b: f32| o + up(x * a + z * b, h);
            let (stone, roof) = (mat.unwrap_or(Mat::Concrete), mat.unwrap_or(Mat::Iron));
            // Out of a wall, and to the right along it, for things on one.
            let (d, side) = match face { 'f' => (z, x), 'b' => (-z, -x), 'r' => (x, -z), _ => (-x, z) };
            let wall = |a: f32, h: f32, b: f32| if matches!(face, 'f' | 'b') { at(a, h, b) } else { at(b, h, a) };
            match words[0] {
                "box" => out.solid(stone, at((n[0] + n[1]) / 2.0, (n[2] + n[3]) / 2.0, (n[4] + n[5]) / 2.0), Vec3::new(n[1] - n[0], n[3] - n[2], n[5] - n[4]) / 2.0, -x.to_angle(), col),
                // x0 x1 z0 z1 y0 y1, and how far each side leans in at the top.
                "man" | "pyr" => {
                    let half = Vec2::new(n[1] - n[0], n[3] - n[2]) / 2.0;
                    let high = if words[0] == "pyr" { Vec2::ZERO } else { (half - n[6]).max(Vec2::ZERO) };
                    let foot = at((n[0] + n[1]) / 2.0, n[4], (n[2] + n[3]) / 2.0);
                    taper(out, roof, foot, q, half, high, n[5] - n[4], col);
                    out.shapes.push(Shape::Box { at: foot.xz(), half: half.lerp(high, 0.5), rot: yaw_rot(-x.to_angle()), y0: foot.y, y1: foot.y + (n[5] - n[4]) * if high == Vec2::ZERO { 0.5 } else { 1.0 } });
                }
                // A pitched roof with its gable forwards: x0 x1 z0 z1 y0 y1, and the walls under it.
                "gab" => {
                    let (m, c) = ((n[0] + n[1]) / 2.0, at((n[0] + n[1]) / 2.0, n[4], (n[2] + n[3]) / 2.0));
                    for z in [n[2], n[3]] {
                        skin(out.g(Mat::Plaster), &[at(n[0], n[4], z), at(n[1], n[4], z), at(m, n[5], z)], c, col);
                    }
                    for s in [n[0] - 0.2, n[1] + 0.2] {
                        skin(out.g(Mat::Iron), &[at(s, n[4], n[2]), at(s, n[4], n[3] + 0.2), at(m, n[5] + 0.2, n[3] + 0.2), at(m, n[5] + 0.2, n[2])], c, paint("#4a4d52"));
                    }
                }
                // Middle x z, radius, y0 y1.
                "cyl" | "cone" | "dome" => {
                    let ring = |i: i32, r: f32, h: f32| { let a = (i as f32 + 0.5) * std::f32::consts::TAU / 16.0; at(n[0] + a.cos() * r, h, n[1] + a.sin() * r) };
                    let c = at(n[0], (n[3] + n[4]) / 2.0, n[1]);
                    let bands: Vec<(f32, f32)> = match words[0] {
                        "cyl" => vec![(n[2], n[3]), (n[2], n[4]), (0.02, n[4])],
                        "cone" => vec![(n[2], n[3]), (0.02, n[4])],
                        _ => (0..6).map(|k| { let t = k as f32 * std::f32::consts::FRAC_PI_2 / 5.0; ((n[2] * t.cos()).max(0.02), n[3] + (n[4] - n[3]) * t.sin()) }).collect(),
                    };
                    for i in 0..16 {
                        for b in bands.windows(2) {
                            skin(out.g(if words[0] == "cyl" { stone } else { roof }), &[ring(i, b[0].0, b[0].1), ring(i + 1, b[0].0, b[0].1), ring(i + 1, b[1].0, b[1].1), ring(i, b[1].0, b[1].1)], c - Vec3::Y * 0.01, col);
                        }
                        if words[0] == "cyl" {
                            out.shapes.push(Shape::Wall { a: ring(i, n[2], 0.0).xz(), b: ring(i + 1, n[2], 0.0).xz(), y0: o.y + n[3], y1: o.y + n[4] });
                        }
                    }
                }
                // A dark pane in a frame on the wall at `n[4]`: from, to, y0, y1. `arc` has a round top.
                "win" | "arc" => {
                    let (w, m) = ((n[1] - n[0]) / 2.0, (n[0] + n[1]) / 2.0);
                    let mut p = vec![(-w, n[2]), (w, n[2])];
                    if words[0] == "arc" {
                        p.extend((0..=8).map(|i| { let a = i as f32 * std::f32::consts::PI / 8.0; (w * a.cos(), n[3] - w + w * a.sin()) }));
                    } else {
                        p.extend([(w, n[3]), (-w, n[3])]);
                    }
                    let c = wall(m, 0.0, n[4]);
                    let p: Vec<Vec3> = p.iter().map(|(s, h)| c + up(side * *s + d * 0.03, *h)).collect();
                    skin(out.g(Mat::Gloss), &p, p[0] - up(d, 0.0), Vec3::splat(0.02));
                    for i in 0..p.len() {
                        out.g(Mat::Planks).bar(p[i], p[(i + 1) % p.len()], 0.05, col);
                    }
                    if w > 0.35 {
                        out.g(Mat::Planks).bar(c + up(d * 0.03, n[2]), c + up(d * 0.03, n[3]), 0.03, col);
                    }
                }
                // A clock: along the wall, height, the wall, radius.
                "clock" => {
                    let c = wall(n[0], n[1], n[2]) + up(d * 0.04, 0.0);
                    let p: Vec<Vec3> = (0..16).map(|i| { let a = i as f32 * std::f32::consts::TAU / 16.0; c + up(side * a.cos() * n[3], a.sin() * n[3]) }).collect();
                    skin(out.g(Mat::Paint), &p, c - up(d, 0.0), Vec3::splat(0.03));
                    for (a, l) in [(1.1f32, 0.85), (2.9, 0.6)] {
                        out.g(Mat::Paint).bar(c + up(d * 0.03, 0.0), c + up(d * 0.03 + side * a.cos() * l * n[3], a.sin() * l * n[3]), 0.03, Vec3::new(0.5, 0.4, 0.12));
                    }
                }
                w => panic!("{w}?"),
            }
        }
    }
}
