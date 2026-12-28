use super::{icon::Icon, panel::climb_button};
use crate::{
    stage::Stage,
    state::{Atlas, Open},
};
use leptos::prelude::*;
use viewer::{Palette, Surface, css};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Under the picture: what the ground is painted with, and where the sun is.
#[component]
pub fn Deck() -> impl IntoView {
    let atlas = Atlas::use_here();
    let more = RwSignal::new(false);
    let surfaces = [("Satellite", Surface::Satellite), ("Relief", Surface::Relief), ("Slope", Surface::Slope)]
        .map(|(name, surface)| {
            let on = move || atlas.settings.read().surface() == surface;
            let choose = move |_| atlas.settings.update(|s| s.set_surface(surface));
            view! { <button class="btn" aria-pressed=move || on().to_string() on:click=choose>{name}</button> }
        })
        .collect_view();
    let (path, word, climb) = climb_button(atlas);
    let flip = move |change: fn(&mut bool), which: fn(&mut crate::state::Settings) -> &mut bool| {
        atlas.settings.update(|s| change(which(s)));
    };
    view! {
        <div class="deck" node_ref=atlas.parts.deck class:more=more>
            <div class="seg" role="group" aria-label="Surface">{surfaces}</div>
            <button class="btn light" aria-expanded=move || more.get().to_string() on:click=move |_| more.update(|m| *m = !*m)>
                "Light"
            </button>
            <Show when=move || atlas.chosen_route().is_some() && atlas.draft.with(Option::is_none)>
                <button class="btn go quick" aria-label=word on:click=climb><Icon path=path/></button>
            </Show>
            <div class="extra">
                <Sun/>
                <button class="btn" aria-pressed=move || atlas.settings.read().contours.to_string()
                    on:click=move |_| flip(|b| *b = !*b, |s| &mut s.contours)>
                    "Contours"
                </button>
                <button class="btn" aria-pressed=move || atlas.settings.read().names.to_string()
                    on:click=move |_| flip(|b| *b = !*b, |s| &mut s.names)>
                    "Names"
                </button>
            </div>
        </div>
    }
}

/// From just before sunrise to just after sunset.
fn daylight(open: &Open) -> (f64, f64) {
    let up = |i: &i32| open.mountain.sun.at(open.mountain.origin, *i as f64 / 20.0).height > -0.8;
    let first = (0..480).find(up).unwrap_or(120);
    let last = (0..480).rev().find(up).unwrap_or(360);
    (first as f64 / 20.0 - 0.7, last as f64 / 20.0 + 0.7)
}

/// The slider for the time of day, painted with the sky of each hour.
#[component]
fn Sun() -> impl IntoView {
    let atlas = Atlas::use_here();
    let day = Memo::new(move |_| atlas.open.get().map_or((4.0, 20.0), |open| daylight(&open)));
    let hour = Memo::new(move |_| atlas.open.get().map_or(7.0, |open| Stage::hour(atlas, &open)));
    let clock = move || {
        let minutes = (hour.get() * 60.0).round() as u32;
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    let sky = move || {
        let open = atlas.open.get()?;
        let (from, to) = day.get();
        let color = |i: i32| {
            let hour = from + (to - from) * i as f64 / 24.0;
            css(Palette::at(open.mountain.sun.at(open.mountain.origin, hour).height).hint())
        };
        Some(format!("--day:linear-gradient(90deg,{})", (0..=24).map(color).collect::<Vec<_>>().join(",")))
    };
    let spoken = move || {
        let sun = atlas.open.get()?.mountain.sun;
        Some(format!("{}, {} {}", clock(), sun.day, MONTHS[sun.month as usize - 1]))
    };
    // A finger can move faster than the light can follow, so only the newest hour in each picture counts.
    let next = StoredValue::new(None::<f64>);
    let slide = move |e| {
        let Ok(hour) = event_target_value(&e).parse::<f64>() else { return };
        if next.try_update_value(|next| next.replace(hour)).flatten().is_none() {
            request_animation_frame(move || {
                if let Some(hour) = next.try_update_value(Option::take).flatten() {
                    atlas.hour.set(Some(hour));
                }
            });
        }
    };
    view! {
        <label class="sun">
            <span>"Sun "{clock}</span>
            <input type="range" step="0.05" min=move || format!("{:.2}", day.get().0) max=move || format!("{:.2}", day.get().1)
                prop:value=move || { day.get(); hour.get().to_string() }
                style=sky aria-label="Time of day" aria-valuetext=spoken on:input=slide/>
        </label>
    }
}
