use super::level::{Level, Subject};
use super::mission::{Goal, Mission, Role, Salvo, Signal, Spot, Step, Tip};
use crate::building::{Building, BuildingKind};
use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::{Buttons, Command, TickInput};
use crate::objects::Mine;
use crate::settings::GameSettings;
use crate::time_split::TimeStage;
use crate::tuning::{CALM_TICKS, UNIT_HEIGHT, UNIT_WIDTH};
use crate::unit::{Facing, Motion, Unit};
use crate::vehicle::{Vehicle, VehicleKind, VehicleMotion};
use crate::weapon::{Aiming, Behavior, WeaponKind};
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

pub const PUPIL: u8 = 0;
const COURSE_SEED: u64 = 1;
const STAGE_SIDE: i32 = 24;
const STAGE_SKY: i32 = 26;
const STAGE_GROUND: i32 = 12;
const EMPTY_QUIET_TICKS: u32 = 30;
const EMPTY_SETTLE_TICKS: u32 = 600;
const STRANDED_TICKS: u32 = 1500;
const LULL_TICKS: u32 = 15;
const LONGEST_RETREAT_TICKS: u32 = 600;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Defeat {
    Dead,
    Hurt,
    Stuck,
    Empty,
    OutOfTurns,
    Wrecked,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    Lost(Defeat),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Target,
    Zone,
    Work,
    Brush,
    Blast,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub area: IRect,
    pub kind: MarkKind,
}

#[derive(Clone)]
pub struct Course {
    mission: &'static Mission,
    level: Level,
    game: Game,
    stage: IRect,
    step: usize,
    outcome: Option<Outcome>,
    ended_ticks: u32,
    heading: Buttons,
    quiet: u32,
    stranded: u32,
    stranded_step: usize,
    closest: i32,
    acting: bool,
    turns_begun: u8,
    shots: u8,
    spent_ticks: u32,
}

fn standing(world: &World, spot: Spot, (width, height): (i32, i32)) -> IVec2 {
    let blocked = |y| world.rect_blocked(IRect::from_pos_size(spot.x, y, width, height));
    let y = (spot.y..world.height())
        .find(|&y| blocked(y + 1))
        .unwrap_or(spot.y);
    IVec2 { x: spot.x, y }
}

fn staged(mission: &Mission) -> Game {
    let settings = mission.settings();
    let world = mission.world();
    let players = mission.others.len() + 1;
    let hp = settings.unit_hp;
    let mut game = Game::with_spawns(settings, players, &world, COURSE_SEED, &[]);
    let cast = std::iter::once((mission.start, mission.health.unwrap_or(hp)))
        .chain(mission.others.iter().map(|actor| (actor.spot, actor.hp)));
    game.units = cast
        .enumerate()
        .map(|(id, (spot, hp))| {
            let feet = standing(&world, spot, (UNIT_WIDTH, UNIT_HEIGHT));
            let mut unit = Unit::new(id as u8, id as u8, feet, hp);
            unit.motion = Motion::Grounded;
            if spot.x > mission.start.x {
                unit.facing = Facing::Left;
            }
            unit
        })
        .collect();
    game.mines = mission
        .mines
        .iter()
        .map(|spot| Mine {
            pos: IVec2 {
                x: spot.x,
                y: spot.y,
            },
            owner: PUPIL,
            arm_ticks: 0,
            fuse: None,
        })
        .collect();
    if let Some((kind, spot)) = mission.vehicle
        && game
            .spawn_vehicle(kind, standing(&world, spot, kind.size()))
            .is_some()
    {
        for vehicle in &mut game.vehicles {
            vehicle.motion = VehicleMotion::Grounded;
        }
        game.float_vehicles();
    }
    for &(kind, spot) in mission.buildings {
        let top_left = standing(&world, spot, kind.size());
        game.add_building(kind, 1, top_left, Facing::Left);
    }
    for building in &mut game.buildings {
        building.grounded = true;
    }
    game.last_player = Some(players as u8 - 1);
    game.player_weapons[usize::from(PUPIL)] = mission.weapon();
    game.start_turn();
    for (index, actor) in mission.others.iter().enumerate() {
        if let Role::Gunner(salvo) = actor.role {
            let gunner = index + 1;
            game.player_weapons[gunner] = salvo.weapon();
            game.ammo[gunner][salvo.weapon().index()] = 1;
        }
    }
    game.wind = mission.wind;
    game.enter_action();
    game
}

