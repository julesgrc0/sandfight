use crate::home::ground::{cell, dry_surface, is_liquid, supports};
use crate::home::people::bounded;
use crate::home::{span, unit};
use sf_core::Rng;
use sf_game::spawn::land_span;
use sf_game::{CARGO_TOP, CRATE_SIZE};
use sf_sim::World;

pub const PLANE_SPEED: f32 = 90.0;
pub const PLANE_START_DELAY: f32 = 0.3;
pub const PLANE_ENTRY_X: f32 = -30.0;
pub const PLANE_EXIT_X: f32 = 350.0;
pub const PLANE_HEIGHT: i32 = 9;
pub const FALL_SPEED: f32 = 30.0;
pub const LIFETIME_SECONDS: f32 = 30.0;
pub const RELEASE_MIN: f32 = 60.0;
pub const RELEASE_MAX: f32 = 260.0;
pub const SPOT_TRIES: u32 = 24;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SupplyKind {
    Weapon,
    Health,
}

#[derive(Copy, Clone, Debug)]
pub struct Cargo {
    pub x: f32,
    pub vx: f32,
    release_x: f32,
    delay: f32,
    released: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct Supply {
    pub x: i32,
    pub y: f32,
    pub kind: SupplyKind,
    pub grounded: bool,
    age: f32,
}

impl Supply {
    pub fn center_x(&self) -> f32 {
        self.x as f32 + CRATE_SIZE as f32 / 2.0
    }

    pub fn bottom_y(&self) -> f32 {
        self.y + CRATE_SIZE as f32
    }
}

#[derive(Clone, Debug)]
pub struct CargoDrop {
    rng: Rng,
    plane: Option<Cargo>,
    supply: Option<Supply>,
}

fn rests_on_something(world: &World, x: i32, top: i32) -> bool {
    (x..x + CRATE_SIZE).any(|column| {
        let below = cell(world, column, top + CRATE_SIZE);
        supports(below) || is_liquid(below)
    })
}

impl CargoDrop {
    pub fn new(seed: u64) -> CargoDrop {
        CargoDrop {
            rng: Rng::new(seed),
            plane: None,
            supply: None,
        }
    }

    pub fn plane(&self) -> Option<&Cargo> {
        self.plane.as_ref()
    }

    pub fn supply(&self) -> Option<&Supply> {
        self.supply.as_ref()
    }

    pub fn landed(&self) -> Option<&Supply> {
        self.supply.as_ref().filter(|supply| supply.grounded)
    }

    pub fn take(&mut self) -> Option<Supply> {
        if self.landed().is_some() {
            self.supply.take()
        } else {
            None
        }
    }

    pub fn clear(&mut self) {
        self.plane = None;
        self.supply = None;
    }

    pub fn start(&mut self, world: &World) {
        let land = land_span(world);
        let low = RELEASE_MIN.max(bounded(land, f32::MIN));
        let high = RELEASE_MAX.min(bounded(land, f32::MAX)).max(low);
        let release_x = (0..SPOT_TRIES)
            .map(|_| span(&mut self.rng, low, high))
            .find(|x| dry_surface(world, *x as i32).is_some())
            .unwrap_or((low + high) / 2.0);
        let rightwards = self.rng.chance(1, 2);
        self.supply = None;
        self.plane = Some(Cargo {
            x: if rightwards {
                PLANE_ENTRY_X
            } else {
                PLANE_EXIT_X
            },
            vx: if rightwards {
                PLANE_SPEED
            } else {
                -PLANE_SPEED
            },
            release_x,
            delay: PLANE_START_DELAY,
            released: false,
        });
    }

    pub fn step(&mut self, world: &World, dt: f32) {
        self.fly(dt);
        self.fall(world, dt);
    }

    fn fly(&mut self, dt: f32) {
        let Some(plane) = self.plane.as_mut() else {
            return;
        };
        if plane.delay > 0.0 {
            plane.delay -= dt;
            return;
        }
        let before = plane.x;
        plane.x += plane.vx * dt;
        let crossed = (before - plane.release_x) * (plane.x - plane.release_x) <= 0.0;
        if !plane.released && crossed {
            plane.released = true;
            let kind = if unit(&mut self.rng) < 0.5 {
                SupplyKind::Weapon
            } else {
                SupplyKind::Health
            };
            self.supply = Some(Supply {
                x: plane.release_x as i32 - CRATE_SIZE / 2,
                y: (CARGO_TOP + PLANE_HEIGHT) as f32,
                kind,
                grounded: false,
                age: 0.0,
            });
        }
        if plane.x < PLANE_ENTRY_X - 10.0 || plane.x > PLANE_EXIT_X + 10.0 {
            self.plane = None;
        }
    }

    fn fall(&mut self, world: &World, dt: f32) {
        let Some(supply) = self.supply.as_mut() else {
            return;
        };
        if supply.grounded {
            supply.age += dt;
            if supply.age > LIFETIME_SECONDS {
                self.supply = None;
            } else if !rests_on_something(world, supply.x, supply.y as i32) {
                supply.grounded = false;
            }
            return;
        }
        let target = supply.y + FALL_SPEED * dt;
        let from = supply.y.floor() as i32;
        let to = target.floor() as i32;
        let landing = (from..=to).find(|top| rests_on_something(world, supply.x, *top));
        match landing {
            Some(top) => {
                supply.y = top as f32;
                supply.grounded = true;
                supply.age = 0.0;
            }
            None => supply.y = target,
        }
        if supply.y > world.height() as f32 {
            self.supply = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::generated_map;

    #[test]
    fn plane_drops_a_crate_that_lands_on_dry_ground() {
        let world = generated_map(3);
        let mut cargo = CargoDrop::new(5);
        cargo.start(&world);
        let mut released = false;
        for _ in 0..(20 * 60) {
            cargo.step(&world, 1.0 / 60.0);
            released |= cargo.supply().is_some();
            if cargo.landed().is_some() {
                break;
            }
        }
        let landed = cargo.landed().expect("landed");
        assert!(released);
        assert!(rests_on_something(&world, landed.x, landed.y as i32));
        assert!(landed.bottom_y() < world.height() as f32);
    }

    #[test]
    fn plane_leaves_the_map() {
        let world = generated_map(3);
        let mut cargo = CargoDrop::new(8);
        cargo.start(&world);
        for _ in 0..(10 * 60) {
            cargo.step(&world, 1.0 / 60.0);
        }
        assert!(cargo.plane().is_none());
    }

    #[test]
    fn only_a_landed_crate_can_be_taken() {
        let world = generated_map(3);
        let mut cargo = CargoDrop::new(5);
        cargo.start(&world);
        let mut falling_checked = false;
        for _ in 0..(20 * 60) {
            cargo.step(&world, 1.0 / 60.0);
            if cargo.supply().is_some() && cargo.landed().is_none() {
                assert!(cargo.take().is_none());
                falling_checked = true;
            }
        }
        assert!(falling_checked);
        assert!(cargo.take().is_some());
        assert!(cargo.supply().is_none());
    }

    #[test]
    fn an_untouched_crate_expires() {
        let world = generated_map(3);
        let mut cargo = CargoDrop::new(5);
        cargo.start(&world);
        for _ in 0..((LIFETIME_SECONDS as usize + 20) * 60) {
            cargo.step(&world, 1.0 / 60.0);
        }
        assert!(cargo.supply().is_none());
    }
}
