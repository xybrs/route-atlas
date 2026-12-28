//! A route laid on the ground.

use crate::Ground;

/// A line on the ground: points with their height, and how far along the map each one is.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub h: Vec<f64>,
    /// Metres from the start, measured on the map.
    pub s: Vec<f64>,
    pub length: f64,
    /// All the climbing added up, and all the going down.
    pub up: f64,
    pub down: f64,
    pub highest: f64,
    /// The steepest stretch as long as `window`, in degrees.
    pub steepest: f64,
    pub window: f64,
}

/// A spot on the mountain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}

impl Line {
    /// Lays a flat line on the ground, with extra points so that it follows every bump. Needs at least one point.
    pub fn lay(ground: &Ground, points: &[[f64; 2]]) -> Self {
        let gap = (ground.near.step * 0.6).max(12.0);
        let mut flat = vec![points[0]];
        for pair in points.windows(2) {
            let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
            let length = (bx - ax).hypot(by - ay);
            let between = (1..).map(|i| i as f64 * gap).take_while(|&d| d < length - 1.0);
            flat.extend(between.map(|d| [ax + (bx - ax) * d / length, ay + (by - ay) * d / length]));
            flat.push([bx, by]);
        }
        let (x, y): (Vec<_>, Vec<_>) = flat.iter().map(|p| (p[0], p[1])).unzip();
        let h: Vec<_> = flat.iter().map(|p| ground.at(p[0], p[1])).collect();
        let mut s = vec![0.0; flat.len()];
        for i in 1..flat.len() {
            s[i] = s[i - 1] + (x[i] - x[i - 1]).hypot(y[i] - y[i - 1]);
        }

        let climbs = h.windows(2).map(|w| w[1] - w[0]);
        let (up, down) = climbs.fold((0.0, 0.0), |(up, down), d| (up + d.max(0.0), down - d.min(0.0)));
        let window = (ground.near.step * 5.0).max(150.0);
        let (mut from, mut steepest) = (0, 0f64);
        for to in 0..s.len() {
            while from + 1 < to && s[to] - s[from + 1] >= window {
                from += 1;
            }
            if s[to] - s[from] >= window {
                steepest = steepest.max((h[to] - h[from]).abs() / (s[to] - s[from]));
            }
        }
        Self {
            length: s[s.len() - 1],
            highest: h.iter().copied().fold(f64::MIN, f64::max),
            steepest: steepest.atan().to_degrees(),
            up,
            down,
            window,
            x,
            y,
            h,
            s,
        }
    }

    pub fn place(&self, i: usize) -> Place {
        Place { x: self.x[i], y: self.y[i], h: self.h[i] }
    }

    /// The last point at or before a distance along the line.
    pub fn before(&self, s: f64) -> usize {
        self.s.partition_point(|&at| at <= s).saturating_sub(1).min(self.s.len().saturating_sub(2))
    }

    /// The spot at a distance along the line. Stops at either end.
    pub fn along(&self, s: f64) -> Place {
        let a = self.before(s);
        let b = (a + 1).min(self.s.len() - 1);
        let gap = self.s[b] - self.s[a];
        let t = if gap > 0.0 { ((s - self.s[a]) / gap).clamp(0.0, 1.0) } else { 0.0 };
        let mix = |v: &[f64]| v[a] + (v[b] - v[a]) * t;
        Place { x: mix(&self.x), y: mix(&self.y), h: mix(&self.h) }
    }

    /// How steeply the line climbs around a spot, in degrees. Negative is down.
    pub fn angle(&self, s: f64) -> f64 {
        let (from, to) = ((s - self.window / 2.0).max(0.0), (s + self.window / 2.0).min(self.length));
        (self.along(to).h - self.along(from).h).atan2((to - from).max(1e-6)).to_degrees()
    }

    /// How far along the line first rises to a height, looking onwards from `after`.
    pub fn rises_to(&self, height: f64, after: f64) -> Option<f64> {
        let i = (1..self.s.len()).find(|&i| self.s[i] > after && self.h[i - 1] < height && height <= self.h[i])?;
        let t = (height - self.h[i - 1]) / (self.h[i] - self.h[i - 1]);
        Some(self.s[i - 1] + t * (self.s[i] - self.s[i - 1]))
    }