fn stage_of(mission: &Mission, game: &Game) -> IRect {
    let goals = mission.steps.iter().filter_map(|step| step.goal.area());
    let action = game
        .units()
        .iter()
        .map(Unit::rect)
        .chain(game.buildings().iter().map(Building::rect))
        .chain(game.vehicles().iter().map(Vehicle::rect))
        .chain(goals)
        .chain(std::iter::once(mission.landmark))
        .fold(IRect::EMPTY, |whole, part| whole.union(&part));
    IRect::new(
        action.min_x - STAGE_SIDE,
        action.min_y - STAGE_SKY,
        action.max_x + STAGE_SIDE,
        action.max_y + STAGE_GROUND,
    )
    .intersect(&game.world().bounds())
}

impl Course {
    pub fn new(subject: Subject, level: Level) -> Course {
        Course::over(Mission::of(subject, level), level)
    }

    fn over(mission: &'static Mission, level: Level) -> Course {
        let game = staged(mission);
        Course {
            mission,
            level,
            quiet: 0,
            stranded: 0,
            stranded_step: 0,
            closest: i32::MAX,
            stage: stage_of(mission, &game),
            game,
            step: 0,
            outcome: None,
            ended_ticks: 0,
            heading: Buttons::empty(),
            acting: true,
            turns_begun: 1,
            shots: 0,
            spent_ticks: 0,
        }
    }

