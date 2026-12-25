//! Verkstæðið: those who can mend anything, at the door of the old school for ship's engineers. The ones in armour
//! are working off what they owe.
use crate::blast::Blast;
use crate::buildings::*;
use crate::city::*;
use crate::details::Kit;
use crate::geo::*;
use crate::kit::{At, write};
use crate::notes::NOTES;
use crate::npc::Who;
use crate::prelude::*;

pub const NAME: &str = "Verkstæðið";
const HOUSE: &str = "Fjöltækniskóli Íslands";

/// The middle of its front door, and the way out.
pub fn door(city: &City, blast: &Blast) -> (Vec2, Vec2) {
    Plan::new(city, blast, city.named(HOUSE)).front(city)
}
/// At the door, +z pointing out.
fn frame(city: &City, (p, out): (Vec2, Vec2)) -> At<'_> {
    At { city, p, yaw: out.x.atan2(out.y), level: None }
}
/// Who is there, and where they stand.
pub fn people(city: &City, door: (Vec2, Vec2)) -> [(Who, Vec3); 3] {
    [(Who::Thordis, 4.2, 3.2), (Who::Suit(0), 1.9, 1.8), (Who::Suit(1), -1.9, 1.8)].map(|(w, x, z)| {
        let p = frame(city, door).xz(x, z);
        (w, up(p, city.ground(p) + 0.1))
    })
}
/// The sign over the door, the workbench, and the desk with somebody's bill on it.
pub fn build(city: &City, door: (Vec2, Vec2), out: &mut Built) {
    let mut k = Kit { at: frame(city, door), r: Rng::new(1140), out, id: (1 << 40) + 3900, who: None };
    k.solid(Mat::Iron, [0.0, 3.1, 0.14], [1.9, 0.32, 0.04], 0.0, Vec3::splat(0.3));
    let q = Quat::from_rotation_y(k.at.yaw);
    let o = k.at.g(-1.6, 3.32, 0.14) + q * Vec3::Z * 0.055;
    write(k.out.g(Mat::Paint), &mut k.r, &NAME.to_uppercase(), o, q * Vec3::X, Vec3::Y, 0.36, 4.0, Vec3::splat(0.75));
    k.prop("workbench", -4.6, 1.0, 0.0, PropKind::Bench, Vec2::new(0.66, 0.38), 0.96);
    k.prop("desk", 4.2, 1.6, 0.0, PropKind::Scenery, Vec2::new(1.0, 0.48), 0.79);
    let bill = NOTES.iter().position(|n| n.place == NAME).expect("bill");
    k.lift("clipboard", 4.5, 0.81, 1.7, 0.2, PropKind::Note(bill), Vec2::ZERO, 0.0, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Nobody and nothing stands in a wall, and there is room to walk up to all of it.
    #[test]
    fn there_is_room_at_the_door() {
        let (city, blast, _) = crate::world::make();
        let d = door(&city, &blast);
        for (x, z) in [(4.2, 3.2), (1.9, 1.8), (-1.9, 1.8), (-4.6, 1.0), (-4.6, 2.0), (4.2, 1.6), (0.0, 4.0)] {
            let p = frame(&city, d).xz(x, z);
            assert!(city.building_at(p).is_none() && (city.ground(p) - city.ground(d.0)).abs() < 0.8, "{x} {z}");
        }
    }
}
