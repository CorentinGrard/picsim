//! The cable of a winch, or the rope behind a tow plane.
//!
//! A chain of masses joined by springs that only pull. Its weight, the air that blows across it and the ground it
//! lies on give it its curve, as in \[S\] C. Santel, "Numeric Simulation of a Glider Winch Launch", RWTH Aachen, 2008.

use glam::DVec3;

/// What a cable is made of.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    /// kg/m, and diameter, metres.
    pub mass: f64,
    pub thick: f64,
    /// Pull that would double its length, N, and pull for each stretching of its own length in a second, N·s.
    pub stiffness: f64,
    pub damping: f64,
}

/// Synthetic winch cable, 5 mm \[S\].
pub const WINCH: Kind = Kind { mass: 0.0188, thick: 0.005, stiffness: 789_000.0, damping: 306.0 };
/// Polypropylene rope of 12 mm. Mass as sold. Stretch and damping estimated: a glider swings behind it every 3 s, a
/// little less each time.
pub const ROPE: Kind = Kind { mass: 0.065, thick: 0.012, stiffness: 110_000.0, damping: 7_500.0 };

/// Drag across a round cable, by its thickness \[S\], and along it, by its surface.
const ACROSS: f64 = 1.3;
const ALONG: f64 = 0.01;
/// Friction on grass, for each newton it presses. Estimated.
const FRICTION: f64 = 0.4;
/// What hangs at the end that let go: rings and a small parachute on a winch cable. Mass, kg, and drag area, m².
const RINGS: (f64, f64) = (3.0, 1.2);
/// The spring of a short piece swings faster than a step of the flight can follow.
const PARTS: usize = 8;

/// One end: where something holds it, and how fast that moves. Free if nothing does.
pub type End = Option<(DVec3, DVec3)>;

#[derive(Clone, Debug)]
pub struct Cable {
    kind: Kind,
    /// From the glider on, earth-centred.
    places: Vec<DVec3>,
    speeds: Vec<DVec3>,
    winds: Vec<DVec3>,
    /// Length of each piece without any pull, metres.
    lengths: Vec<f64>,
    /// Pull in each piece, N, and at both ends on average over the last step.
    pulls: Vec<f64>,
    ends: [f64; 2],
    /// Wound in at the far end during the next step, metres.
    winds_in: f64,
    /// Length of a whole piece.
    whole: f64,
    parachute: bool,
}

impl Cable {
    /// Laid straight from one place to another, in this many pieces, a little longer than needed.
    pub fn new(kind: Kind, from: DVec3, to: DVec3, slack: f64, pieces: usize) -> Self {
        let whole = (from.distance(to) + slack) / pieces as f64;
        Self {
            kind,
            places: (0..=pieces).map(|i| from.lerp(to, i as f64 / pieces as f64)).collect(),
            speeds: vec![DVec3::ZERO; pieces + 1],
            winds: vec![DVec3::ZERO; pieces + 1],
            lengths: vec![whole; pieces],
            pulls: vec![0.0; pieces],
            ends: [0.0; 2],
            winds_in: 0.0,
            whole,
            parachute: false,
        }
    }

    pub fn places(&self) -> &[DVec3] {
        &self.places
    }

    /// Without any pull, metres.
    pub fn length(&self) -> f64 {
        self.lengths.iter().sum()
    }

    /// Pull on each end, N, towards the rest of the cable.
    pub fn pulls(&self) -> [DVec3; 2] {
        let last = self.pulls.len();
        let towards = |from: usize, to: usize| (self.places[to] - self.places[from]).normalize_or_zero();
        [towards(0, 1) * self.ends[0], towards(last, last - 1) * self.ends[1]]
    }

    /// Asks what wind blows on it. Not needed at each step.
    pub fn feel(&mut self, wind: impl Fn(DVec3) -> DVec3) {
        for (place, felt) in self.places.iter().zip(&mut self.winds) {
            *felt = wind(*place);
        }
    }

    /// The wind at the glider's end, as it was felt last.
    pub fn wind(&self) -> DVec3 {
        self.winds[0]
    }

    /// Opens the parachute at the glider's end, which nothing holds any more.
    pub fn open_parachute(&mut self) {
        self.parachute = true;
    }

    /// Winds in this many metres at the far end during the next step, or lets them out if negative. Returns false once
    /// it is all in.
    pub fn wind_in(&mut self, metres: f64) -> bool {
        self.winds_in = metres;
        let last = self.lengths.len() - 1;
        // Pieces shorter than half would swing too fast.
        if self.lengths[last] - metres < 0.5 * self.whole {
            if last == 0 {
                self.winds_in = 0.0;
                return false;
            }
            let rest = self.lengths.pop().unwrap();
            self.pulls.pop();
            self.lengths[last - 1] += rest;
            self.places.remove(last);
            self.speeds.remove(last);
            self.winds.remove(last);
        }
        true
    }

