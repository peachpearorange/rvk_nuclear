//! Maths and small helpers used everywhere.
pub use glam::{EulerRot, IVec2, Mat3, Mat4, Quat, UVec2, Vec2, Vec3, Vec3Swizzles, Vec4};

pub fn default<T: Default>() -> T {
    T::default()
}
/// sRGB (as picked by eye) to the linear values that lighting needs.
pub fn srgb(r: f32, g: f32, b: f32) -> Vec3 {
    let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    Vec3::new(f(r), f(g), f(b))
}
pub fn print(s: &str) {
    #[cfg(target_arch = "wasm32")]
    web_sys::console::log_1(&s.into());
    #[cfg(not(target_arch = "wasm32"))]
    println!("{s}");
}

macro_rules! info {
    ($($a:tt)*) => { $crate::prelude::print(&format!($($a)*)) };
}
