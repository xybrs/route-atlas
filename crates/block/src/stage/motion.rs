//! Everything that moves the camera: flights, gliding on after a push, and following a climber.

use super::Stage;
use crate::{dom, route::Route, state::Spot};
use ground::Place;
use leptos::prelude::*;
use std::sync::Arc;
use viewer::{
    Camera,
    guide::{self, turn},
};

/// From one view to another.
pub struct Flight {
    from: Camera,
    to: Camera,
    start: f64,
    duration: f64,
    /// How far it swings out on the way.
    arc: f64,
}

/// Degrees per second, after the visitor lets go.
pub struct Glide {
    pub side: f64,
    pub tilt: f64,
}

/// A climb along a route, with the camera beside it.
pub struct Climb {
    route: Arc<Route>,
    /// Added up along the line. Steep ground takes longer.
    effort: Vec<f64>,
    /// How long the whole route takes, in seconds.
    seconds: f64,
    /// Sides and tilts to watch from, evenly spaced along the route.
    stops: Vec<(f64, f64)>,
    away: f64,
    /// What the visitor changed on the way: side, tilt and distance.
    nudge: (f64, f64, f64),
    from: Camera,
    /// From 0 to 1 as the camera catches up.
    ease: f64,
    aim: Option<Place>,
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Distances feel even when they grow by the same factor each time.
fn mix_away(a: f64, b: f64, t: f64) -> f64 {
    mix(a.ln(), b.ln(), t).exp()
}

const TILT: (f64, f64) = viewer::TILT;

impl Stage {
    pub fn fly(&mut self, to: Camera, duration: f64) {
        let side = turn(self.camera.side, to.side);
        let to = Camera { side: self.camera.side + side, ..to };
        let duration = if dom::still() { 0.0 } else { duration };
        let arc = (side.abs() / 360.0).min(0.5);
        self.glide = None;
        self.flight = Some(Flight { from: self.camera, to, start: dom::now(), duration, arc });
        self.wake();
    }

    pub(super) fn fly_on(&mut self, now: f64) -> bool {
        let Some(Flight { from, to, start, duration, arc }) = self.flight else { return false };
        let t = if duration > 0.0 { ((now - start) / duration).clamp(0.0, 1.0) } else { 1.0 };
        let e = if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0 };
        self.camera = Camera {
            side: mix(from.side, to.side, e),
            tilt: mix(from.tilt, to.tilt, e),
            away: mix_away(from.away, to.away, e) * (1.0 + arc * (std::f64::consts::PI * e).sin()),
            x: mix(from.x, to.x, e),
            y: mix(from.y, to.y, e),
            h: mix(from.h, to.h, e),
        };
        if t >= 1.0 {
            self.flight = None;
        }
        t < 1.0
    }

    pub(super) fn glide_on(&mut self, passed: f64) -> bool {
        let Some(glide) = &mut self.glide else { return false };
        self.camera.side += glide.side * passed;
        self.camera.tilt = (self.camera.tilt + glide.tilt * passed).clamp(TILT.0, TILT.1);
        let slower = (-5.0 * passed).exp();
        glide.side *= slower;
        glide.tilt *= slower;
        if glide.side.hypot(glide.tilt) <= 1.5 {
            self.glide = None;
        }
        self.glide.is_some()
    }

    /// Stops flights and glides, because the visitor takes over.
    pub fn hold(&mut self) {
        (self.flight, self.glide) = (None, None);
    }

    pub(super) fn push(&mut self, side: f64, tilt: f64) {
        self.glide = Some(Glide { side, tilt });
        self.wake();
    }

    // Views to go to.

    /// The view that shows the whole mountain.
    pub fn whole(&self) -> Camera {
        let Some((open, _)) = &self.subject else { return self.camera };
        let (m, view) = (&open.mountain, open.mountain.view);
        Camera {
            side: view.side,
            tilt: view.tilt,
            // A tall window needs a little more distance.
            away: view.away * if self.width / self.height < 0.9 { 1.12 } else { 1.0 },
            x: m.summit[0],
            y: m.summit[1],
            h: m.height - view.below,
        }
    }

    pub fn fly_home(&mut self) {
        let whole = self.whole();
        self.fly(whole, 1400.0);
    }

    pub fn fly_north(&mut self) {
        self.fly(Camera { side: 180.0, ..self.camera }, 900.0);
    }

