//! What the instruments show, which is not quite what the glider does.
//!
//! Each one is fed as in a real cockpit: pressures from the pitot tube, the static holes and the total
//! energy probe on the fin, the field of the earth, and the acceleration of the glider. Their delays,
//! friction and errors follow from how they are built. For example, nothing here says that a compass
//! turns the wrong way when leaving a northerly heading: its card tilts with the turn, and the field dips
//! into the ground.
//!
//! Sources:
//! - \[W\] Winter variometers 5 StV 5, as sold: time constant 3 s with a flask of 0.45 l, range 5 m/s
//! - \[F\] FAA 14 CFR 43, appendix E: friction allowed in altimeters
//! - \[H\] FAA-H-8083-15B, Instrument Flying Handbook, chapter 5: how a turn indicator is built, and that on one marked
//!   "2 MIN TURN", one width of the needle is a turn of 3° per second
//!
//! Other values are estimated.

use crate::air::{self, SEA_LEVEL_DENSITY};
use crate::flight::GRAVITY;
use glam::DVec3;
use std::collections::VecDeque;

/// Delay of the vane variometer \[W\] and of the electronic one, seconds.
const VANE_DELAY: f64 = 3.0;
const ELECTRONIC_DELAY: f64 = 1.5;
/// Where the pins stop the needle of the vane variometer, m/s.
const VANE_STOP: f64 = 5.4;
/// The electronic variometer also shows the mean over this many seconds.
const MEAN_OVER: f64 = 20.0;
/// Air takes a moment to fill the tubes and the capsules, seconds.
const TUBES: f64 = 0.15;
const CAPSULES: f64 = 0.4;
/// Without an engine to shake it, an altimeter's needle sticks until this much is missing, then jumps, metres.
/// \[F\] allows 21 m even at low height; a good one does better.
const STICKS: f64 = 4.0;
/// Period of the compass card in a horizontal field of 23,000 nT, seconds, and how much the liquid damps it,
/// compared with a card that comes back without swinging.
const COMPASS_PERIOD: f64 = 7.0;
const COMPASS_DAMPING: f64 = 0.45;
/// The card can only tilt this much in its case, degrees.
const COMPASS_TILT: f64 = 25.0;
/// Time for the ball to roll through its liquid, seconds, and angle at the end of its tube, degrees.
const BALL_DELAY: f64 = 0.25;
const BALL_END: f64 = 12.0;
/// Turn indicator: how far its gyro rolls over against the spring in a turn of 3° per second, and at most, degrees.
const GYRO_ROLLS: f64 = 6.0;
const GYRO_STOP: f64 = 30.0;
/// How fast the spring would swing it, rad/s, and how much its dashpot damps that, compared with no swinging at all.
const GYRO_SWINGS: f64 = 7.0;
const GYRO_DAMPING: f64 = 0.9;

/// What reaches the instruments at one instant.
pub struct Around {
    /// Static pressure, Pa, and temperature, K.
    pub static_pressure: f64,
    pub temperature: f64,
    /// Speed of the air at the pitot tube and at the probe on the fin, m/s.
    pub airspeed: f64,
    pub at_probe: f64,
    /// Acceleration that the glider feels, in its own axes, m/s². About 9.8 upwards in level flight.
    pub felt: DVec3,
    /// Field of the earth in the glider's axes, nT.
    pub field: DVec3,
    /// Turn rate, glider's axes, rad/s.
    pub rotation: DVec3,
}

/// What the pilot reads.
#[derive(Clone, Debug)]
pub struct Instruments {
    /// Pressure at sea level that the pilot has set on the altimeter, hPa.
    pub subscale: f64,
    /// Airspeed indicator, m/s.
    pub airspeed: f64,
    /// Altimeter, metres.
    pub altitude: f64,
    /// Vane and electronic variometers, m/s, and the mean of the last 20 s.
    pub vane: f64,
    pub vario: f64,
    pub mean: f64,
    /// What the compass shows under its line, degrees.
    pub compass: f64,
    /// Ball, from -1 at the left end of its tube to 1 at the right.
    pub ball: f64,
    /// Turn that the needle of the turn indicator shows, degrees per second, to the right.
    pub turn: f64,
    /// Load, and its two extremes so far, in g.
    pub load: f64,
    pub least: f64,
    pub largest: f64,
    /// Outside air temperature, °C.
    pub temperature: f64,
    /// Pressures inside the capsules, the flasks and the tubes, Pa.
    pitot: f64,
    capsule: f64,
    flasks: [f64; 2],
    moving: bool,
    /// Direction that the card takes for down, and its turn about it: angle and speed.
    down: DVec3,
    card: [f64; 2],
    /// How far the gyro of the turn indicator has rolled over, radians, and how fast it does.
    gyro: [f64; 2],
    climbs: VecDeque<f64>,
    since: f64,
}

