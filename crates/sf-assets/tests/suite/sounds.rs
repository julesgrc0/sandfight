use sf_assets::{
    Sfx, SoundFileError, SynthParams, Wave, duration_s, envelope_track, frequency_track,
    parse_sounds, write_sounds,
};

const SOUNDS_FILE: &str = include_str!("../../data/sounds.sfx");

const FINGERPRINTS: [(&str, u64); Sfx::ALL.len()] = [
    ("ui_click", 0xd3183776a74c24aa),
    ("ui_hover", 0x855c50b0d17bb74c),
    ("ui_confirm", 0x38ecadd8f5f55c54),
    ("ui_back", 0xcd0fca23c20b508e),
    ("paint", 0x0d8ed5c680e6bbf4),
    ("jump", 0x580463cb2c075ec7),
    ("land", 0x05b1d15f544b7a8e),
    ("step", 0xbd6305453e6308a3),
    ("hurt", 0xacae0386980c205b),
    ("death", 0x44fc710a2b0852a2),
    ("shoot", 0x8c3d098071e7bfe9),
    ("rocket_launch", 0x7002f6bcbeb86ddd),
    ("grenade_bounce", 0x10d1976c46e98235),
    ("explosion_small", 0x6cab0c8ed0442eae),
    ("explosion_large", 0x13994812c256096d),
    ("dig", 0x27a00a733af32123),
    ("splash", 0x084e5f8703a06cff),
    ("sizzle", 0xd374bff33b5ea809),
    ("teleport", 0x4fb9a0fa18d8c670),
    ("mine_place", 0xb9eae05b4f87aa5d),
    ("mine_beep", 0xa45b6931a03b475b),
    ("airstrike", 0x4fd9e9e527a6a8fd),
    ("crate_drop", 0x54306bab47b9f97e),
    ("pickup", 0x91ad4edc9f1c3063),
    ("turn_start", 0x03acfb7eedc8bb31),
    ("timer_tick", 0x3e37e58938b16f52),
    ("victory", 0x4aea95e34f103a0c),
    ("defeat", 0x7cb40947d4e8f467),
    ("plane_drone", 0x41a9b949398a0bfb),
    ("jet_pass", 0x856463cde74fce61),
    ("grapple_hook", 0x3469c65a7d1ebb72),
    ("time_shift", 0x07e7f99202669d0f),
    ("xray_beam", 0x1c1b1a400d6d67d3),
    ("clone_step", 0x399d7b13f844140e),
    ("atomic_blast", 0xff8c61398c25733a),
    ("frag_burst", 0xe5e3e0da2d45c9c1),
    ("bubble", 0x25c515b7e06a0703),
    ("bubble_hit", 0x81d96bfc5bf8e5fe),
    ("tank_engine", 0x0b0909d6ea7645f1),
    ("submarine_engine", 0xc6c33239b4d0cd1e),
    ("beep", 0x2713acc484cad912),
    ("cannon", 0x5ec5a6256882cbc6),
    ("rotor", 0x792c7425d9de2ee6),
    ("machine_gun", 0x54d65716796f3a90),
    ("tree_fall", 0x5364be16210d5ddd),
    ("wreck", 0xde8427d8fa433b1d),
    ("bat_swing", 0x5f59f5e28641eaca),
    ("girder", 0x02c7364d6b275135),
    ("blessing", 0xc9b0e67718d5973a),
    ("napalm", 0xb81988ec84f771a3),
    ("sheep", 0x37e28e244abdb2c0),
    ("grenade_launcher", 0x7f87e6b0871a3d48),
    ("electric", 0x9837c2443a40b6ac),
    ("gust", 0x13347267a7c90522),
    ("turret_lock", 0xf69bec890ca6e901),
    ("turret_shot", 0xe1419de4153668f0),
    ("tesla_charge", 0xfbb0e304e5f18278),
];

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn empty_blocks(skipped: Option<Sfx>) -> String {
    Sfx::ALL
        .iter()
        .filter(|sfx| Some(**sfx) != skipped)
        .map(|sfx| format!("sound {}\n\n", sfx.name()))
        .collect()
}

#[test]
fn sound_names_are_unique_snake_case() {
    let mut names: Vec<&str> = Sfx::ALL.iter().map(|sfx| sfx.name()).collect();
    for name in &names {
        assert!(!name.is_empty());
        assert!(
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{name}"
        );
        assert!(!name.starts_with('_') && !name.ends_with('_'));
    }
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Sfx::ALL.len());
}

#[test]
fn sounds_file_round_trips() {
    let table = parse_sounds(SOUNDS_FILE).unwrap();
    assert_eq!(write_sounds(&table), SOUNDS_FILE);
    assert_eq!(parse_sounds(&write_sounds(&table)).unwrap(), table);
    let odd = SynthParams {
        wave: Wave::Sine,
        freq_hz: 123.456,
        seed: 77,
        ..SynthParams::default()
    };
    let mut changed = table.clone();
    changed[0].1 = odd;
    assert_eq!(parse_sounds(&write_sounds(&changed)).unwrap(), changed);
}

