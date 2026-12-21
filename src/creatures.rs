use crate::npc::*;
use crate::prelude::*;
pub fn pose(_k: Kind, _a: Act, _t: f32, _id: u64, out: &mut Vec<Mat4>) -> &'static str {
    out.push(Mat4::IDENTITY);
    "beam"
}
