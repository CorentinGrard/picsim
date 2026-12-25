//! Getting off the ground: behind a winch or behind an aeroplane.
//!
//! The glider stands on the runway, hooked on, with a helper at the wing tip. When the pilot is ready, the slack is
//! taken up, then the launch goes. It ends when somebody or something lets go of the cable: the pilot, the hook, which
//! opens by itself when the cable pulls backwards, the weak link, or the tow pilot in danger.
//!
//! The winch driver watches the speed and the climb of the glider, and pulls as much as they need, less and less close
//! to the winch. Figures: \[S\] C. Santel, "Numeric Simulation of a Glider Winch Launch", RWTH Aachen, 2008.

use crate::aero::Load;
use crate::air::Air;
use crate::cable::{Cable, ROPE, WINCH};
use crate::flight::{GRAVITY, State};
use crate::geo::{Frame, Geodetic};
use crate::glider::Glider;
use crate::ground::Ground;
use crate::tug::{Tug, Whirls};
use glam::DVec3;

/// Length of a tow rope, metres. French clubs use 40 to 60.
const TOW_ROPE: f64 = 50.0;
/// The hook under the hull opens by itself when the cable pulls this far from straight ahead, degrees (Tost: 83 ± 7).
const OPENS: f64 = 83.0;
/// The tow pilot lets go of a glider this high above the tug, or this far to the side, degrees, seen from its tail.
const TOO_HIGH: f64 = 28.0;
const TOO_WIDE: f64 = 50.0;
/// Pull that tells that the slack is gone, N, and pause before the launch goes, seconds.
const TIGHT: f64 = 250.0;
const PAUSE: f64 = 1.5;
/// The helper runs along the wing until this speed, m/s, and holds it level this strongly, N·m.
const RUNS: f64 = 4.5;
const HOLDS: f64 = 1_500.0;
/// How long the cable is still followed once it is free, seconds.
const FOLLOWED: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Waits for the pilot.
    Stands,
    /// The slack is being taken up.
    Slack,
    /// Pulls.
    Goes,
    /// Nothing holds the glider any more.
    Free(Why),
}

/// Who or what let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Pilot,
    /// The hook under the hull, over the winch.
    Hook,
    WeakLink,
    /// The cable broke.
    Cable,
    /// The tow pilot, because the glider was too high or too far to the side.
    Tug,
}

/// The winch and its driver.
#[derive(Clone, Debug)]
pub struct Winch {
    pub place: DVec3,
    /// Weight of the glider, N. The driver looks at the list of the club.
    weight: f64,
    /// Pull when the launch goes, and the most once the glider climbs steeply, N.
    pub first: f64,
    pub most: f64,
    /// Speed through the air that suits the glider, m/s, which the pilot calls by radio.
    pub suits: f64,
    /// Speed of the cable on the drum, m/s, now and as the driver is used to.
    speed: f64,
    usual: f64,
    pull: f64,
    /// Speed of the glider through the air as the driver knows it, m/s.
    seen: f64,
}

/// Time that the driver takes to see and to act, seconds.
const ANSWERS: f64 = 0.6;
/// Height of the glider above which it gets the whole pull, metres.
const SAFE: f64 = 60.0;
/// Time in which the driver wants to correct the speed, seconds.
const CORRECTS: f64 = 1.5;
/// Power of the engine at the drum, W, and mass that turns with the drum, kg. Estimated from \[S\].
const POWER: f64 = 180_000.0;
const DRUM: f64 = 250.0;
/// The converter between the engine and the drum pulls less when the drum turns faster: by this part, for a change of
/// the whole speed. Without it, the drum and the glider would swing at both ends of the cable. Estimated. The driver
/// makes up for it in this time, seconds.
const YIELDS: f64 = 2.0;
const MAKES_UP: f64 = 0.5;
/// Fastest that a glider can take cable back, m/s, and height from which the drum lets it, metres. Estimated.
const GIVES: f64 = 10.0;
const UNBRAKED: f64 = 10.0;

pub enum Puller {
    Winch(Winch),
    Tug(Box<Tug>),
}

pub struct Launch {
    pub puller: Puller,
    pub cable: Cable,
    pub phase: Phase,
    /// Height above the start where the cable breaks, for an exercise, metres.
    pub breaks_at: Option<f64>,
    /// Pull that breaks the weak link, N.
    pub link: f64,
    /// Hook in the glider's axes, from the middle of gravity.
    hook: DVec3,
    /// Height of the ground from the start to the winch and beyond, every 10 m, above a level line.
    ground: Vec<f64>,
    start: Frame,
    ahead: DVec3,
    /// Since this phase began, seconds, and steps.
    since: f64,
    steps: usize,
    /// Highest pull so far, N.
    pub hardest: f64,
}

