use crate::game::Phase;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    PhaseChanged(Phase),
    TurnStarted { player: u8, unit: u8, wind: i32 },
    WeaponSelected { weapon: WeaponKind },
    WeaponFired { unit: u8, weapon: WeaponKind },
    Explosion { x: i32, y: i32, radius: i32 },
    UnitDamaged { unit: u8, amount: i32 },
    UnitDied { unit: u8 },
    UnitLanded { unit: u8 },
    UnitJumped { unit: u8 },
    Payload { x: i32, y: i32, weapon: WeaponKind },
    Teleported { unit: u8 },
    TeleportFailed,
    WallBuilt { cells: u32 },
    DrillStarted { unit: u8 },
    ProjectileLost,
    RoundOver { winner: Option<u8> },
    MatchOver { winner: Option<u8> },
}
