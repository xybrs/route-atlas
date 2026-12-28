//! GPX, the format that watches, phones and maps use for tracks.

use roxmltree::{Document, Node};
use std::fmt::Write;

/// What the atlas reads from a file: a name, if there is one, and points of latitude and longitude.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub points: Vec<[f64; 2]>,
}

/// `None` if this isn't a GPX file at all. The points can still be missing.
pub fn read(text: &str) -> Option<Track> {
    let document = Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    let gpx = Some(document.root_element()).filter(|e| e.tag_name().name() == "gpx")?;
    let points = |tag: &str| -> Vec<[f64; 2]> {
        let number = |n: &Node, name: &str| n.attribute(name)?.trim().parse::<f64>().ok();
        gpx.descendants()
            .filter(|n| n.tag_name().name() == tag)
            .filter_map(|n| Some([number(&n, "lat")?, number(&n, "lon")?]))
            .filter(|[lat, lon]| lat.abs() <= 90.0 && lon.abs() <= 180.0)
            .collect()
    };
    // A recorded track is best, then a planned route, then loose points.
    let points = ["trkpt", "rtept", "wpt"].iter().map(|tag| points(tag)).find(|p| p.len() > 1).unwrap_or_default();
    let named = |parent: &str| {
        gpx.descendants()
            .find(|n| n.tag_name().name() == "name" && n.parent().is_some_and(|p| p.tag_name().name() == parent))
            .and_then(|n| n.text())
    };
    let name = named("trk").or_else(|| named("rte")).or_else(|| named("metadata")).unwrap_or_default();
    Some(Track { name: name.trim().chars().take(60).collect(), points })
}

/// Writes a track. Each point is latitude, longitude and height.
pub fn write(name: &str, points: impl Iterator<Item = [f64; 3]>) -> String {
    let name = name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <gpx version=\"1.1\" creator=\"Mountain route atlas\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n\
         <metadata><name>{name}</name><desc>Drawn on a terrain model for planning. Not for navigation.</desc></metadata>\n\
         <trk><name>{name}</name><trkseg>\n"
    );
    for [lat, lon, height] in points {
        let _ = writeln!(out, "<trkpt lat=\"{lat:.6}\" lon=\"{lon:.6}\"><ele>{height:.0}</ele></trkpt>");
    }
    out + "</trkseg></trk>\n</gpx>\n"
}

/// A name for the file, in letters that every system takes.
pub fn file_name(route: &str) -> String {
    let plain: String = route.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let words = plain.to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
    format!("{}.gpx", if words.is_empty() { "route" } else { &words })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_survives_writing_and_reading() {
        let points = [[35.8812345, 76.5135, 8611.4], [35.88, 76.51, 8000.0]];
        let text = write("Up & <over>", points.into_iter());
        assert!(text.contains("lat=\"35.881234\"") || text.contains("lat=\"35.881235\""));
        assert!(text.contains("<ele>8611</ele>"));
        let track = read(&text).unwrap();
        assert_eq!(track.name, "Up & <over>");
        assert_eq!(track.points.len(), 2);
        assert!((track.points[1][0] - 35.88).abs() < 1e-9);
    }

    #[test]
    fn files_from_elsewhere() {
        // A planned route, a prefix on every tag, single quotes, and a point that can't exist.
        let text = "\u{feff}<?xml version='1.0'?><g:gpx xmlns:g='http://www.topografix.com/GPX/1/1'><g:wpt lat='1' \
                    lon='1'><g:name>Hut</g:name></g:wpt><g:rte><g:name> To the hut </g:name><g:rtept lat='1' lon='2'/>\
                    <g:rtept lat='95' lon='2'/><g:rtept lat='1.5' lon='2.5'/></g:rte></g:gpx>";
        let track = read(text).unwrap();
        assert_eq!(track.name, "To the hut");
        assert_eq!(track.points, [[1.0, 2.0], [1.5, 2.5]]);
    }

    #[test]
    fn other_files_are_refused() {
        assert_eq!(read("hello"), None);
        assert_eq!(read("<kml/>"), None);
        assert_eq!(read(""), None);
        assert_eq!(read("<gpx version='1.1'/>").unwrap().points.len(), 0);
    }

    #[test]
    fn file_names() {
        assert_eq!(file_name("My route 2"), "my-route-2.gpx");
        assert_eq!(file_name("Up: the / North \"side\""), "up-the-north-side.gpx");
        assert_eq!(file_name("..."), "route.gpx");
    }
}
