//! Small things that need the browser.

use js_sys::{Array, Function, Promise, Uint8Array};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    Blob, BlobPropertyBag, Element, HtmlAnchorElement, HtmlElement, ResizeObserver, ScrollBehavior, ScrollToOptions,
    Url,
};

/// Milliseconds since the page opened.
pub fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn matches(query: &str) -> bool {
    window().match_media(query).ok().flatten().is_some_and(|m| m.matches())
}

/// This visitor asked for less motion.
pub fn still() -> bool {
    matches("(prefers-reduced-motion: reduce)")
}

/// This visitor uses a finger.
pub fn touch() -> bool {
    matches("(pointer: coarse)")
}

/// Lets the browser draw before a long calculation.
pub async fn breathe() {
    let wait = Promise::new(&mut |done: Function, _| {
        let _ = window().set_timeout_with_callback(&done);
    });
    let _ = JsFuture::from(wait).await;
}

/// Calls back with an element's width and height, now and whenever they change.
pub fn watch_size(element: &Element, mut call: impl FnMut(f64, f64) + 'static) {
    struct Watch(ResizeObserver, #[allow(dead_code)] Closure<dyn FnMut()>);
    impl Drop for Watch {
        fn drop(&mut self) {
            self.0.disconnect();
        }
    }
    let watched = element.clone();
    let call = Closure::<dyn FnMut()>::new(move || {
        let size = watched.get_bounding_client_rect();
        call(size.width(), size.height());
    });
    if let Ok(observer) = ResizeObserver::new(call.as_ref().unchecked_ref()) {
        observer.observe(element);
        // Stops when the component goes away.
        StoredValue::new_local(Watch(observer, call));
    }
}

/// How much an element covers of what scrolls under it. That's nothing unless it sticks to the top.
pub fn lid(element: Option<HtmlElement>) -> f64 {
    element
        .filter(|e| style(e, "position").is_some_and(|position| position == "sticky"))
        .map_or(0.0, |e| e.offset_height() as f64)
}

/// What the browser makes of all the styles together.
pub fn style(element: &Element, name: &str) -> Option<String> {
    window().get_computed_style(element).ok()??.get_property_value(name).ok()
}

/// Scrolls inside an element, and never the page around it.
pub fn scroll_to(element: &Element, left: Option<f64>, top: Option<f64>) {
    let options = ScrollToOptions::new();
    options.set_behavior(if still() { ScrollBehavior::Auto } else { ScrollBehavior::Smooth });
    left.inspect(|&v| options.set_left(v));
    top.inspect(|&v| options.set_top(v));
    element.scroll_to_with_scroll_to_options(&options);
}

pub async fn copy(text: &str) -> bool {
    // Browsers without a clipboard leave it undefined, which would throw.
    let clipboard = js_sys::Reflect::get(&window().navigator(), &"clipboard".into());
    if !clipboard.is_ok_and(|c| c.is_object()) {
        return false;
    }
    JsFuture::from(window().navigator().clipboard().write_text(text)).await.is_ok()
}

/// Hands a file to the visitor.
pub fn download(name: &str, kind: &str, contents: &str) -> Result<(), JsValue> {
    let blob = blob(&Array::of1(&Uint8Array::from(contents.as_bytes())), kind)?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let link: HtmlAnchorElement = document().create_element("a")?.unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    link.click();
    // Some browsers only start reading a moment later.
    set_timeout(move || drop(Url::revoke_object_url(&url)), std::time::Duration::from_secs(30));
    Ok(())
}

pub fn blob(parts: &Array, kind: &str) -> Result<Blob, JsValue> {
    let options = BlobPropertyBag::new();
    options.set_type(kind);
    Blob::new_with_u8_array_sequence_and_options(parts, &options)
}
