//! Automatic pilots try to stay up in the simulated air: two along a ridge, the others in thermals.
//!
//! `cargo run --release -p soaring-core --example soar -- <terrain folder> <folder for prepared air> [minutes] [cell width] [wind from] [hour]`

use glam::DVec3;
use soaring_core::atmosphere::live::{Atmosphere, Detail, Patch, Weather, Wind, prepare};
use soaring_core::atmosphere::region::Region;
use soaring_core::flight::{Flight, GRAVITY};
use soaring_core::geo::{Frame, Geodetic};
use soaring_core::glider::twin_iii;
use soaring_core::ground::Terrain;
use soaring_core::tileset::Tileset;
use std::path::Path;
use std::sync::Arc;

/// North side of Pic Saint-Loup, about 150 m in front of the crest: west end, east end.
const RIDGE: [(f64, f64); 2] = [(43.7781, 3.7930), (43.7800, 3.8090)];

struct Pilot {
    name: String,
    flight: Flight,
    patches: [Arc<Patch>; 2],
    ridge: bool,
    /// On the ridge: which end comes next.
    next: usize,
    circling: bool,
    since: f64,
    /// Climb averaged over about a circle, m/s, and height when the circle began.
    average: f64,
    began: f64,
    last: (f64, f64, f64),
    pull: f64,
    trim: f64,
    /// How fast the climb is getting better, m/s².
    trend: f64,
    highest: f64,
    lowest: f64,
    first: f64,
    climbs: Vec<(f64, f64)>,
    loads: (f64, f64),
}

impl Pilot {
    fn place(&self) -> Geodetic {
        Geodetic::from_ecef(self.flight.state.position)
    }

