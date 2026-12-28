//! Small pictures for buttons, as paths on a square of 24.

use leptos::prelude::*;

pub const PLAY: &str = "M6 3.5v17l15-8.5z";
pub const PAUSE: &str = "M5 4h5v16H5zM14 4h5v16h-5z";
pub const EYE: &str = "M2 12c3-5 6.5-7 10-7s7 2 10 7c-3 5-6.5 7-10 7s-7-2-10-7zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z";
pub const SHUT: &str = "M2 11c3 4.5 6.5 6 10 6s7-1.5 10-6M5 15l-1.5 2.5M12 17v3M19 15l1.5 2.5";
pub const MOUNTAIN: &str = "M2 19.5 9.2 6.5l4.2 6.5 2.3-3.200L22 19.5z";
pub const PLUS: &str = "M12 5.500v13M5.500 12h13";
pub const MINUS: &str = "M5.500 12h13";

#[component]
pub fn Icon(#[prop(into)] path: Signal<&'static str>) -> impl IntoView {
    view! { <svg viewBox="0 0 24 24" aria-hidden="true"><path d=path/></svg> }
}
