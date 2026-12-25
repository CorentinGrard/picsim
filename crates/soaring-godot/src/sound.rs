use godot::prelude::*;
use std::f32::consts::TAU;

/// What the pilot hears: the variometer, the air rushing past the canopy, the hull that trembles before a stall, and
/// the wheels rolling.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct CockpitSound {
    tone: f32,
    beep: f32,
    loud: f32,
    slow: f32,
    slower: f32,
    rumble: f32,
    deeper: f32,
    pressed: f32,
    swirl: f32,
    beat: f32,
    beat_to: f32,
    #[init(val = 1)]
    seed: u32,
}

#[godot_api]
impl CockpitSound {
    /// The next `frames` samples. Climb in m/s, airspeed in km/h, sideslip in degrees, airbrakes from 0 to 1,
    /// speed on the ground in m/s, weight on the wheels compared with that of the glider, and how hard separated flow
    /// shakes it, from 0 to 1.
    ///
    /// The variometer beeps when climbing, faster and higher as the climb gets better, and gives a
    /// steady low tone in sink. Wind noise grows with speed, slip and airbrakes, as pilots rely on.
    /// The hull booms like a drum when the wheels roll or hit the ground, and more softly before a stall.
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
        rolling: f32,
        pressed: f32,
        shaking: f32,
        with_vario: bool,
    ) -> PackedVector2Array {
        let pitch = 520.0 * 2f32.powf(vario.clamp(-6.0, 8.0) / 4.0);
        let beeps = 1.6 + 0.9 * vario.clamp(0.0, 6.0);
        let fast = (airspeed / 100.0).clamp(0.0, 2.6);
        let rush = 0.05 * fast * fast * (1.0 + sideslip.abs().min(20.0) / 12.0 + 1.2 * airbrakes);
        let smooth = (TAU * (250.0 + 450.0 * fast) / rate).min(0.9);
        let hit = (pressed - self.pressed).clamp(0.0, 3.0);
        let drum = pressed.min(2.0) * (rolling / 20.0).min(1.5) + 2.0 * hit;
        self.pressed = pressed;
        let deep = TAU * (60.0 + 4.0 * rolling.min(30.0)) / rate;
        let shaking = shaking.clamp(0.0, 1.0);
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
                self.rumble += (noise - self.rumble) * deep;
                self.deeper += (self.rumble - self.deeper) * deep;
                // Swirls as long as the wing is wide pass about ten times each second, unevenly.
                self.beat += ((self.beat_to - self.beat) * 60.0 / rate).clamp(-1.0, 1.0);
                self.swirl += 11.0 / rate;
                if self.swirl > 1.0 {
                    self.swirl = 0.4 * (noise + 0.5);
                    self.beat_to = 1.0;
                } else if self.swirl > 0.55 {
                    self.beat_to = 0.15;
                }
                let drum = drum + 1.1 * shaking * self.beat;
                let sample = self.loud * wave + rush * 4.0 * self.slower + drum * 2.2 * self.deeper;
                Vector2::new(sample, sample)
            })
            .collect()
    }
}
