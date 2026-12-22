//! What a new game opens with, after the one in Fallout 3: a radio warms up in the dark, and the camera draws back
//! from it in one go, down the aisle of a wrecked bus and out through the open end, until the ruined street is all
//! around and someone in power armour stands there with a laser rifle. Then a few words on black.
use crate::Game;
use crate::buildings::*;
use crate::city::*;
use crate::creatures;
use crate::geo::{Mat, Shape};
use crate::gfx::{Light, Scene};
use crate::input::Key;
use crate::kit::{Xf, write};
use crate::landmarks::Church;
use crate::models::curve;
use crate::player::{Mode, OPENING};
use crate::prelude::*;
use crate::sound::Sound;

/// The bus stands on the street that leads up to the church, this far below it, and points at the tower.
const DOWN: f32 = 203.0;
pub fn stage(church: &Church) -> (Vec2, f32) {
    (church.at(-0.4, -DOWN), church.axis.x.atan2(church.axis.y))
}
/// Half the size of the bus, and the height of its floor.
const WIDE: f32 = 1.22;
const LONG: f32 = 5.6;
const FLOOR: f32 = 0.62;
/// The radio, on the ledge inside the windscreen.
const RADIO: Vec3 = Vec3::new(0.0, 1.36, 4.85);
/// Where the one in armour stands, and the way they face: back down the street, a little towards the bus.
const GUARD: (Vec2, f32) = (Vec2::new(-2.1, -10.4), 2.75);

fn place(city: &City, church: &Church) -> Xf {
    let (p, yaw) = stage(church);
    let y = [-4.0, 0.0, 4.0].map(|d| city.ground(p + church.axis * d)).iter().fold(f32::MIN, |a, b| a.max(*b));
    Xf { o: up(p, y), q: Quat::from_rotation_y(yaw) }
}

