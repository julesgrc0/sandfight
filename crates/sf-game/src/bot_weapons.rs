use crate::arsenal::{wall_cells, wall_line, xray_end, xray_targets};
use crate::bot::ShotPlan;
use crate::bot_planner::Planner;
use crate::bot_terrain::distance;
use crate::bot_worms::{BANANA_PLAN_REACH, rare_thrift};
use crate::game::{aim_direction, shards};
use crate::projectile::{ProjectileStep, step_projectile_past};
use crate::tuning::{
    AIM_MAX_DEGREES, AIM_MIN_DEGREES, BANANA_PIECE_DAMAGE, BANANA_PIECE_KNOCKBACK,
    BANANA_PIECE_RADIUS, BOMBER_HEIGHT, CLONE_MAX_TICKS, EXPLOSION_FALLOFF_MARGIN, POWER_TICKS,
    SHARD_DAMAGE, SHARD_KNOCKBACK, SHARD_RADIUS, cargo_top,
};
use crate::unit::{Facing, Unit};
use crate::walker::{WalkerKind, clone_ticks, walker_of};
use crate::weapon::WeaponKind;
use sf_core::{Fx, IVec2};

pub const SHARD_PLAN_REACH: i32 = 60;
pub const SHARD_SIM_RESERVE: u32 = 400;
pub const XRAY_AIM_SPREAD: i32 = 2;
pub const ATOMIC_COLUMN_OFFSETS: [i32; 5] = [0, -12, 12, -24, 24];
pub const ATOMIC_THRIFT: i32 = 25;
pub const XRAY_THRIFT: i32 = 34;
pub const AIRSTRIKE_THRIFT: i32 = 8;
pub const SAND_PAYLOAD_VALUE: i32 = 8;
pub const SAND_PAYLOAD_REACH: i32 = 6;
pub const WATER_PAYLOAD_VALUE: i32 = 5;
pub const SOFT_PAYLOAD_MARGIN: i32 = 6;
pub const WALL_AIM_DEGREES: i32 = 60;
pub const WALL_MIN_ENEMY_GAP: i32 = 16;
pub const WALL_MIN_CELLS: usize = 12;
pub const WALL_PLAN_SCORE: i32 = 4;
pub const WALL_COVER_SCORE: i32 = 14;
pub const SCARCE_AMMO_VALUE: i32 = 40;

pub(crate) fn vehicle_rival_score(score: i32, ammo: i8, lethal: i32) -> i32 {
    if ammo < 0 || score >= lethal {
        score
    } else {
        (score - SCARCE_AMMO_VALUE / i32::from(ammo.max(1))).max(0)
    }
}

