//! Outlines of our gliders over drawings and photographs, from `data/drawings.csv`.

use crate::escape;
use soaring_core::glider::Glider;
use soaring_core::looks::Look;

const DRAWINGS: &str = include_str!("../../data/drawings.csv");

/// Where the glider is on a picture: the tip of its nose, then one metre aft and one metre up, or out, in pixels.
struct Place {
    nose: [f64; 2],
    aft: [f64; 2],
    up: [f64; 2],
}

/// One line of an outline, in metres aft of the datum and above it, or out from the middle.
struct Line {
    class: &'static str,
    points: Vec<[f64; 2]>,
}

fn lines(kind: &'static str, fields: usize) -> impl Iterator<Item = Vec<&'static str>> {
    DRAWINGS.lines().map(move |l| l.splitn(fields, ',').collect::<Vec<_>>()).filter(move |f| f[0] == kind)
}

fn hull(look: &Look) -> impl DoubleEndedIterator<Item = (f64, [f64; 3])> + Clone {
    let (from, to) = (look.nose(), look.outline.last().unwrap()[0]);
    // Closer together where the nose is round.
    (0..=80).map(move |i| from + (to - from) * (i as f64 / 80.0).powi(2)).map(|aft| (aft, look.ring(aft)))
}

fn side(g: &Glider) -> Vec<Line> {
    let look = &g.look;
    let top = hull(look).map(|(aft, ring)| [aft, ring[0]]);
    let bottom = hull(look).rev().map(|(aft, ring)| [aft, ring[1]]);
    let mut lines = vec![
        Line { class: "shape", points: top.chain(bottom).collect() },
        Line { class: "detail", points: look.glass.clone() },
        Line { class: "detail", points: vec![[0.0, 0.0], [g.wing[0].chord, 0.0]] },
    ];
    if let Some([foot, front, rear, heel]) = look.fin {
        let hinge = |a: [f64; 2], b: [f64; 2]| [0, 1].map(|k| b[k] + (a[k] - b[k]) * look.rudder);
        lines.push(Line { class: "shape", points: vec![foot, front, rear, heel, foot] });
        lines.push(Line { class: "detail", points: vec![hinge(foot, heel), hinge(front, rear)] });
    }
    let s = look.stabiliser;
    lines.push(Line { class: "shape", points: vec![s.front, [s.front[0] + s.root, s.front[1]]] });
    lines.extend(g.wheels.iter().map(|w| {
        let round = (0..=24).map(|i| (i as f64 * 15.0).to_radians().sin_cos());
        let points =
            round.map(|(sine, cosine)| [w.aft + w.radius * cosine, w.height + w.radius * sine]).collect();
        Line { class: "detail", points }
    }));
    lines
}

fn plan(g: &Glider) -> Vec<Line> {
    let look = &g.look;
    let right = hull(look).map(|(aft, ring)| [aft, ring[2]]);
    let left = hull(look).rev().map(|(aft, ring)| [aft, -ring[2]]);
    let mut lines = vec![Line { class: "shape", points: right.chain(left).collect() }];
    let s = look.stabiliser;
    let (front, half) = (s.front[0], s.half * s.slope.to_radians().cos());
    let tip = g.wing.last().unwrap().span;
    // Place along the chord, 0 in front and 1 behind, at a distance out, 1 at the tip.
    let along = |out: f64, chord: f64| {
        let out = out * tip;
        let i = g.wing.partition_point(|w| w.span <= out).clamp(1, g.wing.len() - 1);
        let (a, b) = (&g.wing[i - 1], &g.wing[i]);
        let t = (out - a.span) / (b.span - a.span);
        let place = |w: &soaring_core::glider::Station| w.leading_edge + chord * w.chord;
        [place(a) + (place(b) - place(a)) * t, out]
    };
    for side in [1.0, -1.0] {
        let mut add = |class, points: Vec<[f64; 2]>| {
            lines.push(Line { class, points: points.into_iter().map(|p| [p[0], side * p[1]]).collect() })
        };
        let leading = g.wing.iter().map(|w| [w.leading_edge, w.span]);
        let trailing = g.wing.iter().rev().map(|w| [w.leading_edge + w.chord, w.span]);
        add("shape", leading.chain(trailing).collect());
        add(
            "shape",
            vec![
                [front, 0.0],
                [front + s.sweep, half],
                [front + s.sweep + s.tip, half],
                [front + s.root, 0.0],
            ],
        );
        let hinge = 1.0 - s.elevator;
        add("detail", vec![[front + hinge * s.root, 0.0], [front + s.sweep + hinge * s.tip, half]]);
        let m = &g.look.moving;
        let hinged = |out: f64| along(out, 1.0 - m.depth(out));
        let (from, to) = m.ailerons;
        add("detail", vec![along(from, 1.0), hinged(from), hinged(to), along(to, 1.0)]);
        if m.flap_depth.is_some() {
            add("detail", vec![hinged(0.05), hinged(from - 0.001)]);
        }
        let (from, to) = m.brakes.span;
        add("detail", vec![along(from, m.brakes.place), along(to, m.brakes.place)]);
    }
    lines
}

/// An outline, over its picture if there is one, and whether there was.
fn view(id: &str, g: &Glider, from: &'static str) -> (String, bool) {
    let drawn = if from == "side" { side(g) } else { plan(g) };
    let entry = lines("drawing", 6).find(|f| f[1] == id && f[2] == from);
    let picture = entry.as_ref().and_then(|e| lines("picture", 7).find(|p| p[1] == e[3]));
    let (length, nose_up) =
        (g.hull.tail - g.hull.nose, if from == "side" { g.look.ring(g.hull.nose)[0] } else { 0.0 });
    let alone = Place { nose: [0.0, 0.0], aft: [100.0, 0.0], up: [0.0, -100.0] };
    let place = entry.as_ref().map_or(alone, |e| {
        let n: Vec<f64> =
            e[4].split_whitespace().map(|n| n.parse().expect("a place in drawings.csv")).collect();
        let aft = [(n[2] - n[0]) / length, (n[3] - n[1]) / length];
        // Up is up on the picture too, or towards the third place. In a plan, both sides are the same.
        let to = n.get(4..6).map_or([0.0, -1.0], |t| [t[0] - n[0], t[1] - n[1]]);
        let turn = if aft[1] * to[0] - aft[0] * to[1] > 0.0 { 1.0 } else { -1.0 };
        Place { nose: [n[0], n[1]], aft, up: [aft[1] * turn, -aft[0] * turn] }
    });
    let at = |p: &[f64; 2]| {
        let (aft, up) = (p[0] - g.hull.nose, p[1] - nose_up);
        [0, 1].map(|k| place.nose[k] + place.aft[k] * aft + place.up[k] * up)
    };
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    let mut paths = String::new();
    for line in &drawn {
        let mut path = String::new();
        for (i, point) in line.points.iter().enumerate() {
            let [x, y] = at(point);
            (low, high) = ([low[0].min(x), low[1].min(y)], [high[0].max(x), high[1].max(y)]);
            path += &format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" });
        }
        paths += &format!("<path class=\"{}\" d=\"{path}\"/>", line.class);
    }
    let margin = 0.04 * (high[0] - low[0]).max(high[1] - low[1]);
    let [x, y] = low.map(|l| l - margin);
    let [wide, tall] = [0, 1].map(|k| high[k] - low[k] + 2.0 * margin);
    let mut image = String::new();
    let mut says = "No drawing or photograph has been laid under it yet.".to_string();
    if let (Some(e), Some(p)) = (&entry, &picture) {
        let end = if p[3] == "0" { p[2].rsplit('.').next().unwrap() } else { "png" };
        let file = format!("{}.{end}", p[1]);
        let note = if e[5].is_empty() { String::new() } else { format!(" ({})", e[5]) };
        let page = if p[3] == "0" { String::new() } else { format!(", page {}", p[3]) };
        says = format!("Over: <a href=\"{}\">{}</a>{page}{}.", escape(p[2]), escape(p[6]), escape(&note));
        if std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/drawings").join(&file).exists() {
            image = format!("<image href=\"../drawings/{file}\" width=\"{}\" height=\"{}\"/>", p[4], p[5]);
        } else {
            says += " Fetch it with <code>python3 tools/drawings.py</code>.";
        }
    }
    let hide =
        if image.is_empty() { "" } else { "<label><input type=\"checkbox\" checked> our outline</label>" };
    let figure = format!(
        "<figure class=\"{}\">{hide}<svg viewBox=\"{x:.0} {y:.0} {wide:.0} {tall:.0}\" role=\"img\" \
         aria-label=\"Outline from the {from}\">{image}<g class=\"ours\">{paths}</g></svg><figcaption>{says}</figcaption></figure>",
        if image.is_empty() { "alone" } else { "over" },
    );
    (figure, entry.is_some())
}

/// Both views, and what they are laid over in a few words.
pub fn outlines(id: &str, g: &Glider) -> (String, &'static str) {
    let ((side, first), (plan, second)) = (view(id, g, "side"), view(id, g, "plan"));
    let over = match (first, second) {
        (true, true) => "both",
        (true, false) => "side",
        _ => "–",
    };
    (format!("{side}\n{plan}"), over)
}
