//! The state that all parts of the block share, and the things that can happen to it.

use crate::{
    address, dom,
    draft::Draft,
    load::Loader,
    route::{self, Id, Route, Stop},
    saved::{self, Saved},
    stage::Stage,
};
use atlas::{Entry, Mountain, Units};
use ground::{Ground, Line, Place};
use leptos::{html, prelude::*, svg};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};
use viewer::Surface;

/// What the block was given when it was put on the page.
#[derive(Clone)]
pub struct Setup {
    /// The web address of the block's own files. Ends in a slash.
    pub home: String,
    pub mountains: Vec<Entry>,
    /// The block is a page of its own, instead of a part of somebody else's. It then follows the page's address, and
    /// takes every turn of the wheel.
    pub whole_page: bool,
}

/// A mountain that has arrived.
pub struct Open {
    pub mountain: Mountain,
    pub ground: Ground,
    pub known: Vec<Arc<Route>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    /// How many bytes are here.
    Waiting(f64),
    Failed,
    Ready,
}

/// A spot on a route, in metres from its start.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub route: Id,
    pub s: f64,
}

/// What this browser remembers from one visit to the next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub feet: bool,
    pub relief: bool,
    pub slope: bool,
    pub contours: bool,
    pub names: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { feet: false, relief: false, slope: false, contours: false, names: true }
    }
}

impl Settings {
    pub fn surface(self) -> Surface {
        match self {
            Self { slope: true, .. } => Surface::Slope,
            Self { relief: true, .. } => Surface::Relief,
            _ => Surface::Satellite,
        }
    }

    pub fn set_surface(&mut self, surface: Surface) {
        (self.relief, self.slope) = (surface == Surface::Relief, surface == Surface::Slope);
    }
}

/// The line of text at the bottom of the picture. The first part is bold.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note(pub String, pub String);

/// Elements that other parts of the block need to find.
#[derive(Clone, Copy, Default)]
pub struct Parts {
    pub sheet: NodeRef<html::Div>,
    pub panel: NodeRef<html::Section>,
    pub cut: NodeRef<html::Section>,
    pub stage: NodeRef<html::Div>,
    pub deck: NodeRef<html::Div>,
    pub versus: NodeRef<html::Section>,
    pub canvas: NodeRef<html::Canvas>,
    /// The hand of the compass on the north button.
    pub needle: NodeRef<svg::G>,
}

/// What else happens when a route is chosen.
#[derive(Clone, Copy)]
pub struct How {
    /// The camera goes to its best view.
    pub fly: bool,
    /// The list scrolls to it.
    pub scroll: bool,
}

/// How the parts of the block are arranged. The container queries in `style.css` go by the same numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The panel is beside the picture.
    Wide,
    /// The same with little height, like a phone on its side. The table covers both.
    Low,
    /// The picture is on top, and everything else scrolls under it.
    Narrow,
}

impl Shape {
    fn of((width, height): (f64, f64)) -> Self {
        if width >= 560.0 && height <= 500.0 {
            Self::Low
        } else if width <= 760.0 {
            Self::Narrow
        } else {
            Self::Wide
        }
    }
}

pub const SHOW: How = How { fly: true, scroll: true };
pub const STAY: How = How { fly: false, scroll: false };

/// Only handles, so it can be copied to wherever it's needed.
#[derive(Clone, Copy)]
pub struct Atlas {
    pub setup: StoredValue<Setup>,
    pub parts: Parts,

    /// The mountain that is open or on its way.
    pub id: RwSignal<Id>,
    pub load: RwSignal<Load>,
    pub open: RwSignal<Option<Arc<Open>>>,
    /// The known routes, then those that visitors drew.
    pub routes: RwSignal<Vec<Arc<Route>>>,

    pub chosen: RwSignal<Option<Id>>,
    pub hovered: RwSignal<Option<Id>>,
    pub hidden: RwSignal<BTreeSet<Id>>,
    pub spot: RwSignal<Option<Spot>>,
    /// Whether a climb is moving or paused. `None` if there isn't one.
    pub climbing: RwSignal<Option<bool>>,

