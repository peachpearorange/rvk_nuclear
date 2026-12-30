//! All sound effects are synthesised at startup, so there are no audio files.
use crate::city::Rng;
use crate::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    Click, Shot, Rifle, Laser, Reload, Swing, Hit, Hurt, Clang, Boom, Thunder, Pick, Beep, Shout, Yap, Neigh, Bleat, Warp, Hiss, Radio, Theme, Caw,
    /// A foot on the ground.
    Step(Ground),
    /// One of three, so that a crowd of draugar doesn't chant.
    Growl(u8),
    /// One of `GUSTS`.
    Gust(u8),
    // these play over and over
    Wind, Rain, Music, Tower,
}

/// What is underfoot.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ground {
    Hard, Soft, Rubble, Wood, Snow, Water,
}
const RATE: f32 = 22050.0;
/// Always playing, and how loud at first.
const LOOPS: [(Sound, f32); 6] = [(Sound::Wind, 0.1), (Sound::Rain, 0.0), (Sound::Music, MUSIC), (Sound::Radio, 0.0), (Sound::Theme, 0.0), (Sound::Tower, 0.0)];
pub const MUSIC: f32 = 0.22;
fn wav(len: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(len * RATE) as u32).map(|i| f(i as f32 / RATE).clamp(-1.0, 1.0)).collect()
}
/// Noise that repeats without a click: the end melts into the start.
fn seamless(len: f32, f: impl FnMut(f32) -> f32) -> Vec<f32> {
    let mut v = wav(len + 1.0, f);
    let (n, k) = ((len * RATE) as usize, RATE as usize);
    for i in 0..k {
        let t = i as f32 / k as f32;
        v[i] = v[i] * t.sqrt() + v[n + i] * (1.0 - t).sqrt();
    }
    v.truncate(n);
    v
}
/// Lets only pitches around `hz` through; the second argument bends it.
fn band(hz: f32, narrow: f32) -> impl FnMut(f32, f32) -> f32 {
    let (mut a, mut b) = (0.0f32, 0.0f32);
    move |x, bend| {
        let f = 2.0 * (std::f32::consts::PI * hz * bend / RATE).sin();
        a += f * b;
        b += f * (x - a - b / narrow);
        b
    }
}
/// Make the loudest moment `peak`.
fn level(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    let top = v.iter().fold(1e-6f32, |a, b| a.max(b.abs()));
    v.iter_mut().for_each(|x| *x *= peak / top);
    v
}
/// A shot outdoors: the crack, the blast, the push of air, then the street throwing it back.
fn gun(seed: u64, len: f32, pitch: f32) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let (mut blast, mut low, mut air) = (band(1100.0 * pitch, 0.7), band(260.0 * pitch, 0.8), band(480.0, 0.6));
    let mut turn = 0.0;
    let dry = wav(len, |t| {
        let n = r.range(-1.0, 1.0);
        turn += (45.0 + 130.0 * (-t * 38.0).exp()) * pitch / RATE;
        let crack = n * (-t * 260.0).exp() * 2.0;
        let body = blast(n, 1.0) * (-t * 30.0 * pitch).exp() * 3.0 + low(n, 1.0) * (-t * 15.0 * pitch).exp() * 4.0;
        let push = (turn * std::f32::consts::TAU).sin() * (-t * 34.0 * pitch).exp() * 0.9;
        let tail = air(n, 1.0) * (t * 30.0).min(1.0) * (-t * 5.5 * pitch).exp() * 0.5;
        ((crack + body + push) * 1.6).tanh() * 0.8 + tail
    });
    // Echoes off the houses, each duller than the last.
    let mut v = dry.clone();
    for (late, loud, dull) in [(0.061, 0.22, 0.35), (0.117, 0.17, 0.22), (0.203, 0.13, 0.14), (0.34, 0.08, 0.09)] {
        let (d, mut y) = ((late * RATE) as usize, 0.0);
        for i in d..v.len() {
            y += (dry[i - d] - y) * dull;
            v[i] += y * loud * 2.0;
        }
    }
    let n = v.len() as f32;
    v.iter_mut().enumerate().for_each(|(i, x)| *x *= ((1.0 - i as f32 / n) * 6.0).min(1.0));
    level(v, 0.98)
}
/// Something hard going into something soft.
fn thud(seed: u64, len: f32) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let (mut slap, mut wet) = (band(1500.0, 0.8), band(380.0, 1.0));
    let mut turn = 0.0;
    wav(len, |t| {
        let n = r.range(-1.0, 1.0);
        turn += (55.0 + 90.0 * (-t * 45.0).exp()) / RATE;
        ((slap(n, 1.0) * (-t * 75.0).exp() * 2.2 + wet(n, 1.0) * (-t * 24.0).exp() * 1.6 + (turn * std::f32::consts::TAU).sin() * (-t * 48.0).exp()) * 1.2).tanh()
    })
}
/// A throat: pulses of air, uneven by `rough`, mixed with breath, shaped by a mouth with three resonances.
/// `mouth` gives the pitch and the resonances, `loud` the volume, both from 0 to 1 along the sound.
fn voice(seed: u64, len: f32, air: f32, rough: f32, mouth: impl Fn(f32) -> (f32, [f32; 3]), loud: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let mut res = [band(1000.0, 5.0), band(1000.0, 7.0), band(1000.0, 8.0)];
    let (mut at, mut speed, mut push, mut last, mut soft) = (0.0f32, 1.0, 1.0, 0.0, 0.0);
    let v = wav(len, |t| {
        let x = t / len;
        let (hz, f) = mouth(x);
        at += hz * speed / RATE;
        if at >= 1.0 {
            at -= 1.0;
            speed = 1.0 + rough * r.range(-0.35, 0.35);
            push = 1.0 - rough * r.range(0.0, 0.75);
        }
        // The throat opens slowly and slaps shut; the ear hears the change in flow.
        let flow = if at < 0.6 { (at / 0.6 * 1.57).sin().powi(2) } else { (1.0 - (at - 0.6) / 0.12).max(0.0) } * push;
        let pulse = (flow - last) * 9.0;
        last = flow;
        let s = pulse * (1.0 - air * 0.5) + r.range(-1.0, 1.0) * air * (0.25 + flow) * 0.6;
        let y: f32 = res.iter_mut().zip(f).zip([1.0, 0.7, 0.4]).map(|((b, hz), k)| b(s, hz / 1000.0) * k).sum();
        // Lips and flesh take the hiss off.
        soft += (y - soft) * 0.45;
        (soft * 0.35).tanh() * loud(x)
    });
    level(v, 0.9)
}
pub const GUSTS: usize = 6;
/// One squall. It swells and slackens unevenly, and howls higher the harder it blows.
fn gust(seed: u64) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let len = r.range(3.5, 7.5);
    let force: Vec<f32> = (0..20).map(|_| r.range(0.15, 1.0)).collect();
    let hz = r.range(260.0, 620.0);
    let (mut howl, mut over, mut roar) = (band(hz, r.range(3.0, 7.0)), band(hz * r.range(1.7, 2.6), 5.0), band(130.0, 0.6));
    let pace = r.range(1.2, 2.4);
    level(wav(len, |t| {
        let x = t * pace;
        let (i, k) = (x as usize, x.fract());
        let k = k * k * (3.0 - 2.0 * k);
        let f = (force[i] * (1.0 - k) + force[i + 1] * k) * (t / len * std::f32::consts::PI).sin();
        let n = r.range(-1.0, 1.0);
        let bend = 0.7 + 0.7 * f;
        let grit = if r.f() > 0.9985 { n * 0.35 } else { 0.0 };
        (howl(n, bend) * 0.8 + over(n, bend) * 0.3 * f + roar(n, 1.0) * 1.6 + n * 0.05 * f + grit) * f
    }), 0.9)
}
/// The last recording from the control tower: a voice over a telephone line, reading out the weather, and then only the line.
fn tower() -> Vec<f32> {
    let mut r = Rng::new(14);
    let mut v = vec![0.0; (26.0 * RATE) as usize];
    // Phrases as (when, syllables). No words can be made out; Marteinn knows them.
    for (at, n) in [(1.0, 5), (3.2, 8), (6.4, 6), (8.6, 9), (12.4, 4), (14.6, 5)] {
        let mut t = at;
        for i in 0..n {
            const VOWELS: [[f32; 3]; 5] = [[720.0, 1250.0, 2500.0], [420.0, 2000.0, 2700.0], [310.0, 2250.0, 3000.0], [480.0, 900.0, 2400.0], [340.0, 800.0, 2300.0]];
            let (a, b, len) = (*r.pick(&VOWELS), *r.pick(&VOWELS), r.range(0.13, 0.24));
            let hz = 205.0 - 45.0 * i as f32 / n as f32 + r.range(-12.0, 12.0);
            let s = voice(r.u(), len, 0.15, 0.1, |x| (hz, [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * x)), |x| (x * 6.0).min(1.0) * ((1.0 - x) * 4.0).min(1.0));
            s.iter().enumerate().for_each(|(k, x)| v[(t * RATE) as usize + k] += x);
            t += len + r.range(0.0, 0.05);
        }
    }
    let (mut line, mut pop) = (band(1300.0, 0.8), 0.0);
    let v = v.into_iter().enumerate().map(|(i, x)| {
        // The voice goes, and most of the noise with it.
        let on = if (i as f32) < 17.0 * RATE { 1.0 } else { 0.35 };
        if r.chance(0.0005) {
            pop = r.range(-0.3, 0.3);
        }
        pop *= 0.7;
        (line(x + r.range(-0.12, 0.12) * on, 1.0) * 2.0).tanh() + pop
    }).collect();
    level(v, 0.9)
}
fn synth() -> HashMap<Sound, Vec<f32>> {
    let mut r = Rng::new(3);
    let mut n = move || r.range(-1.0, 1.0);
    let sin = |t: f32, f: f32| (t * f * std::f32::consts::TAU).sin();
    let mut low = 0.0;
    let mut lp = move |x: f32, k: f32| {
    low += (x - low) * k;
    low
    };
    let mut m: HashMap<Sound, Vec<f32>> = HashMap::new();
    m.insert(Sound::Click, wav(0.012, |t| n() * (-t * 500.0).exp()));
    m.insert(Sound::Shot, gun(1, 0.9, 1.0));
    m.insert(Sound::Rifle, gun(2, 1.6, 0.6));
    m.insert(Sound::Hit, level(thud(3, 0.25), 0.8));
    // The bullet lands, and the breath is knocked out of you.
    let grunt = voice(4, 0.34, 0.25, 0.35, |x| (150.0 - 60.0 * x, [560.0 - 160.0 * x, 1050.0 - 200.0 * x, 2400.0]), |x| (x * 14.0).min(1.0) * (1.0 - x).powf(1.3));
    let mut hurt = thud(5, 0.42);
    grunt.iter().enumerate().for_each(|(i, x)| hurt[i + (0.05 * RATE) as usize] += x * 0.6);
    m.insert(Sound::Hurt, level(hurt, 0.9));
    m.insert(Sound::Shout, voice(6, 0.4, 0.05, 0.15, |x| (165.0 + 60.0 * (x * 3.1).sin(), [480.0 - 130.0 * x, 1750.0 + 350.0 * x, 2700.0]), |x| (x * 9.0).min(1.0) * (1.0 - x).sqrt()));
    m.insert(Sound::Yap, voice(7, 0.17, 0.2, 0.3, |x| (620.0 - 260.0 * x, [900.0, 1700.0, 3200.0]), |x| (x * 12.0).min(1.0) * (1.0 - x)));
    // Down from a squeal, shaking all the way.
    m.insert(Sound::Neigh, voice(8, 1.3, 0.3, 0.25, |x| ((950.0 - 560.0 * x) * (1.0 + 0.1 * (x * 95.0).sin() * (x * 4.0).min(1.0)), [850.0 - 250.0 * x, 1700.0 - 500.0 * x, 3000.0]), |x| (x * 12.0).min(1.0) * (1.0 - x).powf(0.8) * (0.72 + 0.28 * (x * 95.0).sin())));
    m.insert(Sound::Bleat, voice(9, 0.75, 0.15, 0.3, |x| (330.0 - 50.0 * x + 14.0 * (x * 60.0).sin(), [720.0, 1500.0, 2600.0]), |x| (x * 14.0).min(1.0) * ((1.0 - x) * 4.0).min(1.0) * (0.7 + 0.3 * (x * 60.0).sin())));
    // Dry legs and a dry throat: clicks that come faster over a hiss.
    let (mut air, mut tick, mut at) = (band(3600.0, 1.5), band(2300.0, 6.0), 0.0f32);
    m.insert(Sound::Hiss, level(wav(0.8, |t| {
        at += (26.0 + 50.0 * t) / RATE;
        let click = if at >= 1.0 { 1.0 } else { 0.0 };
        at -= click;
        (air(n(), 1.0) * 0.5 + tick(click * 14.0, 1.0)) * (t * 12.0).min(1.0) * ((0.8 - t) * 4.0).min(1.0)
    }), 0.8));
    for k in 0..3 {
        // A dead throat: slow, uneven pulses, a lot of air, the jaw opening and closing.
        let (deep, gape, len) = ([62.0, 48.0, 74.0][k], [1.0, 0.7, 1.3][k], [1.3, 1.7, 1.0][k]);
        m.insert(Sound::Growl(k as u8), voice(20 + k as u64, len, 0.55, 0.9, move |x| {
            let open = (x * 3.14).sin() * gape;
            (deep * (1.15 - 0.4 * x + 0.12 * (x * 11.0).sin()), [330.0 + 330.0 * open, 780.0 + 380.0 * open, 2300.0 + 200.0 * open])
        }, |x| (x * 5.0).min(1.0) * ((1.0 - x) * 2.5).min(1.0)));
    }
    m.insert(Sound::Laser, wav(0.25, |t| sin(t, 1400.0 - t * 4200.0) * (-t * 12.0).exp() * 0.7));
    m.insert(Sound::Reload, wav(0.9, |t| n() * ((-(t - 0.1).abs() * 90.0).exp() + (-(t - 0.75).abs() * 90.0).exp()) * 0.6));
    m.insert(Sound::Swing, wav(0.25, |t| lp(n(), 0.12) * (t * 12.6).sin().max(0.0) * 1.3));
    m.insert(Sound::Pick, wav(0.09, |t| sin(t, if t < 0.04 { 660.0 } else { 990.0 }) * 0.4));
    m.insert(Sound::Beep, wav(0.3, |t| if (t * 10.0) as i32 % 2 == 0 { sin(t, 880.0) * 0.4 } else { 0.0 }));
    // An iron bar on something hard: a knock, then the bar rings at pitches that don't agree.
    m.insert(Sound::Clang, wav(0.5, |t| n() * (-t * 140.0).exp() * 0.8 + [(523.0, 15.0), (1370.0, 11.0), (2210.0, 17.0), (3480.0, 24.0)].iter().map(|(f, d)| sin(t, *f) * (-t * d).exp() * 0.24).sum::<f32>()));
    m.insert(Sound::Boom, wav(1.8, |t| (lp(n(), 0.06 + 0.5 * (-t * 14.0).exp()) * 3.2 + sin(t, 52.0 - t * 12.0)) * (-t * 3.2).exp()));
    m.insert(Sound::Thunder, wav(4.0, |t| lp(n(), 0.025) * 6.0 * (t * 9.0).min(1.0) * (-t * 0.9).exp() * (0.6 + 0.4 * sin(t, 1.7) * sin(t, 0.6))));
    // The time machine: a hum and a whine that climb for seven and a half seconds.
    let (mut hum, mut whine, mut rush) = (0.0f32, 0.0f32, band(900.0, 1.2));
    m.insert(Sound::Warp, wav(7.7, |t| {
        let x = (t / 7.5).min(1.0);
        hum += (38.0 + 90.0 * x * x) / RATE;
        whine += (110.0 + 1500.0 * x * x * x) / RATE;
        let s = |p: f32| (p * std::f32::consts::TAU).sin();
        // It throbs once for every turn, and the turns come faster.
        let beat = 0.65 + 0.35 * s(whine / 26.0);
        let v = (s(hum) + 0.5 * s(hum * 2.01) + 0.3 * s(hum * 3.02)) * 0.35 + (s(whine) + 0.6 * s(whine * 1.007) + 0.3 * s(whine * 1.5)) * 0.16 * x + rush(n(), 0.5 + 2.0 * x) * 0.5 * x * x;
        v * beat * (t * 2.0).min(1.0) * (0.35 + 0.65 * x) * ((7.7 - t) * 8.0).min(1.0)
    }));
    // Steady air: anything that rose and fell in it would be heard coming round again. Gusts come on top.
    let mut air = band(700.0, 1.0);
    m.insert(Sound::Wind, seamless(9.0, |_| lp(n(), 0.05) * 1.1 + air(n(), 1.0) * 0.12));
    for k in 0..GUSTS as u8 {
        m.insert(Sound::Gust(k), gust(40 + k as u64));
    }
    let mut hiss = 0.0;
    m.insert(Sound::Rain, seamless(5.0, |_| {
        let x = n();
        let y = x - hiss;
        hiss += y * 0.25;
        y * 0.16 + if n() > 0.996 { n() * 0.5 } else { 0.0 }
    }));
    // Two notes of a raven, both from far down the throat.
    m.insert(Sound::Caw, voice(9, 0.42, 0.3, 0.55, |x| (310.0 - 70.0 * x, [850.0 - 200.0 * x, 1450.0, 2500.0]), |x| (x * 12.0).min(1.0) * (1.0 - x).sqrt()));
    for g in [Ground::Hard, Ground::Soft, Ground::Rubble, Ground::Wood, Ground::Snow, Ground::Water] {
        m.insert(Sound::Step(g), step(g));
    }
    m.insert(Sound::Tower, tower());
    m.insert(Sound::Radio, level(crate::music::radio(RATE), 0.9));
    m.insert(Sound::Theme, crate::music::theme(RATE));
    m.insert(Sound::Music, crate::music::compose(RATE));
    m
}

