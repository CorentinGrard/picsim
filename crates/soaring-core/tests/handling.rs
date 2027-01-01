//! Compares how gliders roll, stall and spin with what test pilots reported: see `data/handling.csv`.

use rayon::prelude::*;
use soaring_core::glider::Glider;
use soaring_core::gliders::{Handling, PILOT, Stalls, all, glider, handling};
use soaring_core::handling::{reversal, spin, stall};

fn with_people(id: &str) -> Glider {
    let g = glider(id).unwrap();
    let people = PILOT * g.seats as f64;
    g.loaded(people, 0.0)
}

/// What is wrong with each glider of which something was measured.
fn wrong(check: impl Fn(&Handling) -> Option<String> + Sync) -> Vec<String> {
    handling()
        .collect::<Vec<_>>()
        .par_iter()
        .filter_map(|h| check(h).map(|w| format!("{}: {w}", h.id)))
        .collect()
}

#[test]
fn rolls_as_fast_as_measured() {
    let wrong = wrong(|h| {
        let (wanted, g) = (h.roll?, glider(h.id)?);
        let people = h.mass.map_or(PILOT * g.seats as f64, |m| m - g.empty);
        let g = g.loaded(people, 0.0);
        let found = reversal(&g, h.speed.unwrap_or(1.4 * g.stall))?;
        ((found / wanted - 1.0).abs() > 0.06).then(|| format!("{found:.1} s instead of {wanted}"))
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn stalls_as_reported() {
    let wrong = wrong(|h| {
        let g = with_people(h.id);
        let s = stall(&g);
        // Most wings are turned up by 2.5 degrees. Under one with more, the hull hangs lower at all speeds.
        let usual = 2.5 - g.look.incidence;
        let bad = match h.stalls? {
            // Its pilot still holds the wings, and the nose stays near the horizon.
            Stalls::Sinks => s.bank > 8.0 || s.nose < usual - 5.0 || s.sink > 5.0,
            Stalls::Either => false,
            Stalls::Drops => s.bank < 30.0,
        };
        bad.then(|| format!("{s:?}"))
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn shakes_before_it_stalls() {
    let wrong = wrong(|h| {
        let reported = h.warning?;
        let s = stall(&with_people(h.id));
        let found = s.warned - s.slowest;
        println!("{}: {found:.0} km/h before, {reported} reported", h.id);
        // The slowest speed of this flight is a little below that of a steady glide. The PIK-20 warns last by far.
        (!(0.5..20.0).contains(&found)).then(|| format!("{found:.1} km/h before {:.0}", s.slowest))
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// D. B. Janzen and C. J. Precourt, US Air Force, 1989, in Schleicher's Technical Note 4b: no spin with the centre of
/// gravity less than 315 mm behind the leading edge, only spirals. Further back it spins, at 90 to 140 degrees per
/// second, and stops within one turn and a half.
#[test]
fn the_ask21_spins_only_with_its_weight_far_back() {
    let at = |aft: f64| {
        let mut g = with_people("ask21");
        g.cg_aft = aft;
        let s = spin(&g);
        println!("{:.0} mm: {s:.1?}", aft * 1e3);
        s
    };
    for aft in [0.24, 0.28, 0.30] {
        // Above 110 km/h it is a spiral dive, says its maker's Technical Note 4b.
        let s = at(aft);
        assert!(s.speed > 125.0, "{aft} {s:?}");
    }
    for aft in [0.34, 0.37, 0.40] {
        let s = at(aft);
        // Ours is up to a fifth faster than that for a moment, but not on average: see `spinning.rs`.
        assert!(s.turns > 1.5 && s.attack > 20.0 && (90.0..170.0).contains(&s.fastest), "{aft} {s:?}");
        // The turns are slowing down all the time.
        assert!(0.5 * s.stops.unwrap() * s.fastest / 360.0 < 1.5, "{aft} {s:?}");
    }
}

/// With the pilots where they usually sit.
#[test]
fn every_glider_comes_out_of_a_spin() {
    let slow: Vec<(bool, String)> = all()
        .collect::<Vec<_>>()
        .par_iter()
        .filter_map(|(id, _)| {
            let s = spin(&with_people(id));
            s.stops
                .is_none_or(|t| t > 6.0)
                .then(|| (s.stops.is_none_or(|t| t > 13.0), format!("{id}: {s:.1?}")))
        })
        .collect();
    // Most do within 2 seconds.
    println!("{slow:#?}");
    assert!(slow.len() < 8 && slow.iter().all(|(stuck, _)| !stuck), "{slow:#?}");
}