    pub draft: RwSignal<Option<Draft>>,
    pub draft_line: Memo<Option<Arc<Line>>>,
    /// Drawings that were left behind on other mountains.
    drafts: StoredValue<HashMap<Id, Draft>>,
    /// A route that came with the link.
    pub shared: StoredValue<Option<Saved>>,

    pub settings: RwSignal<Settings>,
    /// The hour that the visitor picked. `None` leaves it to the mountain.
    pub hour: RwSignal<Option<f64>>,
    /// The colour of the page around the picture.
    pub paper: RwSignal<[u8; 3]>,
    /// The width and height of the whole block.
    pub size: RwSignal<(f64, f64)>,
    /// The table of all routes is open.
    pub versus: RwSignal<bool>,
    /// The text about sources is open.
    pub about: RwSignal<bool>,
    /// This browser can't draw in 3D.
    pub flat: RwSignal<bool>,

    pub note: RwSignal<Note>,
    /// News for the visitor, read out by screen readers.
    pub said: RwSignal<String>,
    stage: StoredValue<Option<Stage>, LocalStorage>,
    pub loader: StoredValue<Loader, LocalStorage>,
}

impl Atlas {
    pub fn new(setup: Setup, first: &str) -> Self {
        let open = RwSignal::new(None::<Arc<Open>>);
        let draft = RwSignal::new(None::<Draft>);
        let draft_line = Memo::new(move |_| {
            let open = open.get()?;
            draft.with(|d| d.as_ref()?.lay(&open.ground).map(Arc::new))
        });
        Self {
            setup: StoredValue::new(setup),
            parts: Parts::default(),
            id: RwSignal::new(first.into()),
            load: RwSignal::new(Load::Waiting(0.0)),
            open,
            routes: RwSignal::default(),
            chosen: RwSignal::default(),
            hovered: RwSignal::default(),
            hidden: RwSignal::default(),
            spot: RwSignal::default(),
            climbing: RwSignal::default(),
            draft,
            draft_line,
            drafts: StoredValue::default(),
            shared: StoredValue::default(),
            settings: RwSignal::new(saved::read(saved::SETTINGS).unwrap_or_default()),
            hour: RwSignal::default(),
            paper: RwSignal::new([255; 3]),
            size: RwSignal::new((1280.0, 800.0)),
            versus: RwSignal::default(),
            about: RwSignal::default(),
            flat: RwSignal::default(),
            note: RwSignal::default(),
            said: RwSignal::default(),
            stage: StoredValue::new_local(None),
            loader: StoredValue::new_local(Loader::default()),
        }
    }

    pub fn use_here() -> Self {
        expect_context()
    }

    // Looking things up.

    pub fn whole_page(self) -> bool {
        self.setup.with_value(|s| s.whole_page)
    }

    pub fn entry(self, id: &str) -> Option<Entry> {
        self.setup.with_value(|s| s.mountains.iter().find(|m| m.id == id).cloned())
    }

    pub fn units(self) -> Units {
        Units { feet: self.settings.read().feet }
    }

    pub fn dark(self) -> bool {
        self.paper.get().iter().map(|&v| v as u32).sum::<u32>() < 3 * 128
    }

    pub fn shape(self) -> Shape {
        Shape::of(self.size.get_untracked())
    }

    pub fn route(self, id: &str) -> Option<Arc<Route>> {
        self.routes.read().iter().find(|r| &*r.id == id).cloned()
    }

    pub fn chosen_route(self) -> Option<Arc<Route>> {
        self.chosen.get().and_then(|id| self.route(&id))
    }

    /// The routes that aren't hidden.
    pub fn shown(self) -> Vec<Arc<Route>> {
        let hidden = self.hidden.read();
        self.routes.read().iter().filter(|r| !hidden.contains(&r.id)).cloned().collect()
    }

    /// Where the marker of the climber is, and how high.
    pub fn climber(self) -> Option<Place> {
        let spot = self.spot.get()?;
        Some(self.route(&spot.route)?.line.along(spot.s))
    }

    // The picture.

    pub fn set_stage(self, stage: Option<Stage>) {
        self.flat.set(stage.as_ref().is_some_and(|stage| !stage.works()));
        self.stage.set_value(stage);
    }

