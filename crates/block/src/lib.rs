//! The atlas as a block that any web page can hold.
//!
//! `route-atlas.js` defines `<route-atlas>`, a custom element. When one appears on a page, it calls [`mount`], which
//! puts the whole interface inside it, in a shadow root. Styles don't leak in or out, so the block looks the same
//! everywhere and the page around it doesn't notice.

#![recursion_limit = "512"]

mod address;
mod chart;
mod dom;
mod draft;
mod drawing;
mod load;
mod route;
mod saved;
mod stage;
mod state;
mod view;

use atlas::Index;
use leptos::{mount::mount_to, prelude::*};
use std::any::Any;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlElement, ShadowRootInit, ShadowRootMode};

/// A block on a page. It goes away when this is freed.
#[wasm_bindgen]
pub struct Block {
    _mounted: Box<dyn Any>,
}

/// Fills an element. `home` is the address of the block's files, and `index` the text of `index.json`.
#[wasm_bindgen]
pub fn mount(host: HtmlElement, home: String, index: &str) -> Result<Block, JsError> {
    std::panic::set_hook(Box::new(|panic| web_sys::console::error_1(&panic.to_string().into())));
    let index: Index = serde_json::from_str(index)?;
    let first = host.get_attribute("mountain").filter(|id| index.mountains.iter().any(|m| m.id == *id));
    let first = first.or_else(|| Some(index.mountains.first()?.id.clone())).ok_or(JsError::new("no mountains"))?;
    let setup = state::Setup { home, mountains: index.mountains, whole_page: host.has_attribute("whole-page") };

    let root = match host.shadow_root() {
        Some(root) => root,
        None => host
            .attach_shadow(&ShadowRootInit::new(ShadowRootMode::Open))
            .map_err(|_| JsError::new("this element can't hold a block"))?,
    };
    root.set_inner_html("");
    let inside: HtmlElement =
        document().create_element("div").map_err(|_| JsError::new("no element"))?.unchecked_into();
    inside.set_class_name("inside");
    let _ = root.append_child(&inside);
    // Lets the page style the element differently before and after.
    let _ = host.set_attribute("ready", "");
    let mounted = mount_to(inside, move || view! { <view::Block host setup first/> });
    Ok(Block { _mounted: Box::new(mounted) })
}
