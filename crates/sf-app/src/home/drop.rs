use crate::home::ground::{cell, dry_surface, is_liquid, supports};
use crate::home::people::bounded;
use crate::home::{span, unit};
use sf_core::Rng;
use sf_game::spawn::land_span;
use sf_game::tuning::{PARACHUTE_OPEN_TICKS, RELEASE_OPEN_TICKS, SEA_MARGIN, TICKS_PER_SECOND};
use sf_game::{CARGO_HEIGHT, CARGO_TOP, CRATE_SIZE};
use sf_sim::World;

pub const PLANE_SPEED: f32 = 90.0;
pub const PLANE_START_DELAY: f32 = 0.3;
pub const PLANE_LEAD: f32 = 30.0;
pub const PLANE_HEIGHT: i32 = CARGO_HEIGHT;
pub const RELEASE_OPEN_SECONDS: f32 = RELEASE_OPEN_TICKS as f32 / TICKS_PER_SECOND as f32;
pub const PARACHUTE_OPEN_CELLS: f32 =
    FALL_SPEED * PARACHUTE_OPEN_TICKS as f32 / TICKS_PER_SECOND as f32;
pub const FALL_SPEED: f32 = 30.0;
pub const LIFETIME_SECONDS: f32 = 30.0;
pub const RELEASE_MIN: f32 = SEA_MARGIN as f32 + 60.0;
pub const RELEASE_MAX: f32 = SEA_MARGIN as f32 + 356.0;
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
    kind: SupplyKind,
}

impl Cargo {
    fn seconds_to_release(&self) -> f32 {
        (self.release_x - self.x) / self.vx
    }

    pub fn bay_open(&self) -> bool {
        self.delay <= 0.0 && self.seconds_to_release().abs() <= RELEASE_OPEN_SECONDS
    }

    pub fn emerging(&self) -> Option<(SupplyKind, f32)> {
        if self.released || self.delay > 0.0 {
            return None;
        }
        let left = self.seconds_to_release();
        (0.0..=RELEASE_OPEN_SECONDS)
            .contains(&left)
            .then(|| (self.kind, 1.0 - left / RELEASE_OPEN_SECONDS))
    }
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

fn lands_on_open_ground(world: &World, release_x: f32) -> bool {
    let left = release_x as i32 - CRATE_SIZE / 2;
    (left..left + CRATE_SIZE).all(|column| dry_surface(world, column).is_some())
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
            .find(|x| lands_on_open_ground(world, *x))
            .unwrap_or((low + high) / 2.0);
        let rightwards = self.rng.chance(1, 2);
        let kind = if unit(&mut self.rng) < 0.5 {
            SupplyKind::Weapon
        } else {
            SupplyKind::Health
        };
        self.supply = None;
        self.plane = Some(Cargo {
            x: if rightwards {
                -PLANE_LEAD
            } else {
                world.width() as f32 + PLANE_LEAD
            },
            vx: if rightwards {
                PLANE_SPEED
            } else {
                -PLANE_SPEED
            },
            release_x,
            delay: PLANE_START_DELAY,
            released: false,
            kind,
        });
    }

    pub fn step(&mut self, world: &World, dt: f32) {
        self.fly(world.width(), dt);
        self.fall(world, dt);
    }

    fn fly(&mut self, width: i32, dt: f32) {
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
            let kind = plane.kind;
            self.supply = Some(Supply {
                x: plane.release_x as i32 - CRATE_SIZE / 2,
                y: (CARGO_TOP + PLANE_HEIGHT) as f32,
                kind,
                grounded: false,
                age: 0.0,
            });
        }
        let reach = PLANE_LEAD + 10.0;
        if plane.x < -reach || plane.x > width as f32 + reach {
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
    fn cargo_door_opens_before_release() {
        let world = generated_map(3);
        let mut cargo = CargoDrop::new(5);
        cargo.start(&world);
        let mut history = Vec::new();
        let mut release = None;
        for index in 0..(10 * 60) {
            cargo.step(&world, 1.0 / 60.0);
            if release.is_none() && cargo.supply().is_some() {
                release = Some(index);
            }
            history.push(cargo.plane().is_some_and(Cargo::bay_open));
        }
        let release = release.expect("released");
        let window = RELEASE_OPEN_TICKS as usize;
        assert!(
            history[release - window + 2..=release + window - 2]
                .iter()
                .all(|open| *open)
        );
        assert!(!history[release - window - 3]);
        assert!(!history[release + window + 3]);
    }

    #[test]
    fn crate_slides_out_before_it_falls() {
        let world = generated_map(3);
        let mut cargo = CargoDrop::new(5);
        cargo.start(&world);
        let mut last = None;
        for _ in 0..(10 * 60) {
            cargo.step(&world, 1.0 / 60.0);
            if let Some((_, progress)) = cargo.plane().and_then(Cargo::emerging) {
                assert!(cargo.supply().is_none());
                assert!((0.0..=1.0).contains(&progress));
                assert!(last.is_none_or(|previous| progress >= previous));
                last = Some(progress);
            }
        }
        assert!(last.is_some_and(|progress| progress > 0.9));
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
