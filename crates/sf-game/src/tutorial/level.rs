use crate::vehicle::VehicleKind;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Easy, Level::Medium, Level::Hard];

    pub fn name_fr(self) -> &'static str {
        match self {
            Level::Easy => "Facile",
            Level::Medium => "Moyen",
            Level::Hard => "Difficile",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Subject {
    Weapon(WeaponKind),
    Vehicle(VehicleKind),
}
