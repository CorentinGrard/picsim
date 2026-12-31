//! Compares the sink of every glider with the polars measured in flight.

use rayon::prelude::*;
use soaring_core::gliders::glider;
use soaring_core::polars::{LIMITS, PARTS, off, polars, within};

/// Not good enough yet. This list may only get shorter. The points of the ASH 26 and the Duo Discus are scattered by more
/// than the limits, so no smooth curve can follow them. The Pirat and the SF 27, measured at five speeds only, seem to
/// lose drag faster when they speed up than friction explains. The Calif has more drag in slow flight than ours.
const NOT_YET: [&str; 5] = ["ash26", "calif", "duo", "pirat", "sf27"];

#[test]
fn gliders_sink_as_measured() {
    let mut types: Vec<&str> = polars().map(|p| p.id).collect();
    types.dedup();
    types.sort();
    types.dedup();
    let judged: Vec<_> = types.par_iter().filter_map(|id| Some((*id, off(&glider(id)?)?))).collect();
    let mut wrong = vec![];
    for (id, off) in &judged {
        let (good, known) = (within(off), NOT_YET.contains(id));
        let text: Vec<String> = PARTS
            .iter()
            .zip(off)
            .map(|(part, off)| off.map_or(format!("{part} -"), |off| format!("{part} {:+.0}%", off * 100.0)))
            .collect();
        println!("{id:13} {}  {}", if good { "good" } else { "    " }, text.join("  "));
        if good && known {
            wrong.push(format!("{id} is good now: take it off the list"));
        } else if !good && !known {
            wrong.push(format!("{id} sinks unlike the real one: {}", text.join(", ")));
        }
    }
    println!(
        "{} of {} within {LIMITS:?}",
        judged.iter().filter(|(_, off)| within(off)).count(),
        judged.len()
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
