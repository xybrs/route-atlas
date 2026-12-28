//! The picture of the mountain, and everything that moves in it.

mod hands;
mod marks;
mod motion;

pub use hands::{Hands, Tap};
pub use marks::{Mark, Marks, Role};

use crate::{
    dom,
    route::{DRAFT, Id, Route},
    state::{Atlas, Open},
};
use ground::Place;
use leptos::prelude::*;
use motion::{Climb, Flight, Glide};
use std::{rc::Rc, sync::Arc, time::Duration};
use viewer::{Camera, Look, Model, Palette, Scene, Strokes, View, css, guide::Frame};
use web_sys::{HtmlCanvasElement, ImageBitmap};

/// The two satellite pictures.
pub struct Photos {
    pub near: ImageBitmap,
    pub far: ImageBitmap,
}

pub struct Stage {
    atlas: Atlas,
    canvas: HtmlCanvasElement,
    /// `None` if this browser can't draw in 3D. Everything else still works then.
    scene: Option<Scene>,
    subject: Option<(Arc<Open>, Rc<Photos>)>,
    width: f64,
    height: f64,
    camera: Camera,
    /// What the last picture showed.
    view: Option<View>,
    pub marks: Marks,
    pub hands: Hands,

    flight: Option<Flight>,
    glide: Option<Glide>,
    climb: Option<Climb>,
    /// When the routes started to appear, in milliseconds.
    reveal: Option<f64>,

    /// A new picture is on its way.
    waiting: bool,
    /// When the last picture was drawn, if more came right after it.
    last: Option<f64>,
    /// Slow machines get fewer pixels while things move, and a sharp picture once they rest.
    quality: f64,
    pace: f64,
    slow: (u32, f64),
    rest: Option<TimeoutHandle>,
    /// Routes on the graphics card.
    drawn: Vec<Arc<Route>>,
}

/// How long the routes take to appear, in milliseconds.
const REVEAL: f64 = 1700.0;

impl Stage {
    pub fn new(atlas: Atlas, canvas: HtmlCanvasElement) -> Self {
        let size = canvas.get_bounding_client_rect();
        Self {
            atlas,
            scene: Scene::new(canvas.clone()),
            canvas,
            subject: None,
            width: size.width().max(1.0),
            height: size.height().max(1.0),
            camera: Camera { side: 180.0, tilt: 15.0, away: 12_000.0, x: 0.0, y: 0.0, h: 5000.0 },
            view: None,
            marks: Marks::default(),
            hands: Hands::default(),
            flight: None,
            glide: None,
            climb: None,
            reveal: None,
            waiting: false,
            last: None,
            quality: 1.0,
            pace: 1.0,
            slow: (0, 0.0),
            rest: None,
            drawn: Vec::new(),
        }
    }

    pub fn works(&self) -> bool {
        self.scene.is_some()
    }

    /// Puts a mountain on the stage.
    pub fn show(&mut self, open: Arc<Open>, photos: Rc<Photos>) {
        self.subject = Some((open, photos));
        (self.flight, self.glide, self.climb) = (None, None, None);
        self.fill();
        self.camera = self.whole();
        self.reveal = (!dom::still()).then(dom::now);
    }

    /// Hands everything to the graphics card.
    fn fill(&mut self) {
        self.drawn.clear();
        let (Some(scene), Some((open, photos))) = (&mut self.scene, &self.subject) else { return };
        let km = open.mountain.near.km;
        let contour = if (12.0..=40.0).contains(&km) { 100.0 } else { 50.0 };
        scene.show(Model { ground: &open.ground, photo: &photos.near, photo_far: &photos.far, contour });
    }

    /// The graphics card lost everything, for example because the computer slept. Starts over.
    pub fn restore(&mut self) {
        self.scene = Scene::new(self.canvas.clone());
        self.fill();
        self.put_lines();
        self.light();
        self.wake();
    }

    pub fn close(&self) {
        if let Some(scene) = &self.scene {
            scene.close();
        }
    }

