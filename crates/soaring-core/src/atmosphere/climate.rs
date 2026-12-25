//! What the sea and the soil are usually like, everywhere on earth and in each month: means of 1991 to 2020 from NOAA.
//! See `tools/climate.py`.

/// For each month, each degree from the north pole, and each degree east of Greenwich: the temperature of the sea, then
/// the moisture of the soil.
static TABLE: &[u8] = include_bytes!("../../data/climate.bin");
const ROWS: usize = 180;
const COLUMNS: usize = 360;
const MONTH: usize = ROWS * COLUMNS;

/// Usual temperature at the surface of the sea, °C. Latitude and longitude in radians. On land, that of the nearest sea.
pub fn sea(day: f64, lat: f64, lon: f64) -> f64 {
    look(0, day, lat, lon) / 6.0 - 5.0
}

/// Usual moisture of the soil: water in it as a part of what it can hold, from 0 to 1. It is what a model of NOAA finds
/// from rain and warmth (Fan and van den Dool 2004).
pub fn soil(day: f64, lat: f64, lon: f64) -> f64 {
    look(12 * MONTH, day, lat, lon) / 255.0
}

/// Between the four nearest places and the two nearest months, each known at its middle.
fn look(from: usize, day: f64, lat: f64, lon: f64) -> f64 {
    let month = (day - 0.5) / 365.25 * 12.0 - 0.5;
    let (north, east) = (89.5 - lat.to_degrees(), lon.to_degrees() - 0.5);
    let place = |month: f64, north: f64, east: f64| {
        let month = month.rem_euclid(12.0) as usize;
        let row = north.clamp(0.0, ROWS as f64 - 1.0) as usize;
        TABLE[from + month * MONTH + row * COLUMNS + east.rem_euclid(COLUMNS as f64) as usize] as f64
    };
    let mut sum = 0.0;
    for corner in 0..8 {
        let of = |at: f64, bit: i32| {
            let up = (corner >> bit & 1) as f64;
            (at.floor() + up, if up > 0.0 { at - at.floor() } else { 1.0 - at + at.floor() })
        };
        let ((m, wm), (n, wn), (e, we)) = (of(month, 0), of(north, 1), of(east, 2));
        sum += wm * wn * we * place(m, n, e);
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seas_and_soils_follow_the_seasons() {
        let at = |lat: f64, lon: f64| (lat.to_radians(), lon.to_radians());
        // Off Montpellier, the table of NOAA has 12.8 °C in February and 22.2 °C in August.
        let (lat, lon) = at(42.5, 4.5);
        assert!((sea(45.0, lat, lon) - 12.8).abs() < 0.6 && (sea(227.0, lat, lon) - 22.2).abs() < 0.6);
        // The southern hemisphere has its summer in January, and nothing jumps at the new year or at Greenwich.
        let (lat, lon) = at(-34.0, 18.0);
        assert!(sea(30.0, lat, lon) > sea(210.0, lat, lon) + 1.0);
        assert!((sea(0.6, lat, lon) - sea(365.7, lat, lon)).abs() < 0.05);
        let (lat, lon) = at(50.0, 0.0);
        assert!((sea(100.0, lat, lon - 1e-6) - sea(100.0, lat, lon + 1e-6)).abs() < 1e-3);
        // The soil is driest at the end of summer in Languedoc, always dry in the Sahara, and wet on the Amazon.
        let (lat, lon) = at(43.75, 3.75);
        assert!(soil(240.0, lat, lon) < 0.75 * soil(45.0, lat, lon));
        assert!(soil(200.0, 0.4, 0.17) < 0.02 && soil(100.0, -0.05, -1.05) > 0.6);
    }
}
