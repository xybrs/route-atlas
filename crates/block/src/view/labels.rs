use crate::{
    route::{Id, Route},
    stage::{Mark, Role},
    state::{Atlas, SHOW},
};
use ground::Place;
use leptos::{
    ev::{KeyboardEvent, PointerEvent},
    html::{Button, Div, ElementType},
    prelude::*,
};
use std::sync::Arc;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

/// Ties an element to a spot on the mountain for as long as it's on the page.
fn stand<E>(node: NodeRef<E>, role: impl Fn() -> Role + 'static, place: Place)
where
    E: ElementType,
    E::Output: JsCast + Clone + Into<HtmlElement> + 'static,
{
    let atlas = Atlas::use_here();
    let key = StoredValue::new(None);
    Effect::new(move |_| {
        let Some(element) = node.get() else { return };
        let mark = Mark::new(element.into(), role(), place);
        key.set_value(atlas.on_stage(|stage| {
            stage.wake();
            stage.marks.add(mark)
        }));
    });
    on_cleanup(move || {
        if let Some(key) = key.try_get_value().flatten() {
            atlas.on_stage(|stage| stage.marks.remove(key));
        }
    });
}

/// Everything that stands on the mountain.
#[component]
pub fn Labels() -> impl IntoView {
    let atlas = Atlas::use_here();
    // Heights in feet are wider than in metres.
    Effect::new(move |_| {
        atlas.units();
        atlas.on_stage(|stage| {
            stage.marks.measure_again();
            stage.wake();
        });
    });
    let names = move || {
        let open = atlas.open.get()?;
        let (m, ground) = (&open.mountain, &open.ground);
        let place = |[x, y]: [f64; 2]| Place { x, y, h: ground.at(x, y) };
        let summit =
            view! { <Name name=m.name.clone() height=Some(m.height) place=place(m.summit) role=|| Role::Summit/> };
        let peaks = m.peaks.iter().map(|p| {
            view! { <Name name=p.name.clone() height=p.height place=place(p.at) role=|| Role::Peak/> }
        });
        let ice = m.ice.iter().map(|p| {
            view! { <Name name=p.name.clone() height=None place=place(p.at) role=|| Role::Glacier/> }
        });
        Some((summit, peaks.collect_view(), ice.collect_view()))
    };
    let camps = move || {
        let route = atlas.chosen_route()?;
        let camp = |stop: &crate::route::Stop| {
            view! { <Camp name=stop.name.clone() height=stop.height place=route.line.along(stop.s)/> }
        };
        Some(route.camps.iter().map(camp).collect_view())
    };
    let pins = move || 0..atlas.draft.with(|draft| draft.as_ref().map_or(0, |draft| draft.points.len()));
    view! {
        // On a light surface in a light page, the letters are dark.
        <div class="labels" class:pale=move || { let s = atlas.settings.get(); (s.relief || s.slope) && !atlas.dark() }>
            {names}
            <For each=move || atlas.routes.get() key=|route| Arc::as_ptr(route) as usize let:route><Badge route/></For>
            {camps}
            <For each=pins key=|i| *i let:i><Pin i/></For>
            <Climber/>
        </div>
    }
}

#[component]
fn Name(name: String, height: Option<f64>, place: Place, role: fn() -> Role) -> impl IntoView {
    let atlas = Atlas::use_here();
    let node = NodeRef::<Div>::new();
    stand(node, role, place);
    let class = match role() {
        Role::Summit => "t top main off",
        Role::Peak => "t top off",
        _ => "t ice off",
    };
    view! {
        <div class=class node_ref=node>
            {name}
            {height.map(|h| view! { <small>{move || atlas.units().height(h)}</small> })}
        </div>
    }
}

#[component]
fn Camp(name: String, height: f64, place: Place) -> impl IntoView {
    let atlas = Atlas::use_here();
    let node = NodeRef::<Div>::new();
    stand(node, || Role::Camp, place);
    view! {
        <div class="t camp off" node_ref=node>
            <i></i>
            <span>{name}" "<small>{move || atlas.units().height(height)}</small></span>
        </div>
    }
}

/// The number of a route. A screen reader finds the routes in the list, so it can skip these.
#[component]
fn Badge(route: Arc<Route>) -> impl IntoView {
    let atlas = Atlas::use_here();
    let node = NodeRef::<Button>::new();
    let (spots, id) = (route.spots.clone(), route.id.clone());
    let place = spots.first().copied().unwrap_or(route.line.place(0));
    stand(node, move || Role::Badge { route: id.clone(), spots: spots.clone(), at: None }, place);
    let id = StoredValue::new(route.id.clone());
    let is = move |other: Option<Id>| id.with_value(|id| other.as_ref() == Some(id));
    let on = move || is(atlas.chosen.get()) || is(atlas.hovered.get());
    view! {
        <button class="mark off" node_ref=node tabindex="-1" aria-hidden="true" title=route.name.clone()
            class:on=on class:calm=move || atlas.chosen.get().is_some() && !on()
            on:click=move |_| if atlas.draft.with_untracked(Option::is_none) { atlas.choose(Some(id.get_value()), SHOW) }
            on:pointerenter=move |_| atlas.hover(Some(id.get_value()))
            on:pointerleave=move |_| atlas.hover(None)>
            <span class="num" style=format!("--c:{}", route.color.css())>{route.badge.clone()}</span>
        </button>
    }
}

#[component]
fn Climber() -> impl IntoView {
    let atlas = Atlas::use_here();
    let node = NodeRef::<Div>::new();
    stand(node, || Role::Climber, Place { x: 0.0, y: 0.0, h: 0.0 });
    view! {
        <div class="t climber off" node_ref=node>
            <i></i>
            <span>{move || atlas.climber().map(|place| atlas.units().height(place.h))}</span>
        </div>
    }
}

/// A point of the route that's being drawn. It can be dragged, or moved with the arrow keys.
#[component]
fn Pin(i: usize) -> impl IntoView {
    let atlas = Atlas::use_here();
    let node = NodeRef::<Button>::new();
    stand(node, move || Role::Pin(i), Place { x: 0.0, y: 0.0, h: 0.0 });
    let draft = move |ask: fn(&crate::draft::Draft, usize) -> bool| {
        atlas.draft.with(|draft| draft.as_ref().is_some_and(|draft| ask(draft, i)))
    };
    let fixed = move || draft(|draft, i| draft.fixed(i));
    let held = StoredValue::new(false);
    let moved = StoredValue::new(false);
    let press = move |e: PointerEvent| {
        e.prevent_default();
        e.stop_propagation();
        if let Some(node) = node.get_untracked() {
            let _ = node.set_pointer_capture(e.pointer_id());
        }
        held.set_value(true);
        moved.set_value(false);
        atlas.redraw(|draft, _| draft.picked = Some(i));
    };
    let shift = move |place: Option<Place>, quick: bool| {
        let place = place.filter(|&place| atlas.takes(place));
        if let Some(place) = place {
            atlas.redraw(|draft, ground| draft.shift(ground, i, [place.x, place.y], quick));
        }
        place.is_some()
    };
    let drag = move |e: PointerEvent| {
        if held.get_value() && shift(atlas.on_stage(|stage| stage.pick_under(&e)).flatten(), true) {
            moved.set_value(true);
        }
    };
    let release = move |_: PointerEvent| {
        held.set_value(false);
        if moved.get_value() {
            // Now find the real way to it.
            moved.set_value(false);
            atlas.redraw(|draft, ground| draft.shift(ground, i, draft.points[i], false));
        }
    };
    let key = move |e: KeyboardEvent| {
        let (x, y) = match e.key().as_str() {
            "ArrowLeft" => (-9.0, 0.0),
            "ArrowRight" => (9.0, 0.0),
            "ArrowUp" => (0.0, -9.0),
            "ArrowDown" => (0.0, 9.0),
            "Delete" | "Backspace" => {
                e.prevent_default();
                atlas.redraw(|draft, ground| draft.remove(ground, i));
                atlas.focus_canvas();
                return;
            }
            _ => return,
        };
        e.prevent_default();
        if !untrack(fixed) {
            shift(atlas.on_stage(|stage| stage.pick_beside(i, x, y)).flatten(), false);
        }
    };
    view! {
        <button class="pin off" type="button" node_ref=node aria-label=format!("Point {}", i + 1)
            class:on=move || draft(|draft, i| draft.picked == Some(i)) class:fixed=fixed
            on:pointerdown=press on:pointermove=drag on:pointerup=release on:pointercancel=release on:keydown=key>
            <i></i>
        </button>
    }
}
