//! Cuts the terrain into tiles, so that far ones can be drawn with fewer points and hidden ones not at all.

use crate::{Vec3, View};
use ground::Grid;

/// Cells along the side of a tile.
const SIDE: usize = 64;
/// How many cells a triangle spans, from the finest to the coarsest mesh.
pub const LEVELS: [usize; 4] = [1, 2, 4, 8];

/// Part of a grid, and the box around it.
pub struct Tile {
    /// The column and row where it starts.
    pub start: [f32; 2],
    middle: Vec3,
    /// From the middle to the sides of the box.
    reach: Vec3,
}

pub fn cut(grid: &Grid) -> Vec<Tile> {
    let count = (grid.n - 1).div_ceil(SIDE);
    let size = SIDE as f64 * grid.step;
    let tile = |row: usize, column: usize| {
        let (top, left) = (row * SIDE, column * SIDE);
        let (bottom, right) = ((top + SIDE).min(grid.n - 1), (left + SIDE).min(grid.n - 1));
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for r in top..=bottom {
            for &h in &grid.heights[r * grid.n + left..=r * grid.n + right] {
                (low, high) = (low.min(h), high.max(h));
            }
        }
        let (low, high) = (low as f64, high as f64);
        let along = |i: usize| -grid.half + (i as f64 + 0.5) * size;
        Tile {
            start: [left as f32, top as f32],
            middle: [along(column), (low + high) / 2.0, along(row)],
            // The skirt hangs lower than the ground.
            reach: [size / 2.0, (high - low) / 2.0 + 40.0, size / 2.0],
        }
    };
    (0..count).flat_map(|row| (0..count).map(move |column| (row, column))).map(|(r, c)| tile(r, c)).collect()
}

/// The points and triangles of a tile. Each point is a column, a row, and 1 if it's on the lower edge of the skirt.
pub fn mesh(span: usize) -> (Vec<u8>, Vec<u16>) {
    let n = SIDE / span;
    let index = |(i, j): (usize, usize)| (j * (n + 1) + i) as u16;
    let mut points: Vec<u8> = Vec::new();
    let mut add = |(i, j): (usize, usize), skirt: u8| points.extend([(i * span) as u8, (j * span) as u8, skirt]);
    (0..=n).for_each(|j| (0..=n).for_each(|i| add((i, j), 0)));

    let mut triangles = Vec::new();
    for (i, j) in (0..n).flat_map(|j| (0..n).map(move |i| (i, j))) {
        let (a, b, c, d) = (index((i, j)), index((i + 1, j)), index((i, j + 1)), index((i + 1, j + 1)));
        // The diagonals alternate, so that slopes don't all lean one way.
        triangles.extend(if (i + j) % 2 == 1 { [a, c, b, b, c, d] } else { [a, c, d, a, d, b] });
    }
    let sides = [
        (0..n).map(|i| (i, 0)).collect::<Vec<_>>(),
        (0..n).map(|j| (n, j)).collect(),
        (1..=n).rev().map(|i| (i, n)).collect(),
        (1..=n).rev().map(|j| (0, j)).collect(),
    ];
    let rim = sides.concat();
    let first = ((n + 1) * (n + 1)) as u16;
    for (k, &corner) in rim.iter().enumerate() {
        add(corner, 1);
        let next = (k + 1) % rim.len();
        let (a, b) = (index(corner), index(rim[next]));
        let (below, beside) = (first + k as u16, first + next as u16);
        triangles.extend([a, b, below, b, beside, below]);
    }
    (points, triangles)
}

/// The tiles in view, sorted into [`LEVELS`] by how large their cells look. Nearest first, since those hide others.
pub fn choose(tiles: &[Tile], step: f64, view: &View, pixels: f64, hidden: impl Fn(&Tile) -> bool) -> [Vec<f32>; 4] {
    let m = &view.matrix;
    // The four sides of the picture as planes. A box that is wholly outside one can't be seen.
    let planes: [[f64; 4]; 4] = std::array::from_fn(|i| {
        let sign = if i % 2 == 1 { -1.0 } else { 1.0 };
        std::array::from_fn(|k| m[k * 4 + 3] + sign * m[k * 4 + i / 2])
    });
    let outside =
        |t: &Tile, p: &[f64; 4]| (0..3).map(|i| p[i] * t.middle[i] + p[i].abs() * t.reach[i]).sum::<f64>() + p[3] < 0.0;
    let eye = [view.eye.x, view.eye.h, -view.eye.y];
    let seen: Vec<(f64, &Tile)> = tiles
        .iter()
        .filter(|t| !hidden(t) && !planes.iter().any(|p| outside(t, p)))
        .map(|t| {
            let gap = |i: usize| ((eye[i] - t.middle[i]).abs() - t.reach[i]).max(0.0);
            ((0..3).map(|i| gap(i).powi(2)).sum::<f64>().sqrt(), t)
        })
        .collect();
    let away: Vec<f64> = seen.iter().map(|s| s.0).collect();
    let mut levels = [const { Vec::new() }; 4];
    for (away, tile) in ground::order(&away).into_iter().map(|i| seen[i]) {
        let cell = step / away.max(1.0) * pixels;
        let level = if cell > 1.5 {
            0
        } else if cell > 0.75 {
            1
        } else if cell > 0.36 {
            2
        } else {
            3
        };
        levels[level].extend(tile.start);
    }
    levels
}

impl Tile {
    /// Is all of this tile within a square around the centre?
    pub fn within(&self, half: f64) -> bool {
        self.middle[0].abs() + self.reach[0] < half && self.middle[2].abs() + self.reach[2] < half
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, camera::tests::cone};

    #[test]
    fn meshes_cover_the_tile_and_fit_in_16_bits() {
        for span in LEVELS {
            let (points, triangles) = mesh(span);
            let count = points.len() / 3;
            assert!(count <= u16::MAX as usize && triangles.iter().all(|&i| (i as usize) < count));
            let at = |i: u16| [points[i as usize * 3] as f64, points[i as usize * 3 + 1] as f64];
            let area: f64 = triangles
                .chunks(3)
                .map(|t| (at(t[0]), at(t[1]), at(t[2])))
                .map(|(a, b, c)| ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0)
                .sum();
            // The skirt is upright, so it has no area from above.
            assert_eq!(area, (SIDE * SIDE) as f64);
        }
    }

    #[test]
    fn every_point_in_the_window_has_a_tile() {
        let g = cone();
        let tiles = cut(&g.near);
        let view = View::new(
            &mut Camera { side: 200.0, tilt: 15.0, away: 5000.0, x: 0.0, y: 0.0, h: 3500.0 },
            &g,
            900.0,
            600.0,
        );
        let chosen = choose(&tiles, g.near.step, &view, 300.0 / view.spread[1], |_| false).concat();
        assert!(chosen.len() / 2 < tiles.len(), "some tiles are out of view");
        for (x, y) in (0..9).flat_map(|i| (0..6).map(move |j| (i as f64 * 100.0 + 50.0, j as f64 * 100.0 + 50.0))) {
            let Some(spot) = view.pick(&g, x, y).filter(|p| g.near.covers(p.x, p.y, 1.0)) else { continue };
            let cell = [(spot.x + g.near.half) / g.near.step, (g.near.half - spot.y) / g.near.step]
                .map(|v| (v as usize / SIDE * SIDE) as f32);
            assert!(chosen.chunks(2).any(|start| start == cell), "no tile under {x}, {y}");
        }
    }
}