/// The heel comes down, then the rest of the foot.
fn step(g: Ground) -> Vec<f32> {
    let mut r = Rng::new(60 + g as u64);
    // Pitch of the scrape, how narrow, its length, how much of it is separate grains, pitch and strength of the thump.
    let (hz, narrow, len, grains, low, thump) = match g {
        Ground::Hard => (1900.0, 1.2, 0.13, 0.0, 95.0, 0.5),
        Ground::Soft => (900.0, 0.7, 0.2, 0.0, 70.0, 0.35),
        Ground::Rubble => (2700.0, 1.5, 0.26, 0.9, 90.0, 0.3),
        Ground::Wood => (700.0, 2.0, 0.17, 0.0, 135.0, 1.0),
        Ground::Snow => (1500.0, 1.0, 0.3, 0.75, 60.0, 0.12),
        Ground::Water => (1100.0, 0.8, 0.4, 0.4, 80.0, 0.2),
    };
    let mut air = band(hz, narrow);
    let v = wav(len, |t| {
        let x = t / len;
        let blow = (-x * 9.0).exp() + 0.55 * (-((x - 0.45) * 9.0).powi(2)).exp();
        let grain = if r.f() < 0.02 { r.range(-6.0, 6.0) } else { 0.0 };
        let n = r.range(-1.0, 1.0) * (1.0 - grains) + grain * grains;
        let beat = (t * low * std::f32::consts::TAU).sin() * (-t * 38.0).exp() * thump;
        (air(n, 1.0) * blow + beat) * (t * 400.0).min(1.0) * ((1.0 - x) * 5.0).min(1.0)
    });
    level(v, 0.8)
}

