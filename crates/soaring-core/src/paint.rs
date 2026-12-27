//! Cuts what roofs look like out of the aerial images.
//!
//! Each slope of a roof gets its own rectangle on a sheet, one sheet for a tile. Leaves above a roof, and whatever is
//! beside it, are replaced with what the image shows next to them.

use crate::models::Solid;
use std::collections::HashMap;
use std::ops::Range;

/// One slope of a roof, as the image shows it.
#[derive(Clone, Debug)]
pub struct Patch {
    /// Its corners on the image, as parts of the tile.
    pub corners: Vec<[f32; 2]>,
    /// What to multiply the light of the image with.
    pub gain: f32,
    /// Where the image shows something else, from 0 to 255.
    pub colour: [u8; 3],
    /// Its corners in the `Solid`, whose `cells` are places on the image too.
    pub points: Range<usize>,
}

/// The images of all roofs of a tile.
#[derive(Default)]
pub struct Sheet {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and 255, row by row.
    pub pixels: Vec<u8>,
}

/// Empty pixels around each rectangle, so that its neighbours don't show from afar.
const GAP: i32 = 2;
/// Larger roofs than this many pixels have one colour.
const LARGEST: i32 = 2048;
/// How much greener than red and blue a leaf is, as a part of all light. As in `tools/terrain/photos.py`.
const GREEN: f32 = 0.05;

fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn encoded(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let c = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round() as u8
}

struct Rectangle {
    patch: usize,
    /// First pixel on the image, and size.
    from: [i32; 2],
    size: [i32; 2],
    /// First pixel on the sheet.
    to: [i32; 2],
}

/// Makes the sheet of a tile, and changes the `cells` of its roofs to places on it, or to 0 where there is no image.
///
/// The tile has `across` times as many images of `size` pixels, and `image` gives the pixels of one, four bytes each,
/// from its column and row. Roofs may reach beyond the tile.
pub fn paint(
    solid: &mut Solid,
    across: i32,
    size: usize,
    mut image: impl FnMut([i32; 2]) -> Option<Vec<u8>>,
) -> Option<Sheet> {
    let patches = std::mem::take(&mut solid.patches);
    let scale = across as f32 * size as f32;
    let mut places = Vec::with_capacity(patches.len());
    for (patch, p) in patches.iter().enumerate() {
        let all = || p.corners.iter().chain(&solid.cells[p.points.clone()]);
        let low = [0, 1].map(|a| all().map(|c| c[a]).fold(f32::MAX, f32::min) * scale);
        let high = [0, 1].map(|a| all().map(|c| c[a]).fold(f32::MIN, f32::max) * scale);
        let from = low.map(|v| v.floor() as i32 - GAP);
        let size = [0, 1].map(|a| high[a].ceil() as i32 + GAP - from[a]);
        if p.corners.len() > 2 && size.iter().all(|s| (1..LARGEST).contains(s)) {
            places.push(Rectangle { patch, from, size, to: [0; 2] });
        } else {
            solid.cells[p.points.clone()].fill([0.0; 2]);
        }
    }
    if places.is_empty() {
        return None;
    }
    let (width, height) = arrange(&mut places);
    let mut pixels = vec![255; (width * height * 4) as usize];
    let mut images: HashMap<[i32; 2], Option<Vec<u8>>> = HashMap::new();
    let side = size as i32;
    for place in &places {
        let patch = &patches[place.patch];
        let light: Vec<u8> = (0..=255).map(|c| encoded(linear(c) * patch.gain)).collect();
        // Moss is no leaf.
        let mossy = is_leaf(patch.colour);
        let corners: Vec<[f32; 2]> = patch.corners.iter().map(|c| c.map(|v| v * scale)).collect();
        let [w, h] = place.size;
        let mut own: Vec<Option<[u8; 3]>> = vec![None; (w * h) as usize];
        for row in 0..h {
            let y = place.from[1] + row;
            for [start, end] in inside(&corners, y as f32 + 0.5) {
                // Half a pixel less on both sides: those of the edge show what is beside too.
                let first = (start.ceil() as i32).max(place.from[0]);
                let last = (end.floor() as i32).min(place.from[0] + w);
                for x in first..last {
                    let which = [x.div_euclid(side), y.div_euclid(side)];
                    let Some(image) = images.entry(which).or_insert_with(|| image(which)) else { continue };
                    let at = ((y.rem_euclid(side) * side + x.rem_euclid(side)) * 4) as usize;
                    let seen = [image[at], image[at + 1], image[at + 2]];
                    if mossy || !is_leaf(seen) {
                        own[(row * w + x - place.from[0]) as usize] = Some(seen.map(|c| light[c as usize]));
                    }
                }
            }
        }
        spread(&mut own, w, h);
        for row in 0..h {
            for col in 0..w {
                let c = own[(row * w + col) as usize].unwrap_or(patch.colour);
                let at = (((place.to[1] + row) * width + place.to[0] + col) * 4) as usize;
                pixels[at..at + 3].copy_from_slice(&c);
            }
        }
        for cell in &mut solid.cells[patch.points.clone()] {
            let on = [0, 1].map(|a| cell[a] * scale + (place.to[a] - place.from[a]) as f32);
            *cell = [on[0] / width as f32, on[1] / height as f32];
        }
    }
    Some(Sheet { width: width as usize, height: height as usize, pixels })
}

