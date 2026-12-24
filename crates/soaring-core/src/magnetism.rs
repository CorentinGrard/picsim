//! The earth's magnetic field, which a compass follows. It does not point north, and it dips into the ground.

use crate::geo::Geodetic;
use glam::DVec3;

const FIELD: &str = include_str!("../data/igrf14.csv");
const DEGREE: usize = 8;
/// Mean radius the model is made for, metres.
const RADIUS: f64 = 6_371_200.0;

pub struct Magnetism {
    /// Two tables by degree and order, nT.
    g: [[f64; DEGREE + 1]; DEGREE + 1],
    h: [[f64; DEGREE + 1]; DEGREE + 1],
}

impl Magnetism {
    /// The field in a year such as 2026.5.
    pub fn new(year: f64) -> Self {
        let mut field = Self { g: Default::default(), h: Default::default() };
        for line in FIELD.lines().filter(|l| l.starts_with("g,") || l.starts_with("h,")) {
            let f: Vec<&str> = line.split(',').collect();
            let number = |i: usize| f[i].parse::<f64>().expect("a number in igrf14.csv");
            let table = if f[0] == "g" { &mut field.g } else { &mut field.h };
            table[number(1) as usize][number(2) as usize] = number(3) + (year - 2025.0) * number(4);
        }
        field
    }

    /// The field at a place: east, up and south, nT.
    pub fn at(&self, place: Geodetic) -> DVec3 {
        let p = place.to_ecef();
        let r = p.length();
        // Angle from the north pole, and longitude, seen from the middle of the earth.
        let (cos, sin) = (p.z / r, (p.x.hypot(p.y) / r).max(1e-9));
        let lon = p.y.atan2(p.x);
        // Legendre functions with Schmidt's normalisation, and their derivatives.
        let mut f = [[0.0; DEGREE + 1]; DEGREE + 1];
        let mut d = [[0.0; DEGREE + 1]; DEGREE + 1];
        f[0][0] = 1.0;
        let (mut outwards, mut south, mut east) = (0.0, 0.0, 0.0);
        for n in 1..=DEGREE {
            for m in 0..=n {
                if n == m {
                    let k = if n == 1 { 1.0 } else { ((2 * n - 1) as f64 / (2 * n) as f64).sqrt() };
                    f[n][n] = k * sin * f[n - 1][n - 1];
                    d[n][n] = k * (sin * d[n - 1][n - 1] + cos * f[n - 1][n - 1]);
                } else {
                    let root = ((n * n - m * m) as f64).sqrt();
                    let a = (2 * n - 1) as f64 / root;
                    let (old, old_d) = if n >= 2 { (f[n - 2][m], d[n - 2][m]) } else { (0.0, 0.0) };
                    let b = if n >= 2 {
                        (((n - 1) * (n - 1)) as f64 - (m * m) as f64).max(0.0).sqrt() / root
                    } else {
                        0.0
                    };
                    f[n][m] = a * cos * f[n - 1][m] - b * old;
                    d[n][m] = a * (cos * d[n - 1][m] - sin * f[n - 1][m]) - b * old_d;
                }
                let (g, h) = (self.g[n][m], self.h[n][m]);
                let (s, c) = (m as f64 * lon).sin_cos();
                let size = (RADIUS / r).powi(n as i32 + 2);
                outwards += (n + 1) as f64 * size * (g * c + h * s) * f[n][m];
                south -= size * (g * c + h * s) * d[n][m];
                east += size * m as f64 * (g * s - h * c) * f[n][m] / sin;
            }
        }
        // The ground is not quite square to the line from the middle of the earth.
        let tilt = place.lat - (cos / sin).atan();
        let (s, c) = tilt.sin_cos();
        DVec3::new(east, outwards * c - south * s, south * c + outwards * s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against yearly means of observatories: declination, dip and strength.
    #[test]
    fn matches_observatories() {
        let field = Magnetism::new(2025.0);
        for (name, lat, lon, declination, dip, strength) in [
            // Chambon-la-Forêt, France; Hartebeesthoek, South Africa, far from both poles and from Europe.
            ("Chambon-la-Forêt", 48.025, 2.26, 1.9, 63.9, 48_500.0),
            ("Hartebeesthoek", -25.88, 27.71, -20.0, -62.7, 27_800.0),
        ] {
            let b = field.at(Geodetic::from_degrees(lat, lon, 0.0));
            let found = [b.x.atan2(-b.z).to_degrees(), (-b.y).atan2(b.x.hypot(b.z)).to_degrees(), b.length()];
            println!("{name}: declination {:.1}, dip {:.1}, {:.0} nT", found[0], found[1], found[2]);
            assert!((found[0] - declination).abs() < 1.5 && (found[1] - dip).abs() < 1.5);
            assert!((found[2] / strength - 1.0).abs() < 0.03);
        }
    }
}