/// Metres between two heights of the ground.
const APART: f64 = 10.0;

/// The longest cable that a winch lays here, metres.
const LONGEST: f64 = 1_000.0;
/// Steepest ground that it is laid on, metres for each metre, and free width that it needs, metres.
const GENTLE: f64 = 0.08;
const FREE: f64 = 8.0;

/// The hook under the hull or, for a tow, the one at the nose, in the glider's axes from the middle of gravity.
pub fn hook(glider: &Glider, tow: bool) -> DVec3 {
    let [height, aft] = glider.hooks()[tow as usize];
    DVec3::new(0.0, height + glider.cg_below, aft - glider.cg_aft)
}

/// How far ahead of the start a winch can stand, metres: as far as the ground stays open and nearly level.
pub fn room(ground: &dyn Ground, start: Geodetic, heading: f64) -> f64 {
    let (east, south) = (heading.sin(), -heading.cos());
    let mut last = ground.height(start, 0.0, 0.0);
    let mut far = 0.0;
    while far < LONGEST {
        let next = far + APART;
        let height = ground.height(start, east * next, south * next);
        let open = ground.surface(start, east * next, south * next).safe_speed.is_infinite();
        let there = Geodetic::from_ecef(Frame::at(start).to_ecef(DVec3::new(east * next, 0.0, south * next)));
        let there = Geodetic { height, ..there };
        if !open || (height - last).abs() > GENTLE * APART || !ground.obstacles(there, FREE).is_empty() {
            break;
        }
        (far, last) = (next, height);
    }
    far
}

impl Launch {
    /// `start` is on the ground, below the middle of the glider, and `heading` in radians. The winch is `away` metres
    /// ahead.
    pub fn winch(
        glider: &Glider,
        start: Geodetic,
        heading: f64,
        away: f64,
        state: &State,
        ground: &dyn Ground,
    ) -> Self {
        let mut launch = Self::new(glider, start, heading, away + 100.0, ground, false);
        let place = start_plus(&launch, away);
        let there = Geodetic::from_ecef(place);
        let place = place + launch.start.axes.y_axis * (ground.height(there, 0.0, 0.0) - there.height + 1.0);
        let weight = glider.mass * GRAVITY;
        launch.puller = Puller::Winch(Winch {
            place,
            weight,
            first: 0.5 * weight,
            // Never close to the weak link, even in gusts.
            most: (1.2 * weight).min(0.68 * launch.link),
            suits: 1.6 * glider.stall / 3.6,
            speed: 0.0,
            usual: 0.0,
            pull: 0.0,
            seen: 0.0,
        });
        launch.cable = Cable::new(WINCH, launch.hook_place(state), place, 2.0, 20);
        launch
    }

    /// Behind an aeroplane, which tows up to `top` metres above the runway.
    pub fn tow(
        glider: &Glider,
        start: Geodetic,
        heading: f64,
        top: f64,
        state: &State,
        ground: &dyn Ground,
    ) -> Self {
        let mut launch = Self::new(glider, start, heading, 1500.0, ground, true);
        let away = TOW_ROPE - glider.hull.nose + 3.0;
        let there = Geodetic::from_ecef(start_plus(&launch, away));
        let there = Geodetic { height: ground.height(there, 0.0, 0.0), ..there };
        let tug = Tug::new(there, heading, top, ground);
        let hook = launch.hook_place(state);
        // A little is left to take up.
        let slack = (TOW_ROPE - hook.distance(tug.hook())).max(0.5);
        launch.cable = Cable::new(ROPE, hook, tug.hook(), slack, 4);
        launch.puller = Puller::Tug(Box::new(tug));
        launch
    }

    fn new(
        glider: &Glider,
        start: Geodetic,
        heading: f64,
        reach: f64,
        ground: &dyn Ground,
        tow: bool,
    ) -> Self {
        let frame = Frame::at(start);
        let ahead = DVec3::new(heading.sin(), 0.0, -heading.cos());
        let heights = (0..(reach / APART) as usize)
            .map(|i| {
                ground.height(start, ahead.x * i as f64 * APART, ahead.z * i as f64 * APART) - start.height
            })
            .collect();
        Self {
            puller: Puller::Winch(Winch {
                place: DVec3::ZERO,
                weight: 0.0,
                first: 0.0,
                most: 0.0,
                suits: 0.0,
                speed: 0.0,
                usual: 0.0,
                pull: 0.0,
                seen: 0.0,
            }),
            cable: Cable::new(WINCH, DVec3::ZERO, DVec3::X, 0.0, 1),
            phase: Phase::Stands,
            breaks_at: None,
            link: glider.weak_link(!tow),
            hook: hook(glider, tow),
            ground: heights,
            start: frame,
            ahead: frame.axes * ahead,
            since: 0.0,
            steps: 0,
            hardest: 0.0,
        }
    }

