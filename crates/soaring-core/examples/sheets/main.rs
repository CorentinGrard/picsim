//! Writes a check sheet for every glider: its outline over a drawing or a photograph, its polar beside measured ones, and
//! where each figure comes from. Then open `data/sheets/index.html`.
//!
//! `tools/drawings.py` fetches the pictures first. Without them, the outlines are drawn alone.

mod drawings;
mod polar;

use soaring_core::aero::Airframe;
use soaring_core::glider::{Glider, Tail};
use soaring_core::gliders::{
    Handling, Performance, Published, all, glider, handling, performance, published,
};
use soaring_core::looks::Side;
use soaring_core::polars::{LIMITS, Off, PARTS, judges, off, polars, within};
use std::path::Path;

const STYLE: &str = include_str!("page.css");
const SCRIPT: &str = include_str!("chart.js");

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>\n\
         <meta name=\"viewport\" content=\"width=device-width\"><style>\n{STYLE}</style></head>\n\
         <body><main>\n{body}\n</main><script>\n{SCRIPT}</script></body></html>\n",
        escape(title)
    )
}

fn percent(off: Option<f64>) -> String {
    match off {
        None => "–".into(),
        Some(off) if off.is_infinite() => "too slow".into(),
        Some(off) => format!("{:+.0}%", off * 100.0).replace('-', "−"),
    }
}

/// A mark that says it in words too.
fn mark(good: bool) -> &'static str {
    if good { "<span class=\"good\">within</span>" } else { "<span class=\"bad\">outside</span>" }
}

fn verdict(off: &Option<Off>) -> &'static str {
    off.as_ref().map_or("–", |off| mark(within(off)))
}

/// What we fly, and where that comes from.
struct Figure {
    what: &'static str,
    value: String,
    source: String,
}

impl Figure {
    fn estimated(&self) -> bool {
        self.source.starts_with("estimated")
    }
}

const WIKIPEDIA: &str = "Wikipedia, read on 2026-12-24";

