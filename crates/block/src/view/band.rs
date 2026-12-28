use crate::{dom, state::Atlas};
use leptos::{ev::MouseEvent, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

/// The sky across the top, with a model of each mountain to choose from.
#[component]
pub fn Band() -> impl IntoView {
    let atlas = Atlas::use_here();
    let peaks = NodeRef::<leptos::html::Nav>::new();

    // Brings the chosen mountain into view where they don't all fit.
    Effect::new(move |_| {
        let (id, _) = (atlas.id.get(), atlas.size.get());
        let Some(peaks) = peaks.get() else { return };
        if let Ok(Some(chosen)) = peaks.query_selector(&format!("[data-mountain='{id}']")) {
            let chosen: HtmlElement = chosen.unchecked_into();
            let spare = (peaks.client_width() - chosen.offset_width()) / 2;
            dom::scroll_to(&peaks, Some((chosen.offset_left() - spare) as f64), None);
        }
    });

    let mountains = atlas.setup.with_value(|s| s.mountains.clone());
    let models = mountains
        .into_iter()
        .map(|m| {
            let (id, height) = (m.id.clone(), m.height);
            let chosen = move || (*atlas.id.get() == id).then_some("true");
            let id = m.id.clone();
            let go = move |e: MouseEvent| {
                // With a key held down, the browser opens the mountain's own page in a new tab.
                if e.ctrl_key() || e.meta_key() || e.shift_key() {
                    return;
                }
                e.prevent_default();
                if *atlas.id.get_untracked() != id {
                    atlas.go(&id, None);
                }
            };
            view! {
                <a href=atlas.page(&m.id) data-mountain=m.id.clone() aria-current=chosen on:click=go draggable="false">
                    <img src=model(atlas, &m.id) alt="" width="394" height="272" draggable="false"/>
                    <b>{m.name}</b>
                    <span>{move || atlas.units().height(height)}</span>
                </a>
            }
        })
        .collect_view();
    // In somebody else's page, the title leads to the whole atlas.
    let title = if atlas.whole_page() {
        view! { <p class="title">{atlas::NAME}</p> }.into_any()
    } else {
        view! { <a class="title" href=atlas.page("") target="_blank">{atlas::NAME}</a> }.into_any()
    };
    let author = atlas.whole_page().then(|| view! { <slot name="author"/> });
    view! {
        <div class="band" class:whole=atlas.whole_page()>
            {title}
            <nav class="peaks" node_ref=peaks aria-label="Mountains">{models}</nav>
            {author}
        </div>
    }
}

/// The address of a mountain's small model.
pub fn model(atlas: Atlas, id: &str) -> String {
    let version = atlas.entry(id).map(|entry| entry.version).unwrap_or_default();
    atlas.setup.with_value(|s| format!("{}mountains/{id}/model.webp?v={version}", s.home))
}