impl Instruments {
    pub fn new(a: &Around, subscale: f64) -> Self {
        let probe = a.static_pressure - dynamic(a, a.at_probe);
        let mut instruments = Self {
            subscale,
            airspeed: a.airspeed,
            altitude: 0.0,
            vane: 0.0,
            vario: 0.0,
            mean: 0.0,
            compass: 0.0,
            ball: 0.0,
            turn: 0.0,
            load: 1.0,
            least: 1.0,
            largest: 1.0,
            temperature: a.temperature - 273.15,
            pitot: dynamic(a, a.airspeed),
            capsule: a.static_pressure,
            flasks: [probe; 2],
            moving: false,
            down: -a.felt.normalize_or(DVec3::Y),
            card: [0.0; 2],
            gyro: [0.0; 2],
            climbs: VecDeque::new(),
            since: 0.0,
        };
        instruments.altitude = altitude(a.static_pressure, subscale);
        let (north, _) = instruments.pull(a);
        instruments.card[0] = north;
        for _ in 0..20 {
            instruments.gyro[0] = instruments.gyro_wants(a);
        }
        instruments.step(a, 1e-6);
        instruments
    }

    /// Turns the altimeter's knob: the needle goes there at once.
    pub fn set(&mut self, subscale: f64) {
        self.subscale = subscale;
        self.altitude = altitude(self.capsule, subscale);
    }

    /// What the capsules measure, Pa.
    pub fn static_pressure(&self) -> f64 {
        self.capsule
    }

    /// Starts the variometers as if this climb, m/s, had lasted.
    pub fn settle(&mut self, climb: f64, a: &Around) {
        let weight = density(a) * GRAVITY;
        let probe = a.static_pressure - dynamic(a, a.at_probe);
        self.flasks = [VANE_DELAY, ELECTRONIC_DELAY].map(|delay| probe + climb * weight * delay);
        self.climbs = std::iter::repeat_n(climb, (MEAN_OVER * 4.0) as usize).collect();
        self.mean = climb;
    }

    pub fn step(&mut self, a: &Around, dt: f64) {
        let towards = |now: f64, wanted: f64, delay: f64| now + (wanted - now) * (dt / delay).min(1.0);
        self.pitot = towards(self.pitot, dynamic(a, a.airspeed), TUBES);
        self.airspeed = (2.0 * self.pitot / SEA_LEVEL_DENSITY).sqrt();
        self.temperature = towards(self.temperature, a.temperature - 273.15, 20.0);

        self.capsule = towards(self.capsule, a.static_pressure, CAPSULES);
        let wanted = altitude(self.capsule, self.subscale);
        let missing = (wanted - self.altitude).abs();
        self.moving = if self.moving { missing > 0.5 } else { missing > STICKS };
        if self.moving {
            self.altitude = towards(self.altitude, wanted, 0.12);
        }

        // Air flows between a flask and the probe. The probe's pressure falls by as much as the pitot's
        // rises, so it only knows about total energy: height gained by slowing down does not count.
        let probe = a.static_pressure - dynamic(a, a.at_probe);
        let weight = density(a) * GRAVITY;
        let mut climbs = [0.0; 2];
        for (i, delay) in [VANE_DELAY, ELECTRONIC_DELAY].into_iter().enumerate() {
            climbs[i] = (self.flasks[i] - probe) / (weight * delay);
            self.flasks[i] = towards(self.flasks[i], probe, delay);
        }
        // Thin air pushes the vane less, as through any opening: it shows too little up high. The
        // electronic one corrects for that.
        let thin = (density(a) / SEA_LEVEL_DENSITY).sqrt();
        self.vane = (climbs[0] * thin).clamp(-VANE_STOP, VANE_STOP);
        self.vario = climbs[1];
        self.since += dt;
        if self.since >= 0.25 {
            self.since = 0.0;
            self.climbs.push_back(self.vario);
            if self.climbs.len() as f64 > MEAN_OVER * 4.0 {
                self.climbs.pop_front();
            }
            self.mean = self.climbs.iter().sum::<f64>() / self.climbs.len() as f64;
        }

        self.load = towards(self.load, a.felt.y / GRAVITY, 0.05);
        self.least = self.least.min(self.load);
        self.largest = self.largest.max(self.load);

        let side = (-a.felt.x).atan2(a.felt.y.abs().max(1.0)).to_degrees() / BALL_END;
        self.ball = towards(self.ball, side.clamp(-1.0, 1.0), BALL_DELAY);
        self.turn_card(a, dt);
        self.roll_gyro(a, dt);
    }

