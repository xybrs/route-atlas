//! A mountain and its routes, the way the browser gets them.
//!
//! `cargo site` writes these from the files in `mountains/`. Positions are metres east and north of the centre of the
//! detailed square.

use crate::Color;
use ground::{Greys, Grid, sun};
use serde::{Deserialize, Serialize};

/// The mountains there are, in the order they appear.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Index {
    pub mountains: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The name of its folder and of its page, such as `nanga-parbat`.
    pub id: String,
    pub name: String,
    pub height: f64,
    /// The size of its files together, for the loading bar.
    pub bytes: u32,
    /// Changes whenever its files do, so that browsers fetch them again.
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mountain {
    pub id: String,
    pub name: String,
    pub height: f64,
    pub place: String,
    pub origin: Origin,
    /// The mountain itself, in detail.
    pub near: Square,
    /// The country around it.
    pub far: Square,
    pub summit: [f64; 2],
    pub view: View,
    pub sun: SunDay,
    /// When the satellite picture was taken.
    pub photographed: String,
    /// Who measured the terrain and took the pictures.
    pub data: Vec<String>,
    pub peaks: Vec<Peak>,
    /// Glaciers and valleys.
    pub ice: Vec<Peak>,
    pub routes: Vec<Route>,
}

/// The point on the earth that positions are measured from.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    pub lat: f64,
    pub lon: f64,
}

/// Metres in a degree of latitude, close enough anywhere between the poles.
const DEGREE: f64 = 110_950.0;

impl Origin {
    fn east(self) -> f64 {
        111_320.0 * self.lat.to_radians().cos()
    }

    /// From latitude and longitude to metres.
    pub fn local(self, [lat, lon]: [f64; 2]) -> [f64; 2] {
        [(lon - self.lon) * self.east(), (lat - self.lat) * DEGREE]
    }

    /// From metres to latitude and longitude.
    pub fn world(self, [x, y]: [f64; 2]) -> [f64; 2] {
        [self.lat + y / DEGREE, self.lon + x / self.east()]
    }
}

/// A square of terrain. A grey level in its picture times `step`, plus `base`, is a height in metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Square {
    pub km: f64,
    pub base: f64,
    pub step: f64,
}

impl Square {
    pub fn grid(self, greys: &Greys) -> Grid {
        Grid::new(greys, self.km, self.base, self.step)
    }
}

/// Where the camera starts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// The side it looks from: a compass bearing.
    pub side: f64,
    /// Degrees above level.
    pub tilt: f64,
    /// Metres from the point that it aims at.
    pub away: f64,
    /// How far under the summit it aims, in metres.
    pub below: f64,
}

/// The day that the sun shines on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SunDay {
    pub month: u32,
    pub day: u32,
    /// A good hour to look at the mountain, and one with a low sun for dark mode.
    pub hour: f64,
    pub low: f64,
    /// Hours that the clocks there are ahead of UTC.
    pub utc: f64,
}

impl SunDay {
    pub fn at(self, origin: Origin, hour: f64) -> sun::Sun {
        sun::at(origin.lat, origin.lon, sun::Day { month: self.month, day: self.day, utc: self.utc }, hour)
    }
}

/// A named place on the map. Glaciers have no height.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peak {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    pub at: [f64; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    pub name: String,
    /// Another name for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also: Option<String>,
    /// Which part of the mountain it's on.
    pub side: String,
    pub color: Color,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<First>,
    /// How long it usually takes. Only for walks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grade: Option<String>,
    pub source: Source,
    pub about: String,
    pub camps: Vec<Camp>,
    /// The compass side that shows it best.
    pub facing: f64,
    /// Whole metres are exact enough.
    pub line: Vec<[i32; 2]>,
}

/// The first ascent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct First {
    /// Such as `July 1954`.
    pub when: String,
    pub by: String,
}

impl First {
    pub fn year(&self) -> Option<u32> {
        self.when.rsplit(' ').next()?.parse().ok()
    }
}

/// Where a line comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    OpenStreetMap,
    /// Drawn after photos and maps, then fitted to the terrain.
    #[serde(rename = "traced")]
    Traced,
}

/// A camp or landmark on a route.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Camp {
    pub name: String,
    /// The published height, which the terrain may not quite agree with.
    pub height: f64,
    /// How far along the line it is, from 0 to 1.
    pub along: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_survive_the_trip_to_the_globe_and_back() {
        let origin = Origin { lat: 35.879, lon: 76.508 };
        let [lat, lon] = origin.world([544.0, 326.0]);
        assert!((lat - 35.88194).abs() < 1e-5 && (lon - 76.51403).abs() < 1e-5);
        let [x, y] = origin.local([lat, lon]);
        assert!((x - 544.0).abs() < 1e-6 && (y - 326.0).abs() < 1e-6);
    }

    #[test]
    fn a_first_ascent_ends_in_its_year() {
        let year = |when: &str| First { when: when.into(), by: String::new() }.year();
        assert_eq!(year("July 1954"), Some(1954));
        assert_eq!(year("July and August 1931"), Some(1931));
        assert_eq!(year("long ago"), None);
    }
}
