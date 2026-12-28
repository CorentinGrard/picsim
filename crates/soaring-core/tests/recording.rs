//! Keeps flights, shows them again, and exchanges them as IGC files.

use glam::DVec3;
use soaring_core::air::{Air, StillAir, standard};
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::ground::{Plain, SHORT_GRASS};
use soaring_core::hands::{Hands, feet};
use soaring_core::igc;
use soaring_core::launch::Launch;
use soaring_core::recording::{EVERY, Recording};

const DT: f64 = 1.0 / 60.0;

fn place() -> Geodetic {
    Geodetic::from_degrees(43.8, 3.78, 900.0)
}

/// Wind from the north-west at 6 m/s, and air that rises at 2 m/s to the east of the start.
fn windy(position: DVec3) -> DVec3 {
    let frame = Frame::at(place());
    let l = frame.to_local(position);
    let up = 2.0 * (l.x / 300.0).clamp(0.0, 1.0);
    frame.axes * DVec3::new(4.24, up, 4.24)
}

/// Bank to the right and nose above the horizon, degrees.
fn attitude(f: &Flight) -> [f64; 2] {
    let axes = Frame::at(Geodetic::from_ecef(f.state.position)).axes.transpose();
    let (right, nose) = (axes * (f.state.attitude * DVec3::X), axes * (f.state.attitude * DVec3::NEG_Z));
    let level = nose.cross(DVec3::Y).normalize();
    [(-right.y).atan2(right.dot(level)).to_degrees(), nose.y.asin().to_degrees()]
}

/// Straight on for a while, then circles to the right, then straight again. `seen` gets every picture.
fn fly(seconds: f64, air: &impl Air, mut seen: impl FnMut(&Flight)) -> Recording {
    let mut f = Flight::new(twin_iii(), place(), 1.0, 28.0, air);
    let mut hands = Hands::new(&f);
    let mut recording = Recording::default();
    let mut bank = 0.0;
    for i in 0..(seconds / DT) as usize {
        let t = i as f64 * DT;
        let wanted = if (20.0..seconds - 30.0).contains(&t) { 32.0 } else { 0.0 };
        let key = if bank < wanted - 1.0 {
            1.0
        } else if bank > wanted + 1.0 {
            -1.0
        } else {
            0.0
        };
        let [right, back] = hands.stick([key, 0.0], &f, DT);
        (f.controls.aileron, f.controls.elevator) = (right, back);
        f.controls.rudder = feet(right, &f);
        f.advance(DT, air);
        bank = attitude(&f)[0];
        recording.follow(&f);
        seen(&f);
    }
    recording
}

#[test]
fn a_flight_is_shown_again_as_it_was() {
    let mut seen = Vec::new();
    let mut recording = fly(60.0, &windy, |f| {
        let shown =
            [f.readings.indicated_airspeed, f.instruments.vario, f.instruments.vane, f.instruments.altitude];
        seen.push((f.time, f.state.clone(), attitude(f), shown, f.tips()));
    });
    recording.about = "{\"glider\":\"twin3\",\"runway\":\"Montpellier - Méditerranée\"}".into();
    assert!((recording.length() - 60.0).abs() < 2.0 * EVERY);
    // Through a file.
    let mut file = Vec::new();
    recording.write(&mut file).unwrap();
    println!("{:.1} MB for each hour", file.len() as f64 / 60.0 * 3600.0 / 1e6);
    let again = Recording::read(&mut file.as_slice()).unwrap();
    assert_eq!(again.about, recording.about);
    assert_eq!(Recording::read_about(&mut file.as_slice()).unwrap(), recording.about);
    assert_eq!(again.moments.len(), recording.moments.len());

    let mut f = Flight::new(twin_iii(), place(), 0.0, 28.0, &StillAir);
    f.show(&again.at(0.0).unwrap(), 0.0, &windy);
    let mut worst = [0.0f64; 5];
    for (time, state, [bank, nose], shown, tips) in seen.iter().filter(|s| s.0 < again.length()) {
        f.show(&again.at(*time).unwrap(), DT, &windy);
        let now = attitude(&f);
        let off = [
            f.state.position.distance(state.position),
            (now[0] - bank).abs().max((now[1] - nose).abs()),
            (f.readings.indicated_airspeed - shown[0]).abs(),
            if *time > 10.0 {
                (f.instruments.vario - shown[1]).abs().max((f.instruments.vane - shown[2]).abs())
            } else {
                0.0
            },
            // The hands of this pilot shake the ailerons, and the wings answer ten times a second: that is lost.
            (f.tips()[0] - tips[0]).abs(),
        ];
        worst = std::array::from_fn(|i| worst[i].max(off[i]));
    }
    println!("at worst {worst:.4?}: metres, degrees, m/s, m/s of climb, metres of wing");
    assert!(worst[0] < 0.02 && worst[1] < 0.3 && worst[2] < 0.1 && worst[3] < 0.15 && worst[4] < 0.12);
}

