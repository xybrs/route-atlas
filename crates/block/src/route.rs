//! A route laid on the mountain, ready to be drawn.

use crate::saved::Saved;
use atlas::{Color, Mountain};
use ground::{Ground, Line, Place};
use std::sync::Arc;

pub type Id = Arc<str>;

/// The name of the line that is being drawn. No route can have it.
pub const DRAFT: &str = "/draft";

#[derive(Debug, PartialEq)]
pub struct Route {
    pub id: Id,
    /// What its round badge says: a number, or a letter for a visitor's own.
    pub badge: String,
    pub name: String,
    pub color: Color,
    pub line: Line,
    pub camps: Vec<Stop>,
    /// The compass side that shows it best.
    pub facing: f64,
    /// Places along the line where its badge stands clear of other routes, best first.
    pub spots: Vec<Place>,
    pub kind: Kind,
}

#[derive(Debug, PartialEq)]
pub enum Kind {
    Known(atlas::Route),
    /// The visitor drew it.
    Own(Saved),
    /// It came with a link and isn't saved here.
    Shared(Saved),
}

/// A camp or landmark, in metres along the line.
#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub name: String,
    pub height: f64,
    pub s: f64,
}

impl Route {
    pub fn known(&self) -> Option<&atlas::Route> {
        if let Kind::Known(known) = &self.kind { Some(known) } else { None }
    }

    pub fn drawn(&self) -> Option<&Saved> {
        if let Kind::Own(saved) | Kind::Shared(saved) = &self.kind { Some(saved) } else { None }
    }

    /// The year or the time it takes, for the right side of a list. Neither is there for a drawn route.
    pub fn when(&self) -> Option<String> {
        let known = self.known()?;
        let year = known.first.as_ref().and_then(|first| first.year()).map(|year| year.to_string());
        year.or_else(|| known.takes.clone())
    }
}

/// The routes that the atlas knows on a mountain.
pub fn known(mountain: &Mountain, ground: &Ground) -> Vec<Route> {
    let mut routes: Vec<Route> = mountain
        .routes
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let points: Vec<_> = r.line.iter().map(|p| p.map(f64::from)).collect();
            let line = Line::lay(ground, &points);
            let stop = |c: &atlas::Camp| Stop { name: c.name.clone(), height: c.height, s: c.along * line.length };
            Route {
                id: r.id.as_str().into(),
                badge: (i + 1).to_string(),
                name: r.name.clone(),
                color: r.color,
                camps: r.camps.iter().map(stop).collect(),
                facing: r.facing,
                spots: Vec::new(),
                kind: Kind::Known(atlas::Route { line: Vec::new(), ..r.clone() }),
                line,
            }
        })
        .collect();
    let spots: Vec<_> = (0..routes.len())
        .map(|i| {
            let others = routes.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, r)| &r.line);
            clear_spots(&routes[i].line, others, mountain.near.km)
        })
        .collect();
    routes.iter_mut().zip(spots).for_each(|(route, spots)| route.spots = spots);
    routes
}

/// A route that somebody drew. `i` counts them, for the letter on its badge.
pub fn drawn(
    saved: Saved,
    shared: bool,
    i: usize,
    mountain: &Mountain,
    ground: &Ground,
    known: &[Arc<Route>],
) -> Route {
    let points: Vec<_> = saved.line.iter().map(|&p| mountain.origin.local(p)).collect();
    let line = Line::lay(ground, &points);
    let (low, top) = (line.along(0.0), line.along(line.length));
    Route {
        id: saved.id.as_str().into(),
        badge: char::from(b'A' + (i % 26) as u8).to_string(),
        name: saved.name.clone(),
        color: Color::Ink,
        camps: Vec::new(),
        facing: ground.lie((low.x + top.x) / 2.0, (low.y + top.y) / 2.0).faces,
        spots: clear_spots(&line, known.iter().map(|r| &r.line), mountain.near.km),
        kind: if shared { Kind::Shared(saved) } else { Kind::Own(saved) },
        line,
    }
}

/// Places near the middle of a line that keep away from the others.
fn clear_spots<'a>(line: &Line, others: impl Iterator<Item = &'a Line> + Clone, km: f64) -> Vec<Place> {
    let enough = km * 40.0;
    let spots: Vec<(f64, Place)> = (0..21)
        .map(|i| 0.14 + i as f64 * 0.037)
        .map(|part| {
            let p = line.along(part * line.length);
            let away = |q: Place| ((q.x - p.x).powi(2) + (q.y - p.y).powi(2) + (q.h - p.h).powi(2)).sqrt();
            let points = others.clone().flat_map(|l| (0..l.s.len()).step_by(6).map(|i| away(l.place(i))));
            (points.fold(enough, f64::min) / enough - (part - 0.52).abs() * 0.55, p)
        })
        .collect();
    let worse: Vec<f64> = spots.iter().map(|(good, _)| -good).collect();
    ground::order(&worse).into_iter().take(9).map(|i| spots[i].1).collect()
}