    /// Lets a step go by. `up` is the vertical there, `density` that of the air, and `ground` says how far a place is
    /// above the ground.
    pub fn step(&mut self, ends: [End; 2], up: DVec3, density: f64, ground: impl Fn(DVec3) -> f64, dt: f64) {
        let n = self.places.len();
        // The ends move steadily to where they are now.
        for (i, end) in [0, n - 1].into_iter().zip(ends) {
            if let Some((place, speed)) = end {
                (self.places[i], self.speeds[i]) = (place - speed * dt, speed);
            }
        }
        let below: Vec<f64> = self.places.iter().map(|p| ground(*p)).collect();
        // Weight and wind change slowly.
        let mut steady = vec![DVec3::ZERO; n];
        let mut masses = vec![0.0; n];
        for i in 0..n {
            let pieces = [i.checked_sub(1), (i + 1 < n).then_some(i)];
            let long: f64 = pieces.iter().flatten().map(|&p| self.lengths[p] / 2.0).sum();
            masses[i] = self.kind.mass * long;
            let along =
                (self.places[(i + 1).min(n - 1)] - self.places[i.saturating_sub(1)]).normalize_or_zero();
            let air = self.winds[i] - self.speeds[i];
            let (sliding, across) = (along * air.dot(along), air - along * air.dot(along));
            let press = 0.5 * density * self.kind.thick * long;
            steady[i] = across * across.length() * press * ACROSS
                + sliding * sliding.length() * press * std::f64::consts::PI * ALONG;
            if i == 0 && self.parachute {
                masses[i] += RINGS.0;
                steady[i] += air * air.length() * 0.5 * density * RINGS.1;
            }
            steady[i] -= up * masses[i] * crate::flight::GRAVITY;
        }
        let small = dt / PARTS as f64;
        // Little by little, or the drum would feel a jerk at each step.
        let winds_in = std::mem::take(&mut self.winds_in) / PARTS as f64;
        self.ends = [0.0; 2];
        for _ in 0..PARTS {
            self.lengths[n - 2] -= winds_in;
            for i in 0..n - 1 {
                let apart = self.places[i + 1] - self.places[i];
                let now = apart.length();
                let mut parting = (self.speeds[i + 1] - self.speeds[i]).dot(apart / now.max(1e-6));
                if i == n - 2 {
                    parting += winds_in / small;
                }
                let long = self.lengths[i];
                // Damping that a step this long can follow.
                let rate = self.kind.damping.min(0.4 * self.kind.mass * long * long / small) / long;
                let pull = self.kind.stiffness * (now - long) / long + rate * parting;
                self.pulls[i] = if now > long { pull.max(0.0) } else { 0.0 };
            }
            self.ends[0] += self.pulls[0] / PARTS as f64;
            self.ends[1] += self.pulls[n - 2] / PARTS as f64;
            for i in 0..n {
                let held = if i == 0 {
                    ends[0]
                } else if i == n - 1 {
                    ends[1]
                } else {
                    None
                };
                if held.is_none() {
                    let mut force = steady[i];
                    if i + 1 < n {
                        force += (self.places[i + 1] - self.places[i]).normalize_or_zero() * self.pulls[i];
                    }
                    if i > 0 {
                        force +=
                            (self.places[i - 1] - self.places[i]).normalize_or_zero() * self.pulls[i - 1];
                    }
                    let mut speed = self.speeds[i] + force / masses[i] * small;
                    if below[i] <= 0.0 {
                        // It lies there, and rubs.
                        let lifts = speed.dot(up);
                        let slides = speed - up * lifts;
                        let holds = FRICTION * crate::flight::GRAVITY * small;
                        speed = slides * (1.0 - holds / slides.length().max(holds)) + up * lifts.max(0.0);
                    }
                    self.speeds[i] = speed;
                }
                self.places[i] += self.speeds[i] * small;
            }
        }
        for (i, end) in [0, n - 1].into_iter().zip(ends) {
            if let Some((place, _)) = end {
                self.places[i] = place;
            }
        }
        for i in 1..n {
            if below[i] < 0.0 {
                self.places[i] -= up * below[i];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 240.0;

    /// A rope that hangs between two poles takes the shape of a catenary.
    #[test]
    fn it_hangs_as_a_catenary() {
        let (from, to) = (DVec3::ZERO, DVec3::new(50.0, 0.0, 0.0));
        let kind = Kind { damping: 20.0, ..ROPE };
        let mut cable = Cable::new(kind, from, to, 1.0, 16);
        for _ in 0..240 * 60 {
            cable.step([Some((from, DVec3::ZERO)), Some((to, DVec3::ZERO))], DVec3::Y, 1.2, |_| 1.0, DT);
        }
        let sag = -cable.places().iter().map(|p| p.y).fold(0.0, f64::min);
        // Length 2 a sinh(25 / a) = 51 m, so a = 72.3 m. Sag a (cosh(25 / a) - 1), pull along a times its weight.
        let a: f64 = 72.3;
        let expected = a * ((25.0 / a).cosh() - 1.0);
        println!("sag {sag:.2} m, expected {expected:.2} m");
        assert!((sag - expected).abs() < 0.03 * expected);
        let level = cable.pulls()[0].x;
        assert!((level - a * ROPE.mass * crate::flight::GRAVITY).abs() < 0.05 * level, "{level}");
    }

    #[test]
    fn it_winds_in_and_falls_to_the_ground() {
        let (glider, winch) = (DVec3::new(0.0, 300.0, 0.0), DVec3::new(500.0, 0.0, 0.0));
        let mut cable = Cable::new(WINCH, glider, winch, 2.0, 12);
        cable.open_parachute();
        let mut seconds = 0.0;
        while cable.wind_in(15.0 * DT) {
            cable.feel(|_| DVec3::new(-5.0, 0.0, 0.0));
            cable.step([None, Some((winch, DVec3::ZERO))], DVec3::Y, 1.2, |p| p.y, DT);
            assert!(cable.places().iter().all(|p| p.is_finite() && p.y > -0.5), "{:?}", cable.places());
            seconds += DT;
        }
        println!("all in after {seconds:.0} s, with the end at {}", cable.places()[0]);
        assert!(cable.places()[0].distance(winch) < 60.0);
    }
}