/// Somebody stops a replay and flies on from there: the glider goes where it went, but for the stick, which was only
/// kept ten times a second.
#[test]
fn the_pilot_can_take_over() {
    let recording = fly(40.0, &windy, |_| ());
    let mut f = Flight::new(twin_iii(), place(), 0.0, 28.0, &StillAir);
    for from in [10.0, 25.0] {
        f.show(&recording.at(from).unwrap(), 0.0, &windy);
        f.take_over();
        while f.time < from + 3.0 {
            let c = recording.at(f.time).unwrap().controls;
            f.controls = c;
            f.advance(DT, &windy);
        }
        let there = recording.at(f.time).unwrap();
        let away = f.state.position.distance(there.position);
        println!("after 3 s, {away:.2} m from where it went");
        assert!(away < 2.5 && f.damage().is_none());
    }
}

#[test]
fn damaged_files_are_refused() {
    let recording = fly(3.0, &StillAir, |_| ());
    let mut file = Vec::new();
    recording.write(&mut file).unwrap();
    for length in (0..file.len()).step_by(37) {
        assert!(Recording::read(&mut &file[..length]).is_err());
    }
    for i in (0..file.len()).step_by(13) {
        let mut file = file.clone();
        file[i] = 0xFF;
        // It may still be a flight, but reading it ends.
        if let Ok(other) = Recording::read(&mut file.as_slice()) {
            other.at(1.0);
        }
    }
}

/// Writes an IGC file, reads it, and works out from the bare track what the glider did.
#[test]
fn igc_files_tell_the_flight_again() {
    let mut truth = Vec::new();
    let recording = fly(240.0, &windy, |f| {
        truth.push((f.time, f.state.position, attitude(f), f.readings, f.wind()));
    });
    let about =
        igc::About { date: [2026, 6, 21], hour: 23.98, glider: "Grob G 103 C Twin III", version: "0.1.0" };
    let text = igc::write(&recording, &about, |_, place| standard(place.height).0);
    println!("{}", text.lines().take(14).collect::<Vec<_>>().join("\n"));
    assert!(text.lines().filter(|l| l.starts_with('B')).all(|l| l.len() == 38));
    let track = igc::read(&text).expect("a flight");
    assert_eq!((track.date, track.glider.as_str()), (Some([2026, 6, 21]), about.glider));
    assert_eq!(igc::glider_called(&track.glider), Some("twin3"));
    // Goes on after midnight.
    assert!((track.length() - 239.0).abs() < 2.0, "{}", track.length());

    // A weather service that is wrong by 7 m/s must not matter where the glider circles.
    for said in [None, Some(&(|height: f64| [5.0, height / 200.0]) as &dyn Fn(f64) -> [f64; 2])] {
        same_flight(&track, about.hour, said, &truth);
    }
}

/// Time, place, attitude, readings and wind of a flight.
type Truth = (f64, DVec3, [f64; 2], soaring_core::flight::Readings, DVec3);

fn same_flight(track: &igc::Track, hour: f64, said: Option<&dyn Fn(f64) -> [f64; 2]>, truth: &[Truth]) {
    let begin = track.hour() * 3600.0 - hour * 3600.0;
    let again = track.fly(twin_iii(), |_, _| Some(200.0), said);
    let mut f = Flight::new(twin_iii(), place(), 0.0, 28.0, &StillAir);
    // Mean and worst, while circling: metres, bank, km/h, wind, lift.
    let (mut mean, mut worst, mut count) = ([0.0f64; 5], [0.0f64; 5], 0.0);
    for (time, position, [bank, _], readings, wind) in truth {
        let t = time - begin;
        // Each change takes a few seconds to show.
        if !(40.0..200.0).contains(time) || t > again.length() {
            continue;
        }
        f.show(&again.at(t).unwrap(), DT, &StillAir);
        let met = f.wind();
        let off = [
            f.state.position.distance(*position),
            (attitude(&f)[0] - bank).abs(),
            (f.readings.indicated_airspeed - readings.indicated_airspeed).abs() * 3.6,
            (met - *wind).with_y(0.0).length(),
            (met.y - wind.y).abs(),
        ];
        count += 1.0;
        mean = std::array::from_fn(|i| mean[i] + off[i]);
        worst = std::array::from_fn(|i| worst[i].max(off[i]));
    }
    let mean = mean.map(|m| m / count);
    println!("mean {mean:.2?}\nworst {worst:.2?}\nmetres, degrees of bank, km/h, m/s of wind, m/s of lift");
    assert!(mean[0] < 3.0 && mean[1] < 4.0 && mean[2] < 5.0 && mean[3] < 0.8 && mean[4] < 0.4);
}

