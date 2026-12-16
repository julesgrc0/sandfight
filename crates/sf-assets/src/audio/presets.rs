use super::synth::{SynthParams, Wave};
use super::{SAMPLE_RATE, encode_wav, render};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    UiClick,
    UiHover,
    UiConfirm,
    UiBack,
    Paint,
    Jump,
    Land,
    Step,
    Hurt,
    Death,
    Shoot,
    RocketLaunch,
    GrenadeBounce,
    ExplosionSmall,
    ExplosionLarge,
    Dig,
    Splash,
    Sizzle,
    Teleport,
    MinePlace,
    MineBeep,
    Airstrike,
    CrateDrop,
    Pickup,
    TurnStart,
    TimerTick,
    Victory,
    Defeat,
    PlaneDrone,
    JetPass,
}

impl Sfx {
    pub const ALL: [Sfx; 30] = [
        Sfx::UiClick,
        Sfx::UiHover,
        Sfx::UiConfirm,
        Sfx::UiBack,
        Sfx::Paint,
        Sfx::Jump,
        Sfx::Land,
        Sfx::Step,
        Sfx::Hurt,
        Sfx::Death,
        Sfx::Shoot,
        Sfx::RocketLaunch,
        Sfx::GrenadeBounce,
        Sfx::ExplosionSmall,
        Sfx::ExplosionLarge,
        Sfx::Dig,
        Sfx::Splash,
        Sfx::Sizzle,
        Sfx::Teleport,
        Sfx::MinePlace,
        Sfx::MineBeep,
        Sfx::Airstrike,
        Sfx::CrateDrop,
        Sfx::Pickup,
        Sfx::TurnStart,
        Sfx::TimerTick,
        Sfx::Victory,
        Sfx::Defeat,
        Sfx::PlaneDrone,
        Sfx::JetPass,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Sfx::UiClick => "ui_click",
            Sfx::UiHover => "ui_hover",
            Sfx::UiConfirm => "ui_confirm",
            Sfx::UiBack => "ui_back",
            Sfx::Paint => "paint",
            Sfx::Jump => "jump",
            Sfx::Land => "land",
            Sfx::Step => "step",
            Sfx::Hurt => "hurt",
            Sfx::Death => "death",
            Sfx::Shoot => "shoot",
            Sfx::RocketLaunch => "rocket_launch",
            Sfx::GrenadeBounce => "grenade_bounce",
            Sfx::ExplosionSmall => "explosion_small",
            Sfx::ExplosionLarge => "explosion_large",
            Sfx::Dig => "dig",
            Sfx::Splash => "splash",
            Sfx::Sizzle => "sizzle",
            Sfx::Teleport => "teleport",
            Sfx::MinePlace => "mine_place",
            Sfx::MineBeep => "mine_beep",
            Sfx::Airstrike => "airstrike",
            Sfx::CrateDrop => "crate_drop",
            Sfx::Pickup => "pickup",
            Sfx::TurnStart => "turn_start",
            Sfx::TimerTick => "timer_tick",
            Sfx::Victory => "victory",
            Sfx::Defeat => "defeat",
            Sfx::PlaneDrone => "plane_drone",
            Sfx::JetPass => "jet_pass",
        }
    }

    pub fn params(self) -> SynthParams {
        let base = SynthParams::default();
        match self {
            Sfx::UiClick => SynthParams {
                freq_hz: 1200.0,
                sustain_s: 0.01,
                decay_s: 0.04,
                volume: 0.35,
                ..base
            },
            Sfx::UiHover => SynthParams {
                wave: Wave::Sine,
                freq_hz: 800.0,
                sustain_s: 0.0,
                decay_s: 0.03,
                volume: 0.25,
                ..base
            },
            Sfx::UiConfirm => SynthParams {
                freq_hz: 600.0,
                arp_ratio: 1.5,
                arp_time_s: 0.06,
                sustain_s: 0.08,
                decay_s: 0.1,
                volume: 0.35,
                ..base
            },
            Sfx::UiBack => SynthParams {
                freq_hz: 700.0,
                slide: -3.0,
                sustain_s: 0.04,
                decay_s: 0.08,
                volume: 0.35,
                ..base
            },
            Sfx::Paint => SynthParams {
                wave: Wave::Noise,
                freq_hz: 1500.0,
                lowpass_hz: 4000.0,
                highpass_hz: 500.0,
                sustain_s: 0.08,
                decay_s: 0.12,
                volume: 0.35,
                ..base
            },
            Sfx::Jump => SynthParams {
                freq_hz: 300.0,
                slide: 4.0,
                duty: 0.4,
                sustain_s: 0.06,
                decay_s: 0.12,
                volume: 0.4,
                ..base
            },
            Sfx::Land => SynthParams {
                wave: Wave::Noise,
                freq_hz: 200.0,
                lowpass_hz: 600.0,
                punch: 0.5,
                sustain_s: 0.02,
                decay_s: 0.1,
                volume: 0.6,
                ..base
            },
            Sfx::Step => SynthParams {
                wave: Wave::Noise,
                freq_hz: 400.0,
                lowpass_hz: 900.0,
                sustain_s: 0.01,
                decay_s: 0.05,
                volume: 0.4,
                ..base
            },
            Sfx::Hurt => SynthParams {
                wave: Wave::Saw,
                freq_hz: 400.0,
                slide: -2.0,
                vibrato_depth: 0.1,
                vibrato_hz: 30.0,
                sustain_s: 0.1,
                decay_s: 0.2,
                volume: 0.45,
                ..base
            },
            Sfx::Death => SynthParams {
                wave: Wave::Saw,
                freq_hz: 300.0,
                slide: -1.5,
                vibrato_depth: 0.05,
                vibrato_hz: 8.0,
                lowpass_hz: 3000.0,
                lowpass_sweep: -1.0,
                sustain_s: 0.3,
                decay_s: 0.5,
                volume: 0.45,
                ..base
            },
            Sfx::Shoot => SynthParams {
                freq_hz: 900.0,
                slide: -6.0,
                duty: 0.3,
                duty_sweep: -0.3,
                punch: 0.4,
                sustain_s: 0.05,
                decay_s: 0.15,
                volume: 0.45,
                ..base
            },
            Sfx::RocketLaunch => SynthParams {
                wave: Wave::Noise,
                freq_hz: 800.0,
                lowpass_hz: 1500.0,
                lowpass_sweep: 1.0,
                punch: 0.3,
                attack_s: 0.05,
                sustain_s: 0.6,
                decay_s: 0.5,
                volume: 0.6,
                ..base
            },
            Sfx::GrenadeBounce => SynthParams {
                wave: Wave::Triangle,
                freq_hz: 250.0,
                slide: -4.0,
                sustain_s: 0.02,
                decay_s: 0.12,
                volume: 0.6,
                ..base
            },
            Sfx::ExplosionSmall => SynthParams {
                wave: Wave::Noise,
                freq_hz: 500.0,
                slide: -1.0,
                lowpass_hz: 2500.0,
                lowpass_sweep: -1.5,
                punch: 0.6,
                sustain_s: 0.08,
                decay_s: 0.35,
                volume: 0.6,
                ..base
            },
            Sfx::ExplosionLarge => SynthParams {
                wave: Wave::Noise,
                freq_hz: 250.0,
                slide: -0.5,
                lowpass_hz: 1800.0,
                lowpass_sweep: -1.0,
                resonance: 0.3,
                punch: 0.8,
                attack_s: 0.005,
                sustain_s: 0.3,
                decay_s: 1.2,
                volume: 0.8,
                ..base
            },
            Sfx::Dig => SynthParams {
                wave: Wave::Noise,
                freq_hz: 1200.0,
                slide: -3.0,
                lowpass_hz: 2500.0,
                repeat_s: 0.07,
                sustain_s: 0.2,
                decay_s: 0.1,
                volume: 0.4,
                ..base
            },
            Sfx::Splash => SynthParams {
                wave: Wave::Noise,
                freq_hz: 3500.0,
                lowpass_hz: 5000.0,
                lowpass_sweep: -1.0,
                highpass_hz: 800.0,
                sustain_s: 0.05,
                decay_s: 0.35,
                volume: 0.45,
                ..base
            },
            Sfx::Sizzle => SynthParams {
                wave: Wave::Noise,
                freq_hz: 6000.0,
                highpass_hz: 2500.0,
                attack_s: 0.05,
                sustain_s: 0.4,
                decay_s: 0.3,
                volume: 0.4,
                ..base
            },
            Sfx::Teleport => SynthParams {
                wave: Wave::Sine,
                freq_hz: 300.0,
                slide: 3.0,
                vibrato_depth: 0.08,
                vibrato_hz: 20.0,
                phaser_ms: 3.0,
                phaser_sweep_ms: 5.0,
                sustain_s: 0.2,
                decay_s: 0.25,
                volume: 0.5,
                ..base
            },
            Sfx::MinePlace => SynthParams {
                freq_hz: 200.0,
                slide: -1.0,
                arp_ratio: 2.0,
                arp_time_s: 0.05,
                sustain_s: 0.03,
                decay_s: 0.1,
                volume: 0.4,
                ..base
            },
            Sfx::MineBeep => SynthParams {
                wave: Wave::Sine,
                freq_hz: 1500.0,
                sustain_s: 0.06,
                decay_s: 0.04,
                volume: 0.35,
                ..base
            },
            Sfx::Airstrike => SynthParams {
                wave: Wave::Saw,
                freq_hz: 500.0,
                vibrato_depth: 0.3,
                vibrato_hz: 4.0,
                lowpass_hz: 2500.0,
                sustain_s: 0.6,
                decay_s: 0.3,
                volume: 0.4,
                ..base
            },
            Sfx::PlaneDrone => SynthParams {
                wave: Wave::Saw,
                freq_hz: 70.0,
                vibrato_depth: 0.05,
                vibrato_hz: 6.0,
                lowpass_hz: 600.0,
                attack_s: 0.2,
                sustain_s: 0.8,
                decay_s: 0.2,
                volume: 0.3,
                ..base
            },
            Sfx::JetPass => SynthParams {
                wave: Wave::Noise,
                freq_hz: 900.0,
                lowpass_hz: 2500.0,
                highpass_hz: 300.0,
                attack_s: 0.35,
                sustain_s: 0.1,
                decay_s: 0.35,
                volume: 0.35,
                ..base
            },
            Sfx::CrateDrop => SynthParams {
                wave: Wave::Triangle,
                freq_hz: 150.0,
                slide: -2.0,
                sustain_s: 0.1,
                decay_s: 0.3,
                volume: 0.6,
                ..base
            },
            Sfx::Pickup => SynthParams {
                freq_hz: 800.0,
                duty: 0.25,
                arp_ratio: 1.5,
                arp_time_s: 0.05,
                sustain_s: 0.08,
                decay_s: 0.15,
                volume: 0.4,
                ..base
            },
            Sfx::TurnStart => SynthParams {
                wave: Wave::Triangle,
                freq_hz: 440.0,
                arp_ratio: 1.5,
                arp_time_s: 0.1,
                sustain_s: 0.15,
                decay_s: 0.25,
                volume: 0.5,
                ..base
            },
            Sfx::TimerTick => SynthParams {
                freq_hz: 1000.0,
                duty: 0.3,
                sustain_s: 0.005,
                decay_s: 0.03,
                volume: 0.3,
                ..base
            },
            Sfx::Victory => SynthParams {
                freq_hz: 392.0,
                arp_ratio: 1.5,
                arp_time_s: 0.12,
                repeat_s: 0.24,
                vibrato_depth: 0.01,
                vibrato_hz: 6.0,
                sustain_s: 0.5,
                decay_s: 0.3,
                volume: 0.4,
                ..base
            },
            Sfx::Defeat => SynthParams {
                wave: Wave::Saw,
                freq_hz: 330.0,
                slide: -0.8,
                vibrato_depth: 0.03,
                vibrato_hz: 6.0,
                lowpass_hz: 1500.0,
                sustain_s: 0.4,
                decay_s: 0.6,
                volume: 0.45,
                ..base
            },
        }
    }

    pub fn wav(self) -> Vec<u8> {
        encode_wav(&render(&self.params()), SAMPLE_RATE)
    }
}