    /// Does something with the picture. `None` if there isn't one, or if it's busy.
    pub fn on_stage<T>(self, f: impl FnOnce(&mut Stage) -> T) -> Option<T> {
        self.stage.try_update_value(|stage| stage.as_mut().map(f)).flatten()
    }

    pub fn wake(self) {
        self.on_stage(Stage::wake);
    }

    // Choosing.

    pub fn choose(self, id: Option<Id>, how: How) {
        self.halt();
        self.spot.set(None);
        if self.chosen.get_untracked() != id {
            self.chosen.set(id.clone());
        }
        let Some(route) = id.as_ref().and_then(|id| untrack(|| self.route(id))) else { return };
        self.note.set(Note::default());
        self.unhide(&route.id);
        if how.fly {
            self.on_stage(|stage| stage.fly_to(&route));
        }
        if how.scroll {
            // The list opens up first.
            request_animation_frame(move || self.bring(&format!("[data-route='{}']", route.id)));
        }
    }

    pub fn hover(self, id: Option<Id>) {
        let drawing = self.draft.with_untracked(Option::is_some);
        if self.hovered.get_untracked() != id && !(drawing && id.is_some()) {
            self.hovered.set(id);
        }
    }

    pub fn unhide(self, id: &Id) {
        if self.hidden.with_untracked(|h| h.contains(id)) {
            self.hidden.update(|h| {
                h.remove(id);
            });
        }
    }

    pub fn hide(self, id: &Id) {
        self.hidden.update(|h| {
            h.insert(id.clone());
        });
    }

    pub fn toggle(self, id: &Id) {
        if self.hidden.with_untracked(|h| h.contains(id)) {
            self.unhide(id);
        } else {
            self.hide(id);
            if self.chosen.get_untracked().as_ref() == Some(id) {
                self.choose(None, STAY);
            }
        }
    }

    /// Hides every known route, or shows them all if some are hidden.
    pub fn toggle_all(self) {
        let known: Vec<Id> =
            self.open.get_untracked().map_or(Vec::new(), |o| o.known.iter().map(|r| r.id.clone()).collect());
        let some_hidden = self.hidden.with_untracked(|h| known.iter().any(|id| h.contains(id)));
        self.hidden.update(|h| {
            if some_hidden {
                h.retain(|id| !known.contains(id));
            } else {
                h.extend(known.iter().cloned());
            }
        });
        if !some_hidden && self.chosen.get_untracked().is_some_and(|id| known.contains(&id)) {
            self.choose(None, STAY);
        }
    }

    /// Scrolls so that an element starts right under whatever stays at the top.
    pub fn bring(self, selector: &str) {
        let Some(sheet) = self.parts.sheet.get_untracked() else { return };
        let Ok(Some(element)) = sheet.query_selector(selector) else { return };
        let (scroller, lid): (web_sys::Element, f64) = if self.shape() == Shape::Narrow {
            let (stage, deck) = (self.parts.stage.get_untracked(), self.parts.deck.get_untracked());
            (sheet.into(), dom::lid(stage.map(Into::into)) + dom::lid(deck.map(Into::into)))
        } else {
            let Some(panel) = self.parts.panel.get_untracked() else { return };
            (panel.into(), dom::lid(self.parts.cut.get_untracked()))
        };
        let apart = element.get_bounding_client_rect().top() - scroller.get_bounding_client_rect().top();
        dom::scroll_to(&scroller, None, Some(apart + scroller.scroll_top() as f64 - lid));
    }

    /// In a narrow block, scrolls back up to the picture.
    pub fn back_to_picture(self) {
        if self.shape() == Shape::Narrow
            && let Some(sheet) = self.parts.sheet.get_untracked()
        {
            dom::scroll_to(&sheet, None, Some(0.0));
        }
    }

    // Climbing.

    /// Starts to climb a route, or pauses, or goes on.
    pub fn climb(self, route: Arc<Route>) {
        if let Some(moving) = self.climbing.get_untracked() {
            self.climbing.set(Some(!moving));
            return;
        }
        let here =
            self.spot.get_untracked().filter(|spot| spot.route == route.id && spot.s < route.line.length * 0.985);
        if self.chosen.get_untracked().as_ref() != Some(&route.id) {
            self.choose(Some(route.id.clone()), STAY);
        }
        self.spot.set(Some(here.unwrap_or(Spot { route: route.id.clone(), s: 0.0 })));
        self.climbing.set(Some(true));
        self.on_stage(|stage| stage.climb(route));
        self.back_to_picture();
    }

