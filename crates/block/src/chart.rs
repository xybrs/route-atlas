//! Works out the cross-section: height against distance, true to scale where that fits. Only numbers and paths, so it
//! can be tested without a browser.

use crate::route::{Id, Route, Stop};
use atlas::{Units, grouped};
use ground::Line;

/// Space around the plot, in pixels. The left side depends on how long the numbers are, and the top on whether there
/// are names above the line.
const RIGHT: f64 = 12.0;
const BELOW: f64 = 23.0;
const TALLEST: f64 = 205.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub width: f64,
    pub height: f64,
    /// How many times taller than it really is.
    pub stretch: f64,
    pub heights: Vec<Tick>,
    pub distances: Vec<Tick>,
    /// Filled under a single route.
    pub area: Option<String>,
    pub lines: Vec<Stroke>,
    pub stops: Vec<Mark>,
    scale: Scale,
}

/// A number at an axis. `at` is where it goes in pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub at: f64,
    pub text: String,
}

/// One route in the chart.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub id: Id,
    pub color: String,
    pub path: String,
    /// The number of the route and where its badge goes, if there's more than one.
    pub badge: Option<(String, [f64; 2])>,
}

/// A camp on a single route, and its name if there was room for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub at: [f64; 2],
    pub label: Option<Label>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub at: [f64; 2],
    /// Which end of the text is at that point, in the words of SVG.
    pub anchor: &'static str,
}

/// Turns metres into pixels. Every route ends at the right edge, where the summit is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale {
    left: f64,
    top: f64,
    wide: f64,
    tall: f64,
    /// Metres across the plot, and at its bottom and top.
    length: f64,
    low: f64,
    high: f64,
}

impl Scale {
    fn new([left, top]: [f64; 2], wide: f64, tallest: f64, length: f64, [low, high]: [f64; 2]) -> Self {
        let spare = (high - low) * 0.03 + 8.0;
        let (low, high) = (low - spare, high + spare);
        // A steep route gets empty space on its left, so that it doesn't grow too tall.
        let length = length.max((high - low) * wide / TALLEST);
        let tall = ((high - low) / length * wide).clamp(100.0, tallest);
        Self { left, top, wide, tall, length, low, high }
    }

    /// `length` is the route's own, and `s` is metres from its start.
    fn x(&self, s: f64, length: f64) -> f64 {
        self.left + (s + self.length - length) / self.length * self.wide
    }

    fn y(&self, height: f64) -> f64 {
        self.top + (self.high - height) / (self.high - self.low) * self.tall
    }

    fn stretch(&self) -> f64 {
        (self.tall / (self.high - self.low)) / (self.wide / self.length)
    }

    fn path(&self, line: &Line) -> String {
        let (mut path, mut last) = (String::new(), f64::MIN);
        for i in 0..line.s.len() {
            let x = self.x(line.s[i], line.length);
            // There's no use in points closer together than a pixel.
            if x - last < 0.7 && i + 1 < line.s.len() {
                continue;
            }
            last = x;
            path += &format!("{}{x:.1} {:.1}", if path.is_empty() { 'M' } else { 'L' }, self.y(line.h[i]));
        }
        path
    }
}

/// Round numbers from `low` to `high`, about `count` of them.
fn round_steps(low: f64, high: f64, count: f64) -> Vec<f64> {
    let rough = (high - low) / count;
    if rough.is_nan() || rough <= 0.0 {
        return Vec::new();
    }
    let ten = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].map(|k| k * ten).into_iter().find(|&s| s >= rough).unwrap_or(10.0 * ten);
    let first = (low / step - 1e-6).ceil() as i64;
    (first..).map(|i| i as f64 * step).take_while(|&v| v <= high + 1e-6).collect()
}

