use crate::bot_facts::Facts;
use crate::bot_forecast::{FORECAST_MAX_TICKS, Run, endangers};
use crate::bot_grapple::Swing;
use crate::bot_memory::{Memory, TRACKED_PLAYERS};
use crate::bot_persona::{Personality, Traits};
use crate::bot_pilot::{
    Cockpit, Gunnery, Offer, Ride, Survey, TankSearch, Weights, cleared_terrain, dive_orders,
    flight_buttons, safe_exit, sortie_value,
};
use crate::bot_planner::{Banned, PlanJob, PlanOptions, Scouting, kill_score, shot_is_safe_for};
use crate::bot_reach::RetreatSearch;
use crate::bot_terrain::{
    Environment, LANDING_MAX_TICKS, Threat, TimedBlast, distance, facing_button, flood_outlook,
};
use crate::bot_time::{
    FutureChooser, PILL_CHANCE, PILL_PATIENCE_TURNS, PillStep, avoid_repeat, pill_worthy,
};
use crate::bot_weapons::vehicle_rival_score;
use crate::bot_worms::{sheep_call, sheep_detonation};
use crate::brain::{Brains, Tuning};
use crate::brain_graph::{Block, CodeStep, Dial, Policy, Walked};
use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::{Buttons, Command, TickInput};
use crate::time_split::TimeStage;
use crate::tuning::{
    AIM_MAX_DEGREES, AIM_MIN_DEGREES, BOT_DRILL_TICKS, BURST_INTERVAL_TICKS, POWER_TICKS,
    SHEEP_TICKS,
};
use crate::unit::{Facing, Motion, Unit};
use crate::vehicle::submarine::submerged;
use crate::vehicle::tank::barrel_step;
use crate::vehicle::{VehicleKind, VehicleMotion};
use crate::walker::WalkerKind;
use crate::weapon::{Aiming, Behavior, WeaponKind};
use serde::{Deserialize, Serialize};
use sf_core::{Fx, IVec2, Rng};
use sf_profile::Name;
use sf_sim::World;
use std::cell::RefCell;
use std::sync::Arc;

pub const AIM_STEP: i32 = 5;
pub const COARSE_POWER_STEPS: [u32; 4] = [25, 45, 65, 90];
pub const FINE_POWER_STEPS: [u32; 4] = [15, 35, 55, 75];
pub const MAX_SIM_TICKS: u32 = 240;
pub const PLAN_OVERRUN_TICKS: u32 = 8_000;
pub const THINK_DELAY_TICKS: u32 = 30;
pub const THINK_STEPS_PER_TICK: u32 = 2_500;
pub const COPY_TOLL: u32 = 1_000;
pub const HURRY_FACTOR: u32 = 4;
pub const HURRY_TICKS: u32 = 4 * THINK_DELAY_TICKS;
pub const TURN_PATIENCE_TICKS: u32 = 30;
pub const SALVO_PATIENCE_TICKS: u32 = 30;
pub const DIVERGENCE_CELLS: i32 = 3;
pub const DRILL_PROGRESS_CELLS: i32 = 8;
pub const RECENT_SHOTS: usize = 4;
pub const SHELTER_REST_TURNS: u32 = 3;
pub const TUNNEL_REST_TICKS: u32 = 60;
pub const FORECAST_RETRIES: u32 = 4;
pub const FORECAST_DELAY_TICKS: u32 = 30;
pub const FORECAST_STEPS_PER_TICK: u32 = 40;
pub const RETREAT_STEPS_PER_FORECAST_STEP: u32 = 40;
pub const FORECAST_COPY_TOLL: u32 = 20;
pub const FORECAST_MAX_DELAY_TICKS: u32 = 2 * FORECAST_MAX_TICKS / FORECAST_STEPS_PER_TICK;
pub const SHOT_SETTLE_TICKS: u32 = LANDING_MAX_TICKS;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Sweep {
    pub aim_offset: usize,
    pub powers: &'static [u32],
}

pub(crate) const SWEEPS: [Sweep; 4] = [
    Sweep {
        aim_offset: 0,
        powers: &COARSE_POWER_STEPS,
    },
    Sweep {
        aim_offset: 1,
        powers: &COARSE_POWER_STEPS,
    },
    Sweep {
        aim_offset: 0,
        powers: &FINE_POWER_STEPS,
    },
    Sweep {
        aim_offset: 1,
        powers: &FINE_POWER_STEPS,
    },
];

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BotLevel {
    #[serde(alias = "Facile")]
    Faible,
    Moyen,
    #[serde(alias = "Difficile")]
    Fort,
}

impl BotLevel {
    pub fn tick_budget(self) -> u32 {
        self.shipped().tick_budget
    }

