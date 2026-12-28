//! The ground: heights on a grid, and the questions that the atlas asks of them.
//!
//! Positions are metres from the centre of the detailed square, `x` to the east and `y` to the north. Heights are
//! metres above the sea. Nothing in here knows about the browser, so all of it can be tested on its own.

mod grid;
mod light;
mod line;
mod path;
mod png;
pub mod sun;

pub use grid::{Grid, Ground, Lie};
pub use light::Shading;
pub use line::{Line, Place, thin};
pub use path::Way;
pub use png::{BadPicture, Greys, read_png};

/// The order that puts things from the lowest to the highest key. One copy of the sorting code serves the whole atlas,
/// which keeps the download small.
pub fn order(keys: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&a, &b| keys[a].total_cmp(&keys[b]));
    order
}

/// Eases from 0 to 1.
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
