use serde::{Deserialize, Serialize};

/// The colours that routes are drawn in. They stay apart from each other on snow, rock and forest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    Crimson,
    Blue,
    Orange,
    Violet,
    Green,
    Pink,
    Sky,
    Ochre,
    /// Routes that a visitor has drawn.
    Ink,
}

impl Color {
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Color::Crimson => [0xc2, 0x44, 0x5b],
            Color::Blue => [0x0a, 0x5e, 0xfd],
            Color::Orange => [0xf8, 0x66, 0x0a],
            Color::Violet => [0x90, 0x4a, 0xd2],
            Color::Green => [0x02, 0xaa, 0x26],
            Color::Pink => [0xfd, 0x09, 0xaf],
            Color::Sky => [0x02, 0x9d, 0xdb],
            Color::Ochre => [0x92, 0x6b, 0x01],
            Color::Ink => [0x14, 0x20, 0x2b],
        }
    }

    /// The colour on the page. A visitor's own route takes the colour of the text, so it also shows in dark mode.
    pub fn css(self) -> String {
        match self {
            Color::Ink => "var(--ink)".into(),
            _ => self.rgb().iter().fold("#".into(), |hex, part| format!("{hex}{part:02x}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_on_the_page() {
        assert_eq!(Color::Crimson.css(), "#c2445b");
        assert_eq!(Color::Green.css(), "#02aa26");
        assert_eq!(Color::Ink.css(), "var(--ink)");
    }
}
