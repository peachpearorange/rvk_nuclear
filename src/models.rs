//! stub
use crate::geo::*;
use crate::gfx::*;
use crate::prelude::*;
use std::collections::HashMap;
#[derive(Default)]
pub struct Models(HashMap<&'static str, usize>);
impl Models {
    pub fn get(&mut self, gfx: &mut Gfx, name: &'static str) -> usize {
        *self.0.entry(name).or_insert_with(|| {
            let mut a = Rigged::default();
            a.geo.m(Mat::Metal).block(Vec3::Y * 0.2, Vec3::splat(0.2), Quat::IDENTITY, Vec3::splat(0.3));
            gfx.add_model(&[a, Rigged::default()])
        })
    }
}