/// The bus. It stays there, and can be walked through.
pub fn build(city: &City, church: &Church, out: &mut Built) {
    let x = place(city, church);
    let mut r = Rng::new(1938);
    let (yellow, rust, grey) = (Vec3::new(0.5, 0.33, 0.05), Vec3::new(0.3, 0.16, 0.09), Vec3::splat(0.32));
    x.block(out.g(Mat::Rust), [0.0, FLOOR - 0.16, 0.0], [WIDE - 0.03, 0.13, LONG], rust * 0.6);
    let q = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(a, b)| x.at(a * (WIDE - 0.05), FLOOR, b * LONG));
    out.g(Mat::Planks).face(q[0], q[1], q[2], q[3], Vec3::splat(0.42));
    out.shapes.push(Shape::Tile { p: q.map(|p| p.xz()).to_vec(), c: x.o.y + FLOOR, g: Vec2::ZERO });
    // Sides: panels below the windows, posts between them, a rail above.
    for s in [-1.0, 1.0] {
        for i in 0..8 {
            let z = -LONG + 0.7 + i as f32 * 1.4;
            let c = yellow.lerp(rust, r.range(0.0, 0.5));
            x.block(out.g(Mat::Rust), [s * WIDE, 0.84, z], [0.03, 0.46, 0.698], c);
            x.block(out.g(Mat::Rust), [s * (WIDE - 0.02), 2.66, z], [0.035, 0.16, 0.7], yellow.lerp(rust, r.range(0.1, 0.6)));
        }
        x.block(out.g(Mat::Rust), [s * (WIDE + 0.02), 1.04, 0.0], [0.03, 0.03, LONG], grey * 0.5);
        for i in 0..=8 {
            let z = -LONG + 0.04 + i as f32 * (2.0 * LONG - 0.08) / 8.0;
            x.bar(out.g(Mat::Rust), [s * WIDE, 1.28, z], [s * (WIDE - 0.02), 2.55, z + r.range(-0.03, 0.03)], 0.04, yellow.lerp(rust, 0.4));
            // Poles to hold on to.
            if i % 2 == 1 {
                x.bar(out.small(Mat::Rust), [s * 0.4, FLOOR, z], [s * 0.4, 2.8, z], 0.017, grey);
            }
        }
        x.bar(out.small(Mat::Rust), [s * 0.4, 2.45, -LONG + 0.8], [s * 0.4, 2.45, LONG - 1.2], 0.015, grey);
        // Glass that held.
        for i in [1, 4, 5] {
            let z = -LONG + 0.7 + i as f32 * 1.4;
            let c = |a: f32, b: f32| x.at(s * (WIDE - 0.01), 1.3 + a, z + b);
            let (t, u) = (r.range(0.2, 0.55), r.range(0.15, 0.5));
            for p in [[c(0.0, -0.65), c(0.0, 0.65), c(t, 0.1), c(t + 0.1, -0.65)], [c(1.2, 0.65), c(1.2, -0.3), c(1.2 - u, -0.1), c(0.9 - u, 0.65)]] {
                out.g(Mat::Paint).face(p[0], p[1], p[2], p[3], Vec3::new(0.2, 0.24, 0.22));
            }
        }
    }
    // Roof, with a hole burnt in it, and ribs.
    for i in 0..8 {
        let z = -LONG + 0.7 + i as f32 * 1.4;
        x.block(out.g(Mat::Rust), [0.0, 2.83, z - 0.68], [WIDE, 0.03, 0.03], grey * 0.6);
        for s in [-1.0, 1.0] {
            if !(i == 3 && s > 0.0 || i == 1 && s < 0.0) {
                x.block(out.g(Mat::Rust), [s * WIDE / 2.0, 2.86, z], [WIDE / 2.0, 0.025, 0.7], yellow.lerp(rust, r.range(0.3, 0.8)));
            }
        }
    }
    // Front: ledge, windscreen, wheel, driver's seat.
    x.block(out.g(Mat::Rust), [0.0, 0.85, LONG], [WIDE, 0.48, 0.05], yellow.lerp(rust, 0.3));
    x.block(out.g(Mat::Rust), [0.0, 2.66, LONG], [WIDE, 0.18, 0.05], yellow.lerp(rust, 0.3));
    x.block(out.g(Mat::Paint), [0.0, 1.0, LONG - 0.5], [WIDE - 0.06, 0.34, 0.45], Vec3::splat(0.05));
    x.block(out.g(Mat::Paint), [0.0, 1.345, LONG - 0.5], [WIDE - 0.05, 0.014, 0.47], Vec3::new(0.12, 0.09, 0.06));
    x.bar(out.g(Mat::Rust), [0.0, 1.3, LONG], [0.0, 2.5, LONG], 0.03, rust);
    let hub = Vec3::new(0.7, 1.4, 4.45);
    let rim: Vec<Vec3> = (0..=14).map(|i| Vec2::from_angle(i as f32 * 0.4488) * 0.24).map(|v| hub + Quat::from_rotation_x(-0.6) * Vec3::new(v.x, v.y, 0.0)).collect();
    rim.windows(2).for_each(|w| x.bar(out.small(Mat::Paint), w[0].into(), w[1].into(), 0.016, Vec3::splat(0.03)));
    x.bar(out.small(Mat::Paint), rim[0].into(), rim[7].into(), 0.014, Vec3::splat(0.03));
    x.bar(out.small(Mat::Rust), hub.into(), [0.7, 1.05, 4.75], 0.025, grey * 0.4);
    // Seats either side of the aisle, some torn from the floor.
    let cloth = Vec3::new(0.09, 0.14, 0.2);
    let mut seat = |out: &mut Built, sx: f32, z: f32, w: f32| {
        let t = x.moved(sx, FLOOR, z).turned(Quat::from_rotation_y(r.range(-0.06, 0.06)) * Quat::from_rotation_x(r.range(-0.08, 0.04)));
        let c = cloth * r.range(0.6, 1.2);
        t.block(out.g(Mat::Plaster), [0.0, 0.42, 0.0], [w, 0.06, 0.22], c);
        t.block(out.g(Mat::Plaster), [0.0, 0.76, -0.24], [w, 0.34, 0.05], c);
        t.bar(out.small(Mat::Rust), [-w, 1.12, -0.24], [w, 1.12, -0.24], 0.018, grey);
        for a in [-1.0, 1.0] {
            t.bar(out.small(Mat::Rust), [a * w * 0.8, 0.0, 0.0], [a * w * 0.8, 0.4, 0.0], 0.02, grey);
        }
    };
    seat(out, 0.7, 3.75, 0.26);
    for i in 0..8 {
        for s in [-1.0, 1.0] {
            if !(i == 5 && s > 0.0) {
                seat(out, s * 0.8, 2.7 - i as f32 * 1.02, 0.35);
            }
        }
    }
    // The back wall has come down and makes a ramp.
    let (z1, len) = (-LONG, 1.75);
    let g = city.ground(x.at(0.0, 0.0, z1 - len).xz()) - x.o.y - 0.05;
    let tilt = ((FLOOR - g) / len).atan();
    x.moved(0.0, (FLOOR + g) / 2.0 - 0.035, z1 - len / 2.0).turned(Quat::from_rotation_x(-tilt)).block(out.g(Mat::Rust), [0.0; 3], [WIDE - 0.06, 0.03, len / 2.0 / tilt.cos()], yellow.lerp(rust, 0.45));
    let ramp = [(-1.0, z1), (1.0, z1), (1.0, z1 - len), (-1.0, z1 - len)].map(|(a, z)| x.at(a * (WIDE - 0.06), 0.0, z).xz());
    let down = (x.q * Vec3::Z).xz() * (FLOOR - g) / len;
    out.shapes.push(Shape::Tile { p: ramp.to_vec(), c: x.o.y + FLOOR - down.dot(ramp[0]), g: down });
    for s in [-1.0, 1.0] {
        x.bar(out.g(Mat::Rust), [s * (WIDE - 0.03), 0.4, -LONG], [s * (WIDE - 0.05), 2.8, -LONG], 0.06, rust);
        for z in [3.3, -3.4] {
            x.drum(out.g(Mat::Paint), [s * (WIDE - 0.12), 0.42, z], 0.42, 0.13, Vec3::splat(0.035));
            x.drum(out.g(Mat::Rust), [s * (WIDE - 0.1), 0.42, z], 0.23, 0.135, rust);
        }
    }
    // Which line it was.
    for s in [-1.0, 1.0] {
        write(out.small(Mat::Paint), &mut r, "14 HLEMMUR", x.at(s * (WIDE + 0.016), 2.76, s * 1.4), x.q * Vec3::Z * -s, Vec3::Y, 0.2, 4.0, Vec3::splat(0.6));
    }
    let p = x.at(RADIO.x, RADIO.y, RADIO.z);
    out.props.push(Prop { id: (1 << 40) + 3500, model: "old_radio", scale: 1.0, pos: p, yaw: stage(church).1 + std::f32::consts::PI, kind: PropKind::Scenery, usage: String::new() });
}

