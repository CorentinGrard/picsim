//! The colour of the sky and of the haze, from the light that air and particles scatter.
//!
//! Molecules scatter blue light most and spread it evenly; the particles of haze scatter all colours, mostly forwards.
//! Thermals keep haze below the inversion: above it, the air is clear and the top of the haze shows. Light that has
//! bounced several times is added as S. Hillaire does ("A scalable and production ready sky and atmosphere
//! rendering technique", 2020).
//!
//! Light is compared with that of a white sheet that faces the sun above the air. How much the air stops red, green and
//! blue is worked out for the colours of a screen (sRGB), from whole spectra and the response of eyes (Wyman, Sloan
//! and Shirley 2013), not for three single wavelengths: those would tint far things pink.

use std::f64::consts::PI;

const EARTH: f64 = 6_371_000.0;
/// There is hardly any air above, metres.
const TOP: f64 = 70_000.0;
/// Part of the light of a vertical ray that molecules scatter, as an optical depth (Bodhaine and others 1999).
const MOLECULES: [f64; 3] = [0.051, 0.099, 0.239];
/// Height over which there are 2.7 times fewer molecules, metres.
pub const THINS: f64 = 8000.0;
/// The same for what ozone absorbs, around 25 km: 300 Dobson units (Serdyuchenko and others 2014).
const OZONE: [f64; 3] = [0.041, 0.021, 0.0];
/// Haze stops more blue than red: Ångström's law with an exponent of 1.3, usual over land.
const HAZE: [f64; 3] = [0.82, 1.01, 1.33];
/// Part of the light it stops that it scatters, the rest being absorbed: usual over land.
pub const SCATTERED: f64 = 0.93;
/// How much it scatters forwards, from 0 to 1.
pub const FORWARDS: f64 = 0.76;
/// Haze that is left above the inversion, and the heights over which it thins out there, metres. Estimated.
pub const LEFT: f64 = 0.15;
pub const FADES: [f64; 2] = [2500.0, 120.0];
/// Part of the light that land sends back.
const LAND: f64 = 0.12;

type Rgb = [f64; 3];

fn each(f: impl Fn(usize) -> f64) -> Rgb {
    std::array::from_fn(f)
}

/// The haze of a day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    /// Light it stops for each metre below its top.
    pub stops: Rgb,
    /// Height of its top, metres above sea level.
    pub top: f64,
}

impl Haze {
    /// From how far one sees near the ground, metres: where dark hills keep 2% of their contrast (Koschmieder 1924).
    pub fn new(visibility: f64, top: f64) -> Self {
        let all = 3.912 / visibility.max(1000.0);
        let haze = (all - MOLECULES[1] / THINS).max(1e-6);
        Self { stops: HAZE.map(|c| c * haze), top: top.max(100.0) }
    }

    /// Metres of full haze that a vertical ray crosses between sea level and a height.
    pub fn below(&self, z: f64) -> f64 {
        let over = z - self.top;
        if over <= 0.0 {
            return z;
        }
        let [slow, fast] = FADES.map(|f| f * (1.0 - (-over / f).exp()));
        self.top + LEFT * slow + (1.0 - LEFT) * fast
    }

    /// The same for each metre of height, around a height.
    fn there(&self, z: f64) -> f64 {
        let [slow, fast] = FADES.map(|f| (-(z - self.top).max(0.0) / f).exp());
        LEFT * slow + (1.0 - LEFT) * fast
    }
}

/// What molecules stop at sea level, for each metre.
pub fn molecules() -> Rgb {
    MOLECULES.map(|m| m / THINS)
}

/// Light that molecules and haze send in a direction at this cosine from where it was going, compared with the same
/// sent evenly everywhere times 4: Rayleigh, and Cornette and Shanks (1992).
pub fn phases(cos: f64) -> [f64; 2] {
    let g = FORWARDS;
    let haze = 3.0 / 8.0 * (1.0 - g * g) * (1.0 + cos * cos)
        / ((2.0 + g * g) * (1.0 + g * g - 2.0 * g * cos).powf(1.5));
    [3.0 / 16.0 * (1.0 + cos * cos), haze]
}

/// Colour left in sunlight that crosses this many times the air above the sea, with little haze: a tenth of the light.
pub fn sunlight(mass: f64) -> Rgb {
    each(|c| (-(MOLECULES[c] + OZONE[c] + 0.1 * HAZE[c]) * mass).exp())
}

