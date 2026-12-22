//! How deep every point of a texture lies among its neighbours: 1 on top, towards 0 down in the cracks.
//! The shader keeps skylight and low sun out of there, which costs nothing as it rides in the colour's fourth channel.
use crate::gfx::Pixels;

/// A square that repeats.
struct Grid(usize, Vec<f32>);
impl Grid {
    fn at(&self, x: usize, y: usize) -> f32 {
        self.1[(y % self.0) * self.0 + x % self.0]
    }
    fn make(n: usize, f: impl Fn(usize, usize) -> f32) -> Grid {
        Grid(n, (0..n * n).map(|i| f(i % n, i / n)).collect())
    }
    fn halved(&self) -> Grid {
        Grid::make(self.0 / 2, |x, y| (self.at(x * 2, y * 2) + self.at(x * 2 + 1, y * 2) + self.at(x * 2, y * 2 + 1) + self.at(x * 2 + 1, y * 2 + 1)) / 4.0)
    }
    /// Averages over squares of 2r + 1.
    fn blurred(&self, r: usize) -> Grid {
        let n = self.0;
        let line = |g: &Grid| {
            let mut out = vec![0.0; n * n];
            for y in 0..n {
                let mut sum: f32 = (0..=2 * r).map(|x| g.at(n - r + x, y)).sum();
                for x in 0..n {
                    // Turned on its side, so that twice does both ways.
                    out[x * n + y] = sum / (2 * r + 1) as f32;
                    sum += g.at(x + r + 1, y) - g.at(n + x - r, y);
                }
            }
            Grid(n, out)
        };
        line(&line(self))
    }
}

/// Heights in texels from slopes, found coarsely first and then ever finer.
fn heights(sx: Grid, sy: Grid) -> Grid {
    let n = sx.0;
    let mut h = if n > 8 {
        let half = heights(sx.halved(), sy.halved());
        Grid::make(n, |x, y| half.at(x / 2, y / 2) * 2.0)
    } else {
        Grid::make(n, |_, _| 0.0)
    };
    for _ in 0..8 {
        h = Grid::make(n, |x, y| {
            let (l, u) = (x + n - 1, y + n - 1);
            let bend = (sx.at(x + 1, y) - sx.at(l, y) + sy.at(x, y + 1) - sy.at(x, u)) / 2.0;
            (h.at(x + 1, y) + h.at(l, y) + h.at(x, y + 1) + h.at(x, u) - bend) / 4.0
        });
    }
    h
}

/// Fill in the fourth channel of a colour texture, from its normals or else from how dark it is.
pub fn sink(col: &mut Pixels, nor: Option<&Pixels>) {
    let h = match nor {
        Some(p) => {
            let n = |x: usize, y: usize, c: usize| p.rgba[(y * p.w as usize + x) * 4 + c] as f32 / 127.5 - 1.0;
            let slope = |c: usize, s: f32| Grid::make(p.w as usize, |x, y| (s * n(x, y, c) / n(x, y, 2).max(0.2)).clamp(-3.0, 3.0));
            heights(slope(0, -1.0), slope(1, 1.0))
        }
        None => Grid::make(col.w as usize / 2, |x, y| {
            let i = (y * 2 * col.w as usize + x * 2) * 4;
            (col.rgba[i] as f32 + col.rgba[i + 1] as f32 + col.rgba[i + 2] as f32) / 765.0 * 9.0
        }),
    };
    let around = [2, 5, 14].map(|r| (r as f32, h.blurred(r)));
    let k = col.w as usize / h.0;
    for (i, px) in col.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % col.w as usize / k, i / col.w as usize / k);
        let deep: f32 = around.iter().map(|(r, b)| ((b.at(x, y) - h.at(x, y)) / r).max(0.0)).sum();
        px[3] = (255.0 / (1.0 + 2.2 * deep)) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grooves_are_dark() {
        // A flat square with a groove of slopes down and up again.
        let n = 64usize;
        let mut nor = vec![];
        for i in 0..n * n {
            let s = match i % n {
                20..24 => -90.0,
                24..28 => 90.0,
                _ => 0.0,
            };
            nor.extend([(127.5 - s) as u8, 127, 217, 255]);
        }
        let nor = Pixels { w: n as u32, h: n as u32, rgba: nor };
        let mut col = Pixels { w: 128, h: 128, rgba: vec![255; 128 * 128 * 4] };
        sink(&mut col, Some(&nor));
        let at = |x: usize| col.rgba[(64 * 128 + x) * 4 + 3];
        assert!(at(48) < 170 && at(100) > 235, "{} {}", at(48), at(100));
    }
}
