use crate::{Vec3, cross, dot, unit};
use ground::{Ground, Place};

/// A camera that circles a point on the mountain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The compass side that it stands on, in degrees. This may run past 360 while it turns.
    pub side: f64,
    /// Degrees above level.
    pub tilt: f64,
    /// Metres from the point that it aims at.
    pub away: f64,
    /// The point that it aims at.
    pub x: f64,
    pub y: f64,
    pub h: f64,
}

/// How far the camera can tilt, in degrees.
pub const TILT: (f64, f64) = (-4.0, 88.0);

impl Camera {
    pub fn eye(&self) -> Place {
        let ((side_sin, side_cos), (sin, cos)) = (self.side.to_radians().sin_cos(), self.tilt.to_radians().sin_cos());
        let flat = cos * self.away;
        Place { x: self.x + side_sin * flat, y: self.y + side_cos * flat, h: self.h + sin * self.away }
    }

    /// Tilts until the eye is clear of the ground. Returns by how many metres it is meant to clear it.
    fn rise(&mut self, ground: &Ground) -> f64 {
        const STEP: f64 = 0.25;
        self.tilt = self.tilt.clamp(TILT.0, TILT.1);
        let gap = (self.away * 0.02).clamp(25.0, 130.0);
        while self.tilt < TILT.1 {
            let eye = self.eye();
            if eye.h > ground.at(eye.x, eye.y) + gap {
                break;
            }
            self.tilt += STEP;
        }
        gap
    }
}

/// Where something appears in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub x: f64,
    pub y: f64,
    /// Metres in front of the camera. Below zero is behind it.
    pub ahead: f64,
}

/// What a camera sees through a window of a certain size.
#[derive(Clone, Debug)]
pub struct View {
    pub width: f64,
    pub height: f64,
    pub eye: Place,
    /// How far the picture reaches to the side and up, one metre ahead.
    pub spread: [f64; 2],
    pub right: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    /// Turns positions into places in the window, column by column, for the graphics card.
    pub matrix: [f64; 16],
}

/// The farthest that anything is drawn, in metres.
const HORIZON: f64 = 260_000.0;

/// How far the picture reaches to the side and up, one metre ahead. A narrow window sees more above and below, so that
/// it doesn't lose the sides.
pub fn spread(width: f64, height: f64) -> [f64; 2] {
    let shape = width / height;
    let half = 19f64.to_radians().tan();
    let up = if shape >= 1.0 { half } else { (half / shape).min(1.1) };
    [up * shape, up]
}

impl View {
    /// Moves the camera out of the ground first, if it has to.
    pub fn new(camera: &mut Camera, ground: &Ground, width: f64, height: f64) -> Self {
        let gap = camera.rise(ground);
        let (width, height) = (width.max(1.0), height.max(1.0));
        let spread = spread(width, height);
        let eye = camera.eye();
        let at = [eye.x, eye.h, -eye.y];
        let ahead = unit([camera.x - at[0], camera.h - at[1], -camera.y - at[2]]);
        let right = unit(cross(ahead, [0.0, 1.0, 0.0]));
        let up = cross(right, ahead);

        let near = (gap * 0.35).clamp(5.0, 40.0);
        let (wide, tall) = (1.0 / spread[0], 1.0 / spread[1]);
        let (deep, shift) = ((HORIZON + near) / (near - HORIZON), 2.0 * HORIZON * near / (near - HORIZON));
        let (r, u, f) = (right, up, ahead);
        let back = [-dot(r, at), -dot(u, at), dot(f, at)];
        let column = |i: usize| [r[i] * wide, u[i] * tall, -f[i] * deep, f[i]];
        let last = [back[0] * wide, back[1] * tall, back[2] * deep + shift, -back[2]];
        let columns = [column(0), column(1), column(2), last];
        let matrix = std::array::from_fn(|i| columns[i / 4][i % 4]);
        Self { width, height, eye, spread, right, up, ahead, matrix }
    }

    /// Where a spot appears in the window.
    pub fn project(&self, place: Place) -> Seen {
        let p = [place.x, place.h, -place.y];
        let row = |i: usize| {
            self.matrix[i] * p[0] + self.matrix[i + 4] * p[1] + self.matrix[i + 8] * p[2] + self.matrix[i + 12]
        };
        let ahead = row(3);
        Seen { x: (row(0) / ahead + 1.0) * self.width / 2.0, y: (1.0 - row(1) / ahead) * self.height / 2.0, ahead }
    }

    /// The direction from the eye through a point in the window: east, north and up.
    fn ray(&self, x: f64, y: f64) -> Vec3 {
        let across = (x / self.width * 2.0 - 1.0) * self.spread[0];
        let along = (1.0 - y / self.height * 2.0) * self.spread[1];
        let [e, u, s] = unit(std::array::from_fn(|i| self.ahead[i] + self.right[i] * across + self.up[i] * along));
        [e, -s, u]
    }

