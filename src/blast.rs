//! What a nuclear explosion did to the city.
//!
//! A 15 kt surface burst at the north end of the airport runway. Physically inspired, tuned for a
//! Fallout-like spread of ruins:
//!  1. Overpressure from the Kinney-Graham blast curve, reduced by hills and buildings in the way.
//!  2. Heat ignites timber-framed houses close in; fire then spreads house to house downwind.
//!  3. Each building's damage = pressure against what its construction can take, plus fire, plus decay.
//!  4. The burst digs a crater (Glasstone & Dolan scaling), and fallout drifts downwind.
use crate::city::*;
use crate::prelude::*;
use std::collections::HashMap;

pub const YIELD_KT: f32 = 15.0;
const WIND: Vec2 = Vec2::new(0.83, -0.55); // blowing towards the east-north-east

#[derive(Clone, Copy, Default, Debug)]
pub struct Damage {
    /// Peak overpressure, psi.
    pub psi: f32,
    /// 0 = untouched, 1 = collapsed.
    pub amount: f32,
    pub burned: bool,
}

pub struct Blast {
    pub zero: Vec2,
    pub crater_r: f32,
    /// The survivors keep the church swept clean.
    pub clean: Vec2,
    pub damage: Vec<Damage>,
}

/// Kinney-Graham peak overpressure in psi at range r metres. Half the yield goes into blast,
/// and a surface burst reflects off the ground (x1.8).
pub fn overpressure(r: f32) -> f32 {
    let z = r.max(20.0) / (YIELD_KT * 1.0e6 * 0.5 * 1.8).cbrt();
    let s = |d: f32| (1.0 + (z / d).powi(2)).sqrt();
    14.7 * 808.0 * (1.0 + (z / 4.5).powi(2)) / (s(0.048) * s(0.32) * s(1.35))
}

/// Heat on an exposed surface, cal/cm2.
fn heat(r: f32) -> f32 {
    let km = (r / 1000.0).max(0.05);
    3.07 * 0.18 * YIELD_KT * (-0.1 * km).exp() / (km * km)
}