// ------------------------------------------------------------------------------------ the film

/// When things happen, in seconds: the radio lights up, the camera starts and stops, the picture is gone, the end.
const LIT: f32 = 1.2;
const MOVE: (f32, f32) = (4.0, 38.0);
const BLACK: f32 = 44.0;
const EACH: f32 = 5.0;
const WORDS: [&str; 4] = [
    "Fyrst kom blikið. Svo vindurinn. Svo varð hljótt.",
    "Þeir sem komust niður lokuðu á eftir sér.\nHinir lærðu að lifa með því sem kom á eftir.",
    "Í þrjátíu og eitt ár hefur þú búið undir Landakoti\nog hlustað á sömu fjórar plöturnar.",
    "Í nótt þagnaði lofthreinsunin.",
];
const END: f32 = BLACK + EACH * WORDS.len() as f32;

#[derive(Default)]
pub struct Film {
    /// Seconds in, once there is something to see.
    pub t: f32,
    /// Where the player was, and the way they looked.
    home: Vec3,
    singing: bool,
}

pub fn begin(g: &mut Game) {
    g.film = Film { home: g.pl.pos, ..default() };
    g.mode = Mode::Intro;
    // The world is built round the player, so they come along.
    g.pl.pos = place(&g.city, &g.church).o;
    g.chunks.wait = 0.0;
    g.chunks.settled = false;
    g.snd.set(Sound::Music, 0.0);
}
pub fn step(g: &mut Game) {
    if g.mode != Mode::Intro {
        return;
    }
    let skip = [Key::KeyE, Key::Space, Key::Enter, Key::Escape].iter().any(|k| g.input.just_pressed(*k));
    if skip || g.film.t > END {
        g.snd.set(Sound::Radio, 0.0);
        g.snd.set(Sound::Music, crate::sound::MUSIC);
        g.pl.pos = g.film.home;
        (g.pl.blink, g.pl.vy) = (OPENING, 0.0);
        (g.ready, g.chunks.settled, g.chunks.wait) = (false, false, 0.0);
        g.log = default();
        crate::greet(&mut g.log);
        g.mode = Mode::Play;
        return;
    }
    if !g.chunks.settled && g.film.t == 0.0 {
        return;
    }
    g.film.t += g.dt;
    if g.film.t > LIT && !g.film.singing {
        g.film.singing = true;
        g.snd.begin(Sound::Radio);
    }
    // The radio is left behind in the bus.
    let far = path(g.film.t).0.distance(RADIO);
    g.snd.set(Sound::Radio, 0.75 / (1.0 + far * 0.07) * ((END - g.film.t) / 6.0).clamp(0.0, 1.0));
}

