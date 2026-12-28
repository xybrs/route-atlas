//! Fingers and the mouse on the picture.

use super::Stage;
use crate::{dom, route::Id};
use ground::Place;
use leptos::prelude::*;
use web_sys::PointerEvent;

/// A finger or mouse button that is down.
struct Touch {
    id: i32,
    x: f64,
    y: f64,
    button: i16,
    time: f64,
    /// Pixels per millisecond.
    speed: (f64, f64),
}

/// Two fingers: the point between them, how far apart they are, and at what angle.
#[derive(Clone, Copy)]
struct Pinch {
    x: f64,
    y: f64,
    apart: f64,
    angle: f64,
}

#[derive(Default)]
pub struct Hands {
    touches: Vec<Touch>,
    /// Pixels moved since the first finger came down. Less than a few is a tap.
    trip: f64,
    /// There was a second finger. Then letting go neither taps nor pushes.
    pinched: bool,
    pinch: Option<Pinch>,
}

const TAP: f64 = 5.0;

/// What a tap landed on.
pub enum Tap {
    Route(Id, f64),
    Ground(Option<Place>),
}

impl Hands {
    pub fn busy(&self) -> bool {
        !self.touches.is_empty()
    }
}

impl Stage {
    fn local(&self, e: &PointerEvent) -> (f64, f64) {
        let area = self.canvas.get_bounding_client_rect();
        (e.client_x() as f64 - area.left(), e.client_y() as f64 - area.top())
    }

    /// The spot on the ground under a finger or the mouse.
    pub fn pick_under(&self, e: &PointerEvent) -> Option<Place> {
        let (x, y) = self.local(e);
        self.pick(x, y)
    }

    pub fn press(&mut self, e: &PointerEvent) {
        let _ = self.canvas.set_pointer_capture(e.pointer_id());
        let (x, y) = self.local(e);
        if self.hands.touches.is_empty() {
            (self.hands.trip, self.hands.pinched) = (0.0, false);
        }
        self.hands.touches.retain(|t| t.id != e.pointer_id());
        let touch = Touch { id: e.pointer_id(), x, y, button: e.button(), time: e.time_stamp(), speed: (0.0, 0.0) };
        self.hands.touches.push(touch);
        self.hands.pinched |= self.hands.touches.len() > 1;
        self.hands.pinch = None;
        self.hold();
    }

    /// `true` if this moved the picture. `stop` is called if the visitor takes over from a climb.
    pub fn drag(&mut self, e: &PointerEvent, stop: impl FnOnce()) -> bool {
        let (x, y) = self.local(e);
        let hands = &mut self.hands;
        let alone = hands.touches.len() == 1;
        let Some(touch) = hands.touches.iter_mut().find(|t| t.id == e.pointer_id()) else { return false };
        let (dx, dy) = (x - touch.x, y - touch.y);
        hands.trip += dx.hypot(dy);
        if alone && hands.trip < TAP {
            return false;
        }
        let passed = (e.time_stamp() - touch.time).max(8.0);
        touch.speed = (touch.speed.0 * 0.6 + dx / passed * 0.4, touch.speed.1 * 0.6 + dy / passed * 0.4);
        (touch.x, touch.y, touch.time) = (x, y, e.time_stamp());
        let button = touch.button;
        if alone {
            if button == 2 || button == 1 || e.shift_key() || e.ctrl_key() || e.meta_key() {
                stop();
                self.climb = None;
                self.pan(dx, dy);
            } else {
                self.turn(dx, dy);
            }
        } else if let [a, b] = &hands.touches[..] {
            let now = Pinch {
                x: (a.x + b.x) / 2.0,
                y: (a.y + b.y) / 2.0,
                apart: (a.x - b.x).hypot(a.y - b.y),
                angle: (b.y - a.y).atan2(b.x - a.x),
            };
            if let Some(last) = hands.pinch.replace(now) {
                if self.climb.is_none() {
                    self.pan(now.x - last.x, now.y - last.y);
                }
                self.zoom(last.apart / now.apart.max(20.0), Some((now.x, now.y)));
                self.twist(viewer::guide::turn(last.angle.to_degrees(), now.angle.to_degrees()));
            }
        }
        self.wake();
        true
    }

    /// A finger comes up. Returns what it tapped, if it did.
    pub fn lift(&mut self, e: &PointerEvent, cancelled: bool) -> Option<Tap> {
        let i = self.hands.touches.iter().position(|t| t.id == e.pointer_id())?;
        let touch = self.hands.touches.remove(i);
        self.hands.pinch = None;
        // The picture may have been waiting for this to become sharp again.
        self.wake();
        if cancelled || self.hands.busy() || self.hands.pinched || touch.button != 0 || self.subject.is_none() {
            return None;
        }
        if self.hands.trip < TAP {
            let (x, y) = self.local(e);
            let reach = if e.pointer_type() == "mouse" { 9.0 } else { 18.0 };
            let drawing = self.atlas.draft.with_untracked(Option::is_some);
            let route = if drawing { None } else { self.route_at(x, y, reach) };
            return Some(route.map_or_else(|| Tap::Ground(self.pick(x, y)), |(id, s)| Tap::Route(id, s)));
        }
        if self.climb.is_none() && !dom::still() && e.time_stamp() - touch.time < 60.0 {
            let k = 189_000.0 / self.width.max(420.0);
            self.push((-touch.speed.0 * k).clamp(-160.0, 160.0), (touch.speed.1 * k).clamp(-70.0, 70.0));
        }
        None
    }
}
