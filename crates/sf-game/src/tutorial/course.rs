use super::mission::{Goal, Mission, Role, Signal, Spot, Step, Tip};
use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::{Buttons, Command, TickInput};
use crate::objects::Mine;
use crate::time_split::TimeStage;
use crate::tuning::{UNIT_HEIGHT, UNIT_WIDTH};
use crate::unit::{Facing, Motion, Unit};
use crate::weapon::{Aiming, WeaponKind};
use sf_core::{IRect, IVec2};
use sf_sim::{Material, World};

pub const PUPIL: u8 = 0;
const COURSE_SEED: u64 = 1;
const STAGE_SIDE: i32 = 24;
const STAGE_SKY: i32 = 26;
const STAGE_GROUND: i32 = 12;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Defeat {
    Dead,
    Hurt,
    Stuck,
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
    game: Game,
    stage: IRect,
    step: usize,
    outcome: Option<Outcome>,
    ended_ticks: u32,
    heading: Buttons,
}

fn standing(world: &World, spot: Spot) -> IVec2 {
    let blocked = |y| world.rect_blocked(IRect::from_pos_size(spot.x, y, UNIT_WIDTH, UNIT_HEIGHT));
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
    let cast = std::iter::once((mission.start, hp))
        .chain(mission.others.iter().map(|actor| (actor.spot, actor.hp)));
    game.units = cast
        .enumerate()
        .map(|(id, (spot, hp))| {
            let mut unit = Unit::new(id as u8, id as u8, standing(&world, spot), hp);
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
    game.last_player = Some(players as u8 - 1);
    game.player_weapons[usize::from(PUPIL)] = mission.weapon;
    game.start_turn();
    game.enter_action();
    game
}

fn stage_of(mission: &Mission, game: &Game) -> IRect {
    let goals = mission.steps.iter().filter_map(|step| step.goal.area());
    let action = game
        .units()
        .iter()
        .map(Unit::rect)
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
    pub fn new(weapon: WeaponKind) -> Course {
        let mission = Mission::of(weapon);
        let game = staged(mission);
        Course {
            mission,
            stage: stage_of(mission, &game),
            game,
            step: 0,
            outcome: None,
            ended_ticks: 0,
            heading: Buttons::empty(),
        }
    }

    pub fn mission(&self) -> &'static Mission {
        self.mission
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
        let seen = self.game.events.len();
        self.game.step(&input);
        let fresh = self.game.events[seen..].to_vec();
        self.pass_idle_turns();
        self.hand_back_the_weapon();
        self.game
            .events
            .retain(|event| !matches!(event, GameEvent::RoundOver { .. }));
        if self.outcome.is_none() {
            self.outcome = self.judge(&fresh);
        }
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
            return human;
        }
        let Some(Role::Walker { ticks }) = self.role(player) else {
            return TickInput::default();
        };
        if self.game.phase() != Phase::Action {
            return TickInput::default();
        }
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
            if player == PUPIL || matches!(self.role(player), Some(Role::Walker { .. })) {
                self.game.enter_action();
                return;
            }
            self.game.start_turn();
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
            game.select_weapon(self.mission.weapon, Buttons::empty());
        }
    }

    pub fn pupil(&self) -> &Unit {
        &self.game.units[usize::from(PUPIL)]
    }

    fn judge(&mut self, fresh: &[GameEvent]) -> Option<Outcome> {
        let settled = self.game.time_split().is_none();
        if settled && !self.pupil().alive {
            return Some(Outcome::Lost(Defeat::Dead));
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
        (settled && stuck).then_some(Outcome::Lost(Defeat::Stuck))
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
                let unit = self.pupil();
                let center = unit.center();
                matches!(unit.motion, Motion::Grounded | Motion::Drilling)
                    && area.contains(center.x, center.y)
            }
            Goal::AtLeast(area, material, cells) => self.count(area, material) >= cells,
            Goal::See(signal, area) => fresh.iter().any(|event| seen(event, signal, area)),
        }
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
            Goal::Reach(_) | Goal::See(..) => None,
        }
    }

    pub fn tips(&self) -> Vec<Tip> {
        let playing = self.outcome.is_none() && self.game.active_player() == Some(PUPIL);
        let Some(step) = self.current().filter(|_| playing) else {
            return Vec::new();
        };
        step.tips
            .iter()
            .copied()
            .filter(|tip| self.helps(*tip))
            .collect()
    }

    fn helps(&self, tip: Tip) -> bool {
        let spec = self.game.selected_weapon().spec();
        match (self.game.phase(), self.pupil().motion) {
            (Phase::TimeChoice, _) => tip == Tip::Compare,
            (_, Motion::Drilling) => tip == Tip::Dig,
            (_, Motion::Roped) => matches!(tip, Tip::Swing | Tip::Reel | Tip::Release),
            (Phase::Retreat, _) => matches!(tip, Tip::Move | Tip::Jump),
            (Phase::Action, _) => match tip {
                Tip::Move | Tip::Jump | Tip::Fire => true,
                Tip::Aim => matches!(
                    spec.aiming,
                    Aiming::Angle | Aiming::AngleAndPower | Aiming::TargetAndPower
                ),
                Tip::Fuse => spec.uses_fuse,
                Tip::Point => spec.aiming.needs_target(),
                Tip::Dig | Tip::Swing | Tip::Reel | Tip::Release | Tip::Compare => false,
            },
            _ => false,
        }
    }

    pub fn marks(&self) -> Vec<Mark> {
        let Some(step) = self.current().filter(|_| self.outcome.is_none()) else {
            return Vec::new();
        };
        let mark = |area, kind| vec![Mark { area, kind }];
        match step.goal {
            Goal::Destroy | Goal::See(_, None) => self
                .targets()
                .filter(|unit| unit.alive)
                .map(|unit| Mark {
                    area: unit.rect(),
                    kind: MarkKind::Target,
                })
                .collect(),
            Goal::Reach(area) => mark(area, MarkKind::Zone),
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
        (GameEvent::TimeRewound { stage }, Signal::FirstFutureSeen) => *stage == TimeStage::Second,
        (GameEvent::TimeRewound { stage }, Signal::SecondFutureSeen) => *stage == TimeStage::Choice,
        _ => false,
    }
}
