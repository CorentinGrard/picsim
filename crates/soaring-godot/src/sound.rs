use godot::prelude::*;
use std::f32::consts::TAU;

/// What the pilot hears: the variometer, and the air rushing past the canopy.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct CockpitSound {
    tone: f32,
    beep: f32,
    loud: f32,
    slow: f32,
    slower: f32,
    #[init(val = 1)]
    seed: u32,
}

#[godot_api]
impl CockpitSound {
    /// The next `frames` samples. Climb in m/s, airspeed in km/h, sideslip in degrees, airbrakes from 0 to 1.
    ///
    /// The variometer beeps when climbing, faster and higher as the climb gets better, and gives a
    /// steady low tone in sink. Wind noise grows with speed, slip and airbrakes, as pilots rely on.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn next(
        &mut self,
        frames: i64,
        rate: f32,
        vario: f32,
        airspeed: f32,
        sideslip: f32,
        airbrakes: f32,
        with_vario: bool,
    ) -> PackedVector2Array {
        let pitch = 520.0 * 2f32.powf(vario.clamp(-6.0, 8.0) / 4.0);
        let beeps = 1.6 + 0.9 * vario.clamp(0.0, 6.0);
        let fast = (airspeed / 100.0).clamp(0.0, 2.6);
        let rush = 0.05 * fast * fast * (1.0 + sideslip.abs().min(20.0) / 12.0 + 1.2 * airbrakes);
        let smooth = (TAU * (250.0 + 450.0 * fast) / rate).min(0.9);
        (0..frames.clamp(0, 100_000))
            .map(|_| {
                self.tone = (self.tone + pitch / rate).fract();
                self.beep = (self.beep + beeps / rate).fract();
                let wanted = match vario {
                    _ if !with_vario => 0.0,
                    v if v > 0.1 => {
                        if self.beep < 0.5 {
                            0.10
                        } else {
                            0.0
                        }
                    }
                    v if v < -0.8 => 0.035,
                    _ => 0.0,
                };
                self.loud += (wanted - self.loud) * (400.0 / rate).min(1.0);
                let wave = (TAU * self.tone).sin() + 0.25 * (2.0 * TAU * self.tone).sin();
                self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = self.seed as f32 / u32::MAX as f32 - 0.5;
                self.slow += (noise - self.slow) * smooth;
                self.slower += (self.slow - self.slower) * smooth;
                let sample = self.loud * wave + rush * 4.0 * self.slower;
                Vector2::new(sample, sample)
            })
            .collect()
    }
}
