//! Lessons: what a student should do now, and afterwards how well it went.
//!
//! A lesson is a list of tasks. Each one watches the flight, says what is asked, and gives marks when it is over.
//! Limits are estimated, close to what instructors usually ask for. They depend on the glider through its slowest
//! speed.

use crate::flight::{FIRM, Flight};
use crate::geo::{Frame, Geodetic};
use crate::gliders;
use crate::launch::{Phase, Why};
use glam::{DVec2, DVec3};

pub struct Lesson {
    pub id: &'static str,
    pub title: &'static str,
    /// What the student will learn.
    pub aim: &'static str,
    /// How it begins: on the ground behind a "winch" or an aeroplane ("tow"), "high" above the airfield, in the
    /// "circuit", or low above unknown "fields".
    pub begin: &'static str,
    /// Whether the air is calm, or that of a day with cumulus.
    pub calm: bool,
    /// The cable breaks on the way up.
    pub breaks: bool,
    tasks: &'static [Task],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    /// Straight ahead at so many times the slowest speed, for some seconds.
    Speed {
        times: f64,
        seconds: f64,
    },
    /// A full circle at this bank, degrees, to the right if it is positive.
    Turn {
        bank: f64,
        times: f64,
    },
    Stall,
    Recover,
    /// Circles in rising air until the glider is so many metres higher.
    Climb {
        metres: f64,
    },
    Winch,
    Break,
    Tow,
    /// On the runway, or in a field if there is none.
    Land,
}

pub const LESSONS: [Lesson; 9] = [
    Lesson {
        id: "speed",
        title: "Speed",
        aim: "The nose sets the speed: hold it still, and look at the horizon rather than at the needle.",
        begin: "high",
        calm: true,
        breaks: false,
        tasks: &[
            Task::Speed { times: 1.45, seconds: 12.0 },
            Task::Speed { times: 1.9, seconds: 12.0 },
            Task::Speed { times: 1.2, seconds: 12.0 },
            Task::Speed { times: 1.45, seconds: 12.0 },
        ],
    },
    Lesson {
        id: "turns",
        title: "Turns",
        aim: "Bank, then keep the bank and the speed through a full circle, gentle first, then steep.",
        begin: "high",
        calm: true,
        breaks: false,
        tasks: &[
            Task::Turn { bank: -30.0, times: 1.45 },
            Task::Turn { bank: 30.0, times: 1.45 },
            Task::Turn { bank: 45.0, times: 1.65 },
            Task::Speed { times: 1.45, seconds: 8.0 },
        ],
    },
    Lesson {
        id: "stall",
        title: "Stall and recovery",
        aim: "Feel the wings stall, and give them their lift back by lowering the nose, before anything else.",
        begin: "high",
        calm: true,
        breaks: false,
        tasks: &[
            Task::Speed { times: 1.45, seconds: 5.0 },
            Task::Stall,
            Task::Recover,
            Task::Speed { times: 1.45, seconds: 5.0 },
            Task::Stall,
            Task::Recover,
        ],
    },
    Lesson {
        id: "thermal",
        title: "Climb in a thermal",
        aim: "Look for rising air under the clouds, circle in it, and move the circles to where it rises most.",
        begin: "high",
        calm: false,
        breaks: false,
        tasks: &[Task::Climb { metres: 200.0 }],
    },
    Lesson {
        id: "tow",
        title: "Behind an aeroplane",
        aim: "Stay a little above the path of the aeroplane, and turn where it turned, not before.",
        begin: "tow",
        calm: true,
        breaks: false,
        tasks: &[Task::Tow, Task::Speed { times: 1.45, seconds: 8.0 }],
    },
    Lesson {
        id: "winch",
        title: "Behind a winch",
        aim: "Raise the nose gently after leaving the ground, climb steeply, then let the cable go at the top.",
        begin: "winch",
        calm: true,
        breaks: false,
        tasks: &[Task::Winch, Task::Speed { times: 1.45, seconds: 8.0 }],
    },
    Lesson {
        id: "circuit",
        title: "Circuit and landing",
        aim: "Fly along the runway, turn twice, and come down at a steady speed towards the start of the runway.",
        begin: "circuit",
        calm: true,
        breaks: false,
        tasks: &[Task::Land],
    },
    Lesson {
        id: "break",
        title: "The cable breaks",
        aim: "Lower the nose at once, wait for the speed, and only then choose: straight ahead, or a short circuit.",
        begin: "winch",
        calm: true,
        breaks: true,
        tasks: &[Task::Break, Task::Land],
    },
    Lesson {
        id: "field",
        title: "Landing in a field",
        aim: "No airfield is in reach: choose a long, open, level field, and land there against the wind.",
        begin: "fields",
        calm: true,
        breaks: false,
        tasks: &[Task::Land],
    },
];

