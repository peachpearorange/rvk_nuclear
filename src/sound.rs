//! All sound effects are synthesised at startup, so there are no audio files.
use crate::city::Rng;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    Click, Shot, Rifle, Laser, Reload, Swing, Hit, Clang, Boom, Thunder, Pick, Growl, Beep,
    // these play over and over
    Wind, Rain, Music,
}

const RATE: f32 = 22050.0;
/// Always playing, and how loud at first.
const LOOPS: [(Sound, f32); 3] = [(Sound::Wind, 0.2), (Sound::Rain, 0.0), (Sound::Music, 0.22)];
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
    m.insert(Sound::Shot, wav(0.35, |t| lp(n(), 0.5) * (-t * 16.0).exp() * 1.4 + sin(t, 90.0) * (-t * 22.0).exp() * 0.7));
    m.insert(Sound::Rifle, wav(0.8, |t| lp(n(), 0.35) * (-t * 7.0).exp() * 1.7 + sin(t, 60.0) * (-t * 12.0).exp()));
    m.insert(Sound::Laser, wav(0.25, |t| sin(t, 1400.0 - t * 4200.0) * (-t * 12.0).exp() * 0.7));
    m.insert(Sound::Reload, wav(0.9, |t| n() * ((-(t - 0.1).abs() * 90.0).exp() + (-(t - 0.75).abs() * 90.0).exp()) * 0.6));
    m.insert(Sound::Swing, wav(0.25, |t| lp(n(), 0.12) * (t * 12.6).sin().max(0.0) * 1.3));
    m.insert(Sound::Hit, wav(0.16, |t| (sin(t, 110.0 - t * 300.0) + lp(n(), 0.3)) * (-t * 26.0).exp()));
    m.insert(Sound::Pick, wav(0.09, |t| sin(t, if t < 0.04 { 660.0 } else { 990.0 }) * 0.4));
    m.insert(Sound::Growl, wav(0.9, |t| (sin(t, 62.0 + 9.0 * sin(t, 5.0)).signum() * 0.35 + lp(n(), 0.2) * 0.5) * (t * 3.4).sin().max(0.0)));
    m.insert(Sound::Beep, wav(0.3, |t| if (t * 10.0) as i32 % 2 == 0 { sin(t, 880.0) * 0.4 } else { 0.0 }));
    // An iron bar on something hard: a knock, then the bar rings at pitches that don't agree.
    m.insert(Sound::Clang, wav(0.5, |t| n() * (-t * 140.0).exp() * 0.8 + [(523.0, 15.0), (1370.0, 11.0), (2210.0, 17.0), (3480.0, 24.0)].iter().map(|(f, d)| sin(t, *f) * (-t * d).exp() * 0.24).sum::<f32>()));
    m.insert(Sound::Boom, wav(1.8, |t| (lp(n(), 0.06 + 0.5 * (-t * 14.0).exp()) * 3.2 + sin(t, 52.0 - t * 12.0)) * (-t * 3.2).exp()));
    m.insert(Sound::Thunder, wav(4.0, |t| lp(n(), 0.025) * 6.0 * (t * 9.0).min(1.0) * (-t * 0.9).exp() * (0.6 + 0.4 * sin(t, 1.7) * sin(t, 0.6))));
    // Steady air with a thin whistle in it. Slow swells would sound like surf.
    let mut air = band(700.0, 3.0);
    m.insert(Sound::Wind, seamless(9.0, |t| lp(n(), 0.05) * 1.1 + air(n(), 1.0 + 0.25 * sin(t, 0.31) + 0.12 * sin(t, 0.83)) * 0.12));
    let mut hiss = 0.0;
    m.insert(Sound::Rain, seamless(5.0, |_| {
        let x = n();
        let y = x - hiss;
        hiss += y * 0.25;
        y * 0.16 + if n() > 0.996 { n() * 0.5 } else { 0.0 }
    }));
    m.insert(Sound::Music, crate::music::compose(RATE));
    m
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
        vol: f32,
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
            LOOPS.iter().for_each(|(l, vol)| s.start(*l, *vol, true));
            s
        }
        /// Loudness of something that plays over and over.
        pub fn set(&mut self, s: Sound, vol: f32) {
            self.voices.lock().unwrap().iter_mut().filter(|v| v.repeat == Some(s)).for_each(|v| v.vol = vol);
        }
        fn start(&mut self, s: Sound, vol: f32, repeat: bool) {
            if self._stream.is_some() {
                self.voices.lock().unwrap().push(Voice { data: self.all[&s].clone(), at: 0.0, vol, repeat: repeat.then_some(s) });
            }
        }
        pub fn play(&mut self, s: Sound, vol: f32) {
            self.start(s, vol, false);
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
        let mix = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut vs = voices.lock().unwrap();
            for frame in out.chunks_mut(ch) {
                let mut sum = 0.0;
                vs.retain_mut(|v| {
                    let i = v.at as usize;
                    let Some(&a) = v.data.get(i) else {
                        v.at = 0.0;
                        return v.repeat.is_some();
                    };
                    let b = v.data.get(i + 1).copied().unwrap_or(a);
                    sum += (a + (b - a) * v.at.fract()) * v.vol;
                    v.at += step;
                    true
                });
                frame.fill(sum.clamp(-1.0, 1.0));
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
                if let Some(g) = s.start(l, vol, true) {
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
        fn start(&self, s: Sound, vol: f32, repeat: bool) -> Option<GainNode> {
            let (c, all) = self.0.as_ref()?;
            let (src, gain) = (c.create_buffer_source().ok()?, c.create_gain().ok()?);
            src.set_buffer(all.get(&s));
            src.set_loop(repeat);
            gain.gain().set_value(vol);
            src.connect_with_audio_node(&gain).ok()?;
            gain.connect_with_audio_node(&c.destination()).ok()?;
            src.start().ok()?;
            Some(gain)
        }
        pub fn play(&mut self, s: Sound, vol: f32) {
            self.start(s, vol, false);
        }
        /// Browsers keep a page silent until it is clicked.
        pub fn wake(&self) {
            if let Some((c, _)) = &self.0 {
                let _ = c.resume();
            }
        }
    }
}
pub use out::Sounds;
