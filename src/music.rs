//! The music, composed and played by code: a slow piece in the manner of tvísöngur, the old Icelandic
//! singing for two voices a fifth apart, over a bowed drone and a few plucked strings.
use crate::city::Rng;

const BEAT: f32 = 1.05;
const BARS: usize = 34;
/// Lydian on D, the tvísöngur mode. Pitches are semitones above the D below middle C.
const D: f32 = 146.83;

struct Tape {
    rate: f32,
    dry: Vec<f32>,
}
impl Tape {
    /// Add a note; whatever rings past the end comes round to the start, so the loop has no seam.
    fn add(&mut self, at: f32, len: f32, mut f: impl FnMut(f32) -> f32) {
        let (n, from) = (self.dry.len(), (at * self.rate) as usize);
        for i in 0..(len * self.rate) as usize {
            self.dry[(from + i) % n] += f(i as f32 / self.rate);
        }
    }
    /// A held voice: a few harmonics, a slow swell, a little unsteadiness.
    fn voice(&mut self, at: f32, len: f32, semi: f32, vol: f32, seed: f32) {
        let hz = D * 2f32.powf(semi / 12.0);
        let (rise, fall) = (0.45, 1.3);
        let (mut ph, dt) = (0.0f32, 1.0 / self.rate);
        self.add(at, len + fall, |t| {
            let wob = 1.0 + 0.0028 * (t * 29.0 + seed).sin() * (t / 1.2).min(1.0) + 0.0015 * (t * 3.1 + seed * 2.0).sin();
            ph = (ph + hz * wob * dt).fract();
            let x = ph * std::f32::consts::TAU;
            let s = x.sin() + 0.42 * (2.0 * x).sin() + 0.26 * (3.0 * x).sin() + 0.09 * (4.0 * x).sin() + 0.05 * (5.0 * x).sin();
            let e = (t / rise).min(1.0) * ((len + fall - t) / fall).clamp(0.0, 1.0);
            s * vol * e * e
        });
    }
    /// A plucked gut string (Karplus and Strong's way).
    fn pluck(&mut self, at: f32, semi: f32, vol: f32, r: &mut Rng) {
        let n = (self.rate / (D * 2f32.powf(semi / 12.0))).round() as usize;
        let mut s: Vec<f32> = (0..n).map(|_| r.range(-1.0, 1.0)).collect();
        for _ in 0..2 {
            for i in 0..n {
                s[i] = (s[i] + s[(i + 1) % n]) / 2.0; // a soft finger, not a pick
            }
        }
        let mut i = 0;
        self.add(at, 4.5, |t| {
            let v = s[i];
            let j = (i + 1) % n;
            s[i] = (v + s[j]) * 0.4985;
            i = j;
            v * vol * ((4.5 - t) * 2.0).min(1.0)
        });
    }
    /// A string struck and left to ring, `fade` per second. Exactly in tune, unlike `pluck` high up.
    fn strum(&mut self, at: f32, semi: f32, vol: f32, fade: f32) {
        let w = D * 2f32.powf(semi / 12.0) * std::f32::consts::TAU;
        self.add(at, 1.6, |t| {
            let e = (t / 0.008).min(1.0) * ((1.6 - t) / 0.1).min(1.0);
            let s = |k: f32, v: f32| (w * k * t).sin() * v * (-t * fade * (0.7 + 0.3 * k)).exp();
            e * vol * (s(1.0, 1.0) + s(2.0, 0.4) + s(3.0, 0.15))
        });
    }
    /// A clarinet: odd harmonics, quick to speak, with a tremble that comes in late.
    fn reed(&mut self, at: f32, len: f32, semi: f32, vol: f32) {
        let hz = D * 2f32.powf(semi / 12.0);
        let (mut ph, dt) = (0.0f32, 1.0 / self.rate);
        self.add(at, len + 0.08, |t| {
            ph = (ph + hz * (1.0 + 0.004 * (t * 33.0).sin() * (t - 0.3).clamp(0.0, 0.5) * 2.0) * dt).fract();
            let x = ph * std::f32::consts::TAU;
            let e = (t / 0.05).min(1.0) * ((len + 0.08 - t) / 0.08).min(1.0);
            (x.sin() + 0.09 * (2.0 * x).sin() + 0.3 * (3.0 * x).sin() + 0.12 * (5.0 * x).sin()) * vol * e
        });
    }
    /// A section of bowed strings: three saws not quite in tune, dull below `cut` hertz and above.
    fn bow(&mut self, at: f32, len: f32, semi: f32, vol: f32, cut: f32) {
        let hz = D * 2f32.powf(semi / 12.0);
        let dt = 1.0 / self.rate;
        let k = (cut * std::f32::consts::TAU * dt).min(0.9);
        let (mut ph, mut a, mut b) = ([0.1f32, 0.4, 0.7], 0.0f32, 0.0f32);
        self.add(at, len + 0.7, |t| {
            let mut x = 0.0;
            for (p, off) in ph.iter_mut().zip([0.996, 1.0, 1.0035]) {
                *p = (*p + hz * off * (1.0 + 0.002 * (t * 34.0 + off * 900.0).sin()) * dt).fract();
                x += *p * 2.0 - 1.0;
            }
            a += (x - a) * k;
            b += (a - b) * k;
            b * vol * (t / 0.35).min(1.0) * ((len + 0.7 - t) / 0.7).clamp(0.0, 1.0)
        });
    }
    /// Horns: they brighten as they get louder.
    fn brass(&mut self, at: f32, len: f32, semi: f32, vol: f32) {
        let hz = D * 2f32.powf(semi / 12.0);
        let dt = 1.0 / self.rate;
        let (mut ph, mut a, mut b) = (0.0f32, 0.0f32, 0.0f32);
        self.add(at, len + 0.25, |t| {
            ph = (ph + hz * (1.0 + 0.003 * (t * 31.0).sin() * (t - 0.4).clamp(0.0, 1.0)) * dt).fract();
            let e = (t / 0.09).min(1.0) * (0.8 + 0.2 * (t / len).min(1.0)) * ((len + 0.25 - t) / 0.3).clamp(0.0, 1.0);
            let k = (hz * (1.0 + 4.0 * e) * std::f32::consts::TAU * dt).min(0.9);
            a += (ph * 2.0 - 1.0 - a) * k;
            b += (a - b) * k;
            b * vol * e * 1.6
        });
    }
    /// Two reeds that beat against each other, pushed by a bellows.
    fn accordion(&mut self, at: f32, len: f32, semi: f32, vol: f32) {
        let w = D * 2f32.powf(semi / 12.0) * std::f32::consts::TAU;
        self.add(at, len + 0.12, |t| {
            let e = (t / 0.12).min(1.0) * ((len + 0.12 - t) / 0.12).min(1.0) * (0.85 + 0.15 * (t * 2.6).sin());
            let s = |w: f32| (1..=7).map(|k| (w * k as f32 * t).sin() / (k as f32).powf(if k % 2 == 1 { 0.8 } else { 1.3 })).sum::<f32>();
            (s(w) + s(w * 1.005)) * vol * e
        });
    }
    /// Hardly more than one pure tone, and breath.
    fn ocarina(&mut self, at: f32, len: f32, semi: f32, vol: f32) {
        let hz = D * 2f32.powf(semi / 12.0);
        let (mut ph, dt) = (0.0f32, 1.0 / self.rate);
        let (mut r, mut air) = (Rng::new(at.to_bits() as u64), 0.0f32);
        self.add(at, len + 0.15, |t| {
            ph = (ph + hz * (1.0 - 0.02 * (-t * 25.0).exp() + 0.005 * (t * 30.0).sin() * (t - 0.25).clamp(0.0, 0.5) * 2.0) * dt).fract();
            let x = ph * std::f32::consts::TAU;
            air += (r.range(-1.0, 1.0) - air) * 0.3;
            (x.sin() + 0.06 * (2.0 * x).sin() + 0.05 * air) * vol * (t / 0.07).min(1.0) * ((len + 0.15 - t) / 0.15).min(1.0)
        });
    }
    /// A kettledrum on C, with the thump of the stick.
    fn drum(&mut self, at: f32, vol: f32, r: &mut Rng) {
        let (mut ph, mut skin, dt) = (0.0f32, 0.0f32, 1.0 / self.rate);
        self.add(at, 1.6, |t| {
            ph += 65.4 * (1.0 + 0.35 * (-t * 30.0).exp()) * dt * std::f32::consts::TAU;
            skin += (r.range(-1.0, 1.0) - skin) * 0.12;
            vol * ((ph.sin() + 0.5 * (ph * 1.5).sin() * (-t * 3.0).exp() + 0.3 * (ph * 2.0).sin() * (-t * 5.0).exp()) * (-t * 3.2).exp() + skin * 2.0 * (-t * 28.0).exp()) * (t / 0.003).min(1.0)
        });
    }
}