    pub fn mission(&self) -> &'static Mission {
        self.mission
    }

    pub fn level(&self) -> Level {
        self.level
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    pub fn stage(&self) -> IRect {
        self.stage
    }

    pub fn step(&self) -> usize {
        self.step
    }

    pub fn current(&self) -> Option<&'static Step> {
        self.mission.steps.get(self.step)
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    pub fn ended_ticks(&self) -> u32 {
        self.ended_ticks
    }

    pub fn tick(&mut self, human: TickInput) {
        self.ended_ticks += u32::from(self.outcome.is_some());
        if self.game.phase() == Phase::RoundOver && self.game.phase_ticks_left() <= 1 {
            return;
        }
        let input = self.input(human);
        let held = self.outcome.is_none()
            && self.game.phase() == Phase::Action
            && self.game.active_player() == Some(PUPIL);
        self.spent_ticks += u32::from(held);
        let seen = self.game.events.len();
        self.wait_for_the_shot();
        self.game.step(&input);
        self.end_the_lull();
        let fresh = self.game.events[seen..].to_vec();
        if self.outcome.is_none() {
            self.count_shots(&fresh);
        }
        self.pass_idle_turns();
        self.hand_back_the_weapon();
        self.count_turns(seen);
        self.game.wind = self.mission.wind;
        self.game
            .events
            .retain(|event| !matches!(event, GameEvent::RoundOver { .. }));
        if self.outcome.is_none() {
            self.outcome = self.judge(&fresh);
        }
    }

    fn wait_for_the_shot(&mut self) {
        let pending = self.something_is_under_way();
        let game = &mut self.game;
        let expiring = game.phase == Phase::Retreat
            && game.active_player == Some(PUPIL)
            && game.phase_elapsed + 1 >= game.phase_limit
            && game.phase_limit < LONGEST_RETREAT_TICKS;
        if expiring && pending {
            game.phase_limit += 1;
        }
    }

    fn something_is_under_way(&self) -> bool {
        let game = &self.game;
        let settling =
            game.calm < LULL_TICKS || !game.world().liquids_at_rest() && game.calm < CALM_TICKS;
        game.moving_besides_sheep_and_rope()
            || game.strike_ticks_left() > 0
            || game.landing_ticks_left() > 0
            || !game.holds_a_sheep_or_a_rope() && settling
    }

    fn end_the_lull(&mut self) {
        let game = &self.game;
        let retreat_over = match game.phase() {
            Phase::Retreat if !self.pupil().shielded && !self.others_play_next() => {
                if game.phase_elapsed < LULL_TICKS {
                    return;
                }
                game.phase_elapsed >= GameSettings::ticks(game.settings.retreat_seconds)
            }
            Phase::Resolve => true,
            _ => return,
        };
        let rested = game.at_rest_for(LULL_TICKS) && game.world().liquids_at_rest();
        let waited_enough = retreat_over && game.at_rest_for(CALM_TICKS);
        if !rested && !waited_enough {
            return;
        }
        if self.game.phase() == Phase::Retreat {
            self.game.enter_resolve();
        }
        self.game.finish_resolve();
    }

    fn count_shots(&mut self, fresh: &[GameEvent]) {
        let fired = fresh.iter().filter(|event| match **event {
            GameEvent::WeaponFired { unit, weapon } => unit == PUPIL && self.pulled_for(weapon),
            GameEvent::VehicleFired { unit, .. } => unit == PUPIL,
            _ => false,
        });
        let count = u8::try_from(fired.count()).unwrap_or(u8::MAX);
        self.shots = self.shots.saturating_add(count);
    }

    fn pulled_for(&self, weapon: WeaponKind) -> bool {
        weapon.behavior() != Behavior::Burst || self.game.shots_left + 1 == weapon.spec().shots
    }

    pub fn stars(&self) -> u8 {
        match self.outcome {
            Some(Outcome::Lost(_)) => 0,
            _ => self.mission.par.stars(self.shots, self.spent_ticks),
        }
    }

    fn count_turns(&mut self, seen: usize) {
        let acting = self.game.phase() == Phase::Action && self.game.active_player() == Some(PUPIL);
        let started = self.game.events[seen..].iter().any(
            |event| matches!(event, GameEvent::TurnStarted { player, .. } if *player == PUPIL),
        );
        if acting && (!self.acting || started) {
            self.turns_begun = self.turns_begun.saturating_add(1);
        }
        self.acting = acting;
    }

    pub fn turns_left(&self) -> Option<u8> {
        self.mission
            .turns
            .map(|turns| (turns + 1).saturating_sub(self.turns_begun))
    }

    fn out_of_turns(&self) -> bool {
        self.turns_left() == Some(0)
    }

    fn scuttling(&self) -> bool {
        matches!(
            self.current().map(|step| step.goal),
            Some(Goal::See(Signal::Scuttled, _))
        )
    }

    fn wrecked(&self) -> bool {
        self.mission.vehicle.is_some() && self.game.vehicles().is_empty() && !self.scuttling()
    }

    pub fn role(&self, player: u8) -> Option<Role> {
        let index = usize::from(player).checked_sub(1)?;
        self.mission.others.get(index).map(|actor| actor.role)
    }

    fn input(&mut self, human: TickInput) -> TickInput {
        let Some(player) = self.game.active_player() else {
            return TickInput::default();
        };
        if player == PUPIL {
            return self.allowed(human);
        }
        if self.game.phase() != Phase::Action {
            return TickInput::default();
        }
        let ticks = match self.role(player) {
            Some(Role::Walker { ticks }) => ticks,
            Some(Role::Gunner(salvo)) => return self.fire_salvo(salvo),
            _ => return TickInput::default(),
        };
        if self.game.phase_elapsed == 0 {
            self.heading = self.next_heading(player);
        }
        if self.game.phase_elapsed < ticks {
            return TickInput {
                buttons: self.heading,
                commands: Vec::new(),
            };
        }
        TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SkipTurn],
        }
    }

    fn fire_salvo(&self, salvo: Salvo) -> TickInput {
        let elapsed = self.game.phase_elapsed;
        let mut input = TickInput::default();
        match salvo {
            Salvo::Rocket { charge, .. } if (1..=charge).contains(&elapsed) => {
                input.buttons = Buttons::FIRE;
            }
            Salvo::Strike if elapsed == 0 => {
                input
                    .commands
                    .push(Command::SetTarget(self.pupil().center()));
            }
            Salvo::Strike if elapsed == 1 => input.buttons = Buttons::FIRE,
            _ => {}
        }
        input
    }

    fn armed(&self, player: u8) -> bool {
        let Some(Role::Gunner(salvo)) = self.role(player) else {
            return false;
        };
        self.game.units[usize::from(player)].alive && self.game.ammo(player, salvo.weapon()) != 0
    }

    fn takes_a_turn(&self, player: u8) -> bool {
        let walks = matches!(self.role(player), Some(Role::Walker { .. }));
        walks && self.game.units[usize::from(player)].alive || self.armed(player)
    }

    fn others_play_next(&self) -> bool {
        (1..=self.mission.others.len() as u8).any(|player| self.takes_a_turn(player))
    }

    fn under_threat(&self) -> bool {
        (1..=self.mission.others.len() as u8).any(|player| self.armed(player))
    }

    fn allowed(&self, mut human: TickInput) -> TickInput {
        let on_foot = matches!(self.mission.subject, Subject::Vehicle(_))
            && self.pupil().motion != Motion::Driving;
        if on_foot {
            human.buttons.remove(Buttons::FIRE);
            human.commands.retain(|command| {
                !matches!(command, Command::SelectWeapon(_) | Command::SetTarget(_))
            });
        }
        human
    }

    fn next_heading(&self, player: u8) -> Buttons {
        let home = self.mission.others[usize::from(player) - 1].spot.x;
        let away = self.game.units[usize::from(player)].rect().min_x;
        if away >= home {
            Buttons::LEFT
        } else {
            Buttons::RIGHT
        }
    }

    fn pass_idle_turns(&mut self) {
        for _ in 0..=self.mission.others.len() {
            if self.game.phase() != Phase::TurnIntro || !self.pupil().alive {
                return;
            }
            let player = self.game.active_player().unwrap_or(PUPIL);
            if player == PUPIL || self.takes_a_turn(player) {
                self.take_aim(player);
                self.game.enter_action();
                return;
            }
            self.game.start_turn();
        }
    }

    fn take_aim(&mut self, player: u8) {
        if let Some(Role::Gunner(Salvo::Rocket { degrees, .. })) = self.role(player) {
            self.game.units[usize::from(player)].aim_degrees = degrees;
        }
    }

    fn hand_back_the_weapon(&mut self) {
        let game = &mut self.game;
        let armed = game.ammo(PUPIL, game.selected_weapon) != 0;
        let ready = game.phase() == Phase::Action
            && game.active_player() == Some(PUPIL)
            && game.rope.is_none()
            && !game.shot_fired;
        if ready && !armed {
            let owed = [Some(self.mission.weapon()), self.mission.also]
                .into_iter()
                .flatten()
                .find(|&weapon| game.ammo(PUPIL, weapon) != 0);
            if let Some(weapon) = owed {
                game.select_weapon(weapon, Buttons::empty());
            }
        }
    }

    pub fn other_weapon(&self) -> Option<WeaponKind> {
        let second = self.mission.also.filter(|_| self.mission.swaps_weapons())?;
        let other = if self.game.selected_weapon() == self.mission.weapon() {
            second
        } else {
            self.mission.weapon()
        };
        (self.game.ammo(PUPIL, other) != 0).then_some(other)
    }

    pub fn pupil(&self) -> &Unit {
        &self.game.units[usize::from(PUPIL)]
    }

    fn judge(&mut self, fresh: &[GameEvent]) -> Option<Outcome> {
        let settled = self.game.time_split().is_none();
        if settled && !self.pupil().alive {
            return Some(Outcome::Lost(Defeat::Dead));
        }
        if self.wrecked() {
            return Some(Outcome::Lost(Defeat::Wrecked));
        }
        let hurt = |event: &GameEvent| matches!(event, GameEvent::UnitDamaged { unit, .. } if *unit == PUPIL);
        if self.mission.unhurt && fresh.iter().any(hurt) {
            return Some(Outcome::Lost(Defeat::Hurt));
        }
        while let Some(step) = self.current() {
            if !self.reached(step.goal, fresh) {
                break;
            }
            self.step += 1;
        }
        if self.current().is_none() {
            return Some(Outcome::Won);
        }
        let stuck = self.game.phase() == Phase::RoundOver || self.guide_lost();
        if settled && stuck {
            return Some(Outcome::Lost(Defeat::Stuck));
        }
        match self.mission.vehicle {
            Some(_) => self
                .out_of_turns()
                .then_some(Outcome::Lost(Defeat::OutOfTurns)),
            None => self.spent().then_some(Outcome::Lost(Defeat::Empty)),
        }
    }

    fn striker(&self) -> crate::weapon::WeaponKind {
        self.mission.also.unwrap_or(self.mission.weapon())
    }

    pub fn ammo_left(&self) -> Option<u8> {
        (self.mission.ammo >= 0).then(|| self.game.ammo(PUPIL, self.striker()).max(0) as u8)
    }

    fn count_stranded(&mut self, empty: bool) {
        if !empty || self.stranded_step != self.step {
            self.stranded = 0;
            self.stranded_step = self.step;
            self.closest = i32::MAX;
        }
        if !empty {
            return;
        }
        let gap = self.gap_to_goal();
        if let Some(gap) = gap.filter(|&gap| gap < self.closest) {
            self.closest = gap;
            self.stranded = 0;
        }
        self.stranded += 1;
    }

    fn gap_to_goal(&self) -> Option<i32> {
        let area = self.current()?.goal.area()?;
        let at = self.pupil().center();
        let across = (area.min_x - at.x).max(at.x - area.max_x).max(0);
        let down = (area.min_y - at.y).max(at.y - area.max_y).max(0);
        Some(across + down)
    }

    fn spent(&mut self) -> bool {
        let needs_a_shot = self
            .current()
            .is_some_and(|step| step.goal == Goal::Destroy || step.tips.contains(&Tip::Fire));
        let striker = self.striker();
        let trap_armed = striker == WeaponKind::Mine && !self.game.mines().is_empty();
        let guarded = striker == WeaponKind::Bubble && self.pupil().shielded;
        let empty = self.game.ammo(PUPIL, striker) == 0
            && self.game.time_split().is_none()
            && !self.game.salvo_under_way()
            && !self.under_threat();
        let idle = empty
            && needs_a_shot
            && !trap_armed
            && !guarded
            && !self.game.in_motion()
            && !self.sentry_on_watch();
        self.quiet = if idle { self.quiet + 1 } else { 0 };
        self.count_stranded(empty);
        let settled = self.game.world().is_settled() || self.quiet >= EMPTY_SETTLE_TICKS;
        let given_up = self.stranded >= STRANDED_TICKS && !self.game.in_motion();
        given_up || self.quiet >= EMPTY_QUIET_TICKS && settled
    }

    fn sentry_on_watch(&self) -> bool {
        self.game.buildings().iter().any(|building| {
            let armed = match building.kind {
                BuildingKind::Turret => building.charges > 0,
                BuildingKind::Tesla => building.turns_left > 0,
                BuildingKind::Interceptor | BuildingKind::Fan => false,
            };
            building.owner == PUPIL && armed
        })
    }

    fn guide_lost(&self) -> bool {
        self.cast()
            .any(|(role, unit)| role == Role::Guide && !unit.alive)
    }

    fn cast(&self) -> impl Iterator<Item = (Role, &Unit)> {
        self.mission
            .others
            .iter()
            .map(|actor| actor.role)
            .zip(self.game.units.iter().skip(1))
    }

    fn targets(&self) -> impl Iterator<Item = &Unit> {
        self.cast()
            .filter(|(role, _)| *role != Role::Guide)
            .map(|(_, unit)| unit)
    }

    fn reached(&self, goal: Goal, fresh: &[GameEvent]) -> bool {
        match goal {
            Goal::Destroy => {
                self.game.time_split().is_none() && self.targets().all(|unit| !unit.alive)
            }
            Goal::Reach(area) => {
                let afoot = matches!(self.pupil().motion, Motion::Grounded | Motion::Drilling);
                let aboard = self.pupil().motion == Motion::Driving;
                let arrived = if self.mission.vehicle.is_some() {
                    aboard
                } else {
                    afoot
                };
                arrived && self.pupil_in(area)
            }
            Goal::See(Signal::Landed, Some(area)) => self.game.vehicles().iter().any(|vehicle| {
                let at = vehicle.center();
                vehicle.motion == VehicleMotion::Grounded
                    && vehicle.driver.is_none_or(|driver| driver == PUPIL)
                    && area.contains(at.x, at.y)
            }),
            Goal::See(Signal::Scuttled, Some(area)) => {
                self.game.vehicles().is_empty() && self.pupil_in(area)
            }
            Goal::AtLeast(area, material, cells) => self.count(area, material) >= cells,
            Goal::See(Signal::BuildingRaised, area) => fresh
                .iter()
                .any(|event| self.raised_by_the_pupil(event, area)),
            Goal::See(signal, area) => fresh.iter().any(|event| seen(event, signal, area)),
            Goal::Outlast => !self.under_threat() && !self.game.in_motion(),
        }
    }

    fn raised_by_the_pupil(&self, event: &GameEvent, area: Option<IRect>) -> bool {
        let GameEvent::BuildingPlaced { id, x, y } = *event else {
            return false;
        };
        let own = self
            .game
            .buildings()
            .iter()
            .any(|building| building.id == id && building.owner == PUPIL);
        own && area.is_none_or(|area| area.contains(x, y))
    }

    fn pupil_in(&self, area: IRect) -> bool {
        let center = self.pupil().center();
        area.contains(center.x, center.y)
    }

    fn count(&self, area: IRect, wanted: Material) -> u32 {
        self.game
            .world()
            .count_in_rect(area, |material| material == wanted)
    }

    pub fn progress(&self) -> Option<(u32, u32)> {
        match self.current()?.goal {
            Goal::Destroy => {
                let down = self.targets().filter(|unit| !unit.alive).count();
                Some((down as u32, self.targets().count() as u32))
            }
            Goal::AtLeast(area, material, cells) => {
                Some((self.count(area, material).min(cells), cells))
            }
            Goal::Reach(_) | Goal::See(..) | Goal::Outlast => None,
        }
    }

    pub fn tips(&self) -> Vec<Tip> {
        let playing = self.outcome.is_none() && self.game.active_player() == Some(PUPIL);
        let Some(step) = self.current().filter(|_| playing) else {
            return Vec::new();
        };
        let boards = step.tips.contains(&Tip::Board)
            && !matches!(step.goal, Goal::See(Signal::Scuttled, _))
            && self.hatch_open();
        step.tips
            .iter()
            .copied()
            .filter(|tip| self.helps(*tip) && !(boards && *tip == Tip::Move))
            .collect()
    }

    fn hatch_open(&self) -> bool {
        self.game.can_board() && self.game.vehicle_in_reach(PUPIL).is_some()
    }

    fn helps(&self, tip: Tip) -> bool {
        let spec = self.game.selected_weapon().spec();
        match (self.game.phase(), self.pupil().motion) {
            (Phase::TimeChoice, _) => tip == Tip::Compare,
            (phase, Motion::Driving) => self.helps_aboard(phase, tip),
            _ if self.game.drill().is_some() => tip == Tip::Dig,
            (_, Motion::Roped) => matches!(tip, Tip::Swing | Tip::Reel | Tip::Release),
            (Phase::Retreat, _) => matches!(tip, Tip::Move | Tip::Jump),
            (Phase::Action, _) => match tip {
                Tip::Move | Tip::Jump => true,
                Tip::Fire => self.mission.vehicle.is_none(),
                Tip::Board => self.hatch_open(),
                Tip::Switch => self.other_weapon().is_some(),
                Tip::Aim => {
                    self.mission.vehicle.is_none()
                        && matches!(
                            spec.aiming,
                            Aiming::Angle | Aiming::AngleAndPower | Aiming::TargetAndPower
                        )
                }
                Tip::Fuse => spec.uses_fuse,
                Tip::Point => spec.aiming.needs_target(),
                Tip::Dig
                | Tip::Swing
                | Tip::Reel
                | Tip::Release
                | Tip::Compare
                | Tip::Drive
                | Tip::Fly
                | Tip::Leave => false,
            },
            _ => false,
        }
    }

    fn helps_aboard(&self, phase: Phase, tip: Tip) -> bool {
        let Some(vehicle) = self.game.vehicle_of(PUPIL) else {
            return false;
        };
        let tank = vehicle.kind == VehicleKind::Tank;
        let helicopter = vehicle.kind == VehicleKind::Helicopter;
        let diving = self.game.dive_in_hand().is_some();
        let manoeuvring = matches!(phase, Phase::Action | Phase::Retreat);
        if vehicle.kind == VehicleKind::Submarine {
            return match tip {
                Tip::Fly | Tip::Point | Tip::Fire => diving,
                Tip::Leave => manoeuvring,
                _ => false,
            };
        }
        match tip {
            Tip::Drive => !helicopter && manoeuvring,
            Tip::Fly => helicopter && phase == Phase::Action,
            Tip::Aim => tank && phase == Phase::Action,
            Tip::Fire => phase == Phase::Action && (!tank || !self.game.shot_fired),
            Tip::Leave => manoeuvring,
            _ => false,
        }
    }

    pub fn marks(&self) -> Vec<Mark> {
        let Some(step) = self.current().filter(|_| self.outcome.is_none()) else {
            return Vec::new();
        };
        let mark = |area, kind| vec![Mark { area, kind }];
        match step.goal {
            Goal::See(Signal::Boarded, _) => self
                .game
                .vehicles()
                .iter()
                .map(|vehicle| Mark {
                    area: vehicle.rect(),
                    kind: MarkKind::Work,
                })
                .collect(),
            Goal::See(Signal::Landed | Signal::Scuttled, Some(area)) => mark(area, MarkKind::Zone),
            Goal::Destroy | Goal::See(_, None) => self
                .targets()
                .filter(|unit| unit.alive)
                .map(|unit| Mark {
                    area: unit.rect(),
                    kind: MarkKind::Target,
                })
                .collect(),
            Goal::Reach(area) => mark(area, MarkKind::Zone),
            Goal::Outlast => mark(self.mission.landmark, MarkKind::Zone),
            Goal::AtLeast(area, ..) | Goal::See(_, Some(area)) => mark(area, MarkKind::Work),
        }
    }
}