/// How bright a colour looks.
fn bright(c: Rgb) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Lowest angle at which the sky is seen from a height: how far the horizon is below the level, radians.
fn dip(height: f64) -> f64 {
    (2.0 * height.max(1.0) / EARTH).sqrt()
}

/// What a ray meets.
#[derive(Default)]
struct Met {
    /// Sunlight scattered once by molecules and by haze, before `phases`, and light that had bounced before.
    molecules: Rgb,
    haze: Rgb,
    bounced: Rgb,
    /// Light that would come if it were 1 everywhere, and light left at the end.
    even: Rgb,
    left: Rgb,
    /// Cosine of the angle between the sun and the vertical where the ray meets the ground.
    ground: Option<f64>,
}

/// The air of a day.
pub struct Atmosphere {
    pub haze: Haze,
    /// Sunlight left at each height, for each height of the sun.
    sunlight: Table,
    /// Light that has bounced more than once, the mean of all directions.
    bounced: Table,
    /// See `daylight`, for each sine of the height of the sun that `Table` has.
    daylight: Vec<f64>,
}

/// Colours for each height above the sea, closer to each other low down, and each sine of the height of the sun.
struct Table {
    heights: usize,
    suns: usize,
    colours: Vec<Rgb>,
}

impl Table {
    const LOWEST_SUN: f64 = -0.2;

    fn new(heights: usize, suns: usize, colour: impl Fn(f64, f64) -> Rgb) -> Self {
        let height = |i: usize| TOP * (i as f64 / (heights - 1) as f64).powi(2);
        let sun = |j: usize| Self::LOWEST_SUN + (1.0 - Self::LOWEST_SUN) * j as f64 / (suns - 1) as f64;
        let colours = (0..heights * suns).map(|a| colour(height(a / suns), sun(a % suns))).collect();
        Self { heights, suns, colours }
    }

    fn at(&self, height: f64, sun: f64) -> Rgb {
        let row = (height / TOP).clamp(0.0, 1.0).sqrt() * (self.heights - 1) as f64;
        let column =
            ((sun - Self::LOWEST_SUN) / (1.0 - Self::LOWEST_SUN)).clamp(0.0, 1.0) * (self.suns - 1) as f64;
        let (i, j) = ((row as usize).min(self.heights - 2), (column as usize).min(self.suns - 2));
        let (a, b) = (row - i as f64, column - j as f64);
        let from = i * self.suns + j;
        let [p, q, r, s] = [from, from + 1, from + self.suns, from + self.suns + 1].map(|k| self.colours[k]);
        each(|c| (p[c] * (1.0 - b) + q[c] * b) * (1.0 - a) + (r[c] * (1.0 - b) + s[c] * b) * a)
    }
}

impl Atmosphere {
    pub fn new(haze: Haze) -> Self {
        let none = || Table { heights: 2, suns: 2, colours: vec![[0.0; 3]; 4] };
        let mut air = Self { haze, sunlight: none(), bounced: none(), daylight: Vec::new() };
        air.sunlight = Table::new(48, 256, |z, sun| {
            // The edge of the earth is sharp, but the sun is half a degree wide.
            let hidden = -dip(z);
            let shown = ((sun.asin() - hidden) / 0.0093 + 0.5).clamp(0.0, 1.0);
            if shown == 0.0 {
                return [0.0; 3];
            }
            air.follow::<40>(z, sun.max(hidden.sin() + 1e-6), 0.0, 0.0, f64::MAX).left.map(|l| l * shown)
        });
        air.bounced = Table::new(24, 32, |z, sun| {
            const RAYS: usize = 64;
            let (mut once, mut again) = ([0.0; 3], [0.0; 3]);
            for i in 0..RAYS {
                // Evenly spread over a ball (Fibonacci's spiral).
                let up = 1.0 - (2 * i + 1) as f64 / RAYS as f64;
                let round = i as f64 * PI * (3.0 - 5f64.sqrt());
                let flat = ((1.0 - up * up) * (1.0 - sun * sun)).sqrt();
                let met = air.follow::<20>(z, up, sun, up * sun + flat * round.cos(), f64::MAX);
                let ground = air.ground(&met);
                for c in 0..3 {
                    once[c] += ((met.molecules[c] + met.haze[c]) / 4.0 + ground[c]) / RAYS as f64;
                    again[c] += met.even[c] / RAYS as f64;
                }
            }
            each(|c| once[c] / (1.0 - again[c]))
        });
        const SUNS: usize = 64;
        air.daylight = (0..SUNS)
            .map(|i| {
                let sun = Table::LOWEST_SUN + (1.0 - Table::LOWEST_SUN) * i as f64 / (SUNS - 1) as f64;
                air.on_level_ground(sun)
            })
            .collect();
        air
    }

