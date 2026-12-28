//! Draws a mountain in 3D and decides where to look at it from.
//!
//! [`Camera`] and [`View`] are plain maths, and [`guide`] uses them to find good views of a route. [`Scene`] is the
//! only part that talks to the graphics card, through WebGL 2.

mod camera;
mod gl;
pub mod guide;
mod palette;
mod scene;
mod tiles;

pub use camera::{Camera, Seen, TILT, View, sees};
pub use palette::{Palette, css, linear};
pub use scene::{Look, Model, Scene, Strokes, Surface};

/// Directions and positions for the graphics card: east, up and south.
type Vec3 = [f64; 3];

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: Vec3) -> Vec3 {
    let length = dot(v, v).sqrt().max(1e-12);
    v.map(|part| part / length)
}

/// Eases from 0 at `a` to 1 at `b`, like the function with this name in a shader.
fn smoothstep(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
