use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::TickInput;
use crate::time_split::TimeStage;
use crate::tuning::BURN_TICKS;
use crate::weapon::{Behavior, WeaponKind};
use sf_profile::Name;

pub const SURVIVAL_MARGIN: i32 = 2;
pub const AFTERMATH_TICKS: u32 = 2 * BURN_TICKS;
pub const FORECAST_MAX_TICKS: u32 = 3_000;
pub const CELLS_PER_FORECAST_STEP: u32 = 4_000;

#[derive(Debug, Default)]
pub(crate) struct Forecast {
    dead: Vec<(u8, bool)>,
    weak: Vec<u8>,
    lost: i32,
}

impl Forecast {
    pub fn is_harmless(&self, weapon: WeaponKind) -> bool {
        self.dead.is_empty() && self.weak.is_empty() && !(spares_own(weapon) && self.lost > 0)
    }

    pub fn is_worse_than(&self, idle: &Forecast, weapon: WeaponKind) -> bool {
        let died_in = |unit: u8| idle.dead.iter().any(|&(other, _)| other == unit);
        let kills = self
            .dead
            .iter()
            .any(|&(unit, by_own)| !died_in(unit) || by_own && !idle.dead.contains(&(unit, true)));
        let weakens = self
            .weak
            .iter()
            .any(|&unit| !idle.weak.contains(&unit) && !died_in(unit));
        kills || weakens || spares_own(weapon) && self.lost > idle.lost
    }
}

fn spares_own(weapon: WeaponKind) -> bool {
    weapon.behavior() == Behavior::Atomic
}

pub(crate) fn endangers(weapon: WeaponKind) -> bool {
    matches!(
        weapon.behavior(),
        Behavior::Explosive
            | Behavior::Bouncing
            | Behavior::Payload(_)
            | Behavior::Airstrike
            | Behavior::Atomic
            | Behavior::Placed
            | Behavior::Clone
            | Behavior::Mine
            | Behavior::Hitscan
            | Behavior::Burst
            | Behavior::Napalm
            | Behavior::Sheep
            | Behavior::Homing
            | Behavior::Launcher
    )
}

pub(crate) struct Run {
    pub sim: Game,
    player: u8,
    own: Vec<u8>,
    turn: u32,
    round: u32,
    stage: Option<TimeStage>,
    after: u32,
    ran: u32,
    result: Forecast,
    done: bool,
}

impl Run {
    pub fn new(mut sim: Game, player: u8) -> Run {
        sim.drain_events();
        sim.skip_rewind();
        Run {
            player,
            own: sim
                .units()
                .iter()
                .filter(|unit| unit.player == player)
                .map(|unit| unit.id)
                .collect(),
            turn: sim.turns_played(),
            round: sim.round(),
            stage: sim.time_split().map(|split| split.stage),
            sim,
            after: 0,
            ran: 0,
            result: Forecast::default(),
            done: false,
        }
    }

    pub fn advance(
        &mut self,
        budget: &mut u32,
        mut drive: impl FnMut(&Game, &mut u32) -> Option<TickInput>,
    ) {
        let _forecast = sf_profile::span(Name::Forecast);
        let ran_before = self.ran;
        {
            let _unrecorded = sf_profile::pause();
            while !self.done && *budget > 0 {
                let Some(input) = self.next_input(budget, &mut drive) else {
                    break;
                };
                self.step(&input);
                let visited = self.sim.world().last_stats().visited_cells;
                *budget = budget.saturating_sub(1 + visited / CELLS_PER_FORECAST_STEP);
            }
        }
        if sf_profile::ENABLED {
            sf_profile::counter(Name::ForecastTicks, self.ran - ran_before);
        }
    }

    pub fn finished(&self) -> Option<&Forecast> {
        self.done.then_some(&self.result)
    }

    fn over(&self) -> bool {
        self.sim.turns_played() != self.turn
            || matches!(self.sim.phase(), Phase::RoundOver | Phase::MatchOver)
    }

    fn next_input(
        &self,
        budget: &mut u32,
        drive: &mut impl FnMut(&Game, &mut u32) -> Option<TickInput>,
    ) -> Option<TickInput> {
        if self.over() {
            Some(TickInput::default())
        } else {
            drive(&self.sim, budget)
        }
    }

    fn step(&mut self, input: &TickInput) {
        self.after += u32::from(self.over());
        self.sim.step(input);
        self.sim.hasten_calm();
        self.ran += 1;
        for event in self.sim.drain_events() {
            match event {
                GameEvent::UnitDied { unit, by } if self.own.contains(&unit) => {
                    let by_own = by.is_some_and(|by| self.own.contains(&by));
                    self.result.dead.push((unit, by_own));
                }
                GameEvent::UnitDamaged { unit, amount, .. } if self.own.contains(&unit) => {
                    self.result.lost += amount;
                }
                _ => {}
            }
        }
        let rewound = self.sim.time_split().map(|split| split.stage) != self.stage;
        let new_round = self.sim.round() != self.round;
        if rewound || new_round || self.after > AFTERMATH_TICKS || self.ran >= FORECAST_MAX_TICKS {
            self.done = true;
            if !new_round {
                self.result.weak = self
                    .sim
                    .units()
                    .iter()
                    .filter(|unit| {
                        unit.alive && unit.player == self.player && unit.hp <= SURVIVAL_MARGIN
                    })
                    .map(|unit| unit.id)
                    .collect();
            }
        }
    }
}
