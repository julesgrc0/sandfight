pub const RING_FRAMES: u32 = 12;
pub const SHAKE_FRAMES: u32 = 10;
pub const WHITE_FRAMES: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingPhase {
    White,
    Orange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ring {
    pub x: i32,
    pub y: i32,
    pub radius: i32,
    pub phase: RingPhase,
}

#[derive(Clone, Copy)]
struct Burst {
    x: i32,
    y: i32,
    radius: i32,
    age: u32,
}

pub struct Effects {
    bursts: Vec<Burst>,
    shake_amplitude: i32,
    shake_age: u32,
}

impl Default for Effects {
    fn default() -> Effects {
        Effects::new()
    }
}

impl Effects {
    pub fn new() -> Effects {
        Effects {
            bursts: Vec::new(),
            shake_amplitude: 0,
            shake_age: SHAKE_FRAMES,
        }
    }

    pub fn explode(&mut self, x: i32, y: i32, radius: i32) {
        self.bursts.push(Burst {
            x,
            y,
            radius,
            age: 0,
        });
        let amplitude = radius / 4;
        if amplitude >= self.shake_magnitude() {
            self.shake_amplitude = amplitude;
            self.shake_age = 0;
        }
    }

    fn shake_magnitude(&self) -> i32 {
        if self.shake_age >= SHAKE_FRAMES {
            return 0;
        }
        self.shake_amplitude * (SHAKE_FRAMES - self.shake_age) as i32 / SHAKE_FRAMES as i32
    }

    pub fn advance(&mut self) {
        for burst in &mut self.bursts {
            burst.age += 1;
        }
        self.bursts.retain(|burst| burst.age < RING_FRAMES);
        if self.shake_age < SHAKE_FRAMES {
            self.shake_age += 1;
        }
    }

    pub fn rings(&self) -> Vec<Ring> {
        self.bursts
            .iter()
            .map(|burst| Ring {
                x: burst.x,
                y: burst.y,
                radius: burst.radius * (burst.age + 1) as i32 / RING_FRAMES as i32,
                phase: if burst.age < WHITE_FRAMES {
                    RingPhase::White
                } else {
                    RingPhase::Orange
                },
            })
            .collect()
    }

    pub fn shake(&self) -> (i32, i32) {
        let magnitude = self.shake_magnitude();
        let horizontal = if self.shake_age.is_multiple_of(2) {
            1
        } else {
            -1
        };
        let vertical = if (self.shake_age / 2).is_multiple_of(2) {
            -1
        } else {
            1
        };
        (horizontal * magnitude, vertical * magnitude / 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_expands_to_the_radius_over_twelve_frames() {
        let mut effects = Effects::new();
        effects.explode(10, 20, 24);
        assert_eq!(effects.rings()[0].radius, 2);
        for _ in 0..11 {
            effects.advance();
        }
        assert_eq!(effects.rings()[0].radius, 24);
        effects.advance();
        assert!(effects.rings().is_empty());
    }

    #[test]
    fn ring_is_white_then_orange() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 12);
        assert_eq!(effects.rings()[0].phase, RingPhase::White);
        for _ in 0..6 {
            effects.advance();
        }
        assert_eq!(effects.rings()[0].phase, RingPhase::Orange);
    }

    #[test]
    fn shake_is_a_quarter_of_the_radius_and_decays() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 40);
        assert_eq!(effects.shake().0.abs(), 10);
        let mut previous = 10;
        for _ in 0..SHAKE_FRAMES {
            effects.advance();
            let magnitude = effects.shake().0.abs();
            assert!(magnitude <= previous);
            previous = magnitude;
        }
        assert_eq!(effects.shake(), (0, 0));
    }

    #[test]
    fn small_explosions_do_not_shake() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 3);
        assert_eq!(effects.shake(), (0, 0));
    }

    #[test]
    fn weaker_explosion_keeps_the_stronger_shake() {
        let mut effects = Effects::new();
        effects.explode(0, 0, 40);
        effects.explode(0, 0, 8);
        assert_eq!(effects.shake().0.abs(), 10);
    }
}
