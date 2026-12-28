use crate::{Greys, smooth};

/// Heights on a square grid. The first row is the northern edge.
#[derive(Clone)]
pub struct Grid {
    /// Heights along one side.
    pub n: usize,
    /// From the centre to an edge, in metres.
    pub half: f64,
    /// From one height to the next, in metres.
    pub step: f64,
    pub heights: Vec<f32>,
}

impl Grid {
    /// A square of `km` kilometres. A grey level times `step`, plus `base`, is a height.
    pub fn new(greys: &Greys, km: f64, base: f64, step: f64) -> Self {
        let half = km * 500.0;
        let heights = greys.levels.iter().map(|&g| (g as f64 * step + base) as f32).collect();
        Self { n: greys.size, half, step: half * 2.0 / (greys.size - 1) as f64, heights }
    }

    /// The height at a point, blended from the four around it. Beyond the edge, the edge carries on.
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let last = self.n as f64 - 1.001;
        let column = ((x + self.half) / self.step).clamp(0.0, last);
        let row = ((self.half - y) / self.step).clamp(0.0, last);
        let (c, r) = (column as usize, row as usize);
        let (u, v) = (column - c as f64, row - r as f64);
        let h = |r: usize, c: usize| self.heights[r * self.n + c] as f64;
        (h(r, c) * (1.0 - u) + h(r, c + 1) * u) * (1.0 - v) + (h(r + 1, c) * (1.0 - u) + h(r + 1, c + 1) * u) * v
    }

    /// Is this point on the grid, and at least `margin` metres from its edge?
    pub fn covers(&self, x: f64, y: f64, margin: f64) -> bool {
        x.abs() <= self.half - margin && y.abs() <= self.half - margin
    }

    /// The nearest row and column to a point.
    pub(crate) fn cell(&self, [x, y]: [f64; 2]) -> (usize, usize) {
        let last = self.n as f64 - 1.0;
        let nearest = |v: f64| (v / self.step).round().clamp(0.0, last) as usize;
        (nearest(self.half - y), nearest(x + self.half))
    }

    /// Where a row and column are.
    pub(crate) fn point(&self, row: usize, column: usize) -> [f64; 2] {
        [column as f64 * self.step - self.half, self.half - row as f64 * self.step]
    }

    /// Each height averaged with those up to `metres` away, but at least `least` cells.
    pub(crate) fn blurred(&self, metres: f64, least: usize) -> Vec<f32> {
        box_blur(&self.heights, self.n, ((metres / self.step).round() as usize).max(least))
    }
}

/// A running average over `2 * r + 1` cells, first along the rows, then down the columns.
fn box_blur(source: &[f32], n: usize, r: usize) -> Vec<f32> {
    let run = |from: &[f32], to: &mut [f32], start: usize, stride: usize| {
        let at = |i: usize| from[start + i.min(n - 1) * stride] as f64;
        let mut sum = at(0) * (r + 1) as f64 + (1..=r).map(at).sum::<f64>();
        for i in 0..n {
            to[start + i * stride] = (sum / (2 * r + 1) as f64) as f32;
            sum += at(i + r + 1) - at(i.saturating_sub(r));
        }
    };
    let (mut across, mut down) = (vec![0.0; n * n], vec![0.0; n * n]);
    (0..n).for_each(|row| run(source, &mut across, row * n, 1));
    (0..n).for_each(|column| run(&across, &mut down, column, n));
    down
}

/// How the ground lies at one spot.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    /// Degrees from level.
    pub slope: f64,
    /// The compass bearing that it faces, in degrees.
    pub faces: f64,
}

/// A mountain in detail, and the country around it with less.
#[derive(Clone)]
pub struct Ground {
    pub near: Grid,
    pub far: Grid,
    /// The lowest and highest points of the detailed square.
    pub lowest: f64,
    pub highest: f64,
}

impl Ground {
    pub fn new(mut near: Grid, far: Grid) -> Self {
        // The rim of the detailed square eases onto the coarse surroundings, so no step shows between them.
        let (n, rim) = (near.n, ((600.0 / near.step).round() as usize).max(3));
        for row in 0..n {
            for column in 0..n {
                let inward = row.min(column).min(n - 1 - row).min(n - 1 - column);
                if inward < rim {
                    let keep = smooth(inward as f64 / rim as f64);
                    let [x, y] = near.point(row, column);
                    let h = &mut near.heights[row * n + column];
                    *h = (*h as f64 * keep + far.at(x, y) * (1.0 - keep)) as f32;
                }
            }
        }
        let extreme = |pick: fn(f32, f32) -> f32| near.heights.iter().copied().reduce(pick).unwrap_or(0.0) as f64;
        let (lowest, highest) = (extreme(f32::min), extreme(f32::max));
        Self { near, far, lowest, highest }
    }