// ---------------------------------------------------------------- where it comes from

/// A sound with a place: which, how loud right beside it, how fast, how far it carries, and where.
struct Far(Sound, f32, f32, f32, Vec3);
/// How one comes to your ears: from -1 all left to 1 all right, and whether something is in between.
#[derive(Clone, Copy, Default)]
struct Way {
    pan: f32,
    dull: bool,
}
/// Of what is above this pitch little gets through a wall.
const WALL: f32 = 600.0;
pub struct Sounds {
    out: out::Sounds,
    far: Vec<Far>,
}
impl std::ops::Deref for Sounds {
    type Target = out::Sounds;
    fn deref(&self) -> &out::Sounds {
        &self.out
    }
}
impl std::ops::DerefMut for Sounds {
    fn deref_mut(&mut self) -> &mut out::Sounds {
        &mut self.out
    }
}
impl Sounds {
    pub fn new() -> Sounds {
        Sounds { out: out::Sounds::new(), far: vec![] }
    }
    /// Something is heard from over there, as far as `reach` metres away.
    pub fn from(&mut self, s: Sound, vol: f32, speed: f32, reach: f32, at: Vec3) {
        self.far.push(Far(s, vol, speed, reach, at));
    }
    /// Once a frame: let the ears hear it. `clear` tells whether nothing is between them and a place.
    pub fn hear(&mut self, ears: Vec3, right: Vec3, clear: impl Fn(Vec3) -> bool) {
        for Far(s, vol, speed, reach, at) in std::mem::take(&mut self.far) {
            let to = at - ears;
            let d = to.length();
            if d < reach {
                // Close by it is in both ears.
                let pan = to.dot(right) / d.max(1.5) * 0.85;
                let dull = d > 1.0 && !clear(at);
                self.out.start(s, vol * (1.0 - d / reach).powf(1.5) * if dull { 0.7 } else { 1.0 }, speed, false, Way { pan, dull });
            }
        }
    }
}

