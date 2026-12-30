use crate::arsenal::{fist_targets, girder_cells, rifle_ray};
use crate::bot::{MAX_SIM_TICKS, ShotPlan};
use crate::bot_memory::{BASE_PRIORITY, TRACKED_PLAYERS};
use crate::bot_pilot::Weights;
use crate::bot_planner::{OWN_SAFE_MARGIN, Planner, damage_score};
use crate::bot_terrain::{Environment, Walk, distance};
use crate::bot_weapons::{Blast, WALL_COVER_SCORE};
use crate::explosion::damage_units;
use crate::game::{
    Game, aim_direction, banana_pieces, burst_directions, homing_of, launch_projectile,
};
use crate::path::line_walk;
use crate::projectile::Projectile;
use crate::tuning::{EXPLOSION_FALLOFF_MARGIN, GIRDER_LENGTH, GIRDER_RANGE, SHEEP_TICKS};
use crate::unit::{Facing, LIQUID_CELLS_TO_SWIM, Motion, Unit, UnitControl, step_unit_within};
use crate::walker::{Walker, WalkerKind};
use crate::weapon::WeaponKind;
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

pub const BANANA_PLAN_REACH: i32 = 90;
pub const BLESSED_THRIFT: i32 = 30;
pub const NAPALM_THRIFT: i32 = 15;
pub const NAPALM_OWN_MARGIN: i32 = 18;
pub const NAPALM_BURN_VALUE: i32 = 20;
pub const NAPALM_BURN_REACH: i32 = 12;
pub const BAT_HAZARD_BONUS: i32 = 40;
pub const BAT_WATER_BONUS: i32 = 25;
pub const BURST_PLAN_RANGE: i32 = 70;
pub const BRIDGE_PIT_DEPTH: i32 = 12;
pub const BRIDGE_WALK_TICKS: u32 = 180;
pub const BRIDGE_MIN_GAIN: i32 = 30;
pub const HOMING_OPEN_PENALTY: i32 = 15;

const BAT_AIMS: [i32; 6] = [-20, 0, 20, 35, 45, 60];
const BURST_AIM_OFFSETS: [i32; 3] = [0, -3, 3];
const SHELTER_AIMS: [i32; 4] = [90, 45, 0, -45];
const SHELTER_REACHES: [i32; 3] = [8, 12, 16];
const SHELTER_LIFTS: [i32; 2] = [0, 8];
const HOMING_AIMS: [i32; 4] = [80, 55, 30, 5];
const HOMING_POWERS: [u32; 2] = [45, 90];
const SHEEP_PLAN_STEP: usize = 2;
const SHEEP_MIN_TICKS: u32 = 2;

pub(crate) fn rare_thrift(weapon: WeaponKind) -> i32 {
    match weapon {
        WeaponKind::BlessedGrenade => BLESSED_THRIFT,
        WeaponKind::Napalm => NAPALM_THRIFT,
        _ => 0,
    }
}

enum Doom {
    Spared,
    Soaked,
    Lost,
}

fn doom_of(world: &World, lava_level: i32, unit: &Unit) -> Doom {
    let rect = unit.rect();
    let burnt = world.count_in_rect(rect.expand(1), |material| {
        matches!(material, Material::Lava | Material::Acid)
    }) > 0;
    let sunk = rect.max_y >= world.height() - lava_level.max(0) - 1;
    if !unit.alive || burnt || sunk {
        return Doom::Lost;
    }
    if world.count_in_rect(rect, |material| material == Material::Water) >= LIQUID_CELLS_TO_SWIM {
        return Doom::Soaked;
    }
    Doom::Spared
}

fn sheep_of(game: &Game) -> Option<&Walker> {
    game.walkers()
        .iter()
        .find(|walker| walker.kind == WalkerKind::Sheep && game.active_unit() == Some(walker.owner))
}

fn near_own_unit(units: &[Unit], player: u8, spare: Option<u8>, at: IVec2) -> bool {
    let reach = WeaponKind::Sheep.spec().radius + OWN_SAFE_MARGIN;
    units.iter().any(|unit| {
        unit.alive
            && unit.player == player
            && Some(unit.id) != spare
            && distance(unit.center(), at) <= reach
    })
}