    /// How far along the line comes closest to a point, and how close that is.
    pub fn closest(&self, [x, y]: [f64; 2]) -> (f64, f64) {
        let away = |i: usize| (self.x[i] - x).hypot(self.y[i] - y);
        let i = (0..self.s.len()).min_by(|&a, &b| away(a).total_cmp(&away(b))).unwrap_or(0);
        (self.s[i], away(i))
    }
}

/// Drops the points that a straight line would pass within `tolerance` metres of.
pub fn thin(line: &[[f64; 2]], tolerance: f64) -> Vec<[f64; 2]> {
    let mut keep = vec![false; line.len()];
    let mut parts = vec![(0, line.len().saturating_sub(1))];
    while let Some((a, b)) = parts.pop() {
        if line.is_empty() {
            break;
        }
        (keep[a], keep[b]) = (true, true);
        let ([ax, ay], [bx, by]) = (line[a], line[b]);
        let (dx, dy) = (bx - ax, by - ay);
        let square = (dx * dx + dy * dy).max(1e-9);
        let away = |i: usize| {
            let [x, y] = line[i];
            let t = (((x - ax) * dx + (y - ay) * dy) / square).clamp(0.0, 1.0);
            (x - ax - t * dx).hypot(y - ay - t * dy)
        };
        if let Some(i) = (a + 1..b).max_by(|&i, &j| away(i).total_cmp(&away(j)))
            && away(i) > tolerance
        {
            parts.extend([(a, i), (i, b)]);
        }
    }
    line.iter().zip(keep).filter_map(|(&p, keep)| keep.then_some(p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::tests::ground;

    #[test]
    fn a_line_knows_its_length_climb_and_angle() {
        let g = ground(|x, _| 2000.0 + x);
        let line = Line::lay(&g, &[[-500.0, 0.0], [500.0, 0.0], [0.0, 0.0]]);
        assert!((line.length - 1500.0).abs() < 1e-6);
        assert!((line.up - 1000.0).abs() < 0.1 && (line.down - 500.0).abs() < 0.1);
        assert!((line.highest - 2500.0).abs() < 0.1);
        assert!((line.steepest - 45.0).abs() < 0.1, "{}", line.steepest);
        assert!((line.angle(500.0) - 45.0).abs() < 0.1 && (line.angle(1250.0) + 45.0).abs() < 0.1);
    }

    #[test]
    fn spots_along_a_line() {
        let g = ground(|x, _| 2000.0 + x);
        let line = Line::lay(&g, &[[0.0, 0.0], [1000.0, 0.0]]);
        let at = line.along(333.0);
        assert!((at.x - 333.0).abs() < 1e-6 && at.y == 0.0 && (at.h - 2333.0).abs() < 0.1);
        assert_eq!(line.along(-50.0).x, 0.0);
        assert_eq!(line.along(5000.0).x, 1000.0);
        assert!((line.rises_to(2600.0, 0.0).unwrap() - 600.0).abs() < 0.1);
        assert_eq!(line.rises_to(2600.0, 700.0), None);
        let (s, away) = line.closest([250.0, 40.0]);
        assert!((s - 250.0).abs() < 12.0 && (away - 40.0).abs() < 2.0);
    }

    #[test]
    fn a_line_of_one_point_does_no_harm() {
        let line = Line::lay(&ground(|_, _| 1500.0), &[[5.0, 5.0]]);
        assert_eq!((line.length, line.steepest), (0.0, 0.0));
        assert_eq!(line.along(10.0).x, 5.0);
        assert_eq!(line.angle(0.0), 0.0);
    }

    #[test]
    fn thinning_keeps_the_corners() {
        let line: Vec<_> = (0..=100).map(|i| if i <= 50 { [i as f64, 0.0] } else { [50.0, i as f64 - 50.0] }).collect();
        assert_eq!(thin(&line, 0.5), [[0.0, 0.0], [50.0, 0.0], [50.0, 50.0]]);
        assert_eq!(thin(&[], 1.0), [] as [[f64; 2]; 0]);
        assert_eq!(thin(&[[1.0, 1.0]], 1.0), [[1.0, 1.0]]);
    }
}
