//! Keys, buttons and mouse movement since the last frame.
use crate::prelude::*;
pub use winit::keyboard::KeyCode as Key;

#[derive(Default)]
pub struct Input {
    held: Vec<Key>,
    pressed: Vec<Key>,
    /// Left, right.
    pub button: [bool; 2],
    pub click: bool,
    pub mouse: Vec2,
    pub wheel: f32,
}
impl Input {
    pub fn set(&mut self, k: Key, down: bool) {
        if down && !self.held.contains(&k) {
            self.held.push(k);
            self.pressed.push(k);
        } else if !down {
            self.held.retain(|h| *h != k);
        }
    }
    pub fn pressed(&self, k: Key) -> bool {
        self.held.contains(&k)
    }
    pub fn just_pressed(&self, k: Key) -> bool {
        self.pressed.contains(&k)
    }
    /// Forget everything that lasts only one frame.
    pub fn end(&mut self) {
        self.pressed.clear();
        (self.click, self.mouse, self.wheel) = (false, Vec2::ZERO, 0.0);
    }
    pub fn release_all(&mut self) {
        self.held.clear();
        self.button = [false; 2];
    }
}
