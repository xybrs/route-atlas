//! Finds places to look from: the best view of a whole route, and a path for the camera to follow a climber.

use crate::{
    Camera,
    camera::{sees, spread},
};
use ground::{Ground, Line, Place};

/// The window to fill, and how near and far the camera may go.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub width: f64,
    pub height: f64,
    pub nearest: f64,
    pub farthest: f64,
}

/// The shortest way around from one bearing to another, from -180 to 180 degrees.
pub fn turn(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

impl Frame {
    /// The camera that just fits a set of points in the window, seen from one side.
    pub fn fit(&self, points: &[Place], side: f64, tilt: f64) -> Camera {
        // Leaves room for labels: at the sides, below and above.
        let room = [
            (1.0 - 170.0 / self.width).clamp(0.56, 0.88),
            (1.0 - 84.0 / self.height).clamp(0.6, 0.9),
            (1.0 - 156.0 / self.height).clamp(0.42, 0.8),
        ];
        let [wide, tall] = spread(self.width, self.height);
        let ((ss, sc), (ts, tc)) = (side.to_radians().sin_cos(), tilt.to_radians().sin_cos());
        // East, north and up, for each of the camera's own directions.
        let (right, up, ahead) = ([-sc, ss, 0.0], [-ss * ts, -sc * ts, tc], [-ss * tc, -sc * tc, -ts]);

        let mut aim = [0, 1, 2].map(|i| {
            let part = |p: &Place| [p.x, p.y, p.h][i];
            let low = points.iter().map(part).fold(f64::MAX, f64::min);
            (low + points.iter().map(part).fold(f64::MIN, f64::max)) / 2.0
        });
        let mut away = 1000.0;
        // Sets the distance, then nudges the aim, a few times over.
        for _ in 0..8 {
            let seen: Vec<[f64; 3]> = points
                .iter()
                .map(|p| {
                    let v = [p.x - aim[0], p.y - aim[1], p.h - aim[2]];
                    [right, up, ahead].map(|d| d[0] * v[0] + d[1] * v[1] + d[2] * v[2])
                })
                .collect();
            away = seen.iter().fold(self.nearest * 1.3, |most: f64, &[x, y, z]| {
                let needs = [x.abs() / (wide * room[0]), y / (tall * room[2]), -y / (tall * room[1])];
                needs.iter().fold(most, |most, need| most.max(need - z))
            });
            let mut edges = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
            for [x, y, z] in seen {
                let depth = (away + z).max(away * 0.2);
                edges[0] = edges[0].min(x / depth);
                edges[1] = edges[1].max(x / depth);
                edges[2] = edges[2].min(y / depth / room[1]);
                edges[3] = edges[3].max(y / depth / room[2]);
            }
            let (across, along) = ((edges[0] + edges[1]) / 2.0 * away * 0.7, (edges[2] + edges[3]) / 2.0 * away * 0.55);
            for i in 0..3 {
                aim[i] += right[i] * across + up[i] * along;
            }
        }
        Camera { side, tilt, away: away.min(self.farthest), x: aim[0], y: aim[1], h: aim[2] }
    }

    /// Tries many sides and keeps the one that shows most of the line. `facing` is the side to prefer.
    pub fn best(&self, ground: &Ground, line: &Line, facing: f64) -> Camera {
        const POINTS: usize = 45;
        let last = line.s.len() - 1;
        let points: Vec<_> =
            (0..POINTS).map(|i| line.place((i as f64 / (POINTS - 1) as f64 * last as f64).round() as usize)).collect();
        // Looks down more on long, gentle routes.
        let ideal = (27.0 - (line.highest - line.h[0]) / line.length.max(1.0) * 45.0).clamp(9.0, 26.0);
        let mut best: Option<(f64, Camera)> = None;
        for aside in [0.0, -20.0, 20.0, -40.0, 40.0, -60.0, 60.0, -85.0, 85.0] {
            for tilt in [8.0, 13.0, 19.0, 27.0, 38.0, 52.0] {
                let camera = self.fit(&points, facing + aside, tilt);
                let eye = camera.eye();
                if eye.h < ground.at(eye.x, eye.y) + 60.0 {
                    continue;
                }
                let shown = points.iter().filter(|&&p| sees(ground, eye, p, 45.0)).count() as f64 / POINTS as f64;
                let score = shown - f64::abs(aside) / 85.0 * 0.13 - f64::abs(tilt - ideal) / 37.0 * 0.24;
                if best.is_none_or(|(most, _)| score > most) {
                    best = Some((score, camera));
                }
            }
        }
        best.map_or_else(|| self.fit(&points, facing, 30.0), |(_, camera)| camera)
    }
}

/// The side and tilt to watch a spot on a route from: a clear view of it and of the way just ahead. `from` is the side
/// that the camera is on now, which it shouldn't leave without a reason.
pub fn beside(ground: &Ground, line: &Line, facing: f64, s: f64, from: Option<f64>) -> (f64, f64) {
    const AWAY: f64 = 2600.0;
    let here = line.along(s);
    let ahead = [0.0, -0.03, 0.03, 0.07].map(|k| line.along(s + k * line.length));
    let slope = ground.lie(here.x, here.y).faces;
    let mut best = (f64::MIN, (facing, 40.0));
    for side in (0..360).step_by(20).map(f64::from) {
        for tilt in [13.0, 21.0, 32.0, 46.0] {
            let eye = Camera { side, tilt, away: AWAY, x: here.x, y: here.y, h: here.h }.eye();
            if eye.h < ground.at(eye.x, eye.y) + 60.0 {
                continue;
            }
            // The climber counts double.
            let shown = |i: usize| if sees(ground, eye, ahead[i], 40.0) { [2.0, 1.0, 1.0, 1.0][i] } else { 0.0 };
            let off = |other: f64| turn(other, side).abs() / 180.0;
            let score = (0..4).map(shown).sum::<f64>() / 5.0 * 2.2
                - off(slope) * 0.7
                - off(facing) * 0.5
                - f64::abs(tilt - 18.0) / 60.0
                - from.map_or(0.0, |f| off(f).powi(2) * 5.0);
            if score > best.0 {
                best = (score, (side, tilt));
            }
        }
    }
    best.1
}

/// A smooth run of sides and tilts, evenly spaced along a route, for a camera that follows a climber.
pub fn follow(ground: &Ground, line: &Line, facing: f64) -> Vec<(f64, f64)> {
    const STOPS: usize = 20;
    let mut stops: Vec<(f64, f64)> = Vec::with_capacity(STOPS + 1);
    for i in 0..=STOPS {
        let last = stops.last().map(|&(side, _)| side);
        let (side, tilt) = beside(ground, line, facing, line.length * i as f64 / STOPS as f64, last);
        // Keeps turning the short way, past 360 if need be.
        stops.push((last.map_or(side, |last| last + turn(last, side)), tilt));
    }
    for _ in 0..3 {
        for i in 1..STOPS {
            let mix = |part: fn(&(f64, f64)) -> f64| {
                (part(&stops[i - 1]) + 2.0 * part(&stops[i]) + part(&stops[i + 1])) / 4.0
            };
            stops[i] = (mix(|s| s.0), mix(|s| s.1));
        }
    }
    stops
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{View, camera::tests::cone};

    const FRAME: Frame = Frame { width: 1000.0, height: 700.0, nearest: 350.0, farthest: 19_000.0 };

    #[test]
    fn turns_take_the_short_way() {
        assert_eq!(turn(350.0, 10.0), 20.0);
        assert_eq!(turn(10.0, 350.0), -20.0);
        assert_eq!(turn(725.0, 0.0), -5.0);
    }

    #[test]
    fn a_fitted_view_holds_every_point() {
        let g = cone();
        let points: Vec<_> = (0..40)
            .map(|i| (i as f64 * 70.0 - 1400.0, -2800.0 + i as f64 * 70.0))
            .map(|(x, y)| Place { x, y, h: g.at(x, y) })
            .collect();
        for side in [90.0, 180.0, 222.0] {
            for tilt in [10.0, 40.0] {
                let view = View::new(&mut FRAME.fit(&points, side, tilt), &g, FRAME.width, FRAME.height);
                for seen in points.iter().map(|&p| view.project(p)) {
                    assert!(
                        (20.0..980.0).contains(&seen.x) && (40.0..680.0).contains(&seen.y),
                        "{side} {tilt}: {seen:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_best_view_shows_the_whole_line() {
        let g = cone();
        // Up the north side, while the hint says to look from the northwest.
        let line = Line::lay(&g, &[[0.0, 3000.0], [0.0, 0.0]]);
        let camera = FRAME.best(&g, &line, 315.0);
        let shown = (0..line.s.len()).filter(|&i| sees(&g, camera.eye(), line.place(i), 45.0)).count();
        assert!(shown as f64 > 0.97 * line.s.len() as f64, "{shown} of {}", line.s.len());
    }

    #[test]
    fn the_camera_follows_without_jumps() {
        let g = cone();
        // Winds halfway around the cone on its way up.
        let points: Vec<_> = (0..=60)
            .map(|i| i as f64 / 60.0)
            .map(|t| {
                let (s, c) = (t * std::f64::consts::PI).sin_cos();
                [s * (3000.0 - 2900.0 * t), c * (3000.0 - 2900.0 * t)]
            })
            .collect();
        let line = Line::lay(&g, &points);
        let stops = follow(&g, &line, 90.0);
        assert_eq!(stops.len(), 21);
        assert!(stops.windows(2).all(|w| (w[1].0 - w[0].0).abs() < 45.0), "{stops:?}");
    }
}
