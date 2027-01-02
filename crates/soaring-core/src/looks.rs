//! What each glider looks like, from `data/shapes.csv`: outline of the hull, canopy, tail and plan of the wing.
//!
//! The flight model takes its sizes from here too, so what is drawn is what flies. The table says which shapes
//! were measured on drawings, and which are estimated by eye.

use crate::fabric::{Batten, Fabric};

const SHAPES: &str = include_str!("../data/shapes.csv");

/// The name of the type on the hull, as the maker writes it.
#[derive(Clone, Copy, Debug)]
pub struct Name {
    /// In which letters, and whether the stripe is open there. "-" if nothing is written.
    pub how: &'static str,
    /// Empty if it follows from the paint.
    pub colour: &'static str,
    /// Aft, up, height of its capitals, metres.
    pub at: [f64; 3],
    /// Empty if it is the name of the type in `gliders.csv`.
    pub words: &'static str,
}

/// All positions are in metres: aft of the datum (leading edge of the wing at the root) and above it.
#[derive(Clone, Debug)]
pub struct Look {
    /// Whether the hull was measured on a drawing of this type.
    pub measured: bool,
    /// Where its tail comes from: "drawing", "sister" or "estimated".
    pub tail_source: &'static str,
    /// Length of the type that was drawn, for those whose own is not published.
    pub length: f64,
    /// Along the hull, as measured: aft, top, bottom, half width.
    pub outline: Vec<[f64; 4]>,
    /// The smooth hull through these: top, bottom and half width at steps of the root of the distance from the nose.
    fair: Vec<[f64; 3]>,
    /// How far the fairings of the main wheel and of the nose wheel reach below the hull, metres. 0 if there is none.
    pub fairings: [f64; 2],
    /// How far a main wheel that does not fold shows below that, metres.
    pub wheel_shows: f64,
    /// What it stands on, where that is known.
    pub rests: Option<Rests>,
    /// How far the wing's chord at the root points up against the hull, degrees.
    pub incidence: f64,
    /// From 0 for a round hull to 1 for one with flat sides.
    pub boxy: f64,
    pub cut: Cut,
    /// For hulls covered with fabric: the battens that it is stretched over.
    pub fabric: Option<Fabric>,
    /// The lower side of a runner below the nose, to land on: aft and up. Empty without one.
    pub runner: Vec<[f64; 2]>,
    /// The doors of a main wheel that folds, where they were measured: from and to, aft of its middle, and how deep they hang, metres.
    pub doors: Option<[f64; 3]>,
    /// Doors on the back of the hull, over an engine that folds into it: from and to, aft.
    pub engine: Option<[f64; 2]>,
    /// Rows of slots along the edges of those, which let warm air out: from and to, aft.
    pub slots: Vec<[f64; 2]>,
    /// Radius of the round opening in the tip of the nose, m, if an old glider has one instead of a tube. 0 without one.
    pub inlet: f64,
    /// Radius of the corners of the tailplane, m, or 0 if they are as those of the fin.
    pub tail_corner: f64,
    /// Corners of the small window on each side behind the canopy, in order around it: aft and up. Empty without one.
    pub window: Vec<[f64; 2]>,
    /// The canopy that stands on the hull, if it is narrower than that.
    pub hood: Option<Hood>,
    /// Lower edge of the canopy from front to rear. For an open cockpit, only where the opening starts and ends.
    pub glass: Vec<[f64; 2]>,
    pub open: bool,
    /// Frames across the canopy: aft, and half their width.
    pub posts: Vec<[f64; 2]>,
    /// Front of the foot, front and rear of the top, rear of the foot. None with a V tail.
    pub fin: Option<[[f64; 2]; 4]>,
    /// Part of the fin that is rudder.
    pub rudder: f64,
    /// Radius of the corners at the top of the fin and at the foot of the rudder, metres, where they are known.
    pub corners: Option<[f64; 2]>,
    /// A rudder whose top reaches ahead of its hinge, or the ends of a V tail that do: from which part of the fin's height, which
    /// part of what is ahead of the hinge belongs to it there, and how far the arm of its weight stands out in front, metres.
    pub horn: Option<[f64; 3]>,
    /// Whether the rudder ends above the hull, which goes on below it.
    pub rudder_above: bool,
    pub stabiliser: Stabiliser,
    pub moving: Moving,
    /// From the hull (aft, up) to this part of the half span, and how deep it is from front to rear, m.
    pub strut: Option<[f64; 4]>,
    /// Dihedral: from this part of the half span on, this many degrees.
    pub rise: Vec<[f64; 2]>,
    pub tip: Tip,
    /// Names of colours: hull, wings, trim.
    pub paint: [&'static str; 3],
    /// Where the trim goes: n nose, p only its point, t wing tips, w a patch before each tip, r rudder, u its upper half, e its rear
    /// edge, v the top of fin and rudder, k the very ends of wings, tailplane and fin, a the outer part of the ailerons, b bars across
    /// it, c chequers, and how many rows of them, l letters, s stripe, d a thin line below the stripe, f a stripe that turns up the fin
    /// along its hinge, m the tailplane, h only its ends, y the struts, i two thin lines before the wing tips, g the front of wings and fin.
    pub trim: &'static str,
    /// Where the paint of the wing tips starts: part of the half span.
    pub tips: f64,
    /// A narrow neck on the hull that carries the wing: its front, its rear, and half its width.
    pub neck: Option<[f64; 3]>,
    /// A stripe along the hull, as on real ones: aft, up, half its width. Empty where that is not known.
    pub stripe: Vec<[f64; 3]>,
    /// Its colour, if it is not that of the trim.
    pub stripe_colour: Option<&'static str>,
    /// One more in another colour, in the same way. Empty without one.
    pub second_stripe: Vec<[f64; 3]>,
    pub second_colour: Option<&'static str>,
    /// Where it is open: from and to, metres aft.
    pub gaps: Vec<[f64; 2]>,
    /// Where the paint of the nose ends, if it has a point on each side: aft, aft at the point, and how high that is. Then how far
    /// above and below the point its edge bulges, or 0 if it is hollow.
    pub nose_point: Option<[f64; 4]>,
    /// The name on the hull, where it is known.
    pub name: Option<Name>,
    /// Measured thickness of the wing, compared with its chord there: part of the half span, thickness. May be empty.
    pub thick: Vec<[f64; 2]>,
    /// Where small covers stand on the wing, over the rods that move flaps and ailerons: parts of the half span.
    pub bumps: Vec<f64>,
    /// Where the eyes of those who sit in front of each other are, metres aft of the datum. Empty if nobody has measured it.
    pub eyes: Vec<f64>,
    /// Half wing: distance out compared with the half span, then chord and leading edge compared with the root chord.
    pub plan: Vec<[f64; 3]>,
}

/// Wheels: aft of the datum, radius, and the height of its lowest point. The tail skid has no radius.
#[derive(Clone, Copy, Debug)]
pub struct Rests {
    pub main: [f64; 3],
    pub nose: Option<[f64; 3]>,
    pub tail: Option<[f64; 3]>,
    pub tail_skid: bool,
}

impl Rests {
    fn of(id: &str, place: &dyn Fn(f64, f64) -> [f64; 2]) -> Option<Self> {
        let line = lines("wheels").find(|f| f[1].split(' ').any(|g| g == id))?;
        let wheel = |text: &'static str| match numbers(text.trim_start_matches("skid "))[..] {
            [aft, radius, low] => [place(aft, low)[0], radius, place(aft, low)[1]],
            [aft, low] => [place(aft, low)[0], 0.0, place(aft, low)[1]],
            _ => panic!("wheels of {id}"),
        };
        let other = |text: &'static str| (text != "-").then(|| wheel(text));
        Some(Self {
            main: wheel(line[3]),
            nose: other(line[4]),
            tail: other(line[5]),
            tail_skid: line[5].starts_with("skid"),
        })
    }
}