/// (semitones, beats); 99 is a rest. Eight bars of four beats in all.
const CALL: &[(f32, f32)] = &[(0.0, 3.0), (2.0, 1.0), (4.0, 2.0), (6.0, 2.0), (7.0, 3.0), (6.0, 1.0), (4.0, 4.0)];
const RISE: &[(f32, f32)] = &[(7.0, 2.0), (9.0, 2.0), (11.0, 3.0), (9.0, 1.0), (7.0, 2.0), (6.0, 2.0), (4.0, 2.0), (2.0, 2.0)];
const REST: &[(f32, f32)] = &[(4.0, 3.0), (6.0, 1.0), (2.0, 4.0), (-1.0, 2.0), (2.0, 2.0), (0.0, 4.0)];

pub fn compose(rate: f32) -> Vec<f32> {
    let bar = BEAT * 4.0;
    let mut r = Rng::new(1000);
    let mut t = Tape { rate, dry: vec![0.0; (BARS as f32 * bar * rate) as usize] };
    // The drone: D and A, bowed over and over, never quite together.
    for i in 0..BARS / 2 {
        let at = i as f32 * bar * 2.0;
        t.voice(at, bar * 2.0, -12.0, 0.12, i as f32);
        t.voice(at + BEAT * 0.5, bar * 2.0, -5.03, 0.06, i as f32 + 3.0);
        if i % 2 == 0 {
            t.voice(at, bar * 2.0, -23.95, 0.14, 1.0);
        }
    }
    // The singers. The second goes a fifth below, and crosses above for the rising phrase.
    for (at, tune, other, vol) in [(4, CALL, -7.0, 0.085), (10, RISE, 7.0, 0.07), (14, REST, -7.0, 0.085), (22, CALL, -7.0, 0.085), (26, REST, 7.0, 0.06)] {
        let mut b = at as f32 * bar;
        for &(semi, beats) in tune {
            let len = beats * BEAT;
            t.voice(b, len * 0.92, semi, vol, b);
            t.voice(b + 0.04, len * 0.92, semi + other, vol * 0.8, b + 5.0);
            b += len;
        }
    }
    // Strings, mostly when nobody sings.
    const FIGURES: [&[(f32, f32)]; 4] = [&[(0.0, 0.0), (7.0, 1.0), (12.0, 1.5), (14.0, 2.0)], &[(-5.0, 0.0), (7.0, 1.0), (11.0, 2.0)], &[(-1.0, 0.0), (6.0, 1.0), (14.0, 1.5), (11.0, 3.0)], &[(2.0, 0.0), (9.0, 1.0), (16.0, 2.0), (14.0, 2.5)]];
    for (i, b) in [0, 1, 2, 3, 8, 9, 13, 18, 19, 20, 21, 25, 30, 31, 32, 33].into_iter().enumerate() {
        for &(semi, beat) in FIGURES[[0, 1, 0, 2, 3, 1, 2, 0, 3, 0, 2, 1, 0, 2, 1, 0][i]] {
            t.pluck(b as f32 * bar + beat * BEAT + r.range(0.0, 0.05), semi, r.range(0.16, 0.26), &mut r);
        }
    }
    hall(&t.dry, rate)
}

