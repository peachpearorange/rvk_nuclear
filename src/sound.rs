//! All sound effects are synthesised at startup, so there are no audio files.
use crate::city::Rng;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    Click, Shot, Rifle, Laser, Reload, Swing, Hit, Pick, Growl, Beep, Wind,
}

const RATE: f32 = 22050.0;
fn wav(len: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(len * RATE) as u32).map(|i| f(i as f32 / RATE).clamp(-1.0, 1.0)).collect()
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
    // Loops seamlessly: every modulation has a whole number of cycles in 8 s.
    m.insert(Sound::Wind, wav(8.0, |t| lp(n(), 0.035 + 0.02 * sin(t, 0.25)) * (0.9 + 0.5 * sin(t, 0.125) + 0.3 * sin(t, 0.375))));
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
        repeat: bool,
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
            s.start(Sound::Wind, 0.5, true);
            s
        }
        fn start(&mut self, s: Sound, vol: f32, repeat: bool) {
            if self._stream.is_some() {
                self.voices.lock().unwrap().push(Voice { data: self.all[&s].clone(), at: 0.0, vol, repeat });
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
                        return v.repeat;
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

    pub struct Sounds(Option<(AudioContext, HashMap<Sound, AudioBuffer>)>);
    impl Sounds {
        pub fn new() -> Sounds {
            let s = Sounds(AudioContext::new().ok().map(|c| {
                let all = synth()
                    .into_iter()
                    .filter_map(|(k, v)| {
                        let b = c.create_buffer(1, v.len() as u32, RATE).ok()?;
                        b.copy_to_channel(&v, 0).ok()?;
                        Some((k, b))
                    })
                    .collect();
                (c, all)
            }));
            s.start(Sound::Wind, 0.5, true);
            s
        }
        fn start(&self, s: Sound, vol: f32, repeat: bool) -> Option<()> {
            let (c, all) = self.0.as_ref()?;
            let (src, gain) = (c.create_buffer_source().ok()?, c.create_gain().ok()?);
            src.set_buffer(all.get(&s));
            src.set_loop(repeat);
            gain.gain().set_value(vol);
            src.connect_with_audio_node(&gain).ok()?;
            gain.connect_with_audio_node(&c.destination()).ok()?;
            src.start().ok()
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