    fn hook_place(&self, state: &State) -> DVec3 {
        state.position + state.attitude * self.hook
    }

    pub fn tug(&self) -> Option<&Tug> {
        match &self.puller {
            Puller::Tug(tug) => Some(tug),
            _ => None,
        }
    }

    pub fn winch_place(&self) -> Option<DVec3> {
        match &self.puller {
            Puller::Winch(winch) => Some(winch.place),
            _ => None,
        }
    }

    pub fn holds(&self) -> bool {
        !matches!(self.phase, Phase::Free(_))
    }

    /// The pilot shows that all is ready.
    pub fn ready(&mut self) {
        if self.phase == Phase::Stands {
            self.enter(Phase::Slack);
        }
    }

    /// The pilot pulls the yellow handle.
    pub fn release(&mut self) {
        if self.holds() {
            self.let_go(Why::Pilot);
        }
    }

    fn enter(&mut self, phase: Phase) {
        (self.phase, self.since) = (phase, 0.0);
    }

    fn let_go(&mut self, why: Why) {
        self.enter(Phase::Free(why));
        match &mut self.puller {
            Puller::Winch(_) => self.cable.open_parachute(),
            Puller::Tug(tug) => tug.tows = false,
        }
    }

    /// Whether there is nothing left to follow.
    pub fn is_over(&self) -> bool {
        !self.holds() && self.since > FOLLOWED
    }

    /// Pull of the cable on the glider now, N.
    pub fn pull(&self) -> f64 {
        if self.holds() { self.cable.pulls()[0].length() } else { 0.0 }
    }

    /// The disturbed air behind the tug.
    pub fn whirls(&self, place: DVec3, density: f64) -> Option<Whirls> {
        self.tug().filter(|tug| tug.flies()).and_then(|tug| tug.whirls(place, density))
    }

    /// Lets a step go by and returns what the cable and the helper do to the glider, in its own axes.
    pub fn step(
        &mut self,
        state: &State,
        air: &impl Air,
        ground: &dyn Ground,
        on_ground: bool,
        dt: f64,
    ) -> Load {
        self.since += dt;
        self.steps += 1;
        let place = Geodetic::from_ecef(state.position);
        let up = Frame::at(place).axes.y_axis;
        let hook = self.hook_place(state);
        let speed = state.velocity + state.attitude * state.rotation.cross(self.hook);
        let density = crate::air::density_of(air.state(place.height));

        // The other end.
        let pulls = self.cable.pulls();
        let through = (state.velocity - self.cable.wind()).length();
        let holds = self.holds();
        let (phase, since) = (self.phase, self.since);
        let far = match &mut self.puller {
            Puller::Winch(winch) => {
                let line = state.position - winch.place;
                let angle = line.dot(up).atan2((line - up * line.dot(up)).length()).to_degrees();
                let climbs = (state.velocity - self.cable.wind()).dot(up) / through.max(10.0);
                let wound =
                    winch.step(phase, since, pulls[1].length(), through, [line.dot(up), angle, climbs], dt);
                self.cable.wind_in(wound);
                (winch.place, DVec3::ZERO)
            }
            Puller::Tug(tug) => {
                tug.goes = matches!(phase, Phase::Free(_)) || (phase == Phase::Goes && since >= 0.0);
                tug.creeps = phase == Phase::Slack;
                tug.step(if holds { pulls[1] } else { DVec3::ZERO }, air, ground, dt);
                (tug.hook(), tug.velocity)
            }
        };
        if self.steps % 24 == 1 {
            self.cable.feel(|place| air.velocity(place));
        }
        let near = holds.then_some((hook, speed));
        let (start, ahead, heights) = (&self.start, self.ahead, &self.ground);
        self.cable.step(
            [near, Some(far)],
            up,
            density,
            |place| {
                let off = place - start.origin;
                let along = off.dot(ahead) / APART;
                // Beyond what is known, it can only hang.
                let i = along.max(0.0) as usize;
                let Some((a, b)) = heights.get(i).zip(heights.get(i + 1)) else { return f64::INFINITY };
                off.dot(start.axes.y_axis) - (a + (b - a) * (along - i as f64).clamp(0.0, 1.0))
            },
            dt,
        );

        let mut load = Load::default();
        if !holds {
            return load;
        }
        let back = state.attitude.inverse();
        let pull = self.cable.pulls()[0];
        load.add(self.hook, back * pull);
        self.hardest = self.hardest.max(pull.length());

        // The helper.
        let slow = state.velocity.length();
        if on_ground && slow < RUNS {
            let right = state.attitude * DVec3::X;
            let leans = -right.dot(up);
            let part = 1.0 - (slow / RUNS).powi(2);
            let holds = (20_000.0 * leans + 4_000.0 * -state.rotation.z).clamp(-HOLDS, HOLDS);
            load.moment.z += holds * part;
        }

        let along = (back * pull).normalize_or_zero();
        let from_nose = along.dot(DVec3::NEG_Z).clamp(-1.0, 1.0).acos().to_degrees();
        let height = (state.position - self.start.origin).dot(self.start.axes.y_axis);
        let tight = pull.length() > TIGHT;
        match self.phase {
            Phase::Slack if tight && self.since > 1.0 => {
                // Everybody has a last look.
                (self.phase, self.since) = (Phase::Goes, -PAUSE);
            }
            Phase::Goes => {
                let over =
                    matches!(self.puller, Puller::Winch(_)) && pull.length() > 50.0 && from_nose > OPENS;
                let lost = self.is_lost(state, up);
                if pull.length() > self.link {
                    self.let_go(Why::WeakLink);
                } else if self.breaks_at.is_some_and(|at| height > at) {
                    self.let_go(Why::Cable);
                } else if over && height > 20.0 {
                    self.let_go(Why::Hook);
                } else if lost {
                    self.let_go(Why::Tug);
                }
            }
            _ => {}
        }
        load
    }

