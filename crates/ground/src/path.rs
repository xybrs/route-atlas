//! Finds a way across the ground between two points.

use crate::{Grid, Ground};
use std::{cmp::Reverse, collections::BinaryHeap};

/// How to get from one point to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Winds around steep slopes.
    Easy,
    /// Keeps to the crest where there is one.
    Ridge,
    /// Point to point, whatever is in between.
    Straight,
}

/// Steps from a cell to those around it: rows, columns and length. The knight's moves allow 16 directions, so a path
/// doesn't have to zigzag.
const STEPS: [(isize, isize, f64); 16] = {
    const SIDE: f64 = std::f64::consts::SQRT_2;
    const KNIGHT: f64 = 2.23606797749979;
    [
        (1, 0, 1.0),
        (-1, 0, 1.0),
        (0, 1, 1.0),
        (0, -1, 1.0),
        (1, 1, SIDE),
        (1, -1, SIDE),
        (-1, 1, SIDE),
        (-1, -1, SIDE),
        (2, 1, KNIGHT),
        (2, -1, KNIGHT),
        (-2, 1, KNIGHT),
        (-2, -1, KNIGHT),
        (1, 2, KNIGHT),
        (1, -2, KNIGHT),
        (-1, 2, KNIGHT),
        (-1, -2, KNIGHT),
    ]
};

impl Ground {
    /// The way with the least effort, as a line of points from `from` to `to`.
    pub fn path(&self, from: [f64; 2], to: [f64; 2], way: Way) -> Vec<[f64; 2]> {
        let covered = [from, to].iter().all(|p| self.near.covers(p[0], p[1], 0.0));
        let found = match way {
            Way::Easy if covered => {
                search(&self.near, from, to, |_, slope| 1.0 + slope * slope * 14.0 + (slope - 0.7).max(0.0) * 30.0)
            }
            Way::Ridge if covered => {
                let crest = crest(&self.near);
                search(&self.near, from, to, |cell, _| 0.12 + (-2.4 * crest[cell] as f64).exp())
            }
            _ => return vec![from, to],
        };
        let mut line = found;
        // The grid path has stairs in it. Average them out, with the ends fixed.
        let passes = if way == Way::Ridge { 7 } else { 18 };
        for _ in 0..passes {
            let mut before = line[0];
            for i in 1..line.len() - 1 {
                let (here, after) = (line[i], line[i + 1]);
                line[i] = [0, 1].map(|k| (before[k] + 2.0 * here[k] + after[k]) / 4.0);
                before = here;
            }
        }
        line
    }
}

