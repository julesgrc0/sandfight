use crate::event::GameEvent;
use crate::explosion::damage_units;
use crate::game::Game;
use crate::tuning::{CLONE_MAX_TICKS, CLONE_MIN_TICKS, CLONE_STUCK_TICKS, POWER_TICKS};
use crate::unit::{Facing, Motion, Unit, UnitControl, step_unit_within};
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, IVec2};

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

impl Game {
    pub fn walkers(&self) -> &[Walker] {
        &self.walkers
    }

    pub(crate) fn spawn_walker(&mut self, index: usize) {
        let shooter = &self.units[index];
        let mut body = Unit::new(
            shooter.id,
            shooter.player,
            IVec2::default(),
            self.settings.unit_hp,
        );
        body.pos = shooter.pos;
        body.facing = shooter.facing;
        body.motion = Motion::Airborne;
        let owner = shooter.id;
        self.walkers.push(Walker {
            owner,
            body,
            ticks_left: clone_ticks(self.power),
            stuck: 0,
        });
        self.events.push(GameEvent::CloneSpawned { unit: owner });
    }

    pub(crate) fn step_walkers(&mut self) {
        let bounds = self.play_bounds();
        let mut blasts = Vec::new();
        let walkers = std::mem::take(&mut self.walkers);
        for mut walker in walkers {
            let facing = walker.body.facing;
            let control = UnitControl {
                left: facing == Facing::Left,
                right: facing == Facing::Right,
                jump: walker.stuck >= CLONE_STUCK_TICKS,
                backflip: false,
            };
            let before = walker.body.pos;
            let step = step_unit_within(
                &mut walker.body,
                &self.world,
                control,
                self.wind,
                self.settings.fall_damage,
                bounds,
            );
            walker.stuck = if !step.jumped && walker.body.pos == before {
                walker.stuck + 1
            } else {
                0
            };
            walker.body.facing = facing;
            walker.ticks_left = walker.ticks_left.saturating_sub(1);
            if walker.ticks_left == 0 || !walker.body.alive {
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