    pub fn resize(&mut self, width: f64, height: f64) {
        if width > 0.0 && height > 0.0 && (self.width, self.height) != (width, height) {
            (self.width, self.height) = (width, height);
            // At once, or the picture would flicker.
            self.draw();
        }
    }

    /// Brings the lines up to date with the routes.
    pub fn put_lines(&mut self) {
        let Some(scene) = &mut self.scene else { return };
        let routes = self.atlas.routes.get_untracked();
        for gone in self.drawn.iter().filter(|old| routes.iter().all(|r| r.id != old.id)) {
            scene.remove(&gone.id);
        }
        for route in &routes {
            if self.drawn.iter().all(|old| !Arc::ptr_eq(old, route)) {
                scene.put(&route.id, &route.line, route.color.rgb());
            }
        }
        self.drawn = routes;
        match self.atlas.draft_line.get_untracked() {
            Some(line) => scene.put(DRAFT, &line, atlas::Color::Ink.rgb()),
            None => scene.remove(DRAFT),
        }
        self.wake();
    }

    /// The hour that the sun is at.
    pub fn hour(atlas: Atlas, open: &Open) -> f64 {
        let sun = open.mountain.sun;
        atlas.hour.get().unwrap_or(if atlas.dark() { sun.low } else { sun.hour })
    }

    /// Moves the sun. Returns the colour of the sky overhead.
    pub fn light(&mut self) -> Option<String> {
        let (open, _) = self.subject.as_ref()?;
        let sun = open.mountain.sun.at(open.mountain.origin, untrack(|| Self::hour(self.atlas, open)));
        if let Some(scene) = &mut self.scene {
            scene.light(&open.ground, sun);
        }
        self.wake();
        Some(css(Palette::at(sun.height).top))
    }

    /// Asks for a new picture.
    pub fn wake(&mut self) {
        if !self.waiting {
            self.waiting = true;
            let atlas = self.atlas;
            request_animation_frame(move || {
                atlas.on_stage(Stage::tick);
            });
        }
    }

    fn tick(&mut self) {
        self.waiting = false;
        let now = dom::now();
        let passed = self.last.map_or(0.0, |last| ((now - last) / 1000.0).min(0.1));
        let flying = self.fly_on(now);
        let gliding = self.glide_on(passed);
        let climbing = self.climb_on(passed);
        let revealing = self.reveal.is_some_and(|start| now - start < REVEAL);
        if !revealing {
            self.reveal = None;
        }
        let moving = flying || gliding || climbing || revealing;
        self.keep_pace(moving, passed);
        self.last = moving.then_some(now);
        self.draw();
        if moving {
            self.wake();
        }
    }

    /// Chooses how many pixels to use.
    fn keep_pace(&mut self, moving: bool, passed: f64) {
        if moving {
            if passed > 0.0 {
                self.slow = (self.slow.0 + 1, self.slow.1 + passed);
                if self.slow.0 == 14 {
                    if self.slow.1 / 14.0 > 0.055 {
                        self.pace = (self.pace * 0.75).max(0.5);
                    }
                    self.slow = (0, 0.0);
                }
            }
            if let Some(rest) = self.rest.take() {
                rest.clear();
            }
            self.quality = self.pace;
        } else if self.quality < 1.0 && self.rest.is_none() {
            let atlas = self.atlas;
            let sharpen = move || {
                atlas.on_stage(|stage| {
                    stage.rest = None;
                    if !stage.hands.busy() {
                        stage.quality = 1.0;
                        stage.wake();
                    }
                });
            };
            self.rest = set_timeout_with_handle(sharpen, Duration::from_millis(160)).ok();
        }
    }