/// The hull cut across at the cockpit. Further forward and aft it gets rounder.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    /// Height of the widest place, part of the whole from below.
    pub waist: f64,
    /// Of the curves above and below it: 2 for an ellipse, more for flatter sides with rounder corners.
    pub powers: [f64; 2],
}

/// What stands on the hull: a canopy that is narrower, and what is behind it. The sides of the hull go up to it.
#[derive(Clone, Debug)]
pub struct Hood {
    /// As in `Cut`.
    pub power: f64,
    /// Aft, top and lower edge at both ends.
    ends: [[f64; 3]; 2],
    /// Top and lower edge between them, as for the hull.
    fair: Vec<[f64; 3]>,
}

impl Hood {
    fn of(id: &str, place: &dyn Fn(f64, f64) -> [f64; 2]) -> Option<Self> {
        let line = lines("hood").find(|f| f[1].split(' ').any(|g| g == id))?;
        let points: Vec<[f64; 4]> = numbers(line[4])
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| {
                let ([aft, edge], [_, top]) = (place(p[0], p[1]), place(p[0], p[2]));
                [aft, top, edge, 0.0]
            })
            .collect();
        let end = |r: [f64; 4]| [r[0], r[1], r[2]];
        Some(Self {
            power: line[3].parse().expect("how round a hood is"),
            ends: [end(points[0]), end(points[points.len() - 1])],
            fair: fair(&points, 0.005),
        })
    }

    pub fn from(&self) -> f64 {
        self.ends[0][0]
    }

    pub fn to(&self) -> f64 {
        self.ends[1][0]
    }

    /// Top and lower edge, if it reaches there.
    pub fn at(&self, aft: f64) -> Option<[f64; 2]> {
        let [top, edge, _] = between(&self.fair, self.from(), self.to(), aft);
        (self.from()..=self.to()).contains(&aft).then_some([top, edge])
    }
}

