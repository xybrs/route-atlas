use crate::smoothstep;

/// A colour as amounts of light, which add up the way that light does. Colours on a page don't.
pub type Rgb = [f64; 3];

/// The colours of the sky and of the light, which depend on how high the sun is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub sun: Rgb,
    /// Light that comes from all of the sky.
    pub sky: Rgb,
    /// The sky overhead, and at the horizon.
    pub top: Rgb,
    pub haze: Rgb,
    /// Around the sun.
    pub glow: Rgb,
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A colour on a page, such as `[0x1f, 0x60, 0x97]`, as amounts of light.
pub fn linear(rgb: [u8; 3]) -> Rgb {
    rgb.map(|v| (v as f64 / 255.0).powf(2.2))
}

/// Amounts of light as a colour on a page.
pub fn css(light: Rgb) -> String {
    let part = |v: f64| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8;
    let [r, g, b] = light.map(part);
    format!("#{r:02x}{g:02x}{b:02x}")
}

impl Palette {
    /// `height` is the sun's, in degrees above the horizon.
    pub fn at(height: f64) -> Self {
        let risen = smoothstep(-3.0, 5.0, height);
        let high = smoothstep(3.0, 26.0, height);
        let day = smoothstep(-7.0, 4.0, height);
        let dawn = mix([2.6, 0.82, 0.30], [2.7, 1.75, 1.05], smoothstep(1.0, 9.0, height));
        let horizon = mix(linear([0xef, 0xb7, 0x9c]), linear([0xc3, 0xd9, 0xe8]), smoothstep(3.0, 20.0, height));
        let overhead = mix(linear([0x28, 0x49, 0x7f]), linear([0x1f, 0x60, 0x97]), high);
        Self {
            sun: mix(dawn, [2.35, 2.2, 2.0], high).map(|v| v * risen),
            sky: mix([0.13, 0.17, 0.33], mix([0.32, 0.38, 0.60], [0.40, 0.50, 0.68], high), day),
            top: mix(linear([0x10, 0x1d, 0x3a]), overhead, day),
            haze: mix(linear([0x34, 0x40, 0x6a]), horizon, day),
            glow: mix([0.62, 0.24, 0.08], [0.30, 0.26, 0.18], high).map(|v| v * risen),
        }
    }

    /// The sky halfway up, for showing the hours of the day.
    pub fn hint(&self) -> Rgb {
        mix(self.haze, self.top, 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_the_trip_to_light_and_back() {
        assert_eq!(css(linear([0x1f, 0x60, 0x97])), "#1f6097");
        assert_eq!(css([0.0, 0.5, 2.0]), "#00baff");
    }

    #[test]
    fn the_sun_gives_light_only_when_it_is_up() {
        assert_eq!(Palette::at(-10.0).sun, [0.0; 3]);
        let (dawn, noon) = (Palette::at(3.0), Palette::at(50.0));
        assert!(dawn.sun[0] > 3.0 * dawn.sun[2], "dawn is red: {:?}", dawn.sun);
        assert!(noon.sun[0] < 1.3 * noon.sun[2], "noon is white: {:?}", noon.sun);
        assert_eq!(css(noon.top), "#1f6097");
    }
}