/// The same in a stone hall, as loud as it can be.
fn hall(dry: &[f32], rate: f32) -> Vec<f32> {
    // Four echoes that feed themselves, smeared by two more.
    let n = dry.len();
    let mut wet = vec![0.0; n];
    for d in [0.0497, 0.0571, 0.0613, 0.0689] {
        let len = (d * rate) as usize;
        let (mut line, mut soft) = (vec![0.0f32; len], 0.0);
        for k in 0..n * 2 {
            // Twice round, so the start already carries the echo of the end.
            let y = line[k % len];
            soft += (y - soft) * 0.45;
            line[k % len] = dry[k % n] + soft * 0.86;
            if k >= n {
                wet[k - n] += y * 0.25;
            }
        }
    }
    for d in [0.0053, 0.0127] {
        let len = (d * rate) as usize;
        let mut line = vec![0.0f32; len];
        for (k, w) in wet.iter_mut().enumerate() {
            let y = line[k % len];
            line[k % len] = *w + y * 0.6;
            *w = y - 0.6 * line[k % len];
        }
    }
    let mut out: Vec<f32> = dry.iter().zip(&wet).map(|(d, w)| d * 0.6 + w * 0.5).collect();
    let top = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    out.iter_mut().for_each(|v| *v *= 0.9 / top);
    out
}