/// The tailplane, or one half of a V tail.
#[derive(Clone, Copy, Debug)]
pub struct Stabiliser {
    pub front: [f64; 2],
    pub root: f64,
    pub tip: f64,
    pub half: f64,
    /// How far the front of the tip lies behind that of the root.
    pub sweep: f64,
    /// Part of the chord that is elevator: 1 when it turns as a whole.
    pub elevator: f64,
    /// Slope of a V tail, degrees.
    pub slope: f64,
}

/// What moves on each wing. Places along it are parts of the half span, and depths parts of the chord there, counted
/// from the rear.
#[derive(Clone, Debug)]
pub struct Moving {
    /// Where these sizes come from: "drawing", "sister" or "estimated".
    pub source: &'static str,
    pub ailerons: (f64, f64),
    /// Depth at both ends of the aileron.
    pub aileron_depth: (f64, f64),
    /// Depth of the flap, at the hull and where the ailerons start. None without flaps, or if the ailerons are the flaps.
    pub flap_depth: Option<(f64, f64)>,
    /// Settings of the flaps in flight, degrees down, from the fastest to the slowest, and where these are from.
    pub settings: Vec<f64>,
    pub settings_source: &'static str,
    /// One more that is only for landing, and how far the ailerons then hang, degrees down.
    pub landing: Option<(f64, f64)>,
    /// What the maker calls the angle that counts as none here: where the upper side of the wing is smooth.
    pub neutral: f64,
    pub brakes: Brakes,
}

#[derive(Clone, Copy, Debug)]
pub struct Brakes {
    pub side: Side,
    pub span: (f64, f64),
    /// Where they stand, part of the chord from the front.
    pub place: f64,
    /// Of all that stands out of one wing, above and below it together, metres.
    pub height: f64,
    /// Colour of the blades, if known, and "holes" if they have some.
    pub look: &'static str,
}

/// Where plates come out of the wing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Both,
    /// The trailing edge itself turns across the wind.
    Edge,
}

impl Moving {
    fn of(id: &str) -> Option<Self> {
        let mine = |f: &Vec<&'static str>| f[1].split(' ').any(|g| g == id);
        let c = lines("controls").find(mine)?;
        let f = lines("flaps").find(mine);
        let neutral = f.as_ref().and_then(|f| f.get(5)?.parse().ok()).unwrap_or(0.0);
        let ailerons = numbers(c[3]);
        let mut words = c[5].splitn(6, ' ');
        let side = words.next()?;
        let brakes: Vec<f64> = words.by_ref().take(4).flat_map(numbers).collect();
        Some(Self {
            source: c[2],
            ailerons: (ailerons[0], ailerons[1]),
            aileron_depth: (ailerons[2], ailerons[3]),
            flap_depth: (c[4] != "-").then(|| numbers(c[4])).map(|n| (n[0], n[1])),
            settings: f.as_ref().map_or(vec![], |f| numbers(f[3]).iter().map(|a| a - neutral).collect()),
            settings_source: f.as_ref().map_or("", |f| f[2]),
            landing: f
                .filter(|f| f[4] != "-")
                .map(|f| numbers(f[4]))
                .map(|n| (n[0] - neutral, n[1] - neutral)),
            neutral,
            brakes: Brakes {
                side: match side {
                    "top" => Side::Top,
                    "both" => Side::Both,
                    "edge" => Side::Edge,
                    _ => panic!("airbrakes of {id}"),
                },
                span: (brakes[0], brakes[1]),
                place: brakes[2],
                height: brakes[3],
                look: words.next().unwrap_or_default(),
            },
        })
    }

    /// Depth of the aileron, or of the flap, at this part of the half span.
    pub fn depth(&self, out: f64) -> f64 {
        let ((from, to), (inner, outer)) = match self.flap_depth {
            Some(flap) if out < self.ailerons.0 => ((0.0, self.ailerons.0), flap),
            _ => (self.ailerons, self.aileron_depth),
        };
        inner + (outer - inner) * ((out - from) / (to - from)).clamp(0.0, 1.0)
    }

    /// How far the ailerons hang while the flaps are at this angle, both in degrees down: with them in flight, and as
    /// the makers chose for landing.
    pub fn droop(&self, flaps: f64) -> f64 {
        match (self.settings.last(), self.landing) {
            (Some(&slowest), Some((down, ailerons))) if flaps > slowest => {
                slowest + (ailerons - slowest) * ((flaps - slowest) / (down - slowest)).min(1.0)
            }
            _ => flaps,
        }
    }
}

/// Fin and rudder as the air meets them: up from the middle of the hull, which leads the air around their foot.
#[derive(Clone, Copy, Debug)]
pub struct Upright {
    pub area: f64,
    pub height: f64,
    /// Quarter of the chord, at the middle of the area: aft and up.
    pub quarter: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tip {
    Plain,
    Round,
    /// Its height, metres.
    Winglet(f64),
    /// Turned down, with a small wheel under it.
    Down,
    /// Straight, but for its edge, which is turned down: not at all in front, and the more the further back.
    Lip,
}

impl Stabiliser {
    pub fn area(&self) -> f64 {
        (self.root + self.tip) * self.half
    }

