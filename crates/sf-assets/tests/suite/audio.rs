use proptest::prelude::*;
use sf_assets::{SAMPLE_RATE, Sfx, SynthParams, Wave, encode_wav, render};

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[test]
fn wav_header_layout() {
    let bytes = encode_wav(&[0.0; 10], 44_100);
    assert_eq!(bytes.len(), 64);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(u32_at(&bytes, 4), 56);
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(&bytes[12..16], b"fmt ");
    assert_eq!(u32_at(&bytes, 16), 16);
    assert_eq!(u16_at(&bytes, 20), 1);
    assert_eq!(u16_at(&bytes, 22), 1);
    assert_eq!(u32_at(&bytes, 24), 44_100);
    assert_eq!(u32_at(&bytes, 28), 88_200);
    assert_eq!(u16_at(&bytes, 32), 2);
    assert_eq!(u16_at(&bytes, 34), 16);
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(u32_at(&bytes, 40), 20);
}

#[test]
fn wav_sample_conversion() {
    let bytes = encode_wav(&[1.0, -1.0, 2.0, -2.0, 0.5], 44_100);
    let samples: Vec<i16> = bytes[44..]
        .chunks(2)
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    assert_eq!(samples, vec![32767, -32767, 32767, -32767, 16384]);
}

#[test]
fn render_length_matches_envelope() {
    let params = SynthParams {
        attack_s: 0.1,
        sustain_s: 0.2,
        decay_s: 0.3,
        ..SynthParams::default()
    };
    assert_eq!(render(&params).len(), 26_460);
}

#[test]
fn render_is_deterministic() {
    for sfx in Sfx::ALL {
        assert_eq!(sfx.wav(), sfx.wav());
    }
}

#[test]
fn seed_changes_noise() {
    let noise = |seed| SynthParams {
        wave: Wave::Noise,
        seed,
        ..SynthParams::default()
    };
    assert_ne!(render(&noise(1)), render(&noise(2)));
}

#[test]
fn min_frequency_ends_sound_early() {
    let params = SynthParams {
        freq_hz: 1000.0,
        slide: -8.0,
        min_freq_hz: 100.0,
        sustain_s: 1.0,
        ..SynthParams::default()
    };
    let full = render(&SynthParams {
        min_freq_hz: 0.0,
        ..params.clone()
    });
    let ended = render(&params);
    assert!(!ended.is_empty());
    assert!(ended.len() < full.len() / 2);
}

#[test]
fn presets_are_audible_and_short() {
    for sfx in Sfx::ALL {
        let samples = render(&sfx.params());
        let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!(peak > 0.05, "{}: peak {peak}", sfx.name());
        assert!(!samples.is_empty(), "{}", sfx.name());
        assert!(
            samples.len() as f32 <= 2.5 * SAMPLE_RATE as f32,
            "{}",
            sfx.name()
        );
        assert!(
            samples
                .iter()
                .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)),
            "{}",
            sfx.name()
        );
    }
}

#[test]
fn presets_are_distinct() {
    let wavs: Vec<Vec<u8>> = Sfx::ALL.iter().map(|sfx| sfx.wav()).collect();
    for (index, wav) in wavs.iter().enumerate() {
        assert!(
            !wavs[index + 1..].contains(wav),
            "{}",
            Sfx::ALL[index].name()
        );
    }
}

#[test]
fn preset_names_are_unique() {
    let names: Vec<&str> = Sfx::ALL.iter().map(|sfx| sfx.name()).collect();
    for (index, name) in names.iter().enumerate() {
        assert!(!name.is_empty());
        assert!(!names[index + 1..].contains(name), "{name}");
    }
}

fn any_wave() -> impl Strategy<Value = Wave> {
    prop::sample::select(vec![
        Wave::Square,
        Wave::Saw,
        Wave::Triangle,
        Wave::Sine,
        Wave::Noise,
    ])
}

fn extreme_f32() -> impl Strategy<Value = f32> {
    prop_oneof![
        prop::num::f32::ANY,
        prop::sample::select(vec![
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
            f32::MIN,
            0.0,
            -0.0,
        ]),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn synth_output_is_finite_and_bounded(
        wave in any_wave(),
        seed in any::<u32>(),
        v in prop::collection::vec(extreme_f32(), 22),
    ) {
        let params = SynthParams {
            wave,
            freq_hz: v[0],
            min_freq_hz: v[1],
            slide: v[2],
            slide_accel: v[3],
            vibrato_depth: v[4],
            vibrato_hz: v[5],
            attack_s: v[6],
            sustain_s: v[7],
            decay_s: v[8],
            punch: v[9],
            duty: v[10],
            duty_sweep: v[11],
            arp_ratio: v[12],
            arp_time_s: v[13],
            lowpass_hz: v[14],
            lowpass_sweep: v[15],
            resonance: v[16],
            highpass_hz: v[17],
            repeat_s: v[18],
            phaser_ms: v[19],
            phaser_sweep_ms: v[20],
            volume: v[21],
            seed,
        };
        let samples = render(&params);
        prop_assert!(samples.iter().all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
    }
}
