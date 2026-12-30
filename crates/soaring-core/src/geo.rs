//! Positions on the earth, and the Web Mercator tile grid.

use glam::{DMat3, DVec3};
use std::f64::consts::PI;

/// WGS84 ellipsoid.
const A: f64 = 6_378_137.0;
const F: f64 = 1.0 / 298.257_223_563;
const E2: f64 = F * (2.0 - F);

/// Latitude and longitude in radians, height in metres.
///
/// Heights come from the terrain data, which counts from mean sea level. The
/// gap with the ellipsoid (about 50 m in France) is ignored: it shifts
/// everything together, so nothing looks or flies differently.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geodetic {
    pub lat: f64,
    pub lon: f64,
    pub height: f64,
}

impl Geodetic {
    pub fn from_degrees(lat: f64, lon: f64, height: f64) -> Self {
        Self { lat: lat.to_radians(), lon: lon.to_radians(), height }
    }

    pub fn to_ecef(self) -> DVec3 {
        let (slat, clat) = self.lat.sin_cos();
        let (slon, clon) = self.lon.sin_cos();
        let n = A / (1.0 - E2 * slat * slat).sqrt();
        DVec3::new(
            (n + self.height) * clat * clon,
            (n + self.height) * clat * slon,
            (n * (1.0 - E2) + self.height) * slat,
        )
    }

    pub fn from_ecef(p: DVec3) -> Self {
        let r = p.truncate().length();
        let mut lat = p.z.atan2(r * (1.0 - E2));
        let mut height = 0.0;
        // Converges to well under a millimetre at any flying altitude.
        for _ in 0..6 {
            let (s, c) = lat.sin_cos();
            let n = A / (1.0 - E2 * s * s).sqrt();
            height = if c.abs() > 1e-3 { r / c - n } else { p.z / s - n * (1.0 - E2) };
            lat = p.z.atan2(r * (1.0 - E2 * n / (n + height)));
        }
        Self { lat, lon: p.y.atan2(p.x), height }
    }
}

/// A local frame touching the earth: x east, y up, z south (Godot's convention).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub origin: DVec3,
    /// Columns are the local axes in earth-centred coordinates.
    pub axes: DMat3,
}

impl Frame {
    pub fn at(g: Geodetic) -> Self {
        let (slat, clat) = g.lat.sin_cos();
        let (slon, clon) = g.lon.sin_cos();
        let east = DVec3::new(-slon, clon, 0.0);
        let up = DVec3::new(clat * clon, clat * slon, slat);
        let south = DVec3::new(slat * clon, slat * slon, -clat);
        Self { origin: g.to_ecef(), axes: DMat3::from_cols(east, up, south) }
    }

    pub fn to_local(&self, ecef: DVec3) -> DVec3 {
        self.axes.transpose() * (ecef - self.origin)
    }

    pub fn to_ecef(&self, local: DVec3) -> DVec3 {
        self.origin + self.axes * local
    }

    /// Rotation and translation that bring coordinates of `other` into this frame.
    pub fn from_other(&self, other: &Frame) -> (DMat3, DVec3) {
        (self.axes.transpose() * other.axes, self.to_local(other.origin))
    }
}

/// One square of the Web Mercator grid. `y` grows southwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    pub z: u32,
    pub x: u32,
    pub y: u32,
}

impl TileId {
    pub fn new(z: u32, x: u32, y: u32) -> Self {
        Self { z, x, y }
    }

    pub fn containing(z: u32, lat: f64, lon: f64) -> Self {
        let (x, y) = mercator(z, lat, lon);
        Self { z, x: x as u32, y: y as u32 }
    }

    pub fn children(self) -> [TileId; 4] {
        let (z, x, y) = (self.z + 1, self.x * 2, self.y * 2);
        [Self::new(z, x, y), Self::new(z, x + 1, y), Self::new(z, x, y + 1), Self::new(z, x + 1, y + 1)]
    }

    pub fn parent(self) -> Option<TileId> {
        (self.z > 0).then(|| Self::new(self.z - 1, self.x / 2, self.y / 2))
    }

    /// The tile so many zooms coarser around this one.
    pub fn up(self, zooms: u32) -> TileId {
        Self::new(self.z - zooms, self.x >> zooms, self.y >> zooms)
    }

