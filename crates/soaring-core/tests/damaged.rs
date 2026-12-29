//! Files that were cut short or changed on their way must not stop the game, fill the memory or bring nonsense into a
//! flight: what is read from them makes sense, or nothing is.

use soaring_core::air::StillAir;
use soaring_core::atmosphere::live::Weather;
use soaring_core::atmosphere::real_day::{Level, Profile};
use soaring_core::flight::Flight;
use soaring_core::geo::{Geodetic, TileId};
use soaring_core::glider::twin_iii;
use soaring_core::igc::{self, About};
use soaring_core::landmarks::Landmarks;
use soaring_core::recording::Recording;
use soaring_core::scenery::{SCENERY_ZOOM, Scenery};
use soaring_core::tileset::{Tile, Tileset};
use soaring_core::ways::{Grid, Ways};
use std::path::PathBuf;
use std::sync::Arc;

/// Always the same numbers, so that a failure can be tried again.
struct Dice(u64);

impl Dice {
    /// From 0 to `most` - 1.
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % most.max(1)
    }

    /// Changes bytes, puts some in or takes some out, or cuts off the end.
    fn damage(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut bytes = bytes.to_vec();
        for _ in 0..1 + self.below(4) {
            if bytes.is_empty() {
                break;
            }
            let at = self.below(bytes.len());
            let some = (1 + self.below(8)).min(bytes.len() - at);
            match self.below(6) {
                0 => bytes.truncate(at),
                1 => drop(bytes.drain(at..at + some)),
                2 => drop(bytes.splice(at..at, vec![self.below(256) as u8; some])),
                3 => bytes[at..at + some].fill(0xff),
                4 => bytes[at..at + some].fill(0),
                _ => bytes[at] ^= 1 << self.below(8),
            }
        }
        bytes
    }

    /// Changes digits, as somebody who copies numbers does, or anything else.
    fn mistype(&mut self, text: &str) -> String {
        let mut bytes = text.as_bytes().to_vec();
        for _ in 0..1 + self.below(6) {
            let at = self.below(bytes.len());
            if bytes[at].is_ascii_digit() {
                bytes[at] = b'0' + self.below(10) as u8;
            } else if self.below(4) == 0 {
                bytes[at] = b"0,.-eNS\n9"[self.below(9)];
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

fn place() -> Geodetic {
    Geodetic::from_degrees(43.8, 3.78, 900.0)
}

/// Half a minute, straight on.
fn recording() -> Recording {
    let mut f = Flight::new(twin_iii(), place(), 1.0, 28.0, &StillAir);
    let mut recording = Recording { about: "{\"glider\": \"Twin\"}".into(), moments: vec![] };
    for _ in 0..30 * 60 {
        f.advance(1.0 / 60.0, &StillAir);
        recording.follow(&f);
    }
    recording
}

fn is_sound(recording: &Recording) -> Result<(), String> {
    for m in &recording.moments {
        let numbers = [m.time, m.velocity.length(), m.rotation.length(), m.flow.length(), m.felt.length()];
        if !numbers.iter().chain(&m.bent).chain(&[m.carried]).all(|v| v.is_finite())
            || !m.position.is_finite()
        {
            return Err(format!("not a number: {m:?}"));
        }
        if (m.attitude.length() - 1.0).abs() > 1e-6
            || m.tug.is_some_and(|t| (t.1.length() - 1.0).abs() > 1e-6)
        {
            return Err(format!("not an attitude: {m:?}"));
        }
    }
    Ok(())
}

#[test]
fn damaged_recordings() {
    let mut dice = Dice(1);
    let mut bytes = Vec::new();
    recording().write(&mut bytes).unwrap();
    let mut read = 0;
    for i in 0..3000 {
        let damaged = dice.damage(&bytes);
        let Ok(recording) = Recording::read(&mut &damaged[..]) else { continue };
        read += 1;
        is_sound(&recording).unwrap_or_else(|e| panic!("file {i}: {e}"));
        let length = recording.length();
        for part in [-1.0, 0.0, 0.37, 1.0, 2.0] {
            let moment = recording.at(length * part);
            assert!(moment.is_none_or(|m| m.velocity.is_finite()), "file {i}");
        }
    }
    println!("{read} of 3000 could still be read");
}

#[test]
fn damaged_igc_files() {
    let mut dice = Dice(2);
    let about = About { date: [2026, 6, 14], hour: 12.0, glider: "Twin III", version: "0" };
    let text = igc::write(&recording(), &about, |_, _| 90_000.0);
    let mut longest = 0.0f64;
    for i in 0..3000 {
        let Some(track) = igc::read(&dice.mistype(&text)) else { continue };
        longest = longest.max(track.length());
        // Wrong times must not make a day out of half a minute.
        assert!(track.length() < 2.0 * 3600.0, "file {i}: {} hours", track.length() / 3600.0);
        if i % 30 == 0 {
            let recording = track.fly(twin_iii(), |_, _| Some(300.0), None);
            is_sound(&recording).unwrap_or_else(|e| panic!("file {i}: {e}"));
        }
    }
    println!("the longest lasts {longest} s");
}

#[test]
fn a_wrong_time_costs_only_its_own_line() {
    let about = About { date: [2026, 6, 14], hour: 12.0, glider: "Twin III", version: "0" };
    let text = igc::write(&recording(), &about, |_, _| 90_000.0);
    let right = igc::read(&text).unwrap();
    // In the middle, at the end and at the beginning.
    for (time, lost) in [("B120010", 0.0), ("B120029", 1.0), ("B120000", 1.0)] {
        assert!(text.contains(time));
        for hour in ["19", "99", "01", "11"] {
            let wrong = format!("B{hour}{}", &time[3..]);
            let track = igc::read(&text.replace(time, &wrong)).unwrap();
            let few = right.fixes.len() - 2..right.fixes.len();
            assert!(few.contains(&track.fixes.len()), "{time} as {wrong}: {} left", track.fixes.len());
            let length = right.length() - track.length();
            assert!((0.0..=lost + 1.0).contains(&length), "{time} as {wrong}: {length} s shorter");
        }
    }
}

/// Numbers that a damaged file may hold, whatever they should say.
fn nonsense(dice: &mut Dice, usual: f64) -> f64 {
    match dice.below(12) {
        0 => f64::NAN,
        1 => f64::INFINITY,
        2 => -1e30,
        3 => 0.0,
        4 => -usual,
        5 => 1000.0 * usual,
        _ => usual,
    }
}

#[test]
fn damaged_weather() {
    let mut dice = Dice(5);
    for i in 0..5000 {
        let u = Weather::default();
        let level = |height: f64, dice: &mut Dice| Level {
            height: nonsense(dice, height),
            wind: [nonsense(dice, 5.0), 0.0],
            potential: nonsense(dice, 20.0 + 0.004 * height),
            humidity: nonsense(dice, 0.5),
        };
        let levels = [200.0, 1000.0, 3000.0, 6000.0, 12_000.0].map(|height| level(height, &mut dice));
        let mut wrong = |usual: f64| nonsense(&mut dice, usual);
        let weather = Weather {
            day: wrong(u.day),
            hour: wrong(u.hour),
            wind_from: wrong(u.wind_from),
            wind_speed: wrong(u.wind_speed),
            wind_aloft: wrong(u.wind_aloft),
            mixed_to: wrong(u.mixed_to),
            temperature: wrong(u.temperature),
            dew_point: wrong(u.dew_point),
            station: wrong(u.station),
            pressure: wrong(u.pressure),
            low: wrong(0.3),
            rain: wrong(1.0),
            profile: (i % 2 == 0).then(|| Profile(levels.to_vec())),
            ..u
        }
        .within_reason();
        let base = weather.condensation();
        assert!((-1000.0..20_000.0).contains(&base), "{i}: clouds from {base} m in {weather:?}");
        for z in [0.0, 1000.0, 5000.0, 12_000.0] {
            let [east, north] = weather.wind(z);
            assert!(east.hypot(north) < 150.0, "{i}: {east} and {north} m/s at {z} m in {weather:?}");
        }
        assert!((0.0..=1.0).contains(&weather.dims()), "{i}: {weather:?}");
    }
    let day = Weather::default();
    assert_eq!(format!("{:?}", day.clone().within_reason()), format!("{day:?}"));
}

/// A tile with a hill.
fn tile() -> Vec<u8> {
    let id = TileId::containing(14, place().lat, place().lon);
    let mut b = b"SST1".to_vec();
    b.extend([id.z as u8, 3]);
    b.extend(9u16.to_le_bytes());
    for word in [300 * 32, id.x, id.y, 5] {
        b.extend(word.to_le_bytes());
    }
    b.extend((0..81u16).flat_map(|i| (i * 40).to_le_bytes()));
    b.extend([1, 2, 3, 4, 5]);
    b
}

/// A tree, a house, a cable and a pylon.
fn scenery() -> Vec<u8> {
    let mut b = b"SSO3".to_vec();
    b.extend([1u32, 1, 1, 1].iter().flat_map(|n| n.to_le_bytes()));
    b.extend([0, 80, 0, 80, 40, 30, 5, 5, 1]);
    // Four corners, two planes, a rendered house with tiles, two storeys.
    b.extend([4, 2, 0, 0, 1, 2, 0, 7, 7, 0, 0]);
    for height in [500i16, 600] {
        b.extend([height, 3, -3].iter().flat_map(|v| v.to_le_bytes()));
        b.push(64);
    }
    b.push(0);
    for corner in [[1000i16, 1000], [1100, 1000], [1100, 1100], [1000, 1100]] {
        b.extend(corner.iter().flat_map(|v| v.to_le_bytes()));
    }
    b.extend([10i16, 10, 4000, 4000, 120, 150].iter().flat_map(|v| v.to_le_bytes()));
    b.extend([10i16, 10, 120, 0].iter().flat_map(|v| v.to_le_bytes()));
    b
}

#[test]
fn damaged_terrain() {
    let whole = Scenery::parse(&scenery()).unwrap();
    assert_eq!([whole.trees.len(), whole.buildings.len(), whole.cables.len(), whole.pylons.len()], [1; 4]);
    let (id, mut index) = (Tile::parse(&tile()).unwrap().id, b"SSI1".to_vec());
    index.extend(5u32.to_le_bytes());
    for t in id.children().into_iter().chain([id]) {
        index
            .extend([t.z, t.x, t.y, 300f32.to_bits(), 700f32.to_bits()].iter().flat_map(|v| v.to_le_bytes()));
    }
    let mut dice = Dice(3);
    for i in 0..20_000 {
        if let Ok(tile) = Tile::parse(&dice.damage(&tile())) {
            assert!(tile.relief.heights.iter().all(|h| h.is_finite()), "tile {i}");
            tile.relief.sample(0.3, 0.7);
        }
        if let Ok(scenery) = Scenery::parse(&dice.damage(&scenery())) {
            assert!(scenery.trees.iter().all(|t| t.height.is_finite()), "scenery {i}");
        }
        let Ok(tiles) = Tileset::from_index(PathBuf::new(), &dice.damage(&index)) else { continue };
        for &root in tiles.roots() {
            let (low, high) = tiles.height_range(root).unwrap();
            assert!(low <= high && low > -1000.0 && high < 10_000.0, "index {i}: from {low} to {high} m");
            let (lat, lon) = root.point(0.5, 0.5);
            assert!(lat.is_finite() && lon.is_finite() && root.width() > 0.0, "index {i}: {root:?}");
            tiles.children(root);
        }
    }
}

/// A lake, a road across a tile, and vines.
fn ways() -> Vec<u8> {
    let mut b = b"SSW1".to_vec();
    b.extend([1u32, 1, 1].iter().flat_map(|n| n.to_le_bytes()));
    b.extend([4u16, 9000, 9000, 20000, 9000, 20000, 20000, 9000, 20000].iter().flat_map(|v| v.to_le_bytes()));
    b.extend([0, 2, 60]);
    b.extend([3u16, 0, 30000, 30000, 31000, 65535, 32000].iter().flat_map(|v| v.to_le_bytes()));
    b.extend([2800f32, 500.0, 0.5].iter().flat_map(|v| v.to_le_bytes()));
    b.push(1);
    b.extend([3u16, 40000, 40000, 42000, 40000, 41000, 42000].iter().flat_map(|v| v.to_le_bytes()));
    b
}

#[test]
fn damaged_ways() {
    let whole = Ways::parse(&ways()).unwrap();
    let edges = whole.at([0.2, 0.2], 7000.0, 50.0);
    assert!(edges.water == -50.0 && edges.paved == 50.0, "{edges:?}");
    let vines = whole.vines([0.0; 2], [1.0; 2], 7000.0, 2.0).len();
    assert!(vines > 1000, "{vines}");
    let mut dice = Dice(5);
    let mut read = 0;
    for i in 0..5_000 {
        let Ok(ways) = Ways::parse(&dice.damage(&ways())) else { continue };
        read += 1;
        for at in [[0.0, 0.0], [0.2, 0.1], [1.0, 1.0]] {
            let edges = ways.at(at, 7000.0, 50.0);
            assert!(
                [edges.paved, edges.bare, edges.water].iter().all(|e| e.abs() <= 50.0),
                "file {i}: {edges:?}"
            );
        }
        if i % 50 == 0 {
            // Never more than on a tile full of vines.
            let vines = ways.vines([0.6; 2], [0.61; 2], 7000.0, 2.0);
            assert!(
                vines.len() < 100_000 && vines.iter().all(|v| v.at.iter().all(|p| p.is_finite())),
                "file {i}"
            );
            let ways = Arc::new(ways);
            for up in [-1, 0, 4] {
                Grid::new(up, [0.0; 2], 7000.0 * 0.5f32.powi(up), |_, _| Some(ways.clone()));
            }
        }
    }
    assert!(read > 500, "only {read} could be read");
}

#[test]
fn damaged_landmarks() {
    let text = "# made up\n\
        windsock,43.8,3.78\n\
        runway,LFNL,grass,30,43.80,3.78,43.81,3.79\n\
        line,43.80,3.78,43.801,3.782,43.803,3.785,43.804,3.79\n\
        mast,40,43.8,3.78\n\
        turbine,120,43.8,3.77\n";
    let mut dice = Dice(4);
    let mut most = 0;
    for i in 0..20_000 {
        let text = dice.mistype(text);
        let marks = Landmarks::parse(&text);
        let sound = |p: &Geodetic| p.lat.abs() < 1.5 && p.lon.abs() < 3.2;
        assert!(marks.windsocks.iter().all(sound), "file {i}: {text}");
        for (name, runway) in &marks.runways {
            let ends = runway.ends.map(|e| e.to_ecef());
            let fits = runway.ends.iter().all(sound) && ends[0].distance(ends[1]) < 10_000.0;
            assert!(fits && (1.0..=500.0).contains(&runway.width), "file {i}: {name} in {text}");
        }
        let mut near = Scenery::default();
        marks.add_to(TileId::containing(SCENERY_ZOOM, place().lat, place().lon), &mut near);
        most = most.max(near.pylons.len());
        assert!(near.towers.iter().all(|t| t.height > 0.0 && t.height < 500.0), "file {i}: {text}");
    }
    println!("at most {most} poles in a tile");
    // Two points far apart are a mistake, not a line with a hundred thousand poles.
    let far =
        Landmarks::parse("line,43.8,3.78,43.8,-3.78\nline,43.8,3.78,90,3.78\nline,1e300,3.78,43.8,3.78\n");
    let mut near = Scenery::default();
    far.add_to(TileId::containing(SCENERY_ZOOM, place().lat, place().lon), &mut near);
    assert!(near.pylons.is_empty() && near.cables.is_empty());
}