// ---------------------------------------------------------------- on a computer: a small mixer

#[cfg(not(target_arch = "wasm32"))]
mod out {
    use super::*;
    use cpal::traits::*;
    use std::sync::{Arc, Mutex};

    struct Voice {
        data: Arc<Vec<f32>>,
        at: f32,
        speed: f32,
        vol: f32,
        way: Way,
        /// What has got through the wall so far.
        low: f32,
        /// Which one, if it plays over and over.
        repeat: Option<Sound>,
    }
    pub struct Sounds {
        all: HashMap<Sound, Arc<Vec<f32>>>,
        voices: Arc<Mutex<Vec<Voice>>>,
        /// Playing stops when this is dropped.
        _stream: Option<cpal::Stream>,
    }
    impl Sounds {
        pub fn new() -> Sounds {
            let voices: Arc<Mutex<Vec<Voice>>> = Default::default();
            let mut s = Sounds { all: synth().into_iter().map(|(k, v)| (k, Arc::new(v))).collect(), _stream: open(voices.clone()), voices };
            LOOPS.iter().for_each(|(l, vol)| _ = s.start(*l, *vol, 1.0, true, Way::default()));
            s
        }
        /// Loudness of something that plays over and over.
        pub fn set(&mut self, s: Sound, vol: f32) {
            self.voices.lock().unwrap().iter_mut().filter(|v| v.repeat == Some(s)).for_each(|v| v.vol = vol);
        }
        /// Start one that plays over and over, from the top. `set` makes it heard.
        pub fn begin(&mut self, s: Sound) {
            self.voices.lock().unwrap().retain(|v| v.repeat != Some(s));
            self.start(s, 0.0, 1.0, true, Way::default());
        }
        pub(super) fn start(&mut self, s: Sound, vol: f32, speed: f32, repeat: bool, way: Way) {
            if self._stream.is_some() {
                self.voices.lock().unwrap().push(Voice { data: self.all[&s].clone(), at: 0.0, speed, vol, way, low: 0.0, repeat: repeat.then_some(s) });
            }
        }
        pub fn play(&mut self, s: Sound, vol: f32) {
            self.start(s, vol, 1.0, false, Way::default());
        }
        pub fn play_at(&mut self, s: Sound, vol: f32, speed: f32) {
            self.start(s, vol, speed, false, Way::default());
        }
        pub fn wake(&self) {}
    }
    /// None when the machine has no sound.
    fn open(voices: Arc<Mutex<Vec<Voice>>>) -> Option<cpal::Stream> {
        let dev = cpal::default_host().default_output_device()?;
        let conf = dev.default_output_config().ok()?;
        if conf.sample_format() != cpal::SampleFormat::F32 {
            return None;
        }
        let (ch, step) = (conf.channels() as usize, RATE / conf.sample_rate().0 as f32);
        let dull = 1.0 - (-WALL * std::f32::consts::TAU / conf.sample_rate().0 as f32).exp();
        let mix = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut vs = voices.lock().unwrap();
            for frame in out.chunks_mut(ch) {
                let mut sum = [0.0; 2];
                vs.retain_mut(|v| {
                    let i = v.at as usize;
                    let Some(&a) = v.data.get(i) else {
                        v.at = 0.0;
                        return v.repeat.is_some();
                    };
                    let b = v.data.get(i + 1).copied().unwrap_or(a);
                    let mut x = (a + (b - a) * v.at.fract()) * v.vol;
                    if v.way.dull {
                        v.low += (x - v.low) * dull;
                        x = v.low;
                    }
                    sum[0] += x * (1.0 - v.way.pan).min(1.0);
                    sum[1] += x * (1.0 + v.way.pan).min(1.0);
                    v.at += step * v.speed;
                    true
                });
                if let [l, r, ..] = frame {
                    (*l, *r) = (sum[0].clamp(-1.0, 1.0), sum[1].clamp(-1.0, 1.0));
                } else {
                    frame.fill(((sum[0] + sum[1]) / 2.0).clamp(-1.0, 1.0));
                }
            }
        };
        let s = dev.build_output_stream(&conf.config(), mix, |_| {}, None).ok()?;
        s.play().ok()?;
        Some(s)
    }
}

