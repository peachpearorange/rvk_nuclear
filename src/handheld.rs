//! The games console that shows your items, the map and your perks. It runs on plutonium.
use crate::input::{Input, Key};
use crate::player::Mode;
use crate::prelude::*;

/// Half the size of the screen. Its middle is where the model has its origin.
pub const SCREEN: Vec2 = Vec2::new(0.2, 0.1125);
/// Moving parts, as bones of the model.
pub const PARTS: usize = 11;
/// Middles of what moves: body, left stick, cross, right stick, A, B, X, Y, L, R, home.
pub const AT: [Vec3; PARTS] = [
    Vec3::ZERO,
    Vec3::new(-0.266, 0.062, 0.0),
    Vec3::new(-0.266, -0.04, 0.0),
    Vec3::new(0.266, -0.04, 0.0),
    Vec3::new(0.29, 0.062, 0.0),
    Vec3::new(0.266, 0.038, 0.0),
    Vec3::new(0.266, 0.086, 0.0),
    Vec3::new(0.242, 0.062, 0.0),
    Vec3::new(-0.255, 0.137, -0.02),
    Vec3::new(0.255, 0.137, -0.02),
    Vec3::new(0.25, -0.1, 0.0),
];
/// Held close and drawn small, so it does not reach into walls.
const SCALE: f32 = 0.4;
/// Half of everything, and the middle of it: the generator sits on top.
const HALF: Vec2 = Vec2::new(0.311, 0.18);
const MID: f32 = 0.045;

#[derive(Default)]
pub struct Handheld {
    /// 0 put away, 1 in front of you.
    pub up: f32,
    /// What it shows, also while being put away.
    pub page: Mode,
    /// Tilt of the two sticks and the cross: right and up.
    left: Vec2,
    cross: Vec2,
    right: Vec2,
    /// How far each of `PARTS` is pushed in. Sticks and body stay 0.
    push: [f32; PARTS],
}
impl Handheld {
    /// Whatever you press, the console's own controls do too.
    pub fn step(&mut self, keys: &Input, mode: Mode, dt: f32) {
        let open = matches!(mode, Mode::Items | Mode::Map | Mode::Perks | Mode::Quests);
        if open {
            self.page = mode;
        }
        self.up = (self.up + dt / if open { 0.35 } else { -0.35 }).clamp(0.0, 1.0);
        let on = |k: Key| (open && (keys.pressed(k) || keys.just_pressed(k))) as i32 as f32;
        // There at once, and back a little slower, so that a tap can be seen.
        let back = (-dt * 14.0).exp();
        let follow = |v: &mut f32, to: f32| *v = if to != 0.0 { to } else { *v * back };
        let stick = |v: &mut Vec2, x: f32, y: f32| {
            follow(&mut v.x, x);
            follow(&mut v.y, y);
        };
        stick(&mut self.left, on(Key::KeyD) - on(Key::KeyA), on(Key::KeyW) - on(Key::KeyS));
        stick(&mut self.cross, on(Key::ArrowRight) - on(Key::ArrowLeft), on(Key::ArrowUp) - on(Key::ArrowDown));
        let mouse = if mode == Mode::Map { (keys.mouse / 25.0).clamp(Vec2::NEG_ONE, Vec2::ONE) } else { Vec2::ZERO };
        let wheel = if open { keys.wheel.clamp(-1.0, 1.0) } else { 0.0 };
        stick(&mut self.right, mouse.x, if wheel != 0.0 { wheel } else { -mouse.y });
        let drag = (mode == Mode::Map && keys.button[0]) as i32 as f32;
        let push = [on(Key::KeyE).max(on(Key::Enter)), on(Key::Tab).max(on(Key::Escape)), on(Key::KeyX), on(Key::Space), on(Key::KeyQ), drag, on(Key::KeyM)];
        for (v, to) in self.push[4..].iter_mut().zip(push) {
            follow(v, to);
        }
    }
    /// 0 to 1, starting and stopping gently.
    pub fn raised(&self) -> f32 {
        self.up * self.up * (3.0 - 2.0 * self.up)
    }
    /// How far away it is held to fill the view.
    fn reach(fov: f32, aspect: f32) -> f32 {
        HALF.y.max(HALF.x / aspect) * SCALE * 1.03 / (fov / 2.0).tan()
    }
    /// Width of its screen when held up, as a share of the window's height.
    pub fn width(fov: f32, aspect: f32) -> f32 {
        SCREEN.x * SCALE / (Self::reach(fov, aspect) * (fov / 2.0).tan())
    }
    /// From the model to the space in front of the eye.
    pub fn place(&self, fov: f32, aspect: f32) -> Mat4 {
        let away = 1.0 - self.raised();
        let at = Vec3::new(0.0, -MID * SCALE - 0.2 * away, -Self::reach(fov, aspect));
        Mat4::from_scale_rotation_translation(Vec3::splat(SCALE), Quat::from_rotation_x(-0.9 * away), at)
    }
    pub fn bones(&self) -> [Mat4; PARTS] {
        std::array::from_fn(|i| {
            let tilt = match i {
                1 => self.left * 0.42,
                2 => self.cross * 0.13,
                3 => self.right * 0.42,
                _ => Vec2::ZERO,
            };
            let way = if i == 8 || i == 9 { Vec3::NEG_Y * 0.006 } else { Vec3::NEG_Z * 0.0055 };
            Mat4::from_translation(AT[i] + way * self.push[i]) * Mat4::from_quat(Quat::from_euler(EulerRot::XYZ, -tilt.y, tilt.x, 0.0)) * Mat4::from_translation(-AT[i])
        })
    }
}
