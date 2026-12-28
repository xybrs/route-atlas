use super::{
    icon::{self, Icon},
    panel::{Facts, Said},
};
use crate::{
    route::{Kind, Route},
    state::{Atlas, SHOW, STAY},
};
use leptos::prelude::*;
use std::{sync::Arc, time::Duration};

/// The routes, the visitor's own first.
#[component]
pub fn Lists() -> impl IntoView {
    let atlas = Atlas::use_here();
    let some = move |known: bool| {
        let mut routes = atlas.routes.get();
        routes.retain(|route| route.known().is_some() == known);
        routes
    };
    let own = Memo::new(move |_| !some(false).is_empty());
    let all_shown = move || {
        let hidden = atlas.hidden.read();
        some(true).iter().all(|route| !hidden.contains(&route.id))
    };
    // A route that changes is a new one, even if it keeps its name.
    let key = |route: &Arc<Route>| Arc::as_ptr(route) as usize;
    view! {
        <div class="lists">
            <Show when=move || own.get()>
                <h2>"Your routes"</h2>
                <ol><For each=move || some(false) key=key let:route><Row route/></For></ol>
            </Show>
            <h2>
                "Known routes"
                <Show when=move || atlas.open.with(Option::is_some)>
                    <button on:click=move |_| atlas.toggle_all()>{move || if all_shown() { "Hide all" } else { "Show all" }}</button>
                </Show>
            </h2>
            <ol><For each=move || some(true) key=key let:route><Row route/></For></ol>
        </div>
    }
}

#[component]
fn Row(route: Arc<Route>) -> impl IntoView {
    let atlas = Atlas::use_here();
    let id = StoredValue::new(route.id.clone());
    let open = Memo::new(move |_| id.with_value(|id| atlas.chosen.read().as_ref() == Some(id)));
    let near = move || id.with_value(|id| atlas.hovered.read().as_ref() == Some(id));
    let hidden = Memo::new(move |_| id.with_value(|id| atlas.hidden.read().contains(id)));
    let pick =
        move |_| if open.get_untracked() { atlas.choose(None, STAY) } else { atlas.choose(Some(id.get_value()), SHOW) };
    let length = route.line.length;
    let when = route.when();
    let when = move || when.clone().unwrap_or_else(|| atlas.units().distance(length));
    let details = {
        let route = route.clone();
        move || open.get().then(|| view! { <Details route=route.clone()/> })
    };
    let eye = Signal::derive(move || if hidden.get() { icon::SHUT } else { icon::EYE });
    view! {
        <li class="route" data-route=route.id.to_string() class:open=open class:near=near class:hidden=hidden>
            <div class="row" on:pointerenter=move |_| atlas.hover(Some(id.get_value())) on:pointerleave=move |_| atlas.hover(None)>
                <button class="pick" aria-expanded=move || open.get().to_string() on:click=pick>
                    <span class="num" style=format!("--c:{}", route.color.css())>{route.badge.clone()}</span>
                    <b>{route.name.clone()}</b>
                    <span class="when">{when}</span>
                </button>
                <button class="eye" title="Show or hide" aria-label=format!("Show {} on the mountain", route.name)
                    aria-pressed=move || (!hidden.get()).to_string() on:click=move |_| atlas.toggle(&id.get_value())>
                    <Icon path=eye/>
                </button>
            </div>
            {details}
        </li>
    }
}

#[component]
fn Details(route: Arc<Route>) -> impl IntoView {
    let atlas = Atlas::use_here();
    let line = Signal::stored(Some(Arc::new(route.line.clone())));
    let best = {
        let route = route.clone();
        move |_| {
            atlas.halt();
            atlas.on_stage(|stage| stage.fly_to(&route));
            atlas.back_to_picture();
        }
    };
    let best = view! { <button class="btn" on:click=best>"Best view"</button> };
    match &route.kind {
        Kind::Known(known) => {
            let first = known.first.as_ref().map(|first| format!("First climbed in {} by {}.", first.when, first.by));
            let takes = known.takes.as_ref().filter(|t| *t != "Descent").map(|t| format!("Takes {t}."));
            let also = known.also.as_ref().map(|also| format!("Also called {also}."));
            let grade = known.grade.as_ref().map(|grade| format!("Graded {grade}."));
            let more: Vec<_> = also.into_iter().chain(grade).collect();
            let source = match known.source {
                atlas::Source::OpenStreetMap => "Line from OpenStreetMap.",
                atlas::Source::Traced => "Line traced from photos and maps. It can be 100 m off, or more.",
            };
            let camps = route.camps.iter().cloned().map(|stop| {
                let (route, name, height) = (route.clone(), stop.name.clone(), stop.height);
                view! {
                    <li>
                        <button on:click=move |_| atlas.visit(&route, &stop)>
                            <span>{name}</span>
                            <b>{move || atlas.units().height(height)}</b>
                        </button>
                    </li>
                }
            });
            view! {
                <div class="details">
                    <p><b>{known.side.clone()}</b></p>
                    {first.or(takes).map(|text| view! { <p class="by">{text}</p> })}
                    <p>{known.about.clone()}</p>
                    {(!more.is_empty()).then(|| view! { <p class="by">{more.join(" ")}</p> })}
                    <Facts line/>
                    <div class="acts">{best}</div>
                    <ol class="camps" aria-label="Camps and landmarks">{camps.collect_view()}</ol>
                    <p class="by source">{source}</p>
                </div>
            }
            .into_any()
        }
        Kind::Own(_) => {
            let act = |act: fn(Atlas, &Arc<Route>)| {
                let route = route.clone();
                move |_| act(atlas, &route)
            };
            view! {
                <div class="details">
                    <Facts line/>
                    <div class="acts">
                        {best}
                        <button class="btn" on:click=act(|atlas, route| atlas.edit(route))>"Edit"</button>
                        <button class="btn" on:click=act(|atlas, route| atlas.copy_link(route.clone()))>"Copy link"</button>
                        <button class="btn" on:click=act(|atlas, route| atlas.download(route))>"Download GPX"</button>
                        <Delete route=route.clone()/>
                    </div>
                    <Said/>
                </div>
            }
            .into_any()
        }
        Kind::Shared(_) => {
            let (keep, take) = (route.clone(), route.clone());
            view! {
                <div class="details">
                    <p>"Somebody shared this route with you. It isn't saved here yet."</p>
                    <Facts line/>
                    <div class="acts">
                        <button class="btn go" on:click=move |_| atlas.keep(&keep)>"Save route"</button>
                        {best}
                        <button class="btn" on:click=move |_| atlas.download(&take)>"Download GPX"</button>
                    </div>
                    <Said/>
                </div>
            }
            .into_any()
        }
    }
}

/// Asks once more before anything is gone.
#[component]
fn Delete(route: Arc<Route>) -> impl IntoView {
    let atlas = Atlas::use_here();
    let sure = RwSignal::new(false);
    let press = move |_| {
        if sure.get_untracked() {
            atlas.delete(&route);
        } else {
            sure.set(true);
            set_timeout(
                move || {
                    sure.try_set(false);
                },
                Duration::from_secs(5),
            );
        }
    };
    view! { <button class="btn" on:click=press>{move || if sure.get() { "Delete for good?" } else { "Delete" }}</button> }
}