// ---------------------------------------------------------------- in a browser: Web Audio

#[cfg(target_arch = "wasm32")]
mod out {
    use super::*;
    use web_sys::*;

    pub struct Sounds(Option<(AudioContext, HashMap<Sound, AudioBuffer>)>, HashMap<Sound, GainNode>);
    impl Sounds {
        pub fn new() -> Sounds {
            let mut s = Sounds(AudioContext::new().ok().map(|c| {
                let all = synth()
                    .into_iter()
                    .filter_map(|(k, v)| {
                        let b = c.create_buffer(1, v.len() as u32, RATE).ok()?;
                        b.copy_to_channel(&v, 0).ok()?;
                        Some((k, b))
                    })
                    .collect();
                (c, all)
            }), HashMap::new());
            for (l, vol) in LOOPS {
                if let Some(g) = s.start(l, vol, 1.0, true, Way::default()) {
                    s.1.insert(l, g);
                }
            }
            s
        }
        /// Loudness of something that plays over and over.
        pub fn set(&mut self, s: Sound, vol: f32) {
            if let Some(g) = self.1.get(&s) {
                g.gain().set_value(vol);
            }
        }
        /// Start one that plays over and over, from the top. `set` makes it heard.
        pub fn begin(&mut self, s: Sound) {
            self.set(s, 0.0);
            if let Some(g) = self.start(s, 0.0, 1.0, true, Way::default()) {
                self.1.insert(s, g);
            }
        }
        pub(super) fn start(&self, s: Sound, vol: f32, speed: f32, repeat: bool, way: Way) -> Option<GainNode> {
            let (c, all) = self.0.as_ref()?;
            let (src, gain) = (c.create_buffer_source().ok()?, c.create_gain().ok()?);
            src.set_buffer(all.get(&s));
            src.set_loop(repeat);
            src.playback_rate().set_value(speed);
            gain.gain().set_value(vol);
            src.connect_with_audio_node(&gain).ok()?;
            let mut last: AudioNode = gain.clone().into();
            if way.dull {
                // A low-pass filter unless told otherwise.
                let wall = c.create_biquad_filter().ok()?;
                wall.frequency().set_value(WALL);
                last = last.connect_with_audio_node(&wall).ok()?;
            }
            if way.pan != 0.0 {
                let side = c.create_stereo_panner().ok()?;
                side.pan().set_value(way.pan);
                last = last.connect_with_audio_node(&side).ok()?;
            }
            last.connect_with_audio_node(&c.destination()).ok()?;
            src.start().ok()?;
            Some(gain)
        }
        pub fn play(&mut self, s: Sound, vol: f32) {
            self.start(s, vol, 1.0, false, Way::default());
        }
        pub fn play_at(&mut self, s: Sound, vol: f32, speed: f32) {
            self.start(s, vol, speed, false, Way::default());
        }
        /// Browsers keep a page silent until it is clicked.
        pub fn wake(&self) {
            if let Some((c, _)) = &self.0 {
                let _ = c.resume();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_ground_sounds_different() {
        let all = [Ground::Hard, Ground::Soft, Ground::Rubble, Ground::Wood, Ground::Snow, Ground::Water].map(step);
        for v in &all {
            let peak = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(v.iter().all(|x| x.is_finite()) && (0.79..0.81).contains(&peak), "{peak}");
        }
        assert!((0..6).all(|i| (0..i).all(|j| all[i] != all[j])));
    }
}