pub(crate) fn sheep_detonation(game: &Game, weights: Weights) -> Option<u32> {
    let mut walker = sheep_of(game)?.clone();
    let player = walker.body.player;
    let mut world = game.world().clone();
    world.clear_bodies();
    let environment = Environment::new(game, &world);
    let spec = WeaponKind::Sheep.spec();
    let priorities = [BASE_PRIORITY; TRACKED_PLAYERS];
    let mut advanced = SHEEP_TICKS.saturating_sub(walker.ticks_left);
    let mut best: Option<(i32, u32)> = None;
    let mut farthest = (i32::MIN, advanced);
    loop {
        let over = walker.advance(
            environment.world,
            environment.wind,
            environment.fall_damage,
            environment.bounds,
        );
        advanced += 1;
        let at = walker.body.center();
        let gap = environment
            .units
            .iter()
            .filter(|unit| unit.alive && unit.player == player)
            .map(|unit| distance(unit.center(), at))
            .min()
            .unwrap_or(i32::MAX);
        if gap > farthest.0 {
            farthest = (gap, advanced);
        }
        if !near_own_unit(environment.units, player, Some(walker.owner), at) {
            let mut after = environment.units.to_vec();
            damage_units(
                &mut after,
                at,
                spec.radius,
                spec.damage,
                spec.knockback,
                Some(walker.owner),
            );
            for (held, before) in after.iter_mut().zip(environment.units) {
                if held.id == walker.owner {
                    *held = before.clone();
                }
            }
            let score = damage_score(environment.units, &after, player, &priorities, 0, weights);
            if score > best.map_or(0, |(top, _)| top) {
                best = Some((score, advanced));
            }
        }
        if over {
            return Some(best.map_or(farthest.1, |(_, ticks)| ticks));
        }
    }
}

pub(crate) fn sheep_call(game: &Game, at: u32) -> bool {
    let Some(walker) = sheep_of(game) else {
        return false;
    };
    let advanced = SHEEP_TICKS.saturating_sub(walker.ticks_left);
    advanced >= at.max(SHEEP_MIN_TICKS)
        && !near_own_unit(game.units(), walker.body.player, None, walker.body.center())
}

