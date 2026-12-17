use sf_assets::{PARAM_FIELDS, Sfx, SynthParams, Wave, duration_s};

pub const MIN_AXIS_S: f32 = 0.05;
pub const ENVELOPE_PEAK: f32 = 2.0;
pub const FREQUENCY_FLOOR_HZ: f32 = 20.0;
pub const FREQUENCY_CEILING_HZ: f32 = 8000.0;
pub const SLIDE_POINT: f32 = 0.25;
const SLIDER_STEPS: f32 = 100.0;
const SEED_LABEL: &str = "Graine";

pub const WAVE_LABELS: [(Wave, &str); 5] = [
    (Wave::Square, "Carré"),
    (Wave::Saw, "Dent de scie"),
    (Wave::Triangle, "Triangle"),
    (Wave::Sine, "Sinus"),
    (Wave::Noise, "Bruit"),
];

pub fn field_label(name: &str) -> &'static str {
    match name {
        "freq_hz" => "Fréquence",
        "min_freq_hz" => "Fréquence min.",
        "slide" => "Glissement",
        "slide_accel" => "Accél. glissement",
        "vibrato_depth" => "Vibrato",
        "vibrato_hz" => "Vitesse vibrato",
        "attack_s" => "Attaque",
        "sustain_s" => "Maintien",
        "decay_s" => "Extinction",
        "punch" => "Impact",
        "duty" => "Rapport cyclique",
        "duty_sweep" => "Balayage cyclique",
        "arp_ratio" => "Arpège",
        "arp_time_s" => "Délai arpège",
        "lowpass_hz" => "Passe-bas",
        "lowpass_sweep" => "Balayage passe-bas",
        "resonance" => "Résonance",
        "highpass_hz" => "Passe-haut",
        "repeat_s" => "Répétition",
        "phaser_ms" => "Phaser",
        "phaser_sweep_ms" => "Balayage phaser",
        "volume" => "Volume",
        _ => "",
    }
}

pub fn seed_label() -> &'static str {
    SEED_LABEL
}

pub fn axis_seconds(params: &SynthParams) -> f32 {
    duration_s(params).max(MIN_AXIS_S)
}

pub fn frequency_position(hz: f32) -> f32 {
    let ratio = hz.max(FREQUENCY_FLOOR_HZ) / FREQUENCY_FLOOR_HZ;
    (ratio.ln() / (FREQUENCY_CEILING_HZ / FREQUENCY_FLOOR_HZ).ln()).clamp(0.0, 1.0)
}