fn seen(event: &GameEvent, signal: Signal, area: Option<IRect>) -> bool {
    match (event, signal) {
        (GameEvent::MinePlaced { x, y }, Signal::MinePlaced) => {
            area.is_none_or(|area| area.contains(*x, *y))
        }
        (GameEvent::ShieldHit { unit }, Signal::ShieldHeld) => *unit == PUPIL,
        (GameEvent::TimePillTaken { .. }, Signal::PillTaken) => true,
        (GameEvent::BuildingDestroyed { .. }, Signal::BuildingWrecked) => true,
        (GameEvent::TimeRewound { stage }, Signal::FirstFutureSeen) => *stage == TimeStage::Second,
        (GameEvent::TimeRewound { stage }, Signal::SecondFutureSeen) => *stage == TimeStage::Choice,
        (GameEvent::VehicleEntered { unit, .. }, Signal::Boarded) => *unit == PUPIL,
        (GameEvent::FlightEnded { .. }, Signal::Landed) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mission_keeps_its_wind_and_turn_length_from_turn_to_turn() {
        let rocket = Subject::Weapon(WeaponKind::Rocket);
        let windy: &'static Mission = Box::leak(Box::new(Mission {
            wind: 6,
            seconds: 60,
            ..*Mission::of(rocket, Level::Easy)
        }));
        let mut course = Course::over(windy, Level::Easy);
        let mut turns = 0;
        for _ in 0..3000 {
            assert_eq!(course.game().wind(), 6);
            let acting = course.game().phase() == Phase::Action;
            let commands = if acting && course.game().phase_elapsed == 0 {
                turns += 1;
                vec![Command::SkipTurn]
            } else {
                Vec::new()
            };
            course.tick(TickInput {
                buttons: Buttons::empty(),
                commands,
            });
        }
        assert!(turns > 1);
        assert_eq!(course.game().settings().turn_seconds, 60);
    }
}
