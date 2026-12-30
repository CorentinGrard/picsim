//! What no survey shows: windsocks, runways, masts and small power lines, from OpenStreetMap, as written by
//! `tools/terrain/landmarks.py`.

use crate::geo::{EQUATOR, Geodetic, TileId, square};
use crate::ground::{ASPHALT, Runway, SHORT_GRASS};
use crate::scenery::{Cable, Pylon, SCENERY_ZOOM, Scenery, Tall, Tower};
use std::collections::HashMap;

/// Poles of small lines and the gap between their cables, metres. Estimated: poles of 12 m, a tenth of it plus
/// half a metre in the ground.
const POLE: f32 = 10.5;
const GAP: f64 = 0.8;
/// Poles are never further apart than this, metres: more are added where a map only shows the bends.
const SPAN: f64 = 100.0;
/// Anything beyond these is a mistake: distance between two bends of a line, length of a runway and its width, and
/// height of what stands alone, metres.
const STRETCH: f64 = 5000.0;
const RUNWAY: (f64, f64) = (50.0, 6000.0);
const WIDE: (f64, f64) = (3.0, 300.0);
const TALLEST: f64 = 500.0;

#[derive(Default)]
pub struct Landmarks {
    pub windsocks: Vec<Geodetic>,
    pub runways: Vec<(String, Runway)>,
    tiles: HashMap<TileId, Scenery>,
}

