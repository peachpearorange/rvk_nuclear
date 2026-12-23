//! Finding a way round what is in the way, a little each frame so that no frame gets long.
use crate::city::City;
use crate::geo::Solids;
use crate::npc::Stats;
use crate::player::slide;
use crate::prelude::*;
use glam::IVec3;
use std::collections::{BinaryHeap, HashSet};

/// Places looked at in a second, and before giving up.
const EACH: f32 = 2400.0;
const MOST: usize = 2400;
/// Metres from one to the next.
const STEP: f32 = 0.6;

struct Node {
    at: Vec3,
    from: usize,
    walked: f32,
    left: f32,
}
pub struct Search {
    pub who: u64,
    goal: Vec3,
    /// Radius and height.
    size: (f32, f32),
    nodes: Vec<Node>,
    /// Most promising last: how long the whole way would be in millimetres, and which node.
    open: BinaryHeap<(i32, usize)>,
    seen: HashSet<IVec3>,
    pub done: usize,
    pub most: usize,
}
fn square(p: Vec3) -> IVec3 {
    (p / Vec3::new(0.5, 1.5, 0.5)).round().as_ivec3()
}
impl Search {
    pub fn new(who: u64, from: Vec3, goal: Vec3, st: &Stats) -> Search {
        let mut s = Search { who, goal, size: (st.radius, st.height), nodes: vec![], open: default(), seen: default(), done: 0, most: MOST };
        s.add(from, 0, 0.0);
        s
    }
    fn add(&mut self, at: Vec3, from: usize, walked: f32) {
        let left = at.distance(self.goal);
        self.open.push((-((walked + left * 1.3) * 1000.0) as i32, self.nodes.len()));
        self.nodes.push(Node { at, from, walked, left });
    }
    /// Look a bit further. Once it is known: does it lead all the way, and the way there or as near as one can get.
    pub fn step(&mut self, city: &City, solids: &Solids, dt: f32) -> Option<(bool, Vec<Vec3>)> {
        for _ in 0..(EACH * dt).ceil() as usize {
            let next = self.open.pop().filter(|_| self.done < self.most);
            let end = match next {
                Some((_, i)) if self.nodes[i].left < 1.2 => i,
                Some((_, i)) => {
                    if self.seen.insert(square(self.nodes[i].at)) {
                        self.done += 1;
                        self.spread(i, city, solids);
                    }
                    continue;
                }
                None => (0..self.nodes.len()).min_by(|a, b| self.nodes[*a].left.total_cmp(&self.nodes[*b].left))?,
            };
            let mut way = vec![];
            let mut i = end;
            while i != 0 {
                way.push(self.nodes[i].at);
                i = self.nodes[i].from;
            }
            way.reverse();
            return Some((self.nodes[end].left < 1.2, way));
        }
        None
    }
    fn spread(&mut self, i: usize, city: &City, solids: &Solids) {
        let (from, walked) = (self.nodes[i].at, self.nodes[i].walked);
        for k in 0..8 {
            let d = Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * STEP;
            if self.seen.contains(&square(from + Vec3::new(d.x, 0.0, d.y))) {
                continue;
            }
            // The same steps as when walking, so what is found can be walked.
            let q = slide(city, solids, from, d, self.size.0, self.size.1);
            let y = solids.floor(city, q.xz(), q.y + 0.5);
            let q = q.with_y(y);
            let far = q.xz().distance(from.xz());
            if far < STEP * 0.5 || from.y - y > 2.5 || city.water(q.xz()).is_some_and(|w| y <= w - 0.7) || self.seen.contains(&square(q)) {
                continue;
            }
            self.add(q, i, walked + far);
        }
    }
}