    pub fn fly_to(&mut self, route: &Route) {
        let (Some(frame), Some((open, _))) = (self.frame(), &self.subject) else { return };
        let best = frame.best(&open.ground, &route.line, route.facing);
        self.fly(best, 1400.0);
    }

    /// Fits a line in the window without turning much.
    pub fn fly_over(&mut self, line: &[[f64; 2]]) {
        let (Some(frame), Some((open, _))) = (self.frame(), &self.subject) else { return };
        let every = line.len().div_ceil(60).max(1);
        let points: Vec<_> =
            line.iter().step_by(every).map(|&[x, y]| Place { x, y, h: open.ground.at(x, y) }).collect();
        let fit = frame.fit(&points, self.camera.side, self.camera.tilt.max(24.0));
        self.fly(fit, 1400.0);
    }

    pub fn fly_beside(&mut self, route: &Route, s: f64) {
        let (Some(frame), Some((open, _))) = (self.frame(), &self.subject) else { return };
        let Place { x, y, h } = route.line.along(s);
        let (side, tilt) = guide::beside(&open.ground, &route.line, route.facing, s, None);
        let small = if open.mountain.near.km < 12.0 { 0.45 } else { 1.0 };
        let away = (frame.nearest * 2.4).max(route.line.length * 0.16).max(2200.0 * small);
        self.fly(Camera { side, tilt, away, x, y, h }, 1400.0);
    }

    /// Flies closer to a spot.
    pub fn fly_closer(&mut self, Place { x, y, h }: Place) {
        let Some(frame) = self.frame() else { return };
        self.fly(Camera { x, y, h, away: (self.camera.away * 0.45).max(frame.nearest), ..self.camera }, 900.0);
    }

    /// One press of a zoom button. Several in a row add up.
    pub fn step(&mut self, factor: f64) {
        let Some(frame) = self.frame() else { return };
        let away = self.flight.as_ref().map_or(self.camera.away, |flight| flight.to.away);
        self.fly(Camera { away: (away * factor).clamp(frame.nearest, frame.farthest), ..self.camera }, 350.0);
    }

    // By hand.

    /// Turns the mountain by some pixels.
    pub fn turn(&mut self, dx: f64, dy: f64) {
        let k = 189.0 / self.width.max(420.0);
        let still = dom::still();
        if let Some(climb) = &mut self.climb {
            climb.nudge.0 -= dx * k;
            climb.nudge.1 = (climb.nudge.1 + dy * k).clamp(-60.0, 60.0);
            if !still {
                return;
            }
        }
        self.camera.side -= dx * k;
        self.camera.tilt = (self.camera.tilt + dy * k).clamp(TILT.0, TILT.1);
    }