    fn draw(&mut self) {
        let Some((open, _)) = &self.subject else { return };
        let atlas = self.atlas;
        let view = View::new(&mut self.camera, &open.ground, self.width, self.height);
        let settings = atlas.settings.get_untracked();
        let drafting = atlas.draft.with_untracked(Option::is_some);
        let chosen = atlas.chosen.get_untracked();
        let hovered = atlas.hovered.get_untracked();
        let hidden = atlas.hidden.read_untracked();
        if let Some(scene) = &mut self.scene {
            let sharpness = window().device_pixel_ratio().clamp(0.5, 2.0) * self.quality;
            scene.resize(self.width, self.height, sharpness);
            let part = self.reveal.map_or(1.0, |start| ((dom::now() - start) / REVEAL).clamp(0.0, 1.0));
            let look =
                Look { surface: settings.surface(), contours: settings.contours, paper: atlas.paper.get_untracked() };
            let strokes = Strokes {
                chosen: if drafting { Some(DRAFT) } else { chosen.as_deref() },
                hovered: hovered.as_deref(),
                shown: &|id| !hidden.contains(id),
                reveal: 1.0 - (1.0 - part).powi(2),
            };
            scene.draw(&view, self.camera.away, look, &strokes);
        }
        let showing = marks::Showing {
            names: settings.names,
            drafting,
            climbing: atlas.climbing.get_untracked().is_some(),
            climber: untrack(|| atlas.climber()),
            pins: self.pins(),
            chosen: chosen.as_ref(),
            hidden: &hidden,
        };
        self.marks.arrange(&view, &open.ground, &showing);
        if let Some(needle) = atlas.parts.needle.get_untracked() {
            let _ = needle.set_attribute("transform", &format!("rotate({:.1} 13 13)", 180.0 - self.camera.side));
        }
        self.view = Some(view);
    }

    // What others may ask about the picture.

    /// The points of the route that's being drawn.
    fn pins(&self) -> Vec<Place> {
        let Some((open, _)) = &self.subject else { return Vec::new() };
        let place = |&[x, y]: &[f64; 2]| Place { x, y, h: open.ground.at(x, y) };
        self.atlas.draft.with_untracked(|draft| draft.iter().flat_map(|d| &d.points).map(place).collect())
    }

    /// The spot some pixels away from one of those points.
    pub fn pick_beside(&self, pin: usize, dx: f64, dy: f64) -> Option<Place> {
        let seen = self.view.as_ref()?.project(*self.pins().get(pin)?);
        self.pick(seen.x + dx, seen.y + dy)
    }

    /// The spot on the ground under a point in the window.
    pub fn pick(&self, x: f64, y: f64) -> Option<Place> {
        self.view.as_ref()?.pick(&self.subject.as_ref()?.0.ground, x, y)
    }

    /// The route nearest to a point in the window, if one is within `reach` pixels, and how far along it.
    pub fn route_at(&self, x: f64, y: f64, reach: f64) -> Option<(Id, f64)> {
        let (view, (open, _)) = (self.view.as_ref()?, self.subject.as_ref()?);
        let hidden = self.atlas.hidden.read_untracked();
        let mut best = (reach, None);
        for route in self.atlas.routes.read_untracked().iter().filter(|r| !hidden.contains(&r.id)) {
            let line = &route.line;
            let mut last: Option<(f64, f64, usize)> = None;
            for i in (0..line.s.len()).step_by((line.s.len() / 300).max(1)) {
                let place = line.place(i);
                let seen = view.project(Place { h: place.h + 6.0, ..place });
                if seen.ahead < 1.0 {
                    last = None;
                    continue;
                }
                if let Some((ax, ay, from)) = last {
                    let (dx, dy) = (seen.x - ax, seen.y - ay);
                    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                    let away = (x - ax - dx * t).hypot(y - ay - dy * t);
                    let nearest = if t < 0.5 { from } else { i };
                    if away < best.0 && viewer::sees(&open.ground, view.eye, line.place(nearest), 45.0) {
                        best = (away, Some((route.id.clone(), line.s[nearest])));
                    }
                }
                last = Some((seen.x, seen.y, i));
            }
        }
        best.1
    }

    pub fn middle(&self) -> (f64, f64) {
        (self.width / 2.0, self.height / 2.0)
    }

    fn frame(&self) -> Option<Frame> {
        let (open, _) = self.subject.as_ref()?;
        let nearest = (open.ground.near.step * 34.0).max(350.0);
        Some(Frame { width: self.width, height: self.height, nearest, farthest: open.mountain.far.km * 470.0 })
    }
}
