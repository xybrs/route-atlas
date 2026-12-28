//! A route while someone is drawing it.

use ground::{Ground, Line, Way};

/// Points, and the legs between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub points: Vec<[f64; 2]>,
    /// Always one fewer than the points, or none.
    pub legs: Vec<Leg>,
    /// How to draw the next leg.
    pub way: Way,
    pub name: String,
    /// The saved route that this is a new version of.
    pub editing: Option<String>,
    /// The point that was touched last.
    pub picked: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub kind: Kind,
    pub line: Vec<[f64; 2]>,
}

/// Where a leg came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Found(Way),
    /// From a file or an older version. It stays as it is.
    Track,
}

impl Default for Draft {
    fn default() -> Self {
        Self { points: Vec::new(), legs: Vec::new(), way: Way::Easy, name: String::new(), editing: None, picked: None }
    }
}

impl Draft {
    /// Starts from a finished line.
    pub fn track(name: String, line: Vec<[f64; 2]>) -> Self {
        let points = vec![line[0], line[line.len() - 1]];
        Self { points, legs: vec![Leg { kind: Kind::Track, line }], name, ..Self::default() }
    }

    /// Starts from points and the ways between them.
    pub fn found(name: String, points: Vec<[f64; 2]>, ways: &[Way], ground: &Ground) -> Self {
        let legs = points.windows(2).zip(ways).map(|(p, &way)| Leg::find(ground, p[0], p[1], way)).collect();
        Self { points, legs, way: ways.last().copied().unwrap_or(Way::Easy), name, ..Self::default() }
    }

    pub fn add(&mut self, ground: &Ground, point: [f64; 2]) {
        if let Some(&last) = self.points.last() {
            self.legs.push(Leg::find(ground, last, point, self.way));
        }
        self.points.push(point);
        self.picked = None;
    }

    /// Moves a point. While a finger is still on it, `quick` draws the legs next to it straight.
    pub fn shift(&mut self, ground: &Ground, i: usize, to: [f64; 2], quick: bool) {
        self.points[i] = to;
        self.picked = Some(i);
        self.renew(ground, i.wrapping_sub(1), quick);
        self.renew(ground, i, quick);
    }

    fn renew(&mut self, ground: &Ground, leg: usize, quick: bool) {
        let Some(Leg { kind: Kind::Found(way), line }) = self.legs.get_mut(leg) else { return };
        let (from, to) = (self.points[leg], self.points[leg + 1]);
        *line = ground.path(from, to, if quick { Way::Straight } else { *way });
    }

    /// A point at either end of a track can't move without breaking it.
    pub fn fixed(&self, i: usize) -> bool {
        let track = |leg: usize| self.legs.get(leg).is_some_and(|l| l.kind == Kind::Track);
        track(i) || i > 0 && track(i - 1)
    }

    /// Takes back the last point, or the whole of a track.
    pub fn undo(&mut self) {
        self.points.pop();
        if self.legs.pop().is_some_and(|leg| leg.kind == Kind::Track) {
            self.points.pop();
        }
        self.picked = None;
    }

    /// Takes a point out and joins its neighbours.
    pub fn remove(&mut self, ground: &Ground, i: usize) {
        if i >= self.points.len() || self.fixed(i) {
            return;
        }
        self.points.remove(i);
        if i < self.legs.len() {
            self.legs.remove(i);
        } else {
            self.legs.pop();
        }
        if i > 0 {
            self.renew(ground, i - 1, false);
        }
        self.picked = None;
    }

    /// All legs in one line.
    pub fn line(&self) -> Vec<[f64; 2]> {
        let mut line = Vec::new();
        for leg in &self.legs {
            // Each leg starts where the last one ended.
            line.extend(leg.line.iter().skip(!line.is_empty() as usize));
        }
        line
    }

    pub fn lay(&self, ground: &Ground) -> Option<Line> {
        Some(self.line()).filter(|line| line.len() > 1).map(|line| Line::lay(ground, &line))
    }
}

impl Leg {
    fn find(ground: &Ground, from: [f64; 2], to: [f64; 2], way: Way) -> Self {
        Self { kind: Kind::Found(way), line: ground.path(from, to, way) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ground::Grid;

    fn ground() -> Ground {
        let grid = |km: f64, n: usize| Grid {
            n,
            half: km * 500.0,
            step: km * 1000.0 / (n - 1) as f64,
            heights: vec![1000.0; n * n],
        };
        Ground::new(grid(4.0, 101), grid(12.0, 61))
    }

    fn drawn(points: &[[f64; 2]]) -> (Ground, Draft) {
        let (ground, mut draft) = (ground(), Draft::default());
        points.iter().for_each(|&p| draft.add(&ground, p));
        (ground, draft)
    }

    const POINTS: [[f64; 2]; 3] = [[0.0, 0.0], [500.0, 0.0], [500.0, 500.0]];

    fn whole(draft: &Draft) {
        assert_eq!(draft.legs.len(), draft.points.len().saturating_sub(1));
        for (i, leg) in draft.legs.iter().enumerate() {
            assert_eq!((leg.line[0], leg.line[leg.line.len() - 1]), (draft.points[i], draft.points[i + 1]));
        }
    }

    #[test]
    fn adding_and_taking_back() {
        let (ground, mut draft) = drawn(&POINTS);
        whole(&draft);
        let line = draft.lay(&ground).unwrap();
        assert!((line.length - 1000.0).abs() < 60.0, "{}", line.length);
        draft.undo();
        whole(&draft);
        draft.undo();
        assert!(draft.lay(&ground).is_none());
        draft.undo();
        draft.undo();
        assert!(draft.points.is_empty());
    }

    #[test]
    fn moving_and_removing_points_keeps_the_line_whole() {
        for i in 0..3 {
            let (ground, mut draft) = drawn(&POINTS);
            draft.shift(&ground, i, [250.0, 250.0], true);
            whole(&draft);
            draft.shift(&ground, i, [-250.0, 250.0], false);
            whole(&draft);
            draft.remove(&ground, i);
            assert_eq!(draft.points.len(), 2);
            whole(&draft);
        }
    }

    #[test]
    fn a_track_stays_as_it_is() {
        let ground = ground();
        let mut draft = Draft::track("From a file".into(), vec![[0.0, 0.0], [10.0, 90.0], [100.0, 100.0]]);
        whole(&draft);
        assert!(draft.fixed(0) && draft.fixed(1));
        draft.add(&ground, [400.0, 100.0]);
        whole(&draft);
        assert!(draft.fixed(1) && !draft.fixed(2));
        draft.remove(&ground, 1);
        assert_eq!(draft.points.len(), 3);
        draft.undo();
        draft.undo();
        assert!(draft.points.is_empty() && draft.legs.is_empty());
    }
}