#[test]
fn missing_fields_take_the_default() {
    let table = parse_sounds(&empty_blocks(None)).unwrap();
    assert!(
        table
            .iter()
            .all(|(_, params)| *params == SynthParams::default())
    );
    let partial = format!(
        "sound ui_click\nfreq_hz 900\n\n{}",
        empty_blocks(Some(Sfx::UiClick))
    );
    let table = parse_sounds(&partial).unwrap();
    let click = table.iter().find(|(sfx, _)| *sfx == Sfx::UiClick).unwrap();
    assert_eq!(click.1.freq_hz, 900.0);
    assert_eq!(click.1.volume, SynthParams::default().volume);
}

#[test]
fn unknown_field_is_an_error() {
    let text = format!(
        "sound ui_click\nloudness 3\n\n{}",
        empty_blocks(Some(Sfx::UiClick))
    );
    assert!(matches!(
        parse_sounds(&text),
        Err(SoundFileError::UnknownField { line: 2, .. })
    ));
    assert!(matches!(
        parse_sounds("sound nothing\n"),
        Err(SoundFileError::UnknownSound { line: 1, .. })
    ));
    let bad = format!(
        "sound ui_click\nfreq_hz abc\n\n{}",
        empty_blocks(Some(Sfx::UiClick))
    );
    assert!(matches!(
        parse_sounds(&bad),
        Err(SoundFileError::InvalidValue { line: 2, .. })
    ));
    let doubled = format!("{}sound ui_click\n", empty_blocks(None));
    assert!(matches!(
        parse_sounds(&doubled),
        Err(SoundFileError::DuplicateSound { .. })
    ));
}

#[test]
fn every_sfx_appears_once() {
    let table = parse_sounds(SOUNDS_FILE).unwrap();
    let order: Vec<Sfx> = table.iter().map(|(sfx, _)| *sfx).collect();
    assert_eq!(order, Sfx::ALL.to_vec());
    assert!(matches!(
        parse_sounds(&empty_blocks(Some(Sfx::JetPass))),
        Err(SoundFileError::MissingSound { .. })
    ));
}

#[test]
fn every_sound_renders_as_before() {
    for (sfx, (name, expected)) in Sfx::ALL.iter().zip(FINGERPRINTS) {
        assert_eq!(sfx.name(), name);
        assert_eq!(fnv1a(&sfx.wav()), expected, "{name}");
    }
}

#[test]
fn new_sounds_stay_short() {
    let limits = [
        (Sfx::GrappleHook, 0.2),
        (Sfx::TimeShift, 0.6),
        (Sfx::XrayBeam, 0.4),
        (Sfx::CloneStep, 0.3),
        (Sfx::AtomicBlast, 1.5),
        (Sfx::FragBurst, 0.2),
        (Sfx::TankEngine, 0.3),
        (Sfx::SubmarineEngine, 0.4),
        (Sfx::Beep, 0.2),
        (Sfx::Cannon, 0.8),
        (Sfx::Rotor, 0.3),
        (Sfx::MachineGun, 0.1),
        (Sfx::TreeFall, 0.6),
        (Sfx::Wreck, 1.0),
        (Sfx::BatSwing, 0.2),
        (Sfx::Girder, 0.4),
        (Sfx::Blessing, 1.0),
        (Sfx::Napalm, 0.7),
        (Sfx::Sheep, 0.4),
        (Sfx::GrenadeLauncher, 0.4),
    ];
    for (sfx, limit) in limits {
        let seconds = duration_s(&sfx.params());
        assert!(
            seconds > 0.0 && seconds <= limit,
            "{} {seconds}",
            sfx.name()
        );
    }
}

#[test]
fn envelope_track_rises_during_attack_and_ends_silent() {
    let params = SynthParams {
        attack_s: 0.1,
        sustain_s: 0.1,
        decay_s: 0.1,
        ..SynthParams::default()
    };
    let track = envelope_track(&params, 61);
    assert_eq!(track.len(), 61);
    assert_eq!(track[0], 0.0);
    assert!(track[5] > track[1] && track[1] > 0.0);
    assert!(track[20] >= 0.99);
    assert!(*track.last().unwrap() < 0.01);
    assert!((duration_s(&params) - 0.3).abs() < 1e-5);
}

#[test]
fn frequency_track_starts_at_freq_hz() {
    let params = SynthParams {
        freq_hz: 700.0,
        ..SynthParams::default()
    };
    let track = frequency_track(&params, 40);
    assert_eq!(track.len(), 40);
    assert!((track[0] - 700.0).abs() < 1.0);
}

#[test]
fn frequency_track_follows_a_negative_slide() {
    let params = SynthParams {
        freq_hz: 800.0,
        slide: -6.0,
        ..SynthParams::default()
    };
    let track = frequency_track(&params, 40);
    assert!(track.windows(2).all(|pair| pair[1] <= pair[0]));
    assert!(track[39] < track[0] * 0.5);
}
