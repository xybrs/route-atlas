//! Where the sun stands over a place, from NOAA's solar equations. Good to a fraction of a degree.

/// A day of the year, and the hours that its clocks are ahead of UTC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub month: u32,
    pub day: u32,
    pub utc: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// The direction to the sun: east, north and up.
    pub towards: [f64; 3],
    /// Degrees above the horizon.
    pub height: f64,
    /// Compass bearing, in degrees.
    pub bearing: f64,
}

/// The sun at a clock time, in hours.
pub fn at(latitude: f64, longitude: f64, day: Day, hour: f64) -> Sun {
    let of_year = (275 * day.month / 9) as f64 - if day.month > 2 { 1.0 } else { 0.0 } + day.day as f64 - 30.0;
    let year = std::f64::consts::TAU / 365.0 * (of_year - 1.0 + (hour - 12.0) / 24.0);
    let (s1, c1) = year.sin_cos();
    let (s2, c2) = (2.0 * year).sin_cos();
    let (s3, c3) = (3.0 * year).sin_cos();
    // How far a sundial is ahead of the clock, in minutes, and how far the sun is north of the equator.
    let ahead = 229.18 * (0.000075 + 0.001868 * c1 - 0.032077 * s1 - 0.014615 * c2 - 0.040849 * s2);
    let north = 0.006918 - 0.399912 * c1 + 0.070257 * s1 - 0.006758 * c2 + 0.000907 * s2 - 0.002697 * c3 + 0.00148 * s3;

    let minutes = hour * 60.0 + ahead + 4.0 * longitude - 60.0 * day.utc;
    let (turn_sin, turn_cos) = (minutes / 4.0 - 180.0).to_radians().sin_cos();
    let (sun_sin, sun_cos) = north.sin_cos();
    let (sin, cos) = latitude.to_radians().sin_cos();
    let towards =
        [-sun_cos * turn_sin, sun_sin * cos - sun_cos * sin * turn_cos, sun_sin * sin + sun_cos * cos * turn_cos];
    Sun {
        towards,
        height: towards[2].clamp(-1.0, 1.0).asin().to_degrees(),
        bearing: towards[0].atan2(towards[1]).to_degrees().rem_euclid(360.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_is_highest_in_the_south_at_noon_and_overhead_in_the_tropics() {
        // Greenwich at the June solstice: 90 - 51.48 + 23.44 degrees.
        let noon = at(51.48, 0.0, Day { month: 6, day: 21, utc: 0.0 }, 12.03);
        assert!((noon.height - 61.96).abs() < 0.1 && (noon.bearing - 180.0).abs() < 1.0, "{noon:?}");
        // The March equinox on the equator.
        let noon = at(0.0, 0.0, Day { month: 3, day: 20, utc: 0.0 }, 12.12);
        assert!(noon.height > 89.0, "{noon:?}");
    }

    #[test]
    fn it_rises_in_the_east_and_sets_in_the_west() {
        // K2 in July, on Pakistan time.
        let day = Day { month: 7, day: 25, utc: 5.0 };
        let (morning, evening) = (at(35.88, 76.51, day, 5.35), at(35.88, 76.51, day, 18.5));
        assert!(morning.height > 0.0 && morning.height < 8.0 && (45.0..90.0).contains(&morning.bearing), "{morning:?}");
        assert!((270.0..315.0).contains(&evening.bearing), "{evening:?}");
        assert!(at(35.88, 76.51, day, 0.0).height < -20.0);
    }
}