fn is_leaf(c: [u8; 3]) -> bool {
    let [r, g, b] = c.map(linear);
    2.0 * g - r - b > GREEN * (r + g + b)
}

/// Puts rectangles in rows, the tallest first, on a sheet that is about square.
fn arrange(places: &mut [Rectangle]) -> (i32, i32) {
    places.sort_by_key(|p| (std::cmp::Reverse(p.size[1]), p.patch));
    let area: i64 = places.iter().map(|p| p.size[0] as i64 * p.size[1] as i64).sum();
    let widest = places.iter().map(|p| p.size[0]).max().unwrap_or(1);
    let width = ((area as f64 * 1.05).sqrt().ceil() as i32).max(widest);
    let (mut x, mut y, mut tall) = (0, 0, 0);
    for p in places {
        if x + p.size[0] > width {
            (x, y, tall) = (0, y + tall, 0);
        }
        tall = tall.max(p.size[1]);
        p.to = [x, y];
        x += p.size[0];
    }
    (width, y + tall)
}

/// Where a row is inside a shape: from and to, several times for hollow ones.
fn inside(corners: &[[f32; 2]], y: f32) -> Vec<[f32; 2]> {
    let mut met: Vec<f32> = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .filter(|(a, b)| (a[1] > y) != (b[1] > y))
        .map(|(a, b)| a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]))
        .collect();
    met.sort_by(f32::total_cmp);
    met.as_chunks().0.to_vec()
}

