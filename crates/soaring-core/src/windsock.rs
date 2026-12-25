//! A windsock: which way it points, and how it hangs.
//!
//! Its wide mouth is held open at the top of the pole and faces the wind, and its tail flies away from it. Socks are
//! made so that each stripe lifts with 3 more knots, until all of them fly level at 15 (FAA advisory circular
//! 150/5345-27, "Specification for wind cone assemblies").

use glam::DVec3;

/// Height of the pole and length of the sock, metres, and its stripes.
pub const POLE: f64 = 6.0;
pub const LENGTH: f64 = 2.4;
pub const STRIPES: usize = 5;
/// Wind that lifts one more stripe, m/s: 3 knots.
const EACH: f64 = 1.543;
/// How steeply a stripe without wind hangs, degrees. The mouth is held open by a ring.
const HANGS: f64 = 80.0;
/// Air that must go by before the sock has followed a change, metres. Estimated: about its length.
const FOLLOWS: f64 = 2.5;
/// Slower wind doesn't turn it, m/s.
const TURNS: f64 = 0.4;

#[derive(Clone, Debug, Default)]
pub struct Windsock {
    /// The wind as the sock has followed it so far, towards east and north, m/s.
    wind: Option<[f64; 2]>,
    /// Where the tail points, radians from north to the east.
    towards: f64,
}

impl Windsock {
    /// Lets the wind, towards east and north in m/s, blow on it for a while.
    pub fn blow(&mut self, wind: [f64; 2], seconds: f64) {
        let speed = wind[0].hypot(wind[1]);
        let follows = 1.0 - (-seconds * speed.max(1.0) / FOLLOWS).exp();
        let before = self.wind.unwrap_or(wind);
        let now = [0, 1].map(|i| before[i] + (wind[i] - before[i]) * follows);
        self.wind = Some(now);
        if now[0].hypot(now[1]) > TURNS {
            self.towards = now[0].atan2(now[1]);
        }
    }

    /// Ends of its stripes from the mouth to the tail, from the top of the pole, metres: x east, y up, z south.
    pub fn points(&self) -> [DVec3; STRIPES + 1] {
        let lifted = self.wind.map_or(0.0, |w| w[0].hypot(w[1])) / EACH;
        let away = DVec3::new(self.towards.sin(), 0.0, -self.towards.cos());
        let mut points = [DVec3::ZERO; STRIPES + 1];
        for i in 0..STRIPES {
            let hangs = (HANGS * (1.0 + i as f64 - lifted).clamp(0.0, 1.0)).to_radians();
            let along = away * hangs.cos() - DVec3::Y * hangs.sin();
            points[i + 1] = points[i] + along * (LENGTH / STRIPES as f64);
        }
        points
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wind from a direction in degrees, as pilots give it.
    fn from(degrees: f64, speed: f64) -> [f64; 2] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [-speed * sin, -speed * cos]
    }

    #[test]
    fn the_tail_flies_away_from_the_wind() {
        for degrees in [0.0, 45.0, 90.0, 180.0, 270.0, 320.0] {
            let mut sock = Windsock::default();
            sock.blow(from(degrees + 170.0, 8.0), 1.0);
            for _ in 0..100 {
                sock.blow(from(degrees, 8.0), 0.05);
            }
            let tail = sock.points()[STRIPES];
            // Whoever walks from the tail to the mouth walks into the wind.
            let into = (-tail.x).atan2(tail.z).to_degrees();
            assert!((into - degrees + 540.0).rem_euclid(360.0) - 180.0 < 0.1, "{degrees}: {into}");
            assert!((tail.length() - LENGTH).abs() < 1e-6);
        }
        // Wind from the north blows it to the south.
        let mut sock = Windsock::default();
        sock.blow(from(0.0, 10.0), 1.0);
        assert!(sock.points()[STRIPES].z > 0.99 * LENGTH);
    }

    #[test]
    fn each_stripe_takes_three_knots() {
        for (knots, flat) in [(0.0, 0), (3.0, 1), (9.0, 3), (15.0, 5), (30.0, 5)] {
            let mut sock = Windsock::default();
            sock.blow(from(200.0, knots * 0.5144), 1.0);
            let points = sock.points();
            let level = points.windows(2).filter(|p| (p[1].y - p[0].y).abs() < 0.01).count();
            assert_eq!(level, flat, "{knots} knots");
        }
        // It stays where the last breath left it.
        let mut sock = Windsock::default();
        sock.blow(from(270.0, 5.0), 1.0);
        for _ in 0..200 {
            sock.blow([0.0, 0.0], 0.1);
        }
        let tail = sock.points()[STRIPES];
        assert!(tail.y < -0.95 * LENGTH && tail.x > 0.1, "{tail}");
    }
}
