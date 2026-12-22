use std::f32::consts::{PI, TAU};

use super::SAMPLE_RATE;

const RATE: f32 = SAMPLE_RATE as f32;
const MAX_OCTAVE_OFFSET: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 22_050.0;
const MAX_FILTER_COEFFICIENT: f32 = 0.8;
const PHASER_BUFFER_LEN: usize = 1024;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Wave {
    Square,
    Saw,
    Triangle,
    Sine,
    Noise,
}

impl Wave {
    pub const ALL: [Wave; 5] = [
        Wave::Square,
        Wave::Saw,
        Wave::Triangle,
        Wave::Sine,
        Wave::Noise,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Wave::Square => "square",
            Wave::Saw => "saw",
            Wave::Triangle => "triangle",
            Wave::Sine => "sine",
            Wave::Noise => "noise",
        }
    }

    pub fn from_name(name: &str) -> Option<Wave> {
        Wave::ALL.into_iter().find(|wave| wave.name() == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamField {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
}

const fn field(name: &'static str, min: f32, max: f32) -> ParamField {
    ParamField { name, min, max }
}

pub const PARAM_FIELDS: [ParamField; 22] = [
    field("freq_hz", 20.0, 8000.0),
    field("min_freq_hz", 0.0, 8000.0),
    field("slide", -16.0, 16.0),
    field("slide_accel", -64.0, 64.0),
    field("vibrato_depth", 0.0, 1.0),
    field("vibrato_hz", 0.0, 40.0),
    field("attack_s", 0.0, 2.0),
    field("sustain_s", 0.0, 2.0),
    field("decay_s", 0.0, 2.0),
    field("punch", 0.0, 1.0),
    field("duty", 0.05, 0.95),
    field("duty_sweep", -1.0, 1.0),
    field("arp_ratio", 0.25, 4.0),
    field("arp_time_s", 0.0, 2.0),
    field("lowpass_hz", 20.0, 22_050.0),
    field("lowpass_sweep", -8.0, 8.0),
    field("resonance", 0.0, 0.95),
    field("highpass_hz", 0.0, 8000.0),
    field("repeat_s", 0.0, 2.0),
    field("phaser_ms", 0.0, 10.0),
    field("phaser_sweep_ms", -10.0, 10.0),
    field("volume", 0.0, 1.0),
];

macro_rules! float_fields {
    ($($name:ident),* $(,)?) => {
        fn field_ref(&self, name: &str) -> Option<&f32> {
            match name {
                $(stringify!($name) => Some(&self.$name),)*
                _ => None,
            }
        }

        fn field_mut(&mut self, name: &str) -> Option<&mut f32> {
            match name {
                $(stringify!($name) => Some(&mut self.$name),)*
                _ => None,
            }
        }
    };
}

#[derive(Clone, Debug, PartialEq)]
pub struct SynthParams {
    pub wave: Wave,
    pub freq_hz: f32,
    pub min_freq_hz: f32,
    pub slide: f32,
    pub slide_accel: f32,
    pub vibrato_depth: f32,
    pub vibrato_hz: f32,
    pub attack_s: f32,
    pub sustain_s: f32,
    pub decay_s: f32,
    pub punch: f32,
    pub duty: f32,
    pub duty_sweep: f32,
    pub arp_ratio: f32,
    pub arp_time_s: f32,
    pub lowpass_hz: f32,
    pub lowpass_sweep: f32,
    pub resonance: f32,
    pub highpass_hz: f32,
    pub repeat_s: f32,
    pub phaser_ms: f32,
    pub phaser_sweep_ms: f32,
    pub volume: f32,
    pub seed: u32,
}

impl Default for SynthParams {
    fn default() -> SynthParams {
        SynthParams {
            wave: Wave::Square,
            freq_hz: 440.0,
            min_freq_hz: 0.0,
            slide: 0.0,
            slide_accel: 0.0,
            vibrato_depth: 0.0,
            vibrato_hz: 0.0,
            attack_s: 0.0,
            sustain_s: 0.1,
            decay_s: 0.2,
            punch: 0.0,
            duty: 0.5,
            duty_sweep: 0.0,
            arp_ratio: 1.0,
            arp_time_s: 0.0,
            lowpass_hz: 22_050.0,
            lowpass_sweep: 0.0,
            resonance: 0.0,
            highpass_hz: 0.0,
            repeat_s: 0.0,
            phaser_ms: 0.0,
            phaser_sweep_ms: 0.0,
            volume: 0.5,
            seed: 1,
        }
    }
}

fn clamped(value: f32, min: f32, max: f32, default: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}

impl SynthParams {
    float_fields!(
        freq_hz,
        min_freq_hz,
        slide,
        slide_accel,
        vibrato_depth,
        vibrato_hz,
        attack_s,
        sustain_s,
        decay_s,
        punch,
        duty,
        duty_sweep,
        arp_ratio,
        arp_time_s,
        lowpass_hz,
        lowpass_sweep,
        resonance,
        highpass_hz,
        repeat_s,
        phaser_ms,
        phaser_sweep_ms,
        volume,
    );

    pub fn value(&self, name: &str) -> Option<f32> {
        self.field_ref(name).copied()
    }

    pub fn set_value(&mut self, name: &str, value: f32) -> bool {
        match self.field_mut(name) {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }

    pub fn sanitized(&self) -> SynthParams {
        let default = SynthParams::default();
        let mut result = self.clone();
        for field in PARAM_FIELDS {
            let fallback = default.value(field.name).unwrap_or(0.0);
            let value = self.value(field.name).unwrap_or(fallback);
            result.set_value(field.name, clamped(value, field.min, field.max, fallback));
        }
        result
    }

    pub fn duration_s(&self) -> f32 {
        self.total_seconds() as f32
    }

    fn total_seconds(&self) -> f64 {
        f64::from(self.attack_s) + f64::from(self.sustain_s) + f64::from(self.decay_s)
    }

    fn sample_count(&self) -> usize {
        (self.total_seconds() * f64::from(SAMPLE_RATE)).round() as usize
    }

    fn envelope(&self, t: f32) -> f32 {
        let sustain_end = self.attack_s + self.sustain_s;
        if t < self.attack_s {
            t / self.attack_s
        } else if t < sustain_end {
            1.0 + self.punch * (1.0 - (t - self.attack_s) / self.sustain_s)
        } else if t < sustain_end + self.decay_s {
            1.0 - (t - sustain_end) / self.decay_s
        } else {
            0.0
        }
    }
}

struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Rng {
        let mixed = seed.wrapping_mul(2_654_435_761) ^ 0x9e37_79b9;
        Rng(if mixed == 0 { 1 } else { mixed })
    }

    fn next_signed(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

struct Oscillator {
    phase: f32,
    noise_phase: f32,
    held_noise: f32,
    rng: Rng,
}

impl Oscillator {
    fn new(seed: u32) -> Oscillator {
        let mut rng = Rng::new(seed);
        let held_noise = rng.next_signed();
        Oscillator {
            phase: 0.0,
            noise_phase: 0.0,
            held_noise,
            rng,
        }
    }

    fn sample(&mut self, wave: Wave, freq_hz: f32, duty: f32) -> f32 {
        let step = freq_hz / RATE;
        self.phase = (self.phase + step).fract();
        self.noise_phase += step * 2.0;
        if self.noise_phase >= 1.0 {
            self.noise_phase = self.noise_phase.fract();
            self.held_noise = self.rng.next_signed();
        }
        match wave {
            Wave::Square => {
                if self.phase < duty {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Saw => self.phase * 2.0 - 1.0,
            Wave::Triangle => (self.phase - 0.5).abs() * 4.0 - 1.0,
            Wave::Sine => libm::sinf(self.phase * TAU),
            Wave::Noise => self.held_noise,
        }
    }
}

struct Pitch {
    octave_offset: f32,
    octave_rate: f32,
    restart_s: f32,
}

impl Pitch {
    fn frequency(&mut self, p: &SynthParams, t: f32) -> f32 {
        let dt = 1.0 / RATE;
        if p.repeat_s > 0.0 && t - self.restart_s >= p.repeat_s {
            self.restart_s = t;
            self.octave_offset = 0.0;
            self.octave_rate = p.slide;
        }
        self.octave_offset = (self.octave_offset + self.octave_rate * dt)
            .clamp(-MAX_OCTAVE_OFFSET, MAX_OCTAVE_OFFSET);
        self.octave_rate += p.slide_accel * dt;
        p.freq_hz * libm::exp2f(self.octave_offset)
    }
}

struct LowPass {
    low: f32,
    band: f32,
}

impl LowPass {
    fn apply(&mut self, input: f32, cutoff_hz: f32, resonance: f32) -> f32 {
        let coefficient = (2.0 * libm::sinf(PI * cutoff_hz / RATE)).min(MAX_FILTER_COEFFICIENT);
        self.low += coefficient * self.band;
        let high = input - self.low - (1.0 - resonance) * self.band;
        self.band += coefficient * high;
        if !self.low.is_finite() || !self.band.is_finite() {
            self.low = 0.0;
            self.band = 0.0;
        }
        self.low
    }
}

struct HighPass {
    previous_input: f32,
    previous_output: f32,
}

impl HighPass {
    fn apply(&mut self, input: f32, cutoff_hz: f32) -> f32 {
        let rc = 1.0 / (TAU * cutoff_hz);
        let alpha = rc / (rc + 1.0 / RATE);
        let output = alpha * (self.previous_output + input - self.previous_input);
        self.previous_input = input;
        self.previous_output = output;
        output
    }
}

struct Phaser {
    buffer: [f32; PHASER_BUFFER_LEN],
    cursor: usize,
}

impl Phaser {
    fn apply(&mut self, input: f32, delay_ms: f32) -> f32 {
        let delay = ((delay_ms * RATE / 1000.0).round() as usize).min(PHASER_BUFFER_LEN - 1);
        self.buffer[self.cursor] = input;
        let delayed = self.buffer[(self.cursor + PHASER_BUFFER_LEN - delay) % PHASER_BUFFER_LEN];
        self.cursor = (self.cursor + 1) % PHASER_BUFFER_LEN;
        (input + delayed) * 0.5
    }
}

fn new_pitch(p: &SynthParams) -> Pitch {
    Pitch {
        octave_offset: 0.0,
        octave_rate: p.slide,
        restart_s: 0.0,
    }
}

fn frequency_at(p: &SynthParams, pitch: &mut Pitch, t: f32) -> Option<f32> {
    let mut freq = pitch.frequency(p, t);
    if p.min_freq_hz > 0.0 && pitch.octave_rate < 0.0 && freq < p.min_freq_hz {
        return None;
    }
    if p.arp_ratio != 1.0 && t - pitch.restart_s >= p.arp_time_s {
        freq *= p.arp_ratio;
    }
    freq *= 1.0 + p.vibrato_depth * libm::sinf(TAU * p.vibrato_hz * t);
    Some(freq.clamp(1.0, MAX_FREQ_HZ))
}

pub fn duration_s(params: &SynthParams) -> f32 {
    params.sanitized().duration_s()
}

fn point_time(duration: f32, point: usize, points: usize) -> f32 {
    if points < 2 {
        0.0
    } else {
        duration * point as f32 / (points - 1) as f32
    }
}

pub fn envelope_track(params: &SynthParams, points: usize) -> Vec<f32> {
    let p = params.sanitized();
    let duration = p.duration_s();
    (0..points)
        .map(|point| p.envelope(point_time(duration, point, points)))
        .collect()
}

pub fn frequency_track(params: &SynthParams, points: usize) -> Vec<f32> {
    let p = params.sanitized();
    let mut pitch = new_pitch(&p);
    let frequencies: Vec<f32> = (0..p.sample_count())
        .map_while(|index| frequency_at(&p, &mut pitch, index as f32 / RATE))
        .collect();
    let Some(last) = frequencies.len().checked_sub(1) else {
        return vec![p.freq_hz; points];
    };
    (0..points)
        .map(|point| {
            let index = (point_time(1.0, point, points) * last as f32).round() as usize;
            frequencies[index.min(last)]
        })
        .collect()
}

pub fn render(params: &SynthParams) -> Vec<f32> {
    let p = params.sanitized();
    let count = p.sample_count();
    let mut samples = Vec::with_capacity(count);
    let mut oscillator = Oscillator::new(p.seed);
    let mut pitch = new_pitch(&p);
    let mut lowpass = LowPass {
        low: 0.0,
        band: 0.0,
    };
    let mut highpass = HighPass {
        previous_input: 0.0,
        previous_output: 0.0,
    };
    let mut phaser = Phaser {
        buffer: [0.0; PHASER_BUFFER_LEN],
        cursor: 0,
    };
    let lowpass_enabled = p.lowpass_hz < MAX_FREQ_HZ;
    let phaser_enabled = p.phaser_ms != 0.0 || p.phaser_sweep_ms != 0.0;

    for index in 0..count {
        let t = index as f32 / RATE;
        let Some(freq) = frequency_at(&p, &mut pitch, t) else {
            break;
        };
        let duty = (p.duty + p.duty_sweep * t).clamp(0.05, 0.95);

        let mut value = oscillator.sample(p.wave, freq, duty);
        if lowpass_enabled {
            let cutoff = (p.lowpass_hz * libm::exp2f(p.lowpass_sweep * t)).clamp(20.0, MAX_FREQ_HZ);
            value = lowpass.apply(value, cutoff, p.resonance);
        }
        if p.highpass_hz > 0.0 {
            value = highpass.apply(value, p.highpass_hz);
        }
        if phaser_enabled {
            let delay_ms = (p.phaser_ms + p.phaser_sweep_ms * t).clamp(0.0, 10.0);
            value = phaser.apply(value, delay_ms);
        }
        let output = value * p.envelope(t) * p.volume;
        samples.push(if output.is_finite() {
            output.clamp(-1.0, 1.0)
        } else {
            0.0
        });
    }
    samples
}
