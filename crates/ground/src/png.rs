//! Reads heights out of a picture: a square PNG with 16 bits of grey.
//!
//! This is done by hand because a browser only gives back the upper 8 bits of a picture, and some add noise.

use std::fmt;

/// A square of grey levels, row by row from the top.
pub struct Greys {
    pub size: usize,
    pub levels: Vec<u16>,
}

#[derive(Debug, PartialEq)]
pub struct BadPicture(&'static str);

impl fmt::Display for BadPicture {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "the terrain picture {}", self.0)
    }
}

impl std::error::Error for BadPicture {}

pub fn read_png(file: &[u8]) -> Result<Greys, BadPicture> {
    let mut rest = file.strip_prefix(b"\x89PNG\r\n\x1a\n").ok_or(BadPicture("isn't a PNG"))?;
    let (mut size, mut packed) = (0, Vec::new());
    // A PNG is a row of chunks: length, name, contents, checksum.
    while let Some((head, after)) = rest.split_at_checked(8) {
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let (contents, after) = after.split_at_checked(length).ok_or(BadPicture("stops halfway"))?;
        match &head[4..] {
            b"IHDR" => size = square(contents)?,
            b"IDAT" => packed.extend_from_slice(contents),
            b"IEND" => break,
            _ => {}
        }
        rest = after.get(4..).unwrap_or(&[]);
    }
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&packed).map_err(|_| BadPicture("is damaged"))?;
    if size == 0 || raw.len() < size * (size * 2 + 1) {
        return Err(BadPicture("stops halfway"));
    }
    Ok(Greys { size, levels: unfilter(&raw, size) })
}

/// The width of the picture, if it's the one kind that the terrain uses.
fn square(header: &[u8]) -> Result<usize, BadPicture> {
    let &[a, b, c, d, e, f, g, h, depth, color, _, _, interlaced] = header else {
        return Err(BadPicture("has an odd header"));
    };
    let (width, height) = (u32::from_be_bytes([a, b, c, d]), u32::from_be_bytes([e, f, g, h]));
    if width != height || width > 8192 {
        return Err(BadPicture("isn't a square"));
    }
    if (depth, color, interlaced) != (16, 0, 0) {
        return Err(BadPicture("doesn't have 16 bits of plain grey"));
    }
    Ok(width as usize)
}

/// Undoes the filter that each row was packed with. A byte is stored as its difference from its neighbours: the one
/// before it (`left`), above it (`up`), or both.
fn unfilter(raw: &[u8], size: usize) -> Vec<u16> {
    let width = size * 2;
    let (mut above, mut row) = (vec![0u8; width], vec![0u8; width]);
    let mut levels = Vec::with_capacity(size * size);
    for packed in raw.chunks_exact(width + 1).take(size) {
        let (filter, packed) = (packed[0], &packed[1..]);
        for i in 0..width {
            let (left, corner) = if i > 1 { (row[i - 2], above[i - 2]) } else { (0, 0) };
            let up = above[i];
            let guess = match filter {
                1 => left,
                2 => up,
                3 => ((left as u16 + up as u16) / 2) as u8,
                4 => paeth(left, up, corner),
                _ => 0,
            };
            row[i] = packed[i].wrapping_add(guess);
        }
        levels.extend(row.as_chunks().0.iter().map(|&pair| u16::from_be_bytes(pair)));
        std::mem::swap(&mut above, &mut row);
    }
    levels
}

/// Whichever neighbour is closest to `left + up - corner`.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let target = left as i16 + up as i16 - corner as i16;
    let away = |v: u8| (target - v as i16).abs();
    if away(left) <= away(up) && away(left) <= away(corner) {
        left
    } else if away(up) <= away(corner) {
        up
    } else {
        corner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Packs rows that are already filtered into a PNG. The reader ignores checksums.
    fn png(size: u32, rows: &[u8]) -> Vec<u8> {
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |name: &[u8], contents: &[u8]| {
            file.extend((contents.len() as u32).to_be_bytes());
            file.extend(name);
            file.extend(contents);
            file.extend([0; 4]);
        };
        let header = [&size.to_be_bytes()[..], &size.to_be_bytes()[..], &[16, 0, 0, 0, 0]].concat();
        chunk(b"IHDR", &header);
        // Contents may be split over several chunks.
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(rows, 6);
        let (a, b) = packed.split_at(packed.len() / 2);
        chunk(b"IDAT", a);
        chunk(b"IDAT", b);
        chunk(b"IEND", b"");
        file
    }

    #[test]
    fn every_filter_is_undone() {
        // The same three rows of 100, 1000 and 60000, each stored with a different filter.
        let level = |v: u16| v.to_be_bytes();
        let ([a, b], [c, d], [e, f]) = (level(100), level(1000), level(60000));
        let less = |v: u8, w: u8| v.wrapping_sub(w);
        let plain = [0, a, b, c, d, e, f];
        let from_left = [1, a, b, less(c, a), less(d, b), less(e, c), less(f, d)];
        let from_above = [2, 0, 0, 0, 0, 0, 0];
        assert_eq!(
            read_png(&png(3, &[plain, from_left, from_above].concat())).unwrap().levels,
            [100, 1000, 60000].repeat(3)
        );

        let half = |v: u8, w: u8| ((v as u16 + w as u16) / 2) as u8;
        let from_both = [
            3,
            less(a, a / 2),
            less(b, b / 2),
            less(c, half(a, c)),
            less(d, half(b, d)),
            less(e, half(c, e)),
            less(f, half(d, f)),
        ];
        let nearest = [
            4,
            0,
            0,
            less(c, paeth(a, c, a)),
            less(d, paeth(b, d, b)),
            less(e, paeth(c, e, c)),
            less(f, paeth(d, f, d)),
        ];
        assert_eq!(
            read_png(&png(3, &[plain, from_both, nearest].concat())).unwrap().levels,
            [100, 1000, 60000].repeat(3)
        );
    }

    #[test]
    fn broken_pictures_are_refused() {
        let good = png(2, &[0, 0, 1, 0, 2, 0, 0, 3, 0, 4]);
        assert_eq!(read_png(&good).unwrap().levels, [1, 2, 3, 4]);
        assert!(read_png(b"GIF89a").is_err());
        assert!(read_png(&good[..40]).is_err());
        assert!(read_png(&png(3, &[0, 0, 1])).is_err());
        assert!(read_png(&[]).is_err());
    }
}