    pub fn walk_lengths(self, flood: i32) -> &'static [u32] {
        self.shipped().walk_lengths(flood)
    }

    pub fn allows(self, weapon: WeaponKind) -> bool {
        self.shipped().allows(weapon)
    }

    fn shipped(self) -> &'static Tuning {
        &Brains::shipped().level(self).tuning
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BotState {
    Assess,
    Collect,
    Reposition,
    Aim,
    Fire,
    Retreat,
    EndTurn,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum BotTask {
    #[default]
    Wait,
    Survey,
    Reach,
    Weapons,
    Check,
    Copy,
    Forecast,
    Pilot,
    Retreat,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ShotPlan {
    pub weapon: WeaponKind,
    pub facing: Facing,
    pub aim_degrees: i32,
    pub power_ticks: u32,
    pub fuse_seconds: u8,
    pub target: Option<IVec2>,
    pub swing: Option<Swing>,
    pub score: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnPlan {
    pub state: BotState,
    pub moves: Vec<Buttons>,
    pub destination: IVec2,
    pub shot: Option<ShotPlan>,
    pub score: i32,
}

pub struct Bot {
    pub player: u8,
    pub level: BotLevel,
    brains: Arc<Brains>,
    next_brains: Option<Arc<Brains>>,
    personality: Personality,
    rng: Rng,
    simulated_ticks: u32,
    forecast_steps: u32,
    task: BotTask,
    thinking_ticks: u32,
    pill_chance: (u32, u32),
    state: BotState,
    step: CodeStep,
    log: TurnLog,
    opponents: Memory,
    turn: TurnState,
}

#[derive(Default)]
struct TurnLog {
    enemy_hp_at_fire: Option<i32>,
    fruitless: u32,
    number: u32,
    round: u32,
    turns: u32,
    first_shot: Option<ShotPlan>,
    drilled: Vec<(u8, IVec2)>,
    drill_barred: bool,
    resting: Vec<(u8, u32)>,
    recent: Vec<WeaponKind>,
}

impl TurnLog {
    fn remember(&mut self, weapon: WeaponKind) {
        if self.recent.len() >= RECENT_SHOTS {
            self.recent.remove(0);
        }
        self.recent.push(weapon);
    }

    fn occurrences(&self) -> [u32; WeaponKind::COUNT] {
        let mut counts = [0; WeaponKind::COUNT];
        for weapon in &self.recent {
            counts[weapon.index()] += 1;
        }
        counts
    }

    fn rest(&mut self, unit: u8) {
        let Some(index) = self.resting.iter().position(|&(id, _)| id == unit) else {
            return;
        };
        self.drill_barred = true;
        self.resting[index].1 -= 1;
        if self.resting[index].1 == 0 {
            self.resting.swap_remove(index);
        }
    }

    fn recall_drill(&mut self, unit: Option<&Unit>) {
        self.drill_barred = false;
        let Some(unit) = unit else {
            return;
        };
        if let Some(index) = self.drilled.iter().position(|&(id, _)| id == unit.id) {
            let (_, from) = self.drilled.swap_remove(index);
            self.drill_barred = distance(unit.center(), from) < DRILL_PROGRESS_CELLS;
        }
        self.rest(unit.id);
    }
}

#[derive(Default)]
struct TurnState {
    policy: Policy,
    path: Vec<u16>,
    readings: Vec<(u16, i32)>,
    clean_shot: Option<ShotPlan>,
    checked: Option<IVec2>,
    settle_ticks: u32,
    blocked_ticks: u32,
    safety_replans: u32,
    fatal_replans: u32,
    turning: u32,
    letting_go: bool,
    banned: Banned,
    judgement: Option<Judgement>,
    wind_forced: bool,
    stage: Option<TimeStage>,
    pill: PillStep,
    chooser: FutureChooser,
    intent: Option<ShotPlan>,
    action_ticks: u32,
    thinking_since: u32,
    retreat_ticks: u32,
    drill_ticks: u32,
    scouting: Option<Scouting>,
    survey: Option<Survey>,
    job: Option<PlanJob>,
    planned: bool,
    sheltering: bool,
    tunneling: bool,
    plan: Option<TurnPlan>,
    move_index: usize,
    verified: bool,
    replanned: bool,
    selected: bool,
    fused: bool,
    targeted: bool,
    fire_step: u32,
    retreat_moves: Option<Vec<Buttons>>,
    sheep_fuse: Option<u32>,
    swinging: Option<Swinging>,
    grappled: bool,
    whim: Option<bool>,
    ride: Ride,
    offer: Option<Offer>,
    best_score: i32,
    surveyed: bool,
}

pub(crate) fn extended_delay(previous: u32, available: u32) -> Option<u32> {
    let delay = (2 * previous).min(FORECAST_MAX_DELAY_TICKS).min(available);
    (delay > previous).then_some(delay)
}

struct Judgement {
    shot: ShotPlan,
    delay: u32,
    fire_at: u64,
    fired: Option<Run>,
    idle: Option<Run>,
    start: Option<Game>,
    step: u32,
    fleeing: Option<Fleeing>,
    moves: Option<Vec<Buttons>>,
    moved: usize,
    sheep_fuse: Option<u32>,
}

struct Fleeing {
    terrain: World,
    search: RetreatSearch,
}

impl Judgement {
    fn new(game: &Game, shot: ShotPlan, delay: u32) -> Judgement {
        let _copy = sf_profile::span(Name::GameCopy);
        Judgement {
            shot,
            delay,
            fire_at: game.tick() + u64::from(delay),
            fired: None,
            idle: None,
            start: Some(game.clone()),
            step: 0,
            fleeing: None,
            moves: None,
            moved: 0,
            sheep_fuse: None,
        }
    }
}

struct Swinging {
    swing: Swing,
    missing: bool,
    swung: u32,
    falling: Option<u32>,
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

fn heading_buttons((dx, dy): (i32, i32)) -> Buttons {
    let pressed = |held: bool, button: Buttons| if held { button } else { Buttons::empty() };
    pressed(dx < 0, Buttons::LEFT)
        | pressed(dx > 0, Buttons::RIGHT)
        | pressed(dy < 0, Buttons::UP)
        | pressed(dy > 0, Buttons::DOWN)
}

fn with_detonation(game: &Game, sheep_fuse: Option<u32>, buttons: Buttons) -> Buttons {
    if sheep_fuse.is_some_and(|at| sheep_call(game, at)) {
        buttons | Buttons::FIRE
    } else {
        buttons
    }
}

fn holds_the_trigger(plan: &ShotPlan) -> bool {
    plan.weapon.behavior() == Behavior::Burst
}

fn last_shot_step(plan: &ShotPlan) -> u32 {
    let shots = u32::from(plan.weapon.spec().shots);
    if holds_the_trigger(plan) {
        shots * BURST_INTERVAL_TICKS
    } else {
        2 * shots.saturating_sub(1)
    }
}

fn fire_input(plan: &ShotPlan, step: u32) -> TickInput {
    let spec = plan.weapon.spec();
    if spec.aiming.charges() {
        return if step < plan.power_ticks {
            buttons_input(Buttons::FIRE)
        } else {
            TickInput::default()
        };
    }
    let last_step = last_shot_step(plan);
    if step > last_step + 1 {
        return command_input(Command::SkipTurn);
    }
    if step <= last_step && (holds_the_trigger(plan) || step.is_multiple_of(2)) {
        buttons_input(Buttons::FIRE)
    } else {
        TickInput::default()
    }
}

fn aim_input(unit: &Unit, shot: &ShotPlan) -> Option<TickInput> {
    if unit.facing != shot.facing {
        return Some(buttons_input(facing_button(shot.facing)));
    }
    if unit.aim_degrees < shot.aim_degrees {
        return Some(buttons_input(Buttons::UP));
    }
    (unit.aim_degrees > shot.aim_degrees).then(|| buttons_input(Buttons::DOWN))
}

fn enemy_hp(game: &Game, player: u8) -> i32 {
    game.units()
        .iter()
        .filter(|unit| unit.alive && unit.player != player)
        .map(|unit| unit.hp)
        .sum()
}

fn active_unit(game: &Game) -> Option<&Unit> {
    game.active_unit()
        .and_then(|id| game.units().iter().find(|unit| unit.id == id))
}

pub fn simulated_ticks_last_plan(bot: &Bot) -> u32 {
    bot.simulated_ticks
}

impl Bot {
    pub fn new(player: u8, level: BotLevel, seed: u64) -> Bot {
        Bot {
            player,
            level,
            brains: Brains::shipped().clone(),
            next_brains: None,
            personality: Personality::for_seat(player, seed),
            rng: Rng::new(seed),
            simulated_ticks: 0,
            forecast_steps: 0,
            task: BotTask::Wait,
            thinking_ticks: 0,
            pill_chance: PILL_CHANCE,
            state: BotState::Assess,
            step: CodeStep::Assess,
            log: TurnLog::default(),
            opponents: Memory::default(),
            turn: TurnState::default(),
        }
    }

    pub fn with_pill_chance(mut self, num: u32, den: u32) -> Bot {
        self.pill_chance = (num, den);
        self
    }

    pub fn with_personality(mut self, personality: Personality) -> Bot {
        self.personality = personality;
        self
    }

    pub fn personality(&self) -> Personality {
        self.personality
    }

    pub fn with_brains(mut self, brains: Arc<Brains>) -> Bot {
        self.brains = brains;
        self
    }

    pub fn set_brains(&mut self, brains: Arc<Brains>) {
        self.next_brains = Some(brains);
    }

    pub fn brains(&self) -> &Arc<Brains> {
        &self.brains
    }

    pub fn follows_turn(&self, game: &Game) -> bool {
        self.log.turns > 0
            && self.log.round == game.round()
            && self.log.number == game.turns_played()
    }

    fn tuning(&self) -> &Tuning {
        &self.brains.level(self.level).tuning
    }

    fn traits(&self) -> &Traits {
        &self.brains.personalities.of(self.personality).traits
    }

    pub fn state(&self) -> BotState {
        self.state
    }

    pub fn step(&self) -> CodeStep {
        self.step
    }

    pub fn path(&self) -> &[u16] {
        &self.turn.path
    }

    pub fn readings(&self) -> &[(u16, i32)] {
        &self.turn.readings
    }

    #[cfg(test)]
    pub(crate) fn awaits_a_result(&self) -> bool {
        self.log.enemy_hp_at_fire.is_some()
    }

    #[cfg(test)]
    pub(crate) fn remember_shot(&mut self, weapon: WeaponKind) {
        self.log.remember(weapon);
    }

    #[cfg(test)]
    pub(crate) fn current_plan(&self) -> Option<&TurnPlan> {
        self.turn.plan.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn planning_progress(&self) -> (bool, u32) {
        let turn = &self.turn;
        let ticks = if turn.planned {
            self.simulated_ticks
        } else {
            turn.scouting.as_ref().map_or(0, Scouting::simulated_ticks)
                + turn.survey.as_ref().map_or(0, Survey::spent)
                + turn.job.as_ref().map_or(0, PlanJob::spent_ticks)
        };
        (self.turn.planned, ticks)
    }

    pub fn observe(&mut self, events: &[GameEvent], game: &Game) {
        let _bots = sf_profile::span(Name::Bots);
        self.opponents.observe(self.player, events, game);
    }

    pub fn memory(&self) -> &Memory {
        &self.opponents
    }

    pub fn forecast_steps(&self) -> u32 {
        self.forecast_steps
    }

    pub fn task(&self) -> BotTask {
        self.task
    }

    pub fn thinking_ticks(&self) -> u32 {
        self.thinking_ticks
    }

    pub fn input(&mut self, game: &Game) -> TickInput {
        let _bots = sf_profile::span(Name::Bots);
        self.forecast_steps = 0;
        self.task = BotTask::Wait;
        if game.active_player() != Some(self.player) {
            return TickInput::default();
        }
        let stage = game.time_split().map(|split| split.stage);
        let new_round = self.log.round != game.round();
        if new_round {
            self.log = TurnLog {
                round: game.round(),
                turns: self.log.turns,
                ..TurnLog::default()
            };
        }
        let new_turn = new_round || self.log.number != game.turns_played();
        if new_turn {
            if let Some(brains) = self.next_brains.take() {
                self.brains = brains;
            }
            self.observe_results(game);
            self.log.number = game.turns_played();
            self.log.turns += 1;
            self.log.first_shot = None;
            self.log.recall_drill(active_unit(game));
        }
        if new_turn || self.turn.stage != stage {
            self.state = BotState::Assess;
            self.step = CodeStep::Assess;
            self.turn = TurnState {
                stage,
                ..TurnState::default()
            };
        }
        if let Some(input) = self.inherited(game) {
            return input;
        }
        match game.phase() {
            Phase::Action => self.act(game),
            Phase::Retreat => self.retreat(game),
            Phase::TimeChoice => self.turn.chooser.input(game, self.player),
            _ => TickInput::default(),
        }
    }

    fn inherited(&mut self, game: &Game) -> Option<TickInput> {
        if !matches!(game.phase(), Phase::Action | Phase::Retreat) || self.turn.swinging.is_some() {
            return None;
        }
        if game.rope().is_some() && self.turn.fire_step == 0 {
            self.turn.letting_go = !self.turn.letting_go;
            return Some(if self.turn.letting_go {
                buttons_input(Buttons::JUMP)
            } else {
                TickInput::default()
            });
        }
        (game.charging() && self.turn.fire_step == 0)
            .then(|| command_input(Command::SelectWeapon(game.selected_weapon())))
    }

    fn observe_results(&mut self, game: &Game) {
        if let Some(before) = self.log.enemy_hp_at_fire.take() {
            self.log.fruitless = if enemy_hp(game, self.player) >= before {
                self.log.fruitless + 1
            } else {
                0
            };
        }
    }

    fn burning(game: &Game) -> bool {
        let Some(unit) = active_unit(game) else {
            return false;
        };
        Environment::new(game, game.world()).touches_hazard(unit)
    }

    fn think_share(game: &Game) -> u32 {
        let alight = active_unit(game).is_some_and(|unit| unit.burning_ticks > 0);
        if game.phase_ticks_left() < HURRY_TICKS || alight || Self::burning(game) {
            HURRY_FACTOR * THINK_STEPS_PER_TICK
        } else {
            THINK_STEPS_PER_TICK
        }
    }

    fn end_turn(&mut self) -> TickInput {
        self.state = BotState::EndTurn;
        self.step = CodeStep::EndTurn;
        command_input(Command::SkipTurn)
    }

    fn act(&mut self, game: &Game) -> TickInput {
        self.turn.action_ticks += 1;
        self.ponder();
        if active_unit(game).is_some_and(|unit| unit.motion == Motion::Driving) {
            self.task = BotTask::Pilot;
            return self.pilot(game);
        }
        if let Some(input) = self.disembark(game) {
            return input;
        }
        if self.turn.swinging.is_some() {
            return self.swing(game);
        }
        self.advance_plan(game, &mut Self::think_share(game));
        let hasty = self.turn.action_ticks - self.turn.thinking_since <= THINK_DELAY_TICKS;
        if !self.turn.planned || hasty && !Self::burning(game) {
            return TickInput::default();
        }
        let Some(unit) = active_unit(game) else {
            return TickInput::default();
        };
        if let Some(input) = self.take_pill(game, unit.id) {
            return input;
        }
        if let Some(input) = self.head_for_vehicle(game, unit.id) {
            return input;
        }
        if self.gives_up_alight(unit) {
            return self.end_turn();
        }
        let (destination, shot) = match &self.turn.plan {
            Some(plan) => {
                if let Some(&buttons) = plan.moves.get(self.turn.move_index) {
                    self.turn.move_index += 1;
                    self.state = plan.state;
                    self.step = CodeStep::Move;
                    return buttons_input(buttons);
                }
                (plan.destination, plan.shot)
            }
            None => return self.end_turn(),
        };
        if !self.turn.verified {
            self.turn.verified = true;
            if distance(unit.center(), destination) > DIVERGENCE_CELLS && !self.turn.replanned {
                self.restart_planning();
                self.turn.replanned = true;
                self.step = CodeStep::Assess;
                return TickInput::default();
            }
        }
        let Some(shot) = shot else {
            return self.end_turn();
        };
        self.state = BotState::Aim;
        self.step = CodeStep::Aim;
        if !self.turn.selected {
            self.turn.selected = true;
            return command_input(Command::SelectWeapon(shot.weapon));
        }
        if shot.weapon.spec().uses_fuse && !self.turn.fused {
            self.turn.fused = true;
            return command_input(Command::SetFuse(shot.fuse_seconds));
        }
        if let Some(target) = shot.target
            && !self.turn.targeted
        {
            self.turn.targeted = true;
            return command_input(Command::SetTarget(target));
        }
        if game.charging() && aim_input(unit, &shot).is_some() {
            return self.abort_unsafe_shot(game);
        }
        if unit.facing == shot.facing {
            self.turn.turning = 0;
        } else if self.turn.turning >= TURN_PATIENCE_TICKS {
            return self.give_up_turning(&shot);
        } else {
            self.turn.turning += 1;
        }
        if let Some(input) = aim_input(unit, &shot) {
            return input;
        }
        if self.turn.fire_step == 0
            && self.turn.judgement.is_none()
            && unit.motion != Motion::Grounded
            && self.turn.settle_ticks < SHOT_SETTLE_TICKS
        {
            self.turn.settle_ticks += 1;
            return TickInput::default();
        }
        let from = unit.center();
        let salvo = shot.weapon.spec().shots > 1;
        let due = salvo && self.next_shot_is_due(game, &shot);
        if due || self.turn.checked != Some(from) {
            self.task = BotTask::Check;
            self.step = CodeStep::Check;
            if !shot_is_safe_for(game, &shot, &self.brains, self.level) {
                if !salvo || self.turn.blocked_ticks >= SALVO_PATIENCE_TICKS {
                    return self.abort_unsafe_shot(game);
                }
                self.turn.blocked_ticks += 1;
                self.turn.judgement = None;
                return TickInput::default();
            }
            self.turn.checked = Some(from);
        }
        if self.turn.fire_step == 0 {
            match self.judge(game, &shot) {
                None => {
                    self.step = CodeStep::Forecast;
                    return TickInput::default();
                }
                Some(true) => return self.reject_fatal_shot(&shot),
                Some(false) => {}
            }
        }
        if self.turn.fire_step == 0 {
            self.log.enemy_hp_at_fire = Some(enemy_hp(game, self.player));
            if shot.weapon == WeaponKind::Drill {
                self.log.drilled.push((unit.id, unit.center()));
                if self.turn.sheltering {
                    self.log.resting.push((unit.id, SHELTER_REST_TURNS));
                }
            }
            self.log.remember(shot.weapon);
            if self.turn.stage == Some(TimeStage::First) && shot.swing.is_none() {
                self.log.first_shot = self.turn.intent;
            }
        }
        self.state = BotState::Fire;
        self.step = CodeStep::Fire;
        self.turn.blocked_ticks = 0;
        let input = self.fire(&shot);
        if let Some(swing) = shot.swing {
            self.turn.grappled = true;
            self.turn.swinging = Some(Swinging {
                swing,
                missing: false,
                swung: 0,
                falling: None,
            });
        }
        input
    }

    fn gives_up_alight(&self, unit: &Unit) -> bool {
        self.turn.move_index == 0
            && !self.turn.selected
            && unit.burning_ticks > 0
            && unit.hp <= self.tuning().burning_skip_health
    }

    fn weighs_vehicles(&self, game: &Game) -> bool {
        matches!(self.turn.ride, Ride::Undecided)
            && self.tuning().drives
            && !game.vehicles().is_empty()
            && game.can_board()
    }

    fn consider_vehicles(&mut self, game: &Game, budget: &mut u32) -> bool {
        if self.turn.surveyed || !self.weighs_vehicles(game) {
            return true;
        }
        self.task = BotTask::Survey;
        self.step = CodeStep::Vehicles;
        let survey = match self.turn.survey.take() {
            Some(survey) => Some(survey),
            None => Survey::informed(
                game,
                self.tuning().tick_budget,
                Weights::of(self.tuning()),
                self.priorities(game),
            ),
        };
        let (Some(mut survey), Some(job)) = (survey, self.turn.job.as_mut()) else {
            return true;
        };
        if !survey.advance(game, &job.terrain, budget) {
            self.turn.survey = Some(survey);
            return false;
        }
        job.simulated_ticks += survey.spent();
        self.turn.offer = survey.finish();
        self.turn.surveyed = true;
        true
    }

    fn priorities(&self, game: &Game) -> [i32; TRACKED_PLAYERS] {
        self.opponents
            .priorities(self.player, game, self.traits().grudge_percent)
    }

    fn head_for_vehicle(&mut self, game: &Game, unit: u8) -> Option<TickInput> {
        if matches!(self.turn.ride, Ride::Undecided) {
            self.turn.ride = match self.turn.offer.take() {
                Some(offer) if offer.score > self.turn.best_score => Ride::Walking {
                    vehicle: offer.vehicle,
                    moves: offer.moves,
                    next: 0,
                },
                _ => Ride::Declined,
            };
        }
        match &mut self.turn.ride {
            Ride::Walking {
                vehicle,
                moves,
                next,
            } => {
                if let Some(&buttons) = moves.get(*next) {
                    *next += 1;
                    self.state = BotState::Reposition;
                    self.step = CodeStep::Move;
                    return Some(buttons_input(buttons));
                }
                let reached = game.can_board()
                    && game
                        .vehicle_in_reach(unit)
                        .is_some_and(|near| near.id == *vehicle);
                if reached {
                    self.turn.ride = Ride::Entering;
                    self.step = CodeStep::Move;
                    Some(buttons_input(Buttons::BACKFLIP))
                } else {
                    Some(self.walk_away())
                }
            }
            Ride::Entering => Some(self.walk_away()),
            _ => None,
        }
    }

    fn walk_away(&mut self) -> TickInput {
        self.turn.ride = Ride::Declined;
        self.restart_planning();
        self.turn.thinking_since = self.turn.action_ticks;
        self.turn.replanned = false;
        self.state = BotState::Assess;
        self.step = CodeStep::Assess;
        TickInput::default()
    }

    fn disembark(&mut self, game: &Game) -> Option<TickInput> {
        let Ride::Leaving { waited } = &mut self.turn.ride else {
            return None;
        };
        let landed = active_unit(game).is_some_and(|unit| unit.motion == Motion::Grounded);
        if !landed && *waited < LANDING_MAX_TICKS {
            *waited += 1;
            return Some(TickInput::default());
        }
        Some(self.walk_away())
    }

    fn pilot(&mut self, game: &Game) -> TickInput {
        let Some(unit) = active_unit(game) else {
            return TickInput::default();
        };
        let Some(vehicle) = game.vehicle_of(unit.id) else {
            return self.end_turn();
        };
        if matches!(self.turn.ride, Ride::Leaving { .. }) {
            return self.end_turn();
        }
        if !matches!(self.turn.ride, Ride::Aboard(_)) {
            self.turn.ride = Ride::Aboard(Cockpit::default());
        }
        if vehicle.motion == VehicleMotion::Flying {
            self.state = BotState::Fire;
            self.step = CodeStep::Fire;
            let Ride::Aboard(cockpit) = &mut self.turn.ride else {
                return TickInput::default();
            };
            if vehicle.kind == VehicleKind::Submarine {
                let weights = Weights::of(self.tuning());
                let priorities = self.priorities(game);
                return dive_orders(game, vehicle, unit.id, &priorities, weights);
            }
            return buttons_input(flight_buttons(game, vehicle, unit.player, cockpit));
        }
        if self.turn.action_ticks - self.turn.thinking_since <= THINK_DELAY_TICKS
            || vehicle.motion != VehicleMotion::Grounded
        {
            return TickInput::default();
        }
        match vehicle.kind {
            VehicleKind::Tank => self.man_the_tank(game, unit.id),
            VehicleKind::Helicopter => self.man_the_helicopter(game, unit),
            VehicleKind::Borer => self.step_out(game, unit.id),
            VehicleKind::Submarine => self.man_the_submarine(game, unit),
        }
    }

    fn man_the_tank(&mut self, game: &Game, unit: u8) -> TickInput {
        let priorities = self.priorities(game);
        let budget = self.tuning().tick_budget;
        let weights = Weights::of(self.tuning());
        let drives = self.tuning().drives;
        let (Some(tank), Ride::Aboard(cockpit)) = (game.vehicle_of(unit), &mut self.turn.ride)
        else {
            return TickInput::default();
        };
        if !drives {
            return self.step_out(game, unit);
        }
        if cockpit.aim.is_none() {
            self.step = CodeStep::Aim;
            let mut search = cockpit.search.take().unwrap_or_else(|| {
                Box::new(TankSearch::new(
                    game,
                    tank,
                    unit,
                    cockpit.turned,
                    priorities,
                    budget,
                    weights,
                ))
            });
            if !search.advance(&mut Self::think_share(game)) {
                cockpit.search = Some(search);
                return TickInput::default();
            }
            cockpit.aim = search.best();
            self.simulated_ticks = search.spent();
        }
        let Some(aim) = cockpit.aim.filter(|aim| aim.score > 0) else {
            return self.step_out(game, unit);
        };
        self.state = BotState::Aim;
        self.step = CodeStep::Aim;
        if tank.facing != aim.facing {
            cockpit.turned = Some(aim.facing);
            cockpit.aim = None;
            return buttons_input(facing_button(aim.facing));
        }
        let remaining = aim.tenths - tank.aim_tenths;
        if remaining != 0 {
            if barrel_step(tank.aim_held) > remaining.abs() {
                return TickInput::default();
            }
            let turn = if remaining > 0 {
                Buttons::UP
            } else {
                Buttons::DOWN
            };
            return buttons_input(turn);
        }
        let terrain = cleared_terrain(game);
        if Gunnery::new(game, unit, priorities, budget, weights).score(&terrain, tank) <= 0 {
            cockpit.turned = Some(tank.facing);
            cockpit.aim = None;
            return TickInput::default();
        }
        self.log.enemy_hp_at_fire = Some(enemy_hp(game, self.player));
        self.state = BotState::Fire;
        self.step = CodeStep::Fire;
        buttons_input(Buttons::FIRE)
    }

    fn man_the_helicopter(&mut self, game: &Game, unit: &Unit) -> TickInput {
        let Some(helicopter) = game.vehicle_of(unit.id) else {
            return TickInput::default();
        };
        if !self.tuning().drives {
            return self.step_out(game, unit.id);
        }
        let stranded = game
            .hatch_exit(unit.id)
            .is_none_or(|spot| !safe_exit(game, unit, spot));
        if !stranded && sortie_value(game, &cleared_terrain(game), helicopter, unit.player) == 0 {
            return self.step_out(game, unit.id);
        }
        self.log.enemy_hp_at_fire = Some(enemy_hp(game, self.player));
        self.state = BotState::Fire;
        self.step = CodeStep::Fire;
        buttons_input(Buttons::UP)
    }

    fn man_the_submarine(&mut self, game: &Game, unit: &Unit) -> TickInput {
        let Some(submarine) = game.vehicle_of(unit.id) else {
            return TickInput::default();
        };
        let afloat = submerged(game.world(), submarine.rect());
        if !self.tuning().drives || !afloat || game.shot_fired() {
            return self.step_out(game, unit.id);
        }
        let ashore = game
            .hatch_exit(unit.id)
            .is_some_and(|spot| safe_exit(game, unit, spot));
        if submarine.rounds == 0 && ashore {
            return self.step_out(game, unit.id);
        }
        self.log.enemy_hp_at_fire = Some(enemy_hp(game, self.player));
        self.state = BotState::Fire;
        self.step = CodeStep::Fire;
        buttons_input(Buttons::UP)
    }

    fn step_out(&mut self, game: &Game, unit: u8) -> TickInput {
        let exit = game.hatch_exit(unit).filter(|&spot| {
            !self.tuning().drives
                || active_unit(game).is_some_and(|rider| safe_exit(game, rider, spot))
        });
        if exit.is_none() {
            return self.end_turn();
        }
        self.turn.ride = Ride::Leaving { waited: 0 };
        self.state = BotState::Reposition;
        self.step = CodeStep::Move;
        buttons_input(Buttons::BACKFLIP)
    }

    fn take_pill(&mut self, game: &Game, unit: u8) -> Option<TickInput> {
        match self.turn.pill {
            PillStep::Undecided => {
                if !self.wants_pill(game, unit) {
                    self.turn.pill = PillStep::Done;
                    return None;
                }
                self.turn.pill = PillStep::Selected;
                self.step = CodeStep::Fire;
                Some(command_input(Command::SelectWeapon(WeaponKind::TimePill)))
            }
            PillStep::Selected if game.selected_weapon() != WeaponKind::TimePill => {
                self.turn.pill = PillStep::Done;
                None
            }
            PillStep::Selected => {
                self.turn.pill = PillStep::Fired;
                self.state = BotState::Fire;
                self.step = CodeStep::Fire;
                Some(buttons_input(Buttons::FIRE))
            }
            PillStep::Fired => {
                self.turn.pill = PillStep::Done;
                Some(TickInput::default())
            }
            PillStep::Done => None,
        }
    }

    fn wants_pill(&mut self, game: &Game, unit: u8) -> bool {
        let shot = self.turn.plan.as_ref().and_then(|plan| plan.shot);
        self.tuning().allows(WeaponKind::TimePill)
            && game.ammo(unit, WeaponKind::TimePill) != 0
            && game.time_split().is_none()
            && self.log.turns > PILL_PATIENCE_TURNS
            && shot
                .as_ref()
                .is_some_and(|shot| pill_worthy(shot, self.tuning()))
            && self.rng.chance(self.pill_chance.0, self.pill_chance.1)
    }

    fn swing(&mut self, game: &Game) -> TickInput {
        self.state = BotState::Reposition;
        self.step = CodeStep::Move;
        let grounded = active_unit(game).is_some_and(|unit| unit.motion == Motion::Grounded);
        let Some(swinging) = self.turn.swinging.as_mut() else {
            return TickInput::default();
        };
        if let Some(fallen) = swinging.falling {
            if grounded || fallen >= LANDING_MAX_TICKS {
                self.restart_after_swing();
            } else {
                swinging.falling = Some(fallen + 1);
            }
            return TickInput::default();
        }
        if game.rope().is_none() {
            if swinging.swung > 0 {
                swinging.falling = Some(0);
            } else if swinging.missing {
                self.restart_after_swing();
            } else {
                swinging.missing = true;
            }
            return TickInput::default();
        }
        if swinging.swung < swinging.swing.ticks {
            swinging.swung += 1;
            let side = swinging.swing.side.map_or(Buttons::empty(), facing_button);
            return buttons_input(Buttons::UP | side);
        }
        swinging.falling = Some(0);
        buttons_input(Buttons::JUMP)
    }

    fn restart_after_swing(&mut self) {
        self.restart_planning();
        self.turn.thinking_since = self.turn.action_ticks;
        self.turn.replanned = false;
        self.state = BotState::Assess;
        self.step = CodeStep::Assess;
    }

    fn restart_planning(&mut self) {
        self.turn.planned = false;
        self.turn.plan = None;
        self.turn.scouting = None;
        self.turn.survey = None;
        self.turn.job = None;
        self.turn.move_index = 0;
        self.turn.verified = false;
        self.turn.selected = false;
        self.turn.fused = false;
        self.turn.targeted = false;
        self.turn.checked = None;
        self.turn.judgement = None;
        self.turn.fire_step = 0;
        self.turn.swinging = None;
    }

    fn abort_unsafe_shot(&mut self, game: &Game) -> TickInput {
        if self.turn.fire_step > 0 && !game.charging() {
            return self.end_turn();
        }
        if self.turn.fire_step > 0 {
            self.log.recent.pop();
        }
        self.turn.fire_step = 0;
        let input = self.recover_unsafe_shot();
        if game.charging() && input.commands.is_empty() {
            return command_input(Command::SelectWeapon(game.selected_weapon()));
        }
        input
    }

    fn recover_unsafe_shot(&mut self) -> TickInput {
        let clean = self.turn.clean_shot.take();
        if let Some(plan) = self.turn.plan.as_mut()
            && let Some(shot) = plan.shot.as_mut()
            && let Some(clean) = clean
            && *shot != clean
        {
            *shot = clean;
            self.turn.checked = None;
            self.step = CodeStep::Aim;
            return TickInput::default();
        }
        if self.turn.safety_replans > 0 {
            return self.end_turn();
        }
        self.turn.safety_replans = 1;
        self.turn.wind_forced = true;
        self.turn.replanned = true;
        self.restart_planning();
        self.state = BotState::Assess;
        self.step = CodeStep::Assess;
        TickInput::default()
    }

    fn consult(&mut self, game: &Game, from: CodeStep, plans: &[TurnPlan]) -> Walked {
        let brains = self.brains.clone();
        let brain = brains.level(self.level);
        let facts = Facts {
            game,
            player: self.player,
            fruitless: self.log.fruitless,
            kill_bonus: brain.tuning.kill_bonus,
            plans,
        };
        let read = RefCell::new(Vec::new());
        let walked = brain.graph.walk(from, &|fact| {
            let value = facts.read(fact);
            read.borrow_mut().push(value);
            value
        });
        let mut read = read.into_inner().into_iter();
        for &id in &walked.path {
            if let Some(Block::Test { .. }) = brain.graph.node(id).map(|node| node.block)
                && let Some(value) = read.next()
            {
                self.turn.readings.push((id, value));
            }
            if self.turn.path.last() != Some(&id) {
                self.turn.path.push(id);
            }
        }
        walked
    }

    fn opening_policy(&mut self, game: &Game) -> Policy {
        self.turn.path.clear();
        self.turn.readings.clear();
        let first = self.consult(game, CodeStep::Assess, &[]);
        if first.reached != CodeStep::Vehicles {
            return first.policy;
        }
        first
            .policy
            .then(&self.consult(game, CodeStep::Vehicles, &[]).policy)
    }

    fn cover(&self) -> i32 {
        self.turn.policy.scale(Dial::Cover, self.traits().cover)
    }

    fn plan_options(&mut self, game: &Game) -> PlanOptions {
        let (won, drawn) = self.tuning().wind_known;
        let wind_known = self.turn.wind_forced || won >= drawn || self.rng.chance(won, drawn);
        self.turn.policy = self.opening_policy(game);
        PlanOptions {
            policy: self.turn.policy,
            wind_known,
            allow_moves: !self.turn.replanned,
            grapple_allowed: !self.turn.grappled,
            drill_allowed: !self.log.drill_barred,
            stagnation: self.log.fruitless,
            priorities: self.priorities(game),
            spotted: self.opponents.spotted() && !self.turn.replanned && !self.turn.grappled,
            posture: self.opponents.posture(self.cover(), game),
            recent: self.log.occurrences(),
            banned: self.turn.banned,
        }
    }

    fn scout(&mut self, game: &Game, budget: &mut u32) -> bool {
        if self.turn.job.is_some() {
            return true;
        }
        self.task = BotTask::Reach;
        self.step = CodeStep::Assess;
        let mut scouting = match self.turn.scouting.take() {
            Some(scouting) => scouting,
            None => {
                let options = self.plan_options(game);
                *budget = budget.saturating_sub(COPY_TOLL);
                let brains = self.brains.clone();
                match Scouting::informed(game, self.level, self.personality, options, brains) {
                    Some(scouting) => scouting,
                    None => {
                        self.turn.planned = true;
                        return false;
                    }
                }
            }
        };
        if !scouting.advance(budget) {
            self.turn.scouting = Some(scouting);
            return false;
        }
        self.turn.job = Some(scouting.finish(game));
        self.turn.surveyed = false;
        true
    }

    fn advance_plan(&mut self, game: &Game, budget: &mut u32) {
        if self.turn.planned || !self.scout(game, budget) || !self.consider_vehicles(game, budget) {
            return;
        }
        let Some(mut job) = self.turn.job.take() else {
            return;
        };
        self.task = BotTask::Weapons;
        self.step = CodeStep::Plan;
        if !job.advance(game, budget) {
            self.turn.job = Some(job);
            return;
        }
        self.thinking_ticks = self.turn.action_ticks - self.turn.thinking_since;
        self.simulated_ticks = job.simulated_ticks;
        self.turn.tunneling = job.tunnels();
        self.turn.sheltering = !self.turn.tunneling && job.shelters();
        let plans = job.finish();
        self.turn.best_score = self.best_rival(game, &plans);
        let late = self.consult(game, CodeStep::Plan, &plans);
        self.turn.policy = self.turn.policy.then(&late.policy);
        self.step = CodeStep::Choose;
        self.turn.plan = self.choose(game, plans);
        self.turn.planned = true;
    }

    fn best_rival(&self, game: &Game, plans: &[TurnPlan]) -> i32 {
        let Some(unit) = game.active_unit() else {
            return 0;
        };
        let lethal = kill_score(game, self.player, self.tuning().kill_bonus);
        plans
            .iter()
            .map(|plan| match plan.shot {
                Some(shot) => vehicle_rival_score(plan.score, game.ammo(unit, shot.weapon), lethal),
                None => plan.score,
            })
            .max()
            .unwrap_or(0)
    }

    fn next_shot_is_due(&self, game: &Game, shot: &ShotPlan) -> bool {
        let step = self.turn.fire_step;
        if step == 0 {
            return self
                .turn
                .judgement
                .as_ref()
                .is_none_or(|judgement| game.tick() >= judgement.fire_at);
        }
        let period = if holds_the_trigger(shot) {
            BURST_INTERVAL_TICKS
        } else {
            2
        };
        step <= last_shot_step(shot) && step.is_multiple_of(period)
    }

    fn fire(&mut self, plan: &ShotPlan) -> TickInput {
        let step = self.turn.fire_step;
        self.turn.fire_step += 1;
        fire_input(plan, step)
    }

    #[cfg(test)]
    pub(crate) fn suicidal(&self, game: &Game, shot: &ShotPlan) -> bool {
        if !endangers(shot.weapon) {
            return false;
        }
        let mut judgement = Judgement::new(game, *shot, 0);
        let mut budget = u32::MAX;
        self.weigh(&mut judgement, &mut budget) == Some(true)
    }

    fn judge(&mut self, game: &Game, shot: &ShotPlan) -> Option<bool> {
        if !endangers(shot.weapon) {
            return Some(false);
        }
        let available = game.phase_ticks_left().saturating_sub(shot.power_ticks + 2);
        let previous = self
            .turn
            .judgement
            .take()
            .filter(|judgement| judgement.shot == *shot);
        let delay = match previous {
            None => Some(FORECAST_DELAY_TICKS.min(available)).filter(|&delay| delay > 0),
            Some(judgement) if game.tick() < judgement.fire_at => {
                self.turn.judgement = Some(judgement);
                return None;
            }
            Some(mut judgement) => {
                if let Some(fatal) = self.weigh(&mut judgement, &mut 0) {
                    return Some(fatal);
                }
                extended_delay(judgement.delay, available)
            }
        };
        let Some(delay) = delay else {
            return Some(true);
        };
        self.task = BotTask::Copy;
        self.turn.judgement = Some(Judgement::new(game, *shot, delay));
        None
    }

    fn ponder(&mut self) {
        if let Some(mut judgement) = self.turn.judgement.take() {
            self.task = BotTask::Forecast;
            let mut budget = FORECAST_STEPS_PER_TICK;
            self.weigh(&mut judgement, &mut budget);
            self.forecast_steps += FORECAST_STEPS_PER_TICK - budget;
            self.turn.judgement = Some(judgement);
        }
    }

    fn weigh(&self, judgement: &mut Judgement, budget: &mut u32) -> Option<bool> {
        let Judgement {
            shot,
            fire_at,
            fired,
            idle,
            start,
            step,
            fleeing,
            moves,
            moved,
            sheep_fuse,
            ..
        } = judgement;
        if fired.is_none() && *budget > 0 {
            *budget = budget.saturating_sub(FORECAST_COPY_TOLL);
            *fired = start.clone().map(|game| Run::new(game, self.player));
        }
        let fired = fired.as_mut()?;
        fired.advance(budget, |sim, budget| match sim.phase() {
            Phase::Action => Some(
                match active_unit(sim).and_then(|unit| aim_input(unit, shot)) {
                    Some(_) if sim.charging() => command_input(Command::SelectWeapon(shot.weapon)),
                    Some(input) => input,
                    None if sim.tick() < *fire_at => TickInput::default(),
                    None => {
                        *step += 1;
                        fire_input(shot, *step - 1)
                    }
                },
            ),
            Phase::Retreat => {
                if moves.is_none() {
                    if fleeing.is_none() {
                        *sheep_fuse = sheep_detonation(sim, Weights::of(self.tuning()));
                    }
                    *moves = self.flee(sim, fleeing, *sheep_fuse, budget);
                }
                let planned = moves.as_ref()?;
                *moved += 1;
                let buttons = planned.get(*moved - 1).copied().unwrap_or_default();
                Some(buttons_input(with_detonation(sim, *sheep_fuse, buttons)))
            }
            _ => Some(TickInput::default()),
        });
        if fired.finished()?.is_harmless(shot.weapon) {
            return Some(false);
        }
        if let Some(game) = start.take() {
            *idle = Some(Run::new(game, self.player));
        }
        let idle = idle.as_mut()?;
        idle.advance(budget, |sim, _| {
            Some(if sim.phase() == Phase::Action {
                command_input(Command::SkipTurn)
            } else {
                TickInput::default()
            })
        });
        let idle = idle.finished()?;
        Some(fired.finished()?.is_worse_than(idle, shot.weapon))
    }

    fn reject_fatal_shot(&mut self, shot: &ShotPlan) -> TickInput {
        if self.turn.fatal_replans >= FORECAST_RETRIES {
            return self.end_turn();
        }
        self.turn.fatal_replans += 1;
        self.turn.banned[shot.weapon.index()][shot.facing as usize] = true;
        self.turn.wind_forced = true;
        self.turn.replanned = true;
        self.restart_planning();
        self.turn.thinking_since = self.turn.action_ticks;
        self.state = BotState::Assess;
        self.step = CodeStep::Assess;
        TickInput::default()
    }

    fn give_up_turning(&mut self, shot: &ShotPlan) -> TickInput {
        self.turn.turning = 0;
        self.turn.banned[shot.weapon.index()][shot.facing as usize] = true;
        self.restart_planning();
        self.turn.thinking_since = self.turn.action_ticks;
        self.state = BotState::Assess;
        self.step = CodeStep::Assess;
        TickInput::default()
    }

    fn retreat(&mut self, game: &Game) -> TickInput {
        self.state = BotState::Retreat;
        self.step = CodeStep::Retreat;
        if active_unit(game).is_some_and(|unit| unit.motion == Motion::Driving) {
            return TickInput::default();
        }
        if game.drill().is_some() {
            self.turn.drill_ticks += 1;
            return buttons_input(self.drill_buttons(game));
        }
        self.turn.retreat_ticks += 1;
        if self.turn.retreat_moves.is_none() {
            self.task = BotTask::Retreat;
            self.turn.sheep_fuse = sheep_detonation(game, Weights::of(self.tuning()));
            self.turn.retreat_moves = Some(self.plan_retreat(game, self.turn.sheep_fuse));
        }
        let index = self.turn.retreat_ticks as usize - 1;
        let buttons = self
            .turn
            .retreat_moves
            .as_ref()
            .and_then(|moves| moves.get(index))
            .copied()
            .unwrap_or_default();
        buttons_input(with_detonation(game, self.turn.sheep_fuse, buttons))
    }

    fn drill_buttons(&self, game: &Game) -> Buttons {
        if !self.turn.tunneling {
            return if self.turn.drill_ticks <= BOT_DRILL_TICKS {
                Buttons::DOWN | Buttons::FIRE
            } else {
                Buttons::empty()
            };
        }
        let Some(unit) = active_unit(game) else {
            return Buttons::empty();
        };
        if unit.vel.y > Fx::ZERO {
            return Buttons::empty();
        }
        if game.phase_ticks_left() <= TUNNEL_REST_TICKS {
            return Buttons::empty();
        }
        Environment::new(game, game.world())
            .tunnel_heading(unit)
            .map_or(Buttons::empty(), |heading| {
                heading_buttons(heading) | Buttons::FIRE
            })
    }

    fn plan_retreat(&self, game: &Game, sheep_fuse: Option<u32>) -> Vec<Buttons> {
        let mut unlimited = u32::MAX;
        self.flee(game, &mut None, sheep_fuse, &mut unlimited)
            .unwrap_or_default()
    }

    fn flee(
        &self,
        game: &Game,
        fleeing: &mut Option<Fleeing>,
        sheep_fuse: Option<u32>,
        budget: &mut u32,
    ) -> Option<Vec<Buttons>> {
        let mut current = match fleeing.take() {
            Some(current) => current,
            None => match self.start_fleeing(game, sheep_fuse) {
                Some(current) => current,
                None => return Some(Vec::new()),
            },
        };
        let environment = self.retreat_environment(game, &current.terrain);
        let steps = budget.saturating_mul(RETREAT_STEPS_PER_FORECAST_STEP);
        let mut left = steps;
        let done = current.search.advance(&environment, &mut left);
        *budget = budget.saturating_sub((steps - left).div_ceil(RETREAT_STEPS_PER_FORECAST_STEP));
        if done {
            return Some(current.search.finish(&environment).reach.buttons);
        }
        *fleeing = Some(current);
        None
    }

    fn retreat_environment<'a>(&self, game: &'a Game, terrain: &'a World) -> Environment<'a> {
        let mut environment = Environment::new(game, terrain);
        environment.posture = self.opponents.posture(self.cover(), game);
        environment
    }

    fn start_fleeing(&self, game: &Game, sheep_fuse: Option<u32>) -> Option<Fleeing> {
        let unit = active_unit(game)?;
        let terrain = cleared_terrain(game);
        let environment = self.retreat_environment(game, &terrain);
        let mut threats = environment.predicted_threats(game.projectiles(), MAX_SIM_TICKS);
        threats.extend(self.bomb_threat(unit.center()));
        let clones = Self::walker_blasts(game, &environment, sheep_fuse);
        threats.extend(clones.iter().map(|&(_, blast)| blast.threat));
        let own: Vec<TimedBlast> = clones
            .iter()
            .filter(|&&(player, _)| player == self.player)
            .map(|&(_, blast)| blast)
            .collect();
        let search = RetreatSearch::new(
            &environment,
            unit,
            game.phase_ticks_left(),
            threats,
            self.tuning().simple_retreat,
            own,
        );
        Some(Fleeing { terrain, search })
    }

    fn walker_blasts(
        game: &Game,
        environment: &Environment,
        sheep_fuse: Option<u32>,
    ) -> Vec<(u8, TimedBlast)> {
        game.walkers()
            .iter()
            .map(|walker| {
                let mut walker = walker.clone();
                let last = match walker.kind {
                    WalkerKind::Sheep => sheep_fuse.map(|fuse| {
                        fuse.saturating_sub(SHEEP_TICKS.saturating_sub(walker.ticks_left))
                    }),
                    WalkerKind::Clone => None,
                };
                let mut tick = 1;
                while last.is_none_or(|last| tick < last)
                    && !walker.advance(
                        environment.world,
                        environment.wind,
                        environment.fall_damage,
                        environment.bounds,
                    )
                {
                    tick += 1;
                }
                let threat = Threat {
                    at: walker.body.center(),
                    radius: walker.kind.weapon().spec().radius,
                };
                (walker.body.player, TimedBlast { tick, threat })
            })
            .collect()
    }

    fn bomb_threat(&self, from: IVec2) -> Option<Threat> {
        let shot = self.turn.plan.as_ref()?.shot?;
        (shot.weapon == WeaponKind::AtomicBomb)
            .then_some(shot.target?)
            .map(|at| Threat {
                at,
                radius: shot.weapon.spec().radius.max(distance(from, at)),
            })
    }

    pub fn plan_turn(&mut self, game: &Game) -> Option<TurnPlan> {
        self.simulated_ticks = 0;
        self.turn.scouting = None;
        self.turn.survey = None;
        self.turn.job = None;
        self.turn.planned = false;
        self.turn.plan = None;
        let mut unlimited = u32::MAX;
        self.advance_plan(game, &mut unlimited);
        self.turn.planned = false;
        self.turn.plan.take()
    }

    fn choose(&mut self, game: &Game, mut plans: Vec<TurnPlan>) -> Option<TurnPlan> {
        if self.turn.stage == Some(TimeStage::Second)
            && let Some(first) = self.log.first_shot
        {
            avoid_repeat(&mut plans, first);
        }
        if plans.is_empty() {
            return None;
        }
        for plan in &mut plans {
            if let Some(dial) = Dial::of_state(plan.state) {
                plan.score = self.turn.policy.weigh_plan(dial, plan.score);
            }
        }
        sf_core::sort_by_rank(&mut plans, |plan| [-i64::from(plan.score), 0, 0, 0]);
        let index = match self.whim(game, &plans) {
            Some(index) => index,
            None => self.pick(plans.len().min(self.tuning().top)),
        };
        let mut plan = plans.swap_remove(index);
        self.turn.clean_shot = plan.shot;
        self.turn.intent = plan.shot;
        if let Some(shot) = plan.shot.as_mut() {
            self.add_noise(shot);
        }
        Some(plan)
    }

    fn whim(&mut self, game: &Game, plans: &[TurnPlan]) -> Option<usize> {
        game.active_unit()?;
        let lethal = kill_score(game, self.player, self.tuning().kill_bonus);
        let killing = plans
            .iter()
            .any(|plan| plan.shot.is_some_and(|shot| shot.score >= lethal));
        let retreating = plans.iter().any(|plan| plan.state == BotState::Retreat);
        if killing || retreating || flood_outlook(game) > 0 {
            return None;
        }
        let usual = i32::try_from(self.traits().whim_percent).unwrap_or(i32::MAX);
        let percent = self.turn.policy.scale(Dial::Whim, usual).clamp(0, 100) as u32;
        let tempted = *self
            .turn
            .whim
            .get_or_insert_with(|| self.rng.chance(percent, 100));
        if !tempted {
            return None;
        }
        let favourites: Vec<usize> = WeaponKind::ALL
            .into_iter()
            .filter(|&weapon| self.log.recent.last() != Some(&weapon))
            .filter_map(|weapon| {
                plans.iter().position(|plan| {
                    plan.score > 0
                        && plan
                            .shot
                            .is_some_and(|shot| shot.weapon == weapon && shot.score > 0)
                })
            })
            .collect();
        if favourites.is_empty() {
            return None;
        }
        Some(favourites[self.pick(favourites.len())])
    }

    fn add_noise(&mut self, shot: &mut ShotPlan) {
        if shot.swing.is_some() {
            return;
        }
        let spec = shot.weapon.spec();
        let aim_noise = self.tuning().aim_noise;
        if aim_noise > 0 && matches!(spec.aiming, Aiming::Angle | Aiming::AngleAndPower) {
            let noise = self.rng.range_i32(-aim_noise, aim_noise);
            shot.aim_degrees = (shot.aim_degrees + noise).clamp(AIM_MIN_DEGREES, AIM_MAX_DEGREES);
        }
        let power_noise = self.tuning().power_noise_percent;
        if power_noise > 0 && spec.aiming.charges() {
            let percent = 100 + self.rng.range_i32(-power_noise, power_noise);
            shot.power_ticks =
                (shot.power_ticks as i32 * percent / 100).clamp(1, POWER_TICKS as i32) as u32;
        }
    }

    fn pick(&mut self, count: usize) -> usize {
        self.rng.range_i32(0, count as i32 - 1) as usize
    }
}