/// Dijkstra's algorithm. `effort` says how hard a step is per metre, from the cell it ends on and its slope.
fn search(grid: &Grid, from: [f64; 2], to: [f64; 2], effort: impl Fn(usize, f64) -> f64) -> Vec<[f64; 2]> {
    let (start, end) = (grid.cell(from), grid.cell(to));
    // Only look at a box around the two points. A good way hardly ever leaves it.
    let reach = start.0.abs_diff(end.0).max(start.1.abs_diff(end.1)) as f64;
    let spare = (reach * 0.45 + 1200.0 / grid.step).round() as usize;
    let window = |a: usize, b: usize| (a.min(b).saturating_sub(spare), (a.max(b) + spare).min(grid.n - 1));
    let ((top, bottom), (left, right)) = (window(start.0, end.0), window(start.1, end.1));
    let (rows, columns) = (bottom - top + 1, right - left + 1);
    let index = |(r, c): (usize, usize)| (r - top) * columns + c - left;

    let (start, end) = (index(start), index(end));
    let mut best = vec![f32::INFINITY; rows * columns];
    let mut previous = vec![u32::MAX; rows * columns];
    let mut done = vec![false; rows * columns];
    // Costs are never negative, so their bits sort in the same order as their values.
    let mut queue = BinaryHeap::from([Reverse((0f32.to_bits(), start as u32))]);
    best[start] = 0.0;
    while let Some(Reverse((_, here))) = queue.pop() {
        let here = here as usize;
        if std::mem::replace(&mut done[here], true) {
            continue;
        }
        if here == end {
            break;
        }
        let (row, column) = (here / columns, here % columns);
        let height = grid.heights[(row + top) * grid.n + column + left] as f64;
        for (down, across, length) in STEPS {
            let (Some(r), Some(c)) = (row.checked_add_signed(down), column.checked_add_signed(across)) else {
                continue;
            };
            if r >= rows || c >= columns || done[r * columns + c] {
                continue;
            }
            let (next, cell) = (r * columns + c, (r + top) * grid.n + c + left);
            let metres = length * grid.step;
            let slope = (grid.heights[cell] as f64 - height).abs() / metres;
            let cost = best[here] + (metres * effort(cell, slope)) as f32;
            if cost < best[next] {
                best[next] = cost;
                previous[next] = here as u32;
                queue.push(Reverse((cost.to_bits(), next as u32)));
            }
        }
    }

    let step_back = |&at: &usize| (previous[at] != u32::MAX).then(|| previous[at] as usize);
    let mut line: Vec<_> = std::iter::successors(Some(end), step_back)
        .map(|at| grid.point(at / columns + top, at % columns + left))
        .collect();
    line.reverse();
    if line.len() < 2 {
        return vec![from, to];
    }
    line[0] = from;
    *line.last_mut().expect("two points") = to;
    line
}

/// How far each cell stands above its surroundings. Crests are positive and gullies negative.
fn crest(grid: &Grid) -> Vec<f32> {
    let (close, wide) = (grid.blurred(75.0, 1), grid.blurred(190.0, 2));
    let stands = |(i, &h): (usize, &f32)| (((h - close[i]) / 18.0 + (h - wide[i]) / 45.0) / 2.0).clamp(-2.5, 2.5);
    grid.heights.iter().enumerate().map(stands).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, grid::tests::ground};

    #[test]
    fn the_easy_way_goes_around_a_hill() {
        // A steep cone between the two points.
        let g = ground(|x, y| 1000.0 + (600.0 - x.hypot(y)).max(0.0) * 1.5);
        let (a, b) = ([-1200.0, 0.0], [1200.0, 0.0]);
        let easy = Line::lay(&g, &g.path(a, b, Way::Easy));
        let straight = Line::lay(&g, &g.path(a, b, Way::Straight));
        assert!(straight.up > 890.0 && easy.up < 60.0, "{} and {}", straight.up, easy.up);
        assert!(easy.length < 1.35 * straight.length);
        assert_eq!((easy.x[0], easy.y[0]), (-1200.0, 0.0));
        assert_eq!((easy.x.last(), easy.y.last()), (Some(&1200.0), Some(&0.0)));
    }

    #[test]
    fn the_ridge_way_follows_a_winding_crest() {
        let crest = |x: f64| 500.0 * (x / 500.0).sin();
        let g = ground(|x, y| 3000.0 - 0.8 * (y - crest(x)).abs());
        let line = g.path([-1500.0, crest(-1500.0)], [1500.0, crest(1500.0)], Way::Ridge);
        let worst = line.iter().map(|p| (p[1] - crest(p[0])).abs()).fold(0.0, f64::max);
        assert!(worst < 90.0, "strays {worst} m from the crest");
    }

    #[test]
    fn a_path_from_a_point_to_itself_is_still_a_line() {
        let g = ground(|_, _| 0.0);
        assert_eq!(g.path([10.0, 10.0], [10.0, 10.0], Way::Easy).len(), 2);
    }

    #[test]
    fn beyond_the_detailed_square_the_way_is_straight() {
        let g = ground(|_, _| 0.0);
        assert_eq!(g.path([0.0, 0.0], [2500.0, 0.0], Way::Easy), [[0.0, 0.0], [2500.0, 0.0]]);
    }
}
