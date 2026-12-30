//! Land in squares: what a tile lacks comes from around it, nothing has a hole, and damaged files do no harm.

use flate2::{Compression, write::GzEncoder};
use soaring_core::finer::Finer;
use soaring_core::geo::{Geodetic, TileId};
use soaring_core::pack::{Pack, number};
use soaring_core::select::{View, select};
use soaring_core::tileset::{LAND_PIXELS, Relief, Tileset};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn zip(bytes: &[u8]) -> Vec<u8> {
    let mut out = GzEncoder::new(Vec::new(), Compression::fast());
    out.write_all(bytes).unwrap();
    out.finish().unwrap()
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value > 127 {
        out.push(value as u8 | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

/// A list of tiles: number of the first, how many alike, length, offset.
fn list(entries: &[[u64; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    varint(&mut out, entries.len() as u64);
    let mut last = 0;
    for e in entries {
        varint(&mut out, e[0] - last);
        last = e[0];
    }
    entries.iter().for_each(|e| varint(&mut out, e[1]));
    entries.iter().for_each(|e| varint(&mut out, e[2]));
    for (i, e) in entries.iter().enumerate() {
        let follows = i > 0 && entries[i - 1][3] + entries[i - 1][2] == e[3];
        varint(&mut out, if follows { 0 } else { e[3] + 1 });
    }
    zip(&out)
}

/// A file of tiles whose lists hold at most `each`, in lists within the first one if there are more.
fn pack(mut tiles: Vec<(TileId, Vec<u8>)>, about: &str, each: usize) -> Vec<u8> {
    tiles.sort_by_key(|(id, _)| number(*id));
    let (mut entries, mut data) = (Vec::new(), Vec::new());
    for (id, bytes) in &tiles {
        let bytes = zip(bytes);
        entries.push([number(*id).unwrap(), 1, bytes.len() as u64, data.len() as u64]);
        data.extend(bytes);
    }
    let (mut root, mut leaves) = (list(&entries), Vec::new());
    if entries.len() > each {
        let mut parts = Vec::new();
        for part in entries.chunks(each) {
            let leaf = list(part);
            parts.push([part[0][0], 0, leaf.len() as u64, leaves.len() as u64]);
            leaves.extend(leaf);
        }
        root = list(&parts);
    }
    let about = zip(about.as_bytes());
    let mut out = b"PMTiles\x03".to_vec();
    let mut at = 127;
    for part in [&root, &about, &leaves, &data] {
        out.extend([at, part.len() as u64].iter().flat_map(|n| n.to_le_bytes()));
        at += part.len() as u64;
    }
    out.extend([0; 24]);
    out.extend([1, 2, 2, 0]);
    out.resize(127, 0);
    for part in [root, about, leaves, data] {
        out.extend(part);
    }
    out
}

const GRID: usize = 129;

/// Even ground that rises to the south-east, the same at all zooms, in steps of 1/16 m.
fn height(x: f64, y: f64) -> f64 {
    let step = |v: f64| (v * (1 << 18) as f64).rem_euclid(4096.0) / 4.0;
    100.0 + step(x) + step(y)
}

fn relief(id: TileId) -> Vec<u8> {
    let at = |v: u32, i: usize| (v as f64 + i as f64 / (GRID - 1) as f64) / (1u64 << id.z) as f64;
    let whole = |row: usize, col: usize| (height(at(id.x, col), at(id.y, row)) * 16.0).round() as i32;
    let mut b = b"SSR1".to_vec();
    b.extend([4, 0]);
    b.extend((GRID as u16).to_le_bytes());
    b.extend(whole(0, 0).to_le_bytes());
    let mut folded = Vec::new();
    for row in 0..GRID {
        for col in 0..GRID {
            let more = match (row, col) {
                (0, 0) => 0,
                (0, _) => whole(0, col) - whole(0, col - 1),
                (_, 0) => whole(row, 0) - whole(row - 1, 0),
                _ => whole(row, col) - whole(row - 1, col) - whole(row, col - 1) + whole(row - 1, col - 1),
            };
            folded.push(((more << 1) ^ (more >> 31)) as u16);
        }
    }
    b.extend(folded.iter().map(|v| *v as u8));
    b.extend(folded.iter().map(|v| (*v >> 8) as u8));
    b
}

fn square() -> TileId {
    TileId::containing(9, 43.8f64.to_radians(), 3.78f64.to_radians())
}

/// A folder with one square: relief down to zoom 11, in one corner to 13, and images to zoom 12 in another corner.
fn write(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("picsim-squares-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let down = |to: u32| {
        let mut all = vec![square()];
        let mut from = 0;
        while all.last().unwrap().z < to {
            let level = all[from..].to_vec();
            from = all.len();
            all.extend(level.into_iter().flat_map(TileId::children));
        }
        all
    };
    let first = |z: u32| TileId::new(z, square().x << (z - 9), square().y << (z - 9));
    let last = |z: u32| TileId::new(z, first(z).x + (1 << (z - 9)) - 1, first(z).y);
    let mut ground = down(11);
    ground.extend(first(11).children());
    ground.extend(first(12).children());
    let mut images = down(11);
    // Only one of the four.
    images.push(last(12));
    ground.sort_by_key(|id| number(*id));
    let ranges: Vec<String> = ground.iter().flat_map(|_| ["100".into(), "2148".into()]).collect();
    let about = format!(r#"{{"name":"relief","heights":[{}]}}"#, ranges.join(","));
    let store = |kind: &str, tiles: Vec<(TileId, Vec<u8>)>, about: &str| {
        let s = square();
        let path = folder.join(format!("{}-{}-{}.{kind}.pmtiles", s.z, s.x, s.y));
        std::fs::write(path, pack(tiles, about, 10)).unwrap();
    };
    store("relief", ground.iter().map(|id| (*id, relief(*id))).collect(), &about);
    store("images", images.iter().map(|id| (*id, format!("{id:?}").into_bytes())).collect(), "{}");
    let mut land = ((LAND_PIXELS * LAND_PIXELS) as u32).to_le_bytes().to_vec();
    land.extend(vec![40; LAND_PIXELS * LAND_PIXELS]);
    land.extend([0; 8]);
    store("cover", vec![(first(12), land)], "{}");
    let mut trees = b"SSO1".to_vec();
    trees.extend([1u32, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
    trees.extend([0, 128, 0, 128, 40, 30, 0, 0]);
    store("scenery", vec![(first(16), trees)], "{}");
    let (lat, lon) = first(16).point(0.5, 0.5);
    let text = format!("windsock,{},{}\n", lat.to_degrees(), lon.to_degrees());
    std::fs::write(folder.join("9-261-186.landmarks.csv"), text).unwrap();
    std::fs::write(folder.join("9-261-186.about.json"), "{}").unwrap();
    folder
}

fn remove(folder: &Path) {
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn what_a_tile_lacks_comes_from_around_it() {
    let folder = write("lacks");
    let tiles = Tileset::open(&folder).unwrap();
    assert_eq!(tiles.roots(), [square()]);
    assert_eq!((tiles.len(), tiles.landmarks.windsocks.len()), (1, 1));
    let first = |z: u32| TileId::new(z, square().x << (z - 9), square().y << (z - 9));
    let last = |z: u32| TileId::new(z, first(z).x + (1 << (z - 9)) - 1, first(z).y);

    // Relief without an image of its own, an image without relief, and neither.
    let own = |id: TileId| (tiles.height_range(id).is_some(), tiles.has_image(id));
    assert_eq!([own(first(11)), own(first(13)), own(last(12))], [(true, true), (true, false), (false, true)]);
    let near_last = TileId::new(12, last(12).x - 1, last(12).y);
    assert_eq!(own(near_last), (false, false));
    for (id, image_of) in
        [(first(11), first(11)), (first(13), first(11)), (last(12), last(12)), (near_last, last(11))]
    {
        let tile = tiles.read(id).unwrap();
        assert_eq!((tile.id, tile.image_of), (id, image_of));
        assert_eq!(tile.image, format!("{image_of:?}").into_bytes());
        // Even ground is the same however coarse it is known, up to half a step.
        for (col, row) in [(0, 0), (128, 0), (64, 64), (31, 97), (128, 128)] {
            let at = |v: u32, i: usize| (v as f64 + (i as f64 + 1e-9) / 128.0) / (1u64 << id.z) as f64;
            let wanted = height(at(id.x, col), at(id.y, row));
            let found = tile.relief.at(col, row) as f64;
            // It starts again at 0 on some edges.
            let off = (found - wanted).abs();
            assert!(off < 0.1 || (off - 1024.0).abs() < 0.1, "{id:?} {col} {row}: {found} m, not {wanted}");
        }
        assert_eq!(tiles.heights_around(id), Some((100.0, 2148.0)));
    }
    // The finest image counts, whichever tile asks.
    let middle = |id: TileId| [id.x, id.y].map(|v| (v as f64 + 0.5) / (1u64 << id.z) as f64);
    let finest = |id: TileId| tiles.finest_image(middle(id).into());
    assert_eq!(
        [finest(first(13)), finest(last(12)), finest(TileId::new(12, 5, 5))],
        [Some(11), Some(12), None]
    );
    // Only its own relief counts for wheels and for the wind.
    assert!(tiles.relief(near_last).is_err() && tiles.relief(first(13)).is_ok());

    assert_eq!(tiles.read_land(first(12).x, first(12).y).unwrap()[77], 40);
    assert!(tiles.read_land(last(12).x, last(12).y).is_err());
    assert!(tiles.read_woods(first(12).x, first(12).y).unwrap().is_none());
    assert!(tiles.read_ways(first(12).x, first(12).y).unwrap().is_none());
    assert_eq!(tiles.read_scenery(first(16)).unwrap().trees.len(), 1);
    assert!(tiles.has_scenery(first(16)) && !tiles.has_scenery(last(16)));
    assert!(tiles.read_scenery(last(16)).unwrap().trees.is_empty());
    // A place outside of all squares.
    let elsewhere = TileId::new(12, 5, 5);
    assert!(tiles.read(elsewhere).is_err() && tiles.heights_around(elsewhere).is_none());
    remove(&folder);
}

/// Downloads can stop anywhere, and leave a square in both forms, or without some of its files.
#[test]
fn whole_squares_count_more_than_coarse_ones() {
    let folder = write("forms");
    let file = |end: &str| folder.join(format!("9-261-186.{end}"));
    let open = || Tileset::open(&folder);
    let first = TileId::new(13, square().x << 4, square().y << 4);
    let home = Geodetic::from_degrees(43.8, 3.78, 0.0);
    let whole = open().unwrap().signature(home, 100e3);
    assert_eq!(whole, open().unwrap().signature(home, 100e3));
    assert_ne!(whole, open().unwrap().signature(Geodetic::from_degrees(46.0, 3.78, 0.0), 100e3));
    assert_ne!(whole, open().unwrap().signature(Geodetic::from_degrees(43.8, 9.0, 0.0), 100e3));
    // The coarse form beside it changes nothing, even if it comes first.
    std::fs::write(file("far.relief.pmtiles"), pack(vec![(square(), relief(square()))], "{}", 10)).unwrap();
    std::fs::write(file("far.about.json"), "{}").unwrap();
    assert_eq!(open().unwrap().signature(home, 100e3), whole);
    let other_way = Tileset::of_squares(&[folder.join("9-261-186.far"), folder.join("9-261-186")]).unwrap();
    assert!(other_way.height_range(first).is_some());
    // Without its last file, the whole one is not finished, and only the coarse one counts.
    std::fs::remove_file(file("about.json")).unwrap();
    let tiles = open().unwrap();
    assert!(tiles.height_range(first).is_none() && tiles.height_range(square()).is_some());
    assert_ne!(tiles.signature(home, 100e3), whole);
    assert!(tiles.landmarks.windsocks.is_empty());
    std::fs::remove_file(file("far.about.json")).unwrap();
    assert!(open().is_err());
    remove(&folder);
}

/// From anywhere, the tiles shown cover the square once, and they get finer where one of them has more to show.
#[test]
fn finer_tiles_leave_no_hole() {
    let folder = write("hole");
    let tiles = Tileset::open(&folder).unwrap();
    // The relief is finest in the north-west. One zoom more than it has, so that triangles reach each of its points.
    for (u, v, wanted) in [(0.01, 0.01, 14), (0.5, 0.5, 13), (0.99, 0.01, 12), (0.99, 0.99, 12)] {
        let (lat, lon) = square().point(u, v);
        let eye = Geodetic { lat, lon, height: 1500.0 }.to_ecef();
        let view = View { eye, pixels_per_radian: 1200.0, max_error: 0.5, narrow: None };
        let chosen = select(&tiles, &view, |_| true);
        let covered: f64 = chosen.show.iter().map(|t| 0.25f64.powi(t.z as i32 - 9)).sum();
        assert!((covered - 1.0).abs() < 1e-12, "{covered}");
        let finest = chosen.show.iter().map(|t| t.z).max().unwrap();
        assert_eq!(finest, wanted, "at {u} {v}");
        assert!(chosen.used.iter().all(|id| tiles.read(*id).is_ok()));
    }
    remove(&folder);
}

/// Images from a service show where those on the disk are sharp already, and only once nothing gets coarser by it.
#[test]
fn finer_images_come_on_top() {
    let folder = write("on-top");
    let first = |z: u32| TileId::new(z, square().x << (z - 9), square().y << (z - 9));
    // Sharp images in the north-west only.
    let images = (9..=15).map(|z| (first(z), format!("{:?}", first(z)).into_bytes())).collect();
    std::fs::write(folder.join("9-261-186.images.pmtiles"), pack(images, "{}", 10)).unwrap();
    let finer = Arc::new(Finer::open(&folder.join("finer"), 1 << 20).unwrap());
    let tiles = Tileset::open(&folder).unwrap().with_finer(finer.clone());
    let look = |tiles: &Tileset, place: TileId| {
        let (lat, lon) = place.point(0.4, 0.4);
        let eye = Geodetic { lat, lon, height: 2200.0 }.to_ecef();
        let view = View { eye, pixels_per_radian: 1200.0, max_error: 0.5, narrow: None };
        let chosen = select(tiles, &view, |_| true);
        let covered: f64 = chosen.show.iter().map(|t| 0.25f64.powi(t.z as i32 - 9)).sum();
        assert!((covered - 1.0).abs() < 1e-12, "{covered}");
        (chosen.show.iter().map(|t| t.z).max().unwrap(), chosen.wish)
    };
    let keep = |id: TileId| {
        finer.keep(id, format!("finer {id:?}").into_bytes());
        while !tiles.has_finer(id) {
            std::thread::yield_now();
        }
    };
    let alone = look(&Tileset::open(&folder).unwrap(), first(17));
    assert_eq!(look(&tiles, first(17)), alone);
    assert_eq!(alone, (15, vec![]), "nothing to wish for without a service");
    finer.serve([(square(), 17)].into());
    let (finest, wishes) = look(&tiles, first(17));
    assert_eq!((finest, wishes.len()), (15, 4));
    assert!(wishes.iter().all(|id| id.parent() == Some(first(15))));
    assert!(look(&tiles, TileId::new(17, first(17).x + 200, first(17).y + 200)).1.is_empty(), "coarse there");

    // Three of four are not enough yet.
    let four = first(15).children();
    four[..3].iter().for_each(|id| keep(*id));
    assert_eq!(look(&tiles, first(17)), (15, vec![four[3]]));
    assert!(tiles.children(first(15)).is_none());
    // The service has no fourth one: that part shows what is on the disk.
    finer.give_up(four[3]);
    assert_eq!(tiles.children(first(15)), Some(four));
    let (finest, wishes) = look(&tiles, first(17));
    assert_eq!((finest, wishes.len()), (16, 4 * 4));
    assert!(wishes.iter().all(|id| id.z == 17), "no deeper than the service goes");
    let shown = |id: TileId| {
        let tile = tiles.read(id).unwrap();
        (tile.image_of, String::from_utf8(tile.image).unwrap())
    };
    assert_eq!(shown(four[0]), (four[0], format!("finer {:?}", four[0])));
    assert_eq!(shown(four[0].children()[1]).0, four[0]);
    assert_eq!(shown(four[3]), (first(15), format!("{:?}", first(15))));
    assert_eq!(tiles.image_on_disk(four[0]).unwrap().1, first(15));
    // The relief stays that of the square, and so does what the disk is said to have.
    assert_eq!(tiles.heights_around(four[0]), Some((100.0, 2148.0)));
    assert!(!tiles.has_image(four[0]) && tiles.relief(four[0]).is_err());
    // One that makes no sense goes, and nobody asks for it again.
    tiles.give_up(four[1]);
    assert_eq!(shown(four[1]).0, first(15));
    assert!(!tiles.wants(four[1]));
    // Once all have gone, the ground is what it was, and may be asked for again.
    finer.clear();
    while finer.bytes() > 0 {
        std::thread::yield_now();
    }
    assert_eq!(look(&tiles, first(17)), (15, vec![four[0], four[2]]));
    drop((tiles, finer));
    remove(&folder);
}

#[test]
fn damaged_squares() {
    let folder = write("damaged");
    let files: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
    let packs: Vec<&PathBuf> =
        files.iter().filter(|p| p.extension().is_some_and(|e| e == "pmtiles")).collect();
    assert_eq!(packs.len(), 4);
    let mut seed = 1u64;
    let mut dice = |sides: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % sides
    };
    let (mut opened, mut refused) = (0, 0);
    for turn in 0..800 {
        let path = packs[turn % 4];
        let whole = std::fs::read(path).unwrap();
        let mut bytes = whole.clone();
        // Mostly in the head and the lists.
        let up_to = if turn % 3 == 0 { bytes.len() } else { 600.min(bytes.len()) };
        for _ in 0..1 + dice(3) {
            bytes[dice(up_to)] = dice(256) as u8;
        }
        if dice(5) == 0 {
            bytes.truncate(dice(bytes.len()));
        }
        std::fs::write(path, bytes).unwrap();
        match Pack::open(path) {
            Ok(_) => opened += 1,
            Err(_) => refused += 1,
        }
        let tiles = Tileset::open(&folder).unwrap();
        let mut level = tiles.roots().to_vec();
        for _ in 0..4 {
            for id in &level {
                if let Ok(tile) = tiles.read(*id) {
                    assert!(tile.relief.heights.iter().all(|h| h.is_finite()));
                }
                let _ = (tiles.read_land(id.x, id.y), tiles.read_scenery(*id), tiles.heights_around(*id));
            }
            level = level.iter().take(3).filter_map(|id| tiles.children(*id)).flatten().collect();
        }
        std::fs::write(path, whole).unwrap();
    }
    remove(&folder);
    println!("{opened} opened, {refused} refused");
    assert!(opened > 100 && refused > 100);
    assert!(Relief::parse(b"SSR1").is_err() && Relief::parse(&[]).is_err());
}
