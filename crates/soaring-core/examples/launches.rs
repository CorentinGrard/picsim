//! Launches the Twin III from every runway of the terrain, both ways, and prints how it went.
//!
//!     cargo run --release -p soaring-core --example launches -- data/terrain/lfnl

use soaring_core::air::StillAir;
use soaring_core::flight::Flight;
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::ground::{Ground, Terrain};
use soaring_core::hands::{Hands, feet};
use soaring_core::launch::{Launch, room};
use soaring_core::tileset::Tileset;
use std::path::Path;
use std::sync::Arc;

fn fly(f: &mut Flight, until: f64) -> String {
    let mut hands = Hands::new(f);
    f.launch.as_mut().unwrap().ready();
    let mut left = None;
    while f.time < 200.0 {
        let [right, back] = hands.stick([0.0; 2], f, 1.0 / 60.0);
        (f.controls.aileron, f.controls.elevator) = (right, back);
        f.controls.rudder = feet(right, f);
        f.advance(1.0 / 60.0, &StillAir);
        if let Some(d) = f.damage() {
            return format!("CRASH after {:.0} s, {} against {}", f.time, d.part, d.on);
        }
        if !f.contacts.touching() && left.is_none() {
            left = Some(f.time);
        }
        let l = f.launch.as_ref().unwrap();
        if !l.holds() || f.readings.clearance > until {
            break;
        }
    }
    format!("{:.0} m after {:.0} s, {:?}", f.readings.clearance, f.time, f.launch.as_ref().unwrap().phase)
}

fn main() {
    let folder = std::env::args().nth(1).expect("the folder of the terrain");
    let tiles = Arc::new(Tileset::open(Path::new(&folder)).unwrap());
    let runways: Vec<_> = tiles.landmarks.runways.clone();
    for (name, r) in &runways {
        for ends in [[0, 1], [1, 0]] {
            let [from, to] = ends.map(|i| r.ends[i]);
            let ground = || Terrain::new(tiles.clone(), runways.iter().map(|r| r.1.clone()).collect());
            let to = Frame::at(from).to_local(to.to_ecef());
            let (heading, length) = (to.x.atan2(-to.z), to.x.hypot(to.z));
            let start = Frame::at(from).to_ecef(glam::DVec3::new(to.x, 0.0, to.z) * (10.0 / length));
            let mut start = Geodetic::from_ecef(start);
            start.height = ground().height(start, 0.0, 0.0);
            let stand = || {
                let mut f =
                    Flight::new(twin_iii(), Geodetic { height: 2000.0, ..start }, heading, 30.0, &StillAir);
                f.controls = Default::default();
                f.stand(start.lat, start.lon, heading, Box::new(ground()));
                f
            };
            let far = room(&ground(), start, heading);
            println!(
                "{name}, heading {:.0}, {length:.0} m of {}, open for {far:.0} m",
                heading.to_degrees().rem_euclid(360.0),
                r.surface.name
            );
            let mut f = stand();
            f.launch = Some(Launch::tow(&f.airframe.glider, start, heading, 600.0, &f.state, &ground()));
            println!("    tow:   {}", fly(&mut f, 250.0));
            let mut f = stand();
            let far = far.max(length);
            f.launch = Some(Launch::winch(&f.airframe.glider, start, heading, far, &f.state, &ground()));
            println!("    winch: {}", fly(&mut f, 900.0));
        }
    }
}