pub fn simulate(city: &mut City) -> Blast {
    let zero = city.place("Reykjavíkurflugvöllur");
    let crater_r = 18.3 * YIELD_KT.powf(0.3) * 1.15;

    // Coarse grid of buildings, for shielding and fire spread.
    let cell = |p: Vec2| (p / 40.0).floor().as_ivec2();
    let mut grid: HashMap<IVec2, Vec<usize>> = HashMap::new();
    for (i, b) in city.buildings.iter().enumerate() {
        grid.entry(cell(b.centre)).or_default().push(i);
    }

    // What has been added to the map changes nothing in the old one.
    let old = city.phases()[0].buildings.end;
    let mut damage = vec![Damage::default(); city.buildings.len()];
    for (i, b) in city.buildings.iter().enumerate() {
        let to = zero - b.centre;
        let (r, dir) = (to.length(), to.normalize_or_zero());
        // Buildings standing between this one and the burst soak up some of the wave...
        let mut blocked = 0.0;
        for k in 1..4 {
            let near = grid.get(&cell(b.centre + dir * 40.0 * k as f32));
            blocked += near.map_or(0.0, |v| v.iter().filter(|j| i >= old || **j < old).map(|&j| city.buildings[j].area * city.buildings[j].levels as f32).sum::<f32>());
        }
        let mut psi = overpressure(r) * (1.0 - (blocked / 12000.0).min(0.22));
        // ...and so does a hill that hides the fireball.
        let (h0, h1) = (city.ground(b.centre) + 3.0 * b.levels as f32, city.ground(zero) + 60.0);
        let hidden = (1..20).any(|k| {
            let t = k as f32 / 20.0;
            city.ground(b.centre + to * t) > h0 + (h1 - h0) * t
        });
        if hidden {
            psi *= 0.78;
        }
        damage[i].psi = psi;
        let mut rng = Rng::new(i as u64 + 77);
        damage[i].burned = heat(r) * if hidden { 0.3 } else { 1.0 } > if b.mat == "iron" { rng.range(6.0, 14.0) } else { rng.range(14.0, 40.0) };
    }

    // Fire jumps between close neighbours, further with the wind behind it.
    let mut rngs = [Rng::new(9), Rng::new(10)];
    for _ in 0..5 {
        let burning: Vec<usize> = (0..damage.len()).filter(|&i| damage[i].burned).collect();
        for i in burning {
            let (c, rng) = (city.buildings[i].centre, &mut rngs[(i >= old) as usize]);
            for g in [IVec2::ZERO, IVec2::X, -IVec2::X, IVec2::Y, -IVec2::Y] {
                for &j in grid.get(&(cell(c) + g)).into_iter().flatten().filter(|j| (i < old) == (**j < old)) {
                    let d = city.buildings[j].centre - c;
                    let reach = 13.0 + 9.0 * d.normalize_or_zero().dot(WIND);
                    let fuel = if city.buildings[j].mat == "iron" { 0.16 } else { 0.05 };
                    if d.length() < reach && rng.chance(fuel) {
                        damage[j].burned = true;
                    }
                }
            }
        }
    }

    for (i, b) in city.buildings.iter().enumerate() {
        let mut rng = Rng::new(i as u64 + 5);
        // Collapse pressure. Icelandic concrete is built for earthquakes; timber frames are not.
        let strength = match b.mat.as_str() {
            "iron" => 5.6,
            "glass" => 9.0,
            _ => 10.5,
        } * rng.range(0.7, 1.4);
        let d = &mut damage[i];
        let fire = match (d.burned, b.mat.as_str()) {
            (true, "iron") => 0.3,
            (true, _) => 0.12,
            _ => 0.0,
        };
        let decay = rng.range(0.05, 0.3);
        d.amount = (d.psi / strength + fire + decay).min(1.5);
    }

    // Crater: a parabolic bowl with a raised rim.
    let depth = crater_r * 0.42;
    for j in 0..city.nz {
        for i in 0..city.nx {
            let p = Vec2::new(i as f32, j as f32) * city.step + city.lo();
            let q = p.distance(zero) / crater_r * (0.92 + 0.16 * noise(p / 14.0, 3));
            let h = &mut city.height[j * city.nx + i];
            if q < 1.0 {
                *h += -depth * (1.0 - q * q) + 4.0 * q * q;
                *h = h.max(0.6); // stays above the sea
            } else if q < 2.2 {
                *h += 4.0 * ((2.2 - q) / 1.2).powi(2);
            }
        }
    }
    let (mut c, mut f) = (0, 0);
    for d in &damage {
        c += (d.amount >= 1.0) as u32;
        f += d.burned as u32;
    }
    info!("blast: {} buildings, {c} collapsed, {f} burned", damage.len());
    Blast { zero, crater_r, clean: city.place("Hallgrímskirkja"), damage }
}

impl Blast {
    /// Background radiation in rads per second.
    pub fn rads(&self, p: Vec2) -> f32 {
        if p.distance(self.clean) < 60.0 {
            return 0.0;
        }
        let d = p - self.zero;
        let r = d.length();
        let crater = 14.0 * (-(r / (self.crater_r * 2.2)).powi(2)).exp();
        // Fallout plume, patchy because it came down as rain.
        let (along, across) = (d.dot(WIND), d.perp_dot(WIND));
        let width = 60.0 + along.max(0.0) * 0.22;
        let patch = ((noise(p / 55.0, 21) - 0.45) * 5.0).clamp(0.0, 1.0);
        let plume = if along > 0.0 { 3.5 * (-(across / width).powi(2)).exp() * (-along / 900.0).exp() * patch } else { 0.0 };
        let total = crater + plume;
        if total < 0.25 { 0.0 } else { total }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blast_curve_matches_published_values() {
        // Glasstone & Dolan, 15 kt surface burst: roughly 5 psi near 1.1 km, 2 psi near 1.9 km.
        assert!((4.0..7.0).contains(&overpressure(1050.0)), "{}", overpressure(1050.0));
        assert!((1.3..2.7).contains(&overpressure(1900.0)), "{}", overpressure(1900.0));
    }
    #[test]
    fn damage_falls_off_with_distance() {
        let mut city = City::load();
        let b = simulate(&mut city);
        let share = |lo: f32, hi: f32| {
            let v: Vec<bool> = city.buildings.iter().zip(&b.damage).filter(|(x, _)| (lo..hi).contains(&x.centre.distance(b.zero))).map(|(_, d)| d.amount >= 1.0).collect();
            v.iter().filter(|x| **x).count() as f32 / v.len() as f32
        };
        let s = [share(200.0, 700.0), share(700.0, 1200.0), share(1200.0, 1700.0), share(1700.0, 2600.0)];
        println!("collapsed by ring: {s:?}");
        assert!(s[0] > s[1] && s[1] > s[2] && s[2] >= s[3]);
    }
}
