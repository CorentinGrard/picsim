use godot::prelude::*;
use std::f32::consts::TAU;

/// Speed of sound, m/s.
const SOUND: f32 = 335.0;
/// Thunder is hardly ever heard from further away, metres (Fleagle 1949: it bends upwards, over whoever is below).
const HEARD: f32 = 16_000.0;
/// How long the bang of a short piece of the channel lasts, seconds: thunder is loudest near 100 Hz (Few 1969, J. Geophys.
/// Res. 74).
const BANG: f32 = 0.010;
/// How loud thunder is from 1 km away. By ear: louder than the wind at usual speeds.
const LOUD: f32 = 0.5;

/// Thunder on its way, or being heard.
struct Thunder {
    /// Samples until it arrives, or minus those that have been heard.
    waits: i64,
    wave: Vec<f32>,
    /// How much air and canopy let through: the high part of the sound gets lost on a long way.
    clear: f32,
    kept: f32,
}

impl Thunder {
    /// Each piece of the channel bangs at the same moment, and is heard once sound has come from there: near ones first,
    /// then the rest for many seconds. That is what makes thunder roll.
    fn new(channel: &[Vector3], ear: Vector3, rate: f32) -> Option<Self> {
        let mut pieces = Vec::new();
        for ends in channel.windows(2) {
            let long = ends[0].distance_to(ends[1]);
            let many = (long / 25.0).ceil().max(1.0);
            for i in 0..many as usize {
                let at = ends[0].lerp(ends[1], (i as f32 + 0.5) / many) - ear;
                // A piece bangs across its direction, much less along it.
                let along = ((ends[1] - ends[0]).dot(at) / (long * at.length()).max(1.0)).abs();
                pieces.push((at.length().max(30.0), long / many * (1.0 - 0.9 * along)));
            }
        }
        let nearest = pieces.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
        if nearest > HEARD {
            return None;
        }
        let furthest = pieces.iter().map(|p| p.0).fold(0.0, f32::max);
        let bang = (BANG * rate) as usize;
        let mut wave = vec![0.0f32; ((furthest - nearest) / SOUND * rate) as usize + bang + 1];
        for (far, strong) in pieces {
            let from = ((far - nearest) / SOUND * rate) as usize;
            // Pressure jumps up, falls below that of the air, and jumps back.
            for (i, sample) in wave[from..from + bang].iter_mut().enumerate() {
                *sample += strong / far * (1.0 - 2.0 * i as f32 / bang as f32);
            }
        }
        let most = wave.iter().fold(0.0f32, |most, s| most.max(s.abs())).max(1e-6);
        let loud = LOUD * (1000.0 / nearest).min(1.6) / most;
        wave.iter_mut().for_each(|s| *s *= loud);
        // Air swallows sound of 1 kHz within a few kilometres, and higher ones faster, with the square of their pitch.
        let pitch = (900.0 * (1000.0 / nearest).sqrt()).min(1500.0);
        let clear = (TAU * pitch / rate).min(0.9);
        Some(Self { waits: (nearest / SOUND * rate) as i64, wave, clear, kept: 0.0 })
    }

    fn next(&mut self) -> f32 {
        self.waits -= 1;
        let sample = if self.waits < 0 { self.wave.get(-(self.waits + 1) as usize) } else { None };
        self.kept += (sample.copied().unwrap_or(0.0) - self.kept) * self.clear;
        self.kept
    }

    fn is_over(&self) -> bool {
        -self.waits > self.wave.len() as i64
    }
}

/// What the pilot hears: the variometer, the air rushing past the canopy, the hull that trembles before a stall, the
/// wheels rolling, rain and hail on the canopy, and thunder.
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
    /// How loud the last drop and the last hailstone still are, and the ringing of the canopy.
    drop: f32,
    knock: f32,
    ring: f32,
    thunders: Vec<Thunder>,
    #[init(val = 1)]
    seed: u32,
}

#[godot_api]
impl CockpitSound {
    /// The next `frames` samples. Climb in m/s, airspeed in km/h, sideslip in degrees, airbrakes from 0 to 1,
    /// speed on the ground in m/s, weight on the wheels compared with that of the glider, how hard separated flow shakes it,
    /// from 0 to 1, and rain and hail in the air, g/m³.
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
        rain: f32,
        hail: f32,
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
        // Rain is a hiss of many drops, with single large ones; hailstones knock one by one. Drops of 2 mm weigh 4 mg, and
        // stones of 1.3 cm a gram.
        let meets = airspeed.max(15.0 * rain.min(1.0)) / 3.6;
        let hiss = 0.10 * (rain * meets / 28.0).max(0.0).sqrt().min(1.8) * (meets / 28.0).clamp(0.3, 1.5);
        let drops = (30.0 * rain * meets / rate).clamp(0.0, 0.2);
        let stones = (0.7 * hail * meets / rate).clamp(0.0, 0.05);
        let hard = (meets / 28.0).clamp(0.3, 1.5);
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
                self.drop *= 1.0 - 900.0 / rate;
                self.knock *= 1.0 - 110.0 / rate;
                // A second number, or else they would follow the noise.
                let chance = (self.seed.wrapping_mul(2_654_435_761) >> 8) as f32 / (1u32 << 24) as f32;
                if chance < stones {
                    self.knock = 0.25 + 0.75 * (chance / stones.max(1e-9));
                    self.ring = 0.0;
                } else if chance < stones + drops {
                    self.drop = 0.3 + 0.7 * (noise + 0.5);
                }
                self.ring = (self.ring + 780.0 / rate).fract();
                let falls = hiss * (noise - self.slow)
                    + 0.10 * hard * self.drop * noise
                    + 0.30 * hard * self.knock * ((TAU * self.ring).sin() + 0.6 * noise);
                let thunder: f32 = self.thunders.iter_mut().map(Thunder::next).sum();
                let sample =
                    self.loud * wave + rush * 4.0 * self.slower + drum * 2.2 * self.deeper + falls + thunder;
                let sample = sample.clamp(-1.0, 1.0);
                Vector2::new(sample, sample)
            })
            .collect()
    }

    /// Lets lightning thunder: `channel` is its way, and `ear` where the pilot is, in metres. Returns after how many seconds
    /// it is heard, or a negative number if it is too far.
    #[func]
    fn strike(&mut self, channel: PackedVector3Array, ear: Vector3, rate: f32) -> f32 {
        self.thunders.retain(|t| !t.is_over());
        // Nobody can tell more of them apart.
        if self.thunders.len() >= 12 {
            return -1.0;
        }
        let Some(thunder) = Thunder::new(channel.as_slice(), ear, rate) else { return -1.0 };
        let waits = thunder.waits as f32 / rate;
        self.thunders.push(thunder);
        waits
    }
}