    /// All light on level ground at sea level, from the sun and from the clear sky.
    fn on_level_ground(&self, sun: f64) -> f64 {
        const UP: usize = 12;
        const ROUND: usize = 8;
        let direct = bright(self.sunlight.at(0.0, sun)) * sun.max(0.0);
        let sky = (0..UP * ROUND).map(|i| {
            // Each part of the sky sends as much light down as the others if it is as bright.
            let up = (((i % UP) as f64 + 0.5) / UP as f64).sqrt().asin();
            let round = PI * ((i / UP) as f64 + 0.5) / ROUND as f64;
            let towards = up.sin() * sun + up.cos() * (1.0 - sun * sun).max(0.0).sqrt() * round.cos();
            let [most, haze] = self.direction(0.0, up, round, sun).map(bright);
            most + haze * phases(towards)[1]
        });
        direct + sky.sum::<f64>() / (UP * ROUND) as f64
    }

    /// Light on level ground under a clear sky, compared with that on a sheet that faces the sun above the air: about
    /// 0.8 at noon in summer, and not yet 0 when the sun has just set.
    pub fn daylight(&self, sun: f64) -> f64 {
        let last = self.daylight.len() - 1;
        let at = ((sun - Table::LOWEST_SUN) / (1.0 - Table::LOWEST_SUN)).clamp(0.0, 1.0) * last as f64;
        let i = (at as usize).min(last - 1);
        // Its logarithm goes almost straight down after sunset.
        let [a, b] = [self.daylight[i], self.daylight[i + 1]].map(|l| l.max(1e-12).ln());
        (a + (b - a) * (at - i as f64)).exp()
    }

    /// Light that a ray brings back from the ground.
    fn ground(&self, met: &Met) -> Rgb {
        let Some(sun) = met.ground else { return [0.0; 3] };
        let (direct, around) = (self.sunlight.at(0.0, sun), self.bounced.at(0.0, sun));
        each(|c| met.left[c] * LAND * (direct[c] * sun.max(0.0) + around[c]))
    }

    /// Follows a ray from a height. `up` is the sine of its angle with the ground there, `sun` that of the sun, and
    /// `towards` the cosine of the angle between them. It ends at the ground, above the air, or so `far` away, metres.
    fn follow<const STEPS: usize>(&self, height: f64, up: f64, sun: f64, towards: f64, far: f64) -> Met {
        let from = EARTH + height.max(1.0);
        // Distance to a height, from inside or from outside.
        let cross = |r: f64, side: f64| {
            let inside = from * from * (up * up - 1.0) + r * r;
            (inside >= 0.0).then(|| -from * up + side * inside.sqrt()).filter(|d| *d > 0.0)
        };
        let hit = if up < 0.0 { cross(EARTH, -1.0) } else { None };
        let length = hit.or_else(|| cross(EARTH + TOP, 1.0)).unwrap_or(0.0).min(far);
        let place = |s: f64| {
            let r = (from * from + s * s + 2.0 * from * up * s).sqrt();
            (r - EARTH, (from * sun + s * towards) / r)
        };
        let mut met = Met { left: [1.0; 3], ..Met::default() };
        let (mut last, mut low) = (0.0, place(0.0).0);
        for i in 1..=STEPS {
            let next = length * (i as f64 / STEPS as f64).powi(2);
            let long = next - last;
            let (z, sun_here) = place((last + next) / 2.0);
            let high = place(next).0;
            // Haze has a sharp top: count exactly what lies between two heights.
            let climb = high - low;
            let haze = if climb.abs() > 1.0 {
                (self.haze.below(high) - self.haze.below(low)) / climb
            } else {
                self.haze.there(z)
            };
            let air = (-z / THINS).exp() / THINS;
            let ozone = (1.0 - (z - 25_000.0).abs() / 15_000.0).max(0.0) / 15_000.0;
            let (direct, around) = (self.sunlight.at(z, sun_here), self.bounced.at(z, sun_here));
            for c in 0..3 {
                let molecules = MOLECULES[c] * air * long;
                let particles = self.haze.stops[c] * haze * long;
                let stopped = molecules + particles + OZONE[c] * ozone * long;
                let passes = (-stopped).exp();
                // Light that each part of the step sends, less what the rest of the step stops.
                let seen = met.left[c] * if stopped > 1e-6 { (1.0 - passes) / stopped } else { 1.0 };
                let scattered = molecules + SCATTERED * particles;
                met.molecules[c] += seen * molecules * direct[c];
                met.haze[c] += seen * SCATTERED * particles * direct[c];
                met.bounced[c] += seen * scattered * around[c];
                met.even[c] += seen * scattered;
                met.left[c] *= passes;
            }
            (last, low) = (next, high);
        }
        met.ground = hit.map(|s| place(s).1);
        met
    }