    pub fn halt(self) {
        if self.climbing.get_untracked().is_some() {
            self.climbing.set(None);
            self.on_stage(Stage::stop_climb);
        }
    }

    /// Goes to a camp.
    pub fn visit(self, route: &Arc<Route>, stop: &Stop) {
        self.halt();
        self.spot.set(Some(Spot { route: route.id.clone(), s: stop.s }));
        self.on_stage(|stage| stage.fly_beside(route, stop.s));
        self.back_to_picture();
    }

    // Coming and going.

    /// Clears the table for another mountain.
    pub fn leave(self, next: Id) {
        self.halt();
        if let Some(draft) = self.draft.get_untracked().filter(|d| !d.points.is_empty()) {
            self.drafts.update_value(|drafts| {
                drafts.insert(self.id.get_untracked(), draft);
            });
        }
        self.draft.set(None);
        self.chosen.set(None);
        self.hovered.set(None);
        self.hidden.set(BTreeSet::new());
        self.spot.set(None);
        self.hour.set(None);
        self.said.set(String::new());
        self.routes.set(Vec::new());
        self.open.set(None);
        self.load.set(Load::Waiting(0.0));
        self.id.set(next);
    }

    /// A mountain is ready to be shown. `route` is the one to start with.
    pub fn arrive(self, open: Arc<Open>, route: Option<Id>) {
        self.open.set(Some(open));
        self.gather();
        self.load.set(Load::Ready);
        if let Some(draft) = self.drafts.try_update_value(|d| d.remove(&self.id.get_untracked())).flatten() {
            self.draft.set(Some(draft));
        }
        let shared = self.shared.with_value(|s| s.as_ref().map(|s| Id::from(s.id.as_str())));
        if let Some(route) = shared.or(route).filter(|id| untrack(|| self.route(id)).is_some()) {
            self.choose(Some(route), How { fly: true, scroll: self.shape() != Shape::Narrow });
        }
    }

    /// Puts the known routes together with those that visitors drew.
    pub fn gather(self) {
        let Some(open) = self.open.get_untracked() else { return };
        let here = |saved: &Saved| saved.mountain == open.mountain.id && saved.line.len() > 1;
        let mut own: Vec<Saved> = saved::read(saved::ROUTES).unwrap_or_default();
        own.retain(here);
        let own = ground::order(&own.iter().map(|s| s.made).collect::<Vec<_>>())
            .into_iter()
            .map(|i| own[i].clone())
            .collect::<Vec<_>>();
        // A shared route goes away once it's saved.
        let shared = self.shared.get_value().filter(|s| here(s) && own.iter().all(|o| o.id != s.id));
        let own = own.into_iter().map(|s| (s, false)).chain(shared.map(|s| (s, true)));
        let own = own.enumerate().map(|(i, (saved, shared))| {
            Arc::new(route::drawn(saved, shared, i, &open.mountain, &open.ground, &open.known))
        });
        self.routes.set(open.known.iter().cloned().chain(own).collect());
        let gone = |id: &Id| untrack(|| self.route(id)).is_none();
        if self.chosen.get_untracked().as_ref().is_some_and(gone) {
            self.choose(None, STAY);
        }
    }

    /// The address of a mountain's own page.
    pub fn page(self, id: &str) -> String {
        self.setup.with_value(|s| address::page(&s.home, id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_has_two_shapes() {
        assert_eq!(Shape::of((390.0, 844.0)), Shape::Narrow);
        assert_eq!(Shape::of((844.0, 390.0)), Shape::Low);
        assert_eq!(Shape::of((667.0, 375.0)), Shape::Low);
        assert_eq!(Shape::of((1280.0, 720.0)), Shape::Wide);
        // A small box in somebody's text.
        assert_eq!(Shape::of((360.0, 400.0)), Shape::Narrow);
    }
}
