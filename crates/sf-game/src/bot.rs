use crate::game::{Game, Phase, aim_direction, launch_projectile};
use crate::input::{Buttons, Command, TickInput};
use crate::projectile::{ProjectileStep, step_projectile};
use crate::tuning::{AIM_MAX_DEGREES, AIM_MIN_DEGREES, AIRSTRIKE_MISSILES, AIRSTRIKE_SPACING};
use crate::unit::{Facing, Unit};
use crate::weapon::{Aiming, Behavior, WeaponKind};
use crate::{damage_units, fist_targets, rifle_ray};
use serde::{Deserialize, Serialize};
use sf_core::{IVec2, Rng};

pub const AIM_STEP: i32 = 5;
pub const POWER_STEPS: [u32; 8] = [15, 25, 35, 45, 55, 65, 75, 90];
pub const MAX_SIM_TICKS: u32 = 240;
pub const PLAN_TICK_BUDGET: u32 = 60_000;
pub const SELF_DAMAGE_WEIGHT: i32 = 2;
pub const KILL_BONUS: i32 = 50;
pub const FACILE_TOP: usize = 6;
pub const FACILE_AIM_NOISE: i32 = 10;
pub const MOYEN_TOP: usize = 3;
pub const THINK_DELAY_TICKS: u32 = 30;
pub const RETREAT_STEPS: u32 = 40;