    /// Light from a direction: all of it but the haze that the sun lights, and that before `phases`. `up` is the angle
    /// with the ground at that height, `round` the one with the sun along the ground, and `sun` the sine of its height.
    fn direction(&self, height: f64, up: f64, round: f64, sun: f64) -> [Rgb; 2] {
        let towards = up.sin() * sun + up.cos() * (1.0 - sun * sun).max(0.0).sqrt() * round.cos();
        let met = self.follow::<32>(height, up.sin(), sun, towards, f64::MAX);
        let ground = self.ground(&met);
        let phase = phases(towards)[0];
        [each(|c| met.molecules[c] * phase + met.bounced[c] + ground[c]), met.haze]
    }

    /// The whole sky seen from a height, `WIDE` × 2 `HIGH` colours: what `direction` returns, one above the other.
    /// From left to right, the angle with the sun; from top to bottom, from straight down to straight up, with
    /// most rows close to the horizon.
    pub fn picture(&self, height: f64, sun: f64) -> Vec<[f32; 3]> {
        let mut picture = vec![[0.0; 3]; 2 * WIDE * HIGH];
        for row in 0..HIGH {
            let part = (2 * row + 1) as f64 / HIGH as f64 - 1.0;
            let up = part * part.abs() * (PI / 2.0 + dip(height) * part.signum()) - dip(height);
            for column in 0..WIDE {
                let round = PI * column as f64 / (WIDE - 1) as f64;
                let both = self.direction(height, up, round, sun);
                for (half, colour) in both.iter().enumerate() {
                    picture[(half * HIGH + row) * WIDE + column] = colour.map(|c| c as f32);
                }
            }
        }
        picture
    }

    /// Sunlight in the air around a height, and light that has bounced.
    pub fn light(&self, height: f64, sun: f64) -> [Rgb; 2] {
        [self.sunlight.at(height, sun), self.bounced.at(height, sun)]
    }

    /// The same for the air between an eye at a `height` and what it sees: all that lies below the top of the haze, then all
    /// that lies above it. Shaders have one light for each. Both heights are those that come closest to following each ray:
    /// see the test `air_in_front_of_things_is_as_bright_as_it_should`.
    pub fn lights(&self, height: f64, sun: f64) -> [[Rgb; 2]; 2] {
        let top = self.haze.top;
        [height.clamp(0.0, 0.8 * top), top + 0.5 * (height - top).max(0.0)].map(|z| self.light(z, sun))
    }
}

