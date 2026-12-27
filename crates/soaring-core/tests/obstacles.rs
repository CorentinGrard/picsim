//! Trees, buildings and power lines stop a glider that touches them, and nothing else does.

use glam::DVec3;
use soaring_core::air::StillAir;
use soaring_core::flight::{Flight, STEP};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::ground::{Ground, SHORT_GRASS, Surface};
use soaring_core::scenery::{Obstacle, Shape};

const FIELD: f64 = 180.0;

fn start() -> Geodetic {
    Geodetic::from_degrees(43.8008, 3.7825, FIELD)
}

/// A flat meadow with things on it, placed in metres east and north of the start.
struct Meadow(Vec<Obstacle>);

impl Ground for Meadow {
    fn height(&self, _: Geodetic, _: f64, _: f64) -> f64 {
        FIELD
    }

    fn surface(&self, _: Geodetic, _: f64, _: f64) -> Surface {
        SHORT_GRASS
    }

    fn obstacles(&self, place: Geodetic, _: f64) -> Vec<Obstacle> {
        let from = Frame::at(start()).to_local(place.to_ecef());
        let shift = |p: DVec3| p - from;
        let moved = |o: &Obstacle| {
            let shape = match &o.shape {
                Shape::Crown { middle, radius, half_height } => {
                    Shape::Crown { middle: shift(*middle), radius: *radius, half_height: *half_height }
                }
                Shape::Block { corners, planes } => Shape::Block {
                    corners: corners.iter().map(|c| [c[0] - from.x, c[1] - from.z]).collect(),
                    planes: planes
                        .iter()
                        .map(|p| [p[0] + p[1] * from.x + p[2] * from.z - from.y, p[1], p[2]])
                        .collect(),
                },
                Shape::Line { from: a, to: b, radius } => {
                    Shape::Line { from: shift(*a), to: shift(*b), radius: *radius }
                }
            };
            Obstacle { name: o.name, shape }
        };
        self.0.iter().map(moved).collect()
    }
}

fn tree(east: f64, north: f64, height: f64) -> Obstacle {
    let middle = DVec3::new(east, height * 0.55, -north);
    Obstacle { name: "a tree", shape: Shape::Crown { middle, radius: 3.0, half_height: height * 0.45 } }
}

/// Flies north at 95 km/h, its wheels starting some metres above the meadow.
fn fly(height: f64, things: Vec<Obstacle>, seconds: f64) -> Flight {
    let place = Geodetic { height: FIELD + height + 0.9, ..start() };
    let mut f = Flight::new(twin_iii(), place, 0.0, 95.0 / 3.6, &StillAir);
    f.ground = Some(Box::new(Meadow(things)));
    for _ in 0..(seconds / STEP) as usize {
        f.step(&StillAir);
    }
    f
}

/// Metres east, up and north of the start.
fn place(f: &Flight) -> DVec3 {
    let p = Frame::at(start()).to_local(f.state.position);
    DVec3::new(p.x, p.y, -p.z)
}

/// Everything from one side of the way to the other.
fn wood(from: f64, to: f64, height: f64) -> Vec<Obstacle> {
    let mut trees = vec![];
    for i in -6..=6 {
        let mut north = from;
        while north < to {
            trees.push(tree(i as f64 * 5.0, north, height));
            north += 5.0;
        }
    }
    trees
}

#[test]
fn passes_above_a_wood_as_if_it_were_not_there() {
    let free = fly(25.0, vec![], 5.0);
    let above = fly(25.0, wood(30.0, 100.0, 15.0), 5.0);
    assert!(above.damage().is_none());
    assert_eq!(free.state.position, above.state.position);
}

#[test]
fn a_wood_breaks_and_stops_a_glider() {
    let f = fly(9.0, wood(60.0, 300.0, 15.0), 30.0);
    let damage = f.damage().expect("nothing broke");
    println!("the {} broke against {}, stopped after {:.0} m", damage.part, damage.on, place(&f).z);
    assert_eq!(damage.on, "a tree");
    assert!((70.0..160.0).contains(&place(&f).z) && f.readings.ground_speed < 1.0);
}

#[test]
fn a_single_tree_takes_one_wing() {
    // Only the last metre of the left wing meets it.
    let f = fly(12.0, vec![tree(-11.0, 60.0, 20.0)], 4.0);
    let damage = f.damage().expect("nothing broke");
    let right = f.state.attitude * DVec3::X;
    let up = Frame::at(start()).axes.y_axis;
    println!("{damage:?}, right wing {:.1} above level", right.dot(up));
    assert_eq!((damage.part, damage.on), ("left wing", "a tree"));
    assert!(right.dot(up) > 0.3, "it should fall to the left");
    // Half a metre further away, it misses.
    assert!(fly(12.0, vec![tree(-12.6, 60.0, 20.0)], 4.0).damage().is_none());
}

