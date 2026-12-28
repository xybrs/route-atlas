//! Reads the folders in `mountains/` and turns them into what the browser gets.
//!
//! People write latitude and longitude, and camps by their height. This works out where all of that is on the terrain,
//! and says clearly what's wrong when something doesn't fit.

use crate::Result;
use atlas::{Camp, Color, First, Mountain, Origin, Peak, Route, Source, Square, SunDay, View, gpx};
use ground::{Ground, Line, read_png};
use serde::Deserialize;
use std::{collections::HashSet, fs, path::Path};

/// `order.toml`
#[derive(Deserialize)]
struct Order {
    order: Vec<String>,
}

/// `mountain.toml`
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MountainFile {
    name: String,
    height: f64,
    place: String,
    summit: [f64; 2],
    centre: [f64; 2],
    near: Square,
    far: Square,
    photographed: String,
    data: Vec<String>,
    view: View,
    sun: SunDay,
    peaks: Vec<Peak>,
    ice: Vec<Peak>,
    route: Vec<RouteFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteFile {
    id: String,
    name: String,
    also: Option<String>,
    side: String,
    color: Color,
    first: Option<First>,
    takes: Option<String>,
    grade: Option<String>,
    source: Source,
    about: String,
    camps: Vec<CampFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampFile {
    name: String,
    height: f64,
    /// Where it is, if its height alone would put it in the wrong place.
    at: Option<[f64; 2]>,
}

/// The names of the folders, in the order that the mountains appear.
pub fn order(folder: &Path) -> Result<Vec<String>> {
    Ok(toml::from_str::<Order>(&read(&folder.join("order.toml"))?)?.order)
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()).into())
}

