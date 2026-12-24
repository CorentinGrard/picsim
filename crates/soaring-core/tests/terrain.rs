use glam::Vec3;
use soaring_core::geo::{Geodetic, TileId};
use soaring_core::mesh;
use soaring_core::select::{View, select};
use soaring_core::tileset::{Relief, Tile, Tileset};
use std::collections::HashSet;

/// A tileset covering one zoom 9 tile around LFNL, complete down to `max_zoom`.
fn tileset(max_zoom: u32) -> Tileset {
    let g = Geodetic::from_degrees(43.8008, 3.7825, 0.0);
    let mut level = vec![TileId::containing(9, g.lat, g.lon)];
    let mut all = level.clone();
    for _ in 9..max_zoom {
        level = level.iter().flat_map(|t| t.children()).collect();
        all.extend(&level);
    }
    let mut index = b"SSI1".to_vec();
    index.extend((all.len() as u32).to_le_bytes());
    for t in &all {
        index.extend([t.z, t.x, t.y].map(u32::to_le_bytes).concat());
        index.extend([100f32, 600f32].map(f32::to_le_bytes).concat());
    }
    Tileset::from_index("unused".into(), &index).unwrap()
}

fn view(height: f64) -> View {
    let eye = Geodetic::from_degrees(43.8008, 3.7825, height).to_ecef();
    View { eye, pixels_per_radian: 935.0, max_error: 1.5 }
}

/// Fraction of the root covered by the shown tiles: 1 means no hole and no overlap.
fn coverage(show: &[TileId]) -> f64 {
    show.iter().map(|t| 0.25f64.powi(t.z as i32 - 9)).sum()
}

#[test]
fn covers_everything_once_and_refines_near_the_eye() {
    let tiles = tileset(14);
    let s = select(&tiles, &view(700.0), |_| true);
    assert!((coverage(&s.show) - 1.0).abs() < 1e-12);
    assert!(s.load.is_empty());
    assert!(s.show.iter().any(|t| t.z == 14) && s.show.iter().any(|t| t.z < 13));
    let from_high_up = select(&tiles, &view(8000.0), |_| true);
    assert!((coverage(&from_high_up.show) - 1.0).abs() < 1e-12);
    assert!(from_high_up.show.len() < s.show.len());
}

#[test]
fn never_leaves_a_hole_while_loading() {
    let tiles = tileset(14);
    let mut loaded = HashSet::new();
    let mut steps = 0;
    loop {
        let s = select(&tiles, &view(700.0), |t| loaded.contains(&t));
        if !loaded.is_empty() {
            assert!((coverage(&s.show) - 1.0).abs() < 1e-12);
            assert!(s.show.iter().all(|t| loaded.contains(t)));
        }
        let Some(&next) = s.load.first() else { break };
        assert!(loaded.insert(next), "asked twice for {next:?}");
        steps += 1;
    }
    assert!(steps > 50);
}

#[test]
fn reads_what_the_python_tool_writes() {
    let mut file = b"SST1".to_vec();
    file.extend([18, 5]);
    file.extend(3u16.to_le_bytes());
    file.extend((-64i32).to_le_bytes());
    file.extend([133_826u32, 95_522, 2].map(u32::to_le_bytes).concat());
    file.extend([0u16, 32, 64, 96, 128, 160, 192, 224, 256].map(u16::to_le_bytes).concat());
    file.extend([0xff, 0xd8]);
    let tile = Tile::parse(&file).unwrap();
    assert_eq!(tile.id, TileId::new(18, 133_826, 95_522));
    assert_eq!(tile.relief.heights, [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert_eq!(tile.relief.sample(0.5, 0.5), 2.0);
    assert_eq!(tile.relief.sample(0.25, 0.0), -1.5);
    assert!(Tile::parse(&file[..file.len() - 1]).is_err());
    assert!(Tile::parse(b"SST1").is_err());
}

#[test]
fn neighbouring_tiles_share_their_edge() {
    let relief = Relief { grid: 129, heights: vec![250.0; 129 * 129] };
    let a = TileId::new(12, 2091, 1492);
    let b = TileId::new(12, 2092, 1492);
    let (ma, mb) = (mesh::build(a, &relief, 2), mesh::build(b, &relief, 2));
    for row in 0..=64 {
        let east = ma.frame.to_ecef(Vec3::from(ma.positions[row * 65 + 64]).as_dvec3());
        let west = mb.frame.to_ecef(Vec3::from(mb.positions[row * 65]).as_dvec3());
        assert!((east - west).length() < 1e-3);
    }
}

#[test]
fn triangles_face_up_and_skirts_face_out() {
    let relief = Relief { grid: 129, heights: vec![0.0; 129 * 129] };
    let m = mesh::build(TileId::new(14, 8364, 5970), &relief, 2);
    let indices = mesh::indices(64);
    assert_eq!(indices.len(), 64 * 64 * 6 + 4 * 64 * 6);
    assert_eq!(*indices.iter().max().unwrap() as usize, m.positions.len() - 1);
    for (i, t) in indices.chunks(3).enumerate() {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.positions[i as usize]));
        // Clockwise front faces: the visible side is opposite to the usual cross product.
        let facing = -(b - a).cross(c - a);
        if i < 64 * 64 * 2 {
            assert!(facing.y > 0.0);
        } else {
            let middle = (a + b + c) / 3.0;
            assert!(facing.dot(Vec3::new(middle.x, 0.0, middle.z)) > 0.0);
        }
    }
}