#[test]
fn a_power_line_is_only_dangerous_at_its_own_height() {
    let line = |height: f64| {
        let at = |east: f64| DVec3::new(east, height, -60.0);
        vec![Obstacle {
            name: "a power line",
            shape: Shape::Line { from: at(-30.0), to: at(30.0), radius: 0.2 },
        }]
    };
    let height = place(&fly(20.0, vec![], 60.0 / (95.0 / 3.6))).y;
    for (above, hits) in [(-3.0, false), (0.0, true), (0.3, true), (3.0, false)] {
        let f = fly(20.0, line(height + above), 4.0);
        assert_eq!(f.damage().map(|d| d.on), hits.then_some("a power line"), "{above} m above");
    }
}

#[test]
fn a_hangar_stops_it_dead() {
    let corners = vec![[-20.0, -60.0], [20.0, -60.0], [20.0, -90.0], [-20.0, -90.0]];
    // 6 m high at its sides, and 8 m at its ridge, which runs across the way.
    let planes = vec![[-2.0, 0.0, -2.0 / 15.0], [18.0, 0.0, 2.0 / 15.0]];
    let hangar = Obstacle { name: "a building", shape: Shape::Block { corners, planes } };
    let f = fly(2.0, vec![hangar.clone()], 10.0);
    println!("{:?}, stopped after {:.0} m", f.damage(), place(&f).z);
    assert_eq!(f.damage().unwrap().on, "a building");
    assert!((55.0..75.0).contains(&place(&f).z) && f.readings.ground_speed < 1.0);
    assert!(fly(12.0, vec![hangar], 4.0).damage().is_none());
}

/// Two tiles side by side, 100 m above the sea, with one tree in each, on either side of their border.
#[test]
fn finds_trees_of_both_tiles_across_a_border() {
    use soaring_core::geo::TileId;
    use soaring_core::ground::Terrain;
    use soaring_core::tileset::Tileset;
    let dir = std::env::temp_dir().join(format!("soaring-obstacles-{}", std::process::id()));
    let (west, east) = (TileId::new(16, 33456, 23880), TileId::new(16, 33457, 23880));
    let mut index = b"SSI1".to_vec();
    index.extend(2u32.to_le_bytes());
    for (id, across) in [(west, 65000u16), (east, 1000)] {
        for v in [id.z, id.x, id.y, 100f32.to_bits(), 100f32.to_bits()] {
            index.extend(v.to_le_bytes());
        }
        let mut tile = b"SST1".to_vec();
        tile.extend([16, 5, 2, 0]);
        for v in [100 * 32, id.x, id.y, 0] {
            tile.extend(v.to_le_bytes());
        }
        tile.extend([0; 8]);
        let mut scenery = b"SSO1".to_vec();
        for n in [1u32, 0, 0, 0] {
            scenery.extend(n.to_le_bytes());
        }
        scenery.extend(across.to_le_bytes());
        scenery.extend(32768u16.to_le_bytes());
        scenery.extend([80, 30, 0, 0]); // 20 m high, 3 m wide
        for (folder, end, bytes) in [("", "tile", tile), ("scenery/", "scenery", scenery)] {
            let path = dir.join(format!("{folder}16/{}/{}.{end}", id.x, id.y));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
    }
    std::fs::write(dir.join("index.bin"), index).unwrap();
    let ground = Terrain::new(std::sync::Arc::new(Tileset::open(&dir).unwrap()), vec![]);

    let (lat, lon) = east.point(0.0, 0.5);
    let place = Geodetic { lat, lon, height: 130.0 };
    let mut found: Vec<f64> = ground
        .obstacles(place, 15.0)
        .iter()
        .map(|o| match o.shape {
            Shape::Crown { middle, radius, .. } => {
                assert!((middle.y - (100.0 + 11.0 - 130.0)).abs() < 0.01 && middle.z.abs() < 0.1);
                assert!((radius - 3.0).abs() < 1e-6);
                middle.x
            }
            _ => panic!("not a tree"),
        })
        .collect();
    found.sort_by(f64::total_cmp);
    std::fs::remove_dir_all(&dir).unwrap();
    // A tile is 441 m wide here.
    let expected = [-536.0, 1000.0].map(|v| v / 65536.0 * east.width());
    assert_eq!(found.len(), 2);
    assert!(found.iter().zip(expected).all(|(a, b)| (a - b).abs() < 0.05), "{found:?} {expected:?}");
}