    fn think(&mut self, dt: f64) {
        let f = &mut self.flight;
        let place = Geodetic::from_ecef(f.state.position);
        let axes = Frame::at(place).axes;
        let local = |v: DVec3| axes.transpose() * v;
        let (right, nose) = (local(f.state.attitude * DVec3::X), local(f.state.attitude * DVec3::NEG_Z));
        let bank = (-right.y).atan2(right.dot(nose.cross(DVec3::Y).normalize())).to_degrees();
        let speed = f.readings.indicated_airspeed * 3.6;
        let track = local(f.state.velocity);
        let vario = f.instruments.vario;
        self.since += dt;
        self.average += (vario - self.average) * dt / 20.0;
        let (wanted, kmh) = if self.ridge {
            let (lat, lon) = RIDGE[self.next];
            let goal = Frame::at(place).to_local(Geodetic::from_degrees(lat, lon, place.height).to_ecef());
            if goal.x.hypot(goal.z) < 250.0 {
                self.next = 1 - self.next;
                self.since = 0.0;
            }
            let error = (goal.x.atan2(-goal.z) - track.x.atan2(-track.z)).to_degrees();
            let mut error = (error + 540.0).rem_euclid(360.0) - 180.0;
            // Always turn away from the ridge: left when leaving the east end, right at the west end.
            if self.since < 12.0 && error.abs() > 90.0 {
                error = if self.next == 0 { -90.0 } else { 90.0 };
            }
            (error.clamp(-40.0, 40.0), 95.0)
        } else if self.circling {
            if self.since > 45.0 && self.average < 0.2 {
                self.circling = false;
                self.climbs.push((self.since, place.height - self.began));
                self.since = 0.0;
            }
            // The old rule: open the turn when the climb gets better, tighten it when it gets worse.
            self.trend += ((vario - self.last.2) / dt - self.trend) * dt / 1.5;
            ((36.0 - 12.0 * self.trend).clamp(24.0, 44.0), 92.0)
        } else {
            if self.since > 8.0 && vario > 1.6 {
                self.circling = true;
                (self.since, self.average, self.began) = (0.0, vario, place.height);
            }
            // Search upwind, or towards the middle when far away.
            let home = Frame::at(place).to_local(Geodetic::from_degrees(43.79, 3.80, 0.0).to_ecef());
            let goal =
                if home.x.hypot(home.z) > 3000.0 { home.x.atan2(-home.z) } else { -20f64.to_radians() };
            let error = (goal - track.x.atan2(-track.z)).to_degrees();
            (((error + 540.0).rem_euclid(360.0) - 180.0).clamp(-30.0, 30.0), 100.0)
        };
        let rolling = (bank - self.last.0) / dt;
        self.last = (bank, speed, vario);
        // Holds the nose where it belongs and lets the speed follow; chasing the speed itself
        // sets off swings, as every student finds out.
        let pitch = nose.y.asin().to_degrees();
        let goal = (-1.0 + (speed - kmh) * 0.25 + self.trim).clamp(-12.0, 10.0);
        self.trim = (self.trim + (speed - kmh) * 0.01 * dt).clamp(-4.0, 6.0);
        let turning = f.state.rotation.x.to_degrees();
        let level_turn =
            (GRAVITY / f.readings.true_airspeed * bank.to_radians().sin() * bank.to_radians().tan())
                .to_degrees()
                .min(25.0);
        let c = &mut f.controls;
        c.aileron = ((wanted - bank) * 0.04 - rolling * 0.03).clamp(-1.0, 1.0);
        c.rudder = (f.readings.sideslip * 0.08 + c.aileron * 0.4).clamp(-1.0, 1.0);
        let hold = (goal - pitch) * 0.03 + (level_turn - turning) * 0.02;
        self.pull = (self.pull + hold * 0.4 * dt).clamp(-0.3, 0.6);
        // Eases the stick before the wing stalls, at about 8 degrees.
        let most = ((7.5 - f.readings.angle_of_attack) * 0.35).clamp(-0.2, 0.8);
        c.elevator = (self.pull + hold).clamp(-0.5, most);
        self.highest = self.highest.max(place.height);
        self.lowest = self.lowest.min(place.height);
        let load = f.readings.load_factor;
        self.loads = (self.loads.0.min(load), self.loads.1.max(load));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, other: f64| args.get(i).map_or(other, |a| a.parse().unwrap());
    let (minutes, width) = (number(2, 8.0), number(3, 40.0));
    let tiles = Arc::new(Tileset::open(Path::new(&args[0])).expect("no terrain"));
    let place = Geodetic::from_degrees(43.79, 3.80, 0.0);
    let cells = (640.0 / width).round() as usize * 16;
    let detail = Detail {
        cells,
        width,
        thickness: 0.75 * width,
        saved: Some(args[1].clone().into()),
        ..Default::default()
    };
    let usual = Weather::default();
    let weather = Weather { wind_from: number(4, usual.wind_from), hour: number(5, usual.hour), ..usual };
    let region = Region::new(tiles.clone(), place, detail.cells, detail.width);
    let wind = Wind::new(&weather.clone().into(), place, region.width());
    let mut air: Atmosphere = prepare(region, weather, &detail, place, |_| true).unwrap();
    println!("air ready: thermals w* {:.1} m/s", air.convective_velocity());

    let starts = [
        (43.7783, 3.7940, 700.0, 80.0, true),
        (43.7795, 3.8040, 620.0, 80.0, true),
        (43.8000, 3.7850, 900.0, 340.0, false),
        (43.7950, 3.8150, 900.0, 340.0, false),
        (43.7700, 3.7800, 900.0, 340.0, false),
        (43.8050, 3.8050, 900.0, 340.0, false),
    ];
    let mut pilots: Vec<Pilot> = starts
        .iter()
        .enumerate()
        .map(|(i, &(lat, lon, height, heading, ridge))| {
            let at = Geodetic::from_degrees(lat, lon, height);
            let patch = Arc::new(Patch::new(&air, at));
            let patches = [patch.clone(), patch];
            let near = wind.near(patches.clone(), air.flow.time, at, None);
            let mut flight = Flight::new(twin_iii(), at, f64::to_radians(heading), 100.0 / 3.6, &near);
            flight.ground = Some(Box::new(Terrain::new(tiles.clone(), vec![])));
            Pilot {
                name: format!("{} {}", if ridge { "ridge" } else { "thermal" }, i + 1),
                flight,
                patches,
                ridge,
                next: 1,
                circling: false,
                since: 5.0,
                average: 0.0,
                began: 0.0,
                last: (0.0, 100.0, 0.0),
                pull: 0.0,
                trim: 0.0,
                trend: 0.0,
                highest: height,
                lowest: height,
                first: height,
                climbs: vec![],
                loads: (1.0, 1.0),
            }
        })
        .collect();
    let mut time = air.flow.time;
    let end = time + minutes * 60.0;
    let mut told = time;
    while time < end {
        air.step(place);
        for p in &mut pilots {
            p.patches = [p.patches[1].clone(), Arc::new(Patch::new(&air, p.place()))];
            let mut now = time;
            while now < air.flow.time {
                let dt = 0.05f64.min(air.flow.time - now);
                p.think(dt.max(0.01));
                let near = wind.near(p.patches.clone(), now, p.place(), p.flight.ground_height());
                p.flight.advance(dt, &near);
                now += dt;
            }
        }
        time = air.flow.time;
        if time - told > 60.0 {
            told = time;
            let line: Vec<String> = pilots
                .iter()
                .map(|p| format!("{:.0}{}", p.place().height, if p.circling { "*" } else { "" }))
                .collect();
            println!("{:4.0} min: heights {}", (time - end) / 60.0 + minutes, line.join("  "));
        }
    }
    for p in &pilots {
        let sink = (p.place().height - p.first) / (minutes * 60.0);
        println!(
            "{}: {:.0} m to {:.0} m, average {sink:+.2} m/s, between {:.0} and {:.0} m, load {:.2} to {:.2} g",
            p.name,
            p.first,
            p.place().height,
            p.lowest,
            p.highest,
            p.loads.0,
            p.loads.1
        );
        if let Some(l) = p.flight.landing {
            println!("    landed, damage: {:?}, {l:.1?}", p.flight.damage());
        }
        for (seconds, gain) in &p.climbs {
            println!("    circled {seconds:.0} s, gained {gain:+.0} m ({:+.1} m/s)", gain / seconds);
        }
    }
}
