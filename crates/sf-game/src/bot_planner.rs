use crate::arsenal::{fist_targets, rifle_ray, teleport_rect};
use crate::bot::{AIM_STEP, BotLevel, BotState, MAX_SIM_TICKS, ShotPlan, TurnPlan};
use crate::bot_buildings::{enemy_building_value, is_construction};
use crate::bot_grapple::Search;
use crate::bot_memory::{BASE_PRIORITY, TRACKED_PLAYERS};
use crate::bot_persona::Personality;
use crate::bot_pilot::Weights;
use crate::bot_reach::{ReachSearch, RetreatSearch, Scene};
use crate::bot_terrain::{
    DAMAGE_PENALTY, Environment, FLOOD_COMFORT_GAP, LANDING_MAX_TICKS, LAVA_SAFE_GAP, Posture,
    Reach, Retreat, Threat, Walk, distance,
};
use crate::bot_weapons::{
    Blast, SAND_PAYLOAD_REACH, SAND_PAYLOAD_VALUE, SHARD_SIM_RESERVE, SOFT_PAYLOAD_MARGIN,
    WATER_PAYLOAD_VALUE, thrift,
};
use crate::bot_worms::{NAPALM_BURN_REACH, NAPALM_BURN_VALUE, NAPALM_OWN_MARGIN, rare_thrift};
use crate::brain::{Brains, Tuning};
use crate::brain_graph::{Dial, Policy};
use crate::explosion::damage_units;
use crate::game::{Game, aim_direction, launch_projectile, launcher_salvo};
use crate::projectile::{Load, Projectile, ProjectileStep, step_projectile_past};
use crate::tuning::{
    AIRSTRIKE_MISSILES, AIRSTRIKE_SPACING, AIRSTRIKE_SPEED, CLONE_MAX_TICKS, LAUNCHER_SALVO,
    PLACE_OFFSET, airstrike_start_y,
};
use crate::unit::{Facing, Motion, Unit, UnitControl, can_turn, step_unit_within};
use crate::walker::clone_ticks;
use crate::weapon::{Aiming, Behavior, WeaponKind};
use sf_core::{Fx, FxVec2, IVec2};
use sf_sim::{Material, World};
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

pub const KEPT_PER_DESTINATION: usize = 12;
pub const DESTINATION_TOLL: u32 = 500;
pub const COMMAND_TICKS: u32 = 4;
pub const TURN_MARGIN_TICKS: u32 = 90;
pub const SWING_SPARE_TICKS: u32 = 600;
pub const LAVA_PAYLOAD_VALUE: i32 = 30;
pub const ACID_PAYLOAD_VALUE: i32 = 18;
pub const PAYLOAD_FLOW_CLEARANCE: i32 = 40;
pub const KNOCK_SIM_TICKS: u32 = 90;
pub const FORT_HEIGHT_DIVISOR: i32 = 2;
pub const TELEPORT_DANGER_THRESHOLD: i32 = 60;
pub const TELEPORT_STUCK_SCORE: i32 = 30;
pub const TELEPORT_COLUMN_STEP: usize = 12;
pub const TELEPORT_MARGIN: i32 = 12;
pub const TELEPORT_MIN_ENEMY_GAP: i32 = 12;
pub const TELEPORT_HEIGHT_DIVISOR: i32 = 2;
pub const TELEPORT_HEIGHT_CLAMP: i32 = 30;
pub const DRILL_PLAN_SCORE: i32 = 10;
pub const BUBBLE_PLAN_SCORE: i32 = 30;
pub const BUBBLE_WOUNDED_HP: i32 = 45;
pub const BUBBLE_WATCHERS: usize = 2;
pub const MINE_PLAN_SCORE: i32 = 2;
pub const MINE_NEAR_ENEMY: i32 = 24;
pub const DYNAMITE_SAFE_MARGIN: i32 = 2;
pub const OWN_SAFE_MARGIN: i32 = 2;
pub const ATOMIC_OWN_MARGIN: i32 = 22;
pub const ATOMIC_FALLOUT_COLUMNS: i32 = 60;
pub const MIN_ADVANCE: i32 = 10;
pub const STAGNATION_TURNS: u32 = 2;
pub const TUNNEL_TURNS: u32 = 4;
pub const ADVANCE_RANK_WEIGHT: i32 = 2;
pub const ADVANCE_RANK_CLAMP: i32 = 60;
pub const FLOOD_ESCAPE_GAIN: i32 = 30;
pub const FLOOD_ESCAPE_MAX_GAP: i32 = LAVA_SAFE_GAP + 24;
pub const LAST_CALL_GAP: i32 = 12;
pub const LAST_CALL_GAIN: i32 = 20;
pub const FLOOD_DESCENT_MAX: i32 = 12;
pub const MINE_TRAP_SCORE: i32 = 11;
pub const MINE_TRAP_MAX_GAP: i32 = 70;
pub const MINE_SPACING: i32 = 20;

const PLAN_AIM_MIN: i32 = -30;
const PLAN_AIM_MAX: i32 = 80;
const PLANNED_FUSE_SECONDS: u8 = 3;
const BOUNCING_MIDDLE_AIM: i32 = 40;
const FACINGS: [Facing; 2] = [Facing::Right, Facing::Left];
const PLAN_ORDER: [WeaponKind; 34] = [
    WeaponKind::Fist,
    WeaponKind::Rifle,
    WeaponKind::XRay,
    WeaponKind::Airstrike,
    WeaponKind::AtomicBomb,
    WeaponKind::Dynamite,
    WeaponKind::Mine,
    WeaponKind::RockWall,
    WeaponKind::Drill,
    WeaponKind::Teleporter,
    WeaponKind::Clone,
    WeaponKind::Rocket,
    WeaponKind::Grenade,
    WeaponKind::FragGrenade,
    WeaponKind::LavaCocktail,
    WeaponKind::AcidFlask,
    WeaponKind::SandBomb,
    WeaponKind::WaterBomb,
    WeaponKind::Grapple,
    WeaponKind::Bat,
    WeaponKind::MachineGun,
    WeaponKind::Girder,
    WeaponKind::BlessedGrenade,
    WeaponKind::Banana,
    WeaponKind::Napalm,
    WeaponKind::Sheep,
    WeaponKind::HomingMissile,
    WeaponKind::GrenadeLauncher,
    WeaponKind::Turret,
    WeaponKind::Stairs,
    WeaponKind::Fort,
    WeaponKind::Interceptor,
    WeaponKind::Tesla,
    WeaponKind::Fan,
];

struct Destination {
    reach: Reach,
    danger: i32,
    approach: i32,
    gap: i32,
    cover: i32,
    rank: i32,
    flood_gap: i32,
    fallback: Option<ShotPlan>,
    top: Option<ShotPlan>,
}

enum Flight {
    Unfinished,
    TooLong,
    Found(Retreat),
}

struct Outcome {
    score: i32,
    own_loss: i32,
    enemy_loss: i32,
    own_killed: bool,
}

fn plan_of(
    destination: &Destination,
    shot: Option<ShotPlan>,
    score: i32,
    retreating: bool,
) -> TurnPlan {
    let state = if destination.reach.buttons.is_empty() {
        if shot.is_some() {
            BotState::Aim
        } else {
            BotState::EndTurn
        }
    } else if retreating {
        BotState::Retreat
    } else if destination.reach.collects {
        BotState::Collect
    } else {
        BotState::Reposition
    };
    TurnPlan {
        state,
        moves: destination.reach.buttons.clone(),
        destination: destination.reach.unit.center(),
        shot,
        score,
    }
}

#[derive(Copy, Clone)]
pub(crate) struct Banned([[bool; 2]; WeaponKind::COUNT]);

impl Default for Banned {
    fn default() -> Banned {
        Banned([[false; 2]; WeaponKind::COUNT])
    }
}