/// Size of a picture of the sky.
pub const WIDE: usize = 32;
pub const HIGH: usize = 128;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atmosphere::surface::sun_colour;

    fn all(air: &Atmosphere, height: f64, up: f64, round: f64, sun: f64) -> Rgb {
        let [most, haze] = air.direction(height, up, round, sun);
        let towards = up.sin() * sun + up.cos() * (1.0 - sun * sun).sqrt() * round.cos();
        each(|c| most[c] + haze[c] * phases(towards)[1])
    }

    #[test]
    fn sunlight_is_that_of_the_ground() {
        // The same haze: a tenth of the light, from top to bottom.
        let haze = Haze { stops: [1.0; 3], top: 1500.0 };
        let air = Atmosphere::new(Haze { stops: HAZE.map(|c| 0.1 * c / haze.below(TOP)), ..haze });
        for degrees in [10.0f64, 30.0, 60.0] {
            let up = degrees.to_radians().sin();
            let (here, usual) = (air.light(0.0, up)[0], sun_colour(up));
            println!("{degrees}°: {here:.3?}, {usual:.3?}");
            for c in 0..3 {
                assert!((here[c] / usual[c] - 1.0).abs() < 0.12);
            }
        }
    }

    /// Usual figures for a clear sky: about 100,000 lux at noon in summer, 400 at sunset and 3.4 at the end of civil
    /// twilight, when the sun is 6° below the horizon. Sunlight above the air gives 128,000.
    #[test]
    fn it_grows_dark_as_slowly_as_outside() {
        let air = Atmosphere::new(Haze::new(60_000.0, 1500.0));
        let lux = |degrees: f64| 128_000.0 * air.daylight(degrees.to_radians().sin());
        for degrees in [60.0, 30.0, 10.0, 5.0, 0.0, -0.8, -2.0, -4.0, -6.0, -8.0] {
            println!("{degrees:4}°: {:8.1} lux", lux(degrees));
        }
        assert!((85_000.0..115_000.0).contains(&lux(62.0)));
        assert!((250.0..900.0).contains(&lux(-0.8)));
        assert!((1.7..7.0).contains(&lux(-6.0)));
    }

    /// The International Commission on Illumination gives how bright a clear sky is in each direction, compared with
    /// the zenith, from many measurements (CIE S 011, type 12: clear sky with little haze).
    #[test]
    fn a_clear_sky_is_as_bright_as_measured() {
        let air = Atmosphere::new(Haze::new(60_000.0, 1500.0));
        for degrees in [30.0f64, 50.0] {
            let sun = degrees.to_radians();
            let usual = |up: f64, round: f64| {
                let apart = |up: f64| (up.sin() * sun.sin() + up.cos() * sun.cos() * round.cos()).acos();
                let height = |up: f64| 1.0 - (-0.32 / up.sin()).exp();
                let near =
                    |x: f64| 1.0 + 10.0 * ((-3.0 * x).exp() - (-1.5 * PI).exp()) + 0.45 * x.cos().powi(2);
                height(up) * near(apart(up)) / (height(PI / 2.0) * near(PI / 2.0 - sun))
            };
            let zenith = bright(all(&air, 0.0, PI / 2.0, 0.0, sun.sin()));
            let mut off = vec![];
            for up in [5.0f64, 15.0, 30.0, 45.0, 60.0] {
                for round in [45.0f64, 90.0, 135.0, 180.0] {
                    let (up, round) = (up.to_radians(), round.to_radians());
                    let here = bright(all(&air, 0.0, up, round, sun.sin())) / zenith;
                    off.push((here / usual(up, round)).ln().abs());
                    print!("{here:.2}/{:.2} ", usual(up, round));
                }
                println!();
            }
            let mean = off.iter().sum::<f64>() / off.len() as f64;
            println!("sun at {degrees}°: zenith {zenith:.3}, {mean:.2} apart");
            assert!(mean < 0.25);
        }
    }

    /// Light that the shaders add in front of something `there` high and so `far` away, for an eye that is `here`, all in
    /// metres: `look_through_haze` of `haze.gdshaderinc`.
    fn added(air: &Atmosphere, [here, there]: [f64; 2], far: f64, towards: f64, sun: f64) -> Rgb {
        let top = air.haze.top;
        let climb = if (there - here).abs() < 5.0 { 5.0 } else { there - here };
        let there = here + climb;
        let phases = phases(towards);
        let part = |[from, to]: [f64; 2], [direct, around]: [Rgb; 2]| {
            let long = far / climb;
            let thin = THINS * ((-from / THINS).exp() - (-to / THINS).exp()) * long;
            let hazy = (air.haze.below(to) - air.haze.below(from)) * long;
            let of = |c: usize| {
                let (molecules, particles) = (molecules()[c] * thin, air.haze.stops[c] * hazy);
                let stopped = (molecules + particles).max(1e-7);
                let sent = direct[c] * (molecules * phases[0] + SCATTERED * particles * phases[1])
                    + around[c] * (molecules + SCATTERED * particles);
                (sent * (1.0 - (-stopped).exp()) / stopped, (-stopped).exp())
            };
            [each(|c| of(c).0), each(|c| of(c).1)]
        };
        let [low, high] = air.lights(here, sun);
        let below = part([here, there].map(|z| z.min(top)), low);
        let above = part([here, there].map(|z| z.max(top)), high);
        let [front, back] = if here > top { [above, below] } else { [below, above] };
        each(|c| front[0][c] + front[1][c] * back[0][c])
    }

    /// What the shaders add in front of things, with only two lights for the whole way, must come close to what is found by
    /// following the ray. Else far hills don't melt into the sky, which is made in that way.
    #[test]
    fn air_in_front_of_things_is_as_bright_as_it_should() {
        // In the 255 steps of a screen, on which light of 0.5 is white at noon.
        const SHOWN: f64 = 2.0 * 255.0;
        let (mut sum, mut many, mut worst, mut worst_aside) = (0.0, 0.0, 0.0f64, 0.0f64);
        for (sees, top) in [(25e3, 1000.0), (30e3, 1800.0), (60e3, 1900.0), (110e3, 1300.0), (40e3, 3400.0)] {
            let air = Atmosphere::new(Haze::new(sees, top));
            for eye in [400.0, 900.0, 1700.0, 2500.0, 4000.0] {
                for (degrees, round) in
                    [8.0f64, 40.0].into_iter().flat_map(|s| [20.0f64, 90.0, 180.0].map(|r| (s, r)))
                {
                    let (sun, round) = (degrees.to_radians().sin(), round.to_radians());
                    for (far, there) in
                        [5e3, 15e3, 40e3, 80e3, 130e3].into_iter().flat_map(|f| [(f, 200.0), (f, 1200.0)])
                    {
                        // The ground curves away.
                        let up = (there - eye) / far - far / (2.0 * EARTH);
                        if -up * EARTH < far && eye < 0.5 * up * up * EARTH {
                            // The sea hides it.
                            continue;
                        }
                        let towards = up * sun + ((1.0 - up * up) * (1.0 - sun * sun)).sqrt() * round.cos();
                        let met = air.follow::<300>(eye, up, sun, towards, far);
                        let phases = phases(towards);
                        let exact =
                            each(|c| met.molecules[c] * phases[0] + met.haze[c] * phases[1] + met.bounced[c]);
                        let ours = added(&air, [eye, there], far, towards, sun);
                        let off = (0..3).map(|c| (ours[c] - exact[c]).abs()).sum::<f64>() / 3.0 * SHOWN;
                        (sum, many, worst) = (sum + off, many + 1.0, worst.max(off));
                        if round > 0.5 {
                            worst_aside = worst_aside.max(off);
                        }
                    }
                }
            }
        }
        println!("{:.1} of 255 apart, {worst:.0} at most, {worst_aside:.0} away from the sun", sum / many);
        assert!(sum / many < 3.0 && worst < 45.0 && worst_aside < 10.0);
    }

    /// From above the haze too: with one light for the whole way, there was a line between grey hills and a blue sky.
    #[test]
    fn far_hills_melt_into_the_sky() {
        for (sees, top, eye) in [(50e3, 1900.0, 800.0), (25e3, 1000.0, 1700.0), (40e3, 1300.0, 2600.0)] {
            let air = Atmosphere::new(Haze::new(sees, top));
            for (degrees, round) in
                [10.0f64, 50.0].into_iter().flat_map(|s| [30.0f64, 90.0, 180.0].map(|r| (s, r)))
            {
                let sun = degrees.to_radians().sin();
                // A hill 130 km away, and the sky just above.
                let up = (600.0 - eye) / 130e3 - 130e3 / (2.0 * EARTH);
                let towards =
                    up * sun + ((1.0 - up * up) * (1.0 - sun * sun)).sqrt() * round.to_radians().cos();
                let hill = added(&air, [eye, 600.0], 130e3, towards, sun);
                let sky = all(&air, eye, up.asin() + 0.001, round.to_radians(), sun);
                println!("{eye} m, sun at {degrees}°, {round}° from it: sky {sky:.3?}, hill {hill:.3?}");
                assert!((0..3).all(|c| (hill[c] / sky[c] - 1.0).abs() < 0.2));
            }
        }
    }

    #[test]
    fn the_sky_is_darker_and_bluer_above_the_haze() {
        let air = Atmosphere::new(Haze::new(30_000.0, 1900.0));
        let start = std::time::Instant::now();
        let picture = air.picture(1000.0, 0.7);
        println!("{:.0} ms", start.elapsed().as_secs_f64() * 1e3);
        assert!(picture.iter().flatten().all(|c| c.is_finite() && *c >= 0.0));
        let [low, high] = [1000.0, 6000.0].map(|z| all(&air, z, 0.2, PI / 2.0, 0.7));
        println!("{low:.3?} low, {high:.3?} high");
        assert!(bright(high) < 0.8 * bright(low) && high[2] / high[0] > low[2] / low[0]);
    }
}