/// Reads one folder.
pub fn mountain(folder: &Path, id: &str) -> Result<(Mountain, Ground)> {
    let folder = folder.join(id);
    let path = folder.join("mountain.toml");
    let file: MountainFile = toml::from_str(&read(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
    let origin = Origin { lat: file.centre[0], lon: file.centre[1] };
    let grid = |square: Square, name: &str| -> Result<_> {
        let path = folder.join(name);
        let picture = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(square.grid(&read_png(&picture).map_err(|e| format!("{}: {e}", path.display()))?))
    };
    let ground = Ground::new(grid(file.near, "terrain.png")?, grid(file.far, "terrain-far.png")?);

    let mut seen = HashSet::new();
    let mut routes = Vec::new();
    for route in file.route {
        if !seen.insert(route.id.clone()) || !fits_an_address(&route.id) {
            return Err(format!("{id}: `{}` can't be the id of a route", route.id).into());
        }
        let name = format!("{id}/{}", route.id);
        routes.push(self::route(&folder, route, origin, &ground).map_err(|e| format!("{name}: {e}"))?);
    }
    let local = |peaks: Vec<Peak>| {
        peaks.into_iter().map(|p| Peak { at: origin.local(p.at).map(f64::round), ..p }).collect::<Vec<_>>()
    };
    let mountain = Mountain {
        id: id.into(),
        name: file.name,
        height: file.height,
        place: file.place,
        origin,
        near: file.near,
        far: file.far,
        summit: top(&ground, origin.local(file.summit)),
        view: file.view,
        sun: file.sun,
        photographed: file.photographed,
        data: file.data,
        peaks: local(file.peaks),
        ice: local(file.ice),
        routes,
    };
    Ok((mountain, ground))
}

/// The highest point of the terrain close to where the summit should be. Maps and terrain are often some steps apart.
fn top(ground: &Ground, [x, y]: [f64; 2]) -> [f64; 2] {
    const REACH: i32 = 150;
    let square = (-REACH..=REACH).step_by(5).flat_map(|dx| (-REACH..=REACH).step_by(5).map(move |dy| (dx, dy)));
    let points =
        square.filter(|(dx, dy)| dx * dx + dy * dy <= REACH * REACH).map(|(dx, dy)| [x + dx as f64, y + dy as f64]);
    let height = |p: &[f64; 2]| ground.at(p[0], p[1]);
    points.max_by(|a, b| height(a).total_cmp(&height(b))).unwrap_or([x, y]).map(f64::round)
}

/// Ids end up in web addresses.
fn fits_an_address(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn route(folder: &Path, file: RouteFile, origin: Origin, ground: &Ground) -> Result<Route> {
    let path = folder.join("lines").join(format!("{}.gpx", file.id));
    let track = gpx::read(&read(&path)?).ok_or("its line isn't a GPX file")?;
    if track.points.len() < 2 {
        return Err("its line needs two points or more".into());
    }
    let points: Vec<[f64; 2]> = track.points.iter().map(|&p| origin.local(p).map(f64::round)).collect();
    if let Some([x, y]) = points.iter().find(|p| !ground.inside(p[0], p[1])) {
        return Err(
            format!("its line leaves the detailed terrain, {x:.0} m east and {y:.0} m north of the centre").into()
        );
    }
    let line = Line::lay(ground, &points);
    let mut camps = Vec::new();
    let mut last = 0.0;
    for (i, camp) in file.camps.into_iter().enumerate() {
        // The first is where the line starts. The others are where it reaches their height, or where they say they are.
        let s = match camp.at {
            _ if i == 0 => 0.0,
            Some(at) => line.closest(origin.local(at)).0,
            None => line.rises_to(camp.height, last).ok_or_else(|| {
                format!("after the camp before it, the line never climbs to {} m for {}", camp.height, camp.name)
            })?,
        };
        last = s;
        camps.push(Camp { name: camp.name, height: camp.height, along: (s / line.length * 1e4).round() / 1e4 });
    }
    Ok(Route {
        id: file.id,
        name: file.name,
        also: file.also,
        side: file.side,
        color: file.color,
        first: file.first,
        takes: file.takes,
        grade: file.grade,
        source: file.source,
        about: file.about,
        camps,
        facing: facing(ground, &line),
        line: points.into_iter().map(|p| p.map(|v| v as i32)).collect(),
    })
}

/// The way that the ground under the upper part of a line faces. That's the side to look at it from.
fn facing(ground: &Ground, line: &Line) -> f64 {
    let low = line.h.iter().copied().fold(f64::MAX, f64::min);
    let d = ground.near.step * 4.0;
    let (mut east, mut north) = (0.0, 0.0);
    for i in 0..line.s.len() {
        let (x, y) = (line.x[i], line.y[i]);
        let weight = ((line.h[i] - low) / (line.highest - low).max(1.0) - 0.25).max(0.0);
        east -= (ground.near.at(x + d, y) - ground.near.at(x - d, y)) * weight;
        north -= (ground.near.at(x, y + d) - ground.near.at(x, y - d)) * weight;
    }
    east.atan2(north).to_degrees().rem_euclid(360.0).round()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    static ALL: LazyLock<Vec<(Mountain, Ground)>> = LazyLock::new(|| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mountains");
        let read = |id: &String| mountain(&folder, id).unwrap_or_else(|e| panic!("{e}"));
        order(&folder).expect("an order").iter().map(read).collect()
    });

    fn lines(m: &Mountain, ground: &Ground) -> Vec<(String, Line)> {
        let lay = |r: &Route| Line::lay(ground, &r.line.iter().map(|p| p.map(f64::from)).collect::<Vec<_>>());
        m.routes.iter().map(|r| (format!("{} {}", m.name, r.name), lay(r))).collect()
    }

    #[test]
    fn every_mountain_is_as_high_as_it_says() {
        assert!(ALL.len() >= 7);
        for (m, ground) in ALL.iter() {
            let [x, y] = m.summit;
            let top = ground.at(x, y);
            assert!((top - m.height).abs() < 6.0, "{} is {top} m high", m.name);
            // Nothing right beside the summit is higher.
            let beside = (0..36).map(|i| (i as f64 * 10.0).to_radians().sin_cos());
            let higher = beside.map(|(s, c)| ground.at(x + 150.0 * s, y + 150.0 * c)).fold(f64::MIN, f64::max);
            assert!(higher < top, "{} has a higher point at {higher} m", m.name);
        }
    }

    #[test]
    fn every_route_ends_on_the_summit() {
        for (m, ground) in ALL.iter() {
            for (name, line) in lines(m, ground) {
                let top = line.along(line.length);
                let away = (top.x - m.summit[0]).hypot(top.y - m.summit[1]);
                assert!(away < 60.0, "{name} ends {away:.0} m from the summit");
            }
        }
    }

    /// The page says that 19 in 20 camps are within 90 m of their published height, and that the worst is 180 m off.
    #[test]
    fn camps_are_as_high_as_published() {
        let mut off: Vec<(f64, String)> = Vec::new();
        for (m, ground) in ALL.iter() {
            for (route, (name, line)) in m.routes.iter().zip(lines(m, ground)) {
                for camp in &route.camps {
                    let height = line.along(camp.along * line.length).h;
                    off.push(((height - camp.height).abs(), format!("{name}, {}", camp.name)));
                }
            }
        }
        off.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (worst, close) = (&off[off.len() - 1], off.iter().filter(|(away, _)| *away <= 90.0).count());
        assert!(worst.0 < 185.0, "{} is {:.0} m off", worst.1, worst.0);
        assert!(close * 20 >= off.len() * 19, "only {close} of {} camps are within 90 m", off.len());
    }

    #[test]
    fn camps_follow_each_other_up_the_line() {
        for (m, _) in ALL.iter() {
            for route in &m.routes {
                assert!(route.camps.windows(2).all(|w| w[0].along < w[1].along), "{} {}", m.name, route.name);
                assert!(!route.camps.is_empty() && !route.about.is_empty());
            }
        }
    }

    #[test]
    fn neighbours_on_a_mountain_have_their_own_colors_as_far_as_they_go() {
        // There are eight colours. A mountain with more routes than that uses some twice, but none three times.
        for (m, _) in ALL.iter() {
            for route in &m.routes {
                let same = m.routes.iter().filter(|r| r.color == route.color).count();
                assert!(same <= m.routes.len().div_ceil(8), "{} is used {same} times on {}", route.color.css(), m.name);
            }
        }
    }
}
