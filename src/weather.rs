//! Changing weather. Everything about it that the shaders need is in `Air`.
use crate::{Game, Mode};
use crate::city::Rng;
use crate::prelude::*;
use crate::sound::{GUSTS, Sound};

/// Same layout as in world.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Air {
    pub sun: Vec3,
    /// Strength of daylight from the whole sky.
    pub light: f32,
    pub fog: Vec3,
    /// Fog density.
    pub thick: f32,
    /// Clouds, from their dark parts to their bright ones.
    pub dark: Vec3,
    /// How much of the sky they fill.
    pub cover: f32,
    pub pale: Vec3,
    pub time: f32,
    /// Metres a second.
    pub wind: Vec3,
    pub wet: f32,
    /// How far drops have fallen, in boxes.
    pub rainfall: Vec3,
    pub rain: f32,
    pub snowfall: Vec3,
    pub snow: f32,
    /// Snow lying on the ground.
    pub white: f32,
    pub flash: f32,
    /// How far the wind has carried the clouds.
    pub drift: Vec2,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sky {
    Overcast,
    Clear,
    Fog,
    Rain,
    Snow,
    /// Blows in from the crater: green, loud and radioactive.
    RadStorm,
}
use Sky::*;
pub const ALL: [Sky; 6] = [Overcast, Clear, Fog, Rain, Snow, RadStorm];
impl Sky {
    fn air(self) -> Air {
        let v = Vec3::new;
        // Colours after photos of Reykjavík: a covered sky is grey with a little blue and hardly casts a shadow.
        let a = Air { sun: v(1.0, 1.0, 1.0), light: 2.0, fog: v(0.4, 0.425, 0.455), thick: 0.0011, dark: v(0.3, 0.33, 0.37), pale: v(0.76, 0.8, 0.85), cover: 1.0, wind: v(1.5, 0.0, 0.6), ..default() };
        match self {
            Overcast => a,
            Clear => Air { sun: v(8.8, 8.0, 6.8), light: 0.9, fog: v(0.28, 0.41, 0.57), thick: 0.0007, dark: v(0.42, 0.46, 0.52), pale: v(0.95, 0.97, 1.0), cover: 0.25, ..a },
            Fog => Air { sun: v(0.4, 0.4, 0.4), light: 1.3, fog: v(0.33, 0.35, 0.37), thick: 0.016, dark: v(0.31, 0.33, 0.35), pale: v(0.35, 0.37, 0.39), wind: v(0.4, 0.0, 0.2), ..a },
            Rain => Air { sun: v(0.4, 0.4, 0.4), light: 0.9, fog: v(0.155, 0.17, 0.185), thick: 0.0035, dark: v(0.065, 0.073, 0.082), pale: v(0.2, 0.22, 0.24), wind: v(3.0, 0.0, 1.0), rain: 1.0, wet: 1.0, ..a },
            Snow => Air { sun: v(0.6, 0.6, 0.6), light: 1.2, fog: v(0.36, 0.39, 0.41), thick: 0.0065, dark: srgb(0.5, 0.53, 0.55), pale: srgb(0.68, 0.7, 0.72), wind: v(1.2, 0.0, 0.8), snow: 1.0, white: 1.0, ..a },
            RadStorm => Air { sun: v(0.5, 0.75, 0.15), light: 0.6, fog: v(0.13, 0.175, 0.04), thick: 0.0055, dark: srgb(0.17, 0.21, 0.09), pale: srgb(0.45, 0.53, 0.2), wind: v(7.0, 0.0, -2.0), rain: 0.25, wet: 0.5, ..a },
        }
    }
    fn news(self) -> &'static str {
        match self {
            Overcast => "",
            Clear => "Það er að létta til.",
            Fog => "Þoka læðist inn af flóanum.",
            Rain => "Það fer að rigna.",
            Snow => "Það fer að snjóa.",
            RadStorm => "GEISLASTORMUR. Komdu þér undir þak.",
        }
    }
}