    /// Where the spring would hold the gyro of the turn indicator, radians.
    ///
    /// Its axle lies across the glider, in a frame that can only roll. Any turn about what is "up" for the axle rolls
    /// the frame over, away from the turn. In a banked turn the axle therefore stays closer to level than the wings,
    /// and the gyro feels more of the turn than one that is fixed to the glider would.
    fn gyro_wants(&self, a: &Around) -> f64 {
        let (sin, cos) = self.gyro[0].sin_cos();
        let felt = a.rotation.x * sin - a.rotation.y * cos;
        (felt * GYRO_ROLLS / 3.0).clamp(-GYRO_STOP.to_radians(), GYRO_STOP.to_radians())
    }

    fn roll_gyro(&mut self, a: &Around, dt: f64) {
        let [angle, speed] = self.gyro;
        let gain = GYRO_SWINGS * (GYRO_SWINGS * (self.gyro_wants(a) - angle) - 2.0 * GYRO_DAMPING * speed);
        let speed = speed + gain * dt;
        self.gyro = [angle + speed * dt, speed];
        self.turn = self.gyro[0].to_degrees() / GYRO_ROLLS * 3.0;
    }

    /// Where the field pulls the card: angle to the right of the nose, and strength, nT.
    fn pull(&self, a: &Around) -> (f64, f64) {
        let up = -self.down;
        let ahead = (DVec3::NEG_Z - up * DVec3::NEG_Z.dot(up)).normalize_or(DVec3::NEG_Z);
        let right = ahead.cross(up);
        (a.field.dot(right).atan2(a.field.dot(ahead)), a.field.dot(right).hypot(a.field.dot(ahead)))
    }

    fn turn_card(&mut self, a: &Around, dt: f64) {
        // The card hangs below its pivot, so it takes what it feels for the vertical.
        let felt = -a.felt.normalize_or(DVec3::Y);
        let tilt = felt.angle_between(DVec3::NEG_Y);
        let most = COMPASS_TILT.to_radians();
        let wanted =
            if tilt > most { DVec3::NEG_Y.lerp(felt, most / tilt).normalize_or(DVec3::NEG_Y) } else { felt };
        self.down = (self.down + (wanted - self.down) * (dt / 0.3).min(1.0)).normalize_or(DVec3::NEG_Y);
        let (north, strength) = self.pull(a);
        // Angles are seen from the cockpit, which turns: the liquid turns with it only slowly, so the
        // card first stays behind.
        let turning = -a.rotation.dot(-self.down);
        let natural = std::f64::consts::TAU / COMPASS_PERIOD * (strength / 23_000.0).sqrt();
        let [angle, speed] = self.card;
        let off = (north - angle).sin();
        let gain = natural * natural * off - 2.0 * COMPASS_DAMPING * natural * speed;
        let speed = speed + gain * dt;
        // `speed` is that of the card over the ground.
        let angle = angle + (speed - turning) * dt;
        self.card = [angle, speed];
        self.compass = (-angle).to_degrees().rem_euclid(360.0);
    }
}

fn density(a: &Around) -> f64 {
    air::density_of((a.static_pressure, a.temperature))
}

