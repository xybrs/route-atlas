use crate::{
    route::{Kind, Route},
    state::{Atlas, SHOW, Shape},
};
use leptos::prelude::*;
use std::sync::Arc;

/// The columns of the table.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Number,
    When,
    Start,
    Climb,
    Distance,
    Steepest,
}

impl Column {
    /// What to sort by.
    fn value(self, i: usize, route: &Route) -> f64 {
        match self {
            Column::Number => i as f64,
            // Years, or the first number in "6 to 8 days".
            Column::When => route
                .when()
                .and_then(|when| when.split(|c: char| !c.is_ascii_digit()).find_map(|part| part.parse().ok()))
                .unwrap_or(f64::MAX),
            Column::Start => route.line.h[0],
            Column::Climb => route.line.up,
            Column::Distance => route.line.length,
            Column::Steepest => route.line.steepest,
        }
    }
}

/// All routes side by side. Every column can be sorted.
#[component]
pub fn Versus() -> impl IntoView {
    let atlas = Atlas::use_here();
    let order = RwSignal::new((Column::Number, true));
    let has = move |what: fn(&atlas::Route) -> bool| atlas.routes.read().iter().filter_map(|r| r.known()).any(what);
    let columns = move || {
        let when = if has(|r| r.first.is_some()) {
            Some("First climbed")
        } else {
            has(|r| r.takes.is_some()).then_some("Usual time")
        };
        let mut columns = vec![(Column::Number, "Route")];
        columns.extend(when.map(|name| (Column::When, name)));
        columns.extend([
            (Column::Start, "Starts at"),
            (Column::Climb, "Height gained"),
            (Column::Distance, "Map distance"),
            (Column::Steepest, "Steepest"),
        ]);
        columns
    };
    let head = move || {
        let cell = |(column, name): (Column, &'static str)| {
            let sorted = move || match order.get() {
                (by, up) if by == column => Some(if up { "ascending" } else { "descending" }),
                _ => None,
            };
            let sort = move |_| order.update(|(by, up)| (*by, *up) = (column, *by != column || !*up));
            view! { <th scope="col" aria-sort=sorted><button on:click=sort>{name}</button></th> }
        };
        columns().into_iter().map(cell).collect_view()
    };
    let rows = move || {
        let (routes, (by, up)) = (atlas.routes.get(), order.get());
        let mut rows = ground::order(&routes.iter().enumerate().map(|(i, r)| by.value(i, r)).collect::<Vec<_>>());
        if !up {
            rows.reverse();
        }
        let when = columns().iter().any(|(column, _)| *column == Column::When);
        rows.into_iter().map(|i| view! { <Line route=routes[i].clone() when/> }).collect_view()
    };
    let title = move || {
        let name = atlas.open.get().map(|open| open.mountain.name.clone())?;
        Some(format!("{} routes on {name}, side by side", atlas.routes.read().len()))
    };
    view! {
        <Show when=move || atlas.versus.get()>
            <section class="versus" node_ref=atlas.parts.versus aria-label="Routes side by side">
                <div class="bar">
                    <h2>{title}</h2>
                    <button class="btn" on:click=move |_| atlas.versus.set(false)>"Close"</button>
                </div>
                <div class="scroll">
                    <table><thead><tr>{head}</tr></thead><tbody>{rows}</tbody></table>
                </div>
            </section>
        </Show>
    }
}

#[component]
fn Line(route: Arc<Route>, when: bool) -> impl IntoView {
    let atlas = Atlas::use_here();
    let id = StoredValue::new(route.id.clone());
    let time = when.then(|| {
        let known = matches!(route.kind, Kind::Known(_));
        let time = route.when().map(|time| time.replace("Descent", "Down only"));
        view! { <td>{time.unwrap_or(if known { String::new() } else { "Yours".into() })}</td> }
    });
    let line = &route.line;
    let (start, climb, distance) = (line.h[0], line.up, line.length);
    let choose = move |_| {
        // Where the table covers the picture, it has to go first.
        if atlas.shape() == Shape::Low {
            atlas.versus.set(false);
        }
        atlas.choose(Some(id.get_value()), SHOW);
    };
    view! {
        <tr class:on=move || id.with_value(|id| atlas.chosen.read().as_ref() == Some(id))>
            <td>
                <button on:click=choose>
                    <span class="num" style=format!("--c:{}", route.color.css())>{route.badge.clone()}</span>
                    {route.name.clone()}
                </button>
            </td>
            {time}
            <td>{move || atlas.units().about(start)}</td>
            <td>{move || atlas.units().about(climb)}</td>
            <td>{move || atlas.units().distance(distance)}</td>
            <td>{format!("{:.0}°", line.steepest)}</td>
        </tr>
    }
}