impl std::ops::Deref for Banned {
    type Target = [[bool; 2]; WeaponKind::COUNT];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Banned {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[derive(Copy, Clone)]
pub(crate) struct PlanOptions {
    pub policy: Policy,
    pub wind_known: bool,
    pub allow_moves: bool,
    pub grapple_allowed: bool,
    pub drill_allowed: bool,
    pub stagnation: u32,
    pub priorities: [i32; TRACKED_PLAYERS],
    pub spotted: bool,
    pub posture: Posture,
    pub recent: [u32; WeaponKind::COUNT],
    pub banned: Banned,
}

pub(crate) struct Scouting {
    options: PlanOptions,
    brains: Arc<Brains>,
    level: BotLevel,
    personality: Personality,
    terrain: World,
    scene: Scene,
    shooter: Unit,
    time_left: u32,
    reach: ReachSearch,
}

pub(crate) struct PlanJob {
    options: PlanOptions,
    wounded: bool,
    burrow: Option<TurnPlan>,
    tunnel: Option<TurnPlan>,
    kill_score: i32,
    personality: Personality,
    pub(crate) terrain: World,
    scene: Scene,
    brains: Arc<Brains>,
    level: BotLevel,
    wind: i32,
    ammo: [i8; WeaponKind::COUNT],
    time_left: u32,
    stuck: bool,
    stay_danger: i32,
    lowest_danger: i32,
    escaping: bool,
    last_call: Option<i32>,
    last_enemy_hp: Option<i32>,
    jump: Option<TurnPlan>,
    finisher: Option<TurnPlan>,
    stay_gap: i32,
    outmatched: bool,
    advancing: bool,
    opening: bool,
    stay_flood_gap: Option<i32>,
    destinations: Vec<Destination>,
    next: usize,
    draft: Option<Draft>,
    plans: Vec<TurnPlan>,
    pub simulated_ticks: u32,
}

fn with_shooter(units: &[Unit], shooter: &Unit) -> Vec<Unit> {
    units
        .iter()
        .map(|unit| {
            if unit.id == shooter.id {
                shooter.clone()
            } else {
                unit.clone()
            }
        })
        .collect()
}

impl Scouting {
    #[cfg(test)]
    pub fn new(
        game: &Game,
        level: BotLevel,
        personality: Personality,
        options: PlanOptions,
    ) -> Option<Scouting> {
        let brains = Brains::shipped().clone();
        Scouting::informed(game, level, personality, options, brains)
    }

    pub fn informed(
        game: &Game,
        level: BotLevel,
        personality: Personality,
        options: PlanOptions,
        brains: Arc<Brains>,
    ) -> Option<Scouting> {
        let active = game.active_unit()?;
        let shooter = game.units().iter().find(|unit| unit.id == active)?.clone();
        let mut terrain = game.world().clone();
        terrain.clear_bodies();
        let time_left = game.phase_ticks_left();
        let scene = Scene::new(game, options.posture);
        let environment = scene.environment(&terrain);
        let lengths: &[u32] = if options.allow_moves {
            brains.level(level).tuning.walk_lengths(environment.flood)
        } else {
            &[0]
        };
        let reach = ReachSearch::new(&environment, &shooter, time_left / 2, lengths, true);
        Some(Scouting {
            options,
            brains,
            level,
            personality,
            terrain,
            scene,
            shooter,
            time_left,
            reach,
        })
    }

    #[cfg(test)]
    pub fn simulated_ticks(&self) -> u32 {
        self.reach.simulated_ticks
    }

    pub fn advance(&mut self, budget: &mut u32) -> bool {
        self.reach
            .advance(&self.scene.environment(&self.terrain), budget)
    }

    pub fn finish(self, game: &Game) -> PlanJob {
        let Scouting {
            options,
            brains,
            level,
            personality,
            terrain,
            scene,
            shooter,
            time_left,
            reach,
        } = self;
        let tuning = &brains.level(level).tuning;
        let traits = &brains.personalities.of(personality).traits;
        let player = shooter.player;
        let environment = scene.environment(&terrain);
        let simulated_ticks = reach.simulated_ticks;
        let mut reaches = reach.finish();
        let stuck = reaches.len() == 1 && options.allow_moves;
        let stay = reaches.remove(0);
        let highest = reaches
            .iter()
            .chain([&stay])
            .filter(|reach| reach.safe)
            .map(|reach| reach.unit.rect().max_y)
            .min()
            .unwrap_or(stay.unit.rect().max_y);
        let last_call = (environment.flood > 0
            && environment.world.height() - environment.flood - highest <= LAST_CALL_GAP)
            .then_some(highest);
        let mut enemies = environment
            .units
            .iter()
            .filter(|unit| unit.alive && unit.player != player);
        let last_enemy_hp = match (enemies.next(), enemies.next()) {
            (Some(enemy), None) => Some(enemy.hp),
            _ => None,
        };
        let outmatched = environment.nearest_enemy(shooter.center()).is_some()
            && environment
                .units
                .iter()
                .filter(|unit| unit.alive && unit.player != player)
                .any(|unit| unit.hp > shooter.hp)
            && shooter.hp * 100 < environment.unit_hp * traits.low_health_percent;
        let stay_gap = environment
            .nearest_enemy(stay.unit.center())
            .map_or(0, |enemy| distance(enemy.center(), stay.unit.center()));
        let engage_gap = options.policy.scale(Dial::Engage, traits.engage_gap);
        let advancing = options.stagnation >= STAGNATION_TURNS || stay_gap > engage_gap;
        let crate_bonus = options.policy.scale(Dial::Crates, tuning.crate_rank_bonus);
        let pull = advancing.then_some(stay_gap);
        let mut others: Vec<Destination> = reaches
            .into_iter()
            .map(|reach| destination_of(&environment, reach, outmatched, pull, tuning, crate_bonus))
            .collect();
        sf_core::sort_by_rank(&mut others, |destination| {
            [-i64::from(destination.rank), 0, 0, 0]
        });
        others.truncate(tuning.max_destinations(environment.flood).saturating_sub(1));
        let stay_danger = environment.danger(&stay.unit);
        let stay_flood_gap = (environment.flood > 0).then(|| environment.flood_gap(&stay.unit));
        let cornered = environment.flood_gap(&stay.unit) <= FLOOD_ESCAPE_MAX_GAP;
        let mut standing =
            destination_of(&environment, stay, outmatched, pull, tuning, crate_bonus);
        if options.spotted {
            standing.rank -= tuning.spotted_stay_penalty;
        }
        let mut destinations = vec![standing];
        destinations.extend(others);
        sf_core::sort_by_rank(&mut destinations, |destination| {
            [-i64::from(destination.rank), 0, 0, 0]
        });
        let lowest_danger = lowest_danger(
            destinations
                .iter()
                .map(|destination| (destination.reach.safe, destination.danger)),
        );
        let escaping = environment.flood > 0
            && cornered
            && destinations.iter().any(|destination| {
                destination.reach.safe && destination.danger + FLOOD_ESCAPE_GAIN <= stay_danger
            });
        let mut ammo = [0; WeaponKind::COUNT];
        for weapon in WeaponKind::ALL {
            ammo[weapon.index()] = game.ammo(shooter.id, weapon);
        }
        let wounded = shooter.hp * 100 < environment.unit_hp * traits.low_health_percent;
        let kill_score = kill_score(game, player, tuning.kill_bonus);
        let opening = game.turns_played() <= traits.patience * game.player_count as u32;
        PlanJob {
            options,
            wounded,
            burrow: None,
            tunnel: None,
            kill_score,
            personality,
            wind: if options.wind_known { game.wind() } else { 0 },
            terrain,
            scene,
            brains,
            level,
            ammo,
            time_left,
            stuck,
            stay_danger,
            lowest_danger,
            escaping,
            last_call,
            last_enemy_hp,
            jump: None,
            finisher: None,
            stay_gap,
            outmatched,
            advancing,
            opening,
            stay_flood_gap,
            destinations,
            next: 0,
            draft: None,
            plans: Vec::new(),
            simulated_ticks,
        }
    }
}

impl PlanJob {
    fn tuning(&self) -> &Tuning {
        &self.brains.level(self.level).tuning
    }

    #[cfg(test)]
    pub fn spent_ticks(&self) -> u32 {
        let drafted = self.draft.as_ref().map_or(0, |draft| draft.simulated_ticks);
        self.simulated_ticks + drafted
    }

    pub fn advance(&mut self, game: &Game, budget: &mut u32) -> bool {
        while self.next < self.destinations.len() {
            if *budget == 0 {
                return false;
            }
            self.explore(game, budget);
        }
        true
    }

    fn sketch(&self, game: &Game, destination: &Destination) -> Draft {
        let remaining = (self.destinations.len() - self.next) as u32;
        let share = self
            .tuning()
            .tick_budget
            .saturating_sub(self.simulated_ticks)
            / remaining;
        let moves = destination.reach.buttons.len() as u32;
        let shooter = destination.reach.unit.clone();
        Draft {
            wind: self.wind,
            ammo: self.ammo,
            limit: share,
            weapon_limit: share,
            time_left: self.time_left.saturating_sub(moves),
            stuck: self.stuck,
            stay_danger: self.stay_danger,
            last_call: self.last_call,
            advancing: self.advancing,
            grapple_allowed: self.options.grapple_allowed,
            opening: self.opening,
            stagnation: self.options.stagnation,
            drill_allowed: self.options.drill_allowed,
            priorities: self.options.priorities,
            banned: self.options.banned,
            brains: self.brains.clone(),
            ..Draft::new(
                with_shooter(game.units(), &shooter),
                shooter,
                self.level,
                self.personality,
            )
        }
    }

    fn explore(&mut self, game: &Game, budget: &mut u32) {
        let draft = match self.draft.take() {
            Some(draft) => draft,
            None => {
                *budget = budget.saturating_sub(DESTINATION_TOLL);
                self.scene = Scene::new(game, self.options.posture);
                self.sketch(game, &self.destinations[self.next])
            }
        };
        let destination = &mut self.destinations[self.next];
        let environment = self.scene.environment(&self.terrain);
        let mut planner = Planner {
            env: &environment,
            draft,
        };
        let waiting = destination
            .reach
            .buttons
            .iter()
            .all(|pressed| pressed.is_empty());
        let standing = destination.reach.buttons.is_empty() || environment.flood > 0 && waiting;
        if !planner.advance(standing, budget) {
            self.draft = Some(planner.draft);
            return;
        }
        self.next += 1;
        let (mut shots, fallback) = planner.finish();
        if destination.reach.buttons.is_empty() {
            shots.extend(planner.construction_shots(game, &self.options.recent));
        }
        let planner = planner.draft;
        self.simulated_ticks += planner.simulated_ticks;
        destination.fallback = fallback;
        if let Some(burrow) = planner.burrow {
            self.burrow = Some(plan_of(destination, Some(burrow), burrow.score, false));
        }
        if let Some(tunnel) = planner.tunnel {
            self.tunnel = Some(plan_of(destination, Some(tunnel), tunnel.score, false));
        }
        if let Some(escape) = planner.escape {
            self.jump = Some(plan_of(destination, Some(escape), escape.score, false));
        }
        let brains = self.brains.clone();
        let tuning = &brains.level(self.level).tuning;
        let finishing = self.last_enemy_hp.and_then(|hp| {
            shots
                .iter()
                .filter(|shot| can_kill(shot.weapon) && shot.score >= hp + tuning.kill_bonus)
                .max_by_key(|shot| {
                    (
                        is_unaimed(shot.weapon),
                        shot.score - rare_thrift(shot.weapon),
                    )
                })
        });
        if let Some(&shot) = finishing {
            let better = self
                .finisher
                .as_ref()
                .and_then(|plan| plan.shot)
                .is_none_or(|held| !is_unaimed(held.weapon) && is_unaimed(shot.weapon));
            if better {
                self.finisher = Some(plan_of(destination, Some(shot), shot.score, false));
            }
        }
        let height_bonus = if tuning.height_sense {
            environment
                .tactics(&destination.reach.unit)
                .map_or(0, |tactics| tactics.height_advantage / FORT_HEIGHT_DIVISOR)
        } else {
            0
        };
        let unsafe_penalty = if destination.reach.safe {
            0
        } else {
            tuning.unsafe_stay_penalty
        };
        let relative_danger = (destination.danger - self.lowest_danger).max(0);
        let policy = self.options.policy;
        let traits = &brains.personalities.of(self.personality).traits;
        let danger_percent = policy.scale(Dial::Danger, traits.danger_percent);
        let travel_penalty = relative_danger * danger_percent / 100
            + destination.reach.damage * DAMAGE_PENALTY
            + unsafe_penalty;
        let collect_bonus = if destination.reach.collects {
            policy.scale(Dial::Crates, tuning.crate_plan_bonus)
        } else {
            0
        };
        let mut best: Option<(i32, ShotPlan)> = None;
        for shot in shots {
            let penalty = match shot.weapon {
                WeaponKind::Teleporter | WeaponKind::Drill | WeaponKind::Grapple => 0,
                weapon if is_construction(weapon) => 0,
                _ => travel_penalty,
            };
            let taste = if shot.score < tuning.kill_bonus {
                let usual = brains.personalities.of(self.personality).taste(shot.weapon);
                policy.scale(Dial::Weapon(shot.weapon), usual)
            } else {
                100
            };
            let freshness = if shot.score < self.kill_score {
                freshness(tuning, shot.weapon, self.options.recent)
            } else {
                100
            };
            let liked = shot.score * taste / 100 * freshness / 100;
            let mut score = liked - penalty + height_bonus + collect_bonus;
            if self.options.spotted && waiting && shot.score < tuning.kill_bonus {
                score -= tuning.spotted_stay_penalty;
            }
            if score <= 0 {
                continue;
            }
            if self.ammo[shot.weapon.index()] > 0 {
                score = (score - thrift(shot.weapon)).max(1);
            }
            if best.is_none_or(|(top, _)| score > top) {
                best = Some((score, shot));
            }
            let lingering = self.escaping && destination.danger >= self.stay_danger;
            if !lingering || shot.score >= tuning.kill_bonus {
                self.plans
                    .push(plan_of(destination, Some(shot), score, false));
            }
        }
        destination.top = best.map(|(_, shot)| shot);
    }

    fn solid(&self) -> bool {
        self.plans.iter().any(|plan| {
            plan.shot
                .is_some_and(|shot| shot.score >= self.tuning().solid_shot_score)
        })
    }

    fn pressing(&self) -> bool {
        self.options.stagnation >= STAGNATION_TURNS
            || self.stay_gap
                > self.options.policy.scale(
                    Dial::Engage,
                    self.brains
                        .personalities
                        .of(self.personality)
                        .traits
                        .engage_gap,
                )
    }

    fn killing(&self) -> bool {
        self.plans.iter().any(|plan| {
            plan.shot
                .is_some_and(|shot| shot.score >= self.tuning().kill_bonus)
        })
    }

    pub fn shelters(&self) -> bool {
        if self.burrow.is_none() || self.jump.is_some() || self.killing() {
            return false;
        }
        if self.escaping {
            return self.plans.is_empty() && self.refuge_plan().is_none();
        }
        self.wounded
            || self.options.spotted && self.tuning().digs_in_when_spotted
            || self.advancing && !self.solid() && self.advance_plan().is_none()
    }

    pub fn tunnels(&self) -> bool {
        self.tunnel.is_some() && self.jump.is_none() && !self.killing()
    }

    fn drop_outshot_constructions(&mut self) {
        let best = self
            .plans
            .iter()
            .filter_map(|plan| plan.shot)
            .filter(|shot| can_kill(shot.weapon) && !is_construction(shot.weapon))
            .map(|shot| shot.score)
            .max();
        let Some(best) = best else {
            return;
        };
        let outshot = |shot: &ShotPlan| is_construction(shot.weapon) && shot.score <= best;
        self.plans
            .retain(|plan| !plan.shot.as_ref().is_some_and(outshot));
        for destination in &mut self.destinations {
            destination.top = destination.top.filter(|shot| !outshot(shot));
        }
    }

    pub fn finish(mut self) -> Vec<TurnPlan> {
        self.drop_outshot_constructions();
        let sheltering = self.shelters();
        if self.tunnels()
            && let Some(plan) = self.tunnel.take()
        {
            return vec![plan];
        }
        if let Some(jump) = self.jump.take() {
            return vec![self.finisher.unwrap_or(jump)];
        }
        let killing = self.killing();
        if sheltering && let Some(plan) = self.burrow.take() {
            return vec![plan];
        }
        if self.escaping {
            if self.plans.is_empty() {
                return self.refuge_plan().into_iter().collect();
            }
            return self.plans;
        }
        if self.outmatched
            && !killing
            && let Some(plan) = self.retreat_plan()
        {
            return vec![plan];
        }
        if !self.solid()
            && self.pressing()
            && let Some(plan) = self.advance_plan()
        {
            return vec![plan];
        }
        if !self.plans.is_empty() {
            return self.plans;
        }
        let closest = self
            .destinations
            .iter()
            .filter(|destination| self.keeps_clear_of_lava(destination))
            .min_by_key(|destination| destination.approach);
        closest
            .map(|destination| {
                let shot = destination.fallback.filter(|shot| shot.score >= 0);
                plan_of(destination, shot, 0, false)
            })
            .into_iter()
            .collect()
    }

    fn keeps_clear_of_lava(&self, destination: &Destination) -> bool {
        self.stay_flood_gap.is_none_or(|stay| {
            destination.flood_gap >= FLOOD_COMFORT_GAP
                || destination.flood_gap >= stay - FLOOD_DESCENT_MAX
        })
    }

    fn shot_of(destination: &Destination) -> Option<ShotPlan> {
        destination
            .top
            .or_else(|| destination.fallback.filter(|shot| shot.score >= 0))
    }

    fn refuge_plan(&self) -> Option<TurnPlan> {
        let best = self
            .destinations
            .iter()
            .filter(|destination| destination.reach.safe)
            .min_by_key(|destination| destination.danger)?;
        Some(plan_of(best, Self::shot_of(best), 0, false))
    }

    fn retreat_plan(&self) -> Option<TurnPlan> {
        let best = self
            .destinations
            .iter()
            .filter(|destination| destination.reach.safe)
            .max_by_key(|destination| destination.cover)?;
        Some(plan_of(best, Self::shot_of(best), 0, true))
    }

    fn advance_plan(&self) -> Option<TurnPlan> {
        let best = self
            .destinations
            .iter()
            .filter(|destination| {
                destination.reach.safe
                    && self.keeps_clear_of_lava(destination)
                    && !destination.reach.buttons.is_empty()
                    && destination.gap + MIN_ADVANCE <= self.stay_gap
            })
            .min_by_key(|destination| destination.approach)?;
        Some(plan_of(best, Self::shot_of(best), 0, false))
    }
}

pub(crate) fn lowest_danger(options: impl IntoIterator<Item = (bool, i32)>) -> i32 {
    options
        .into_iter()
        .map(|(safe, danger)| (!safe, danger))
        .min()
        .map_or(0, |(_, danger)| danger)
}

fn destination_of(
    environment: &Environment,
    reach: Reach,
    outmatched: bool,
    pull: Option<i32>,
    tuning: &Tuning,
    crate_bonus: i32,
) -> Destination {
    let danger = environment.danger(&reach.unit);
    let gap = environment
        .nearest_enemy(reach.unit.center())
        .map_or(0, |enemy| distance(enemy.center(), reach.unit.center()));
    let unsafe_penalty = if reach.safe {
        0
    } else {
        tuning.unsafe_stay_penalty
    };
    let collect_bonus = if reach.collects { crate_bonus } else { 0 };
    let cover = environment.cover_value(&reach.unit);
    let advance = pull.map_or(0, |from| {
        (from - gap).clamp(-ADVANCE_RANK_CLAMP, ADVANCE_RANK_CLAMP) * ADVANCE_RANK_WEIGHT
    });
    let rank = if outmatched {
        cover - unsafe_penalty
    } else {
        environment.rank(&reach) + collect_bonus + advance - unsafe_penalty
    };
    Destination {
        danger,
        approach: gap
            + danger * tuning.approach_danger_weight
            + reach.damage * DAMAGE_PENALTY
            + unsafe_penalty
            - collect_bonus,
        gap,
        cover,
        rank,
        flood_gap: environment.flood_gap(&reach.unit),
        reach,
        fallback: None,
        top: None,
    }
}

fn spread_order(aim: i32) -> (i32, i32) {
    let offset = (aim - BOUNCING_MIDDLE_AIM).abs();
    (offset / (2 * AIM_STEP) % 2, offset)
}

fn freshness(tuning: &Tuning, weapon: WeaponKind, recent: [u32; WeaponKind::COUNT]) -> i32 {
    if matches!(
        weapon,
        WeaponKind::Grapple
            | WeaponKind::Teleporter
            | WeaponKind::Drill
            | WeaponKind::RockWall
            | WeaponKind::Girder
            | WeaponKind::TimePill
    ) {
        return 100;
    }
    (100 - tuning.weariness_percent * recent[weapon.index()] as i32).max(0)
}

fn can_kill(weapon: WeaponKind) -> bool {
    !matches!(
        weapon.behavior(),
        Behavior::Teleport
            | Behavior::Shield
            | Behavior::Drill
            | Behavior::Mine
            | Behavior::Wall
            | Behavior::Girder
            | Behavior::Payload(Material::Sand | Material::Water)
    )
}

fn is_unaimed(weapon: WeaponKind) -> bool {
    weapon.spec().aiming == Aiming::None && weapon != WeaponKind::Sheep
}

#[derive(Default)]
pub(crate) enum Held {
    #[default]
    Nothing,
    Retreat(RetreatSearch),
    Teleport(TeleportSweep),
    Swings(Search),
}

#[derive(Default)]
pub(crate) struct Progress {
    weapon: usize,
    started: bool,
    collected: bool,
    refined: bool,
    cursor: usize,
    held: Held,
    pause_at: Option<u32>,
}

impl Progress {
    fn next_weapon(&mut self) {
        self.weapon += 1;
        self.started = false;
        self.cursor = 0;
        self.held = Held::Nothing;
    }
}

pub(crate) struct TeleportSweep {
    columns: Vec<(i32, i32)>,
    best: Option<(i32, i32, IVec2)>,
    escape: Option<(i32, i32, IVec2)>,
}

pub(crate) struct Draft {
    pub(crate) brains: Arc<Brains>,
    pub(crate) shooter: Unit,
    pub(crate) units: Vec<Unit>,
    pub(crate) wind: i32,
    pub(crate) level: BotLevel,
    pub(crate) ammo: [i8; WeaponKind::COUNT],
    pub(crate) limit: u32,
    pub(crate) weapon_limit: u32,
    pub(crate) time_left: u32,
    pub(crate) stuck: bool,
    pub(crate) stay_danger: i32,
    pub(crate) last_call: Option<i32>,
    pub(crate) escape: Option<ShotPlan>,
    pub(crate) advancing: bool,
    pub(crate) grapple_allowed: bool,
    pub(crate) opening: bool,
    pub(crate) personality: Personality,
    pub(crate) stagnation: u32,
    pub(crate) drill_allowed: bool,
    pub(crate) priorities: [i32; TRACKED_PLAYERS],
    pub(crate) simulated_ticks: u32,
    pub(crate) candidates: Vec<ShotPlan>,
    pub(crate) best_any: Option<ShotPlan>,
    pub(crate) burrow: Option<ShotPlan>,
    pub(crate) tunnel: Option<ShotPlan>,
    pub(crate) banned: Banned,
    pub(crate) progress: Progress,
}

impl Draft {
    pub(crate) fn new(
        units: Vec<Unit>,
        shooter: Unit,
        level: BotLevel,
        personality: Personality,
    ) -> Draft {
        Draft {
            brains: Brains::shipped().clone(),
            shooter,
            units,
            wind: 0,
            level,
            ammo: [0; WeaponKind::COUNT],
            limit: u32::MAX,
            weapon_limit: u32::MAX,
            time_left: 0,
            stuck: false,
            stay_danger: 0,
            last_call: None,
            escape: None,
            advancing: false,
            grapple_allowed: false,
            opening: false,
            personality,
            stagnation: 0,
            drill_allowed: false,
            priorities: [BASE_PRIORITY; TRACKED_PLAYERS],
            simulated_ticks: 0,
            candidates: Vec::new(),
            best_any: None,
            burrow: None,
            tunnel: None,
            banned: Banned::default(),
            progress: Progress::default(),
        }
    }

    pub(crate) fn tuning(&self) -> &Tuning {
        &self.brains.level(self.level).tuning
    }

    pub(crate) fn paused(&self) -> bool {
        self.progress
            .pause_at
            .is_some_and(|limit| self.simulated_ticks >= limit)
    }

    fn slice_left(&self) -> u32 {
        self.progress
            .pause_at
            .map_or(u32::MAX, |limit| limit.saturating_sub(self.simulated_ticks))
    }

    pub(crate) fn next_step(&mut self, count: usize) -> Option<usize> {
        let step = self.progress.cursor;
        (step < count).then(|| {
            self.progress.cursor += 1;
            step
        })
    }

    pub(crate) fn hold(&mut self, held: Held) {
        self.progress.held = held;
    }

    pub(crate) fn take_held(&mut self) -> Held {
        std::mem::take(&mut self.progress.held)
    }
}

pub(crate) struct Planner<'a> {
    pub(crate) env: &'a Environment<'a>,
    pub(crate) draft: Draft,
}

impl Deref for Planner<'_> {
    type Target = Draft;