    /// Quarter of the mean chord: aft and up.
    pub fn quarter(&self) -> [f64; 2] {
        // Middle of a trapezium, seen from its wider end.
        let out = (self.root + 2.0 * self.tip) / (3.0 * (self.root + self.tip));
        let chord = self.root + (self.tip - self.root) * out;
        let up = self.half * out * self.slope.to_radians().sin();
        [self.front[0] + self.sweep * out + 0.25 * chord, self.front[1] + up]
    }
}

/// Steps from the nose to the rear end of a fair hull.
const STEPS: usize = 160;

/// The smoothest hull that passes within `near` metres of all measured points, as boat builders find it with a thin
/// batten. Straight or simply rounded pieces between them show as flat places and bends in polished paint.
fn fair(outline: &[[f64; 4]], near: f64) -> Vec<[f64; 3]> {
    let (first, last) = (outline[0][0], outline[outline.len() - 1][0]);
    // Against the root of the distance, a round nose is a straight line. So the line below the hull goes on above it
    // without a corner, and one side goes on as the other.
    let place = |aft: f64| ((aft - first) / (last - first)).sqrt() * STEPS as f64;
    let both = |top: usize, below: &dyn Fn(&[f64; 4]) -> f64| {
        let points: Vec<(f64, f64)> = outline
            .iter()
            .rev()
            .map(|r| (STEPS as f64 - place(r[0]), below(r)))
            .chain(outline.iter().skip(1).map(|r| (STEPS as f64 + place(r[0]), r[top])))
            .collect();
        smooth(&points, near)
    };
    let (upright, across) = (both(1, &|r| r[2]), both(3, &|r| -r[3]));
    (0..=STEPS).map(|i| [upright[STEPS + i], upright[STEPS - i], across[STEPS + i].max(0.0)]).collect()
}

/// The smooth curves through what `fair` has found, this far aft.
fn between(fair: &[[f64; 3]], first: f64, last: f64, aft: f64) -> [f64; 3] {
    let at = ((aft - first) / (last - first)).clamp(0.0, 1.0).sqrt() * (fair.len() - 1) as f64;
    let i = (at as usize).min(fair.len() - 2);
    let t = at - i as f64;
    let (before, after) = (i.saturating_sub(1), (i + 2).min(fair.len() - 1));
    [0, 1, 2].map(|k| {
        let (a, b) = (fair[i][k], fair[i + 1][k]);
        let slope = |from: usize, to: usize| (fair[to][k] - fair[from][k]) / (to - from) as f64;
        let (sa, sb) = (slope(before, i + 1), slope(i, after));
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * a
            + (t3 - 2.0 * t2 + t) * sa
            + (3.0 * t2 - 2.0 * t3) * b
            + (t3 - t2) * sb
    })
}

/// Heights at whole steps from 0 to twice `STEPS` of the curve whose bend changes least, and which passes all points
/// (step, height) within `near`. It passes the ends and the middle, the nose, exactly.
fn smooth(points: &[(f64, f64)], near: f64) -> Vec<f64> {
    const N: usize = 2 * STEPS + 1;
    const THIRD: [f64; 4] = [-1.0, 3.0, -3.0, 1.0];
    let fixed = [0, points.len() / 2, points.len() - 1];
    let solve = |stiff: f64| {
        // Least squares: a symmetric matrix with three lines on each side of its diagonal.
        let mut m = vec![[0.0; 4]; N];
        let mut f = vec![0.0; N];
        for i in 0..N - 3 {
            for a in 0..4 {
                for b in a..4 {
                    m[i + b][b - a] += stiff * THIRD[a] * THIRD[b];
                }
            }
        }
        for (p, &(at, height)) in points.iter().enumerate() {
            let weight = if fixed.contains(&p) { 1e7 } else { 1.0 };
            let i = (at as usize).min(N - 2);
            let t = at - i as f64;
            m[i][0] += weight * (1.0 - t) * (1.0 - t);
            m[i + 1][1] += weight * t * (1.0 - t);
            m[i + 1][0] += weight * t * t;
            f[i] += weight * (1.0 - t) * height;
            f[i + 1] += weight * t * height;
        }
        // Cholesky: m[i][d] holds the entry d columns left of the diagonal.
        for i in 0..N {
            for d in (0..=3.min(i)).rev() {
                let j = i - d;
                let sum: f64 = (d + 1..=3.min(i)).map(|e| m[i][e] * m[j][e - d]).sum();
                let left = m[i][d] - sum;
                m[i][d] = if d == 0 { left.sqrt() } else { left / m[j][0] };
            }
            let sum: f64 = (1..=3.min(i)).map(|d| m[i][d] * f[i - d]).sum();
            f[i] = (f[i] - sum) / m[i][0];
        }
        for i in (0..N).rev() {
            let sum: f64 = (1..=3.min(N - 1 - i)).map(|d| m[i + d][d] * f[i + d]).sum();
            f[i] = (f[i] - sum) / m[i][0];
        }
        f
    };
    let off = |f: &[f64]| {
        points.iter().fold(0.0, |worst: f64, &(at, height)| {
            let i = (at as usize).min(N - 2);
            let t = at - i as f64;
            worst.max((f[i] * (1.0 - t) + f[i + 1] * t - height).abs())
        })
    };
    let (mut soft, mut stiff) = (-4.0, 9.0);
    for _ in 0..12 {
        let middle = (soft + stiff) / 2.0;
        if off(&solve(10f64.powf(middle))) < near { soft = middle } else { stiff = middle }
    }
    solve(10f64.powf(soft))
}

fn lines(kind: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    SHAPES.lines().map(|l| l.split(',').map(str::trim).collect::<Vec<_>>()).filter(move |f| f[0] == kind)
}

fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace().map(|n| n.parse().unwrap_or_else(|_| panic!("{n} in shapes.csv"))).collect()
}