    /// Whether the tow pilot has to let go: a glider that pulls the tail up or aside takes the tug away from its pilot.
    fn is_lost(&self, state: &State, up: DVec3) -> bool {
        let Puller::Tug(tug) = &self.puller else { return false };
        if !tug.flies() {
            return false;
        }
        let off = state.position - tug.hook();
        let ahead = (tug.velocity - up * tug.velocity.dot(up)).normalize_or_zero();
        let (behind, above, aside) = (-off.dot(ahead), off.dot(up), off.dot(ahead.cross(up)));
        // The tug climbs, which a glider in the right place follows.
        let above = above + behind * tug.velocity.dot(up) / tug.velocity.length().max(1.0);
        above.atan2(behind).to_degrees() > TOO_HIGH || aside.atan2(behind).abs().to_degrees() > TOO_WIDE
    }
}

fn start_plus(launch: &Launch, metres: f64) -> DVec3 {
    launch.start.origin + launch.ahead * metres
}

impl Winch {
    /// How much cable it winds in during a step, metres. The cable holds back with `held`, N. The glider flies `through`
    /// the air at this speed, `height` metres higher than the winch, which sees it at this `angle`, degrees, and it
    /// climbs `climbs` metres for each metre through the air.
    fn step(
        &mut self,
        phase: Phase,
        since: f64,
        held: f64,
        through: f64,
        [height, angle, climbs]: [f64; 3],
        dt: f64,
    ) -> f64 {
        let soon = (dt / ANSWERS).min(1.0);
        self.seen += (through - self.seen) * soon;
        let wanted = match phase {
            Phase::Stands => 0.0,
            // Gently, until the cable is tight.
            Phase::Slack => {
                self.speed = 1.2;
                return self.speed * dt;
            }
            Phase::Goes if since < 0.0 => {
                (self.speed, self.pull) = (0.0, 0.0);
                return 0.0;
            }
            Phase::Goes => {
                // What carries the weight up at this angle, then a correction of the speed.
                let path = climbs.clamp(0.0, 0.9).asin();
                let lifts = self.weight * (0.14 + path.sin() / (path + angle.to_radians()).cos().max(0.25));
                let corrects = self.weight / GRAVITY * (self.suits - self.seen) / CORRECTS;
                // Gently close to the ground, so that the pilot has time to raise the nose, and over the winch.
                let part = (height / SAFE).clamp(0.0, 1.0);
                let most =
                    (self.first + (self.most - self.first) * part) * ((86.0 - angle) / 40.0).clamp(0.45, 1.0);
                (lifts + corrects).clamp(0.0, most * (since / 1.5).min(1.0))
            }
            Phase::Free(_) => {
                // The parachute keeps the cable tidy.
                self.speed += (15.0 - self.speed) * dt;
                return self.speed * dt;
            }
        };
        self.pull += (wanted - self.pull) * soon;
        self.usual += (self.speed - self.usual) * (dt / MAKES_UP).min(1.0);
        let yields = (1.0 - YIELDS * (self.speed - self.usual) / self.usual.max(15.0)).clamp(0.5, 1.15);
        let pull = (self.pull * yields).min(POWER / self.speed.max(5.0));
        // In a strong wind, a glider that climbs steeply takes cable back. The drum gives it, and goes on pulling: its
        // motor drives it through a fluid. On the ground, its brake holds the weight of the cable.
        let least = if height > UNBRAKED { -GIVES } else { 0.0 };
        self.speed = (self.speed + (pull - held) / DRUM * dt).max(least);
        self.speed * dt
    }
}
