//! Names, camps and numbers that stand on the mountain. They are ordinary elements, moved to where their spot appears.
//! The most important ones go first, and those that would cover them wait.

use crate::route::Id;
use ground::{Ground, Place};
use std::collections::BTreeSet;
use viewer::{Seen, View, sees};
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

pub enum Role {
    Climber,
    /// A point of the route that is being drawn.
    Pin(usize),
    Summit,
    Camp,
    /// The number of a route. It can stand at several places, best first, and stays where it is while it can.
    Badge {
        route: Id,
        spots: Vec<Place>,
        at: Option<usize>,
    },
    Peak,
    Glacier,
}

pub struct Mark {
    pub key: usize,
    pub node: HtmlElement,
    pub role: Role,
    pub place: Place,
    /// Width and height in pixels, once measured.
    size: Option<(f64, f64)>,
}

impl Mark {
    pub fn new(node: HtmlElement, role: Role, place: Place) -> Self {
        Self { key: 0, node, role, place, size: None }
    }

    /// The part that takes up room.
    fn label(&self) -> Option<HtmlElement> {
        match self.role {
            Role::Camp => self.node.last_element_child().and_then(|e| e.dyn_into().ok()),
            _ => Some(self.node.clone()),
        }
    }

    fn size(&mut self) -> (f64, f64) {
        let measure = |e: HtmlElement| (e.offset_width() as f64, e.offset_height() as f64);
        let size = self.size.unwrap_or_else(|| self.label().map_or((0.0, 0.0), measure));
        self.size = Some(size);
        size
    }

    fn show(&self, x: f64, y: f64) {
        let _ = self.node.style().set_property("transform", &format!("translate({x:.1}px,{y:.1}px)"));
        let _ = self.node.class_list().remove_1("off");
    }

    fn hide(&self) {
        let _ = self.node.class_list().add_1("off");
    }

    fn fade(&self, opacity: &str) {
        let _ = self.node.style().set_property("opacity", opacity);
    }
}

/// What is on show, as far as the marks need to know.
pub struct Showing<'a> {
    pub names: bool,
    pub drafting: bool,
    pub climbing: bool,
    pub climber: Option<Place>,
    pub pins: Vec<Place>,
    pub chosen: Option<&'a Id>,
    pub hidden: &'a BTreeSet<Id>,
}

#[derive(Default)]
pub struct Marks {
    marks: Vec<Mark>,
    next: usize,
}

/// Left, top, right and bottom.
type Rect = [f64; 4];

/// The room that has been given away.
struct Taken(Vec<Rect>);

impl Taken {
    fn free(&self, r: &Rect) -> bool {
        self.0.iter().all(|t| r[0] >= t[2] || r[2] <= t[0] || r[1] >= t[3] || r[3] <= t[1])
    }

    fn take(&mut self, r: Rect) {
        self.0.push(r);
    }
}

impl Marks {
    /// Returns a key to take it away again.
    pub fn add(&mut self, mark: Mark) -> usize {
        self.next += 1;
        self.marks.push(Mark { key: self.next, ..mark });
        self.next
    }

    pub fn remove(&mut self, key: usize) {
        self.marks.retain(|m| m.key != key);
    }

    /// Texts have changed, so they need new measurements.
    pub fn measure_again(&mut self) {
        self.marks.iter_mut().for_each(|m| m.size = None);
    }

