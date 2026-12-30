use std::sync::OnceLock;

use super::synth::SynthParams;
use super::{SAMPLE_RATE, encode_wav, parse_sounds, render};

const SOUNDS_TEXT: &str = include_str!("../../data/sounds.sfx");

fn sound_table() -> &'static [(Sfx, SynthParams)] {
    static TABLE: OnceLock<Vec<(Sfx, SynthParams)>> = OnceLock::new();
    TABLE.get_or_init(|| match parse_sounds(SOUNDS_TEXT) {
        Ok(table) => table,
        Err(error) => panic!("data/sounds.sfx invalide : {error}"),
    })
}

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
    GrappleHook,
    TimeShift,
    XrayBeam,
    CloneStep,
    AtomicBlast,
    FragBurst,
    Bubble,
    BubbleHit,
    TankEngine,
    Cannon,
    Rotor,
    MachineGun,
    TreeFall,
    Wreck,
    BatSwing,
    Girder,
    Blessing,
    Napalm,
    Sheep,
    GrenadeLauncher,
    Electric,
    Gust,
    TurretLock,
    TurretShot,
    TeslaCharge,
}

impl Sfx {
    pub const ALL: [Sfx; 55] = [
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
        Sfx::GrappleHook,
        Sfx::TimeShift,
        Sfx::XrayBeam,
        Sfx::CloneStep,
        Sfx::AtomicBlast,
        Sfx::FragBurst,
        Sfx::Bubble,
        Sfx::BubbleHit,
        Sfx::TankEngine,
        Sfx::Cannon,
        Sfx::Rotor,
        Sfx::MachineGun,
        Sfx::TreeFall,
        Sfx::Wreck,
        Sfx::BatSwing,
        Sfx::Girder,
        Sfx::Blessing,
        Sfx::Napalm,
        Sfx::Sheep,
        Sfx::GrenadeLauncher,
        Sfx::Electric,
        Sfx::Gust,
        Sfx::TurretLock,
        Sfx::TurretShot,
        Sfx::TeslaCharge,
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
            Sfx::GrappleHook => "grapple_hook",
            Sfx::TimeShift => "time_shift",
            Sfx::XrayBeam => "xray_beam",
            Sfx::CloneStep => "clone_step",
            Sfx::AtomicBlast => "atomic_blast",
            Sfx::FragBurst => "frag_burst",
            Sfx::Bubble => "bubble",
            Sfx::BubbleHit => "bubble_hit",
            Sfx::TankEngine => "tank_engine",
            Sfx::Cannon => "cannon",
            Sfx::Rotor => "rotor",
            Sfx::MachineGun => "machine_gun",
            Sfx::TreeFall => "tree_fall",
            Sfx::Wreck => "wreck",
            Sfx::BatSwing => "bat_swing",
            Sfx::Girder => "girder",
            Sfx::Blessing => "blessing",
            Sfx::Napalm => "napalm",
            Sfx::Sheep => "sheep",
            Sfx::GrenadeLauncher => "grenade_launcher",
            Sfx::Electric => "electric",
            Sfx::Gust => "gust",
            Sfx::TurretLock => "turret_lock",
            Sfx::TurretShot => "turret_shot",
            Sfx::TeslaCharge => "tesla_charge",
        }
    }

    pub fn from_name(name: &str) -> Option<Sfx> {
        Sfx::ALL.into_iter().find(|sfx| sfx.name() == name)
    }

    pub fn params(self) -> SynthParams {
        let index = Sfx::ALL
            .iter()
            .position(|candidate| *candidate == self)
            .unwrap_or(0);
        sound_table()[index].1.clone()
    }

    pub fn wav(self) -> Vec<u8> {
        encode_wav(&render(&self.params()), SAMPLE_RATE)
    }
}
