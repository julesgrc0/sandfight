use crate::brain::Brains;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::Rng;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Personality {
    Fonceur,
    Prudent,
    Artilleur,
    Farceur,
    Rancunier,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Traits {
    pub low_health_percent: i32,
    pub engage_gap: i32,
    pub danger_percent: i32,
    pub whim_percent: u32,
    pub patience: u32,
    pub grudge_percent: i32,
    pub cover: i32,
}

impl Personality {
    pub const ALL: [Personality; 5] = [
        Personality::Fonceur,
        Personality::Prudent,
        Personality::Artilleur,
        Personality::Farceur,
        Personality::Rancunier,
    ];

    pub fn for_seat(player: u8, seed: u64) -> Personality {
        let count = Personality::ALL.len() as u64;
        let base = Rng::new(seed ^ u64::from(player)).next_u64() % count;
        Personality::ALL[((base + u64::from(player)) % count) as usize]
    }

    pub fn traits(self) -> &'static Traits {
        &Brains::shipped().personalities.of(self).traits
    }

    pub fn taste(self, weapon: WeaponKind) -> i32 {
        Brains::shipped().personalities.of(self).taste(weapon)
    }
}
