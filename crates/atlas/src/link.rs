//! Packs a drawn route into a few letters, so that a link can carry it. No server keeps anything.
//!
//! The name comes first, then the points as steps from one to the next. Small numbers take fewer letters: each letter
//! holds 5 bits, and a sixth bit says whether more follow.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// Changes if the format ever does, so that old links can still be read or refused.
const VERSION: i64 = 1;
/// Longer than any route on a mountain, in kilometres. Links come from strangers, and laying a line around the world on
/// the ground would keep a browser busy for a while.
const LONGEST: f64 = 300.0;

/// `line` is latitude and longitude in degrees. Keeps them to about a metre.
pub fn pack(name: &str, line: &[[f64; 2]]) -> String {
    let mut out = String::new();
    push(&mut out, VERSION);
    let name: Vec<char> = name.chars().take(60).collect();
    push(&mut out, name.len() as i64);
    name.iter().for_each(|&c| push(&mut out, c as i64));
    let mut last = [0, 0];
    for point in line {
        let here = point.map(|v| (v * 1e5).round() as i64);
        push(&mut out, here[0] - last[0]);
        push(&mut out, here[1] - last[1]);
        last = here;
    }
    out
}

/// The name and line, or `None` if the letters don't make sense.
pub fn unpack(text: &str) -> Option<(String, Vec<[f64; 2]>)> {
    let mut letters = text.bytes();
    if pull(&mut letters)? != VERSION {
        return None;
    }
    let length = pull(&mut letters).filter(|n| (0..=60).contains(n))?;
    let name = (0..length).map(|_| char::from_u32(pull(&mut letters)?.try_into().ok()?)).collect::<Option<String>>()?;
    let (mut line, mut last): (Vec<[f64; 2]>, _) = (Vec::new(), [0i64, 0]);
    let mut length = 0.0;
    while letters.len() > 0 {
        last = [last[0].checked_add(pull(&mut letters)?)?, last[1].checked_add(pull(&mut letters)?)?];
        let [lat, lon] = last.map(|v| v as f64 / 1e5);
        if let Some([a, b]) = line.last() {
            length += (lat - a).hypot((lon - b) * lat.to_radians().cos()) * 111.0;
        }
        if lat.abs() > 90.0 || lon.abs() > 180.0 || length > LONGEST {
            return None;
        }
        line.push([lat, lon]);
    }
    (line.len() > 1).then_some((name, line))
}

fn push(out: &mut String, number: i64) {
    // The sign moves to the lowest bit, so small negative numbers stay small.
    let mut left = ((number << 1) ^ (number >> 63)) as u64;
    loop {
        let more = if left > 31 { 32 } else { 0 };
        out.push(LETTERS[(left & 31 | more) as usize] as char);
        left >>= 5;
        if more == 0 {
            break;
        }
    }
}

fn pull(letters: &mut impl Iterator<Item = u8>) -> Option<i64> {
    let (mut number, mut shift) = (0u64, 0);
    loop {
        let letter = letters.next()?;
        let bits = LETTERS.iter().position(|&l| l == letter)? as u64;
        number |= (bits & 31) << shift;
        shift += 5;
        if bits < 32 {
            return Some((number >> 1) as i64 ^ -((number & 1) as i64));
        }
        if shift > 55 {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_survives_the_trip() {
        let line: Vec<_> = (0..200).map(|i| [35.8 + i as f64 * 0.0004, 76.5 - (i as f64 * 0.1).sin() * 0.01]).collect();
        let text = pack("نانگا & Česen 🏔", &line);
        assert!(text.bytes().all(|b| LETTERS.contains(&b)));
        assert!(text.len() < 200 * 6, "{} letters", text.len());
        let (name, back) = unpack(&text).unwrap();
        assert_eq!(name, "نانگا & Česen 🏔");
        assert_eq!(back.len(), 200);
        for (a, b) in line.iter().zip(&back) {
            assert!((a[0] - b[0]).abs() < 6e-6 && (a[1] - b[1]).abs() < 6e-6);
        }
    }

    #[test]
    fn southern_and_western_places() {
        let line = [[-32.6532, -70.0109], [-33.0, -70.01]];
        assert_eq!(unpack(&pack("", &line)).unwrap(), (String::new(), line.to_vec()));
    }

    #[test]
    fn broken_links_are_refused() {
        let good = pack("A", &[[1.0, 2.0], [1.1, 2.1]]);
        assert!(unpack(&good).is_some());
        assert!(unpack("").is_none());
        assert!(unpack("not a route!").is_none());
        assert!(unpack(&good[..good.len() - 1]).is_none());
        assert!(unpack(&good[..5]).is_none());
        assert!(unpack(&"_".repeat(5000)).is_none());
        assert!(unpack(&pack("A", &[[1.0, 2.0]])).is_none());
        assert!(unpack(&pack("A", &[[91.0, 2.0], [92.0, 2.0]])).is_none());
        assert!(unpack(&pack("Around the world", &[[0.0, -179.0], [0.0, 179.0]])).is_none());
        let zigzag: Vec<_> = (0..5000).map(|i| [35.8, 76.4 + (i % 2) as f64 * 0.2]).collect();
        assert!(unpack(&pack("Back and forth", &zigzag)).is_none());
    }
}