fn figures(
    g: &Glider,
    area: f64,
    p: Option<&Published>,
    h: Option<&Handling>,
    flown: &Performance,
) -> Vec<Figure> {
    let mut list = vec![];
    let mut add = |what, value: String, source: String| list.push(Figure { what, value, source });
    let known = |known: bool, otherwise: &str| {
        let ours = if p.is_none() { "see glider.rs" } else { WIKIPEDIA };
        if known { ours.to_string() } else { format!("estimated: {otherwise}") }
    };
    let has = |field: fn(&Published) -> Option<f64>| p.is_none_or(|p| field(p).is_some());
    let beside = |ours: String, theirs: Option<String>| match theirs {
        Some(theirs) => format!("{ours}; published: {theirs}"),
        None => ours,
    };
    let at = |speed: Option<f64>| speed.map_or(String::new(), |s| format!(" at {s:.0} km/h"));
    let shape =
        if g.look.measured { "measured on a drawing" } else { "estimated: by eye, or from a sister type" };

    let span = 2.0 * g.wing.last().unwrap().span;
    add("Span", format!("{span:.2} m"), known(true, ""));
    add("Wing area", format!("{area:.2} m², aspect ratio {:.1}", span * span / area), known(true, ""));
    add(
        "Length",
        format!("{:.2} m", g.hull.tail - g.hull.nose),
        known(has(|p| p.length), "that of its shape"),
    );
    add("Empty mass", format!("{:.0} kg", g.empty), known(true, ""));
    add("Heaviest take-off", format!("{:.0} kg", g.most), known(true, ""));
    add(
        "Mass of these figures",
        format!("{:.0} kg", g.mass),
        known(has(|p| p.at), "90 kg for each seat, no water"),
    );
    let glide = p.map(|p| format!("{} to 1{}", p.glide, at(p.glide_speed)));
    let ours = format!("{:.1} to 1{}", flown.glide, at(Some(flown.glide_speed)));
    add("Best glide", beside(ours, glide), known(true, ""));
    let sink = p.and_then(|p| Some(format!("{} m/s{}", p.sink?, at(p.sink_speed))));
    let ours = format!("{:.2} m/s{}", flown.sink, at(Some(flown.sink_speed)));
    add("Lowest sink", beside(ours, sink), known(has(|p| p.sink), "from the best glide"));
    let stall = p.and_then(|p| Some(format!("{} km/h", p.stall?)));
    add(
        "Slowest speed",
        beside(format!("{:.0} km/h", flown.slowest), stall),
        known(has(|p| p.stall), "usual lift"),
    );
    let fastest = known(has(|p| p.never_exceed), "usual for its age");
    add("Never-exceed speed", format!("{:.0} km/h", g.never_exceed), fastest);
    let flaps = if g.flaps.is_empty() { "no flaps" } else { "flaps for each speed" };
    add("Built", format!("{:?}, {:?} tail, {flaps}", g.build, g.shape), known(true, ""));

    add("Hull and plan of the wing", format!("hull {:.2} m wide", 2.0 * g.hull.wide), shape.into());
    let tail = match g.look.tail_source {
        "drawing" => "measured on a drawing",
        "sister" => "that of a sister type",
        _ => "estimated: by eye",
    };
    let own = |text: &str| if p.is_none() { "see glider.rs".to_string() } else { text.to_string() };
    let part = |part: f64, name: &str| {
        if part == 1.0 { ", turns as a whole".into() } else { format!(", {:.0}% of it {name}", part * 100.0) }
    };
    let (t, f) = (&g.tailplane, &g.fin);
    let elevator = part(g.look.stabiliser.elevator, "elevator");
    add("Tailplane", format!("{:.2} m², {:.2} m wide{elevator}", t.area, t.span), tail.into());
    let rudder = if g.look.fin.is_some() { part(g.look.rudder, "rudder") } else { ", as a V tail".into() };
    add("Fin and rudder, from the middle of the hull", format!("{:.2} m²{rudder}", f.area), tail.into());
    let mac = area / span;
    let far = |t: &Tail, long: f64| t.area * (t.aft - g.cg_aft) / (area * long);
    add(
        "Tail volumes: tailplane and fin",
        format!("{:.2} and {:.4}", far(t, mac), far(f, span)),
        "from the sizes above".into(),
    );

    let s = &g.section;
    let polar = !judges(g.id).is_empty();
    let fitted = if polar {
        "found by the fit example, from its polar"
    } else {
        "found by the fit example, from the best glide and the lowest sink"
    };
    let low = if polar { fitted } else { "estimated: that of measured ones of its age" };
    let slowest = "found by the fit example, from the slowest speed";
    add("Drag of the wing section", format!("{:.4}", s.drag), own(fitted));
    add("Laminar up to a lift coefficient of", format!("{:.2}", s.laminar_high), own(fitted));
    add("Stall of the section", format!("{:.1}° above zero lift", s.stall.to_degrees()), own(slowest));
    add("Laminar down to a lift coefficient of", format!("{:.2}", s.laminar_low), own(low));
    add("Drag of hull and tail", format!("{:.3} m²", g.body_drag), own("estimated: a third of the whole"));

    let tested = |known: bool| match h {
        Some(h) if known => h.source.to_string(),
        _ => own("estimated: from the gliders that were measured"),
    };
    let both = |t: (f64, f64)| format!("{:.0}° and {:.0}°", t.0, t.1);
    let roll = h.and_then(|h| h.roll).map_or("as similar ones".into(), |s| format!("{s} s"));
    add("From 45° of bank to 45° on the other side", roll, tested(h.is_some_and(|h| h.roll.is_some())));
    let stalls =
        h.and_then(|h| h.stalls).map_or("as similar ones".into(), |s| format!("{s:?}").to_lowercase());
    add("With the stick held back", stalls, tested(h.is_some_and(|h| h.stalls.is_some())));
    add("Travel of the elevator", both(g.tailplane.travel), tested(h.is_some_and(|h| h.elevator.is_some())));
    add("Travel of the ailerons", both(g.aileron_travel), tested(h.is_some_and(|h| h.aileron.is_some())));
    add(
        "Travel of the rudder",
        format!("{:.0}°", g.fin.travel.0),
        tested(h.is_some_and(|h| h.rudder.is_some())),
    );
    let m = &g.look.moving;
    let source = match m.source {
        "drawing" => "measured on a drawing",
        "sister" => "those of a sister type",
        _ => "estimated: from similar gliders",
    };
    let part = |(from, to): (f64, f64)| format!("{:.0} to {:.0}% of the half span", 100.0 * from, 100.0 * to);
    let deep =
        |(inner, outer): (f64, f64)| format!("{:.0} to {:.0}% of the chord", 100.0 * inner, 100.0 * outer);
    add("Ailerons", format!("{}, {}", part(m.ailerons), deep(m.aileron_depth)), source.into());
    if !g.flaps.is_empty() {
        let own = "in one piece with the ailerons".to_string();
        add("Flaps", m.flap_depth.map_or(own, |d| format!("up to the ailerons, {}", deep(d))), source.into());
        let all: Vec<String> = g.flaps.iter().map(|f| format!("{f}°")).collect();
        let last = m.landing.map_or(String::new(), |l| format!("; to land, with the ailerons at {}°", l.1));
        add("Settings of the flaps", format!("{}{last}", all.join(", ")), m.settings_source.into());
    }
    let b = m.brakes;
    let side = match b.side {
        Side::Top => "on top",
        Side::Both => "on both sides",
        Side::Edge => "at the trailing edge",
    };
    let brakes =
        format!("{side}, {}, {:.0}% behind the front, {:.2} m high", part(b.span), 100.0 * b.place, b.height);
    add("Airbrakes", brakes, format!("{source}; the height as shapes.csv says"));
    let [pitch, yaw, roll] = g.inertia;
    let turning = format!("{pitch:.0}, {yaw:.0} and {roll:.0} kg·m²");
    add("Moments of inertia: pitch, yaw, roll", turning, own("estimated: from its size and the Twin III"));
    let swings = g.wing_swings.map_or("held by a strut".into(), |s| format!("{s:.1} times a second"));
    add("Wing tips swing", swings, "estimated: from two gliders that were measured".into());
    list
}

