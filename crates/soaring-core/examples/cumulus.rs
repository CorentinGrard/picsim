//! Fair-weather cumulus over the ocean, compared with ten other models.
//!
//! `cargo run --release -p soaring-core --example cumulus -- [hours] [cells] [width] [thickness]`

#[path = "../tests/bomex/mod.rs"]
mod bomex;

use std::time::Instant;

fn main() {
    let args: Vec<f32> = std::env::args().skip(1).map(|a| a.parse().unwrap()).collect();
    let option = |i: usize, other: f32| args.get(i).copied().unwrap_or(other);
    let (hours, n, dx, dz) = (option(0, 6.0), option(1, 64.0) as usize, option(2, 100.0), option(3, 40.0));
    let clock = Instant::now();
    let report = bomex::run(hours as f64, n, dx, dz);
    println!(
        "{n} x {n} cells of {dx} x {dz} m, {} steps in {:.0} s",
        report.steps,
        clock.elapsed().as_secs_f64()
    );
    if let Some((first, _)) = report.covers.iter().find(|c| c.1 > 0.0) {
        println!("first cloud after {first:.0} minutes (others: about 30)");
    }
    let mean = |part: &[(f64, f64)]| part.iter().map(|c| c.1).sum::<f64>() / part.len() as f64 * 100.0;
    for part in report.covers.chunks(30) {
        println!("  from {:4.0} minutes: {:4.1}% of the sky covered", part[0].0, mean(part));
    }
    let late = &report.covers[report.covers.len() / 2..];
    println!("second half: {:.1}% covered (others: 8 to 17%, mean 13%)", mean(late));
    println!("height  cloudy  rising cloud  droplets g/kg  its lift m/s  mean w² m²/s²");
    for [z, cloudy, rising, drops, lift, square] in
        report.levels.iter().step_by((100.0 / dz).max(1.0) as usize)
    {
        println!(
            "{z:5.0}   {:5.2}%  {:5.2}%        {:.2}           {lift:.2}          {square:.3}",
            cloudy * 100.0,
            rising * 100.0,
            drops * 1e3
        );
    }
}
