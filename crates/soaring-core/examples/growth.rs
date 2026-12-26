//! How far clouds may grow on the usual day made more and more unstable, and hour by hour on real days.
//!
//! cargo run --release -p soaring-core --example growth -- [files of real days, see `day` in tests/real_day.rs]

use soaring_core::atmosphere::weather::Weather;

mod shared;

fn say(name: String, weather: &Weather) {
    let g = weather.growth();
    println!(
        "{name}: threat {}, energy {:5.0} J/kg, behind {:4.0} J/kg, to {:6.0} m; thermals to {:5.0} m, base {:5.0} m",
        g.threat(),
        g.energy,
        g.stops,
        g.top,
        weather.mixed_to,
        weather.condensation()
    );
}

fn main() {
    let day = Weather {
        day: 198.0,
        temperature: 30.0,
        dew_point: 18.0,
        mixed_to: 1800.0,
        station: 180.0,
        ..Weather::default()
    };
    for part in 0..=10 {
        say(format!("{:3} %", 10 * part), &day.clone().unstable(part as f64 / 10.0));
    }
    for path in std::env::args().skip(1) {
        println!("{path}");
        let course = shared::real(&path, &day);
        for hour in 9..20 {
            say(format!("{hour:3} h"), &course.at(hour as f64));
        }
    }
}
