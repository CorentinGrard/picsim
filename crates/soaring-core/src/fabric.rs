//! Hulls of steel tubes covered with fabric, like that of the K 8. Long battens hold it away from the tubes. It is flat
//! between them, so the hull has edges along them, and is smooth only at the nose and below the canopy.

use std::f64::consts::FRAC_PI_2;

/// Aft, up, and how far out, as a part of half the width of the hull there. Up is minus infinity at the bottom of the hull.
pub type Batten = Vec<[f64; 3]>;

#[derive(Clone, Debug)]
pub struct Fabric {
    /// From the lowest up.
    pub battens: Vec<Batten>,
    /// Which of them runs where the hull is widest.
    pub waist: usize,
}

/// The nose is a shell without edges as far as this.
const SHELL: [f64; 2] = [0.04, 0.60];
/// Over this distance an edge grows out of a smooth side, or ends in a flat one.
const FADE: f64 = 0.35;
/// How far on both sides of a batten the fabric is bent.
const BEND: f64 = 0.011;
/// Steps between two battens.
const STEPS: usize = 5;

fn ease(from: f64, to: f64, at: f64) -> f64 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Up and out. It may run into the `bottom` of the hull, and then along that.
fn along(batten: &Batten, bottom: f64, aft: f64) -> [f64; 2] {
    let i = batten.partition_point(|p| p[0] < aft).clamp(1, batten.len() - 1);
    let (a, b) = (batten[i - 1], batten[i]);
    let t = ((aft - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
    mix([a[1].max(bottom), a[2]], [b[1].max(bottom), b[2]], t)
}

/// On a curve of this power around the widest place, both parts of its size.
fn round(angle: f64, powers: [f64; 2]) -> [f64; 2] {
    let p = if angle < 0.0 { powers[1] } else { powers[0] };
    let (up, out) = angle.sin_cos();
    let out = out.max(0.0);
    let far = (out.powf(p) + up.abs().powf(p)).powf(1.0 / p);
    [out / far, up / far]
}

impl Fabric {
    /// How many points `side` gives, and which of them is the widest place.
    pub fn count(&self) -> (usize, usize) {
        ((self.battens.len() + 1) * STEPS + 1, (self.waist + 1) * STEPS)
    }

    /// The right side of the hull cut across, from the middle of its bottom to that of its top: how far out, as a part of
    /// half the width, and how high, as a part of the whole height. `ring` is the hull there: top, bottom, half width; the
    /// nose is at `nose`, and `powers` are those of the smooth hull above and below its widest place.
    pub fn side(
        &self,
        [top, bottom, wide]: [f64; 3],
        nose: f64,
        powers: [f64; 2],
        aft: f64,
    ) -> Vec<[f64; 2]> {
        let (tall, wide) = ((top - bottom).max(1e-6), wide.max(1e-6));
        let edged = ease(SHELL[0], SHELL[1], aft - nose);
        let last = self.battens.len() + 1;
        let middle = self.waist + 1;
        let waist = ((along(&self.battens[self.waist], bottom, aft)[0] - bottom) / tall).clamp(0.15, 0.85);
        let waist = 0.5 + (waist - 0.5) * edged;
        let powers = powers.map(|p| 2.15 + (p - 2.15) * edged);
        let smooth = |node: f64| {
            let angle = if node < middle as f64 {
                FRAC_PI_2 * (node / middle as f64 - 1.0)
            } else {
                FRAC_PI_2 * (node - middle as f64) / (last - middle) as f64
            };
            let [out, up] = round(angle, powers);
            [out, waist + up * if up < 0.0 { waist } else { 1.0 - waist }]
        };
        // Where each edge is, how sharp it is, and how much of it has ended.
        let mut nodes = vec![([0.0, 0.0], edged, 0.0)];
        for (i, batten) in self.battens.iter().enumerate() {
            let [up, out] = along(batten, bottom, aft);
            let (from, to) = (batten[0][0], batten[batten.len() - 1][0]);
            let there = edged * ease(from - FADE, from, aft);
            let own = [out, ((up - bottom) / tall).clamp(0.0, 1.0)];
            nodes.push((
                mix(smooth((i + 1) as f64), own, there),
                there,
                if i == self.waist { 0.0 } else { ease(to - FADE, to, aft) },
            ));
        }
        nodes.push(([0.0, 1.0], edged, 0.0));
        let known = nodes.clone();
        for i in 1..last {
            let gone = known[i].2;
            if gone > 0.0 {
                let before = (0..i).rev().find(|&k| known[k].2 < 1.0).unwrap_or(0);
                let after = (i + 1..=last).find(|&k| known[k].2 < 1.0).unwrap_or(last);
                let t = (i - before) as f64 / (after - before) as f64;
                nodes[i].0 = mix(known[i].0, mix(known[before].0, known[after].0, t), gone);
                nodes[i].1 += (known[before].1.min(known[after].1) - nodes[i].1) * gone;
            }
        }
        let mut side = Vec::with_capacity(self.count().0);
        for i in 0..last {
            let ((a, sharp, _), (b, other, _)) = (nodes[i], nodes[i + 1]);
            let (from, to) = (smooth(i as f64), smooth((i + 1) as f64));
            let (off_a, off_b) = ([a[0] - from[0], a[1] - from[1]], [b[0] - to[0], b[1] - to[1]]);
            let long = ((b[0] - a[0]) * wide).hypot((b[1] - a[1]) * tall).max(1e-6);
            let near = (BEND / long).clamp(0.02, 0.22);
            for t in [0.0, near, 1.0 / 3.0, 2.0 / 3.0, 1.0 - near] {
                let (curve, off) = (smooth(i as f64 + t), mix(off_a, off_b, t));
                side.push(mix([curve[0] + off[0], curve[1] + off[1]], mix(a, b, t), sharp.min(other)));
            }
        }
        side.push([0.0, 1.0]);
        side
    }
}

#[cfg(test)]
mod tests {
    use crate::looks::Look;

    #[test]
    fn fabric_is_flat_between_its_battens_and_never_crosses_itself() {
        for id in ["ask13", "ka7", "ka8", "ask18"] {
            let look = Look::of(id, None).unwrap();
            let (points, middle) = look.fabric.as_ref().unwrap().count();
            for i in 1..60 {
                let aft = look.nose() + (look.tail() - look.nose()) * i as f64 / 60.0;
                let side = look.side(aft).unwrap();
                assert_eq!(side.len(), points, "{id}");
                assert_eq!((side[0][0], side[points - 1]), (0.0, [0.0, 1.0]), "{id} at {aft:.2} m");
                assert!(
                    (side[middle][0] - 1.0).abs() < 0.02,
                    "{id} at {aft:.2} m: {:.2} at its widest",
                    side[middle][0]
                );
                assert!(
                    side.windows(2).all(|p| p[1][1] >= p[0][1] - 0.002),
                    "{id} at {aft:.2} m: folded, {side:.2?}"
                );
                assert!(
                    side.iter().all(|p| (0.0..1.02).contains(&p[0])),
                    "{id} at {aft:.2} m: too wide, {side:.2?}"
                );
            }
            // In the middle of the cockpit, behind the round nose: between two edges on the side that hangs below its widest place.
            let side = look.side(look.nose() + 1.0).unwrap();
            for strip in side[..=middle].as_chunks::<5>().0 {
                let [from, to] = [strip[1], strip[4]];
                let long = (to[0] - from[0]).hypot(to[1] - from[1]);
                let off = |p: [f64; 2]| {
                    ((to[0] - from[0]) * (p[1] - from[1]) - (to[1] - from[1]) * (p[0] - from[0])).abs() / long
                };
                assert!(off(strip[2]).max(off(strip[3])) < 0.01, "{id}: not flat, {strip:.3?}");
            }
        }
    }
}
