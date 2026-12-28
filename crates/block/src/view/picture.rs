use super::{band::model, icon, icon::Icon, labels::Labels};
use crate::{
    dom,
    stage::{Stage, Tap},
    state::{Atlas, Load, Note, SHOW, Spot},
};
use leptos::{
    ev::{KeyboardEvent, MouseEvent, PointerEvent, WheelEvent},
    prelude::*,
};

/// The mountain in 3D, with the names on it and the buttons beside it.
#[component]
pub fn Picture() -> impl IntoView {
    let atlas = Atlas::use_here();
    let (stage, canvas) = (atlas.parts.stage, atlas.parts.canvas);

    Effect::new(move |_| {
        if let Some(stage) = stage.get() {
            dom::watch_size(&stage, move |width, height| {
                atlas.on_stage(|stage| stage.resize(width, height));
            });
        }
    });
    Effect::new(move |_| {
        atlas.routes.track();
        atlas.draft_line.get();
        atlas.on_stage(Stage::put_lines);
    });
    // Anything that changes what's to be seen asks for a new picture.
    Effect::new(move |_| {
        atlas.chosen.track();
        atlas.hovered.track();
        atlas.hidden.track();
        atlas.spot.track();
        atlas.climbing.track();
        atlas.draft.track();
        atlas.settings.track();
        atlas.paper.track();
        atlas.wake();
    });

    // Hints go away once the visitor has got hold of the mountain.
    let touched = StoredValue::new(false);
    let touch = move || {
        if !touched.get_value() {
            touched.set_value(true);
            atlas.note.set(Note::default());
        }
    };
    let hint = match (atlas.whole_page(), dom::touch()) {
        (true, true) => "Drag to turn, pinch to zoom, two fingers to move.",
        (true, false) => "Drag to turn, scroll to zoom, right-drag to move.",
        (false, true) => "Drag sideways to turn, pinch to zoom, two fingers to move.",
        (false, false) => "Drag to turn. Click, then scroll to zoom.",
    };
    atlas.note.set(Note(String::new(), hint.into()));

    let dragging = RwSignal::new(false);
    let aiming = RwSignal::new(false);
    let drawing = move || atlas.draft.with(Option::is_some);
    let press = move |e: PointerEvent| {
        dragging.set(true);
        atlas.on_stage(|stage| stage.press(&e));
    };
    // The mouse moves more often than there are pictures, so only its last place counts.
    let place = StoredValue::new(None::<(f64, f64)>);
    let look = move |x: f64, y: f64| {
        if place.try_update_value(|p| p.replace((x, y))).flatten().is_some() {
            return;
        }
        request_animation_frame(move || {
            let Some((x, y)) = place.try_update_value(Option::take).flatten() else { return };
            let drawing = atlas.draft.with_untracked(Option::is_some);
            let route =
                atlas.on_stage(|s| if drawing || s.hands.busy() { None } else { s.route_at(x, y, 9.0) }).flatten();
            atlas.hover(route.as_ref().map(|(id, _)| id.clone()));
            match route.and_then(|(id, s)| untrack(|| Some((atlas.route(&id)?, s)))) {
                Some((route, s)) => {
                    let height = untrack(|| atlas.units()).height(route.line.along(s).h);
                    atlas.note.set(Note(route.name.clone(), format!(", {height}")));
                }
                None => atlas.describe(atlas.on_stage(|stage| stage.pick(x, y)).flatten()),
            }
        });
    };
    let drag = move |e: PointerEvent| {
        if dragging.get_untracked() {
            let mut stop = false;
            if atlas.on_stage(|stage| stage.drag(&e, || stop = true)) == Some(true) {
                touch();
            }
            if stop {
                atlas.halt();
            }
        } else if e.pointer_type() == "mouse" && atlas.load.get_untracked() == Load::Ready {
            look(e.offset_x() as f64, e.offset_y() as f64);
        }
    };
    let lift = move |e: PointerEvent, cancelled: bool| {
        let tap = atlas.on_stage(|stage| stage.lift(&e, cancelled)).flatten();
        if atlas.on_stage(|stage| stage.hands.busy()) != Some(true) {
            dragging.set(false);
        }
        match tap {
            Some(Tap::Route(id, s)) if atlas.chosen.get_untracked().as_ref() == Some(&id) => {
                atlas.halt();
                atlas.spot.set(Some(Spot { route: id, s }));
            }
            Some(Tap::Route(id, _)) => atlas.choose(Some(id), SHOW),
            Some(Tap::Ground(place)) if atlas.draft.with_untracked(Option::is_some) => atlas.add_point(place),
            Some(Tap::Ground(place)) => atlas.describe(place),
            None => {}
        }
    };
    let leave = move |_| {
        if !dragging.get_untracked() {
            atlas.hover(None);
            if touched.get_value() {
                atlas.note.set(Note::default());
            }
        }
    };
    let wheel = move |e: WheelEvent| {
        // On somebody else's page the wheel belongs to the page, until the visitor clicks on the mountain.
        let ours = atlas.whole_page()
            || e.ctrl_key()
            || canvas.get_untracked().is_some_and(|c| c.matches(":focus").unwrap_or(false));
        if !ours {
            return;
        }
        e.prevent_default();
        let line = match e.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => 18.0,
            WheelEvent::DOM_DELTA_PAGE => 300.0,
            _ => 1.0,
        };
        // A pinch on a trackpad arrives as a wheel with the control key, in smaller steps.
        let amount = (e.delta_y() * line).clamp(-240.0, 240.0) * if e.ctrl_key() { 0.009 } else { 0.0016 };
        atlas.on_stage(|stage| {
            stage.hold();
            stage.zoom(amount.exp(), Some((e.offset_x() as f64, e.offset_y() as f64)));
            stage.wake();
        });
        touch();
    };
    let closer = move |e: MouseEvent| {
        if atlas.draft.with_untracked(Option::is_some) {
            return;
        }
        atlas.halt();
        atlas.on_stage(|stage| {
            if let Some(place) = stage.pick(e.offset_x() as f64, e.offset_y() as f64) {
                stage.fly_closer(place);
            }
        });
    };
    let key = move |e: KeyboardEvent| {
        let arrow = match e.key().as_str() {
            "ArrowLeft" => Some((1.0, 0.0)),
            "ArrowRight" => Some((-1.0, 0.0)),
            "ArrowUp" => Some((0.0, 1.0)),
            "ArrowDown" => Some((0.0, -1.0)),
            _ => None,
        };
        let drawing = atlas.draft.with_untracked(Option::is_some);
        match (arrow, e.key().as_str()) {
            (Some((x, y)), _) => {
                if e.shift_key() {
                    atlas.halt();
                }
                atlas.on_stage(|stage| {
                    stage.hold();
                    if e.shift_key() { stage.pan(x * 46.0, y * 46.0) } else { stage.turn(x * 26.0, y * 14.0) }
                });
                touch();
            }
            (_, "+" | "=" | "-" | "_") => {
                let factor = if matches!(e.key().as_str(), "+" | "=") { 0.8 } else { 1.25 };
                atlas.on_stage(|stage| stage.zoom(factor, None));
            }
            (_, "Enter") if drawing => {
                let middle = |stage: &mut Stage| {
                    let (x, y) = stage.middle();
                    stage.pick(x, y)
                };
                atlas.add_point(atlas.on_stage(middle).flatten());
            }
            (_, "Backspace") if drawing => atlas.redraw(|draft, _| draft.undo()),
            _ => return,
        }
        e.prevent_default();
        aiming.set(drawing);
        atlas.wake();
    };
    let move_camera = move |go: fn(&mut Stage)| {
        move |_: MouseEvent| {
            atlas.halt();
            atlas.on_stage(go);
        }
    };
    let zoom = move |factor: f64| {
        move |_: MouseEvent| {
            atlas.on_stage(|stage| stage.step(factor));
        }
    };

    view! {
        <div class="stage" node_ref=stage>
            <canvas node_ref=canvas tabindex="0" role="application"
                aria-label="3D view of the mountain. Arrow keys turn it, plus and minus zoom, Shift with the arrow keys moves it."
                class:whole=atlas.whole_page() class:over=move || atlas.hovered.get().is_some()
                class:drag=dragging class:draw=drawing
                on:pointerdown=press on:pointermove=drag
                on:pointerup=move |e| lift(e, false) on:pointercancel=move |e| lift(e, true)
                on:pointerleave=leave on:contextmenu=|e| e.prevent_default()
                on:wheel=wheel on:dblclick=closer on:keydown=key
                on:webglcontextlost=|e: web_sys::Event| e.prevent_default()
                on:webglcontextrestored=move |_: web_sys::Event| { atlas.on_stage(Stage::restore); }
            ></canvas>
            <Labels/>
            <Show when=move || drawing() && aiming.get()><div class="aim"></div></Show>
            <Foot/>
            <div class="turn">
                <button class="btn" aria-label="Show the whole mountain" title="Show the whole mountain"
                    on:click=move_camera(Stage::fly_home)>
                    <Icon path=icon::MOUNTAIN/>
                </button>
                <button class="btn" aria-label="Look north" title="Look north" on:click=move_camera(Stage::fly_north)>
                    <svg viewBox="0 0 26 26" aria-hidden="true">
                        <g node_ref=atlas.parts.needle>
                            <path d="M13 3.5 17 13H9z" fill="currentColor"/>
                            <path d="M13 22.5 9 13h8z"/>
                        </g>
                    </svg>
                </button>
                <button class="btn zoom" aria-label="Zoom in" title="Zoom in" on:click=zoom(1.0 / 1.5)>
                    <Icon path=icon::PLUS/>
                </button>
                <button class="btn zoom" aria-label="Zoom out" title="Zoom out" on:click=zoom(1.5)>
                    <Icon path=icon::MINUS/>
                </button>
            </div>
            <Wait/>
        </div>
    }
}

