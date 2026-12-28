//! Routes that a visitor has drawn. They stay in this browser.

use ground::Way;
use leptos::prelude::window;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub const ROUTES: &str = "route-atlas-saved";
pub const SETTINGS: &str = "route-atlas-settings";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub id: String,
    pub mountain: String,
    pub name: String,
    /// The points that were placed, as latitude and longitude, and how each was reached from the one before.
    pub points: Vec<[f64; 2]>,
    pub ways: Vec<Leg>,
    /// The whole line.
    pub line: Vec<[f64; 2]>,
    /// When it was first saved, in milliseconds since 1970.
    pub made: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Leg {
    Easy,
    Ridge,
    Straight,
    Track,
}

impl Saved {
    /// The ways between the points, unless part of it is a track.
    pub fn ways(&self) -> Option<Vec<Way>> {
        let way = |leg: &Leg| match leg {
            Leg::Easy => Some(Way::Easy),
            Leg::Ridge => Some(Way::Ridge),
            Leg::Straight => Some(Way::Straight),
            Leg::Track => None,
        };
        let ways = self.ways.iter().map(way).collect::<Option<Vec<_>>>()?;
        (!ways.is_empty() && ways.len() + 1 == self.points.len()).then_some(ways)
    }
}

/// Reads something this browser remembers. `None` if there's nothing, or if storage is off.
pub fn read<T: DeserializeOwned>(key: &str) -> Option<T> {
    let text = window().local_storage().ok()??.get_item(key).ok()??;
    serde_json::from_str(&text).ok()
}

/// `false` if this browser won't store it.
pub fn write<T: Serialize>(key: &str, value: &T) -> bool {
    let Ok(text) = serde_json::to_string(value) else { return false };
    let storage = window().local_storage().ok().flatten();
    storage.is_some_and(|storage| storage.set_item(key, &text).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_route_survives_storage() {
        let saved = Saved {
            id: "r1".into(),
            mountain: "k2".into(),
            name: "Up \"there\"".into(),
            points: vec![[35.8, 76.5], [35.9, 76.6]],
            ways: vec![Leg::Ridge],
            line: vec![[35.8, 76.5], [35.85, 76.55], [35.9, 76.6]],
            made: 1.8e12,
        };
        let text = serde_json::to_string(&saved).unwrap();
        assert!(text.contains("\"ridge\""));
        assert_eq!(serde_json::from_str::<Saved>(&text).unwrap(), saved);
        assert_eq!(saved.ways(), Some(vec![Way::Ridge]));
        assert_eq!(Saved { ways: vec![Leg::Track], ..saved.clone() }.ways(), None);
        assert_eq!(Saved { ways: vec![], ..saved }.ways(), None);
    }
}