/// What the game opens with, after the way Inon Zur scored Fallout 3 but with a tune of our own: strings, brass and
/// drums, a low accordion and an ocarina, in a C minor that keeps turning to E flat major. It is as long as the
/// opening, and goes quiet when the words come.
pub fn theme(rate: f32) -> Vec<f32> {
    const BEAT: f32 = 0.72;
    const BAR: f32 = BEAT * 4.0;
    // Semitones above D, like everything here: C is -2.
    const CM: [f32; 4] = [-14.0, 5.0, 10.0, 13.0];
    const AB: [f32; 4] = [-18.0, 6.0, 10.0, 13.0];
    const EB: [f32; 4] = [-11.0, 5.0, 8.0, 13.0];
    const BB: [f32; 4] = [-16.0, 3.0, 8.0, 12.0];
    const FM: [f32; 4] = [-21.0, 6.0, 10.0, 15.0];
    const G: [f32; 4] = [-19.0, 5.0, 9.0, 12.0];
    const C: [f32; 4] = [-14.0, 5.0, 10.0, 14.0];
    let bars = [CM, CM, AB, G, CM, AB, EB, BB, CM, AB, FM, G, AB, BB, EB, CM, AB, FM, C, C, C, C];
    const LOW: &[(f32, f32)] = &[(-2.0, 3.0), (5.0, 1.0), (3.0, 2.0), (1.0, 2.0), (-2.0, 3.0), (-4.0, 1.0), (-3.0, 4.0)];
    const HIGH: &[(f32, f32)] = &[(99.0, 1.0), (17.0, 1.0), (22.0, 2.0), (20.0, 1.5), (18.0, 0.5), (17.0, 2.0), (99.0, 1.0), (13.0, 1.0), (20.0, 2.0), (17.0, 1.5), (15.0, 0.5), (15.0, 2.0)];
    const HORNS: &[(f32, f32)] = &[(-2.0, 2.0), (1.0, 1.0), (5.0, 1.0), (6.0, 3.0), (5.0, 1.0), (3.0, 2.0), (6.0, 2.0), (5.0, 3.0), (9.0, 1.0), (6.0, 2.0), (10.0, 2.0), (12.0, 3.0), (8.0, 1.0), (13.0, 4.0), (10.0, 2.0), (5.0, 2.0)];
    const LAST: &[(f32, f32)] = &[(10.0, 3.0), (8.0, 1.0), (6.0, 2.0), (3.0, 2.0), (2.0, 4.0), (-2.0, 4.0)];
    let mut r = Rng::new(2277);
    let mut t = Tape { rate, dry: vec![0.0; ((bars.len() as f32 * BAR + 3.0) * rate) as usize] };
    // How full it is, bar by bar.
    const SWELL: [f32; 22] = [0.35, 0.4, 0.45, 0.5, 0.65, 0.7, 0.75, 0.85, 1.0, 1.0, 1.05, 1.1, 1.15, 1.2, 1.1, 0.7, 0.5, 0.45, 0.45, 0.4, 0.3, 0.15];
    for (i, c) in bars.iter().enumerate() {
        let (at, vol) = (i as f32 * BAR, SWELL[i]);
        t.bow(at, BAR, c[0], 0.11 * vol, 500.0);
        t.bow(at, BAR, c[0] + 12.0, 0.08 * vol, 700.0);
        for s in &c[1..] {
            t.bow(at, BAR, *s, 0.05 * vol, 900.0 + 900.0 * vol);
        }
        // Kettledrums under the horns, and one far off before.
        let beats: &[(f32, f32)] = match i {
            0..=3 | 15..=17 => &[(0.0, 0.35)],
            4..=7 => &[(0.0, 0.5), (3.0, 0.3)],
            8..=13 => &[(0.0, 1.0), (1.5, 0.45), (2.0, 0.7), (3.0, 0.5), (3.5, 0.6)],
            14 => &[(0.0, 1.0), (2.0, 0.6)],
            _ => &[],
        };
        for (b, v) in beats {
            t.drum(at + b * BEAT, 0.42 * v, &mut r);
        }
    }
    let mut line = |bar: usize, tune: &[(f32, f32)], play: &mut dyn FnMut(&mut Tape, f32, f32, f32)| {
        let mut at = bar as f32 * BAR;
        for &(semi, beats) in tune {
            if semi < 99.0 {
                play(&mut t, at, beats * BEAT, semi);
            }
            at += beats * BEAT;
        }
    };
    line(0, LOW, &mut |t, at, len, s| t.accordion(at, len, s, 0.085));
    line(4, HIGH, &mut |t, at, len, s| t.ocarina(at, len, s, 0.13));
    line(8, HORNS, &mut |t, at, len, s| {
        t.brass(at, len, s, 0.17);
        t.brass(at + 0.015, len, s - 12.0, 0.13);
    });
    line(12, &HORNS[9..], &mut |t, at, len, s| t.bow(at, len, s + 12.0, 0.1, 2600.0));
    line(16, LAST, &mut |t, at, len, s| {
        t.accordion(at, len, s - 12.0, 0.06);
        t.ocarina(at, len, s + 12.0, 0.07);
    });
    hall(&t.dry, rate)
}