impl Landmarks {
    /// One thing a line: what it is, then its numbers. Lines that make no sense are left out.
    pub fn parse(text: &str) -> Self {
        let mut all = Self::default();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let mut words = line.split(',');
            let what = words.next().unwrap_or_default();
            let words: Vec<&str> = words.collect();
            let numbers =
                |from: usize| -> Vec<f64> { words.iter().skip(from).map_while(|w| w.parse().ok()).collect() };
            // The map has no poles.
            let place = |v: &[f64; 2]| {
                (v[0].abs() < 85.0 && v[1].abs() <= 180.0).then(|| Geodetic::from_degrees(v[0], v[1], 0.0))
            };
            let apart = |a: &Geodetic, b: &Geodetic| a.to_ecef().distance(b.to_ecef());
            let tall = |kind: Tall| (kind, numbers(0));
            let (kind, v) = match what {
                "windsock" => {
                    all.windsocks.extend(numbers(0).as_chunks().0.iter().take(1).filter_map(place));
                    continue;
                }
                "runway" => {
                    if let [width, a, b, c, d] = numbers(2)[..]
                        && (WIDE.0..WIDE.1).contains(&width)
                        && let [Some(from), Some(to)] = [place(&[a, b]), place(&[c, d])]
                        && (RUNWAY.0..RUNWAY.1).contains(&apart(&from, &to))
                    {
                        let surface = if words[1] == "asphalt" { ASPHALT } else { SHORT_GRASS };
                        let ends = [from, to];
                        all.runways.push((words[0].to_string(), Runway { ends, width, surface }));
                    }
                    continue;
                }
                "line" => {
                    let path: Option<Vec<Geodetic>> = numbers(0).as_chunks().0.iter().map(place).collect();
                    let path = path.unwrap_or_default();
                    if path.windows(2).all(|w| apart(&w[0], &w[1]) < STRETCH) {
                        all.string(&path);
                    }
                    continue;
                }
                "mast" => tall(Tall::Mast),
                "water_tower" => tall(Tall::WaterTower),
                "chimney" => tall(Tall::Chimney),
                "windmill" => tall(Tall::Windmill),
                "turbine" => tall(Tall::Turbine),
                _ => continue,
            };
            if let [height, lat, lon] = v[..]
                && height > 0.0
                && height < TALLEST
                && let Some(g) = place(&[lat, lon])
            {
                let (id, at) = tile(square(g.lat, g.lon));
                all.tiles.entry(id).or_default().towers.push(Tower { at, height: height as f32, kind });
            }
        }
        all
    }

    /// Hangs cables along a path, on a pole at each point.
    fn string(&mut self, path: &[Geodetic]) {
        let mut poles: Vec<(f64, f64)> = Vec::new();
        let Some(first) = path.first() else { return };
        // Metres in the whole earth's square.
        let metre = 1.0 / (EQUATOR * first.lat.cos());
        for point in path {
            let to = square(point.lat, point.lon);
            if let Some(&from) = poles.last() {
                let length = (to.0 - from.0).hypot(to.1 - from.1) / metre;
                let more = (length / SPAN).ceil().max(1.0);
                for i in 1..more as usize {
                    let t = i as f64 / more;
                    poles.push((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
                }
            }
            poles.push(to);
        }
        for (i, &at) in poles.iter().enumerate() {
            // Its arm points across the way from the pole before to the one after.
            let (a, b) = (poles[i.saturating_sub(1)], poles[(i + 1).min(poles.len() - 1)]);
            let heading = (b.0 - a.0).atan2(a.1 - b.1) as f32;
            let (id, at) = tile(at);
            self.tiles.entry(id).or_default().pylons.push(Pylon { at, height: POLE, heading });
        }
        for w in poles.windows(2) {
            let ([a, b], along) = ([w[0], w[1]], (w[1].0 - w[0].0, w[1].1 - w[0].1));
            let length = along.0.hypot(along.1).max(1e-12);
            let side = (-along.1 / length * GAP * metre, along.0 / length * GAP * metre);
            let (id, _) = tile(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
            for k in [-1.0, 0.0, 1.0] {
                let ends = [a, b].map(|p| within(id, (p.0 + side.0 * k, p.1 + side.1 * k)));
                self.tiles.entry(id).or_default().cables.push(Cable { ends, heights: [POLE; 2] });
            }
        }
    }

    /// Whether any of them stands in a tile.
    pub fn are_in(&self, id: TileId) -> bool {
        self.tiles.contains_key(&id)
    }

    /// Adds what stands in a tile to what the survey found there.
    pub fn add_to(&self, id: TileId, scenery: &mut Scenery) {
        let Some(more) = self.tiles.get(&id) else { return };
        // The survey takes a water tower for a tree.
        let metres = id.width();
        scenery.trees.retain(|tree| {
            more.towers.iter().all(|t| {
                let apart = (tree.at[0] - t.at[0]).hypot(tree.at[1] - t.at[1]) as f64 * metres;
                apart > t.kind.radius() + 3.0
            })
        });
        scenery.cables.extend_from_slice(&more.cables);
        scenery.pylons.extend_from_slice(&more.pylons);
        scenery.towers.extend_from_slice(&more.towers);
    }
}

/// Part of a tile where a point of the whole earth's square is. May lie outside.
fn within(id: TileId, (x, y): (f64, f64)) -> [f32; 2] {
    let n = (1u64 << SCENERY_ZOOM) as f64;
    [(x * n - id.x as f64) as f32, (y * n - id.y as f64) as f32]
}

fn tile(at: (f64, f64)) -> (TileId, [f32; 2]) {
    let n = (1u64 << SCENERY_ZOOM) as f64;
    let id = TileId::new(SCENERY_ZOOM, (at.0 * n) as u32, (at.1 * n) as u32);
    (id, within(id, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_tool_writes() {
        let all = Landmarks::parse(
            "# credits\nwindsock,43.7986712,3.7819603\nmast,45,43.8,3.78\nnonsense,1\nmast,high,43.8,3.78\n\
             runway,Campagne 12/30,grass,20,43.7923453,4.0376538,43.7934817,4.0346999\n",
        );
        assert_eq!((all.windsocks.len(), all.runways.len(), all.tiles.len()), (1, 1, 1));
        let (name, runway) = &all.runways[0];
        assert_eq!((name.as_str(), runway.width), ("Campagne 12/30", 20.0));
        let id = TileId::containing(SCENERY_ZOOM, 43.8f64.to_radians(), 3.78f64.to_radians());
        let mut scenery = Scenery::default();
        all.add_to(id, &mut scenery);
        assert_eq!((scenery.towers[0].height, scenery.towers[0].kind), (45.0, Tall::Mast));
    }

    #[test]
    fn small_lines_hang_between_poles() {
        // 556 m northwards: six spans.
        let all = Landmarks::parse("line,43.8,3.78,43.805,3.78");
        let of = |f: &dyn Fn(&Scenery) -> usize| all.tiles.values().map(f).sum::<usize>();
        assert_eq!((of(&|s| s.pylons.len()), of(&|s| s.cables.len())), (7, 18));
        for (id, s) in &all.tiles {
            for c in &s.cables {
                let [a, b] = c.ends;
                let length = (a[0] - b[0]).hypot(a[1] - b[1]) as f64 * id.width();
                assert!((length - 92.6).abs() < 1.0, "{length}");
            }
            assert!(s.pylons.iter().all(|p| p.heading.abs() < 1e-3));
        }
    }
}