/// A distance with as few decimals as it needs.
fn short(v: f64) -> String {
    let text = format!("{v:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Chart {
    /// One route, with its camps. `low` makes a flatter chart.
    pub fn of_one(id: Id, color: String, line: &Line, stops: &[Stop], width: f64, units: Units, low: bool) -> Self {
        let left = if units.feet { 52.0 } else { 46.0 };
        let wide = (width - left - RIGHT).max(60.0);
        let bottom = line.h.iter().copied().fold(f64::MAX, f64::min);
        let tallest = if low { 128.0 } else { TALLEST };
        let scale = Scale::new([left, 18.0], wide, tallest, line.length, [bottom, line.highest]);
        let steps = round_steps(0.0, line.length / units.metres(), (wide / 78.0).max(2.0));
        let distances = ticks(&steps, units, |v| scale.x(v * units.metres(), line.length));
        let path = scale.path(line);
        let floor = scale.top + scale.tall;
        let area = format!("{path}L{:.1} {floor:.1}L{:.1} {floor:.1}Z", left + wide, scale.x(0.0, line.length));
        let marks = marks(&scale, line, stops, width);
        let lines = vec![Stroke { id, color, path, badge: None }];
        Self::frame(width, scale, units, distances, Some(area), lines, marks)
    }

    /// Many routes together, measured back from the summit.
    pub fn of_many(routes: &[&Route], width: f64, units: Units) -> Self {
        let left = if units.feet { 61.0 } else { 55.0 };
        let wide = (width - left - RIGHT).max(60.0);
        let lengths: Vec<f64> = routes.iter().map(|r| r.line.length).collect();
        let order = ground::order(&lengths);
        let (longest, middle) = (lengths[order[order.len() - 1]], lengths[order[order.len() / 2]]);
        // One very long approach may run off the left, or the others would all be slivers.
        let length = longest.min(middle * 1.15);
        let low = routes.iter().flat_map(|r| &r.line.h).copied().fold(f64::MAX, f64::min);
        let high = routes.iter().map(|r| r.line.highest).fold(f64::MIN, f64::max);
        let scale = Scale::new([left, 10.0], wide, TALLEST, length, [low, high]);
        let steps = round_steps(0.0, scale.length / units.metres(), (wide / 78.0).max(2.0));
        let mut distances = ticks(&steps, units, |v| left + wide - v * units.metres() / scale.length * wide);
        if let Some(first) = distances.first_mut() {
            first.text = "Top".into();
        }

        let mut lines: Vec<Stroke> = routes
            .iter()
            .map(|r| Stroke { id: r.id.clone(), color: r.color.css(), path: scale.path(&r.line), badge: None })
            .collect();
        // Badges go where the lines start, and move up along the line if another is in the way.
        let mut taken: Vec<[f64; 2]> = Vec::new();
        for i in order.into_iter().rev() {
            let line = &routes[i].line;
            let start = (line.length - scale.length).max(0.0);
            let at = |k: usize| {
                let s = start + k as f64 * scale.length * 0.02;
                [scale.x(s, line.length), scale.y(line.along(s).h)]
            };
            let free = |p: &[f64; 2]| taken.iter().all(|q| (q[0] - p[0]).hypot(q[1] - p[1]) >= 21.0);
            let spot = (0..46).map(at).find(free).unwrap_or_else(|| at(45));
            taken.push(spot);
            lines[i].badge = Some((routes[i].badge.clone(), spot));
        }
        Self::frame(width, scale, units, distances, None, lines, Vec::new())
    }

    fn frame(
        width: f64,
        scale: Scale,
        units: Units,
        distances: Vec<Tick>,
        area: Option<String>,
        lines: Vec<Stroke>,
        stops: Vec<Mark>,
    ) -> Self {
        let k = units.per_metre();
        let heights = round_steps(scale.low * k, scale.high * k, (scale.tall / 34.0).max(2.0))
            .into_iter()
            .map(|v| Tick { at: scale.y(v / k), text: grouped(v) })
            .collect();
        let (height, stretch) = (scale.top + scale.tall + BELOW, scale.stretch());
        Self { width, height, stretch, heights, distances, area, lines, stops, scale }
    }

    /// The left edge, and the bottom of the plot.
    pub fn left(&self) -> f64 {
        self.scale.left
    }

    pub fn floor(&self) -> f64 {
        self.scale.top + self.scale.tall
    }

    pub fn right(&self) -> f64 {
        self.width - RIGHT
    }

    /// Where a spot on a route is in the chart.
    pub fn point(&self, line: &Line, s: f64) -> [f64; 2] {
        [self.scale.x(s, line.length), self.scale.y(line.along(s).h)]
    }

    /// How far along a route a pixel is. This can be before its start or after its end.
    pub fn distance(&self, line: &Line, x: f64) -> f64 {
        (x - self.scale.left) / self.scale.wide * self.scale.length - (self.scale.length - line.length)
    }
}

fn ticks(steps: &[f64], units: Units, at: impl Fn(f64) -> f64) -> Vec<Tick> {
    // The unit goes on the last one, and on the second if there are many.
    let named = |i: usize| i + 1 == steps.len() || i == 1 && steps.len() > 4;
    let text = |(i, &v): (usize, &f64)| {
        if named(i) { format!("{} {}", short(v), units.distance_name()) } else { short(v) }
    };
    steps.iter().enumerate().map(|step| Tick { at: at(*step.1), text: text(step) }).collect()
}

/// Dots for the camps, and names for those with room around them.
fn marks(scale: &Scale, line: &Line, stops: &[Stop], width: f64) -> Vec<Mark> {
    type Rect = [f64; 4];
    let dots: Vec<[f64; 2]> = stops.iter().map(|c| [scale.x(c.s, line.length), scale.y(line.along(c.s).h)]).collect();
    let mut taken: Vec<Rect> = dots.iter().map(|[x, y]| [x - 5.0, y - 5.0, x + 5.0, y + 5.0]).collect();
    let apart = |a: &Rect, b: &Rect| a[0] >= b[2] || a[2] <= b[0] || a[1] >= b[3] || a[3] <= b[1];
    // The line may not run through a name.
    let clear = |r: &Rect| {
        (0..).map(|i| r[0] + i as f64 * 5.0).take_while(|&x| x <= r[2]).all(|x| {
            let s = (x - scale.x(0.0, line.length)) / scale.wide * scale.length;
            let y = scale.y(line.along(s).h);
            !(0.0..=line.length).contains(&s) || y <= r[1] - 1.0 || y >= r[3] + 1.0
        })
    };
    let mut marks = Vec::new();
    for (stop, &[x, y]) in stops.iter().zip(&dots) {
        let long = stop.name.chars().count() as f64 * 6.8 + 2.0;
        // Beside the dot, above it to the left, straight above, and above to the right.
        let choices: [(Rect, &str, [f64; 2]); 4] = [
            ([x - 9.0 - long, y - 12.0, x - 8.0, y + 4.0], "end", [x - 9.0, y + 2.0]),
            ([x - 5.0 - long, y - 23.0, x - 4.0, y - 7.0], "end", [x - 5.0, y - 9.0]),
            ([x - long / 2.0, y - 24.0, x + long / 2.0, y - 8.0], "middle", [x, y - 10.0]),
            ([x - 2.0, y - 24.0, x + long, y - 8.0], "start", [x - 2.0, y - 10.0]),
        ];
        let fits = |r: &Rect| r[0] > scale.left - 2.0 && r[2] < width && r[1] > -3.0;
        let choice =
            choices.into_iter().find(|(r, ..)| fits(r) && taken.iter().all(|other| apart(r, other)) && clear(r));
        let label = choice.map(|(rect, anchor, at)| {
            taken.push(rect);
            Label { text: stop.name.clone(), at, anchor }
        });
        marks.push(Mark { at: [x, y], label });
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use ground::{Grid, Ground};

    fn line(rise: f64, length: f64) -> Line {
        let n = 401;
        let (half, step) = (10_000.0, 50.0);
        let heights = (0..n * n).map(|i| (3000.0 + rise * ((i % n) as f64 * step - half)) as f32).collect();
        let grid = Grid { n, half, step, heights };
        Line::lay(&Ground::new(grid.clone(), grid), &[[0.0, 0.0], [length, 0.0]])
    }

    const METRES: Units = Units { feet: false };

    #[test]
    fn a_route_that_fits_is_true_to_scale() {
        let line = line(0.4, 6000.0);
        let chart = Chart::of_one("a".into(), "red".into(), &line, &[], 356.0, METRES, false);
        assert!((chart.stretch - 1.0).abs() < 1e-9);
        let ([x0, y0], [x1, y1]) = (chart.point(&line, 0.0), chart.point(&line, line.length));
        assert!(((y0 - y1) / (x1 - x0) - 0.4).abs() < 1e-3);
        assert!((x1 - chart.right()).abs() < 1e-9);
        assert!((chart.distance(&line, x0)).abs() < 1e-6);
        assert!((chart.distance(&line, x1) - line.length).abs() < 1e-6);
    }

    #[test]
    fn a_long_gentle_route_is_stretched_and_a_steep_one_is_not_too_tall() {
        let gentle = Chart::of_one("a".into(), String::new(), &line(0.02, 9000.0), &[], 356.0, METRES, false);
        assert!(gentle.stretch > 3.0);
        let steep = Chart::of_one("a".into(), String::new(), &line(3.0, 900.0), &[], 356.0, METRES, false);
        assert!(steep.floor() - steep.scale.top <= TALLEST + 1e-9 && (steep.stretch - 1.0).abs() < 1e-9);
    }

    #[test]
    fn round_numbers() {
        assert_eq!(round_steps(0.0, 7.9, 3.4), [0.0, 2.5, 5.0, 7.5]);
        assert_eq!(round_steps(4870.0, 8720.0, 4.0), [5000.0, 6000.0, 7000.0, 8000.0]);
        assert_eq!(round_steps(5.0, 5.0, 4.0), [] as [f64; 0]);
        assert_eq!((short(2.5), short(10.0), short(0.0)), ("2.5".into(), "10".into(), "0".into()));
    }

    #[test]
    fn names_of_camps_never_overlap() {
        let line = line(0.5, 6000.0);
        let stop = |i: usize| Stop { name: format!("Camp number {i}"), height: 0.0, s: i as f64 * 400.0 };
        let stops: Vec<_> = (0..15).map(stop).collect();
        let chart = Chart::of_one("a".into(), String::new(), &line, &stops, 356.0, METRES, false);
        assert_eq!(chart.stops.len(), 15);
        let named: Vec<_> = chart.stops.iter().filter_map(|m| m.label.as_ref()).collect();
        assert!(named.len() > 2 && named.len() < 15);
        for (i, a) in named.iter().enumerate() {
            for b in &named[..i] {
                assert!((a.at[1] - b.at[1]).abs() >= 14.0 || (a.at[0] - b.at[0]).abs() > 80.0, "{a:?} and {b:?}");
            }
        }
    }
}
