//! What a visitor does with routes of their own: draw, save, change, delete, share, and trade as GPX files.

use crate::{
    address, dom,
    draft::{Draft, Kind},
    route::Route,
    saved::{self, Leg, Saved},
    state::{Atlas, Note, SHOW, STAY},
};
use atlas::{compass, gpx, grouped};
use ground::{Place, Way, thin};
use leptos::{prelude::*, task::spawn_local};
use std::sync::Arc;
use web_sys::{FocusOptions, js_sys};

impl Atlas {
    /// Starts to draw, from nothing or from a route that is there already.
    pub fn draw(self, draft: Draft) {
        self.halt();
        self.choose(None, STAY);
        self.hovered.set(None);
        self.draft.set(Some(draft));
        self.back_to_picture();
        self.focus_canvas();
    }

    pub fn focus_canvas(self) {
        if let Some(canvas) = self.parts.canvas.get_untracked() {
            let options = FocusOptions::new();
            options.set_prevent_scroll(true);
            let _ = canvas.focus_with_options(&options);
        }
    }

    /// Changes the draft with the ground at hand.
    pub fn redraw(self, change: impl FnOnce(&mut Draft, &ground::Ground)) {
        let Some(open) = self.open.get_untracked() else { return };
        self.draft.update(|draft| {
            if let Some(draft) = draft {
                change(draft, &open.ground);
            }
        });
    }

    /// Is this spot in the part of the mountain where routes can go?
    pub fn takes(self, place: Place) -> bool {
        self.open.with_untracked(|open| open.as_ref().is_some_and(|o| o.ground.inside(place.x, place.y)))
    }

    pub fn add_point(self, place: Option<Place>) {
        let Some(place) = place else { return };
        if self.takes(place) {
            self.redraw(|draft, ground| draft.add(ground, [place.x, place.y]));
            self.said.set(String::new());
        } else {
            self.said.set("That spot is outside the detailed terrain. Pick one closer to the mountain.".into());
        }
    }

    pub fn save_draft(self) {
        let (Some(open), Some(draft)) = (self.open.get_untracked(), self.draft.get_untracked()) else { return };
        if draft.points.len() < 2 {
            return;
        }
        let mut all: Vec<Saved> = saved::read(saved::ROUTES).unwrap_or_default();
        let name = match draft.name.trim() {
            "" => format!("My route {}", all.len() + 1),
            name => name.to_string(),
        };
        let old = draft.editing.as_ref().and_then(|id| all.iter().position(|s| s.id == *id));
        let now = js_sys::Date::now();
        let id = draft.editing.clone().unwrap_or_else(new_id);
        let leg = |kind: Kind| match kind {
            Kind::Found(Way::Easy) => Leg::Easy,
            Kind::Found(Way::Ridge) => Leg::Ridge,
            Kind::Found(Way::Straight) => Leg::Straight,
            Kind::Track => Leg::Track,
        };
        let world = |line: &[[f64; 2]]| line.iter().map(|&p| round(open.mountain.origin.world(p))).collect();
        let route = Saved {
            id: id.clone(),
            mountain: open.mountain.id.clone(),
            name: name.clone(),
            points: world(&draft.points),
            ways: draft.legs.iter().map(|l| leg(l.kind)).collect(),
            line: world(&thin(&draft.line(), open.ground.near.step * 0.16)),
            made: old.map_or(now, |i| all[i].made),
        };
        match old {
            Some(i) => all[i] = route.clone(),
            None => all.push(route.clone()),
        }
        self.draft.set(None);
        let kept = saved::write(saved::ROUTES, &all);
        if !kept {
            // It can still be shown until the page closes.
            self.shared.set_value(Some(route));
        }
        self.gather();
        self.choose(Some(id.as_str().into()), SHOW);
        self.said.set(if kept {
            format!("Saved {name} in this browser.")
        } else {
            format!("{name} is on the map, but this browser won't store it. Copy its link to keep it.")
        });
    }

    /// Leaves the draft. If it was a new version of a saved route, that one comes back.
    pub fn cancel_draft(self) {
        let old = self.draft.get_untracked().and_then(|draft| draft.editing);
        self.draft.set(None);
        self.said.set(String::new());
        if let Some(id) = old {
            self.choose(Some(id.as_str().into()), crate::state::How { fly: false, scroll: true });
        }
    }

    pub fn edit(self, route: &Route) {
        let (Some(open), Some(saved)) = (self.open.get_untracked(), route.drawn()) else { return };
        let local = |points: &[[f64; 2]]| points.iter().map(|&p| open.mountain.origin.local(p)).collect::<Vec<_>>();
        let draft = match saved.ways() {
            Some(ways) => Draft::found(saved.name.clone(), local(&saved.points), &ways, &open.ground),
            None => Draft::track(saved.name.clone(), local(&saved.line)),
        };
        self.draw(Draft { editing: Some(saved.id.clone()), ..draft });
        self.hide(&route.id);
    }