const PLAN_AIM_MIN: i32 = -30;
const PLAN_AIM_MAX: i32 = 80;
const PLANNED_FUSE_SECONDS: u8 = 3;
const FACINGS: [Facing; 2] = [Facing::Right, Facing::Left];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BotLevel {
    Facile,
    Moyen,
    Difficile,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ShotPlan {
    pub weapon: WeaponKind,
    pub facing: Facing,
    pub aim_degrees: i32,
    pub power_ticks: u32,
    pub fuse_seconds: u8,
    pub target: Option<IVec2>,
    pub score: i32,
}

pub struct Bot {
    pub player: u8,
    pub level: BotLevel,
    rng: Rng,
    simulated_ticks: u32,
    turn: TurnState,
}

#[derive(Default)]
struct TurnState {
    number: u32,
    action_ticks: u32,
    retreat_ticks: u32,
    planned: bool,
    plan: Option<ShotPlan>,
    selected: bool,
    fused: bool,
    targeted: bool,
    fire_step: u32,
}

fn command_input(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn buttons_input(buttons: Buttons) -> TickInput {
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

fn facing_button(facing: Facing) -> Buttons {
    match facing {
        Facing::Left => Buttons::LEFT,
        Facing::Right => Buttons::RIGHT,
    }
}

pub fn simulated_ticks_last_plan(bot: &Bot) -> u32 {
    bot.simulated_ticks
}

struct Planner<'a> {
    game: &'a Game,
    shooter: &'a Unit,
    simulated_ticks: u32,
    candidates: Vec<ShotPlan>,
}

impl Bot {
    pub fn new(player: u8, level: BotLevel, seed: u64) -> Bot {
        Bot {
            player,
            level,
            rng: Rng::new(seed),
            simulated_ticks: 0,
            turn: TurnState::default(),
        }
    }

    pub fn input(&mut self, game: &Game) -> TickInput {
        if game.active_player() != Some(self.player) {
            return TickInput::default();
        }
        if self.turn.number != game.turns_played() {
            self.turn = TurnState {
                number: game.turns_played(),
                ..TurnState::default()
            };
        }
        match game.phase() {
            Phase::Action => self.act(game),
            Phase::Retreat => self.retreat(game),
            _ => TickInput::default(),
        }
    }

    fn act(&mut self, game: &Game) -> TickInput {
        self.turn.action_ticks += 1;
        if self.turn.action_ticks <= THINK_DELAY_TICKS {
            return TickInput::default();
        }
        if !self.turn.planned {
            self.turn.planned = true;
            self.turn.plan = self.plan_turn(game);
        }
        let Some(plan) = self.turn.plan else {
            return command_input(Command::SkipTurn);
        };
        let Some(unit) = game
            .active_unit()
            .and_then(|id| game.units().iter().find(|unit| unit.id == id))
        else {
            return TickInput::default();
        };
        if !self.turn.selected {
            self.turn.selected = true;
            return command_input(Command::SelectWeapon(plan.weapon));
        }
        if plan.weapon.spec().uses_fuse && !self.turn.fused {
            self.turn.fused = true;
            return command_input(Command::SetFuse(plan.fuse_seconds));
        }
        if let Some(target) = plan.target
            && !self.turn.targeted
        {
            self.turn.targeted = true;
            return command_input(Command::SetTarget(target));
        }
        if unit.facing != plan.facing {
            return buttons_input(facing_button(plan.facing));
        }
        if unit.aim_degrees < plan.aim_degrees {
            return buttons_input(Buttons::UP);
        }
        if unit.aim_degrees > plan.aim_degrees {
            return buttons_input(Buttons::DOWN);
        }
        self.fire(&plan)
    }

    fn fire(&mut self, plan: &ShotPlan) -> TickInput {
        let step = self.turn.fire_step;
        self.turn.fire_step += 1;
        let spec = plan.weapon.spec();
        if spec.aiming == Aiming::AngleAndPower {
            return if step < plan.power_ticks {
                buttons_input(Buttons::FIRE)
            } else {
                TickInput::default()
            };
        }
        let last_step = 2 * u32::from(spec.shots).saturating_sub(1);
        if step > last_step + 1 {
            return command_input(Command::SkipTurn);
        }
        if step <= last_step && step.is_multiple_of(2) {
            buttons_input(Buttons::FIRE)
        } else {
            TickInput::default()
        }
    }

    fn retreat(&mut self, game: &Game) -> TickInput {
        self.turn.retreat_ticks += 1;
        if self.turn.retreat_ticks > RETREAT_STEPS {
            return TickInput::default();
        }
        let Some(unit) = game
            .active_unit()
            .and_then(|id| game.units().iter().find(|unit| unit.id == id))
        else {
            return TickInput::default();
        };
        let nearest = game
            .units()
            .iter()
            .filter(|other| other.alive && other.player != self.player)
            .min_by_key(|other| (other.center().x - unit.center().x).abs());
        let facing = match nearest {
            Some(enemy) if enemy.center().x > unit.center().x => Facing::Left,
            _ => Facing::Right,
        };
        buttons_input(facing_button(facing))
    }

    pub fn plan_turn(&mut self, game: &Game) -> Option<ShotPlan> {
        self.simulated_ticks = 0;
        let active = game.active_unit()?;
        let shooter = game.units().iter().find(|unit| unit.id == active)?;
        let mut planner = Planner {
            game,
            shooter,
            simulated_ticks: 0,
            candidates: Vec::new(),
        };
        planner.collect();
        self.simulated_ticks = planner.simulated_ticks;
        let mut candidates = planner.candidates;
        candidates.sort_by_key(|plan| std::cmp::Reverse(plan.score));
        self.choose(&candidates)
    }

    fn choose(&mut self, candidates: &[ShotPlan]) -> Option<ShotPlan> {
        if candidates.is_empty() {
            return None;
        }
        match self.level {
            BotLevel::Difficile => Some(candidates[0]),
            BotLevel::Moyen => Some(candidates[self.pick(candidates.len().min(MOYEN_TOP))]),
            BotLevel::Facile => {
                let mut plan = candidates[self.pick(candidates.len().min(FACILE_TOP))];
                let noise = self.rng.range_i32(-FACILE_AIM_NOISE, FACILE_AIM_NOISE);
                plan.aim_degrees =
                    (plan.aim_degrees + noise).clamp(AIM_MIN_DEGREES, AIM_MAX_DEGREES);
                Some(plan)
            }
        }
    }

    fn pick(&mut self, count: usize) -> usize {
        self.rng.range_i32(0, count as i32 - 1) as usize
    }
}

impl Planner<'_> {
    fn collect(&mut self) {
        let player = self.shooter.player;
        for weapon in WeaponKind::ALL {
            if self.game.ammo(player, weapon) == 0 {
                continue;
            }
            match weapon.behavior() {
                Behavior::Explosive | Behavior::Bouncing => self.plan_power_weapon(weapon),
                Behavior::Hitscan => self.plan_rifle(weapon),
                Behavior::Melee => self.plan_fist(weapon),
                Behavior::Airstrike => self.plan_airstrike(weapon),
                _ => {}
            }
        }
    }

    fn budget_left(&self) -> bool {
        self.simulated_ticks < PLAN_TICK_BUDGET
    }

    fn aimed(&self, facing: Facing, aim_degrees: i32) -> Unit {
        let mut unit = self.shooter.clone();
        unit.facing = facing;
        unit.aim_degrees = aim_degrees;
        unit
    }

    fn plan_power_weapon(&mut self, weapon: WeaponKind) {
        for facing in FACINGS {
            for aim_degrees in (PLAN_AIM_MIN..=PLAN_AIM_MAX).step_by(AIM_STEP as usize) {
                let unit = self.aimed(facing, aim_degrees);
                for power_ticks in POWER_STEPS {
                    if !self.budget_left() {
                        return;
                    }
                    let Some(impact) = self.fly(&unit, weapon, power_ticks) else {
                        continue;
                    };
                    let score = self.explosion_score(weapon, &[impact]);
                    self.keep(ShotPlan {
                        weapon,
                        facing,
                        aim_degrees,
                        power_ticks,
                        fuse_seconds: PLANNED_FUSE_SECONDS,
                        target: None,
                        score,
                    });
                }
            }
        }
    }

    fn fly(&mut self, unit: &Unit, weapon: WeaponKind, power_ticks: u32) -> Option<IVec2> {
        let mut projectile = launch_projectile(unit, weapon, power_ticks, PLANNED_FUSE_SECONDS);
        for _ in 0..MAX_SIM_TICKS {
            self.simulated_ticks += 1;
            match step_projectile(
                &mut projectile,
                self.game.world(),
                self.game.units(),
                self.game.wind(),
            ) {
                ProjectileStep::Flying => {}
                ProjectileStep::Impact(at) => return Some(at),
                ProjectileStep::Lost => return None,
            }
        }
        None
    }

    fn plan_rifle(&mut self, weapon: WeaponKind) {
        let from = self.shooter.center();
        for facing in FACINGS {
            for aim_degrees in (PLAN_AIM_MIN..=PLAN_AIM_MAX).step_by(AIM_STEP as usize) {
                let unit = self.aimed(facing, aim_degrees);
                let hit = rifle_ray(
                    self.game.world(),
                    self.game.units(),
                    unit.id,
                    from,
                    aim_direction(&unit),
                );
                let Some(at) = hit else {
                    continue;
                };
                let score = self.explosion_score(weapon, &[at]);
                self.keep(ShotPlan {
                    weapon,
                    facing,
                    aim_degrees,
                    power_ticks: 0,
                    fuse_seconds: PLANNED_FUSE_SECONDS,
                    target: None,
                    score,
                });
            }
        }
    }

    fn plan_fist(&mut self, weapon: WeaponKind) {
        let damage = weapon.spec().damage;
        for facing in FACINGS {
            let puncher = self.aimed(facing, self.shooter.aim_degrees);
            let mut units = self.game.units().to_vec();
            for index in fist_targets(&units, &puncher) {
                units[index].apply_damage(damage);
            }
            let score = self.score_against(&units);
            self.keep(ShotPlan {
                weapon,
                facing,
                aim_degrees: self.shooter.aim_degrees,
                power_ticks: 0,
                fuse_seconds: PLANNED_FUSE_SECONDS,
                target: None,
                score,
            });
        }
    }

    fn plan_airstrike(&mut self, weapon: WeaponKind) {
        let player = self.shooter.player;
        let targets: Vec<IVec2> = self
            .game
            .units()
            .iter()
            .filter(|unit| unit.alive && unit.player != player)
            .map(Unit::center)
            .collect();
        for target in targets {
            let impacts = self.missile_impacts(target.x);
            let score = self.explosion_score(weapon, &impacts);
            self.keep(ShotPlan {
                weapon,
                facing: self.shooter.facing,
                aim_degrees: self.shooter.aim_degrees,
                power_ticks: 0,
                fuse_seconds: PLANNED_FUSE_SECONDS,
                target: Some(target),
                score,
            });
        }
    }

    fn missile_impacts(&self, center_x: i32) -> Vec<IVec2> {
        let world = self.game.world();
        (0..AIRSTRIKE_MISSILES)
            .filter_map(|missile| {
                let x = center_x + (missile - AIRSTRIKE_MISSILES / 2) * AIRSTRIKE_SPACING;
                (0..world.height())
                    .find(|&y| {
                        world.is_blocking(x, y)
                            || self
                                .game
                                .units()
                                .iter()
                                .any(|unit| unit.alive && unit.rect().contains(x, y))
                    })
                    .map(|y| IVec2 { x, y })
            })
            .collect()
    }

    fn explosion_score(&self, weapon: WeaponKind, impacts: &[IVec2]) -> i32 {
        let spec = weapon.spec();
        let mut units = self.game.units().to_vec();
        for &at in impacts {
            damage_units(&mut units, at, spec.radius, spec.damage, spec.knockback);
        }
        self.score_against(&units)
    }

    fn score_against(&self, after: &[Unit]) -> i32 {
        let player = self.shooter.player;
        let mut score = 0;
        for (before, after) in self.game.units().iter().zip(after) {
            let dealt = before.hp - after.hp;
            let killed = before.alive && !after.alive;
            if before.player == player {
                score -= SELF_DAMAGE_WEIGHT * dealt;
                if killed {
                    score -= KILL_BONUS * SELF_DAMAGE_WEIGHT;
                }
            } else {
                score += dealt;
                if killed {
                    score += KILL_BONUS;
                }
            }
        }
        score
    }

    fn keep(&mut self, plan: ShotPlan) {
        if plan.score > 0 {
            self.candidates.push(plan);
        }
    }
}