    /// Where this tile starts inside one around it, and how wide it is, as parts of that one.
    pub fn part_of(self, around: TileId) -> ([f64; 2], f64) {
        let n = 1u32 << (self.z - around.z);
        ([self.x % n, self.y % n].map(|v| v as f64 / n as f64), 1.0 / n as f64)
    }

    /// Latitude and longitude, in radians, at a fraction of the tile (0,0 is north-west).
    pub fn point(self, u: f64, v: f64) -> (f64, f64) {
        let n = (1u64 << self.z) as f64;
        let lon = (self.x as f64 + u) / n * 2.0 * PI - PI;
        let lat = (PI * (1.0 - 2.0 * (self.y as f64 + v) / n)).sinh().atan();
        (lat, lon)
    }

    /// Position inside the tile, as fractions from its north-west corner.
    pub fn fraction(self, lat: f64, lon: f64) -> (f64, f64) {
        let (x, y) = mercator(self.z, lat, lon);
        (x - self.x as f64, y - self.y as f64)
    }

    /// Width on the ground, in metres, at the middle of the tile.
    pub fn width(self) -> f64 {
        let (lat, _) = self.point(0.5, 0.5);
        2.0 * PI * A * lat.cos() / (1u64 << self.z) as f64
    }
}

/// Position on the Web Mercator square: 0 to 1 eastwards and southwards.
pub fn square(lat: f64, lon: f64) -> (f64, f64) {
    mercator(0, lat, lon)
}

/// Latitude and longitude, in radians, of a position on that square.
pub fn from_square(x: f64, y: f64) -> (f64, f64) {
    TileId::new(0, 0, 0).point(x, y)
}

/// Length of the equator, metres.
pub const EQUATOR: f64 = 2.0 * PI * A;

fn mercator(z: u32, lat: f64, lon: f64) -> (f64, f64) {
    let n = (1u64 << z) as f64;
    ((lon + PI) / (2.0 * PI) * n, (1.0 - lat.tan().asinh() / PI) / 2.0 * n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecef_matches_reference_points() {
        // On the equator and at the pole the answer is the ellipsoid's own radius.
        assert!((Geodetic::from_degrees(0.0, 0.0, 0.0).to_ecef() - DVec3::new(A, 0.0, 0.0)).length() < 1e-6);
        assert!((Geodetic::from_degrees(90.0, 0.0, 0.0).to_ecef().z - 6_356_752.314_245).abs() < 1e-3);
    }

    #[test]
    fn ecef_round_trip_anywhere() {
        for lat in [-89.9, -45.0, 0.0, 43.8008, 89.9] {
            for lon in [-179.0, 0.0, 3.7825, 120.0] {
                for h in [-10.0, 0.0, 182.0, 12_000.0] {
                    let p = Geodetic::from_degrees(lat, lon, h).to_ecef();
                    assert!((Geodetic::from_ecef(p).to_ecef() - p).length() < 1e-4, "{lat} {lon} {h}");
                    assert!((Geodetic::from_ecef(p).height - h).abs() < 1e-4, "{lat} {lon} {h}");
                }
            }
        }
    }

    #[test]
    fn frame_axes_point_east_up_south() {
        let g = Geodetic::from_degrees(43.8008, 3.7825, 182.0);
        let f = Frame::at(g);
        assert!((f.axes.determinant() - 1.0).abs() < 1e-12);
        let north = f.to_local(Geodetic { lat: g.lat + 1e-5, ..g }.to_ecef());
        let east = f.to_local(Geodetic { lon: g.lon + 1e-5, ..g }.to_ecef());
        let up = f.to_local(Geodetic { height: 282.0, ..g }.to_ecef());
        assert!(north.z < -60.0 && north.x.abs() < 1e-3);
        assert!(east.x > 40.0 && east.z.abs() < 1e-2);
        assert!((up - DVec3::new(0.0, 100.0, 0.0)).length() < 1e-6);
    }

    #[test]
    fn tile_numbers_match_the_python_tool() {
        // terrain.py: tile_at(43.8008, 3.7825, 18)
        let t = TileId::containing(18, 43.8008f64.to_radians(), 3.7825f64.to_radians());
        assert_eq!(t, TileId::new(18, 133_826, 95_522));
        let (lat, lon) = t.point(0.25, 0.75);
        let (u, v) = t.fraction(lat, lon);
        assert!((u - 0.25).abs() < 1e-6 && (v - 0.75).abs() < 1e-6);
        assert!((t.width() - 110.3).abs() < 0.2);
    }
}