/// A line of `battens`: aft, up, out, by turns; "v" is the bottom of the hull.
fn batten(text: &str, place: &dyn Fn(f64, f64) -> [f64; 2]) -> Batten {
    let words: Vec<&str> = text.split_whitespace().collect();
    let number = |word: &str| word.parse().unwrap_or_else(|_| panic!("{word} in shapes.csv"));
    let points = words.as_chunks::<3>().0.iter().map(|p| {
        let low = p[1] == "v";
        let [aft, up] = place(number(p[0]), if low { 0.0 } else { number(p[1]) });
        [aft, if low { f64::NEG_INFINITY } else { up }, number(p[2])]
    });
    points.collect()
}

impl Look {
    /// `length` is the published one, if any: the body is stretched to it, because gliders of one family share a cockpit
    /// but not always a tail.
    pub fn of(id: &str, length: Option<f64>) -> Option<Self> {
        let g = lines("glider").find(|f| f[1] == id)?;
        let b = lines("body").find(|f| f[1] == g[2])?;
        let plan = lines("plan").find(|f| f[1] == g[3])?;
        let own: f64 = b[3].parse().ok()?;
        let t = lines("tail").find(|f| f[1].split(' ').any(|g| g == id))?;
        let (ring, wing) = (numbers(b[8]), numbers(b[4]));
        let long = length.unwrap_or(own);
        // The cockpit keeps its size and its place in front of the wing; what changes is behind.
        let behind = (long - wing[0]) / (own - wing[0]);
        let place = |aft: f64, up: f64| {
            let aft = aft - wing[0];
            [if aft > 0.0 { aft * behind } else { aft }, up - wing[1]]
        };
        let outline: Vec<[f64; 4]> = ring
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                let [aft, top] = place(p[0], p[1]);
                [aft, top, p[2] - wing[1], p[3]]
            })
            .collect();
        let open = b[5].strip_prefix("open ");
        let glass = match open {
            Some(ends) => numbers(ends).iter().map(|&aft| [place(aft, 0.0)[0], 0.0]).collect(),
            None => {
                let words: Vec<&str> = b[5].split_whitespace().collect();
                words
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| {
                        let aft: f64 = p[0].parse().expect("where the canopy is");
                        let [aft, up] = place(aft, p[1].parse().unwrap_or(0.0));
                        [aft, if p[1] == "^" { f64::INFINITY } else { up }]
                    })
                    .collect()
            }
        };
        let rudder_above = t[3].ends_with(" above");
        let fin = match t[3].trim_end_matches(" above") {
            "-" => vec![],
            fin => numbers(fin),
        };
        let s = numbers(t[4]);
        let rise = numbers(g[4]);
        let trim: Vec<&str> = g[6].split_whitespace().collect();
        let of_it = |f: &Vec<&'static str>| f[1].split(' ').any(|g| g == id);
        let marks = lines("marks").find(of_it);
        let stripes: Vec<&'static str> =
            marks.as_ref().filter(|m| m[3] != "-").map_or(vec![], |m| m[3].split(" + ").collect());
        let stripe = |which: usize| -> Vec<[f64; 3]> {
            let places = stripes.get(which).map_or("", |s| s.trim_start_matches(|c: char| c.is_alphabetic()));
            let along = |p: &[f64; 3]| {
                let [aft, up] = place(p[0], p[1]);
                [aft, up, p[2]]
            };
            numbers(places).as_chunks::<3>().0.iter().map(along).collect()
        };
        let stripe_colour = |which: usize| {
            stripes.get(which)?.split(' ').next().filter(|c| c.starts_with(char::is_alphabetic))
        };
        // Most that do not fold are half in the hull.
        let gear = b[9].strip_prefix("gear ").map(numbers);
        let gear = gear.as_deref();
        let mut look = Self {
            measured: b[2] == "drawing" && g.len() < 8,
            tail_source: t[2],
            length: own,
            fair: fair(&outline, if b[2] == "drawing" { 0.005 } else { 0.010 }),
            fairings: gear.map_or([0.0; 2], |g| [g[0], g[1]]),
            wheel_shows: gear.map_or(0.10, |g| g[2]),
            outline,
            boxy: b[7].parse().expect("how flat its sides are"),
            cut: lines("section").find(|f| f[1].split(' ').any(|g| g == id)).map_or(
                Cut { waist: 0.5, powers: [2.15; 2] },
                |f| {
                    let n = numbers(f[3]);
                    Cut { waist: n[0], powers: [n[1], n[2]] }
                },
            ),
            fabric: lines("battens").find(of_it).map(|f| Fabric {
                battens: f[3..].iter().map(|b| batten(b.trim_start_matches("waist "), &place)).collect(),
                waist: f[3..].iter().position(|b| b.starts_with("waist ")).expect("where a hull is widest"),
            }),
            runner: lines("wheels")
                .find(of_it)
                .and_then(|w| w.get(6).map(|r| numbers(r)))
                .map_or(vec![], |r| r.as_chunks::<2>().0.iter().map(|p| place(p[0], p[1])).collect()),
            doors: lines("doors").find(of_it).map(|d| {
                let n = numbers(d[3]);
                [n[0], n[1], n[2]]
            }),
            engine: lines("engine").find(of_it).map(|e| {
                let n = numbers(e[3]);
                [n[0], n[1]].map(|aft| place(aft, 0.0)[0])
            }),
            slots: lines("engine")
                .find(of_it)
                .and_then(|e| e.get(4).map(|s| numbers(s)))
                .map_or(vec![], |s| {
                    s.as_chunks::<2>().0.iter().map(|ends| ends.map(|aft| place(aft, 0.0)[0])).collect()
                }),
            inlet: lines("inlet").find(of_it).map_or(0.0, |n| numbers(n[3])[0]),
            tail_corner: t.get(5).and_then(|c| numbers(c).get(2).copied()).unwrap_or(0.0),
            window: lines("window").find(of_it).map_or(vec![], |w| {
                numbers(w[3]).as_chunks::<2>().0.iter().map(|p| place(p[0], p[1])).collect()
            }),
            hood: Hood::of(id, &place),
            rests: Rests::of(id, &place),
            incidence: wing.get(2).copied().unwrap_or(2.5),
            glass,
            open: open.is_some(),
            posts: if b[6] == "-" {
                vec![]
            } else {
                let wide = |p: &'static str| {
                    let (aft, half) =
                        p.split_once('/').map_or((p, 0.022), |(aft, all)| (aft, numbers(all)[0] / 2.0));
                    [place(numbers(aft)[0], 0.0)[0], half]
                };
                b[6].split(' ').map(wide).collect()
            },
            fin: None,
            rudder: fin.last().copied().unwrap_or(0.0),
            rudder_above,
            corners: t.get(5).map(|c| numbers(c)).map(|n| [n[0], n[1]]),
            horn: t.get(6).map(|c| numbers(c)).map(|n| [n[0], n[1], n[2]]),
            stabiliser: Stabiliser {
                front: [0.0, 0.0],
                root: s[2],
                tip: s[3],
                half: s[4],
                sweep: s[5],
                elevator: s[6],
                slope: s.get(7).copied().unwrap_or(0.0),
            },
            moving: Moving::of(id)?,
            strut: b[9].strip_prefix("strut ").map(|t| {
                let n = numbers(t);
                let [aft, up] = place(n[0], n[1]);
                [aft, up, n[2], n.get(3).copied().unwrap_or(0.09)]
            }),
            rise: {
                assert!(rise.len() % 2 == 1, "dihedral of {id}");
                [[0.0, rise[0]]].into_iter().chain(rise[1..].as_chunks::<2>().0.iter().copied()).collect()
            },
            tip: match g[5] {
                "-" => Tip::Plain,
                "round" => Tip::Round,
                "down" => Tip::Down,
                "lip" => Tip::Lip,
                height => Tip::Winglet(height.parse().expect("height of a winglet")),
            },
            paint: [trim[0], trim[1], trim[2]],
            trim: trim.get(3).copied().unwrap_or("-"),
            tips: trim.get(4).map_or(0.945, |t| t.parse().expect("where the paint of the tips starts")),
            neck: lines("neck").find(|f| f[1] == id).map(|f| {
                let n = numbers(f[3]);
                [place(n[0], 0.0)[0], place(n[1], 0.0)[0], n[2]]
            }),
            stripe: stripe(0),
            stripe_colour: stripe_colour(0),
            second_stripe: stripe(1),
            second_colour: stripe_colour(1),
            gaps: marks.as_ref().and_then(|m| m.get(5)).filter(|g| **g != "-").map_or(vec![], |gaps| {
                let along = |g: &[f64; 2]| g.map(|aft| place(aft, 0.0)[0]);
                numbers(gaps).as_chunks::<2>().0.iter().map(along).collect()
            }),
            nose_point: marks.as_ref().and_then(|m| m.get(6)).map(|nose| {
                let n = numbers(nose);
                let [aft, up] = place(n[1], n[2]);
                [place(n[0], 0.0)[0], aft, up, n.get(3).copied().unwrap_or(0.0)]
            }),
            name: marks.as_ref().map(|m| {
                let words: Vec<&str> = m[4].splitn(5, ' ').collect();
                let (how, colour) = words[0].split_once('/').unwrap_or((words[0], ""));
                let at = |i: usize| words.get(i).map_or(0.0, |w| w.parse().expect("place of a name"));
                let [aft, up] = place(at(1), at(2));
                Name { how, colour, at: [aft, up, at(3)], words: words.get(4).copied().unwrap_or("") }
            }),
            bumps: lines("wing").find(of_it).and_then(|w| w.get(4).map(|b| numbers(b))).unwrap_or_default(),
            eyes: lines("eyes")
                .find(of_it)
                .map_or(vec![], |e| numbers(e[3]).iter().map(|&aft| place(aft, 0.0)[0]).collect()),
            thick: lines("wing")
                .find(of_it)
                .map_or(vec![], |w| numbers(w[3]).as_chunks::<2>().0.iter().map(|p| [p[0], p[1]]).collect()),
            plan: numbers(&plan[2..].join(" "))
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| [p[0], p[1], p[2]])
                .collect(),
        };
        for i in 0..look.glass.len() {
            if look.open || look.glass[i][1].is_infinite() {
                look.glass[i][1] = look.ring(look.glass[i][0])[0];
            }
        }
        // The tail keeps its size. It is placed from the rear end, and stands on the hull.
        let end = long - wing[0];
        let foot = look.ring(end - fin.first().unwrap_or(&s[0]))[0];
        look.fin = (!fin.is_empty()).then(|| [0, 2, 4, 6].map(|i| [end - fin[i], foot + fin[i + 1]]));
        look.stabiliser.front = [end - s[0], foot + s[1]];
        Some(look)
    }

    pub fn nose(&self) -> f64 {
        self.outline[0][0]
    }

    /// End of the hull, of the rudder or of the tailplane.
    pub fn tail(&self) -> f64 {
        let s = &self.stabiliser;
        let ends = [self.outline.last().unwrap()[0], s.front[0] + s.root, s.front[0] + s.sweep + s.tip];
        ends.into_iter().chain(self.fin.iter().flat_map(|f| [f[2][0], f[3][0]])).fold(0.0, f64::max)
    }

    /// Top, bottom and half width of the hull. Smooth, and round at the nose.
    pub fn ring(&self, aft: f64) -> [f64; 3] {
        let [top, bottom, wide] = self.deck(aft);
        let hood = self.hood.as_ref().and_then(|h| h.at(aft));
        [hood.map_or(top, |h| top.max(h[0])), bottom, wide]
    }

    /// The same without the hood that stands on it.
    pub fn deck(&self, aft: f64) -> [f64; 3] {
        between(&self.fair, self.outline[0][0], self.outline.last().unwrap()[0], aft)
    }

    /// The right side of a hull covered with fabric, cut across: see `Fabric::side`.
    pub fn side(&self, aft: f64) -> Option<Vec<[f64; 2]>> {
        self.fabric.as_ref().map(|f| f.side(self.deck(aft), self.nose(), self.cut.powers, aft))
    }

    /// Volume of the hull, m³, and the area of its side, m².
    pub fn size(&self) -> (f64, f64) {
        const STEPS: usize = 200;
        let (from, to) = (self.nose(), self.outline.last().unwrap()[0]);
        let step = (to - from) / STEPS as f64;
        // Section of an ellipse, or of a box with round corners.
        let full = std::f64::consts::PI + (3.8 - std::f64::consts::PI) * self.boxy;
        (0..STEPS).fold((0.0, 0.0), |(volume, side), i| {
            let aft = from + (i as f64 + 0.5) * step;
            let [top, bottom, wide] = self.ring(aft);
            let tall = top - bottom;
            // Four halves of the area on the right, in parts of the height and of half the width.
            let full = self.side(aft).map_or(full, |s| {
                s.array_windows().fold(0.0, |sum, [a, b]| sum + 2.0 * (a[0] + b[0]) * (b[1] - a[1]))
            });
            (volume + full * wide * tall / 2.0 * step, side + tall * step)
        })
    }

    /// None with a V tail.
    pub fn upright(&self) -> Option<Upright> {
        const STEPS: usize = 40;
        let [foot, front, rear, heel] = self.fin?;
        let [top, bottom, _] = self.ring(foot[0]);
        let (low, high) = ((top + bottom) / 2.0, (front[1] + rear[1]) / 2.0);
        let step = (high - low) / STEPS as f64;
        let edge = |a: [f64; 2], b: [f64; 2], up: f64| a[0] + (b[0] - a[0]) * (up - a[1]) / (b[1] - a[1]);
        let (area, aft, up) = (0..STEPS).fold((0.0, 0.0, 0.0), |(area, aft, up), i| {
            let here = low + (i as f64 + 0.5) * step;
            let lead = edge(foot, front, here);
            let chord = edge(heel, rear, here).min(rear[0].max(heel[0])) - lead;
            (area + chord * step, aft + chord * step * (lead + 0.25 * chord), up + chord * step * here)
        });
        Some(Upright { area, height: high - low, quarter: [aft / area, up / area] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gliders::{all, glider, published};

    #[test]
    fn every_glider_has_a_believable_shape() {
        // All of them, so that one run names everything that is wrong.
        let wrong =
            all().filter(|(id, name)| std::panic::catch_unwind(|| believable(id, name)).is_err()).count();
        assert!(wrong == 0, "{wrong} gliders");
    }

    fn believable(id: &str, name: &str) {
        let length = published().find(|p| p.id == id).and_then(|p| p.length);
        let look = Look::of(id, length).unwrap_or_else(|| panic!("no shape for {name}"));
        let long = look.tail() - look.nose();
        let wanted = length.unwrap_or(look.length);
        assert!((long / wanted - 1.0).abs() < 0.02, "{name}: {long:.2} m long instead of {wanted}");
        // A dihedral written in the place of the tip would be a winglet of 2 m.
        assert!(!matches!(look.tip, Tip::Winglet(h) if !(0.15..=0.8).contains(&h)), "{name}: winglets");
        // The hull neither turns inside out nor bulges between the known places.
        let widest = look.outline.iter().fold(0.0, |m: f64, r| m.max(r[3]));
        for i in 0..=400 {
            let [top, bottom, wide] = look.ring(look.nose() + long * i as f64 / 400.0);
            assert!(top >= bottom - 1e-9 && wide > -1e-9 && wide <= widest + 0.012, "{name}: {i}");
        }
        for r in &look.outline {
            let ring = look.deck(r[0]);
            let off = (0..3).fold(0.0, |m: f64, k| m.max((ring[k] - r[k + 1]).abs()));
            assert!(
                off < 0.012,
                "{name}: the hull passes {:.0} mm from the point {} m aft",
                1000.0 * off,
                r[0]
            );
        }
        let (volume, side) = look.size();
        if let Some(p) = published().find(|p| p.id == id) {
            // Tail surfaces as large as gliders of that size have. That of the Puchacz is the largest.
            let mac = p.area / p.span;
            let g = glider(id).unwrap();
            let flat = g.tailplane.area * (g.tailplane.aft - g.cg_aft) / (p.area * mac);
            let upright = g.fin.area * (g.fin.aft - g.cg_aft) / (p.area * p.span);
            println!(
                "{id:14} {volume:.2} m³ {side:.2} m²  tailplane {:.2} m², volume {flat:.2}  fin {:.2} m², \
                 volume {upright:.4}, aspect {:.1}  {}",
                g.tailplane.area, g.fin.area, g.fin.effective_aspect, look.tail_source
            );
            assert!((0.33..0.85).contains(&flat), "{name}: tailplane, {flat:.2}");
            assert!((0.010..0.035).contains(&upright), "{name}: fin, {upright:.4}");
        }
        assert!((0.7..4.0).contains(&volume), "{name}: {volume:.2} m³");
        // Somebody fits under the canopy, and sees out.
        let (front, rear) = (look.glass[0], look.glass[look.glass.len() - 1]);
        assert!(rear[0] - front[0] > 0.5 && rear[0] < 1.1, "{name}: canopy");
        assert!(look.plan[0] == [0.0, 1.0, 0.0] && look.plan.last().unwrap()[0] == 1.0, "{name}: wing");
        // What moves lies on the wing, in order, and has flaps if the glider does.
        let m = &look.moving;
        let (from, to) = m.ailerons;
        let deep = |depth: (f64, f64)| [depth.0, depth.1].iter().all(|d| (0.11..0.56).contains(d));
        assert!(from < to && to < 1.0 && deep(m.aileron_depth), "{name}: ailerons");
        assert!(m.flap_depth.is_none_or(|d| from > 0.4 && deep(d)), "{name}: flaps");
        let flapped = published().any(|p| p.id == id && p.flaps);
        assert!(flapped != m.settings.is_empty(), "{name}: settings of the flaps");
        assert!(flapped == (m.flap_depth.is_some() || from < 0.1), "{name}: flaps from the hull on");
        let all: Vec<f64> = m.settings.iter().copied().chain(m.landing.map(|l| l.0)).collect();
        assert!(all.is_sorted_by(|a, b| a < b) && (!flapped || all[0] < 0.0), "{name}: {all:?}");
        let b = m.brakes;
        assert!(b.span.0 < b.span.1 && (0.3..0.8).contains(&b.place), "{name}: airbrakes");
        assert!((0.09..=0.40).contains(&b.height), "{name}: airbrakes, {} m", b.height);
        // Those of the trailing edge end before the ailerons start.
        assert!(b.span.1 <= from || b.side != Side::Edge, "{name}: airbrakes on the ailerons");
    }
}
