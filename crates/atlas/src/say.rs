//! Numbers the way people read them.

/// Metres or feet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Units {
    pub feet: bool,
}

impl Units {
    /// Heights are shown in metres or feet.
    pub fn per_metre(self) -> f64 {
        if self.feet { 3.28084 } else { 1.0 }
    }

    /// Metres in a unit of distance: a mile or a kilometre.
    pub fn metres(self) -> f64 {
        if self.feet { 1609.344 } else { 1000.0 }
    }

    pub fn distance_name(self) -> &'static str {
        if self.feet { "mi" } else { "km" }
    }

    /// `8,611 m`
    pub fn height(self, metres: f64) -> String {
        format!("{} {}", grouped(metres * self.per_metre()), if self.feet { "ft" } else { "m" })
    }

    /// The same to the nearest ten, for heights that the terrain can't say more exactly.
    pub fn about(self, metres: f64) -> String {
        let k = self.per_metre();
        self.height((metres * k / 10.0).round() * 10.0 / k)
    }

    /// `7.9 km`
    pub fn distance(self, metres: f64) -> String {
        format!("{:.1} {}", metres / self.metres(), self.distance_name())
    }
}

/// A whole number with commas between the thousands.
pub fn grouped(n: f64) -> String {
    let digits = format!("{:.0}", n.abs().round());
    let mut out = if n.round() < 0.0 { "-".to_string() } else { String::new() };
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The title of a mountain's page.
pub fn title(mountain: &str) -> String {
    format!("{mountain} climbing routes in 3D | {}", crate::NAME)
}

/// A compass bearing in words.
pub fn compass(bearing: f64) -> &'static str {
    const NAMES: [&str; 8] = ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"];
    NAMES[(bearing.rem_euclid(360.0) / 45.0).round() as usize % 8]
}

/// Air pressure at a height as a percentage of that at sea level, in the standard atmosphere.
pub fn air(height: f64) -> f64 {
    (1.0 - 2.25577e-5 * height).powf(5.25588) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_and_distances() {
        let (metres, feet) = (Units { feet: false }, Units { feet: true });
        assert_eq!(metres.height(8611.2), "8,611 m");
        assert_eq!(metres.height(950.0), "950 m");
        assert_eq!(metres.height(-12.0), "-12 m");
        assert_eq!(metres.height(-0.2), "0 m");
        assert_eq!(feet.height(8611.0), "28,251 ft");
        assert_eq!(metres.about(3674.0), "3,670 m");
        assert_eq!(feet.about(3674.0), "12,050 ft");
        assert_eq!(metres.distance(7932.0), "7.9 km");
        assert_eq!(feet.distance(7932.0), "4.9 mi");
        assert_eq!(grouped(1234567.0), "1,234,567");
    }

    #[test]
    fn bearings() {
        assert_eq!(compass(0.0), "north");
        assert_eq!(compass(350.0), "north");
        assert_eq!(compass(-90.0), "west");
        assert_eq!(compass(130.0), "southeast");
    }

    #[test]
    fn thin_air() {
        assert!((air(0.0) - 100.0).abs() < 1e-9);
        assert!((air(5500.0) - 50.0).abs() < 1.0);
        assert!((air(8849.0) - 31.0).abs() < 1.0);
    }
}
