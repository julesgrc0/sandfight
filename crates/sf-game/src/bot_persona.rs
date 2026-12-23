use sf_core::Rng;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Personality {
    Fonceur,
    Prudent,
    Artilleur,
    Farceur,
    Rancunier,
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
}