    /// Puts every mark in its place, or hides it.
    pub fn arrange(&mut self, view: &View, ground: &Ground, showing: &Showing) {
        let (width, height) = (view.width, view.height);
        // Where a spot is in the window, if it's in there.
        let seen = |p: Place, lift: f64| -> Option<Seen> {
            let seen = view.project(Place { h: p.h + lift, ..p });
            let inside =
                seen.ahead > 1.0 && (-30.0..width + 30.0).contains(&seen.x) && (-10.0..height + 10.0).contains(&seen.y);
            inside.then_some(seen)
        };
        let clear = |p: Place, lift: f64| sees(ground, view.eye, p, lift);
        let mut taken = Taken(Vec::new());

        for mark in self.marks.iter().filter(|m| matches!(m.role, Role::Climber)) {
            match showing.climber.and_then(|p| Some((p, seen(p, 10.0)?))) {
                Some((place, Seen { x, y, .. })) => {
                    mark.fade(if clear(place, 40.0) { "1" } else { ".55" });
                    mark.show(x, y);
                    taken.take([x - 14.0, y - 14.0, x + 82.0, y + 14.0]);
                }
                None => mark.hide(),
            }
        }
        for mark in &self.marks {
            let Role::Pin(i) = mark.role else { continue };
            match showing.pins.get(i).and_then(|&p| Some((p, seen(p, 6.0)?))) {
                Some((place, Seen { x, y, .. })) => {
                    mark.show(x, y);
                    mark.fade(if clear(place, 40.0) { "1" } else { ".45" });
                    taken.take([x - 12.0, y - 12.0, x + 12.0, y + 12.0]);
                }
                None => mark.hide(),
            }
        }
        for mark in self.marks.iter_mut().filter(|m| matches!(m.role, Role::Summit)) {
            let Some(Seen { x, y, .. }) = seen(mark.place, 6.0).filter(|_| showing.names) else {
                mark.hide();
                continue;
            };
            let (w, h) = mark.size();
            taken.take([x - w / 2.0, y - h, x + w / 2.0, y - 8.0]);
            if clear(mark.place, 60.0) {
                mark.show(x - w / 2.0, y - h);
            } else {
                mark.hide();
            }
        }
        for mark in self.marks.iter_mut().filter(|m| matches!(m.role, Role::Camp)) {
            let Some(Seen { x, y, .. }) = seen(mark.place, 6.0).filter(|_| clear(mark.place, 40.0)) else {
                mark.hide();
                continue;
            };
            mark.show(x, y);
            let (w, _) = mark.size();
            let right = [x + 8.0, y - 10.0, x + 15.0 + w, y + 9.0];
            let left = [x - 15.0 - w, y - 10.0, x - 8.0, y + 9.0];
            let to_right = taken.free(&right) && right[2] < width;
            let to_left = !to_right && taken.free(&left) && left[0] > 0.0;
            // Without room for its name, a camp is just a dot.
            if let Some(label) = mark.label() {
                let show = if to_right || to_left { "" } else { "hidden" };
                let _ = label.style().set_property("visibility", show);
            }
            let _ = mark.node.class_list().toggle_with_force("left", to_left);
            taken.take([x - 7.0, y - 7.0, x + 7.0, y + 7.0]);
            if to_right || to_left {
                taken.take(if to_right { right } else { left });
            }
        }
        for mark in &mut self.marks {
            let Role::Badge { route, spots, at } = &mut mark.role else { continue };
            let route = Some(&*route);
            let away = showing.climbing && showing.chosen.is_some() && showing.chosen != route;
            if showing.drafting || away || route.is_some_and(|r| showing.hidden.contains(r)) {
                *at = None;
                mark.hide();
                continue;
            }
            let found = at.iter().copied().chain(0..spots.len()).find_map(|k| {
                let Seen { x, y, .. } = seen(spots[k], 6.0)?;
                let inside = (16.0..width - 16.0).contains(&x) && (16.0..height - 16.0).contains(&y);
                let rect = [x - 17.0, y - 17.0, x + 17.0, y + 17.0];
                (inside && taken.free(&rect) && clear(spots[k], 16.0)).then_some((k, x, y, rect))
            });
            *at = found.map(|(k, ..)| k);
            match found {
                Some((_, x, y, rect)) => {
                    taken.take(rect);
                    mark.show(x, y);
                }
                None => mark.hide(),
            }
        }
        for mark in &mut self.marks {
            let up = match mark.role {
                Role::Peak => 1.0,
                Role::Glacier => 0.5,
                _ => continue,
            };
            let Some(at) = seen(mark.place, 6.0).filter(|_| showing.names && clear(mark.place, 55.0)) else {
                mark.hide();
                continue;
            };
            let (w, h) = mark.size();
            let (x, y) = (at.x - w / 2.0, at.y - h * up);
            let rect = [x - 5.0, y - 2.0, x + w + 5.0, y + h + 1.0];
            let inside = x >= 3.0 && x + w <= width - 3.0 && y >= 2.0 && y + h <= height - 30.0;
            if inside && taken.free(&rect) {
                taken.take(rect);
                mark.show(x, y);
                mark.fade(if at.ahead > 26_000.0 { ".8" } else { "1" });
            } else {
                mark.hide();
            }
        }
    }
}