pub fn frequency_at_position(position: f32) -> f32 {
    FREQUENCY_FLOOR_HZ * (FREQUENCY_CEILING_HZ / FREQUENCY_FLOOR_HZ).powf(position.clamp(0.0, 1.0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    AttackEnd,
    SustainEnd,
    DecayEnd,
    FrequencyStart,
    SlidePoint,
    MinimumFrequency,
}

impl Handle {
    pub const ENVELOPE: [Handle; 3] = [Handle::AttackEnd, Handle::SustainEnd, Handle::DecayEnd];
    pub const FREQUENCY: [Handle; 3] = [
        Handle::FrequencyStart,
        Handle::SlidePoint,
        Handle::MinimumFrequency,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandlePoint {
    pub handle: Handle,
    pub x: f32,
    pub y: f32,
}

pub fn envelope_handles(params: &SynthParams, axis_s: f32) -> [HandlePoint; 3] {
    let level = ((1.0 + params.punch) / ENVELOPE_PEAK).clamp(0.0, 1.0);
    let along = |seconds: f32| (seconds / axis_s).clamp(0.0, 1.0);
    [
        HandlePoint {
            handle: Handle::AttackEnd,
            x: along(params.attack_s),
            y: level,
        },
        HandlePoint {
            handle: Handle::SustainEnd,
            x: along(params.attack_s + params.sustain_s),
            y: level,
        },
        HandlePoint {
            handle: Handle::DecayEnd,
            x: along(params.attack_s + params.sustain_s + params.decay_s),
            y: 0.0,
        },
    ]
}

fn slide_octaves(params: &SynthParams, seconds: f32) -> f32 {
    params.slide * seconds + params.slide_accel * seconds * seconds / 2.0
}

pub fn frequency_handles(params: &SynthParams, axis_s: f32) -> [HandlePoint; 3] {
    let seconds = SLIDE_POINT * axis_s;
    let slid = params.freq_hz * slide_octaves(params, seconds).exp2();
    let minimum = if params.min_freq_hz > 0.0 {
        frequency_position(params.min_freq_hz)
    } else {
        0.0
    };
    [
        HandlePoint {
            handle: Handle::FrequencyStart,
            x: 0.0,
            y: frequency_position(params.freq_hz),
        },
        HandlePoint {
            handle: Handle::SlidePoint,
            x: SLIDE_POINT,
            y: frequency_position(slid),
        },
        HandlePoint {
            handle: Handle::MinimumFrequency,
            x: 1.0,
            y: minimum,
        },
    ]
}

fn set_bounded(params: &mut SynthParams, name: &str, value: f32) {
    if !value.is_finite() {
        return;
    }
    if let Some(field) = PARAM_FIELDS.iter().find(|field| field.name == name) {
        params.set_value(name, value.clamp(field.min, field.max));
    }
}

pub fn drag_handle(params: &mut SynthParams, handle: Handle, axis_s: f32, x: f32, y: f32) {
    let seconds = x.clamp(0.0, 1.0) * axis_s;
    let height = y.clamp(0.0, 1.0);
    match handle {
        Handle::AttackEnd => set_bounded(params, "attack_s", seconds),
        Handle::SustainEnd => {
            set_bounded(params, "sustain_s", seconds - params.attack_s);
            set_bounded(params, "punch", height * ENVELOPE_PEAK - 1.0);
        }
        Handle::DecayEnd => {
            let elapsed = params.attack_s + params.sustain_s;
            set_bounded(params, "decay_s", seconds - elapsed);
        }
        Handle::FrequencyStart => {
            set_bounded(params, "freq_hz", frequency_at_position(height));
        }
        Handle::SlidePoint => {
            let reach = SLIDE_POINT * axis_s;
            let octaves = (frequency_at_position(height) / params.freq_hz).log2();
            let curve = params.slide_accel * reach * reach / 2.0;
            set_bounded(params, "slide", (octaves - curve) / reach);
        }
        Handle::MinimumFrequency => {
            let minimum = if height <= 0.0 {
                0.0
            } else {
                frequency_at_position(height)
            };
            set_bounded(params, "min_freq_hz", minimum);
        }
    }
}

pub struct SoundEditor {
    saved: Vec<(Sfx, SynthParams)>,
    current: Vec<(Sfx, SynthParams)>,
    selected: usize,
    pub auto_play: bool,
}

impl SoundEditor {
    pub fn new(table: Vec<(Sfx, SynthParams)>) -> SoundEditor {
        SoundEditor {
            saved: table.clone(),
            current: table,
            selected: 0,
            auto_play: true,
        }
    }

    pub fn len(&self) -> usize {
        self.current.len()
    }

    pub fn is_empty(&self) -> bool {
        self.current.is_empty()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn select(&mut self, index: usize) {
        if index < self.current.len() {
            self.selected = index;
        }
    }

    pub fn sfx(&self, index: usize) -> Sfx {
        self.current[index].0
    }

    pub fn params(&self) -> &SynthParams {
        &self.current[self.selected].1
    }

    pub fn table(&self) -> &[(Sfx, SynthParams)] {
        &self.current
    }

    pub fn is_modified(&self, index: usize) -> bool {
        self.current[index].1 != self.saved[index].1
    }

    pub fn modified(&self) -> Vec<usize> {
        (0..self.current.len())
            .filter(|index| self.is_modified(*index))
            .collect()
    }

    pub fn is_dirty(&self) -> bool {
        !self.modified().is_empty()
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.current.clone();
    }

    pub fn revert(&mut self) {
        self.current[self.selected].1 = self.saved[self.selected].1.clone();
    }

    pub fn set_wave(&mut self, wave: Wave) {
        self.current[self.selected].1.wave = wave;
    }

    pub fn set_field(&mut self, name: &str, value: f32) {
        set_bounded(&mut self.current[self.selected].1, name, value);
    }

    pub fn field_fraction(&self, name: &str) -> f32 {
        let Some(field) = PARAM_FIELDS.iter().find(|field| field.name == name) else {
            return 0.0;
        };
        let value = self.params().value(name).unwrap_or(field.min);
        ((value - field.min) / (field.max - field.min)).clamp(0.0, 1.0)
    }

    pub fn set_field_fraction(&mut self, name: &str, fraction: f32) {
        if let Some(field) = PARAM_FIELDS.iter().find(|field| field.name == name) {
            let value = field.min + fraction.clamp(0.0, 1.0) * (field.max - field.min);
            self.set_field(name, value);
        }
    }

    pub fn step_field(&mut self, name: &str, direction: i32) {
        if let Some(field) = PARAM_FIELDS.iter().find(|field| field.name == name) {
            let step = (field.max - field.min) / SLIDER_STEPS;
            let value = self.params().value(name).unwrap_or(field.min);
            self.set_field(name, value + direction as f32 * step);
        }
    }

    pub fn step_seed(&mut self, direction: i32) {
        let params = &mut self.current[self.selected].1;
        params.seed = if direction < 0 {
            params.seed.wrapping_sub(1)
        } else {
            params.seed.wrapping_add(1)
        };
    }

    pub fn drag(&mut self, handle: Handle, axis_s: f32, x: f32, y: f32) {
        drag_handle(&mut self.current[self.selected].1, handle, axis_s, x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> SoundEditor {
        SoundEditor::new(Sfx::ALL.iter().map(|sfx| (*sfx, sfx.params())).collect())
    }

    fn timed() -> SynthParams {
        SynthParams {
            attack_s: 0.1,
            sustain_s: 0.2,
            decay_s: 0.3,
            punch: 0.5,
            ..SynthParams::default()
        }
    }

    fn within_bounds(params: &SynthParams) -> bool {
        PARAM_FIELDS.iter().all(|field| {
            let value = params.value(field.name).unwrap();
            value >= field.min && value <= field.max
        })
    }

    #[test]
    fn envelope_handles_follow_attack_sustain_decay() {
        let params = timed();
        let axis = axis_seconds(&params);
        let [attack, sustain, decay] = envelope_handles(&params, axis);
        assert!((attack.x - 0.1 / 0.6).abs() < 1e-5);
        assert!((sustain.x - 0.3 / 0.6).abs() < 1e-5);
        assert!((decay.x - 1.0).abs() < 1e-5);
        assert_eq!(decay.y, 0.0);
        assert!((sustain.y - 0.75).abs() < 1e-5);
        assert_eq!(attack.handle, Handle::AttackEnd);
    }

    #[test]
    fn dragging_the_attack_end_changes_only_attack() {
        let before = timed();
        let mut after = before.clone();
        drag_handle(&mut after, Handle::AttackEnd, 0.6, 0.25, 0.9);
        assert!((after.attack_s - 0.15).abs() < 1e-5);
        let restored = SynthParams {
            attack_s: before.attack_s,
            ..after
        };
        assert_eq!(restored, before);
    }

    #[test]
    fn dragging_later_handles_keeps_earlier_durations() {
        let mut params = timed();
        drag_handle(&mut params, Handle::SustainEnd, 0.6, 0.5, 1.0);
        assert!((params.sustain_s - 0.2).abs() < 1e-5);
        assert_eq!(params.attack_s, 0.1);
        assert_eq!(params.punch, 1.0);
        drag_handle(&mut params, Handle::DecayEnd, 0.6, 1.0, 0.0);
        assert!((params.decay_s - 0.3).abs() < 1e-5);
    }

    #[test]
    fn dragging_the_frequency_start_sets_freq_hz_on_a_log_scale() {
        let mut params = SynthParams::default();
        drag_handle(&mut params, Handle::FrequencyStart, 0.3, 0.0, 0.5);
        assert!((params.freq_hz - 400.0).abs() < 0.5);
        drag_handle(&mut params, Handle::FrequencyStart, 0.3, 0.0, 1.0);
        assert!((params.freq_hz - 8000.0).abs() < 0.5);
        let handles = frequency_handles(&params, 0.3);
        assert!((handles[0].y - 1.0).abs() < 1e-4);
    }

    #[test]
    fn dragging_the_slide_point_follows_the_curve() {
        let mut params = SynthParams {
            freq_hz: 800.0,
            ..SynthParams::default()
        };
        drag_handle(&mut params, Handle::SlidePoint, 1.0, 0.25, 0.4);
        let handles = frequency_handles(&params, 1.0);
        assert!((handles[1].y - 0.4).abs() < 1e-3);
        assert!(params.slide < 0.0);
        drag_handle(&mut params, Handle::MinimumFrequency, 1.0, 1.0, 0.0);
        assert_eq!(params.min_freq_hz, 0.0);
    }

    #[test]
    fn dragged_values_stay_within_synth_bounds() {
        let extremes = [-5.0, 0.0, 0.5, 1.0, 5.0];
        for handle in Handle::ENVELOPE.into_iter().chain(Handle::FREQUENCY) {
            for x in extremes {
                for y in extremes {
                    for axis in [MIN_AXIS_S, 0.6, 6.0] {
                        let mut params = timed();
                        params.slide_accel = 60.0;
                        drag_handle(&mut params, handle, axis, x, y);
                        assert!(within_bounds(&params), "{handle:?} {x} {y} {axis}");
                    }
                }
            }
        }
        let mut editor = editor();
        for _ in 0..500 {
            editor.step_field("volume", 1);
            editor.step_field("slide", -1);
        }
        assert_eq!(editor.params().volume, 1.0);
        assert_eq!(editor.params().slide, -16.0);
    }

    #[test]
    fn reverting_restores_the_saved_parameters() {
        let mut editor = editor();
        editor.select(3);
        let saved = editor.params().clone();
        editor.set_field("freq_hz", 1234.0);
        editor.set_wave(Wave::Noise);
        editor.step_seed(1);
        assert!(editor.is_modified(3));
        assert!(editor.is_dirty());
        assert_eq!(editor.modified(), vec![3]);
        editor.revert();
        assert_eq!(*editor.params(), saved);
        assert!(!editor.is_dirty());
    }

    #[test]
    fn saving_makes_the_edited_values_the_reference() {
        let mut editor = editor();
        editor.set_field_fraction("volume", 0.0);
        assert_eq!(editor.params().volume, 0.0);
        assert_eq!(editor.field_fraction("volume"), 0.0);
        editor.mark_saved();
        assert!(!editor.is_dirty());
        editor.set_field("volume", 0.5);
        editor.revert();
        assert_eq!(editor.params().volume, 0.0);
    }

    #[test]
    fn every_field_has_a_french_label() {
        for field in PARAM_FIELDS {
            assert!(!field_label(field.name).is_empty(), "{}", field.name);
        }
    }
}
