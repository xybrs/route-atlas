//! What the atlas knows and how it says it: mountains, routes, GPX files, links that carry a route, and numbers for
//! people. Nothing in here knows about the browser.

mod color;
pub mod gpx;
pub mod link;
mod model;
mod say;

pub use color::Color;
pub use model::{Camp, Entry, First, Index, Mountain, Origin, Peak, Route, Source, Square, SunDay, View};
pub use say::{Units, air, compass, grouped, title};

/// What the whole thing is called.
pub const NAME: &str = "Mountain route atlas";