    /// Moves what the camera aims at by some pixels.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let Some(view) = &self.view else { return };
        let k = self.camera.away * 2.0 * view.spread[1] / self.height;
        self.camera.x += (-view.right[0] * dx + view.up[0] * dy) * k;
        self.camera.y += (view.right[2] * dx - view.up[2] * dy) * k;
        self.camera.h += view.up[1] * dy * k;
        self.stay_near();
    }

    /// Zooms towards a point in the window, or towards the middle.
    pub fn zoom(&mut self, factor: f64, at: Option<(f64, f64)>) {
        let Some(frame) = self.frame() else { return };
        let away = (self.camera.away * factor).clamp(frame.nearest, frame.farthest);
        let k = away / self.camera.away;
        if let Some(to) = at.and_then(|(x, y)| self.pick(x, y)) {
            self.camera.x = mix(to.x, self.camera.x, k);
            self.camera.y = mix(to.y, self.camera.y, k);
            self.camera.h = mix(to.h, self.camera.h, k);
        }
        self.camera.away = away;
        if let Some(climb) = &mut self.climb {
            climb.nudge.2 = (climb.nudge.2 * factor).clamp(0.3, 5.0);
        }
        self.stay_near();
    }

    /// Twists the mountain by some degrees.
    pub fn twist(&mut self, by: f64) {
        self.camera.side += by;
    }

    /// Keeps the aim on the mountain.
    fn stay_near(&mut self) {
        let Some((open, _)) = &self.subject else { return };
        let (ground, camera) = (&open.ground, &mut self.camera);
        let edge = ground.near.half * 0.97;
        camera.x = camera.x.clamp(-edge, edge);
        camera.y = camera.y.clamp(-edge, edge);
        camera.h = camera.h.clamp(ground.at(camera.x, camera.y) - 500.0, ground.highest + 400.0);
    }

    // Following a climber.

    pub fn climb(&mut self, route: Arc<Route>) {
        let Some((open, _)) = &self.subject else { return };
        let line = &route.line;
        let mut effort = vec![0.0];
        for i in 1..line.s.len() {
            effort.push(effort[i - 1] + line.s[i] - line.s[i - 1] + (line.h[i] - line.h[i - 1]).abs() * 2.2);
        }
        let closest = if open.mountain.near.km < 12.0 { 1300.0 } else { 3300.0 };
        self.climb = Some(Climb {
            effort,
            seconds: (18.0 + line.length / 700.0).clamp(24.0, 52.0),
            stops: guide::follow(&open.ground, line, route.facing),
            away: (line.length * 0.36).clamp(closest, 9500.0),
            nudge: (0.0, 0.0, 1.0),
            from: self.camera,
            ease: 0.0,
            aim: None,
            route,
        });
        self.hold();
        self.wake();
    }

    pub fn stop_climb(&mut self) {
        self.climb = None;
        self.wake();
    }

    /// One picture further. `true` while anything moves.
    pub(super) fn climb_on(&mut self, passed: f64) -> bool {
        let Some(climb) = &mut self.climb else { return false };
        let atlas = self.atlas;
        let (moving, line) = (atlas.climbing.get_untracked() == Some(true), &climb.route.line);
        let mut s = atlas.spot.get_untracked().map_or(0.0, |spot| spot.s);
        if moving {
            let i = line.before(s);
            let share = |a: f64, b: f64, v: f64| if b > a { (v - a) / (b - a) } else { 1.0 };
            let done = mix(climb.effort[i], climb.effort[i + 1], share(line.s[i], line.s[i + 1], s));
            let whole = climb.effort[climb.effort.len() - 1];
            let done = done + whole / climb.seconds * passed;
            let there = done >= whole;
            s = if there {
                line.length
            } else {
                let i = climb.effort.partition_point(|&e| e <= done) - 1;
                mix(line.s[i], line.s[i + 1], share(climb.effort[i], climb.effort[i + 1], done))
            };
            atlas.spot.set(Some(Spot { route: climb.route.id.clone(), s }));
            if there {
                let Place { x, y, h } = line.along(s);
                self.climb = None;
                atlas.climbing.set(None);
                if !dom::still() {
                    // A last look around from the top.
                    let (side, away) = (self.camera.side + 35.0, self.camera.away * 1.9);
                    self.fly(Camera { x, y, h, side, away, ..self.camera }, 3200.0);
                }
                return true;
            }
        }
        climb.ease = (climb.ease + passed / 1.6).min(1.0);
        if dom::still() {
            return moving;
        }

        let here = line.along(s);
        let along = (s / line.length).clamp(0.0, 1.0) * (climb.stops.len() - 1) as f64;
        let i = (along as usize).min(climb.stops.len() - 2);
        let (a, b, t) = (climb.stops[i], climb.stops[i + 1], smooth(along - i as f64));
        let side = mix(a.0, b.0, t) + climb.nudge.0;
        let tilt = (mix(a.1, b.1, t) + climb.nudge.1).clamp(TILT.0, TILT.1);
        // The aim trails the climber a little, which takes out the jolts.
        let follow = (passed * 5.0).min(1.0);
        let aim = climb.aim.map_or(here, |p| Place {
            x: mix(p.x, here.x, follow),
            y: mix(p.y, here.y, follow),
            h: mix(p.h, here.h, follow),
        });
        climb.aim = Some(aim);
        let (from, w) = (climb.from, smooth(climb.ease));
        self.camera = Camera {
            side: from.side + turn(from.side, side) * w,
            tilt: mix(from.tilt, tilt, w),
            away: mix_away(from.away, climb.away * climb.nudge.2, w),
            x: mix(from.x, aim.x, w),
            y: mix(from.y, aim.y, w),
            h: mix(from.h, aim.h, w),
        };
        let behind = (aim.x - here.x).hypot(aim.y - here.y).hypot(aim.h - here.h);
        moving || climb.ease < 1.0 || behind > 4.0
    }
}
