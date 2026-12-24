//! Prints the glide performance of the Twin III next to the published polar.

use soaring_core::aero::{Airframe, Wake};
use soaring_core::flight::trim;
use soaring_core::glider::twin_iii;

/// km/h and m/s, read from the flight manual's polar as reprinted by R. H. Johnson.
const PUBLISHED: [(f64, f64); 24] = [
    (72.0, 0.77),
    (76.5, 0.656),
    (78.5, 0.648),
    (81.5, 0.638),
    (83.5, 0.643),
    (86.5, 0.661),
    (91.5, 0.696),
    (96.5, 0.737),
    (101.5, 0.772),
    (106.5, 0.836),
    (111.5, 0.910),
    (118.5, 1.027),
    (121.5, 1.077),
    (126.5, 1.165),
    (131.5, 1.273),
    (136.5, 1.368),
    (141.5, 1.522),
    (146.5, 1.718),
    (151.5, 1.885),
    (156.5, 2.078),
    (161.5, 2.253),
    (166.5, 2.438),
    (171.5, 2.646),
    (181.5, 3.095),
];

fn main() {
    let frame = Airframe::new(twin_iii());
    println!("wing area {:.2} m2", frame.wing_area());
    println!("  km/h  published  model   error  glide  angle   trim  airbrakes");
    for (speed, sink) in PUBLISHED {
        let v = speed / 3.6;
        let Some(t) = trim(&frame, v, 1.225, 0.0, &mut Wake::default()) else {
            println!("{speed:6.1}  cannot be held");
            continue;
        };
        let brakes = trim(&frame, v, 1.225, 1.0, &mut Wake::default())
            .map_or("-".into(), |t| format!("1:{:.1}", 1.0 / t.descent.tan()));
        println!(
            "{speed:6.1}  {sink:6.3}  {:7.3}  {:+5.1}%  {:5.1}  {:+5.1}  {:+5.2}  {brakes}",
            t.sink,
            (t.sink / sink - 1.0) * 100.0,
            1.0 / t.descent.tan(),
            t.angle_of_attack.to_degrees(),
            t.trim
        );
    }
}
