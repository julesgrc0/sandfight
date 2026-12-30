use crate::event::GameEvent;
use crate::explosion::damage_units;
use crate::game::{Game, Phase};
use crate::settings::GameSettings;
use crate::tuning::{
    CLONE_MAX_TICKS, CLONE_MIN_TICKS, CLONE_STUCK_TICKS, POWER_TICKS, SHEEP_STUCK_TICKS,
    SHEEP_TICKS,
};
use crate::unit::{Facing, LIQUID_CELLS_TO_SWIM, Motion, Unit, UnitControl, step_unit_within};
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, IVec2};
use sf_sim::{Material, World};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walker {
    pub owner: u8,
    pub body: Unit,
    pub ticks_left: u32,
    pub stuck: u32,
    pub kind: WalkerKind,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WalkerKind {
    Clone,
    Sheep,
}

impl WalkerKind {
    pub(crate) fn max_ticks(self) -> u32 {
        match self {
            WalkerKind::Clone => CLONE_MAX_TICKS,
            WalkerKind::Sheep => SHEEP_TICKS,
        }
    }

    fn jumps_after(self) -> u32 {
        match self {
            WalkerKind::Clone => CLONE_STUCK_TICKS,
            WalkerKind::Sheep => SHEEP_STUCK_TICKS,
        }
    }

    pub(crate) fn weapon(self) -> WeaponKind {
        match self {
            WalkerKind::Clone => WeaponKind::Clone,
            WalkerKind::Sheep => WeaponKind::Sheep,
        }
    }
}

pub fn clone_ticks(power: u32) -> u32 {
    CLONE_MIN_TICKS + power.min(POWER_TICKS) * (CLONE_MAX_TICKS - CLONE_MIN_TICKS) / POWER_TICKS
}

pub(crate) fn walker_of(shooter: &Unit, unit_hp: i32, kind: WalkerKind, ticks: u32) -> Walker {
    let mut body = Unit::new(shooter.id, shooter.player, IVec2::default(), unit_hp);
    body.pos = shooter.pos;
    body.facing = shooter.facing;
    body.motion = Motion::Airborne;
    Walker {
        owner: shooter.id,
        body,
        ticks_left: ticks,
        stuck: 0,
        kind,
    }
}

fn swallowed(world: &World, body: &Unit) -> bool {
    let rect = body.rect();
    let water = world.count_in_rect(rect, |material| material == Material::Water);
    water >= LIQUID_CELLS_TO_SWIM
        || world.count_in_rect(rect.expand(1), |material| {
            matches!(material, Material::Lava | Material::Acid)
        }) > 0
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
            jump: self.stuck >= self.kind.jumps_after(),
            backflip: false,
            steered: true,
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
        self.ticks_left == 0
            || !self.body.alive
            || (self.kind == WalkerKind::Sheep && swallowed(world, &self.body))
    }
}

impl Game {
    pub fn walkers(&self) -> &[Walker] {
        &self.walkers
    }

    pub(crate) fn spawn_walker(&mut self, index: usize, kind: WalkerKind) {
        let ticks = match kind {
            WalkerKind::Clone => clone_ticks(self.power),
            WalkerKind::Sheep => kind.max_ticks(),
        };
        let walker = walker_of(&self.units[index], self.settings.unit_hp, kind, ticks);
        let unit = walker.owner;
        self.walkers.push(walker);
        self.events.push(match kind {
            WalkerKind::Clone => GameEvent::CloneSpawned { unit },
            WalkerKind::Sheep => GameEvent::SheepReleased { unit },
        });
    }

    pub fn detonable_sheep(&self) -> bool {
        self.phase == Phase::Retreat && self.sheep_of_active_unit().is_some()
    }

    pub(crate) fn sheep_of_active_unit(&self) -> Option<usize> {
        self.walkers.iter().position(|walker| {
            walker.kind == WalkerKind::Sheep && self.active_unit == Some(walker.owner)
        })
    }

    pub(crate) fn detonate_sheep(&mut self) {
        if let Some(index) = self.sheep_of_active_unit() {
            let walker = self.walkers.remove(index);
            self.explode_walker(&walker);
            self.shorten_retreat();
        }
    }

    fn shorten_retreat(&mut self) {
        if self.phase == Phase::Retreat && self.sheep_of_active_unit().is_none() {
            let usual = GameSettings::ticks(self.settings.retreat_seconds);
            self.phase_limit = self.phase_limit.min(usual.max(self.phase_elapsed));
        }
    }

    fn explode_walker(&mut self, walker: &Walker) {
        let spec = walker.kind.weapon().spec();
        self.explode_at(
            walker.body.center(),
            spec.radius,
            spec.damage,
            spec.knockback,
            Some(walker.owner),
        );
    }

    pub(crate) fn step_walkers(&mut self) {
        let bounds = self.play_bounds();
        let mut blasts = Vec::new();
        let walkers = std::mem::take(&mut self.walkers);
        for mut walker in walkers {
            if walker.advance(&self.world, self.wind, self.settings.fall_damage, bounds) {
                blasts.push(walker);
            } else {
                self.walkers.push(walker);
            }
        }
        for walker in blasts {
            self.explode_walker(&walker);
            if walker.kind == WalkerKind::Sheep {
                self.shorten_retreat();
            }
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
