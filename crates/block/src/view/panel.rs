use super::{
    about::About,
    icon::{self, Icon},
    list::Lists,
    plotter::Plotter,
    section::Section,
};
use crate::{
    draft::Draft,
    state::{Atlas, Shape},
};
use ground::Line;
use leptos::{ev::MouseEvent, prelude::*};

/// Everything that is said about the mountain and its routes.
#[component]
pub fn Panel() -> impl IntoView {
    let atlas = Atlas::use_here();
    let entry = Memo::new(move |_| atlas.entry(&atlas.id.get()));
    let drawing = Memo::new(move |_| atlas.draft.with(Option::is_some));
    let compare = move |_| {
        atlas.versus.update(|on| *on = !*on);
        if atlas.versus.get_untracked() && atlas.shape() == Shape::Narrow {
            request_animation_frame(move || atlas.bring(".versus"));
        }
    };
    let ready = move || atlas.open.with(Option::is_some);
    view! {
        <section class="panel" node_ref=atlas.parts.panel class:drawing=drawing aria-label="Routes">
            <div class="head">
                <p class="name" role="heading" attr:aria-level=if atlas.whole_page() { "1" } else { "2" }>
                    {move || entry.get().map(|e| e.name)}
                </p>
                <p class="height">{move || entry.get().map(|e| atlas.units().height(e.height))}</p>
                <p class="place">{move || atlas.open.get().map(|open| open.mountain.place.clone())}</p>
            </div>
            <Show when=move || !drawing.get()>
                <div class="acts first">
                    <button class="btn go" disabled=move || !ready() on:click=move |_| atlas.draw(Draft::default())>
                        "Plot a route"
                    </button>
                    <button class="btn" aria-expanded=move || atlas.versus.get().to_string() on:click=compare>"Compare"</button>
                    <button class="btn" on:click=move |_| atlas.settings.update(|s| s.feet = !s.feet)>
                        {move || if atlas.settings.read().feet { "Show metres" } else { "Show feet" }}
                    </button>
                </div>
            </Show>
            // While a route is drawn, or one of the visitor's own is open, news appears there.
            <Show when=move || !drawing.get() && atlas.chosen_route().is_none_or(|route| route.drawn().is_none())>
                <Said/>
            </Show>
            <Section/>
            {move || if drawing.get() { view! { <Plotter/> }.into_any() } else { view! { <Lists/> }.into_any() }}
            <About/>
        </section>
    }
}

/// News for the visitor.
#[component]
pub fn Said() -> impl IntoView {
    let atlas = Atlas::use_here();
    view! { <p class="said" role="status">{move || atlas.said.get()}</p> }
}

/// The figures of a line. `about` heights, since the terrain can't say them more exactly.
#[component]
pub fn Facts(#[prop(into)] line: Signal<Option<std::sync::Arc<Line>>>) -> impl IntoView {
    let atlas = Atlas::use_here();
    let facts = move || {
        let (line, units) = (line.get()?, atlas.units());
        let facts = [
            ("Starts at", units.about(line.h[0])),
            ("Height gained", units.about(line.up)),
            ("Map distance", units.distance(line.length)),
            ("Steepest", format!("{:.0}°", line.steepest)),
        ];
        Some(facts.map(|(name, value)| view! { <div><dt>{name}</dt><dd>{value}</dd></div> }).collect_view())
    };
    view! { <dl class="facts">{facts}</dl> }
}

/// The icon, the word and the action of the button that starts and pauses a climb.
pub fn climb_button(
    atlas: Atlas,
) -> (Signal<&'static str>, impl Fn() -> &'static str + Copy + Send + 'static, impl Fn(MouseEvent) + Copy + 'static) {
    let path = Signal::derive(move || if atlas.climbing.get() == Some(true) { icon::PAUSE } else { icon::PLAY });
    let word = move || match atlas.climbing.get() {
        Some(true) => "Pause",
        Some(false) => "Go on",
        None => "Climb it",
    };
    let act = move |_: MouseEvent| {
        if let Some(route) = untrack(|| atlas.chosen_route()) {
            atlas.climb(route);
        }
    };
    (path, word, act)
}

/// The big one of those buttons, with what's to be seen beside it.
#[component]
pub fn Climb() -> impl IntoView {
    let atlas = Atlas::use_here();
    let (path, word, act) = climb_button(atlas);
    let read = move || {
        let route = atlas.chosen_route()?;
        let Some(spot) = atlas.spot.get().filter(|spot| spot.route == route.id) else {
            return Some("Follow the line up, or slide along the cross-section.".into_any());
        };
        let (units, line) = (atlas.units(), &route.line);
        let (h, angle) = (line.along(spot.s).h, line.angle(spot.s));
        let slope = match angle {
            a if a.abs() < 2.0 => ", level".to_string(),
            a => format!(", {:.0}° {}", a.abs(), if a < 0.0 { "down" } else { "up" }),
        };
        let rest = format!("{} in, air {:.0}% of sea level", units.distance(spot.s), atlas::air(h));
        Some(view! { <b>{units.height(h)}</b>{slope}<br/>{rest} }.into_any())
    };
    view! {
        <Show when=move || atlas.chosen_route().is_some() && atlas.draft.with(Option::is_none)>
            <div class="climb">
                <button class="btn go" on:click=act><Icon path=path/>{word}</button>
                <p class="read">{read}</p>
            </div>
        </Show>
    }
}