/// Eye and what it looks at, seen from the bus.
fn path(t: f32) -> (Vec3, Vec3) {
    const N: usize = 24;
    let eye = [[0.1, 1.5, 4.36], [0.05, 1.56, 3.9], [0.0, 1.78, 1.6], [0.0, 1.85, -1.6], [0.0, 1.85, -4.8], [0.05, 2.0, -7.6], [0.3, 1.95, -10.4], [0.35, 1.75, -12.6], [0.2, 1.65, -13.9]].map(Vec3::from);
    let to = [[0.07, 1.5, 4.95], [0.04, 1.5, 4.95], [0.0, 1.55, 4.95], [0.0, 1.7, 4.95], [0.0, 2.1, 4.95], [0.0, 3.1, 5.0], [-0.5, 2.9, 2.0], [-1.5, 2.2, -5.0], [-1.75, 1.95, -8.0]].map(Vec3::from);
    let k = ((t - MOVE.0) / (MOVE.1 - MOVE.0)).clamp(0.0, 1.0);
    // Sets off and stops gently, and is steady in between.
    let e = 0.12;
    let v = 1.0 / (1.0 - e);
    let k = if k < e { v * k * k / (2.0 * e) } else if k > 1.0 - e { 1.0 - v * (1.0 - k).powi(2) / (2.0 * e) } else { v * (k - e / 2.0) };
    let at = |p: &[Vec3]| {
        let c = curve(p, N);
        let x = k * (c.len() - 1) as f32;
        let i = (x as usize).min(c.len() - 2);
        c[i].lerp(c[i + 1], x - i as f32)
    };
    (at(&eye), at(&to))
}

/// What the camera sees instead of the player's view.
pub fn camera(g: &mut Game, s: &mut Scene, model: &mut dyn FnMut(&'static str, bool) -> usize) {
    let t = g.film.t;
    let x = place(&g.city, &g.church);
    let (eye, to) = path(t);
    let (eye, to) = (x.at(eye.x, eye.y, eye.z), x.at(to.x, to.y, to.z));
    s.eye = eye;
    s.turn = Quat::from_mat3(&Mat3::from_mat4(Mat4::look_to_rh(Vec3::ZERO, (to - eye).normalize(), Vec3::Y).transpose()));
    s.fov = 55f32.to_radians();
    // The valves warm up, and flicker a little.
    let glow = ((t - LIT) / 1.5).clamp(0.0, 1.0) * (0.92 + 0.08 * (t * 9.0).sin() * (t * 2.3).sin());
    s.lights.push(Light { at: x.at(RADIO.x + 0.05, RADIO.y + 0.25, RADIO.z - 0.45), color: Vec3::new(1.0, 0.5, 0.17) * 1.1 * glow, range: 6.0, torch: false });
    let at = x.at(GUARD.0.x, 0.0, GUARD.0.y);
    let at = up(at.xz(), g.city.ground(at.xz()));
    // Notices the camera late.
    let look = -0.25 + 0.62 * { let k = ((t - 32.0) / 3.5).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
    let mut bones = vec![];
    let name = creatures::knight_pose(t, look, &mut bones);
    let m = Mat4::from_rotation_translation(x.q * Quat::from_rotation_y(GUARD.1), at);
    bones.iter_mut().for_each(|b| *b = m * *b);
    s.add(model(name, false), at + Vec3::Y * 1.05, 2.1, &bones, Vec3::ONE);
}

/// How dark the picture is, and the words on it.
pub fn curtain(t: f32) -> (f32, &'static str) {
    let dark = (1.0 - (t - LIT) / 2.5).max((t - BLACK + 3.0) / 3.0).clamp(0.0, 1.0);
    let k = (t - BLACK) / EACH;
    let words = if k < 0.0 || k.fract() > 0.88 { "" } else { WORDS.get(k as usize).copied().unwrap_or("") };
    (dark, words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{HEIGHT, RADIUS, slide};
    #[test]
    fn the_bus_can_be_walked_through() {
        let city = crate::world::make().0;
        let church = Church::new(&city);
        let mut b = Built::default();
        build(&city, &church, &mut b);
        let mut solids = crate::geo::Solids::default();
        b.shapes.into_iter().for_each(|s| solids.add(0, s));
        solids.harden(&city, 0, b.geo.iter());
        let x = place(&city, &church);
        let mut p = x.at(0.0, 0.0, -9.0);
        p.y = city.ground(p.xz());
        for _ in 0..125 {
            p = slide(&city, &solids, p, church.axis * 0.1, RADIUS, HEIGHT);
            p.y = solids.floor(&city, p.xz(), p.y + 0.5);
        }
        let end = x.q.inverse() * (p - x.o);
        assert!(end.z > 3.0 && (end.y - FLOOR).abs() < 0.05, "{end}");
        // The camera never goes through anything either.
        for i in 0..400 {
            let e = path(i as f32 * 0.1).0;
            assert!(e.z < -LONG || e.y < 2.75 && e.x.abs() < 0.4, "{e}");
        }
    }
}
