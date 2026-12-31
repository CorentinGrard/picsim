//! Our polar beside the measured ones, as a chart and as tables.

use crate::escape;
use soaring_core::aero::Airframe;
use soaring_core::glider::Glider;
use soaring_core::gliders::glides_at;
use soaring_core::polars::{Polar, polars};

const WIDE: f64 = 900.0;
const TALL: f64 = 440.0;
/// Left, top, right, bottom.
const EDGE: [f64; 4] = [52.0, 34.0, 16.0, 26.0];

struct Series {
    name: String,
    points: Vec<[f64; 2]>,
}

fn label(p: &Polar) -> String {
    let maker = if p.source.measured { "" } else { ", from the maker" };
    let version = if p.version.is_empty() { String::new() } else { format!(", {}", p.version) };
    format!("{}{version}{maker}", p.source.key)
}

pub fn chart(id: &str, g: &Glider, frame: &Airframe, slowest: f64) -> String {
    let area = frame.wing_area();
    // A glider that is heavier flies the same angles faster, as the root of its mass.
    let measured: Vec<Series> = polars()
        .filter(|p| p.id == id)
        .map(|p| {
            let faster = (g.mass / p.mass(area)).sqrt();
            let name = format!("{}, flown at {:.0} kg", label(&p), p.mass(area));
            Series { name, points: p.points.iter().map(|q| q.map(|n| n * faster)).collect() }
        })
        .collect();
    let ends = measured.iter().flat_map(|s| &s.points);
    let fastest = ends.clone().map(|p| p[0]).fold(2.3 * slowest, f64::max).min(g.never_exceed);
    let speeds: Vec<f64> = (0..=80).map(|i| slowest + (fastest - slowest) * i as f64 / 80.0).collect();
    let ours =
        speeds.iter().zip(glides_at(frame, &speeds)).filter_map(|(v, t)| Some([*v, t?.sink])).collect();
    let mut series = vec![Series { name: format!("ours at {:.0} kg", g.mass), points: ours }];
    series.extend(measured);

    let all = || series.iter().flat_map(|s| &s.points);
    let left = (all().map(|p| p[0]).fold(f64::MAX, f64::min) / 10.0).floor() * 10.0;
    let right = (all().map(|p| p[0]).fold(0.0, f64::max) / 10.0).ceil() * 10.0;
    let deep = (all().map(|p| p[1]).fold(0.0, f64::max) * 2.0).ceil() / 2.0;
    let x = |v: f64| EDGE[0] + (v - left) / (right - left) * (WIDE - EDGE[0] - EDGE[2]);
    let y = |s: f64| EDGE[1] + s / deep * (TALL - EDGE[1] - EDGE[3]);

    let mut grid = String::new();
    for v in (left as i32..=right as i32).filter(|v| v % 20 == 0) {
        let at = x(v as f64);
        grid += &format!("<path d=\"M{at:.1} {}V{}\"/>", EDGE[1], TALL - EDGE[3]);
        grid += &format!("<text x=\"{at:.1}\" y=\"{}\" text-anchor=\"middle\">{v}</text>", EDGE[1] - 8.0);
    }
    let step = if deep > 3.0 { 1.0 } else { 0.5 };
    for i in 0..=(deep / step) as i32 {
        let (sink, at) = (i as f64 * step, y(i as f64 * step));
        grid += &format!("<path d=\"M{} {at:.1}H{}\"/>", EDGE[0], WIDE - EDGE[2]);
        grid +=
            &format!("<text x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{sink}</text>", EDGE[0] - 8.0, at + 4.0);
    }
    let (mut drawn, mut legend, mut data) = (String::new(), String::new(), vec![]);
    for (i, s) in series.iter().enumerate().rev() {
        let line: Vec<String> = s.points.iter().map(|p| format!("{:.1} {:.1}", x(p[0]), y(p[1]))).collect();
        drawn += &format!("<path class=\"line s{i}\" d=\"M{}\"/>", line.join("L"));
        if i > 0 {
            let dots = s.points.iter().map(|p| {
                format!("<circle class=\"s{i}\" cx=\"{:.1}\" cy=\"{:.1}\" r=\"4\"/>", x(p[0]), y(p[1]))
            });
            drawn += &dots.collect::<String>();
        }
    }
    for (i, s) in series.iter().enumerate() {
        legend += &format!("<span><i class=\"s{i}\"></i>{}</span>", escape(&s.name));
        let points: Vec<String> = s.points.iter().map(|p| format!("[{:.1},{:.3}]", p[0], p[1])).collect();
        data.push(format!("{{\"name\":\"{}\",\"points\":[{}]}}", escape(&s.name), points.join(",")));
    }
    format!(
        "<p>Sink in m/s at each airspeed in km/h, in air of sea-level density{}</p>\n<div class=\"legend\">{legend}</div>\n\
         <div class=\"chart\" data-x=\"{left} {right} {} {}\"><svg viewBox=\"0 0 {WIDE} {TALL}\" role=\"img\" \
         aria-label=\"Sink against airspeed\"><g class=\"grid\">{grid}</g>{drawn}\
         <path class=\"cross\" d=\"M0 {}V{}\"/></svg><div class=\"tip\"></div>\
         <script type=\"application/json\">[{}]</script></div>",
        if series.len() > 1 {
            ". Measured ones are brought to our mass."
        } else {
            ". No measured polar was found."
        },
        EDGE[0],
        WIDE - EDGE[2],
        EDGE[1],
        TALL - EDGE[3],
        data.join(",")
    )
}

/// Sink at each measured point, at the mass of the measurement.
pub fn tables(g: &Glider, area: f64) -> String {
    let table = |p: Polar| {
        let row = |(q, ours): (&[f64; 2], Option<f64>)| {
            let (sink, off) = match ours {
                Some(s) => {
                    (format!("{s:.2}"), format!("{:+.0}%", (s / q[1] - 1.0) * 100.0).replace('-', "−"))
                }
                None => ("–".into(), "cannot fly so slowly".into()),
            };
            let glide = q[0] / 3.6 / q[1];
            format!("<tr><td>{:.0}<td>{:.2}<td>{glide:.1}<td>{sink}<td>{off}\n", q[0], q[1])
        };
        let rows: String = p.points.iter().zip(p.flown(g)).map(row).collect();
        format!(
            "<details><summary>{}, {:.0} kg</summary><table class=\"small\"><tr><th>km/h<th>Measured sink<th>Its glide\
             <th>Our sink<th>Difference\n{rows}</table></details>\n",
            escape(&label(&p)),
            p.mass(area)
        )
    };
    polars().filter(|p| p.id == g.id).map(table).collect()
}
