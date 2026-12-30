//! Compares the sink of every glider with the polars measured in flight.

use rayon::prelude::*;
use soaring_core::polars::{LIMITS, PARTS, off, polars, within};

/// Not good enough yet: `docs/roadmap.md`, step 5, says how they will become so. This list may only get shorter.
const NOT_YET: [&str; 37] = [
    "604",
    "asg29",
    "ash26",
    "astir",
    "asw15",
    "asw17",
    "asw19",
    "asw20",
    "asw27",
    "b4",
    "bergfalke",
    "bocian",
    "calif",
    "cirrus",
    "club-libelle",
    "dg1000",
    "dg200",
    "dg300",
    "discus",
    "discus2",
    "duo",
    "eta",
    "hornet",
    "ka6",
    "ka7",
    "lak19",
    "libelle301",
    "ls1",
    "ls3",
    "mosquito",
    "nimbus2",
    "phoebus",
    "pik20",
    "pirat",
    "sf27",
    "spatz",
    "std-cirrus",
];

#[test]
fn gliders_sink_as_measured() {
    let mut types: Vec<&str> = polars().map(|p| p.id).collect();
    types.dedup();
    types.sort();
    types.dedup();
    let judged: Vec<_> = types.par_iter().filter_map(|id| Some((*id, off(id)?))).collect();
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