/// Gives empty pixels the mean of their neighbours, a few times: enough for the gap and for a bough.
fn spread(own: &mut [Option<[u8; 3]>], w: i32, h: i32) {
    for _ in 0..2 * GAP + 4 {
        let before = own.to_vec();
        for y in 0..h {
            for x in 0..w {
                let at = (y * w + x) as usize;
                if before[at].is_some() {
                    continue;
                }
                let (mut sum, mut count) = ([0u32; 3], 0);
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (i, j) = (x + dx, y + dy);
                    if (0..w).contains(&i)
                        && (0..h).contains(&j)
                        && let Some(c) = before[(j * w + i) as usize]
                    {
                        count += 1;
                        (0..3).for_each(|k| sum[k] += c[k] as u32);
                    }
                }
                if count > 0 {
                    own[at] = Some(sum.map(|s| (s / count) as u8));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 3] = [150, 90, 80];
    const LEAF: [u8; 3] = [40, 90, 30];

    /// A tile of two by two images of 64 pixels: grey street, a red roof, and a tree over a part of it.
    fn picture(which: [i32; 2]) -> Option<Vec<u8>> {
        let mut pixels = Vec::new();
        for y in 0..64 {
            for x in 0..64 {
                let (x, y) = (which[0] * 64 + x, which[1] * 64 + y);
                let roof = (40..90).contains(&x) && (50..80).contains(&y);
                let c = if x > 80 && y > 70 {
                    LEAF
                } else if roof {
                    RED
                } else {
                    [120; 3]
                };
                pixels.extend([c[0], c[1], c[2], 255]);
            }
        }
        (0..2).contains(&which[0]).then_some(pixels)
    }

    fn solid(corners: [[f32; 2]; 4], gain: f32) -> Solid {
        let corners = corners.map(|c| c.map(|v| v / 128.0));
        let mut solid = Solid { cells: vec![[7.0; 2]], ..Default::default() };
        solid.cells.extend(corners);
        solid.patches = vec![Patch { corners: corners.to_vec(), gain, colour: RED, points: 1..5 }];
        solid
    }

    #[test]
    fn roofs_have_no_street_and_no_leaves() {
        let mut s = solid([[40.0, 50.0], [90.0, 50.0], [90.0, 80.0], [40.0, 80.0]], 1.0);
        let sheet = paint(&mut s, 2, 64, picture).unwrap();
        assert_eq!((sheet.width, sheet.height, sheet.pixels.len()), (54, 34, 54 * 34 * 4));
        assert!(sheet.pixels.as_chunks::<4>().0.iter().all(|c| c[..3] == RED));
        // Walls keep theirs.
        assert_eq!(s.cells[0], [7.0; 2]);
        assert_eq!(s.cells[1], [2.0 / 54.0, 2.0 / 34.0]);
        assert_eq!(s.cells[3], [52.0 / 54.0, 32.0 / 34.0]);
    }

    #[test]
    fn the_sunshine_of_that_day_is_taken_away() {
        let mut s = solid([[42.0, 52.0], [60.0, 52.0], [60.0, 60.0], [42.0, 60.0]], 2.0);
        let sheet = paint(&mut s, 2, 64, picture).unwrap();
        let (twice, half) = (linear(sheet.pixels[0]), linear(RED[0]));
        assert!((twice / half - 2.0).abs() < 0.03, "{twice} {half}");
    }

    #[test]
    fn a_roof_that_no_image_shows_has_one_colour() {
        let mut s = solid([[-60.0, 50.0], [-20.0, 50.0], [-20.0, 80.0], [-60.0, 80.0]], 1.0);
        let sheet = paint(&mut s, 2, 64, picture).unwrap();
        assert!(sheet.pixels.as_chunks::<4>().0.iter().all(|c| c[..3] == RED));
        // One that is too large has no place on the sheet.
        let mut s = solid([[0.0, 0.0], [9000.0, 0.0], [9000.0, 9.0], [0.0, 9.0]], 1.0);
        assert!(paint(&mut s, 2, 64, picture).is_none());
        assert_eq!(s.cells[1..], [[0.0; 2]; 4]);
    }

    #[test]
    fn rectangles_do_not_cover_each_other() {
        let sizes = [[30, 9], [12, 40], [7, 7], [55, 20], [20, 20], [9, 41], [33, 5]];
        let mut places: Vec<_> = (0..70)
            .map(|patch| Rectangle { patch, from: [0; 2], size: sizes[patch % 7], to: [0; 2] })
            .collect();
        let (width, height) = arrange(&mut places);
        let mut used = vec![false; (width * height) as usize];
        for p in &places {
            for y in p.to[1]..p.to[1] + p.size[1] {
                for x in p.to[0]..p.to[0] + p.size[0] {
                    assert!(!std::mem::replace(&mut used[(y * width + x) as usize], true));
                }
            }
        }
        assert!(used.iter().filter(|u| **u).count() * 10 > used.len() * 7, "{width} x {height}");
    }
}
