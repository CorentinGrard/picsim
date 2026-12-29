//! What each glider looks like, from `data/shapes.csv`: outline of the hull, canopy, tail and plan of the wing.
//!
//! The flight model takes its sizes from here too, so what is drawn is what flies. The table says which shapes
//! were measured on drawings, and which are estimated by eye.

const SHAPES: &str = include_str!("../data/shapes.csv");

/// All positions are in metres: aft of the datum (leading edge of the wing at the root) and above it.
#[derive(Clone, Debug)]
pub struct Look {
    /// Whether it was measured on a drawing of this type.
    pub measured: bool,
    /// Length of the type that was drawn, for those whose own is not published.
    pub length: f64,
    /// Along the hull: aft, top, bottom, half width.
    pub outline: Vec<[f64; 4]>,
    /// From 0 for a round hull to 1 for one with flat sides.
    pub boxy: f64,
    /// Lower edge of the canopy from front to rear. For an open cockpit, only where the opening starts and ends.
    pub glass: Vec<[f64; 2]>,
    pub open: bool,
    /// Frames across the canopy.
    pub posts: Vec<f64>,
    /// Front of the foot, front and rear of the top, rear of the foot. None with a V tail.
    pub fin: Option<[[f64; 2]; 4]>,
    /// Part of the fin that is rudder.
    pub rudder: f64,
    pub stabiliser: Stabiliser,
    /// Whether the tailplane turns as a whole, without a separate elevator.
    pub flying: bool,
    /// From the hull (aft, up) to this part of the half span.
    pub strut: Option<[f64; 3]>,
    /// Dihedral: from this part of the half span on, this many degrees.
    pub rise: Vec<[f64; 2]>,
    pub tip: Tip,
    /// Names of colours: hull, wings, trim.
    pub paint: [&'static str; 3],
    /// Where the trim goes: n nose, t wing tips, r rudder, s stripe.
    pub trim: &'static str,
    /// Half wing: distance out compared with the half span, then chord and leading edge compared with the root chord.
    pub plan: Vec<[f64; 3]>,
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
    /// Slope of a V tail, degrees.
    pub slope: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tip {
    Plain,
    Round,
    /// Its height, metres.
    Winglet(f64),
    /// Turned down, with a small wheel under it.
    Down,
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

fn lines(kind: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    SHAPES.lines().map(|l| l.split(',').map(str::trim).collect::<Vec<_>>()).filter(move |f| f[0] == kind)
}

fn numbers(text: &str) -> Vec<f64> {
    text.split_whitespace().map(|n| n.parse().unwrap_or_else(|_| panic!("{n} in shapes.csv"))).collect()
}

impl Look {
    /// `length` is the published one, if any: the body is stretched to it, because gliders of one family share a cockpit
    /// but not always a tail.
    pub fn of(id: &str, length: Option<f64>) -> Option<Self> {
        let g = lines("glider").find(|f| f[1] == id)?;
        let b = lines("body").find(|f| f[1] == g[2])?;
        let plan = lines("plan").find(|f| f[1] == g[3])?;
        let own: f64 = b[3].parse().ok()?;
        let (ring, fin) = (numbers(b[8]), if b[9] == "-" { vec![] } else { numbers(b[9]) });
        let ends =
            [ring[ring.len() - 4], fin.get(4).copied().unwrap_or(0.0), fin.get(6).copied().unwrap_or(0.0)];
        let drawn = ends.into_iter().fold(0.0, f64::max);
        let wing = numbers(b[4]);
        // The cockpit keeps its size and its place in front of the wing; what changes is behind.
        let behind = (length.unwrap_or(own) - wing[0]) / (drawn - wing[0]);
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
        let s = numbers(b[10]);
        let rise = numbers(g[4]);
        let trim: Vec<&str> = g[6].split_whitespace().collect();
        let mut look = Self {
            measured: b[2] == "drawing" && g.len() < 8,
            length: own,
            outline,
            boxy: b[7].parse().expect("how flat its sides are"),
            glass,
            open: open.is_some(),
            posts: if b[6] == "-" {
                vec![]
            } else {
                numbers(b[6]).iter().map(|&aft| place(aft, 0.0)[0]).collect()
            },
            fin: (!fin.is_empty()).then(|| [0, 1, 2, 3].map(|i| place(fin[2 * i], fin[2 * i + 1]))),
            rudder: fin.last().copied().unwrap_or(0.0),
            stabiliser: Stabiliser {
                front: place(s[0], s[1]),
                root: s[2],
                tip: s[3],
                half: s[4],
                sweep: s[5],
                slope: s.get(6).copied().unwrap_or(0.0),
            },
            flying: b[11] == "flying",
            strut: b[11].strip_prefix("strut ").map(|t| {
                let n = numbers(t);
                let [aft, up] = place(n[0], n[1]);
                [aft, up, n[2]]
            }),
            rise: match rise[..] {
                [all] => vec![[0.0, all]],
                [inner, from, outer] => vec![[0.0, inner], [from, outer]],
                _ => panic!("dihedral of {id}"),
            },
            tip: match g[5] {
                "-" => Tip::Plain,
                "round" => Tip::Round,
                "down" => Tip::Down,
                height => Tip::Winglet(height.parse().expect("height of a winglet")),
            },
            paint: [trim[0], trim[1], trim[2]],
            trim: trim.get(3).copied().unwrap_or("-"),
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
        Some(look)
    }

    pub fn nose(&self) -> f64 {
        self.outline[0][0]
    }

    /// End of the hull or of the rudder.
    pub fn tail(&self) -> f64 {
        let hull = self.outline.last().unwrap()[0];
        self.fin.map_or(hull, |f| f[2][0].max(f[3][0]).max(hull))
    }

    /// Top, bottom and half width of the hull. Smooth, without bulges between the known places, and round at the nose.
    pub fn ring(&self, aft: f64) -> [f64; 3] {
        let o = &self.outline;
        // Against the root of the distance, a round nose is a straight line.
        let along = |aft: f64| (aft - o[0][0]).max(0.0).sqrt();
        let i = o.partition_point(|r| r[0] <= aft).clamp(1, o.len() - 1) - 1;
        let step = |i: usize| along(o[i + 1][0]) - along(o[i][0]);
        let t = ((along(aft) - along(o[i][0])) / step(i)).clamp(0.0, 1.0);
        [1, 2, 3].map(|k| {
            let slope = |i: usize| (o[i + 1][k] - o[i][k]) / step(i);
            // Slope at a known place: none at a peak, else the harmonic mean of both sides.
            let at = |i: usize| {
                if i == 0 {
                    return slope(0);
                }
                if i + 1 == o.len() {
                    return slope(i - 1);
                }
                let (a, b) = (slope(i - 1), slope(i));
                if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
            };
            let (a, b, h) = (o[i][k], o[i + 1][k], step(i));
            let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * a
                + (t3 - 2.0 * t2 + t) * h * at(i)
                + (3.0 * t2 - 2.0 * t3) * b
                + (t3 - t2) * h * at(i + 1)
        })
    }

    /// Volume of the hull, m³, and the area of its side, m².
    pub fn size(&self) -> (f64, f64) {
        const STEPS: usize = 200;
        let (from, to) = (self.nose(), self.outline.last().unwrap()[0]);
        let step = (to - from) / STEPS as f64;
        // Section of an ellipse, or of a box with round corners.
        let full = std::f64::consts::PI + (3.8 - std::f64::consts::PI) * self.boxy;
        (0..STEPS).fold((0.0, 0.0), |(volume, side), i| {
            let [top, bottom, wide] = self.ring(from + (i as f64 + 0.5) * step);
            let tall = top - bottom;
            (volume + full * wide * tall / 2.0 * step, side + tall * step)
        })
    }

    /// Mean chord of the fin, and the middle of its leading edge: aft and up.
    pub fn fin_middle(&self) -> Option<(f64, [f64; 2])> {
        let [foot, front, rear, heel] = self.fin?;
        let chord = (heel[0] - foot[0] + rear[0] - front[0]) / 2.0;
        Some((chord, [(foot[0] + front[0]) / 2.0, (foot[1] + front[1]) / 2.0]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gliders::{all, published};

    #[test]
    fn every_glider_has_a_believable_shape() {
        for (id, name) in all() {
            let length = published().find(|p| p.id == id).and_then(|p| p.length);
            let look = Look::of(id, length).unwrap_or_else(|| panic!("no shape for {name}"));
            let long = look.tail() - look.nose();
            let wanted = length.unwrap_or(look.length);
            assert!((long / wanted - 1.0).abs() < 0.02, "{name}: {long:.2} m long instead of {wanted}");
            // The hull neither turns inside out nor bulges between the known places.
            let widest = look.outline.iter().fold(0.0, |m: f64, r| m.max(r[3]));
            for i in 0..=400 {
                let [top, bottom, wide] = look.ring(look.nose() + long * i as f64 / 400.0);
                assert!(top >= bottom - 1e-9 && wide > -1e-9 && wide <= widest + 1e-9, "{name}: {i}");
            }
            let (volume, side) = look.size();
            if let Some(p) = published().find(|p| p.id == id) {
                // Tail surfaces as large as gliders of that size have.
                let mac = p.area / p.span;
                let flat = look.stabiliser.area() * look.stabiliser.quarter()[0] / (p.area * mac);
                let fin = look.fin.map_or(0.0, |f| {
                    let (mean, _) = look.fin_middle().unwrap();
                    mean * (f[1][1] - f[0][1])
                });
                println!(
                    "{id:14} {volume:.2} m³ {side:.2} m²  tail volume {flat:.2}  fin {fin:.2} m²  tailplane {:.2} m²",
                    look.stabiliser.area()
                );
            }
            assert!((0.7..4.0).contains(&volume), "{name}: {volume:.2} m³");
            // Somebody fits under the canopy, and sees out.
            let (front, rear) = (look.glass[0], look.glass[look.glass.len() - 1]);
            assert!(rear[0] - front[0] > 0.5 && rear[0] < 1.0, "{name}: canopy");
            assert!(look.plan[0] == [0.0, 1.0, 0.0] && look.plan.last().unwrap()[0] == 1.0, "{name}: wing");
        }
    }
}
