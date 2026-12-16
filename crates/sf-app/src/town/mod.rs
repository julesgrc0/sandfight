pub mod cycle;
pub mod plan;
pub mod raid;
pub mod rebuild;
pub mod villagers;

use sf_core::Rng;

pub fn unit(rng: &mut Rng) -> f32 {
    (rng.next_u32() >> 8) as f32 / 16_777_216.0
}

pub fn span(rng: &mut Rng, low: f32, high: f32) -> f32 {
    low + (high - low) * unit(rng)
}
