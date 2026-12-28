use super::panel::Climb;
use crate::{
    chart::{Chart, Label, Mark, Stroke, Tick},
    dom,
    route::{DRAFT, Id, Route},
    state::{Atlas, SHOW, Spot},
};
use ground::Line;
use leptos::{
    ev::{MouseEvent, PointerEvent},
    prelude::*,
    svg::Svg,
};
use std::sync::Arc;

/// What the chart is about.
#[derive(Clone)]
enum Subject {
    One(Id, Arc<Line>),
    Many(Vec<Arc<Route>>),
}

/// A name and numbers that follow the mouse.
#[derive(Clone, PartialEq)]
struct Tip {
    x: f64,
    y: f64,
    name: String,
    text: String,
}

/// The cross-section: how high the routes are, all the way up.
#[component]
pub fn Section() -> impl IntoView {
    let atlas = Atlas::use_here();
    let svg = NodeRef::<Svg>::new();
    let width = RwSignal::new(0.0);
    Effect::new(move |_| {
        if let Some(svg) = svg.get() {
            dom::watch_size(&svg, move |w, _| {
                if (width.get_untracked() - w).abs() > 0.5 {
                    width.set(w)
                }
            });
        }
    });

    // A drawing comes first, then the chosen route, then all that are shown.
    let subject = move || {
        if atlas.draft.with(Option::is_some) {
            return atlas.draft_line.get().map(|line| Subject::One(DRAFT.into(), line));
        }
        match atlas.chosen_route() {
            Some(route) => Some(Subject::One(route.id.clone(), Arc::new(route.line.clone()))),
            None => Some(Subject::Many(atlas.shown())).filter(|s| !matches!(s, Subject::Many(m) if m.is_empty())),
        }
    };
    let subject = Signal::derive(subject);
    let chart = Memo::new(move |_| {
        let (width, units) = (width.get(), atlas.units());
        if width <= 0.0 {
            return None;
        }
        Some(match subject.get()? {
            Subject::One(id, line) => {
                let route = atlas.chosen_route().filter(|route| route.id == id);
                let color = route.as_ref().map_or("var(--ink)".into(), |route| route.color.css());
                let stops = route.as_ref().map_or(&[][..], |route| &route.camps);
                Chart::of_one(id.clone(), color, &line, stops, width, units, &*id == DRAFT)
            }
            Subject::Many(routes) => Chart::of_many(&routes.iter().map(|r| &**r).collect::<Vec<_>>(), width, units),
        })
    });

    let tip = RwSignal::new(None::<Tip>);
    let local = move |e: &MouseEvent| {
        let area = svg.get_untracked().map(|svg| svg.get_bounding_client_rect());
        area.map_or((0.0, 0.0), |area| (e.client_x() as f64 - area.left(), e.client_y() as f64 - area.top()))
    };
    // Puts the marker under the mouse or finger, on the one route that's shown.
    let slide = move |x: f64| {
        let (Some(chart), Some(Subject::One(id, line))) = (chart.get_untracked(), subject.get_untracked()) else {
            return;
        };
        if *id != *DRAFT {
            atlas.halt();
            atlas.spot.set(Some(Spot { route: id, s: chart.distance(&line, x).clamp(0.0, line.length) }));
        }
    };
    // Finds the route under the mouse, among many.
    let find = move |x: f64, y: f64| {
        let (Some(chart), Some(Subject::Many(routes))) = (chart.get_untracked(), subject.get_untracked()) else {
            return;
        };
        let mut best = (26.0, None);
        for route in &routes {
            let s = chart.distance(&route.line, x);
            if (0.0..=route.line.length).contains(&s) {
                let at = chart.point(&route.line, s);
                if (at[1] - y).abs() < best.0 {
                    best = ((at[1] - y).abs(), Some((route, s, at)));
                }
            }
        }
        atlas.hover(best.1.map(|(route, ..)| route.id.clone()));
        let Some((route, s, at)) = best.1 else {
            atlas.spot.set(None);
            tip.set(None);
            return;
        };
        atlas.spot.set(Some(Spot { route: route.id.clone(), s }));
        let units = untrack(|| atlas.units());
        let (height, left) = (units.height(route.line.along(s).h), units.distance(route.line.length - s));
        tip.set(Some(Tip { x, y: at[1], name: route.name.clone(), text: format!("{height}, {left} from the top") }));
    };
    let one = move || matches!(subject.get_untracked(), Some(Subject::One(..)));
    let follow = move |e: PointerEvent| {
        let (x, y) = local(&e);
        if !one() {
            find(x, y);
        } else if e.buttons() != 0 || atlas.climbing.get_untracked() != Some(true) {
            // While a climb is moving, only a press takes over.
            slide(x);
        }
    };
    let press = move |e: PointerEvent| {
        if one() {
            if let Some(svg) = svg.get_untracked() {
                let _ = svg.set_pointer_capture(e.pointer_id());
            }
            slide(local(&e).0);
        }
    };
    let choose = move |_| {
        if !one()
            && let Some(id) = atlas.hovered.get_untracked()
        {
            tip.set(None);
            atlas.choose(Some(id), SHOW);
        }
    };
    let leave = move |e: PointerEvent| {
        tip.set(None);
        if !one() {
            atlas.spot.set(None);
            atlas.hover(None);
        } else if e.pointer_type() == "mouse" && atlas.climbing.get_untracked().is_none() {
            atlas.spot.set(None);
        }
    };

    let scale = move || match chart.get()?.stretch {
        s if s < 1.06 => Some("True to scale".to_string()),
        s => Some(format!("Heights stretched {s:.1}×")),
    };
    let blank = move || {
        let text = match (subject.get().is_none(), atlas.draft.with(Option::is_some)) {
            (true, true) => "Appears once the route has two points.",
            (true, false) if atlas.open.with(Option::is_none) => return None,
            (true, false) if atlas.routes.with(Vec::is_empty) => "There are no routes yet.",
            (true, false) => "Every route is hidden.",
            _ => return None,
        };
        Some(view! { <text x=move || width.get() / 2.0 y="58" text-anchor="middle">{text}</text> })
    };
    let marker = move || {
        let (chart, spot) = (chart.get()?, atlas.spot.get()?);
        let Subject::One(id, line) = subject.get()? else { return None };
        let [x, y] = (spot.route == id).then(|| chart.point(&line, spot.s))?;
        Some(view! {
            <line class="here" x1=x x2=x y1="10" y2=chart.floor()/>
            <circle class="here" cx=x cy=y r="6"/>
        })
    };
    let tip = move || {
        let Tip { x, y, name, text } = tip.get()?;
        // Stays inside the panel, whichever side the mouse is on.
        let shift = (100.0 * x / width.get().max(1.0)).clamp(0.0, 100.0);
        let place = format!("left:{x:.0}px;top:{y:.0}px;transform:translate(-{shift:.0}%,-100%) translateY(-14px)");
        Some(view! { <p class="tip" style=place><b>{name}</b>{text}</p> })
    };
    view! {
        <section class="cut" node_ref=atlas.parts.cut aria-label="Cross-section">
            <div class="bar"><h2>"Cross-section"</h2><span>{scale}</span></div>
            <div class="plot">
                <svg node_ref=svg role="img" aria-label="Height against distance for the routes on this mountain"
                    style=move || format!("height:{:.0}px", chart.get().map_or(110.0, |c| c.height))
                    on:pointermove=follow on:pointerdown=press on:pointerleave=leave on:click=choose>
                    {move || chart.get().map(|chart| view! { <Drawing chart/> })}
                    {blank}
                    {marker}
                </svg>
                {tip}
            </div>
            <Climb/>
        </section>
    }
}