/// Words for the student, where each %d or %.1f stands for one of the numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub words: &'static str,
    pub numbers: Vec<f64>,
}

fn say(words: &'static str, numbers: &[f64]) -> Said {
    Said { words, numbers: numbers.to_vec() }
}

/// How one thing went.
#[derive(Clone, Debug)]
pub struct Mark {
    pub what: &'static str,
    pub found: Said,
    pub good: bool,
    /// What to do better. Empty if it was good.
    pub advice: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Flying,
    Passed,
    /// Because of this.
    Failed(&'static str),
}

/// Where the student should land.
#[derive(Clone, Copy, Debug)]
pub struct Runway {
    pub ends: [Geodetic; 2],
    pub width: f64,
}

/// The instructor on the back seat.
pub struct Coach {
    pub lesson: &'static Lesson,
    pub state: State,
    pub marks: Vec<Mark>,
    runway: Option<Runway>,
    /// Slowest steady speed of the glider and the yellow triangle of its airspeed indicator, km/h.
    slowest: f64,
    approach: f64,
    /// Angle of attack at that slowest speed, degrees.
    edge: f64,
    task: usize,
    run: Run,
}

/// What was seen since the present task began.
#[derive(Clone, Debug, Default)]
struct Run {
    time: f64,
    /// Seconds that it went as asked, and degrees turned.
    held: f64,
    turned: f64,
    heading: Option<f64>,
    /// Off the speed, the bank and the middle, each multiplied by time, and that time.
    off: [f64; 3],
    counted: f64,
    /// What keeps it from going as asked now.
    wrong: Option<&'static str>,
    from: f64,
    lowest: f64,
    slowest: f64,
    fastest: f64,
    banked: f64,
    worst: f64,
    /// When the cable broke, and when the nose was down.
    broke: Option<f64>,
    down: Option<f64>,
    /// Height above the ground where the final approach began, and place and way of the first touch.
    final_turn: Option<f64>,
    touch: Option<Touch>,
    /// Where the cable began, for its length.
    away: f64,
}

#[derive(Clone, Copy, Debug)]
struct Touch {
    /// Past the start of the runway and off its middle, metres.
    along: f64,
    across: f64,
    /// Between the way it went and the way that the wind came from, degrees, if there was some wind.
    wind: Option<f64>,
}

/// The seat of the pants: what an instructor sees at a glance. Angles in degrees, speed in km/h.
struct Look {
    speed: f64,
    bank: f64,
    nose: f64,
    heading: f64,
    height: f64,
    clearance: f64,
    climb: f64,
    load: f64,
    slip: f64,
}

impl Look {
    fn at(f: &Flight) -> Self {
        let place = Geodetic::from_ecef(f.state.position);
        let axes = Frame::at(place).axes.transpose() * glam::DMat3::from_quat(f.state.attitude);
        let nose = -axes.z_axis;
        let level = DVec3::Y.cross(nose).normalize_or(axes.x_axis) * -1.0;
        Self {
            speed: f.readings.indicated_airspeed * 3.6,
            bank: (-axes.x_axis.y).atan2(axes.x_axis.dot(level)).to_degrees(),
            nose: nose.y.clamp(-1.0, 1.0).asin().to_degrees(),
            heading: nose.x.atan2(-nose.z).to_degrees(),
            height: place.height,
            clearance: f.readings.clearance,
            climb: f.readings.climb,
            load: f.readings.load_factor,
            slip: f.readings.sideslip,
        }
    }
}

/// How far from the wanted speed, km/h, and from level wings, degrees, still counts as holding them.
const NEAR: (f64, f64) = (7.0, 10.0);
/// Lowest height for exercises, metres above the ground.
const FLOOR: f64 = 300.0;
/// Where a glider flies behind an aeroplane, metres above its path (see `hands`).
const OVER: f64 = 2.0;
/// Past the angle of attack of the slowest flight, wings are stalled, degrees.
const STALLED: f64 = 2.0;
/// Seconds between a broken cable and a nose below the horizon that instructors accept.
const REACTS: f64 = 3.0;

fn round(speed: f64) -> f64 {
    (speed / 5.0).round() * 5.0
}

fn turn(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

impl Coach {
    /// `runway` is where the lesson ends, if there is one.
    pub fn new(id: &str, flight: &Flight, runway: Option<Runway>) -> Option<Self> {
        let lesson = LESSONS.iter().find(|l| l.id == id)?;
        let g = &flight.airframe.glider;
        let slowest = gliders::slowest(&flight.airframe);
        let edge = gliders::glide_at(&flight.airframe, 1.01 * slowest);
        let mut coach = Self {
            lesson,
            state: State::Flying,
            marks: Vec::new(),
            runway: runway.filter(|_| lesson.begin != "fields"),
            slowest,
            edge: edge.map_or(12.0, |glide| glide.angle_of_attack.to_degrees()),
            approach: round(1.35 * g.stall * (g.most / g.mass).sqrt()),
            task: 0,
            run: Run::default(),
        };
        coach.begin(flight);
        Some(coach)
    }

    fn begin(&mut self, f: &Flight) {
        let look = Look::at(f);
        let winch = f.launch.as_ref().and_then(|l| l.winch_place());
        self.run = Run {
            from: look.height,
            lowest: look.height,
            slowest: f64::MAX,
            away: winch.map_or(0.0, |w| w.distance(f.state.position)),
            ..Default::default()
        };
    }

    /// From 0 to 1.
    pub fn part(&self) -> f64 {
        self.task as f64 / self.lesson.tasks.len() as f64
    }

    fn speed(&self, times: f64) -> f64 {
        round(times * self.slowest)
    }

    /// Lets time pass. Call it after each step of the flight.
    pub fn follow(&mut self, f: &Flight, seconds: f64) {
        if self.state != State::Flying {
            return;
        }
        let look = Look::at(f);
        let Some(&task) = self.lesson.tasks.get(self.task) else { return };
        if f.damage().is_some() {
            self.state = State::Failed("The glider is broken.");
            return;
        }
        let ends = matches!(task, Task::Land | Task::Break | Task::Winch | Task::Tow);
        if !ends && f.landing.is_some() {
            self.state = State::Failed("The glider landed before the end of the lesson.");
            return;
        }
        if matches!(task, Task::Stall | Task::Turn { .. }) && look.clearance < FLOOR {
            self.state = State::Failed("Too low to go on: exercises stop 300 m above the ground.");
            return;
        }
        let r = &mut self.run;
        r.time += seconds;
        r.lowest = r.lowest.min(look.height);
        let done = match task {
            Task::Speed { times, seconds: wanted } => self.hold(times, wanted, &look, seconds),
            Task::Turn { bank, times } => self.circle(bank, times, &look, seconds),
            Task::Stall => {
                // The air has left the wings, or it is about to while the glider sinks away.
                let needs = look.speed / look.load.max(0.25).sqrt();
                f.readings.angle_of_attack > self.edge + STALLED
                    || (needs < 1.02 * self.slowest && look.climb < -1.5)
            }
            Task::Recover => self.recover(&look, seconds),
            Task::Climb { metres } => self.climb(metres, &look, seconds),
            Task::Winch => self.winch(f, &look),
            Task::Break => self.cable_breaks(f, &look),
            Task::Tow => self.tow(f, &look, seconds),
            Task::Land => self.land(f, &look, seconds),
        };
        if done && self.state == State::Flying {
            self.task += 1;
            if self.task == self.lesson.tasks.len() {
                self.state = State::Passed;
            } else {
                self.begin(f);
            }
        }
    }

    fn mark(&mut self, what: &'static str, found: Said, good: bool, advice: &'static str) {
        self.marks.push(Mark { what, found, good, advice: if good { "" } else { advice } });
    }

    fn hold(&mut self, times: f64, wanted: f64, look: &Look, seconds: f64) -> bool {
        let speed = self.speed(times);
        let r = &mut self.run;
        let off = look.speed - speed;
        r.wrong = if look.bank.abs() >= NEAR.1 {
            Some("Level the wings")
        } else if off.abs() >= NEAR.0 {
            Some(if off > 0.0 {
                "Too fast: raise the nose a little"
            } else {
                "Too slow: lower the nose a little"
            })
        } else {
            None
        };
        if r.wrong.is_none() {
            r.held += seconds;
            r.off[0] += off.abs() * seconds;
        } else {
            r.held = (r.held - seconds).max(0.0);
        }
        if r.held < wanted {
            return false;
        }
        let (time, off) = (r.time, r.off[0] / r.held);
        self.mark(
            "Steady speed",
            say("%d km/h, on average %.1f km/h off", &[speed, off]),
            off < 5.0,
            "Hold the nose still against the horizon, and wait for the needle: it lags behind.",
        );
        if time > 5.0 * wanted {
            self.mark(
                "Time to find it",
                say("%d s", &[time]),
                false,
                "Move the nose once, a little, then wait before correcting.",
            );
        }
        true
    }

    fn circle(&mut self, bank: f64, times: f64, look: &Look, seconds: f64) -> bool {
        let speed = self.speed(times);
        let r = &mut self.run;
        let turned = r.heading.map_or(0.0, |before| turn(before, look.heading));
        r.heading = Some(look.heading);
        // Only what is flown at about the right bank counts.
        let tilted = look.bank * bank.signum() / bank.abs();
        r.wrong = match tilted {
            t if t < 0.8 => Some("More bank"),
            t if t > 1.25 => Some("Less bank"),
            _ if look.speed > speed + 10.0 => Some("Too fast: raise the nose a little"),
            _ if look.speed < speed - 10.0 => Some("Too slow: lower the nose a little"),
            _ => None,
        };
        if tilted > 0.6 {
            r.turned += turned.abs();
            r.counted += seconds;
            r.off[0] += (look.speed - speed).abs() * seconds;
            r.off[1] += (look.bank - bank).abs() * seconds;
            r.off[2] += look.slip.abs() * seconds;
        }
        if r.turned < 360.0 {
            return false;
        }
        let [fast, tilted, slipped] = r.off.map(|o| o / r.counted);
        self.mark(
            "Bank in the turn",
            say("%d°, on average %.1f° off", &[bank.abs(), tilted]),
            tilted < 5.0,
            "Choose the bank against the horizon, then stop it with a little opposite stick.",
        );
        self.mark(
            "Speed in the turn",
            say("%d km/h, on average %.1f km/h off", &[speed, fast]),
            fast < 8.0,
            "A turn needs some pull on the stick, all the more the steeper it is.",
        );
        self.mark(
            "Yaw string",
            say("on average %.1f° off", &[slipped]),
            slipped < 6.0,
            "Stick and pedals go together: when the string points to the left, push the right pedal, and the other way round.",
        );
        true
    }

    fn recover(&mut self, look: &Look, seconds: f64) -> bool {
        let r = &mut self.run;
        r.banked = r.banked.max(look.bank.abs());
        r.fastest = r.fastest.max(look.speed);
        let flies = look.speed > 1.2 * self.slowest && look.bank.abs() < 15.0 && look.climb > -3.0;
        r.held = if flies { r.held + seconds } else { 0.0 };
        if r.held < 2.0 {
            return false;
        }
        let (lost, banked, fastest) = (r.from - r.lowest, r.banked, r.fastest);
        self.mark(
            "Height lost",
            say("%d m", &[lost]),
            lost < 60.0,
            "Lower the nose only a little below the horizon, then raise it as soon as the speed is back.",
        );
        self.mark(
            "Wings",
            say("at most %d° of bank", &[banked]),
            banked < 25.0,
            "First the stick forward, then level the wings: ailerons make a stalled wing drop more.",
        );
        if fastest > 2.2 * self.slowest {
            self.mark(
                "Fastest",
                say("%d km/h", &[fastest]),
                false,
                "Don't dive so steeply: a little forward is enough.",
            );
        }
        true
    }

    fn climb(&mut self, metres: f64, look: &Look, seconds: f64) -> bool {
        let r = &mut self.run;
        if look.bank.abs() > 12.0 {
            r.counted += seconds;
            r.off[0] += look.speed * seconds;
            r.off[1] += look.bank.abs() * seconds;
        }
        r.worst = look.height - r.lowest;
        if r.worst < metres {
            // The climb starts where the glider was lowest.
            if look.height <= r.lowest + 1.0 {
                r.held = r.time;
            }
            return false;
        }
        let climbed = (r.time - r.held).max(1.0);
        let (looked, part) = (r.held, r.counted.max(1.0));
        let (speed, bank) = (r.off[0] / part, r.off[1] / part);
        self.mark(
            "Search",
            say("%d min", &[looked / 60.0]),
            looked < 480.0,
            "Fly from cloud to cloud, under their sunny side.",
        );
        self.mark(
            "Climb",
            say("%.1f m/s on average", &[metres / climbed]),
            metres / climbed > 0.7,
            "Where the lift gets stronger, open the circle for a moment, so that it moves there.",
        );
        self.mark(
            "Bank in the circles",
            say("%d° on average", &[bank]),
            (22.0..50.0).contains(&bank),
            "Bank by 30 to 40 degrees: flatter circles leave the lift, steeper ones sink too fast.",
        );
        self.mark(
            "Speed in the circles",
            say("%d km/h on average", &[speed]),
            speed < 1.6 * self.slowest,
            "Circle slowly, at the speed of the least sink: the circles get smaller.",
        );
        true
    }

    fn winch(&mut self, f: &Flight, look: &Look) -> bool {
        let slowest = self.slowest;
        let Some(launch) = &f.launch else { return true };
        let r = &mut self.run;
        if launch.phase == Phase::Goes && look.clearance > 20.0 {
            r.slowest = r.slowest.min(look.speed);
            r.fastest = r.fastest.max(look.speed);
            r.banked = r.banked.max(look.bank.abs());
        }
        let Phase::Free(why) = launch.phase else { return false };
        if matches!(why, Why::WeakLink) {
            self.state = State::Failed("The weak link broke: the climb was too steep for the speed.");
            return false;
        }
        let (height, r) = (look.height - r.from, r.clone());
        if height < 60.0 {
            self.state = State::Failed("The cable was let go too early.");
            return false;
        }
        self.mark(
            "Height of the launch",
            say("%d m with %d m of cable", &[height, r.away]),
            height > 0.27 * r.away,
            "Once safely away from the ground, climb at 40 to 45 degrees, until the cable pulls the nose down.",
        );
        self.mark(
            "Slowest on the cable",
            say("%d km/h", &[r.slowest]),
            r.slowest > 1.25 * slowest,
            "When the speed falls, lower the nose. If it stays low, let the cable go.",
        );
        self.mark(
            "Wings on the cable",
            say("at most %d° of bank", &[r.banked]),
            r.banked < 12.0,
            "Look left and right at the wing tips: they should be as high as each other above the horizon.",
        );
        true
    }

    fn cable_breaks(&mut self, f: &Flight, look: &Look) -> bool {
        let free = f.launch.as_ref().map(|l| l.phase);
        let r = &mut self.run;
        match free {
            Some(Phase::Free(Why::Cable)) => {
                r.broke.get_or_insert(r.time);
            }
            Some(Phase::Free(_)) if r.broke.is_none() => {
                self.state = State::Failed("The cable was let go before it broke.");
                return false;
            }
            _ => (),
        }
        let Some(broke) = r.broke else { return false };
        r.slowest = r.slowest.min(look.speed);
        // Low down, the nose need not go so far.
        if look.nose < 0.0 || look.clearance < 5.0 {
            r.down.get_or_insert(r.time - broke);
        }
        let Some(down) = r.down else { return false };
        if look.speed < 1.3 * self.slowest && look.clearance > 3.0 && r.time - broke < 15.0 {
            return false;
        }
        let slow = r.slowest;
        self.mark(
            "Nose down",
            say("%.1f s after the cable broke", &[down]),
            down < REACTS,
            "Push at once, as far below the horizon as the nose was above it.",
        );
        self.mark(
            "Slowest after it broke",
            say("%d km/h", &[slow]),
            slow > 1.05 * self.slowest,
            "Push sooner and further: the glider loses its speed within two or three seconds.",
        );
        true
    }

    fn tow(&mut self, f: &Flight, look: &Look, seconds: f64) -> bool {
        let Some(launch) = &f.launch else { return true };
        let r = &mut self.run;
        if let (Phase::Goes, Some(tug)) = (launch.phase, launch.tug())
            && look.clearance > 15.0
            && let Some((up, right)) = aside(f, tug)
        {
            r.counted += seconds;
            let off = up.hypot(right);
            (r.off[0], r.off[1], r.off[2]) = (r.off[0] + off * seconds, up, right);
            r.worst = r.worst.max(off);
        }
        let Phase::Free(why) = launch.phase else { return false };
        match why {
            Why::Tug => {
                self.state =
                    State::Failed("The tow pilot let you go: you were too high or too far to the side.")
            }
            Why::WeakLink => self.state = State::Failed("The rope broke: it was slack, then pulled hard."),
            _ if look.height - r.from < 200.0 => self.state = State::Failed("The rope was let go too early."),
            _ => (),
        }
        if self.state != State::Flying {
            return false;
        }
        let (height, mean, worst) = (look.height - r.from, r.off[0] / r.counted.max(1.0), r.worst);
        self.mark(
            "Place behind the aeroplane",
            say("on average %.1f m off", &[mean]),
            mean < 6.0,
            "Keep the aeroplane at the same place on the canopy, just above the horizon.",
        );
        self.mark(
            "Furthest from there",
            say("%d m", &[worst]),
            worst < 15.0,
            "Correct early and little: first stop moving away, then drift back.",
        );
        self.mark("Height of the tow", say("%d m", &[height]), true, "");
        true
    }

    fn land(&mut self, f: &Flight, look: &Look, seconds: f64) -> bool {
        let place = Geodetic::from_ecef(f.state.position);
        let axis = self.runway.map(|r| Axis::new(r, look.heading));
        let r = &mut self.run;
        let flying = f.landing.is_none();
        if flying {
            r.slowest = if look.clearance > 3.0 { r.slowest.min(look.speed) } else { r.slowest };
            if (10.0..70.0).contains(&look.clearance) {
                r.counted += seconds;
                r.off[0] += look.speed * seconds;
            }
            if let Some(axis) = &axis {
                let [along, across] = axis.at(place);
                if r.final_turn.is_none()
                    && along < 0.0
                    && across.abs() < 200.0
                    && look.bank.abs() < 15.0
                    && turn(axis.heading, look.heading).abs() < 20.0
                {
                    r.final_turn = Some(look.clearance);
                }
            }
        } else if r.touch.is_none() {
            let [along, across] = axis.as_ref().map_or([0.0; 2], |a| a.at(place));
            let axes = Frame::at(place).axes.transpose();
            let (wind, goes) = (f.wind(), axes * f.state.velocity);
            let (from, goes) = (DVec2::new(-wind.x, -wind.z), DVec2::new(goes.x, goes.z));
            let wind = (from.length() > 1.5).then(|| from.angle_to(goes).to_degrees().abs());
            r.touch = Some(Touch { along, across, wind });
        }
        let Some(landing) = f.landing.filter(|l| l.stopped) else { return false };
        let r = self.run.clone();
        if let Some(height) = r.final_turn {
            self.mark(
                "Height of the last turn",
                say("%d m", &[height]),
                height > 60.0,
                "Turn towards the runway higher and sooner: there is no way back up.",
            );
        }
        if r.counted > 3.0 {
            let speed = r.off[0] / r.counted;
            self.mark(
                "Speed of the approach",
                say("%d km/h, yellow triangle at %d", &[speed, self.approach]),
                (self.approach - 5.0..self.approach + 25.0).contains(&speed),
                "Hold the speed of the yellow triangle, plus half of the wind, with the nose. Airbrakes set the height.",
            );
        }
        if r.slowest < f64::MAX {
            self.mark(
                "Slowest before landing",
                say("%d km/h", &[r.slowest]),
                r.slowest > 1.1 * self.slowest,
                "Low down, never be slower than the yellow triangle: a stall there cannot be stopped.",
            );
        }
        self.mark(
            "Touchdown",
            say("sinking at %.1f m/s", &[landing.sink.max(0.0)]),
            landing.sink < 0.7 * FIRM,
            "Look far ahead, and raise the nose little by little while the glider floats just above the ground.",
        );
        let Some(touch) = r.touch else { return true };
        if let Some(axis) = axis {
            let [along, across] = axis.at(place);
            let width = self.runway.map_or(30.0, |r| r.width);
            self.mark(
                "Place of the touchdown",
                say("%d m after the start of the runway", &[touch.along]),
                (0.0..0.55 * axis.length).contains(&touch.along),
                if touch.along < 0.0 {
                    "Too short: turn in higher, and close the airbrakes as soon as the runway seems to rise."
                } else {
                    "Too far: open the airbrakes sooner, or start the approach lower or further away."
                },
            );
            self.mark(
                "Middle of the runway",
                say("%d m off", &[touch.across.abs()]),
                touch.across.abs() < width / 4.0,
                "Line up with the runway early, then point a little into the wind to stay there.",
            );
            let inside = (-5.0..axis.length + 5.0).contains(&along) && across.abs() < width / 2.0 + 5.0;
            self.mark(
                "Stop",
                say(if inside { "on the runway" } else { "outside the runway" }, &[]),
                inside,
                "Keep straight with the pedals, and use the wheel brake before the end.",
            );
        } else {
            let on = f.ground.as_ref().map(|g| g.surface(place, 0.0, 0.0));
            let open = on.is_some_and(|s| !s.safe_speed.is_finite());
            self.mark(
                "The field",
                say("%d m from the first touch to the stop", &[landing.distance]),
                open,
                "Choose open ground: bushes and trees break gliders.",
            );
            if let Some(angle) = touch.wind {
                self.mark(
                    "Against the wind",
                    say("%d° off", &[angle]),
                    angle < 60.0,
                    "Smoke, dust and the drift of the glider show the wind. Land against it: the glider stops sooner.",
                );
            }
        }
        true
    }

    /// How much of the present task is done, from 0 to 1, and that in figures, for tasks where it can be told.
    pub fn done(&self) -> Option<(f64, Said)> {
        let r = &self.run;
        match *self.lesson.tasks.get(self.task)? {
            Task::Speed { seconds, .. } => Some((r.held / seconds, say("%d s", &[r.held]))),
            Task::Turn { .. } => Some((r.turned / 360.0, say("%d°", &[r.turned.min(360.0)]))),
            Task::Climb { metres } => Some((r.worst / metres, say("%d m", &[r.worst]))),
            _ => None,
        }
    }

    /// What to do now, then how it goes.
    pub fn says(&self) -> Vec<Said> {
        let Some(&task) = self.lesson.tasks.get(self.task) else { return Vec::new() };
        let r = &self.run;
        let hint = r.wrong.map(|words| say(words, &[]));
        match task {
            Task::Speed { times, seconds } => vec![
                say("Fly straight at %d km/h", &[self.speed(times)]),
                hint.unwrap_or(say("%d s of %d", &[r.held, seconds])),
            ],
            Task::Turn { bank, times } => vec![
                say(
                    if bank < 0.0 {
                        "Turn left through a full circle: %d° of bank, %d km/h"
                    } else {
                        "Turn right through a full circle: %d° of bank, %d km/h"
                    },
                    &[bank.abs(), self.speed(times)],
                ),
                hint.unwrap_or(say("%d° of 360", &[r.turned.min(360.0)])),
            ],
            Task::Stall => vec![say(
                "Wings level, raise the nose slowly and keep raising it until the glider stalls: it shakes and sinks, and a wing may drop",
                &[],
            )],
            Task::Recover => {
                vec![say("Stick forward, then level the wings, then raise the nose gently", &[])]
            }
            Task::Climb { metres } => {
                vec![say("Find a thermal and climb %d m in it", &[metres]), say("%d m so far", &[r.worst])]
            }
            Task::Winch => vec![say("Keep the wings level and climb. At the top, let the cable go", &[])],
            Task::Break if r.broke.is_none() => {
                vec![say("The cable will break somewhere on the way up. Be ready", &[])]
            }
            Task::Break => vec![say("Nose down! Wait for the speed", &[])],
            Task::Tow if r.counted > 0.0 => {
                let (up, right) = (r.off[1], r.off[2]);
                let mut lines = vec![say("Stay behind the aeroplane until it rocks its wings", &[])];
                if up.abs().max(right.abs()) > 5.0 {
                    lines.push(match (up.abs() > right.abs(), up > 0.0, right > 0.0) {
                        (true, true, _) => say("%d m too high", &[up]),
                        (true, false, _) => say("%d m too low", &[-up]),
                        (false, _, true) => say("%d m too far to the right", &[right]),
                        (false, _, false) => say("%d m too far to the left", &[-right]),
                    });
                }
                lines
            }
            Task::Tow => vec![say(
                "Keep the wings level, and stay 2 m above the ground until the aeroplane climbs",
                &[],
            )],
            Task::Land if self.runway.is_none() => {
                vec![say("Choose a field, and land in it against the wind", &[])]
            }
            Task::Land if self.lesson.breaks => {
                vec![say("Land: ahead if there is enough runway left, else after a short circuit", &[])]
            }
            Task::Land => {
                vec![say("Land at the start of the runway, at %d km/h or a little more", &[self.approach])]
            }
        }
    }
}

/// How far the glider is above its place behind the tug, and to the right of it, metres.
fn aside(f: &Flight, tug: &crate::tug::Tug) -> Option<(f64, f64)> {
    let (past, _) = tug.past(f.state.position)?;
    let up = Frame::at(Geodetic::from_ecef(past.place)).axes.y_axis;
    let right = past.velocity.cross(up).normalize_or_zero();
    let off = f.state.position - past.place;
    Some((off.dot(up) - OVER, off.dot(right)))
}

/// A runway as it lies ahead of somebody who lands on it.
struct Axis {
    from: Frame,
    along: DVec3,
    length: f64,
    /// Degrees.
    heading: f64,
}

impl Axis {
    /// In whichever direction the glider flies.
    fn new(runway: Runway, heading: f64) -> Self {
        let [mut a, mut b] = runway.ends;
        let way = |a: Geodetic, b: Geodetic| {
            let l =
                Frame::at(Geodetic { height: 0.0, ..a }).to_local(Geodetic { height: 0.0, ..b }.to_ecef());
            DVec3::new(l.x, 0.0, l.z)
        };
        let degrees = |l: DVec3| l.x.atan2(-l.z).to_degrees();
        if turn(degrees(way(a, b)), heading).abs() > 90.0 {
            (a, b) = (b, a);
        }
        let along = way(a, b);
        Self {
            from: Frame::at(Geodetic { height: 0.0, ..a }),
            along: along.normalize(),
            length: along.length(),
            heading: degrees(along),
        }
    }

    /// Past the start of the runway, and to the right of its middle.
    fn at(&self, place: Geodetic) -> [f64; 2] {
        let l = self.from.to_local(Geodetic { height: 0.0, ..place }.to_ecef());
        [l.dot(self.along), l.dot(self.along.cross(DVec3::Y))]
    }
}