    fn deref(&self) -> &Draft {
        &self.draft
    }
}

impl DerefMut for Planner<'_> {
    fn deref_mut(&mut self) -> &mut Draft {
        &mut self.draft
    }
}

impl Planner<'_> {
    fn advance(&mut self, standing: bool, budget: &mut u32) -> bool {
        let before = self.simulated_ticks;
        self.progress.pause_at = Some(before.saturating_add(*budget));
        let done = self.collect(standing) && self.refine();
        *budget = budget.saturating_sub(self.simulated_ticks - before);
        done
    }

    pub(crate) fn collect(&mut self, standing: bool) -> bool {
        if self.progress.collected {
            return true;
        }
        let usable: Vec<WeaponKind> = PLAN_ORDER
            .into_iter()
            .filter(|&weapon| {
                self.ammo[weapon.index()] != 0 && !is_construction(weapon) && self.usable(weapon)
            })
            .collect();
        while let Some(&weapon) = usable.get(self.progress.weapon) {
            if self.paused() {
                return false;
            }
            if !self.progress.started {
                self.progress.started = true;
                self.weapon_limit = self.weapon_share(&usable[self.progress.weapon..], standing);
            }
            if !self.plan_weapon(weapon, standing) {
                return false;
            }
            self.progress.next_weapon();
        }
        self.plan_bubble(WeaponKind::Bubble);
        self.progress.collected = true;
        true
    }

    fn weapon_share(&self, waiting: &[WeaponKind], standing: bool) -> u32 {
        let remaining = waiting
            .iter()
            .filter(|&&weapon| {
                weapon.behavior() != Behavior::Grapple
                    || standing && self.grapple_search(weapon).is_some()
            })
            .count()
            .max(1) as u32;
        let left = self.limit.saturating_sub(self.simulated_ticks);
        self.simulated_ticks + left / remaining
    }

    fn plan_weapon(&mut self, weapon: WeaponKind, standing: bool) -> bool {
        match weapon.behavior() {
            Behavior::Explosive
            | Behavior::Bouncing
            | Behavior::Payload(_)
            | Behavior::Launcher => self.plan_power_weapon(weapon),
            Behavior::Hitscan => self.plan_rifle(weapon),
            Behavior::Beam => self.plan_xray(weapon),
            Behavior::Atomic => self.plan_atomic(weapon),
            Behavior::Melee => self.plan_fist(weapon),
            Behavior::Airstrike | Behavior::Napalm => self.plan_airstrike(weapon),
            Behavior::Placed => self.plan_dynamite(weapon),
            Behavior::Mine => self.plan_mine(weapon, standing),
            Behavior::Wall => self.plan_wall(weapon),
            Behavior::Clone => self.plan_clone(weapon),
            Behavior::Teleport if standing => self.plan_teleport(weapon),
            Behavior::Grapple if standing => self.plan_grapple(weapon),
            Behavior::Drill if standing && self.drill_allowed && self.env.flood == 0 => {
                self.plan_drill(weapon)
            }
            _ => self.plan_worms(weapon, standing),
        }
    }

    fn plan_bubble(&mut self, weapon: WeaponKind) {
        if self.ammo[weapon.index()] == 0 || !self.tuning().allows(weapon) {
            return;
        }
        let at = self.shooter.center();
        let watchers = self
            .enemies()
            .filter(|enemy| self.env.sight_clear(enemy.center(), at))
            .count();
        if self.shooter.hp > BUBBLE_WOUNDED_HP && watchers < BUBBLE_WATCHERS {
            return;
        }
        let plan = self.shot(
            weapon,
            self.shooter.facing,
            self.shooter.aim_degrees,
            BUBBLE_PLAN_SCORE,
        );
        self.keep(plan);
    }

    pub(crate) fn usable(&self, weapon: WeaponKind) -> bool {
        if weapon == WeaponKind::AtomicBomb && self.opening {
            return false;
        }
        self.tuning().allows(weapon)
            || weapon == WeaponKind::Teleporter && (self.env.flood > 0 || self.trapped())
            || self.last_call.is_some() && weapon == WeaponKind::Grapple
            || weapon == WeaponKind::Drill && self.entrenched()
    }

    fn entrenched(&self) -> bool {
        self.stagnation >= TUNNEL_TURNS
            && self.stagnation.is_multiple_of(2)
            && self
                .env
                .tactics(&self.shooter)
                .is_some_and(|tactics| !tactics.line_of_sight)
    }

    fn shortlist(&mut self) {
        self.weapon_limit = self.limit;
        let mut shots = std::mem::take(&mut self.candidates);
        sf_core::sort_by_rank(&mut shots, |plan| [-i64::from(self.worth(plan)), 0, 0, 0]);
        let rest = shots.split_off(shots.len().min(KEPT_PER_DESTINATION));
        for plan in rest {
            if shots.iter().all(|kept| kept.weapon != plan.weapon) {
                shots.push(plan);
            }
        }
        self.candidates = shots;
    }

    fn refine(&mut self) -> bool {
        if !self.progress.refined {
            self.progress.refined = true;
            self.progress.cursor = 0;
            self.shortlist();
        }
        let knocks = self.tuning().weighs_knockback;
        let steadies = self.tuning().expects_noise && self.tuning().aim_noise > 0;
        if !knocks && !steadies {
            return true;
        }
        while self.progress.cursor < self.candidates.len() {
            if self.paused() {
                return false;
            }
            let shot = self.candidates[self.progress.cursor];
            let index = self.progress.cursor;
            if steadies {
                self.candidates[index].score = self.steadied_score(&shot);
            }
            if knocks && self.can_fly(shot.weapon) {
                let bonus = self.knock_bonus(&shot);
                self.candidates[index].score += bonus;
            }
            self.progress.cursor += 1;
        }
        true
    }

    pub(crate) fn finish(&mut self) -> (Vec<ShotPlan>, Option<ShotPlan>) {
        self.progress.pause_at = None;
        self.refine();
        let mut shots = std::mem::take(&mut self.candidates);
        if self.tuning().reranks_shots {
            sf_core::sort_by_rank(&mut shots, |plan| [-i64::from(self.worth(plan)), 0, 0, 0]);
        }
        (shots, self.best_any)
    }

    fn worth(&self, plan: &ShotPlan) -> i32 {
        if self.ammo[plan.weapon.index()] > 0 {
            plan.score - thrift(plan.weapon)
        } else {
            plan.score
        }
    }

    pub(crate) fn can_fly(&self, weapon: WeaponKind) -> bool {
        let reserve = match weapon {
            WeaponKind::FragGrenade | WeaponKind::Banana => MAX_SIM_TICKS + SHARD_SIM_RESERVE,
            WeaponKind::Clone => CLONE_MAX_TICKS,
            WeaponKind::GrenadeLauncher => MAX_SIM_TICKS * LAUNCHER_SALVO.len() as u32,
            _ => MAX_SIM_TICKS,
        };
        self.simulated_ticks + reserve <= self.weapon_limit
    }

    pub(crate) fn can_spend(&self, ticks: u32) -> bool {
        self.simulated_ticks + ticks <= self.limit
    }

    fn facings(&self) -> Vec<Facing> {
        let x = self.shooter.center().x;
        let mut right = false;
        let mut left = false;
        for enemy in self.enemies() {
            let enemy_x = enemy.center().x;
            right |= enemy_x >= x;
            left |= enemy_x <= x;
        }
        let facings: Vec<Facing> = FACINGS
            .into_iter()
            .filter(|facing| match facing {
                Facing::Right => right,
                Facing::Left => left,
            })
            .collect();
        if facings.is_empty() {
            FACINGS.to_vec()
        } else {
            facings
        }
    }

    pub(crate) fn enemies(&self) -> impl Iterator<Item = &Unit> {
        let player = self.shooter.player;
        self.units
            .iter()
            .filter(move |unit| unit.alive && unit.player != player)
    }

    fn facing_toward_enemy(&self) -> Facing {
        let center = self.shooter.center();
        match self
            .enemies()
            .min_by_key(|enemy| distance(enemy.center(), center))
        {
            Some(enemy) if enemy.center().x < center.x => Facing::Left,
            Some(_) => Facing::Right,
            None => self.shooter.facing,
        }
    }

    pub(crate) fn aimed(&self, facing: Facing, aim_degrees: i32) -> Unit {
        let mut unit = self.shooter.clone();
        unit.facing = facing;
        unit.aim_degrees = aim_degrees;
        unit
    }

    pub(crate) fn shot(
        &self,
        weapon: WeaponKind,
        facing: Facing,
        aim_degrees: i32,
        score: i32,
    ) -> ShotPlan {
        ShotPlan {
            weapon,
            facing,
            aim_degrees,
            power_ticks: 0,
            fuse_seconds: PLANNED_FUSE_SECONDS,
            target: None,
            swing: None,
            score,
        }
    }

    pub(crate) fn fits(&self, plan: &ShotPlan) -> bool {
        let aim_ticks = plan.aim_degrees.abs_diff(self.shooter.aim_degrees);
        let swing_ticks = plan.swing.map_or(0, |swing| {
            swing.ticks + LANDING_MAX_TICKS + SWING_SPARE_TICKS
        });
        let cost = 1 + aim_ticks + plan.power_ticks + swing_ticks + COMMAND_TICKS;
        cost + TURN_MARGIN_TICKS <= self.time_left
            && can_turn(&self.shooter, self.env.world, plan.facing)
            && !self.banned[plan.weapon.index()][plan.facing as usize]
    }

    pub(crate) fn trapped(&self) -> bool {
        let behind = match self.shooter.facing {
            Facing::Right => Facing::Left,
            Facing::Left => Facing::Right,
        };
        !can_turn(&self.shooter, self.env.world, behind)
    }

    pub(crate) fn keep(&mut self, plan: ShotPlan) {
        if !self.fits(&plan) {
            return;
        }
        let unlimited = self.ammo[plan.weapon.index()] < 0;
        let better = self.best_any.is_none_or(|best| {
            plan.score > best.score
                || plan.score == best.score
                    && plan.weapon == WeaponKind::Rocket
                    && best.weapon != WeaponKind::Rocket
        });
        if unlimited && better {
            self.best_any = Some(plan);
        }
        if plan.score > 0 {
            self.candidates.push(plan);
        }
    }

    fn aims(offset: usize) -> impl Iterator<Item = i32> {
        (PLAN_AIM_MIN..=PLAN_AIM_MAX)
            .step_by(AIM_STEP as usize)
            .skip(offset)
            .step_by(2)
    }

    fn try_throw(
        &mut self,
        weapon: WeaponKind,
        facing: Facing,
        aim_degrees: i32,
        power_ticks: u32,
    ) {
        let unit = self.aimed(facing, aim_degrees);
        let impacts = self.throw_impacts(&unit, weapon, power_ticks);
        if impacts.is_empty() {
            return;
        }
        let player = self.shooter.player;
        let mut blasts = Vec::new();
        for impact in impacts {
            blasts.extend(self.blasts_from(weapon, impact, |unit| unit.player != player));
        }
        let Some(score) = self.safe_score(weapon, &blasts) else {
            return;
        };
        let mut plan = self.shot(weapon, facing, aim_degrees, score);
        plan.power_ticks = power_ticks;
        self.keep(plan);
    }

    fn throws(&self, weapon: WeaponKind) -> Vec<(Facing, i32, u32)> {
        let facings = self.facings();
        let mut throws = Vec::new();
        for sweep in self.tuning().sweeps() {
            let mut aimings: Vec<(Facing, i32)> = facings
                .iter()
                .flat_map(|&facing| Self::aims(sweep.aim_offset).map(move |aim| (facing, aim)))
                .collect();
            if weapon.behavior() == Behavior::Bouncing && self.tuning().spreads_bouncing_aims {
                sf_core::sort_by_rank(&mut aimings, |&(_, aim)| {
                    let (parity, offset) = spread_order(aim);
                    [i64::from(parity), i64::from(offset), 0, 0]
                });
            }
            for (facing, aim) in aimings {
                throws.extend(sweep.powers.iter().map(|&power| (facing, aim, power)));
            }
        }
        throws
    }

    pub(crate) fn plan_power_weapon(&mut self, weapon: WeaponKind) -> bool {
        let throws = self.throws(weapon);
        while self.can_fly(weapon) {
            if self.paused() {
                return false;
            }
            let Some(step) = self.next_step(throws.len()) else {
                break;
            };
            let (facing, aim_degrees, power_ticks) = throws[step];
            self.try_throw(weapon, facing, aim_degrees, power_ticks);
        }
        true
    }

    fn fly(&mut self, unit: &Unit, weapon: WeaponKind, power_ticks: u32) -> Option<IVec2> {
        let projectile = launch_projectile(unit, weapon, power_ticks, PLANNED_FUSE_SECONDS);
        self.land(projectile)
    }

    fn throw_impacts(&mut self, unit: &Unit, weapon: WeaponKind, power_ticks: u32) -> Vec<IVec2> {
        if weapon.behavior() == Behavior::Launcher {
            return launcher_salvo(unit, power_ticks)
                .filter_map(|grenade| self.land(grenade))
                .collect();
        }
        self.fly(unit, weapon, power_ticks).into_iter().collect()
    }

    pub(crate) fn land(&mut self, mut projectile: Projectile) -> Option<IVec2> {
        for _ in 0..MAX_SIM_TICKS {
            self.simulated_ticks += 1;
            match step_projectile_past(
                &mut projectile,
                self.env.world,
                &self.units,
                self.env.buildings,
                self.wind,
            ) {
                ProjectileStep::Flying => {}
                ProjectileStep::Impact(at) => return Some(at),
                ProjectileStep::Lost => return None,
            }
        }
        None
    }

    fn payload_score(&self, weapon: WeaponKind, material: Material, impact: IVec2) -> i32 {
        let radius = weapon.spec().radius;
        let (value, reach) = match material {
            Material::Lava => (LAVA_PAYLOAD_VALUE, radius + 1),
            Material::Acid => (ACID_PAYLOAD_VALUE, radius + 1),
            Material::Sand => (SAND_PAYLOAD_VALUE, SAND_PAYLOAD_REACH - 1),
            Material::Water => (WATER_PAYLOAD_VALUE, radius),
            _ => return 0,
        };
        self.enemies()
            .filter(|unit| !unit.shielded && distance(unit.center(), impact) <= reach)
            .map(|_| value)
            .sum()
    }

    fn near_own(&self, blasts: &[Blast], margin: i32) -> bool {
        let player = self.shooter.player;
        self.units
            .iter()
            .filter(|unit| unit.alive && unit.player == player)
            .any(|own| {
                blasts
                    .iter()
                    .any(|blast| distance(own.center(), blast.at) <= blast.radius + margin)
            })
    }

    fn flows_onto_own(&self, blasts: &[Blast]) -> bool {
        let player = self.shooter.player;
        self.units
            .iter()
            .filter(|unit| unit.alive && unit.player == player)
            .any(|own| {
                let center = own.center();
                blasts.iter().any(|blast| {
                    (center.x - blast.at.x).abs() < blast.radius + SOFT_PAYLOAD_MARGIN
                        && center.y > blast.at.y
                        && center.y - blast.at.y < PAYLOAD_FLOW_CLEARANCE
                })
            })
    }

    fn fallout_reaches_own(&self, blasts: &[Blast]) -> bool {
        let player = self.shooter.player;
        self.units
            .iter()
            .filter(|unit| unit.alive && unit.player == player)
            .any(|own| {
                let center = own.center();
                blasts.iter().any(|blast| {
                    (center.x - blast.at.x).abs() < ATOMIC_FALLOUT_COLUMNS && center.y > blast.at.y
                })
            })
    }

    fn is_harmless_to_own(outcome: &Outcome) -> bool {
        !outcome.own_killed && (outcome.own_loss == 0 || outcome.enemy_loss > 0)
    }

    pub(crate) fn safe_score(&self, weapon: WeaponKind, blasts: &[Blast]) -> Option<i32> {
        if let Behavior::Payload(material) = weapon.behavior() {
            let impact = blasts.first()?.at;
            let margin = if matches!(material, Material::Sand | Material::Water) {
                SOFT_PAYLOAD_MARGIN
            } else {
                PAYLOAD_FLOW_CLEARANCE
            };
            let soft = margin == SOFT_PAYLOAD_MARGIN;
            if self.near_own(blasts, margin) || soft && self.flows_onto_own(blasts) {
                return None;
            }
            return Some(self.payload_score(weapon, material, impact));
        }
        let margin = match weapon.behavior() {
            Behavior::Atomic => ATOMIC_OWN_MARGIN,
            Behavior::Napalm => NAPALM_OWN_MARGIN,
            _ => OWN_SAFE_MARGIN,
        };
        if self.near_own(blasts, margin) {
            return None;
        }
        if weapon.behavior() == Behavior::Napalm && self.flows_onto_own(blasts) {
            return None;
        }
        if weapon.behavior() == Behavior::Atomic && self.fallout_reaches_own(blasts) {
            return None;
        }
        let outcome = self.assess(&self.blasted(blasts));
        let razed =
            enemy_building_value(self.env.buildings, &self.units, self.shooter.player, blasts);
        let burnt = if weapon.behavior() == Behavior::Napalm {
            self.burn_value(blasts)
        } else {
            0
        };
        Self::is_harmless_to_own(&outcome).then_some(outcome.score + burnt + razed)
    }

    fn burn_value(&self, blasts: &[Blast]) -> i32 {
        let after = self.blasted(blasts);
        self.enemies()
            .filter(|unit| {
                !unit.shielded
                    && after.iter().any(|left| left.id == unit.id && left.alive)
                    && blasts
                        .iter()
                        .any(|blast| distance(unit.center(), blast.at) <= NAPALM_BURN_REACH)
            })
            .map(|_| NAPALM_BURN_VALUE)
            .sum()
    }

    fn blasted(&self, blasts: &[Blast]) -> Vec<Unit> {
        let mut units = self.units.clone();
        for blast in blasts {
            damage_units(
                &mut units,
                blast.at,
                blast.radius,
                blast.damage,
                blast.knockback,
                Some(self.shooter.id),
            );
        }
        units
    }

    fn is_safe_shot(&mut self, plan: &ShotPlan) -> bool {
        if plan.weapon.behavior() == Behavior::Beam {
            let targets = self.beam_targets(plan.facing, plan.aim_degrees);
            return !self.crosses_own(&targets);
        }
        let blasts = self.blasts_of(plan);
        blasts.is_empty() || self.safe_score(plan.weapon, &blasts).is_some()
    }

    fn plan_rifle(&mut self, weapon: WeaponKind) -> bool {
        let from = self.shooter.center();
        let offsets: Vec<usize> = self
            .tuning()
            .sweeps()
            .iter()
            .map(|sweep| sweep.aim_offset)
            .collect();
        for facing in self.facings() {
            for &offset in &offsets {
                for aim_degrees in Self::aims(offset) {
                    let unit = self.aimed(facing, aim_degrees);
                    let hit = rifle_ray(
                        self.env.world,
                        &self.units,
                        unit.id,
                        from,
                        aim_direction(&unit),
                    );
                    let Some(at) = hit else {
                        continue;
                    };
                    let Some(score) = self.safe_score(weapon, &[Blast::of(weapon, at)]) else {
                        continue;
                    };
                    let plan = self.shot(weapon, facing, aim_degrees, score);
                    self.keep(plan);
                }
            }
        }
        true
    }

    fn plan_fist(&mut self, weapon: WeaponKind) -> bool {
        let damage = weapon.spec().damage;
        for facing in FACINGS {
            let puncher = self.aimed(facing, self.shooter.aim_degrees);
            let mut units = self.units.clone();
            let targets = fist_targets(&units, &puncher);
            if targets.is_empty() {
                continue;
            }
            for index in targets {
                units[index].apply_damage(damage);
            }
            let score = self.score_against(&units);
            let plan = self.shot(weapon, facing, self.shooter.aim_degrees, score);
            self.keep(plan);
        }
        true
    }

    fn plan_airstrike(&mut self, weapon: WeaponKind) -> bool {
        let targets: Vec<IVec2> = self.enemies().map(Unit::center).collect();
        while self.can_spend(AIRSTRIKE_MISSILES as u32 * MAX_SIM_TICKS) {
            if self.paused() {
                return false;
            }
            let Some(step) = self.next_step(targets.len()) else {
                break;
            };
            let target = targets[step];
            let blasts = self.missile_blasts(weapon, target.x);
            let Some(score) = self.safe_score(weapon, &blasts) else {
                continue;
            };
            let mut plan = self.shot(weapon, self.shooter.facing, self.shooter.aim_degrees, score);
            plan.target = Some(target);
            self.keep(plan);
        }
        true
    }

    pub(crate) fn missile_blasts(&mut self, weapon: WeaponKind, center_x: i32) -> Vec<Blast> {
        let from_y = airstrike_start_y(self.env.world.height());
        let mut blasts = Vec::new();
        for missile in 0..AIRSTRIKE_MISSILES {
            let x = center_x + (missile - AIRSTRIKE_MISSILES / 2) * AIRSTRIKE_SPACING;
            let falling = Projectile {
                weapon,
                owner: self.shooter.id,
                pos: FxVec2::from_ints(x, from_y),
                vel: FxVec2::new(Fx::ZERO, AIRSTRIKE_SPEED),
                age: 0,
                fuse: None,
                load: Load::Weapon,
                homing: None,
                hunted: None,
            };
            if let Some(at) = self.land(falling) {
                blasts.push(Blast::of(weapon, at));
            }
        }
        blasts
    }

    pub(crate) fn plan_dynamite(&mut self, weapon: WeaponKind) -> bool {
        let facing = self.facing_toward_enemy();
        let center = self.shooter.center();
        let at = IVec2 {
            x: center.x + facing.sign() * PLACE_OFFSET,
            y: self.shooter.rect().max_y,
        };
        let spec = weapon.spec();
        let mut units = self.units.clone();
        damage_units(
            &mut units,
            at,
            spec.radius,
            spec.damage,
            spec.knockback,
            Some(self.shooter.id),
        );
        if let Some(own) = units.iter_mut().find(|unit| unit.id == self.shooter.id) {
            *own = self.shooter.clone();
        }
        let outcome = self.assess(&units);
        let score = outcome.score;
        if !Self::is_harmless_to_own(&outcome) || score <= 0 {
            return true;
        }
        let threat = Threat {
            at,
            radius: spec.radius,
        };
        match self.flee(threat) {
            Flight::Unfinished => return false,
            Flight::TooLong => return true,
            Flight::Found(retreat) => {
                if retreat.safety >= DYNAMITE_SAFE_MARGIN && !retreat.reach.died {
                    let plan = self.shot(weapon, facing, self.shooter.aim_degrees, score);
                    self.keep(plan);
                }
            }
        }
        true
    }

    fn plan_mine(&mut self, weapon: WeaponKind, standing: bool) -> bool {
        let center = self.shooter.center();
        let near = self
            .enemies()
            .any(|enemy| !enemy.shielded && distance(enemy.center(), center) <= MINE_NEAR_ENEMY);
        let score = if near {
            MINE_PLAN_SCORE
        } else {
            let Some(threat) = self.trap(weapon).filter(|_| standing) else {
                return true;
            };
            match self.flee(threat) {
                Flight::Unfinished => return false,
                Flight::Found(retreat) if retreat.safety > 0 && !retreat.reach.died => {
                    MINE_TRAP_SCORE
                }
                _ => return true,
            }
        };
        let plan = self.shot(
            weapon,
            self.facing_toward_enemy(),
            self.shooter.aim_degrees,
            score,
        );
        self.keep(plan);
        true
    }

    fn trap(&self, weapon: WeaponKind) -> Option<Threat> {
        if self.shooter.motion != Motion::Grounded {
            return None;
        }
        let center = self.shooter.center();
        let coming = self.enemies().any(|enemy| {
            (MINE_NEAR_ENEMY..=MINE_TRAP_MAX_GAP).contains(&distance(enemy.center(), center))
        });
        if !coming {
            return None;
        }
        let at = IVec2 {
            x: center.x + self.facing_toward_enemy().sign() * PLACE_OFFSET,
            y: self.shooter.rect().max_y,
        };
        let radius = weapon.spec().radius;
        let player = self.shooter.player;
        let crowded = self.env.mines.iter().any(|mine| {
            distance(mine.pos, at) < MINE_SPACING
                && self
                    .units
                    .iter()
                    .any(|unit| unit.id == mine.owner && unit.player == player)
        });
        let exposed = self.units.iter().any(|unit| {
            unit.alive
                && unit.player == player
                && unit.id != self.shooter.id
                && distance(unit.center(), at) <= radius
        });
        (!crowded && !exposed).then_some(Threat { at, radius })
    }

    fn flee(&mut self, threat: Threat) -> Flight {
        let mut search = match self.take_held() {
            Held::Retreat(search) => search,
            _ => {
                let lengths = self.env.retreat_lengths(false);
                let walkable: u32 = lengths
                    .iter()
                    .filter(|&&ticks| ticks <= self.env.retreat_ticks)
                    .sum();
                if !self.can_spend(4 * (walkable + self.env.retreat_ticks) + 400) {
                    return Flight::TooLong;
                }
                let search = RetreatSearch::new(
                    self.env,
                    &self.shooter,
                    self.env.retreat_ticks,
                    vec![threat],
                    false,
                    Vec::new(),
                );
                self.simulated_ticks += search.simulated_ticks();
                search
            }
        };
        let before = search.simulated_ticks();
        let mut left = self.slice_left();
        let done = search.advance(self.env, &mut left);
        self.simulated_ticks += search.simulated_ticks() - before;
        if done {
            Flight::Found(search.finish(self.env))
        } else {
            self.hold(Held::Retreat(search));
            Flight::Unfinished
        }
    }

    fn plan_drill(&mut self, weapon: WeaponKind) -> bool {
        let plan = self.shot(
            weapon,
            self.shooter.facing,
            self.shooter.aim_degrees,
            DRILL_PLAN_SCORE,
        );
        if self.entrenched() && self.env.tunnel_heading(&self.shooter).is_some() {
            self.tunnel = Some(plan);
        }
        if !self.tuning().allows(weapon) || !self.env.drill_is_safe(&self.shooter) {
            return true;
        }
        if self.stuck {
            self.keep(plan);
        } else if self.fits(&plan) {
            self.burrow = Some(plan);
        }
        true
    }

    pub(crate) fn plan_teleport(&mut self, weapon: WeaponKind) -> bool {
        let stay_danger = self.stay_danger - self.env.comfort_danger(&self.shooter);
        let trapped = self.trapped();
        let usual = (self.tuning().allows(weapon) || trapped)
            && (self.stuck || trapped || stay_danger >= TELEPORT_DANGER_THRESHOLD);
        if !usual && self.last_call.is_none() {
            return true;
        }
        let world = self.env.world;
        let mut sweep = match self.take_held() {
            Held::Teleport(sweep) => sweep,
            _ => TeleportSweep {
                columns: self.teleport_columns(),
                best: None,
                escape: None,
            },
        };
        while self.simulated_ticks <= self.limit {
            if self.paused() {
                self.hold(Held::Teleport(sweep));
                return false;
            }
            let Some(step) = self.next_step(sweep.columns.len()) else {
                break;
            };
            let (x, surface) = sweep.columns[step];
            let target = IVec2 { x, y: surface - 1 };
            let Some(top_left) = teleport_rect(world, &self.units, self.shooter.id, target) else {
                continue;
            };
            let mut unit = self.shooter.clone();
            unit.pos = FxVec2::from_ints(top_left.x, top_left.y);
            unit.vel = FxVec2::ZERO;
            unit.motion = Motion::Airborne;
            let landing = self.env.simulate(
                &unit,
                Walk {
                    facing: unit.facing,
                    ticks: 0,
                    jump: false,
                },
            );
            self.simulated_ticks += landing.buttons.len() as u32;
            if !landing.safe {
                continue;
            }
            let spot = landing.unit.center();
            let crowded = self
                .enemies()
                .any(|enemy| distance(enemy.center(), spot) < TELEPORT_MIN_ENEMY_GAP);
            if crowded {
                continue;
            }
            let danger = self.env.danger(&landing.unit) - self.env.comfort_danger(&landing.unit)
                + landing.damage * DAMAGE_PENALTY;
            let rise = self.shooter.center().y - spot.y;
            let clamped = rise.clamp(-TELEPORT_HEIGHT_CLAMP, TELEPORT_HEIGHT_CLAMP);
            let value = stay_danger - danger + clamped / TELEPORT_HEIGHT_DIVISOR;
            let preference = if self.env.flood > 0 {
                stay_danger - danger + rise / TELEPORT_HEIGHT_DIVISOR
            } else {
                value
            };
            if sweep.best.is_none_or(|(top, _, _)| preference > top) {
                sweep.best = Some((preference, value, target));
            }
            let saves = self
                .last_call
                .is_some_and(|highest| highest - landing.unit.rect().max_y >= LAST_CALL_GAIN);
            if saves && sweep.escape.is_none_or(|(top, _, _)| preference > top) {
                sweep.escape = Some((preference, value, target));
            }
        }
        if let Some((_, value, target)) = sweep.escape {
            let plan = self.teleport_shot(weapon, value, target);
            if self.fits(&plan) {
                self.escape = Some(plan);
            }
        }
        if usual && let Some((_, value, target)) = sweep.best {
            let plan = self.teleport_shot(weapon, value, target);
            self.keep(plan);
        }
        true
    }

    fn teleport_columns(&self) -> Vec<(i32, i32)> {
        let world = self.env.world;
        let (first, last) = self.env.bounds;
        let mut columns: Vec<(i32, i32)> = (first + TELEPORT_MARGIN..last + 1 - TELEPORT_MARGIN)
            .step_by(TELEPORT_COLUMN_STEP)
            .filter_map(|x| {
                (0..world.height())
                    .find(|&y| world.is_blocking(x, y))
                    .map(|surface| (x, surface))
            })
            .collect();
        if self.last_call.is_some() {
            sf_core::sort_by_rank(&mut columns, |&(_, surface)| [i64::from(surface), 0, 0, 0]);
        }
        columns
    }

    fn teleport_shot(&self, weapon: WeaponKind, value: i32, target: IVec2) -> ShotPlan {
        let stuck_bonus = if self.stuck { TELEPORT_STUCK_SCORE } else { 0 };
        let mut plan = self.shot(
            weapon,
            self.shooter.facing,
            self.shooter.aim_degrees,
            value + stuck_bonus,
        );
        plan.target = Some(target);
        plan
    }

    pub(crate) fn score_against(&self, after: &[Unit]) -> i32 {
        self.assess(after).score
    }

    fn assess(&self, after: &[Unit]) -> Outcome {
        assess(
            &self.units,
            after,
            self.shooter.player,
            &self.priorities,
            Weights::of(self.tuning()),
        )
    }

    fn blasts_of(&mut self, plan: &ShotPlan) -> Vec<Blast> {
        let unit = self.aimed(plan.facing, plan.aim_degrees);
        match plan.weapon.behavior() {
            Behavior::Explosive
            | Behavior::Bouncing
            | Behavior::Payload(_)
            | Behavior::Launcher => {
                let impacts = self.throw_impacts(&unit, plan.weapon, plan.power_ticks);
                let mut blasts = Vec::new();
                for impact in impacts {
                    blasts.extend(self.blasts_from(plan.weapon, impact, |_| true));
                }
                blasts
            }
            Behavior::Hitscan => rifle_ray(
                self.env.world,
                &self.units,
                unit.id,
                unit.center(),
                aim_direction(&unit),
            )
            .map(|at| Blast::of(plan.weapon, at))
            .into_iter()
            .collect(),
            Behavior::Airstrike | Behavior::Napalm => plan
                .target
                .map(|target| self.missile_blasts(plan.weapon, target.x))
                .unwrap_or_default(),
            Behavior::Burst => self.burst_blasts(plan.facing, plan.aim_degrees),
            Behavior::Homing => self
                .guided_impact(plan)
                .map(|at| Blast::of(plan.weapon, at))
                .into_iter()
                .collect(),
            Behavior::Sheep => {
                let (best, end) = self.best_sheep(plan.facing);
                vec![Blast::of(plan.weapon, best.map_or(end, |(_, at)| at))]
            }
            Behavior::Atomic => plan
                .target
                .and_then(|target| self.atomic_impact(target.x))
                .map(|at| Blast::of(plan.weapon, at))
                .into_iter()
                .collect(),
            Behavior::Clone => self
                .clone_path(plan.facing, clone_ticks(plan.power_ticks))
                .last()
                .map(|&at| Blast::of(plan.weapon, at))
                .into_iter()
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn steadied_score(&mut self, plan: &ShotPlan) -> i32 {
        if plan.swing.is_some()
            || matches!(plan.weapon.behavior(), Behavior::Beam | Behavior::Wall)
            || !matches!(
                plan.weapon.spec().aiming,
                Aiming::Angle | Aiming::AngleAndPower
            )
        {
            return plan.score;
        }
        let noise = self.tuning().aim_noise;
        let mut total = 2 * plan.score;
        for offset in [-noise, noise] {
            let mut skewed = *plan;
            skewed.aim_degrees += offset;
            if let Some(score) = self.replayed_score(&skewed) {
                total += score.unwrap_or(-plan.score.max(0));
            }
        }
        let floor = if plan.score >= self.tuning().kill_bonus {
            plan.score / 2 + 1
        } else {
            i32::MIN
        };
        (total / 4).max(floor)
    }

    fn replayed_score(&mut self, plan: &ShotPlan) -> Option<Option<i32>> {
        if plan.weapon.behavior() == Behavior::Bat {
            let batter = self.aimed(plan.facing, plan.aim_degrees);
            if fist_targets(&self.units, &batter).is_empty() {
                return None;
            }
            return Some(self.bat_score(plan.weapon, plan.facing, plan.aim_degrees));
        }
        let blasts = self.blasts_of(plan);
        (!blasts.is_empty()).then(|| self.safe_score(plan.weapon, &blasts))
    }

    fn knock_bonus(&mut self, plan: &ShotPlan) -> i32 {
        if plan.weapon.spec().aiming == Aiming::None
            || matches!(plan.weapon.behavior(), Behavior::Payload(_))
        {
            return 0;
        }
        let blasts = self.blasts_of(plan);
        if blasts.is_empty() {
            return 0;
        }
        let mut after = self.blasted(&blasts);
        let weights = Weights::of(self.tuning());
        let lava_push_bonus = self.tuning().lava_push_bonus;
        let player = self.shooter.player;
        let mut bonus = 0;
        let mut flown = 0;
        for (before, unit) in self.units.iter().zip(after.iter_mut()) {
            if !unit.alive
                || unit.buried_ticks > 0
                || unit.motion != Motion::Airborne
                || unit.vel == before.vel
            {
                continue;
            }
            let hp = unit.hp;
            for _ in 0..KNOCK_SIM_TICKS {
                flown += 1;
                step_unit_within(
                    unit,
                    self.env.world,
                    UnitControl::default(),
                    self.env.wind,
                    self.env.fall_damage,
                    self.env.bounds,
                );
                if !unit.alive || unit.motion == Motion::Grounded {
                    break;
                }
            }
            let burning = unit.alive
                && self
                    .env
                    .world
                    .count_in_rect(unit.rect().expand(1), |material| material == Material::Lava)
                    > 0;
            let mut value = hp - unit.hp;
            if !unit.alive {
                value += weights.kill_bonus;
            }
            if burning {
                value += lava_push_bonus;
            }
            if unit.player == player {
                bonus -= value * weights.self_damage;
            } else {
                bonus += value;
            }
        }
        self.simulated_ticks += flown;
        bonus
    }
}

fn assess(
    units: &[Unit],
    after: &[Unit],
    player: u8,
    priorities: &[i32; TRACKED_PLAYERS],
    weights: Weights,
) -> Outcome {
    let mut outcome = Outcome {
        score: 0,
        own_loss: 0,
        enemy_loss: 0,
        own_killed: false,
    };
    for (before, after) in units.iter().zip(after) {
        let dealt = before.hp - after.hp;
        let killed = before.alive && !after.alive;
        if before.player == player {
            outcome.score -= weights.self_damage * dealt;
            outcome.own_loss += dealt;
            if killed {
                outcome.score -= weights.kill_bonus * weights.self_damage;
                outcome.own_killed = true;
            }
        } else {
            let priority = priorities
                .get(usize::from(before.player))
                .copied()
                .unwrap_or(BASE_PRIORITY);
            outcome.score += dealt * priority / BASE_PRIORITY;
            outcome.enemy_loss += dealt;
            if killed {
                outcome.score += weights.kill_bonus;
            }
        }
    }
    outcome
}

pub(crate) fn damage_score(
    before: &[Unit],
    after: &[Unit],
    player: u8,
    priorities: &[i32; TRACKED_PLAYERS],
    own_hull_loss: i32,
    weights: Weights,
) -> i32 {
    assess(before, after, player, priorities, weights).score - weights.self_damage * own_hull_loss
}

pub(crate) fn kill_score(game: &Game, player: u8, kill_bonus: i32) -> i32 {
    let weakest = game
        .units()
        .iter()
        .filter(|unit| unit.alive && !unit.shielded && unit.player != player)
        .map(|unit| unit.hp)
        .min()
        .unwrap_or(0);
    weakest + kill_bonus
}

#[cfg(test)]
pub(crate) fn shot_is_safe(game: &Game, shot: &ShotPlan) -> bool {
    shot_is_safe_for(game, shot, Brains::shipped(), BotLevel::Fort)
}

pub(crate) fn shot_is_safe_for(
    game: &Game,
    shot: &ShotPlan,
    brains: &Arc<Brains>,
    level: BotLevel,
) -> bool {
    let Some(active) = game.active_unit() else {
        return true;
    };
    let Some(shooter) = game.units().iter().find(|unit| unit.id == active) else {
        return true;
    };
    let mut terrain = game.world().clone();
    terrain.clear_bodies();
    let environment = Environment::new(game, &terrain);
    let mut planner = Planner {
        env: &environment,
        draft: Draft {
            wind: game.wind(),
            brains: brains.clone(),
            ..Draft::new(
                game.units().to_vec(),
                shooter.clone(),
                level,
                Personality::Artilleur,
            )
        },
    };
    planner.is_safe_shot(shot)
}