    /// The height at a point, from the detailed square where there is one.
    pub fn at(&self, x: f64, y: f64) -> f64 {
        if self.near.covers(x, y, 0.0) { self.near.at(x, y) } else { self.far.at(x, y) }
    }

    /// Is this point well inside the detailed square? Routes can only be drawn there.
    pub fn inside(&self, x: f64, y: f64) -> bool {
        self.near.covers(x, y, self.near.step * 2.0)
    }

    pub fn lie(&self, x: f64, y: f64) -> Lie {
        let d = self.near.step * 1.2;
        let east = (self.at(x + d, y) - self.at(x - d, y)) / (2.0 * d);
        let north = (self.at(x, y + d) - self.at(x, y - d)) / (2.0 * d);
        Lie {
            slope: east.hypot(north).atan().to_degrees(),
            faces: (-east).atan2(-north).to_degrees().rem_euclid(360.0),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Ground with the same height function near and far, 4 km and 12 km across.
    pub(crate) fn ground(height: impl Fn(f64, f64) -> f64) -> Ground {
        let grid = |km: f64, n: usize| {
            let mut grid = Grid { n, half: km * 500.0, step: km * 1000.0 / (n - 1) as f64, heights: Vec::new() };
            for row in 0..n {
                for column in 0..n {
                    let [x, y] = grid.point(row, column);
                    grid.heights.push(height(x, y) as f32);
                }
            }
            grid
        };
        Ground::new(grid(4.0, 201), grid(12.0, 121))
    }

    #[test]
    fn heights_are_blended_between_the_grid_points() {
        let g = ground(|x, y| 1000.0 + 0.5 * x - 0.25 * y);
        for (x, y) in [(0.0, 0.0), (123.4, -567.8), (-1999.0, 1999.0), (3500.0, -4200.0)] {
            assert!((g.at(x, y) - (1000.0 + 0.5 * x - 0.25 * y)).abs() < 0.01, "at {x}, {y}");
        }
        assert!((g.highest - 2500.0).abs() < 0.01 && (g.lowest + 500.0).abs() < 0.01);
    }

    #[test]
    fn beyond_the_edge_the_edge_carries_on() {
        let g = ground(|x, _| x);
        assert!((g.at(9_000.0, 0.0) - 6000.0).abs() < 0.2);
    }

    #[test]
    fn a_slope_faces_the_way_down() {
        // Rises to the north by one metre per metre, so it faces south at 45 degrees.
        let lie = ground(|_, y| 3000.0 + y).lie(100.0, 100.0);
        assert!((lie.slope - 45.0).abs() < 0.01 && (lie.faces - 180.0).abs() < 0.01);
        let lie = ground(|x, _| 3000.0 + x).lie(0.0, 0.0);
        assert!((lie.faces - 270.0).abs() < 0.01);
    }

    #[test]
    fn the_rim_meets_the_surroundings() {
        let grid = |km: f64, n: usize, h: f32| Grid {
            n,
            half: km * 500.0,
            step: km * 1000.0 / (n - 1) as f64,
            heights: vec![h; n * n],
        };
        let g = Ground::new(grid(4.0, 201, 2000.0), grid(12.0, 121, 1000.0));
        assert!((g.at(2000.0, 0.0) - 1000.0).abs() < 0.1 && g.at(0.0, 0.0) == 2000.0);
        let halfway = g.at(1700.0, 0.0);
        assert!((halfway - 1500.0).abs() < 60.0, "{halfway}");
    }

    #[test]
    fn a_blur_is_the_average_around_a_cell() {
        let mut spike = vec![0.0; 81];
        spike[40] = 9.0;
        let blurred = box_blur(&spike, 9, 1);
        assert!((blurred[40] - 1.0).abs() < 1e-6 && (blurred[30] - 1.0).abs() < 1e-6 && blurred[20].abs() < 1e-6);
        assert!((blurred.iter().sum::<f32>() - 9.0).abs() < 1e-5);
    }
}
