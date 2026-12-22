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
    // A stone hall: four echoes that feed themselves, smeared by two more.
    let n = t.dry.len();
    let mut wet = vec![0.0; n];
    for d in [0.0497, 0.0571, 0.0613, 0.0689] {
        let len = (d * rate) as usize;
        let (mut line, mut soft) = (vec![0.0f32; len], 0.0);
        for k in 0..n * 2 {
            // Twice round, so the start already carries the echo of the end.
            let y = line[k % len];
            soft += (y - soft) * 0.45;
            line[k % len] = t.dry[k % n] + soft * 0.86;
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
    let mut out: Vec<f32> = t.dry.iter().zip(&wet).map(|(d, w)| d * 0.6 + w * 0.5).collect();
    let top = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    out.iter_mut().for_each(|v| *v *= 0.9 / top);
    out
}
