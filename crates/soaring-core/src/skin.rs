//! Water and ice on the wing.
//!
//! Drops on a wing end the smooth flow near its nose, and ice does so with more force. Both are gathered from the water
//! in the air, at the speed at which the glider flies through it.

use crate::air::{FREEZES, Water};

/// Water on each square metre of the front of the wing that makes it as wet as it gets, kg: drops a few tenths of a
/// millimetre high. Estimated. In a wind tunnel, wings are wet at once in very heavy rain (Craig and Hansman, below).
const FILM: f64 = 0.03;
/// How long the wind takes at 28 m/s to blow two thirds of the water off, seconds. Estimated. It pushes drops with the
/// square of its speed.
const BLOWN: f64 = 60.0;
/// Part of the droplets of a cloud in the way of the wing that hit it: most follow the air around it. Usual for droplets
/// of 15 µm and a wing one metre deep. Drops of rain all hit it.
const CAUGHT: f64 = 0.15;
/// Heat that the wind takes from the nose of the wing, W/(m² K), at 28 m/s: about what theory gives for a cylinder 10 cm
/// thick. It grows with the square root of speed.
const COOLS: f64 = 90.0;
/// Heat that warms a cubic metre of air near the ground by one kelvin, J. Air takes vapour from a wet surface as it takes
/// heat from a warm one (Lewis), so `COOLS` tells how fast drops dry too.
const WARMS: f64 = 1230.0;
/// Heat of melting, J/kg, and density of ice that grows in clouds, kg/m³.
const MELTS: f64 = 334_000.0;
const ICE: f64 = 800.0;
/// Thickness of ice that has done most of its harm, metres: rough ice harms almost as much as much more of it (Broeren
/// and others, below).
const HARMS: f64 = 0.0007;

/// Lift that a wet wing loses. In very heavy rain, a NACA 0012 lost 15% and the laminar Wortmann FX 67-K-170 25% at the
/// low Reynolds number of 310 000 (Craig and Hansman, NASA CR-181119, 1987). Gliders fly at one to two millions, where a
/// flow that has let go early matters less.
const WET_LIFT: f64 = 0.15;
/// Angle where it stalls that a wing with rough ice loses: a full-size NACA 23012 went from a lift coefficient of 1.85 to
/// 1.09 to 1.28 (Broeren and others, NASA TM-2010-216344).
const ICED_LIFT: f64 = 0.36;
/// Drag coefficient of a glider's wing without any smooth flow: friction of a plate at a Reynolds number of 1.5 million
/// (Prandtl and Schlichting), both sides, and 36% more because it is 16% thick.
const TURBULENT: f64 = 0.0113;
/// Part of the way to that of a wet wing. Drops did as much as a wire at a quarter of the chord (Craig and Hansman),
/// which is half of the way from where smooth flow usually ends.
const WET_DRAG: f64 = 0.5;
/// What drops add at least, to a wing that has little smooth flow to lose: they are bumps on it. Estimated: all wings that
/// Craig and Hansman tried had about 20% more drag, a part of it from very heavy rain that hits them.
const BUMPS: f64 = 0.1;
/// The same with rough ice: the NACA 23012 had 0.0082 to 0.0106, and friction alone would give 0.0070.
const ICED_DRAG: f64 = 1.35;

/// What the wing carries.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Skin {
    /// How wet it is, from 0 to 1.
    pub wet: f64,
    /// How fast water arrives now: what a dry wing would gain each second.
    pub wets: f64,
    /// Thickness of the ice on its nose, metres.
    pub ice: f64,
}

impl Skin {
    /// Lets it gather water for some time, at an airspeed in m/s and a temperature in kelvin.
    pub fn gather(&mut self, water: Water, kelvin: f64, airspeed: f64, dt: f64) {
        // kg/(m² s).
        let hits = (water.rain + CAUGHT * water.cloud) * airspeed;
        // What the wind freezes each second, or melts if it is warm.
        let freezes = COOLS * (airspeed / 28.0).max(0.1).sqrt() * (FREEZES - kelvin) / MELTS;
        let grows = if freezes > 0.0 { hits.min(freezes) } else { freezes };
        self.ice = (self.ice + grows / ICE * dt).max(0.0);
        self.wets = (hits - grows.max(0.0)) / FILM;
        let blown = self.wet / BLOWN * (airspeed / 28.0).powi(2);
        // Drops shrink from their edges, so that the surface of each goes steadily, and small ones are gone first: the
        // whole loses as the cube root of what is left of it.
        let dries = COOLS * (airspeed / 28.0).max(0.1).sqrt() / WARMS * water.lack / FILM * self.wet.cbrt();
        self.wet += (self.wets * (1.0 - self.wet) - blown - dries) * dt;
        self.wet = self.wet.clamp(0.0, 1.0);
    }

    /// How much of the harm of ice there is, from 0 to 1.
    pub fn iced(&self) -> f64 {
        1.0 - (-self.ice / HARMS).exp()
    }

    /// What is left of the lift, and of the angle where the wing stalls.
    pub fn lift(&self) -> [f64; 2] {
        [1.0 - WET_LIFT * self.wet * (1.0 - self.iced()), 1.0 - ICED_LIFT * self.iced()]
    }