    /// The spot on the ground under a point in the window. Nothing if that's the sky.
    pub fn pick(&self, ground: &Ground, x: f64, y: f64) -> Option<Place> {
        let ray = self.ray(x, y);
        let at = |t: f64| Place { x: self.eye.x + ray[0] * t, y: self.eye.y + ray[1] * t, h: self.eye.h + ray[2] * t };
        let above = |p: Place| p.h - ground.at(p.x, p.y);
        let (mut last, mut t) = (0.0, 5.0);
        // Walks along the ray in steps that shrink near the ground, then halves the last step.
        for _ in 0..900 {
            let here = at(t);
            let clear = above(here);
            if clear < 0.0 {
                let (mut over, mut under) = (last, t);
                for _ in 0..22 {
                    let middle = (over + under) / 2.0;
                    if above(at(middle)) < 0.0 { under = middle } else { over = middle }
                }
                let hit = at(under);
                return Some(Place { h: ground.at(hit.x, hit.y), ..hit });
            }
            let gone = here.h > 9500.0 && ray[2] >= 0.0 || !ground.far.covers(here.x, here.y, -0.04 * ground.far.half);
            if gone {
                return None;
            }
            last = t;
            t += (clear * 0.34).max(ground.near.step * 0.45);
        }
        None
    }
}

/// Can the eye see this spot, or is a ridge in the way? `lift` is how many metres above the ground to look at.
pub fn sees(ground: &Ground, eye: Place, place: Place, lift: f64) -> bool {
    let from = place.h + lift;
    let (dx, dy, dh) = (eye.x - place.x, eye.y - place.y, eye.h - from);
    let length = (dx * dx + dy * dy + dh * dh).sqrt().max(1.0);
    let mut t = ground.near.step * 1.6;
    while t < length {
        let k = t / length;
        let h = from + dh * k;
        if h > ground.highest {
            return true;
        }
        let clear = h - ground.at(place.x + dx * k, place.y + dy * k);
        if clear < -4.0 {
            return false;
        }
        t += (clear * 0.4).max(ground.near.step * 0.7);
    }
    true
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ground::Grid;

    pub(crate) fn ground(height: impl Fn(f64, f64) -> f64) -> Ground {
        let grid = |km: f64, n: usize| {
            let (half, step) = (km * 500.0, km * 1000.0 / (n - 1) as f64);
            let at = |i: usize| height((i % n) as f64 * step - half, half - (i / n) as f64 * step) as f32;
            Grid { n, half, step, heights: (0..n * n).map(at).collect() }
        };
        Ground::new(grid(8.0, 321), grid(40.0, 161))
    }

    pub(crate) fn cone() -> Ground {
        ground(|x, y| 2000.0 + (3000.0 - x.hypot(y)).max(0.0) * 0.8)
    }

    const CAMERA: Camera = Camera { side: 180.0, tilt: 20.0, away: 9000.0, x: 0.0, y: 0.0, h: 3000.0 };

    #[test]
    fn the_camera_aims_at_the_middle_of_the_window() {
        let view = View::new(&mut CAMERA.clone(), &cone(), 800.0, 600.0);
        let seen = view.project(Place { x: 0.0, y: 0.0, h: 3000.0 });
        assert!((seen.x - 400.0).abs() < 1e-6 && (seen.y - 300.0).abs() < 1e-6 && (seen.ahead - 9000.0).abs() < 1e-6);
        // Standing in the south, east is on the right and higher is up.
        let seen = view.project(Place { x: 500.0, y: 0.0, h: 3500.0 });
        assert!(seen.x > 420.0 && seen.y < 280.0);
        assert!(view.project(Place { x: 0.0, y: -20_000.0, h: 3000.0 }).ahead < 0.0);
    }

    #[test]
    fn picking_a_spot_undoes_drawing_it() {
        let g = cone();
        let view = View::new(&mut CAMERA.clone(), &g, 800.0, 600.0);
        for (x, y) in [(0.0, -500.0), (900.0, -1200.0), (-1500.0, -400.0)] {
            let seen = view.project(Place { x, y, h: g.at(x, y) });
            let hit = view.pick(&g, seen.x, seen.y).unwrap();
            assert!((hit.x - x).hypot(hit.y - y) < 1.0, "{hit:?} is not {x}, {y}");
        }
        assert_eq!(view.pick(&g, 400.0, 1.0), None);
    }

    #[test]
    fn a_ridge_hides_what_is_behind_it() {
        let g = cone();
        let spot = |x: f64, y: f64| Place { x, y, h: g.at(x, y) };
        let south = Place { x: 0.0, y: -9000.0, h: 3500.0 };
        assert!(sees(&g, south, spot(0.0, -1000.0), 30.0));
        assert!(!sees(&g, south, spot(0.0, 1000.0), 30.0));
    }

    #[test]
    fn the_eye_never_ends_up_inside_the_mountain() {
        let g = cone();
        for side in 0..36 {
            let mut camera = Camera { side: side as f64 * 10.0, tilt: -30.0, away: 1500.0, ..CAMERA };
            let view = View::new(&mut camera, &g, 800.0, 600.0);
            assert!(view.eye.h > g.at(view.eye.x, view.eye.y) + 20.0);
        }
    }
}
