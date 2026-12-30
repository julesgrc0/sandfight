use crate::weapon::WeaponKind;
use sf_core::Rng;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Personality {
    Fonceur,
    Prudent,
    Artilleur,
    Farceur,
    Rancunier,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Traits {
    pub low_health_percent: i32,
    pub engage_gap: i32,
    pub danger_percent: i32,
    pub whim_percent: u32,
    pub patience: u32,
    pub grudge_percent: i32,
    pub cover: i32,
}

const BRAWLER: Traits = Traits {
    low_health_percent: 10,
    engage_gap: 60,
    danger_percent: 60,
    whim_percent: 15,
    patience: 1,
    grudge_percent: 20,
    cover: 0,
};
const CAREFUL: Traits = Traits {
    low_health_percent: 45,
    engage_gap: 170,
    danger_percent: 150,
    whim_percent: 10,
    patience: 5,
    grudge_percent: 10,
    cover: 20,
};
const GUNNER: Traits = Traits {
    low_health_percent: 25,
    engage_gap: 120,
    danger_percent: 100,
    whim_percent: 10,
    patience: 3,
    grudge_percent: 10,
    cover: 0,
};
const JOKER: Traits = Traits {
    low_health_percent: 25,
    engage_gap: 110,
    danger_percent: 90,
    whim_percent: 60,
    patience: 2,
    grudge_percent: 10,
    cover: 0,
};
const BITTER: Traits = Traits {
    low_health_percent: 20,
    engage_gap: 110,
    danger_percent: 90,
    whim_percent: 15,
    patience: 4,
    grudge_percent: 60,
    cover: 0,
};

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
        match self {
            Personality::Fonceur => &BRAWLER,
            Personality::Prudent => &CAREFUL,
            Personality::Artilleur => &GUNNER,
            Personality::Farceur => &JOKER,
            Personality::Rancunier => &BITTER,
        }
    }

    pub fn taste(self, weapon: WeaponKind) -> i32 {
        use WeaponKind::*;
        match (self, weapon) {
            (Personality::Fonceur, Fist | Dynamite | Clone | Grapple | Bat) => 140,
            (Personality::Fonceur, Rifle) => 130,
            (Personality::Fonceur, RockWall) => 60,
            (Personality::Prudent, Mine | RockWall | Girder) => 150,
            (Personality::Prudent, Teleporter | Drill) => 130,
            (Personality::Prudent, XRay) => 120,
            (Personality::Prudent, Fist | Dynamite) => 60,
            (Personality::Artilleur, Rocket) => 115,
            (Personality::Artilleur, Grenade) => 125,
            (
                Personality::Artilleur,
                FragGrenade | Airstrike | AtomicBomb | BlessedGrenade | Banana | Napalm,
            ) => 130,
            (Personality::Artilleur, Fist) => 80,
            (Personality::Farceur, SandBomb | WaterBomb | Clone | Grapple | Sheep | Banana) => 160,
            (Personality::Farceur, LavaCocktail | AcidFlask | Mine) => 150,
            (Personality::Farceur, Rocket) => 80,
            _ => 100,
        }
    }
}