    /// Drag of a wing that has `clean` when it is dry.
    pub fn drag(&self, clean: f64) -> f64 {
        let wet = clean + self.wet * (WET_DRAG * (TURBULENT - clean)).max(BUMPS * clean);
        let ice = clean.max(ICED_DRAG * TURBULENT);
        wet + (ice - wet) * self.iced()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 g/m³ makes about 20 mm/h.
    fn rain(per_hour: f64) -> Water {
        Water { rain: 0.072e-3 * per_hour.powf(0.88), ..Default::default() }
    }

    #[test]
    fn light_rain_wets_a_wing_within_a_minute_and_the_wind_dries_it() {
        let mut skin = Skin::default();
        (0..60).for_each(|_| skin.gather(rain(1.0), 288.0, 28.0, 1.0));
        println!("after a minute in 1 mm/h: {:.2}", skin.wet);
        assert!(skin.wet > 0.6 && skin.ice == 0.0);
        // Seconds until nothing is left, in air that lacks some g/m³ of vapour and at a speed.
        let dry = |lack: f64, airspeed: f64| {
            let (mut skin, mut seconds) = (Skin { wet: 1.0, ..Default::default() }, 0);
            while skin.wet > 0.0 && seconds < 3600 {
                skin.gather(Water { lack: 1e-3 * lack, ..Default::default() }, 288.0, airspeed, 1.0);
                seconds += 1;
            }
            seconds
        };
        let [usual, fast, damp] = [dry(1.1, 28.0), dry(1.1, 45.0), dry(0.1, 28.0)];
        println!("dry after {usual} s, {fast} s at 162 km/h, {damp} s in damp air");
        assert!((60..240).contains(&usual) && fast < usual && damp > usual && damp < 3600);
        // Nothing new arrives in clear air.
        skin.gather(Water::default(), 288.0, 28.0, 1.0);
        assert!(skin.wets == 0.0);
    }

    /// Clouds of half a gram of water per cubic metre are said to give moderate ice: a quarter of an inch in 5 to 15
    /// minutes on small parts, on which more droplets hit than on a wing.
    #[test]
    fn ice_grows_in_cold_clouds_and_melts_in_warm_air() {
        let mut skin = Skin::default();
        let cloud = Water { cloud: 0.5e-3, ..Default::default() };
        (0..600).for_each(|_| skin.gather(cloud, 263.0, 28.0, 1.0));
        println!("after ten minutes in a cloud at -10 °C: {:.1} mm", 1000.0 * skin.ice);
        assert!((1e-3..6e-3).contains(&skin.ice));
        assert!(skin.lift()[1] < 0.7 && skin.drag(0.006) > 0.014);
        let mut minutes = 0;
        while skin.ice > 0.0 {
            (0..60).for_each(|_| skin.gather(Water::default(), 278.0, 28.0, 1.0));
            minutes += 1;
        }
        println!("gone after {minutes} min at 5 °C");
        assert!((5..60).contains(&minutes));
    }

    /// Best glide ratio, and the slowest steady glide, m/s.
    fn best(name: &str, skin: Skin) -> [f64; 2] {
        let frame = crate::aero::Airframe::new(crate::gliders::glider(name).unwrap());
        let glides: Vec<_> = (32..80)
            .filter_map(|speed| {
                let mut wake = crate::aero::Wake::default();
                wake.skin = skin;
                let speed = 0.5 * speed as f64;
                Some((speed, speed / crate::flight::trim(&frame, speed, 1.225, 0.0, &mut wake)?.sink))
            })
            .collect();
        [glides.iter().map(|g| g.1).fold(0.0, f64::max), glides[0].0]
    }

    /// The best ratio of lift to drag of the aerofoils alone fell by 20 to 50% (Craig and Hansman). The rest of the glider
    /// has its usual drag, so a whole one loses less. Pilots say that old gliders with rough wings hardly notice rain, and
    /// that smooth ones do.
    #[test]
    fn a_wet_glider_glides_less_far() {
        let lost = ["ka8", "twin3", "discus"].map(|name| {
            let [dry, slow] = best(name, Skin::default());
            let [wet, _] = best(name, Skin { wet: 1.0, ..Default::default() });
            let [iced, fast] = best(name, Skin { ice: 0.003, ..Default::default() });
            println!("{name}: {dry:.1} dry, {wet:.1} wet, {iced:.1} with ice; slowest {slow} and {fast} m/s");
            assert!(iced < wet && fast > slow);
            1.0 - wet / dry
        });
        assert!((0.01..0.08).contains(&lost[0]) && (0.08..0.3).contains(&lost[2]));
        assert!(lost[0] < lost[1] && lost[1] < lost[2]);
    }

    #[test]
    fn rain_harms_a_smooth_wing_more_than_a_rough_one() {
        let wet = Skin { wet: 1.0, ..Default::default() };
        assert!(wet.drag(0.006) / 0.006 > 1.35 && wet.drag(0.0105) / 0.0105 < 1.12);
    }
}