pub struct Weather {
    pub sky: Sky,
    pub air: Air,
    from: Air,
    /// Seconds since it began to change, and until the next change.
    since: f32,
    left: f32,
    /// Until the next lightning, and until its thunder arrives.
    bolt: f32,
    thunder: f32,
    /// Until the next squall is heard.
    gust: f32,
    rng: Rng,
}
impl Weather {
    pub fn new() -> Weather {
        let seed = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64);
        Weather { sky: Overcast, air: Overcast.air(), from: Overcast.air(), since: 99.0, left: 70.0, bolt: 5.0, thunder: -1.0, gust: 0.0, rng: Rng::new(seed) }
    }
    /// At once, for tests.
    pub fn force(&mut self, s: Sky) {
        let a = s.air();
        (self.sky, self.air, self.from, self.since, self.left) = (s, a, a, 99.0, 1e9);
    }
    /// Radiation falling from the sky.
    pub fn rads(&self) -> f32 {
        if self.sky == RadStorm { 1.6 * (self.since / BLEND).min(1.0) } else { 0.0 }
    }
}
const BLEND: f32 = 14.0;

pub fn change(g: &mut Game) {
    let dt = g.dt;
    let Game { sky: w, log, snd, solids, pl, mode, .. } = g;
    if !mode.live() {
        return;
    }
    w.left -= dt;
    w.since += dt;
    if w.left < 0.0 {
        let next = loop {
            let s = *w.rng.pick(&[Overcast, Overcast, Clear, Clear, Clear, Fog, Fog, Rain, Rain, Snow, Snow, RadStorm]);
            if s != w.sky {
                break s;
            }
        };
        (w.sky, w.from, w.since, w.left) = (next, w.air, 0.0, w.rng.range(90.0, 180.0));
        if !next.news().is_empty() {
            log.say(next.news());
        }
    }
    let (a, b, old) = (w.from, w.sky.air(), w.air);
    let t = (w.since / BLEND).min(1.0);
    let f = |a: f32, b: f32| a + (b - a) * t;
    let slow = |a: f32, b: f32, s: f32| a + (b - a).clamp(-dt / s, dt / s);
    let wind = a.wind.lerp(b.wind, t);
    let boxes = Vec3::new(26.0, 18.0, 26.0);
    w.air = Air {
        sun: a.sun.lerp(b.sun, t),
        light: f(a.light, b.light) + w.air.flash * 1.6,
        fog: a.fog.lerp(b.fog, t),
        thick: f(a.thick, b.thick),
        dark: a.dark.lerp(b.dark, t),
        cover: f(a.cover, b.cover),
        pale: a.pale.lerp(b.pale, t),
        time: old.time + dt,
        wind,
        // Puddles and snow take their time to come and go.
        wet: slow(old.wet, b.wet, if b.wet > old.wet { 20.0 } else { 60.0 }),
        white: slow(old.white, b.white, 35.0),
        rain: f(a.rain, b.rain),
        snow: f(a.snow, b.snow),
        rainfall: (old.rainfall + (wind + Vec3::NEG_Y * 13.0) * dt / boxes).fract(),
        snowfall: (old.snowfall + (wind + Vec3::NEG_Y * 1.5) * dt / boxes).fract(),
        flash: (old.flash - dt * 4.0).max(0.0),
        drift: old.drift + wind.xz() * dt * 0.0025,
    };
    // `light` must not feed on its own flash when the next change starts from here.
    if w.since == 0.0 {
        w.from.light -= old.flash * 1.6;
    }
    if w.sky == RadStorm && t == 1.0 {
        w.bolt -= dt;
        if w.bolt < 0.0 {
            w.bolt = w.rng.range(5.0, 14.0);
            w.air.flash = 1.0;
            w.thunder = w.rng.range(0.4, 2.0);
        }
    }
    let inside = solids.ceiling(pl.pos.xz(), pl.pos.y + 1.5) < pl.pos.y + 12.0;
    // The film has only its song.
    let k = if *mode == Mode::Intro { 0.0 } else if inside { 0.17 } else { 0.5 };
    if w.thunder > 0.0 {
        w.thunder -= dt;
        if w.thunder <= 0.0 {
            snd.play(Sound::Thunder, 0.7 * k);
        }
    }
    snd.set(Sound::Wind, (0.1 + 0.045 * wind.length().min(3.5)) * k);
    // Squalls, never the same twice: any of several, at any speed, whenever they like.
    w.gust -= dt * wind.length() / 7.0;
    if w.gust < 0.0 {
        w.gust = w.rng.range(0.8, 7.0);
        let (which, loud, speed) = ((w.rng.u() % GUSTS as u64) as u8, w.rng.range(0.25, 0.8), w.rng.range(0.65, 1.35));
        snd.play_at(Sound::Gust(which), loud * (wind.length() / 7.0).min(1.0) * k, speed);
    }
    snd.set(Sound::Rain, w.air.rain * 0.3 * k);
}