fn sheet(id: &str, name: &str) -> (String, String) {
    let g = glider(id).unwrap();
    let frame = Airframe::new(g.clone());
    let (area, flown) = (frame.wing_area(), performance(&frame));
    let (p, h) = (published().find(|p| p.id == id), handling().find(|h| h.id == id));
    let off = off(&g);
    let list = figures(&g, area, p.as_ref(), h.as_ref(), &flown);
    let estimated = list.iter().filter(|f| f.estimated()).count();

    let parts: String = PARTS
        .iter()
        .zip(LIMITS)
        .enumerate()
        .map(|(i, (part, limit))| {
            let off = off.as_ref().and_then(|off| off[i]);
            let good = off.map_or("–", |off| mark(off.abs() <= limit));
            format!("<tr><td>{part}<td>{}<td>±{:.0}%<td>{good}", percent(off), limit * 100.0)
        })
        .collect();
    let rows: String = list
        .iter()
        .map(|f| {
            let class = if f.estimated() { " class=\"estimated\"" } else { "" };
            format!("<tr{class}><td>{}<td>{}<td>{}\n", f.what, escape(&f.value), escape(&f.source))
        })
        .collect();
    let mut sources: Vec<_> = polars().filter(|p| p.id == id).map(|p| p.source).collect();
    sources.dedup_by_key(|s| s.key);
    let sources: String = sources
        .iter()
        .map(|s| {
            let text = escape(s.text);
            let text =
                if s.link.is_empty() { text } else { format!("<a href=\"{}\">{text}</a>", escape(s.link)) };
            format!("<li><b>{}</b> {text}\n", s.key)
        })
        .collect();
    let (outlines, over) = drawings::outlines(id, &g);
    let body = format!(
        "<p><a href=\"index.html\">All gliders</a></p>\n<h1>{}</h1>\n\
         <h2>Outline</h2>\n{outlines}\n\
         <h2>Polar</h2>\n{}\n\
         <table class=\"small\"><tr><th>Speeds<th>Sink against measured<th>Limit<th>\n{parts}</table>\n\
         <p class=\"note\">Slow: from the lowest sink to the best glide. Cruise: up to 1.45 times the speed of the best \
         glide. Fast: above.</p>\n{}\
         <h2>Figures</h2>\n<p>{estimated} of {} are estimated.</p>\n\
         <table><tr><th>Figure<th>What we fly<th>Source\n{rows}</table>\n\
         <h2>Sources</h2>\n<ul>{sources}<li>LZ, Z, FM, MM, J and FAA in the table above are explained in \
         <code>crates/soaring-core/data/handling.csv</code>.</ul>",
        escape(name),
        polar::chart(id, &g, &frame, flown.slowest),
        polar::tables(&g, area),
        list.len(),
    );
    let mut who: Vec<&str> = polars().filter(|p| p.id == id).map(|p| p.source.key).collect();
    who.dedup();
    let [slow, cruise, fast] = [0, 1, 2].map(|i| percent(off.as_ref().and_then(|off| off[i])));
    let line = format!(
        "<tr><td><a href=\"{id}.html\">{}</a><td>{}<td>{slow}<td>{cruise}<td>{fast}<td>{}<td>{}<td>{over}<td>{estimated}\n",
        escape(name),
        verdict(&off),
        who.join(", "),
        if g.look.measured { "measured" } else { "by eye" },
    );
    (page(name, &body), line)
}

fn main() -> std::io::Result<()> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap().join("data/sheets");
    std::fs::create_dir_all(&folder)?;
    let mut lines = String::new();
    for (id, name) in all() {
        let (sheet, line) = sheet(id, name);
        std::fs::write(folder.join(format!("{id}.html")), sheet)?;
        lines += &line;
    }
    let types: Vec<Option<Off>> = all().map(|(id, _)| off(&glider(id).unwrap())).collect();
    let measured = types.iter().flatten().count();
    let good = types.iter().flatten().filter(|off| within(off)).count();
    let [slow, cruise, fast] = LIMITS.map(|l| l * 100.0);
    let body = format!(
        "<h1>Are they as good as the real ones?</h1>\n\
         <p>{good} of the {measured} gliders whose polar was found sink as the real one does: within {slow}% in slow \
         flight, {cruise}% in cruise and {fast}% in fast flight. There are {} gliders in all.</p>\n\
         <table><tr><th>Glider<th>Polar<th>Slow<th>Cruise<th>Fast<th>Measured by<th>Shape<th>Laid over\
         <th>Estimated figures\n{lines}</table>",
        types.len()
    );
    std::fs::write(folder.join("index.html"), page("Check sheets of the gliders", &body))?;
    println!(
        "{} sheets, {good} of {measured} within the limits: {}",
        types.len(),
        folder.join("index.html").display()
    );
    Ok(())
}