#[test]
fn strange_igc_files_do_no_harm() {
    let recording = fly(20.0, &StillAir, |_| ());
    let about = igc::About { date: [2026, 1, 1], hour: 10.0, glider: "", version: "" };
    let text = igc::write(&recording, &about, |_, place| standard(place.height).0);
    assert!(igc::read("").is_none() && igc::read("HFDTE\nB\n\u{e9}\u{e9}\u{e9}").is_none());
    // One fix far away, one line twice, and one cut short.
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let b = lines.iter().position(|l| l.starts_with('B')).unwrap();
    lines[b + 5] = "B1000054900000N00100000EA0050000500000".into();
    lines[b + 8] = lines[b + 7].clone();
    lines[b + 9].truncate(17);
    let track = igc::read(&lines.join("\n")).unwrap();
    assert!(track.fixes.windows(2).all(|f| f[1].time > f[0].time && (f[1].lat - f[0].lat).abs() < 0.01));
    // A recorder that writes every 12 s only, over ground that nobody knows.
    let slow: Vec<_> = track.fixes.iter().step_by(4).copied().collect();
    let slow = igc::Track { fixes: slow, ..track };
    let flight = slow.fly(twin_iii(), |_, _| None, None);
    assert!(
        flight
            .moments
            .iter()
            .all(|m| m.position.is_finite() && m.attitude.is_normalized() && m.flow.is_finite())
    );
}

/// The rope and the aeroplane are kept too, until some time after the glider has left them.
#[test]
fn a_tow_is_seen_again_with_its_aeroplane() {
    let start = Geodetic::from_degrees(43.8, 3.78, 0.0);
    let field = || Box::new(Plain { height: 0.0, surface: SHORT_GRASS });
    let mut f = Flight::new(twin_iii(), Geodetic { height: 500.0, ..start }, 0.0, 30.0, &StillAir);
    f.stand(start.lat, start.lon, 0.0, field());
    let mut launch = Launch::tow(&f.airframe.glider, start, 0.0, 500.0, &f.state, field().as_ref());
    launch.ready();
    f.launch = Some(launch);
    let mut hands = Hands::new(&f);
    let mut kept = Recording::default();
    let mut there = Vec::new();
    while f.time < 60.0 {
        if f.time > 50.0 {
            f.launch.as_mut().unwrap().release();
        }
        let [right, back] = hands.stick([0.0; 2], &f, 1.0 / 60.0);
        (f.controls.aileron, f.controls.elevator) = (right, back);
        f.controls.rudder = feet(right, &f);
        f.advance(1.0 / 60.0, &StillAir);
        kept.follow(&f);
        let launch = f.launch.as_ref().unwrap();
        there.push((
            f.time,
            launch.holds().then(|| launch.tug().unwrap().hook()),
            launch.tug().unwrap().position,
        ));
    }
    let mut file = Vec::new();
    kept.write(&mut file).unwrap();
    let kept = Recording::read(&mut file.as_slice()).unwrap();
    for (time, rope, tug) in there.into_iter().filter(|t| (1.0..kept.length()).contains(&t.0)) {
        let m = kept.at(time).unwrap();
        let off = m.tug.unwrap().0.distance(tug);
        assert!(off < 0.1, "{time}: {off}");
        // The moment of the release is only known to a tenth of a second.
        if (time - 50.0).abs() > 0.2 {
            assert_eq!(m.cable.is_some(), rope.is_some(), "{time}");
            assert!(m.cable.zip(rope).is_none_or(|(a, b)| a.distance(b) < 0.1), "{time}");
        }
    }
}
