//! All sound effects are synthesised at startup, so there are no audio files.
use crate::city::Rng;
use bevy::audio::{PlaybackMode, Volume};
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sound {
    Click, Shot, Rifle, Laser, Reload, Swing, Hit, Pick, Growl, Beep, Wind,
}
#[derive(Resource)]
pub struct Sounds(HashMap<Sound, Handle<AudioSource>>);
impl Sounds {
    pub fn play(&self, cmd: &mut Commands, s: Sound, vol: f32) {
        cmd.spawn((AudioPlayer(self.0[&s].clone()), PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(vol), ..default() }));
    }
}

const RATE: f32 = 22050.0;
fn wav(len: f32, mut f: impl FnMut(f32) -> f32) -> AudioSource {
    let n = (len * RATE) as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 2);
    b.extend(b"RIFF");
    b.extend((36 + n * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1, 0, 1, 0]);
    b.extend((RATE as u32).to_le_bytes());
    b.extend((RATE as u32 * 2).to_le_bytes());
    b.extend([2, 0, 16, 0]);
    b.extend(b"data");
    b.extend((n * 2).to_le_bytes());
    for i in 0..n {
        b.extend(((f(i as f32 / RATE).clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
    }
    AudioSource { bytes: b.into() }
}

pub struct SoundPlugin;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, |mut cmd: Commands, mut a: ResMut<Assets<AudioSource>>| {
            let mut r = Rng::new(3);
            let mut n = move || r.range(-1.0, 1.0);
            let sin = |t: f32, f: f32| (t * f * std::f32::consts::TAU).sin();
            let mut low = 0.0;
            let mut lp = move |x: f32, k: f32| {
                low += (x - low) * k;
                low
            };
            let mut m = HashMap::new();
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
            let s = Sounds(m.into_iter().map(|(k, v)| (k, a.add(v))).collect());
            cmd.spawn((AudioPlayer(s.0[&Sound::Wind].clone()), PlaybackSettings { mode: PlaybackMode::Loop, volume: Volume::Linear(0.5), ..default() }));
            cmd.insert_resource(s);
        });
    }
}
