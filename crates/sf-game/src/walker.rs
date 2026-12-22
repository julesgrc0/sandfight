use crate::event::GameEvent;
use crate::explosion::damage_units;
use crate::game::Game;
use crate::tuning::{CLONE_MAX_TICKS, CLONE_MIN_TICKS, CLONE_STUCK_TICKS, POWER_TICKS};
use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit_within};
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, IVec2};
use sf_sim::World;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walker {
    pub owner: u8,
    pub body: Unit,
    pub ticks_left: u32,
    pub stuck: u32,
}

pub fn clone_ticks(power: u32) -> u32 {
    CLONE_MIN_TICKS + power.min(POWER_TICKS) * (CLONE_MAX_TICKS - CLONE_MIN_TICKS) / POWER_TICKS
}

pub(crate) fn clone_of(shooter: &Unit, unit_hp: i32, ticks: u32) -> Walker {
    let mut body = Unit::new(shooter.id, shooter.player, IVec2::default(), unit_hp);
    body.pos = shooter.pos;
    body.facing = shooter.facing;
    body.motion = Motion::Airborne;
    Walker {
        owner: shooter.id,
        body,
        ticks_left: ticks,
        stuck: 0,
    }
}

impl Walker {
    pub(crate) fn advance(
        &mut self,
        world: &World,
        wind: i32,
        fall_damage: bool,
        bounds: (i32, i32),
    ) -> bool {
        let facing = self.body.facing;
        let control = UnitControl {
            left: facing == Facing::Left,
            right: facing == Facing::Right,
            jump: self.stuck >= CLONE_STUCK_TICKS,
            backflip: false,
        };
        let before = self.body.pos;
        let step = step_unit_within(&mut self.body, world, control, wind, fall_damage, bounds);
        self.stuck = if !step.jumped && self.body.pos == before {
            self.stuck + 1
        } else {
            0
        };
        self.body.facing = facing;
        self.ticks_left = self.ticks_left.saturating_sub(1);
        self.ticks_left == 0 || !self.body.alive
    }
}

impl Game {
    pub fn walkers(&self) -> &[Walker] {
        &self.walkers
    }

    pub(crate) fn spawn_walker(&mut self, index: usize) {
        let walker = clone_of(
            &self.units[index],
            self.settings.unit_hp,
            clone_ticks(self.power),
        );
        let unit = walker.owner;
        self.walkers.push(walker);
        self.events.push(GameEvent::CloneSpawned { unit });
    }

    pub(crate) fn step_walkers(&mut self) {
        let bounds = self.play_bounds();
        let mut blasts = Vec::new();
        let walkers = std::mem::take(&mut self.walkers);
        for mut walker in walkers {
            if walker.advance(&self.world, self.wind, self.settings.fall_damage, bounds) {
                blasts.push((walker.body.center(), walker.owner));
            } else {
                self.walkers.push(walker);
            }
        }
        let spec = WeaponKind::Clone.spec();
        for (at, owner) in blasts {
            self.explode_at(at, spec.radius, spec.damage, spec.knockback, Some(owner));
        }
    }

    pub(crate) fn hurt_walkers(
        &mut self,
        at: IVec2,
        radius: i32,
        damage: i32,
        knockback: Fx,
        by: Option<u8>,
    ) {
        for walker in &mut self.walkers {
            let body = std::slice::from_mut(&mut walker.body);
            damage_units(body, at, radius, damage, knockback, by);
        }
    }

    pub(crate) fn walker_ticks_left(&self) -> u32 {
        self.walkers
            .iter()
            .map(|walker| walker.ticks_left)
            .max()
            .unwrap_or(0)
    }
}