pub(crate) fn thrift(weapon: WeaponKind) -> i32 {
    match weapon {
        WeaponKind::AtomicBomb => ATOMIC_THRIFT,
        WeaponKind::XRay => XRAY_THRIFT,
        WeaponKind::Airstrike => AIRSTRIKE_THRIFT,
        _ => rare_thrift(weapon),
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Blast {
    pub at: IVec2,
    pub radius: i32,
    pub damage: i32,
    pub knockback: Fx,
}

impl Blast {
    pub fn of(weapon: WeaponKind, at: IVec2) -> Blast {
        let spec = weapon.spec();
        Blast {
            at,
            radius: spec.radius,
            damage: spec.damage,
            knockback: spec.knockback,
        }
    }

    pub fn banana(at: IVec2) -> Blast {
        Blast {
            at,
            radius: BANANA_PIECE_RADIUS,
            damage: BANANA_PIECE_DAMAGE,
            knockback: BANANA_PIECE_KNOCKBACK,
        }
    }

    pub fn shard(at: IVec2) -> Blast {
        Blast {
            at,
            radius: SHARD_RADIUS,
            damage: SHARD_DAMAGE,
            knockback: SHARD_KNOCKBACK,
        }
    }
}

impl Planner<'_> {
    pub(crate) fn shard_blasts(&mut self, at: IVec2) -> Vec<Blast> {
        let mut blasts = Vec::new();
        for mut shard in shards(self.shooter.id, at) {
            loop {
                self.simulated_ticks += 1;
                match step_projectile_past(
                    &mut shard,
                    self.env.world,
                    &self.units,
                    self.env.buildings,
                    self.wind,
                ) {
                    ProjectileStep::Flying => {}
                    ProjectileStep::Impact(hit) => {
                        blasts.push(Blast::shard(hit));
                        break;
                    }
                    ProjectileStep::Lost => break,
                }
            }
        }
        blasts
    }

    pub(crate) fn blasts_from(
        &mut self,
        weapon: WeaponKind,
        impact: IVec2,
        shards_matter: impl Fn(&Unit) -> bool,
    ) -> Vec<Blast> {
        let mut blasts = vec![Blast::of(weapon, impact)];
        let reach = match weapon {
            WeaponKind::FragGrenade => SHARD_PLAN_REACH,
            WeaponKind::Banana => BANANA_PLAN_REACH,
            _ => return blasts,
        };
        let scatters = self.units.iter().any(|unit| {
            unit.alive && shards_matter(unit) && distance(unit.center(), impact) <= reach
        });
        if !scatters {
            return blasts;
        }
        if weapon == WeaponKind::Banana {
            blasts.extend(self.banana_blasts(impact));
        } else {
            blasts.extend(self.shard_blasts(impact));
        }
        blasts
    }

    pub(crate) fn aim_toward(&self, target: IVec2) -> (Facing, i32) {
        let center = self.shooter.center();
        let (dx, dy) = (target.x - center.x, target.y - center.y);
        let mut best = (self.shooter.facing, self.shooter.aim_degrees);
        let mut closest: Option<Fx> = None;
        for facing in [Facing::Right, Facing::Left] {
            for aim_degrees in AIM_MIN_DEGREES..=AIM_MAX_DEGREES {
                let dir = aim_direction(&self.aimed(facing, aim_degrees));
                if dir.x * dx + dir.y * dy <= Fx::ZERO {
                    continue;
                }
                let cross = (dir.x * dy - dir.y * dx).abs();
                if closest.is_none_or(|held| cross < held) {
                    closest = Some(cross);
                    best = (facing, aim_degrees);
                }
            }
        }
        best
    }

    pub(crate) fn beam_targets(&self, facing: Facing, aim_degrees: i32) -> Vec<usize> {
        let unit = self.aimed(facing, aim_degrees);
        let from = unit.center();
        let to = xray_end(self.env.world, from, aim_direction(&unit));
        xray_targets(&self.units, unit.id, from, to)
    }

    pub(crate) fn crosses_own(&self, targets: &[usize]) -> bool {
        targets
            .iter()
            .any(|&index| self.units[index].player == self.shooter.player)
    }

    pub(crate) fn plan_xray(&mut self, weapon: WeaponKind) -> bool {
        let marks: Vec<IVec2> = self.enemies().map(Unit::center).collect();
        while let Some(step) = self.next_step(marks.len()) {
            let (facing, aim) = self.aim_toward(marks[step]);
            let mut best: Option<ShotPlan> = None;
            let spread = (1..=XRAY_AIM_SPREAD).flat_map(|step| [-step, step]);
            for offset in std::iter::once(0).chain(spread) {
                let aim_degrees = (aim + offset).clamp(AIM_MIN_DEGREES, AIM_MAX_DEGREES);
                let targets = self.beam_targets(facing, aim_degrees);
                if targets.is_empty() || self.crosses_own(&targets) {
                    continue;
                }
                let mut units = self.units.clone();
                for index in targets {
                    units[index].apply_damage(weapon.spec().damage);
                }
                let score = self.score_against(&units);
                let plan = self.shot(weapon, facing, aim_degrees, score);
                self.prefer(&mut best, plan);
            }
            if let Some(plan) = best {
                self.keep(plan);
            }
        }
        true
    }

    fn prefer(&self, best: &mut Option<ShotPlan>, plan: ShotPlan) {
        if self.fits(&plan) && best.is_none_or(|held| plan.score > held.score) {
            *best = Some(plan);
        }
    }

    pub(crate) fn column_impact(&self, x: i32, from_y: i32) -> Option<IVec2> {
        let world = self.env.world;
        (from_y.max(0)..world.height())
            .find(|&y| {
                world.is_blocking(x, y)
                    || self
                        .units
                        .iter()
                        .any(|unit| unit.alive && unit.rect().contains(x, y))
            })
            .map(|y| IVec2 { x, y })
    }

    pub(crate) fn atomic_impact(&self, x: i32) -> Option<IVec2> {
        self.column_impact(x, cargo_top(self.env.world.height()) + BOMBER_HEIGHT)
    }

    pub(crate) fn plan_atomic(&mut self, weapon: WeaponKind) -> bool {
        let (first, last) = self.env.bounds;
        let marks: Vec<i32> = self.enemies().map(|enemy| enemy.center().x).collect();
        while let Some(step) = self.next_step(marks.len()) {
            let mark = marks[step];
            let mut best: Option<ShotPlan> = None;
            for offset in ATOMIC_COLUMN_OFFSETS {
                let x = mark + offset;
                if !(first..=last).contains(&x) {
                    continue;
                }
                let Some(impact) = self.atomic_impact(x) else {
                    continue;
                };
                let Some(score) = self.safe_score(weapon, &[Blast::of(weapon, impact)]) else {
                    continue;
                };
                let mut plan =
                    self.shot(weapon, self.shooter.facing, self.shooter.aim_degrees, score);
                plan.target = Some(IVec2 { x, y: impact.y });
                self.prefer(&mut best, plan);
            }
            if let Some(plan) = best {
                self.keep(plan);
            }
        }
        true
    }

    pub(crate) fn clone_path(&mut self, facing: Facing, ticks: u32) -> Vec<IVec2> {
        self.walker_path(facing, WalkerKind::Clone, ticks)
    }

    pub(crate) fn walker_path(
        &mut self,
        facing: Facing,
        kind: WalkerKind,
        ticks: u32,
    ) -> Vec<IVec2> {
        let mut shooter = self.shooter.clone();
        shooter.facing = facing;
        let mut walker = walker_of(&shooter, self.env.unit_hp, kind, ticks);
        let mut path = Vec::new();
        loop {
            self.simulated_ticks += 1;
            let exploded = walker.advance(
                self.env.world,
                self.wind,
                self.env.fall_damage,
                self.env.bounds,
            );
            path.push(walker.body.center());
            if exploded {
                return path;
            }
        }
    }

    pub(crate) fn plan_clone(&mut self, weapon: WeaponKind) -> bool {
        let reach = weapon.spec().radius + EXPLOSION_FALLOFF_MARGIN;
        let facings = [Facing::Right, Facing::Left];
        while self.can_spend(CLONE_MAX_TICKS) {
            if self.paused() {
                return false;
            }
            let Some(step) = self.next_step(facings.len()) else {
                break;
            };
            let facing = facings[step];
            let path = self.clone_path(facing, CLONE_MAX_TICKS);
            let mut best: Option<ShotPlan> = None;
            for power_ticks in (1..POWER_TICKS).step_by(2).chain([POWER_TICKS]) {
                let index = (clone_ticks(power_ticks) as usize).min(path.len()) - 1;
                let at = path[index];
                if self
                    .enemies()
                    .all(|enemy| distance(enemy.center(), at) >= reach)
                {
                    continue;
                }
                let Some(score) = self.safe_score(weapon, &[Blast::of(weapon, at)]) else {
                    continue;
                };
                let mut plan = self.shot(weapon, facing, self.shooter.aim_degrees, score);
                plan.power_ticks = power_ticks;
                self.prefer(&mut best, plan);
            }
            if let Some(plan) = best {
                self.keep(plan);
            }
        }
        true
    }

    pub(crate) fn plan_wall(&mut self, weapon: WeaponKind) -> bool {
        let center = self.shooter.center();
        let Some(enemy) = self
            .enemies()
            .map(Unit::center)
            .min_by_key(|&enemy| distance(enemy, center))
        else {
            return true;
        };
        if self.stagnation > 0 && self.shooter.hp >= self.env.unit_hp {
            return true;
        }
        let visible = self
            .env
            .tactics(&self.shooter)
            .is_some_and(|tactics| tactics.line_of_sight);
        if !visible || distance(enemy, center) < WALL_MIN_ENEMY_GAP {
            return true;
        }
        let facing = if enemy.x < center.x {
            Facing::Left
        } else {
            Facing::Right
        };
        let (from, to) = wall_line(&self.aimed(facing, WALL_AIM_DEGREES));
        if wall_cells(self.env.world, &self.units, from, to).len() < WALL_MIN_CELLS {
            return true;
        }
        let wounded = self.shooter.hp * 100
            < self.env.unit_hp
                * self
                    .brains
                    .personalities
                    .of(self.personality)
                    .traits
                    .low_health_percent;
        let score = if wounded {
            WALL_COVER_SCORE
        } else {
            WALL_PLAN_SCORE
        };
        let plan = self.shot(weapon, facing, WALL_AIM_DEGREES, score);
        self.keep(plan);
        true
    }
}
