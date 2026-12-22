use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};

pub const TIME_CHOICE_TICKS: u32 = 600;
pub const TIME_CHOICE_GUARD_TICKS: u32 = 20;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimeStage {
    First,
    Second,
    Choice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeSplit {
    pub owner: u8,
    pub stage: TimeStage,
    pub shown: u8,
    pub(crate) forfeited: u8,
    pub(crate) stored: Vec<u8>,
    pub(crate) sum: u64,
}

impl Game {
    pub fn time_split(&self) -> Option<&TimeSplit> {
        self.time_split.as_ref()
    }

    pub(crate) fn swallow_time_pill(&mut self, index: usize) {
        if self.time_split.is_some() {
            return;
        }
        let owner = self.units[index].id;
        let remaining = &mut self.ammo[usize::from(owner)][WeaponKind::TimePill.index()];
        if *remaining > 0 {
            *remaining -= 1;
        }
        self.events.push(GameEvent::TimePillTaken { unit: owner });
        self.time_split = Some(TimeSplit {
            owner,
            stage: TimeStage::First,
            shown: 0,
            forfeited: 0,
            stored: Vec::new(),
            sum: 0,
        });
    }

    pub(crate) fn opening_time_split(&self) -> bool {
        self.time_split
            .as_ref()
            .is_some_and(|split| split.stage == TimeStage::First && split.stored.is_empty())
    }

    pub(crate) fn open_time_split(&mut self) {
        if !self.opening_time_split() {
            return;
        }
        if self.phase != Phase::Action {
            self.time_split = None;
            return;
        }
        self.selected_weapon = WeaponKind::Rocket;
        self.shots_left = WeaponKind::Rocket.spec().shots;
        self.shot_fired = false;
        self.power = 0;
        self.charging = false;
        self.target = None;
        self.enter_action();
        let (stored, sum) = self.freeze();
        self.thaw(&stored);
        if let Some(split) = &mut self.time_split {
            split.stored = stored;
            split.sum = sum;
        }
    }

    pub(crate) fn finish_resolve(&mut self) {
        match self.time_split.as_ref().map(|split| split.stage) {
            None => self.finish_turn(),
            Some(TimeStage::First) => self.rewind_to_start(),
            Some(TimeStage::Second) => self.offer_futures(),
            Some(TimeStage::Choice) => self.abandon_time_split(),
        }
    }

    fn abandon_time_split(&mut self) {
        self.time_split = None;
        self.finish_turn();
    }

    fn rewind_to_start(&mut self) {
        let (future, sum) = self.freeze();
        let Some(start) = self
            .time_split
            .as_mut()
            .map(|split| std::mem::take(&mut split.stored))
        else {
            return;
        };
        if !self.thaw(&start) {
            self.abandon_time_split();
            return;
        }
        if let Some(split) = &mut self.time_split {
            split.stored = future;
            split.sum = sum;
            split.stage = TimeStage::Second;
        }
        self.events.push(GameEvent::PhaseChanged(Phase::Action));
        self.events.push(GameEvent::TimeRewound {
            stage: TimeStage::Second,
        });
    }

    fn offer_futures(&mut self) {
        if let Some(split) = &mut self.time_split {
            split.stage = TimeStage::Choice;
            split.shown = 1;
        }
        self.enter(Phase::TimeChoice, TIME_CHOICE_TICKS);
        self.events.push(GameEvent::TimeRewound {
            stage: TimeStage::Choice,
        });
        self.events.push(GameEvent::FutureShown { index: 1 });
    }

    pub(crate) fn step_time_choice(&mut self, buttons: Buttons) {
        match (
            self.pressed(buttons, Buttons::LEFT),
            self.pressed(buttons, Buttons::RIGHT),
        ) {
            (true, false) => self.show_future(0),
            (false, true) => self.show_future(1),
            _ => {}
        }
        for flyover in &mut self.flyovers {
            flyover.started += 1;
            flyover.released_at = flyover.released_at.map(|at| at + 1);
        }
        self.phase_elapsed += 1;
        let confirmed =
            self.pressed(buttons, Buttons::FIRE) && self.phase_elapsed > TIME_CHOICE_GUARD_TICKS;
        if confirmed || self.phase_elapsed >= self.phase_limit {
            if let Some(split) = self.time_split.take() {
                self.events
                    .push(GameEvent::FutureChosen { index: split.shown });
            }
            self.finish_turn();
        }
    }

    fn show_future(&mut self, index: u8) {
        let Some(split) = &mut self.time_split else {
            return;
        };
        if split.shown == index {
            return;
        }
        let other = std::mem::take(&mut split.stored);
        let (present, sum) = self.freeze();
        let (phase, elapsed, limit) = (self.phase, self.phase_elapsed, self.phase_limit);
        let thawed = self.thaw(&other);
        if thawed {
            self.phase = phase;
            self.phase_elapsed = elapsed;
            self.phase_limit = limit;
        }
        if let Some(split) = &mut self.time_split {
            if thawed {
                split.stored = present;
                split.sum = sum;
                split.shown = index;
                self.events.push(GameEvent::FutureShown { index });
            } else {
                split.stored = other;
            }
        }
    }

    pub(crate) fn freeze(&self) -> (Vec<u8>, u64) {
        let mut copy = self.clone();
        copy.time_split = None;
        copy.map_snapshot.clear();
        copy.events.clear();
        if copy.phase == Phase::TimeChoice {
            copy.phase = Phase::Resolve;
        }
        (
            lz4_flex::compress_prepend_size(&copy.save()),
            copy.checksum(),
        )
    }

    pub(crate) fn thaw(&mut self, stored: &[u8]) -> bool {
        let Ok(bytes) = lz4_flex::decompress_size_prepended(stored) else {
            return false;
        };
        let Ok(mut past) = Game::load(&bytes) else {
            return false;
        };
        let shift = self.tick - past.tick;
        for flyover in &mut past.flyovers {
            flyover.started += shift;
            flyover.released_at = flyover.released_at.map(|at| at + shift);
        }
        past.tick = self.tick;
        past.previous_buttons = self.previous_buttons;
        past.events = std::mem::take(&mut self.events);
        past.scene = std::mem::take(&mut self.scene);
        past.map_snapshot = std::mem::take(&mut self.map_snapshot);
        past.time_split = self.time_split.take();
        *self = past;
        true
    }
}