/// Everything in the chart that doesn't move.
#[component]
fn Drawing(chart: Chart) -> impl IntoView {
    let atlas = Atlas::use_here();
    let (left, right, floor, height) = (chart.left(), chart.right(), chart.floor(), chart.height);
    let many = chart.area.is_none();
    let beside = left - if many { 14.0 } else { 7.0 };
    let heights = chart.heights.into_iter().map(|Tick { at, text }| {
        view! {
            <line class="g" x1=left x2=right y1=at y2=at/>
            <text x=beside y=at + 5.0 text-anchor="end">{text}</text>
        }
    });
    let distances = chart.distances.into_iter().map(|Tick { at, text }| {
        let (x, anchor) = if at > right - 18.0 { (right, "end") } else { (at, "middle") };
        view! {
            <line class="x" x1=at x2=at y1=floor y2=floor + 5.0/>
            <text x=x y=height - 4.0 text-anchor=anchor>{text}</text>
        }
    });
    let paths: Vec<_> = chart
        .lines
        .iter()
        .cloned()
        .map(|Stroke { id, color, path, .. }| {
            let style = move || {
                let look = match atlas.hovered.get() {
                    _ if !many => "stroke-width:3",
                    Some(hovered) if hovered == id => "stroke-width:4.5",
                    Some(_) => "opacity:.35",
                    None => "",
                };
                format!("stroke:{color};{look}")
            };
            view! { <path class="ln" d=path style=style/> }
        })
        .collect();
    let badges = chart.lines.into_iter().filter_map(|Stroke { color, badge, .. }| {
        let (number, [x, y]) = badge?;
        Some(view! {
            <circle class="badge" cx=x cy=y r="8.6" style=format!("stroke:{color}")/>
            <text class="n" x=x y=y + 4.5>{number}</text>
        })
    });
    let stops = chart.stops.into_iter().map(|Mark { at: [x, y], label }| {
        let label = label.map(|Label { text, at: [x, y], anchor }| {
            view! { <text class="c" x=x y=y text-anchor=anchor>{text}</text> }
        });
        view! { <circle class="dot" cx=x cy=y r="3.6"/>{label} }
    });
    view! {
        <clipPath id="plot"><rect x=left y="0" width=right - left + 4.0 height=height/></clipPath>
        {heights.collect_view()}
        {distances.collect_view()}
        {chart.area.map(|d| view! { <path class="area" d=d/> })}
        <g clip-path="url(#plot)">{paths}</g>
        {badges.collect_view()}
        {stops.collect_view()}
    }
}
