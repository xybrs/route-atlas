//! What people see.

mod about;
mod band;
mod deck;
mod icon;
mod labels;
mod list;
mod panel;
mod picture;
mod plotter;
mod section;
mod versus;

use crate::{
    address::{self, Fragment},
    dom, saved,
    stage::Stage,
    state::{Atlas, Load, STAY, Setup},
};
use leptos::{ev, prelude::*, task::spawn_local};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{DragEvent, File, HtmlElement, MutationObserver, MutationObserverInit};

#[component]
pub fn Block(host: HtmlElement, setup: Setup, first: String) -> impl IntoView {
    let atlas = Atlas::new(setup, &first);
    provide_context(atlas);
    let root = NodeRef::<leptos::html::Div>::new();

    // Starts once the picture has a canvas to draw on.
    let wanted = host.get_attribute("route");
    let block = host.clone();
    Effect::new(move |_| {
        let Some(canvas) = atlas.parts.canvas.get() else { return };
        atlas.set_stage(Some(Stage::new(atlas, canvas)));
        let mut route = wanted.as_deref().map(Into::into);
        if atlas.whole_page() {
            match address::fragment() {
                Fragment::Route(id) => route = Some(id),
                Fragment::Drawn(name, line) => atlas.receive(&first, name, line),
                Fragment::Nothing => {}
            }
        }
        atlas.go(&first, route);
        let watched = block.clone();
        dom::watch_size(&watched, move |width, height| atlas.size.set((width, height)));
    });
    on_cleanup(move || {
        atlas.loader.update_value(|loader| loader.stop());
        atlas.on_stage(|stage| stage.close());
        atlas.set_stage(None);
    });
    if atlas.whole_page() {
        address::follow(atlas);
    }

    // The colours follow the page, which may be light or dark and may change its mind.
    let page = host.clone();
    let look = move || {
        if let Some(root) = root.get_untracked()
            && let Some(paper) = paper(&root)
            && atlas.paper.get_untracked() != paper
        {
            atlas.paper.set(paper);
        }
    };
    Effect::new(move |_| {
        if root.get().is_some() {
            look();
            watch_theme(&page, look);
        }
    });

    // Remembers settings, and picks up routes that were saved in another tab.
    Effect::new(move |last: Option<()>| {
        let settings = atlas.settings.get();
        if last.is_some() {
            saved::write(saved::SETTINGS, &settings);
        }
    });
    let other_tab = window_event_listener(ev::storage, move |e| {
        if e.key().is_none_or(|key| key == saved::ROUTES) {
            atlas.gather();
        }
    });
    let whole_page = atlas.whole_page();
    let escape = window_event_listener(ev::keydown, move |e| {
        let inside = whole_page || document().active_element().is_some_and(|active| active == *host.unchecked_ref());
        if e.key() == "Escape" && inside {
            step_back(atlas);
        }
    });
    on_cleanup(move || {
        other_tab.remove();
        escape.remove();
    });

    let sky = RwSignal::new(String::new());
    Effect::new(move |_| {
        // The sun follows the hour, the mountain, and whether the page is dark.
        let Some(open) = atlas.open.get() else { return };
        let _ = Stage::hour(atlas, &open);
        if let Some(color) = atlas.on_stage(Stage::light).flatten() {
            sky.set(format!("--sky:{color}"));
        }
    });

    let drop_file = move |e: DragEvent| {
        e.prevent_default();
        if let Some(file) = e.data_transfer().and_then(|d| d.files()).and_then(|files| files.get(0)) {
            read(atlas, file);
        }
    };
    view! {
        <style>{include_str!("../style.css")}</style>
        <div class="atlas" class:dark=move || atlas.dark() node_ref=root style=sky on:dragover=|e| e.prevent_default() on:drop=drop_file>
            <band::Band/>
            <div class="sheet" node_ref=atlas.parts.sheet>
                <picture::Picture/>
                <deck::Deck/>
                <versus::Versus/>
                <panel::Panel/>
            </div>
        </div>
    }
}

/// Undoes one thing: the climb, an empty drawing, or the choice of a route.
fn step_back(atlas: Atlas) {
    if atlas.climbing.get_untracked().is_some() {
        atlas.halt();
    } else if atlas.draft.with_untracked(Option::is_some) {
        if atlas.draft.with_untracked(|d| d.as_ref().is_some_and(|d| d.points.len() < 2)) {
            atlas.cancel_draft();
        }
    } else if atlas.chosen.get_untracked().is_some() {
        atlas.choose(None, STAY);
    }
}

/// Reads a GPX file that a visitor picked or dropped.
pub fn read(atlas: Atlas, file: File) {
    spawn_local(async move {
        let text = JsFuture::from(file.text()).await.ok().and_then(|text| text.as_string());
        if atlas.load.get_untracked() == Load::Ready {
            atlas.read_file(&file.name(), &text.unwrap_or_default());
        }
    });
}

/// The colour behind the block, worked out by the browser from light or dark.
fn paper(root: &HtmlElement) -> Option<[u8; 3]> {
    let color = dom::style(root, "background-color")?;
    let mut parts = color.trim_start_matches(|c: char| !c.is_ascii_digit()).split(|c: char| !c.is_ascii_digit());
    let mut next = || parts.find(|p| !p.is_empty())?.parse().ok();
    Some([next()?, next()?, next()?])
}

/// Calls back when the page might have changed between light and dark.
fn watch_theme(host: &HtmlElement, look: impl Fn() + Copy + 'static) {
    struct Watch(MutationObserver, #[allow(dead_code)] Closure<dyn FnMut()>);
    impl Drop for Watch {
        fn drop(&mut self) {
            self.0.disconnect();
        }
    }
    let call = Closure::<dyn FnMut()>::new(look);
    if let Ok(observer) = MutationObserver::new(call.as_ref().unchecked_ref()) {
        let options = MutationObserverInit::new();
        options.set_attributes(true);
        let page = document().document_element();
        for element in [Some(host.clone().into()), page, document().body().map(Into::into)].into_iter().flatten() {
            let _ = observer.observe_with_options(&element, &options);
        }
        StoredValue::new_local(Watch(observer, call));
    }
    if let Ok(Some(system)) = window().match_media("(prefers-color-scheme: dark)") {
        let call = Closure::<dyn FnMut()>::new(look);
        let _ = system.add_event_listener_with_callback("change", call.as_ref().unchecked_ref());
        let kept = StoredValue::new_local((system, call));
        on_cleanup(move || {
            kept.with_value(|(system, call)| {
                let _ = system.remove_event_listener_with_callback("change", call.as_ref().unchecked_ref());
            });
        });
    }
}