    pub fn delete(self, route: &Route) {
        let mut all: Vec<Saved> = saved::read(saved::ROUTES).unwrap_or_default();
        all.retain(|s| *s.id != *route.id);
        let gone = saved::write(saved::ROUTES, &all);
        self.shared.update_value(|shared| {
            if shared.as_ref().is_some_and(|s| *s.id == *route.id) {
                *shared = None;
            }
        });
        self.gather();
        let name = &route.name;
        self.said.set(if gone { format!("Deleted {name}.") } else { format!("This browser won't let go of {name}.") });
    }

    /// Saves a route that came with a link.
    pub fn keep(self, route: &Route) {
        let Some(saved) = route.drawn() else { return };
        let mut all: Vec<Saved> = saved::read(saved::ROUTES).unwrap_or_default();
        all.push(Saved { made: js_sys::Date::now(), ..saved.clone() });
        let kept = saved::write(saved::ROUTES, &all);
        self.gather();
        let name = &route.name;
        self.said.set(if kept {
            format!("Saved {name} in this browser.")
        } else {
            "This browser won't store it.".into()
        });
    }

    /// Takes in a route from a link.
    pub fn receive(self, mountain: &str, name: String, line: Vec<[f64; 2]>) {
        let name = if name.trim().is_empty() { "Shared route".into() } else { name };
        let made = js_sys::Date::now();
        let (points, ways) = (Vec::new(), Vec::new());
        self.shared.set_value(Some(Saved { id: new_id(), mountain: mountain.into(), name, points, ways, line, made }));
    }

    pub fn copy_link(self, route: Arc<Route>) {
        let Some(saved) = route.drawn() else { return };
        let link = address::with_route(&self.page(&saved.mountain), &saved.name, &saved.line);
        spawn_local(async move {
            let done = dom::copy(&link).await;
            self.said.set(if done {
                "Copied a link. The route is inside it, so anyone who opens it sees the same line.".into()
            } else {
                "This browser won't let a page copy text.".into()
            });
        });
    }

    pub fn download(self, route: &Route) {
        let Some(open) = self.open.get_untracked() else { return };
        let line = &route.line;
        let points = (0..line.s.len()).map(|i| {
            let [lat, lon] = open.mountain.origin.world([line.x[i], line.y[i]]);
            [lat, lon, line.h[i]]
        });
        let text = gpx::write(&route.name, points);
        let done = dom::download(&gpx::file_name(&route.name), "application/gpx+xml", &text);
        self.said
            .set(if done.is_ok() { "Downloaded as a GPX file." } else { "This browser refused the download." }.into());
    }

    /// Opens a GPX file on the mountain.
    pub fn read_file(self, name: &str, text: &str) {
        let Some(open) = self.open.get_untracked() else { return };
        let Some(track) = gpx::read(text) else {
            self.said.set(format!("{name} isn't a GPX file."));
            return;
        };
        if track.points.len() < 2 {
            self.said.set(format!("{name} has no track in it."));
            return;
        }
        let points: Vec<_> = track.points.iter().map(|&p| open.mountain.origin.local(p)).collect();
        let inside: Vec<_> = points.iter().copied().filter(|p| open.ground.inside(p[0], p[1])).collect();
        if inside.len() < 2 || inside.len() * 2 < points.len() {
            let away = grouped(points[0][0].hypot(points[0][1]) / 1000.0);
            let mountain = &open.mountain.name;
            self.said.set(format!("That track starts {away} km from {mountain}. Choose its own mountain first."));
            return;
        }
        let part = inside.len() < points.len();
        let line = thin(&inside, open.ground.near.step * 0.2);
        let name = if track.name.is_empty() {
            name.rsplit_once('.').map_or(name, |(name, _)| name).to_string()
        } else {
            track.name
        };
        self.on_stage(|stage| stage.fly_over(&line));
        self.draw(Draft::track(name, line));
        self.said
            .set(if part { "Part of this track is outside the detailed terrain and was left out." } else { "" }.into());
    }

    /// Says what the ground is like at a spot.
    pub fn describe(self, place: Option<Place>) {
        let Some(open) = self.open.get_untracked() else { return };
        let Some(place) = place else {
            self.note.set(Note::default());
            return;
        };
        let height = untrack(|| self.units()).height(place.h);
        let lie = open.ground.near.covers(place.x, place.y, 0.0).then(|| open.ground.lie(place.x, place.y));
        let slope = match lie {
            Some(lie) if lie.slope < 4.0 => ", nearly flat".into(),
            Some(lie) => format!(", {:.0}° slope facing {}", lie.slope, compass(lie.faces)),
            None => String::new(),
        };
        self.note.set(Note(String::new(), height + &slope));
    }
}

/// Six decimals of a degree are about ten centimetres.
fn round(point: [f64; 2]) -> [f64; 2] {
    point.map(|v| (v * 1e6).round() / 1e6)
}

fn new_id() -> String {
    format!("r{:x}{:03x}", js_sys::Date::now() as u64, (js_sys::Math::random() * 4096.0) as u32)
}