/// What the colours mean, what's under the mouse, and where the data comes from.
#[component]
fn Foot() -> impl IntoView {
    let atlas = Atlas::use_here();
    let slopes = [
        ("#dcdfe1", "under 30°"),
        ("#f6cc5c", "30–40°"),
        ("#e66e2b", "40–50°"),
        ("#a82145", "50–60°"),
        ("#451254", "over 60°"),
    ];
    let credits =
        move || atlas.open.get().map(|open| format!("© OpenStreetMap contributors, {}", open.mountain.data.join(", ")));
    let about = move |_| atlas.about.set(true);
    view! {
        <div class="foot">
            <Show when=move || atlas.settings.read().slope>
                <p class="key">
                    {slopes.map(|(color, text)| view! { <span style=format!("--k:{color}")>{text}</span> }).collect_view()}
                </p>
            </Show>
            <Show when=move || atlas.note.get() != Note::default()>
                <p class="note"><b>{move || atlas.note.get().0}</b>{move || atlas.note.get().1}</p>
            </Show>
        </div>
        <button class="credits" on:click=about>{credits}</button>
    }
}

/// Covers the picture until the mountain is there. Its model fills up from below.
#[component]
fn Wait() -> impl IntoView {
    let atlas = Atlas::use_here();
    let entry = Memo::new(move |_| atlas.entry(&atlas.id.get()));
    let total = move || entry.get().map_or(1.0, |e| e.bytes.max(1) as f64);
    let got = move || if let Load::Waiting(got) = atlas.load.get() { got.min(total()) } else { total() };
    let rise = move || format!("clip-path:inset({:.1}% 0 0 0)", 100.0 - 100.0 * got() / total());
    let status = move || {
        let entry = entry.get()?;
        let name = entry.name;
        Some(match atlas.load.get() {
            Load::Waiting(_) => view! {
                <b role="status">{format!("Loading {name}")}</b>
                <span>{move || format!("{:.1} of {:.1} MB", got() / 1e6, total() / 1e6)}</span>
            }
            .into_any(),
            Load::Failed => {
                let again = move |_| {
                    let id = atlas.id.get_untracked();
                    atlas.go(&id, None);
                };
                view! {
                    <b role="alert">{format!("{name} didn't load")}</b>
                    <span>"Check your connection, then try again."</span>
                    <button class="btn" on:click=again>"Try again"</button>
                }
                .into_any()
            }
            Load::Ready => view! {
                <b>"There's no 3D picture"</b>
                <span>"This browser has WebGL 2 switched off. The routes and the cross-section still work."</span>
            }
            .into_any(),
        })
    };
    // The words only change with the state, not with every byte.
    let state = Memo::new(move |_| (atlas.id.get(), std::mem::discriminant(&atlas.load.get())));
    view! {
        <div class="wait" class:gone=move || atlas.load.get() == Load::Ready && !atlas.flat.get()>
            {move || {
                let id = atlas.id.get();
                let picture = move || view! { <img src=model(atlas, &id) alt="" width="394" height="272"/> };
                view! { <div class="rise">{picture.clone()()}<div style=rise>{picture()}</div></div> }
            }}
            {move || { state.get(); untrack(status) }}
        </div>
    }
}