impl Planner<'_> {
    pub(crate) fn plan_worms(&mut self, weapon: WeaponKind, standing: bool) -> bool {
        match weapon {
            WeaponKind::Bat => self.plan_bat(weapon),
            WeaponKind::MachineGun => self.plan_burst(weapon),
            WeaponKind::Girder if standing => self.plan_girder(weapon),
            WeaponKind::Sheep if standing => self.plan_sheep(weapon),
            WeaponKind::HomingMissile => self.plan_homing(weapon),
            _ => true,
        }
    }

    fn plan_bat(&mut self, weapon: WeaponKind) -> bool {
        let swings: Vec<(Facing, i32)> = [Facing::Right, Facing::Left]
            .into_iter()
            .flat_map(|facing| BAT_AIMS.map(|aim| (facing, aim)))
            .collect();
        while self.can_spend(MAX_SIM_TICKS) {
            if self.paused() {
                return false;
            }
            let Some(step) = self.next_step(swings.len()) else {
                break;
            };
            let (facing, aim_degrees) = swings[step];
            if let Some(score) = self.bat_score(weapon, facing, aim_degrees) {
                let plan = self.shot(weapon, facing, aim_degrees, score);
                self.keep(plan);
            }
        }
        true
    }

    pub(crate) fn bat_score(
        &mut self,
        weapon: WeaponKind,
        facing: Facing,
        aim_degrees: i32,
    ) -> Option<i32> {
        let batter = self.aimed(facing, aim_degrees);
        let targets = fist_targets(&self.units, &batter);
        if targets.is_empty() || self.crosses_own(&targets) {
            return None;
        }
        let spec = weapon.spec();
        let launch = aim_direction(&batter).scale(spec.knockback);
        let mut units = self.units.clone();
        let mut pushed = 0;
        for index in targets {
            if units[index].shielded {
                continue;
            }
            units[index].apply_damage(spec.damage);
            let mut flying = units[index].clone();
            if !flying.alive {
                continue;
            }
            flying.knock(launch);
            pushed += self.push_bonus(flying);
        }
        Some(self.score_against(&units) + pushed)
    }

    fn push_bonus(&mut self, mut unit: Unit) -> i32 {
        for _ in 0..MAX_SIM_TICKS {
            self.simulated_ticks += 1;
            step_unit_within(
                &mut unit,
                self.env.world,
                UnitControl::default(),
                self.env.wind,
                self.env.fall_damage,
                self.env.bounds,
            );
            match doom_of(self.env.world, self.env.lava_level, &unit) {
                Doom::Lost => return BAT_HAZARD_BONUS,
                Doom::Soaked => return BAT_WATER_BONUS,
                Doom::Spared => {}
            }
            if unit.motion == Motion::Grounded {
                break;
            }
        }
        0
    }

    fn plan_burst(&mut self, weapon: WeaponKind) -> bool {
        let center = self.shooter.center();
        let marks: Vec<IVec2> = self
            .enemies()
            .map(Unit::center)
            .filter(|&at| distance(at, center) <= BURST_PLAN_RANGE)
            .filter(|&at| self.env.sight_clear(center, at))
            .collect();
        while let Some(step) = self.next_step(marks.len()) {
            let (facing, aim) = self.aim_toward(marks[step]);
            for offset in BURST_AIM_OFFSETS {
                let aim_degrees = aim + offset;
                let blasts = self.burst_blasts(facing, aim_degrees);
                let Some(score) = self.safe_score(weapon, &blasts) else {
                    continue;
                };
                let plan = self.shot(weapon, facing, aim_degrees, score);
                self.keep(plan);
            }
        }
        true
    }

    pub(crate) fn burst_blasts(&self, facing: Facing, aim_degrees: i32) -> Vec<Blast> {
        let unit = self.aimed(facing, aim_degrees);
        burst_directions(&unit)
            .filter_map(|direction| {
                rifle_ray(
                    self.env.world,
                    &self.units,
                    unit.id,
                    unit.center(),
                    direction,
                )
            })
            .map(|at| Blast::of(WeaponKind::MachineGun, at))
            .collect()
    }

    pub(crate) fn banana_blasts(&mut self, at: IVec2) -> Vec<Blast> {
        let pieces: Vec<Projectile> = banana_pieces(self.shooter.id, at).collect();
        pieces
            .into_iter()
            .filter_map(|piece| self.land(piece))
            .map(Blast::banana)
            .collect()
    }

    fn plan_girder(&mut self, weapon: WeaponKind) -> bool {
        if self.plan_shelter(weapon) {
            return true;
        }
        self.plan_bridge(weapon);
        true
    }

    fn girder_at(&self, facing: Facing, aim_degrees: i32, target: IVec2) -> Option<Vec<IVec2>> {
        girder_cells(
            self.env.world,
            &self.units,
            self.env.crates.iter().map(|supply| supply.rect()),
            &self.aimed(facing, aim_degrees),
            target,
        )
    }

    fn girder_plan(
        &self,
        weapon: WeaponKind,
        facing: Facing,
        aim_degrees: i32,
        target: IVec2,
    ) -> ShotPlan {
        let mut plan = self.shot(weapon, facing, aim_degrees, WALL_COVER_SCORE);
        plan.target = Some(target);
        plan
    }

    fn hidden(&self, from: IVec2, body: IRect, cells: &[IVec2]) -> bool {
        let head = IVec2 {
            x: self.shooter.center().x,
            y: body.min_y,
        };
        [self.shooter.center(), head].into_iter().all(|to| {
            line_walk(from, to)
                .any(|cell| self.env.world.is_blocking(cell.x, cell.y) || cells.contains(&cell))
        })
    }

    fn plan_shelter(&mut self, weapon: WeaponKind) -> bool {
        let wounded = self.shooter.hp * 100
            < self.env.unit_hp
                * self
                    .brains
                    .personalities
                    .of(self.personality)
                    .traits
                    .low_health_percent;
        if !wounded && self.shooter.hp > WeaponKind::Rocket.spec().damage {
            return false;
        }
        let center = self.shooter.center();
        let body = self.shooter.rect();
        let watchers: Vec<IVec2> = self
            .enemies()
            .map(Unit::center)
            .filter(|&at| self.env.sight_clear(at, center))
            .collect();
        let Some(&nearest) = watchers.iter().min_by_key(|&&at| distance(at, center)) else {
            return false;
        };
        let facing = if nearest.x < center.x {
            Facing::Left
        } else {
            Facing::Right
        };
        for aim_degrees in SHELTER_AIMS {
            for reach in SHELTER_REACHES {
                for lift in SHELTER_LIFTS {
                    let target = IVec2 {
                        x: center.x + facing.sign() * reach,
                        y: center.y - lift,
                    };
                    let Some(cells) = self.girder_at(facing, aim_degrees, target) else {
                        continue;
                    };
                    if !watchers.iter().all(|&from| self.hidden(from, body, &cells)) {
                        continue;
                    }
                    let plan = self.girder_plan(weapon, facing, aim_degrees, target);
                    if self.fits(&plan) {
                        self.keep(plan);
                        return true;
                    }
                }
            }
        }
        false
    }

    fn pit_edge(&self, facing: Facing) -> Option<i32> {
        let body = self.shooter.rect();
        let world = self.env.world;
        let start = match facing {
            Facing::Right => body.max_x + 1,
            Facing::Left => body.min_x - 1,
        };
        (0..GIRDER_RANGE - GIRDER_LENGTH)
            .map(|step| start + facing.sign() * step)
            .find(|&x| {
                (body.max_y + 1..=body.max_y + BRIDGE_PIT_DEPTH)
                    .all(|y| world.in_bounds(x, y) && !world.is_blocking(x, y))
            })
    }

    fn plan_bridge(&mut self, weapon: WeaponKind) {
        if !self.advancing {
            return;
        }
        let center = self.shooter.center();
        let Some(enemy) = self
            .enemies()
            .map(Unit::center)
            .min_by_key(|&at| distance(at, center))
        else {
            return;
        };
        let facing = if enemy.x < center.x {
            Facing::Left
        } else {
            Facing::Right
        };
        let Some(edge) = self.pit_edge(facing) else {
            return;
        };
        let target = IVec2 {
            x: edge + facing.sign() * (GIRDER_LENGTH / 2 - 1),
            y: self.shooter.rect().max_y + 3,
        };
        let Some(cells) = self.girder_at(facing, 0, target) else {
            return;
        };
        let mut bridged = self.env.world.clone();
        for cell in &cells {
            bridged.place(cell.x, cell.y, Material::Rock);
        }
        let walk = Walk {
            facing,
            ticks: BRIDGE_WALK_TICKS,
            jump: true,
        };
        let without = self.env.simulate(&self.shooter, walk);
        let with = Environment {
            world: &bridged,
            ..*self.env
        }
        .simulate(&self.shooter, walk);
        self.simulated_ticks += (without.buttons.len() + with.buttons.len()) as u32;
        let before = if without.safe {
            distance(without.unit.center(), enemy)
        } else {
            distance(center, enemy)
        };
        if with.safe && before - distance(with.unit.center(), enemy) >= BRIDGE_MIN_GAIN {
            let plan = self.girder_plan(weapon, facing, 0, target);
            self.keep(plan);
        }
    }

    pub(crate) fn best_sheep(&mut self, facing: Facing) -> (Option<(i32, IVec2)>, IVec2) {
        let weapon = WeaponKind::Sheep;
        let reach = weapon.spec().radius + EXPLOSION_FALLOFF_MARGIN;
        let path = self.walker_path(facing, WalkerKind::Sheep, SHEEP_TICKS);
        let end = path
            .last()
            .copied()
            .unwrap_or_else(|| self.shooter.center());
        let mut best: Option<(i32, IVec2)> = None;
        for &at in path.iter().skip(1).step_by(SHEEP_PLAN_STEP) {
            if self
                .enemies()
                .all(|enemy| distance(enemy.center(), at) >= reach)
            {
                continue;
            }
            let Some(score) = self.safe_score(weapon, &[Blast::of(weapon, at)]) else {
                continue;
            };
            if best.is_none_or(|(top, _)| score > top) {
                best = Some((score, at));
            }
        }
        (best, end)
    }

    fn plan_sheep(&mut self, weapon: WeaponKind) -> bool {
        let facings = [Facing::Right, Facing::Left];
        while self.can_spend(SHEEP_TICKS) {
            if self.paused() {
                return false;
            }
            let Some(step) = self.next_step(facings.len()) else {
                break;
            };
            let facing = facings[step];
            if let (Some((score, _)), _) = self.best_sheep(facing) {
                let plan = self.shot(weapon, facing, self.shooter.aim_degrees, score);
                self.keep(plan);
            }
        }
        true
    }

    pub(crate) fn guided_impact(&mut self, plan: &ShotPlan) -> Option<IVec2> {
        let unit = self.aimed(plan.facing, plan.aim_degrees);
        let mut missile =
            launch_projectile(&unit, plan.weapon, plan.power_ticks, plan.fuse_seconds);
        missile.homing = homing_of(plan.weapon, plan.target);
        self.land(missile)
    }

    fn plan_homing(&mut self, weapon: WeaponKind) -> bool {
        let center = self.shooter.center();
        let mut throws = Vec::new();
        for target in self.enemies().map(Unit::center) {
            let facing = if target.x < center.x {
                Facing::Left
            } else {
                Facing::Right
            };
            for aim in HOMING_AIMS {
                throws.extend(HOMING_POWERS.map(|power| (facing, aim, power, target)));
            }
        }
        while self.can_fly(weapon) {
            if self.paused() {
                return false;
            }
            let Some(step) = self.next_step(throws.len()) else {
                break;
            };
            let (facing, aim_degrees, power_ticks, target) = throws[step];
            let mut plan = self.shot(weapon, facing, aim_degrees, 0);
            plan.power_ticks = power_ticks;
            plan.target = Some(target);
            let Some(impact) = self.guided_impact(&plan) else {
                continue;
            };
            let Some(score) = self.safe_score(weapon, &[Blast::of(weapon, impact)]) else {
                continue;
            };
            plan.score = if score < self.tuning().kill_bonus && self.env.sight_clear(center, target)
            {
                score - HOMING_OPEN_PENALTY
            } else {
                score
            };
            self.keep(plan);
        }
        true
    }
}
