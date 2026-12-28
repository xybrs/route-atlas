//! What the light needs to know about the ground: which way it faces, how much sky it sees, and what lies in shadow.

use crate::{Grid, Ground, smooth};

/// Four numbers for every height of a grid: how far the ground leans east and south, how much open sky it sees, and
/// one to spare. Graphics cards like fours.
pub struct Shading {
    pub near: Vec<f32>,
    pub far: Vec<f32>,
}

impl Ground {
    pub fn shading(&self) -> Shading {
        // Hollows see less of the sky than ridges do. Compare each spot with its close and its wider surroundings.
        let close = self.near.blurred(110.0, 2);
        let wide = self.near.blurred(480.0, 4);
        let sky = |i: usize| {
            let h = self.near.heights[i];
            (1.0 - (close[i] - h) / 95.0 * 0.42 - (wide[i] - h) / 420.0 * 0.42).clamp(0.42, 1.12)
        };
        Shading { near: self.near.facing(sky), far: self.far.facing(|_| 1.0) }
    }

    /// How sunlit each point of the detailed square is, from 0 to 255. The sun is a direction: east, north and up.
    ///
    /// One sweep across the grid, away from the sun. Each row carries the height of the shadow that falls on it.
    pub fn shadow(&self, [east, north, up]: [f64; 3]) -> Vec<u8> {
        let Grid { n, step, heights, .. } = &self.near;
        let (n, step) = (*n, *step);
        let mut lit = vec![0; n * n];
        if up <= -0.02 {
            return lit;
        }
        let rise = up.max(0.002) / east.hypot(north).max(1e-4);
        let by_row = north.abs() >= east.abs();
        // Towards the sun, in rows or columns, with the drift the other way.
        let (major, minor) = if by_row { (-north, east) } else { (east, -north) };
        let drift = minor / major.abs().max(1e-12);
        let fall = 1f64.hypot(drift) * step * rise;
        let soft = 9.0 + step * 0.55;
        let index = |sweep: usize, along: usize| if by_row { sweep * n + along } else { along * n + sweep };
        let (mut last, mut shadow) = (vec![-1e6_f64; n], vec![-1e6_f64; n]);
        for k in 0..n {
            let sweep = if major > 0.0 { n - 1 - k } else { k };
            let before = if major > 0.0 { sweep + 1 } else { sweep.wrapping_sub(1) };
            for (along, shade) in shadow.iter_mut().enumerate() {
                let i = index(sweep, along);
                let h = heights[i] as f64;
                let mut top = -1e6;
                if k > 0 {
                    let from = (along as f64 + drift).clamp(0.0, n as f64 - 1.001);
                    let (a, f) = (from as usize, from.fract());
                    let edge = |a: usize| last[a].max(heights[index(before, a)] as f64);
                    top = edge(a) * (1.0 - f) + edge(a + 1) * f - fall;
                }
                *shade = top;
                lit[i] = (255.0 * smooth(((h - top + soft) / (2.0 * soft)).clamp(0.0, 1.0))) as u8;
            }
            std::mem::swap(&mut last, &mut shadow);
        }
        lit
    }
}

impl Grid {
    fn facing(&self, sky: impl Fn(usize) -> f32) -> Vec<f32> {
        let (n, step) = (self.n, self.step);
        let mut out = Vec::with_capacity(n * n * 4);
        for row in 0..n {
            for column in 0..n {
                let i = row * n + column;
                let (left, right) = (i - (column > 0) as usize, i + (column < n - 1) as usize);
                let (up, down) = (if row > 0 { i - n } else { i }, if row < n - 1 { i + n } else { i });
                let rise = |a: usize, b: usize| (self.heights[b] - self.heights[a]) as f64;
                let east = rise(left, right) / ((right - left) as f64 * step);
                let south = rise(up, down) / (((down - up) / n) as f64 * step);
                let length = (east * east + south * south + 1.0).sqrt();
                out.extend([(-east / length) as f32, (-south / length) as f32, sky(i), 1.0]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::grid::tests::ground;

    #[test]
    fn a_wall_throws_its_shadow_away_from_the_sun() {
        // A wall 300 m high along x = 0. With the sun in the east at 45 degrees, its shadow is 300 m long to the west.
        let g = ground(|x, _| if x.abs() < 15.0 { 1300.0 } else { 1000.0 });
        let lit = g.shadow([0.6, 0.0, 0.6]);
        let at = |x: f64| {
            let (row, column) = g.near.cell([x, 0.0]);
            lit[row * g.near.n + column]
        };
        assert!(at(-100.0) < 20 && at(-250.0) < 60, "{} {}", at(-100.0), at(-250.0));
        assert!(at(-400.0) > 240 && at(100.0) > 240 && at(0.0) > 240);
    }

    #[test]
    fn shadows_fall_the_same_way_from_every_side() {
        let g = ground(|x, y| if x.hypot(y) < 60.0 { 1400.0 } else { 1000.0 });
        for side in 0..16 {
            let (s, c) = (side as f64 / 16.0 * std::f64::consts::TAU).sin_cos();
            let lit = g.shadow([s * 0.8, c * 0.8, 0.6]);
            let at = |away: f64| {
                let (row, column) = g.near.cell([s * away, c * away]);
                lit[row * g.near.n + column]
            };
            assert!(at(-300.0) < 60, "no shadow behind a tower lit from {side}: {}", at(-300.0));
            assert!(at(300.0) > 240, "shadow on the sunny side, lit from {side}: {}", at(300.0));
        }
    }

    #[test]
    fn nothing_is_sunlit_at_night() {
        assert!(ground(|x, _| x).shadow([0.5, 0.5, -0.1]).iter().all(|&v| v == 0));
    }

    #[test]
    fn hollows_see_less_sky_than_ridges() {
        let g = ground(|x, _| 1000.0 + 150.0 * (x / 200.0).cos());
        let shading = g.shading();
        let sky = |x: f64| {
            let (row, column) = g.near.cell([x, 0.0]);
            shading.near[(row * g.near.n + column) * 4 + 2]
        };
        assert!(sky(0.0) > 1.0 && sky(628.0) < 0.95, "{} {}", sky(0.0), sky(628.0));
    }
}
