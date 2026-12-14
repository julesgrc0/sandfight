use crate::weapon::WeaponKind;
use bitflags::bitflags;
use serde::{Deserialize, Serialize};
use sf_core::IVec2;

bitflags! {
    #[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub struct Buttons: u16 {
        const LEFT = 1;
        const RIGHT = 2;
        const UP = 4;
        const DOWN = 8;
        const JUMP = 16;
        const BACKFLIP = 32;
        const FIRE = 64;
        const PRECISE = 128;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Command {
    SelectWeapon(WeaponKind),
    SetFuse(u8),
    SetTarget(IVec2),
    SkipTurn,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TickInput {
    pub buttons: Buttons,
    pub commands: Vec<Command>,
}