fn dynamic(a: &Around, speed: f64) -> f64 {
    0.5 * density(a) * speed * speed
}

/// Height that an altimeter shows for a pressure, with this pressure set for sea level, hPa.
pub fn altitude(pressure: f64, subscale: f64) -> f64 {
    44_330.8 * (1.0 - (pressure / (subscale * 100.0)).powf(0.190_263))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::standard;

    fn level(height: f64, airspeed: f64) -> Around {
        let (static_pressure, temperature) = standard(height);
        Around {
            static_pressure,
            temperature,
            airspeed,
            at_probe: airspeed,
            felt: DVec3::Y * GRAVITY,
            field: DVec3::new(0.0, -41_000.0, -23_000.0),
            rotation: DVec3::ZERO,
        }
    }

    const DT: f64 = 1.0 / 240.0;

    #[test]
    fn altimeter_follows_the_standard_atmosphere_with_its_subscale() {
        for height in [0.0, 1000.0, 4000.0] {
            let i = Instruments::new(&level(height, 28.0), 1013.25);
            assert!((i.altitude - height).abs() < 3.0, "{} at {height}", i.altitude);
        }
        // One hectopascal is worth 8.3 m near sea level.
        let i = Instruments::new(&level(0.0, 28.0), 1023.25);
        assert!((i.altitude - 83.0).abs() < 2.0, "{}", i.altitude);
    }

    #[test]
    fn altimeter_needle_moves_by_jumps() {
        let mut i = Instruments::new(&level(1000.0, 28.0), 1013.25);
        let (mut still, mut height) = (0, 1000.0);
        for _ in 0..240 * 20 {
            height -= 0.7 * DT;
            let before = i.altitude;
            i.step(&level(height, 28.0), DT);
            still += (i.altitude == before) as usize;
        }
        println!("still {:.0}% of the time", still as f64 / 48.0);
        assert!(still > 240 * 10 && (i.altitude - height).abs() < STICKS + 1.0);
    }

    /// Two thirds of the final reading after one time constant, as the makers define it.
    #[test]
    fn variometers_are_late() {
        let mut i = Instruments::new(&level(1000.0, 28.0), 1013.25);
        let mut height = 1000.0;
        let mut after = [0.0; 2];
        for step in 0..240 * 30 {
            height += 3.0 * DT;
            i.step(&level(height, 28.0), DT);
            if step == 240 * 3 {
                after = [i.vane, i.vario];
            }
        }
        println!("after 3 s {after:.2?}, at last {:.2} and {:.2}, mean {:.2}", i.vane, i.vario, i.mean);
        assert!((after[0] / i.vane - 0.63).abs() < 0.03 && (after[1] / i.vario - 0.86).abs() < 0.03);
        // The vane shows 5% too little at 1000 m.
        assert!((i.vario - 3.0).abs() < 0.05 && (i.vane - 2.86).abs() < 0.05 && (i.mean - 3.0).abs() < 0.05);
    }

    #[test]
    fn a_pull_up_does_not_look_like_lift() {
        let mut i = Instruments::new(&level(1000.0, 45.0), 1013.25);
        let (mut height, mut speed, mut most) = (1000.0, 45.0f64, 0.0f64);
        for _ in 0..240 * 8 {
            // Climbs at 8 m/s with the energy of its speed only.
            height += 8.0 * DT;
            speed = (speed * speed - 2.0 * GRAVITY * 8.0 * DT).sqrt();
            i.step(&level(height, speed), DT);
            most = most.max(i.vario.abs());
        }
        println!("{speed:.0} m/s at the end, up to {most:.2} m/s shown");
        assert!(most < 0.3);
        // A horizontal gust fools it, as in real life.
        for _ in 0..120 {
            i.step(&level(height, speed + 3.0), DT);
        }
        assert!(i.vario > 1.0, "{}", i.vario);
    }

    /// Flies a turn: `rate` in degrees per second to the right, with the bank that goes with it.
    fn turn(from: f64, rate: f64, seconds: f64) -> (Instruments, f64) {
        let speed = 28.0;
        let mut heading = from.to_radians();
        let rate = rate.to_radians();
        let bank = (speed * rate / GRAVITY).atan();
        let around = |heading: f64, bank: f64, rate: f64| {
            // North, seen from the cockpit: to the left when heading right of it.
            let flat = DVec3::new(-heading.sin(), 0.0, -heading.cos()) * 23_000.0 - DVec3::Y * 41_000.0;
            let lean = glam::DQuat::from_rotation_z(bank);
            Around {
                field: lean * flat,
                felt: DVec3::Y * GRAVITY / bank.cos(),
                rotation: lean * DVec3::new(0.0, -rate, 0.0),
                ..level(1000.0, speed)
            }
        };
        let mut i = Instruments::new(&around(heading, 0.0, 0.0), 1013.25);
        for _ in 0..(seconds / DT) as usize {
            heading += rate * DT;
            i.step(&around(heading, bank, rate), DT);
        }
        (i, heading.to_degrees())
    }

    #[test]
    fn compass_shows_the_heading_when_flying_straight() {
        for heading in [0.0, 90.0, 200.0, 315.0] {
            let (i, _) = turn(heading, 0.0, 10.0);
            let off = (i.compass - heading + 540.0).rem_euclid(360.0) - 180.0;
            assert!(off.abs() < 1.0, "{} instead of {heading}", i.compass);
        }
    }

    /// Every student learns it: in the northern hemisphere, a turn from north first shows the other way,
    /// and a turn from south runs ahead.
    #[test]
    fn compass_is_wrong_in_turns() {
        let off = |i: &Instruments, h: f64| (i.compass - h + 540.0).rem_euclid(360.0) - 180.0;
        let (from_north, now) = turn(0.0, 8.0, 2.0);
        println!("from north: {:.0} at {now:.0}", from_north.compass);
        assert!(off(&from_north, now) < -15.0 && from_north.compass > 180.0);
        let (from_south, now) = turn(180.0, 8.0, 2.5);
        println!("from south: {:.0} at {now:.0}", from_south.compass);
        assert!(off(&from_south, now) > 5.0);
    }

    /// One width of the needle, the turn that instrument pilots fly.
    #[test]
    fn turn_indicator_shows_a_standard_turn() {
        for rate in [-3.0, 3.0] {
            let (i, _) = turn(90.0, rate, 5.0);
            println!("{:.2} degrees per second shown, {rate} flown", i.turn);
            assert!((i.turn - rate).abs() < 0.1);
        }
    }

    #[test]
    fn turn_indicator_is_a_little_late() {
        let shown = [0.1, 0.4, 1.5].map(|seconds| turn(90.0, 6.0, seconds).0.turn);
        println!("6 degrees per second, after 0.1, 0.4 and 1.5 s: {shown:.1?}");
        assert!(shown[0] < 2.0 && shown[1] > 3.0 && shown[1] < 5.6 && (shown[2] - 6.0).abs() < 0.3);
    }

    /// Because its gyro rolls over, it feels more of a steep turn than the part of it about the glider's own axis.
    #[test]
    fn turn_indicator_rolls_towards_level_in_a_steep_turn() {
        let rate = 12.0;
        let bank = (28.0 * f64::to_radians(rate) / GRAVITY).atan();
        let (i, _) = turn(90.0, rate, 5.0);
        println!("{rate} flown with {:.0} degrees of bank: {:.1} shown", bank.to_degrees(), i.turn);
        assert!(i.turn > rate * bank.cos() + 0.8 && i.turn < rate);
        // A tight circle in a thermal is more than it can show.
        let (i, _) = turn(90.0, 20.0, 5.0);
        assert!((i.turn - 15.0).abs() < 0.2, "{}", i.turn);
    }

    /// Unlike a turn coordinator, it knows nothing of banking alone, nor of pulling up with the wings level.
    #[test]
    fn turn_indicator_only_feels_turns() {
        for rotation in [DVec3::Z, DVec3::X] {
            let mut i = Instruments::new(&level(1000.0, 28.0), 1013.25);
            for _ in 0..240 {
                i.step(&Around { rotation: rotation * 0.4, ..level(1000.0, 28.0) }, DT);
            }
            assert!(i.turn.abs() < 1e-9, "{}", i.turn);
        }
    }
}
