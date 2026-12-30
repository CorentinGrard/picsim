use glam::Vec3;
use soaring_core::chart::Chart;
use soaring_core::geo::{Geodetic, TileId, square};
use soaring_core::mesh;
use soaring_core::select::{Narrow, View, select};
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
    View { eye, pixels_per_radian: 935.0, max_error: 1.5, narrow: None }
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

/// Through a telephoto lens, only what it shows is worth more detail.
#[test]
fn a_narrow_view_only_refines_what_it_shows() {
    let tiles = tileset(16);
    let eyes = view(700.0);
    let place = Geodetic::from_degrees(43.8008, 3.7825, 700.0);
    let frame = soaring_core::geo::Frame::at(place);
    // East, a little down.
    let towards = (frame.axes * glam::DVec3::new(1.0, -0.15, 0.0)).normalize();
    let (sin, cos) = 0.2f64.sin_cos();
    let tele = |narrow| View { pixels_per_radian: 4.0 * eyes.pixels_per_radian, narrow, ..eyes };
    let elsewhere = eyes.pixels_per_radian;
    let all = select(&tiles, &tele(None), |_| true);
    let some = select(&tiles, &tele(Some(Narrow { towards, cos, sin, elsewhere })), |_| true);
    let wide = select(&tiles, &eyes, |_| true);
    assert!((coverage(&some.show) - 1.0).abs() < 1e-12);
    println!(
        "tiles: eyes {}, lens {}, lens without looking {}",
        wide.used.len(),
        some.used.len(),
        all.used.len()
    );
    assert!(some.used.len() < all.used.len() / 3);
    // Nothing in the picture is coarser than it would be with the detail everywhere, nor anything else than with
    // the eyes alone.
    let finest = |s: &soaring_core::select::Selection, g: Geodetic| {
        s.show.iter().copied().find(|t| *t == TileId::containing(t.z, g.lat, g.lon)).map(|t| t.z)
    };
    for i in 0..4000 {
        let (away, turn) = (300.0 + 6.0 * i as f64, i as f64 * 2.399963);
        let ground = frame.origin + frame.axes * (glam::DVec3::new(turn.cos(), 0.0, turn.sin()) * away);
        let g = Geodetic { height: 350.0, ..Geodetic::from_ecef(ground) };
        let (Some(got), Some(best), Some(usual)) = (finest(&some, g), finest(&all, g), finest(&wide, g))
        else {
            continue;
        };
        let to = (g.to_ecef() - frame.origin).normalize();
        assert!(got >= usual);
        assert!(to.dot(towards) < cos || got == best, "{away:.0} m away: {got} instead of {best}");
    }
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

/// A map of a terrain whose ground rises evenly to the east, written tile by tile.
#[test]
fn the_chart_shows_the_relief() {
    let folder = std::env::temp_dir().join(format!("picsim-chart-{}", std::process::id()));
    let middle = TileId::containing(13, 43.8f64.to_radians(), 3.8f64.to_radians());
    let height = |x: f64| ((x * 8192.0 - middle.x as f64) * 100.0 + 200.0).max(0.0);
    // Four detailed tiles, and the far horizon around them, coarser and coarser. Tiles always come in fours.
    let mut tiles = Vec::new();
    let mut id = middle;
    while id.z > 9 {
        id = id.parent().unwrap();
        tiles.extend(id.children());
    }
    tiles.push(id);
    let mut index = b"SSI1".to_vec();
    index.extend((tiles.len() as u32).to_le_bytes());
    for id in &tiles {
        index.extend([id.z, id.x, id.y].map(u32::to_le_bytes).concat());
        index.extend([0f32, 1000f32].map(f32::to_le_bytes).concat());
        let mut file = b"SST1".to_vec();
        file.extend([id.z as u8, 0]);
        file.extend(129u16.to_le_bytes());
        file.extend([0u32, id.x, id.y, 0].map(u32::to_le_bytes).concat());
        for i in 0..129 * 129 {
            let x = (id.x as f64 + (i % 129) as f64 / 128.0) / (1u64 << id.z) as f64;
            file.extend((height(x) as u16).to_le_bytes());
        }
        let place = folder.join(id.z.to_string()).join(id.x.to_string());
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join(format!("{}.tile", id.y)), file).unwrap();
    }
    let tiles = Tileset::from_index(folder.clone(), &index).unwrap();
    let chart = Chart::new(&tiles, 200).unwrap();
    // Only what is around a place, wherever it is.
    let place = square(43.8f64.to_radians(), 3.8f64.to_radians());
    let near = Chart::around(&tiles, place, 10_000.0, 256);
    let [(west, north), (east, south)] = near.corners;
    let metres = soaring_core::geo::EQUATOR * 43.8f64.to_radians().cos();
    for beside in [place.0 - west, east - place.0, place.1 - north, south - place.1] {
        assert!((10_000.0..14_000.0).contains(&(beside * metres)), "{} m", beside * metres);
    }
    assert!((129..=256).contains(&near.width) && near.heights.len() == near.width * near.height);
    for (row, column) in [(0, 0), (near.height / 2, near.width / 2), (near.height - 1, near.width - 1)] {
        let there = near.heights[row * near.width + column] as f64;
        let wanted = height(west + (east - west) * (column as f64 + 0.5) / near.width as f64);
        assert!((there - wanted).abs() < 20.0, "{there} m instead of {wanted}");
    }
    let across = Chart::around(&tiles, (0.0, 0.5), 10_000.0, 256);
    assert!(across.corners[0].0 < 0.0 && across.heights.iter().all(|h| h.is_finite()));
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(chart.width.max(chart.height) <= 200 && chart.heights.len() == chart.width * chart.height);
    let [(west, north), (east, south)] = chart.corners;
    let at = |lat: f64, lon: f64| {
        let (x, y) = square(lat.to_radians(), lon.to_radians());
        let part = |v: f64, from: f64, to: f64, n: usize| (((v - from) / (to - from)) * n as f64) as usize;
        (
            chart.heights
                [part(y, north, south, chart.height) * chart.width + part(x, west, east, chart.width)],
            height(x),
        )
    };
    let (there, wanted) = at(43.8, 3.8);
    assert!((there as f64 - wanted).abs() < 6.0, "{there} m instead of {wanted}");
    // Around the detailed tiles, the coarse ones go on.
    let (beyond, wanted) = at(43.8, 3.95);
    assert!((beyond as f64 - wanted).abs() < 20.0, "{beyond} m instead of {wanted}");
}