/// What the old radio plays: a slow song of our own in the manner of the nineteen-forties, for a crooning clarinet
/// over soft chords and a walking bass, heard through a small loudspeaker and a lot of dust.
pub fn radio(rate: f32) -> Vec<f32> {
    const BEAT: f32 = 0.82;
    // Chords as semitones above D, four beats each; the last pair repeats.
    const CHORDS: [[f32; 4]; 16] = [
        [0.0, 4.0, 7.0, 9.0], [-3.0, 4.0, 7.0, 13.0], [2.0, 5.0, 9.0, 12.0], [-5.0, 5.0, 9.0, 11.0], [0.0, 4.0, 7.0, 11.0], [0.0, 4.0, 7.0, 10.0], [5.0, 9.0, 12.0, 16.0], [5.0, 8.0, 12.0, 14.0],
        [0.0, 4.0, 7.0, 9.0], [-3.0, 4.0, 7.0, 13.0], [2.0, 6.0, 9.0, 12.0], [-5.0, 5.0, 9.0, 14.0], [0.0, 4.0, 7.0, 11.0], [5.0, 8.0, 12.0, 14.0], [2.0, 5.0, 9.0, 11.0], [0.0, 4.0, 7.0, 9.0],
    ];
    const TUNE: &[(f32, f32)] = &[
        (99.0, 1.0), (16.0, 1.0), (14.0, 0.5), (12.0, 1.5), (13.0, 2.5), (9.0, 1.5), (99.0, 1.0), (14.0, 1.0), (12.0, 0.5), (9.0, 1.5), (11.0, 4.0),
        (99.0, 1.0), (19.0, 1.0), (18.0, 0.5), (16.0, 1.5), (16.0, 2.5), (12.0, 1.5), (17.0, 3.0), (16.0, 1.0), (14.0, 4.0),
        (99.0, 1.0), (16.0, 1.0), (14.0, 0.5), (12.0, 1.5), (13.0, 2.5), (9.0, 1.5), (99.0, 1.0), (18.0, 1.0), (16.0, 0.5), (14.0, 1.5), (17.0, 4.0),
        (16.0, 2.0), (12.0, 2.0), (14.0, 2.0), (8.0, 2.0), (9.0, 1.5), (11.0, 0.5), (14.0, 2.0), (12.0, 4.0),
    ];
    let mut r = Rng::new(1941);
    let len = CHORDS.len() as f32 * 4.0 * BEAT + 3.0;
    let mut t = Tape { rate, dry: vec![0.0; (len * rate) as usize] };
    for (i, c) in CHORDS.iter().enumerate() {
        let at = i as f32 * 4.0 * BEAT;
        for (k, s) in c.iter().enumerate() {
            t.voice(at, 3.4 * BEAT, *s, 0.03, k as f32 * 2.0 + i as f32);
        }
        for beat in 0..4 {
            let at = at + beat as f32 * BEAT;
            // High enough for a small loudspeaker: any lower and only the rattle of the string comes through.
            t.strum(at, [c[0], c[1], c[2], c[1]][beat] - 12.0, 0.2, 2.6);
            if beat % 2 == 1 {
                c.iter().enumerate().for_each(|(k, s)| t.strum(at + k as f32 * 0.012, *s, 0.05, 5.0));
            }
        }
    }
    let mut b = 0.0;
    for &(semi, beats) in TUNE {
        if semi < 99.0 {
            t.reed(b * BEAT, beats * BEAT * 0.92, semi, 0.26);
        }
        b += beats;
    }
    // The loudspeaker has little bass or treble; the record crackles.
    let (mut low, mut high, mut pop) = (0.0f32, 0.0f32, 0.0f32);
    t.dry.iter().map(|x| {
        high += (x - high) * 0.5;
        low += (high - low) * 0.03;
        if r.chance(0.0003) {
            pop = r.range(-0.1, 0.1);
        }
        pop *= 0.7;
        ((high - low) * 1.5).tanh() * 0.8 + pop + r.range(-0.006, 0.006)
    }).collect()
}

#[cfg(test)]
mod tests {
    /// Written out for listening and measuring when RVK_SONG names a folder: 16-bit mono.
    #[test]
    fn the_songs_play() {
        for (name, s) in [("radio", super::radio(22050.0)), ("theme", super::theme(22050.0))] {
            assert!(s.iter().all(|v| v.abs() <= 1.0) && s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32 > 0.002, "{name}");
            if let Ok(p) = std::env::var("RVK_SONG") {
                std::fs::write(format!("{p}/{name}.raw"), s.iter().flat_map(|v| ((v * 32000.0) as i16).to_le_bytes()).collect::<Vec<_>>()).unwrap();
            }
        }
    }
}
