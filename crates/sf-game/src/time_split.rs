use crate::event::GameEvent;
use crate::game::{Game, Phase};
use crate::input::Buttons;
use crate::save::load_frozen;
use crate::weapon::WeaponKind;
use serde::{Deserialize, Serialize};
use sf_profile::Name;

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
    #[serde(with = "crate::save::raw_bytes")]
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

    pub(crate) fn skip_rewind(&mut self) {
        if let Some(split) = &mut self.time_split
            && split.stage == TimeStage::First
        {
            split.stage = TimeStage::Second;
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
        let mut copy = {
            let _copy = sf_profile::span(Name::GameCopy);
            self.clone()
        };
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
        let Some(mut past) = load_frozen(stored) else {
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
        self.apply_forfeits();
        true
    }

    fn apply_forfeits(&mut self) {
        let Some(forfeited) = self.time_split.as_ref().map(|split| split.forfeited) else {
            return;
        };
        for unit in self
            .units
            .iter_mut()
            .filter(|unit| unit.alive && forfeited & (1 << unit.player) != 0)
        {
            unit.alive = false;
            unit.hp = 0;
            unit.shielded = false;
        }
        self.release_dead_drivers();
    }

    pub(crate) fn forfeit_time_split(&mut self, player: u8) {
        let Some(split) = &mut self.time_split else {
            return;
        };
        let owner = self.units.get(usize::from(split.owner));
        if owner.is_some_and(|unit| unit.player == player) {
            self.time_split = None;
            if self.phase == Phase::TimeChoice {
                self.enter_resolve();
            }
        } else {
            split.forfeited |= 1 << player;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Command, TickInput};
    use crate::projectile::{Load, Projectile};
    use crate::save::{LoadError, MAX_FROZEN};
    use crate::settings::GameSettings;
    use crate::walker::WalkerKind;
    use sf_core::IVec2;
    use sf_sim::{Material, World};

    fn command(command: Command) -> TickInput {
        TickInput {
            buttons: Buttons::empty(),
            commands: vec![command],
        }
    }

    fn step_until(game: &mut Game, done: impl Fn(&Game) -> bool) {
        for _ in 0..5000 {
            if done(game) {
                return;
            }
            game.step(&TickInput::default());
        }
        panic!("never reached: {:?}", game.phase);
    }

    fn first_action() -> Game {
        let mut map = World::new(480, 270, 11);
        for y in 200..270 {
            for x in 0..480 {
                map.place(x, y, Material::Rock);
            }
        }
        let settings = GameSettings {
            units_per_player: 1,
            wind: false,
            ..GameSettings::default()
        };
        let spawns = [IVec2 { x: 200, y: 0 }, IVec2 { x: 300, y: 0 }];
        let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
        step_until(&mut game, |game| game.phase == Phase::Action);
        game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        });
        assert_eq!(split(&mut game).stage, TimeStage::First);
        game
    }

    fn choice() -> Game {
        let mut game = first_action();
        game.step(&command(Command::SkipTurn));
        step_until(&mut game, |game| {
            game.phase == Phase::Action
                && game
                    .time_split
                    .as_ref()
                    .is_some_and(|split| split.stage == TimeStage::Second)
        });
        game.step(&command(Command::SkipTurn));
        step_until(&mut game, |game| game.phase == Phase::TimeChoice);
        game
    }

    fn split(game: &mut Game) -> &mut TimeSplit {
        game.time_split.as_mut().expect("split")
    }

    fn assert_rejected(game: &Game, change: impl Fn(&mut Game)) {
        assert!(Game::load(&game.save()).is_ok());
        let mut changed = game.clone();
        change(&mut changed);
        assert_eq!(Game::load(&changed.save()).err(), Some(LoadError::Corrupt));
    }

    fn second_action() -> Game {
        let mut game = first_action();
        game.step(&command(Command::SkipTurn));
        step_until(&mut game, |game| {
            game.phase == Phase::Action
                && game
                    .time_split
                    .as_ref()
                    .is_some_and(|split| split.stage == TimeStage::Second)
        });
        game
    }

    fn fingerprint(game: &Game) -> (u64, u64) {
        let mut canonical = game.clone();
        if let Some(split) = &mut canonical.time_split {
            split.stored = lz4_flex::decompress_size_prepended(&split.stored).expect("stored");
        }
        let mut hasher = sf_core::StateHasher::new();
        hasher.write_bytes(&canonical.save());
        (game.checksum(), hasher.finish())
    }

    #[test]
    fn a_split_game_keeps_its_reference_bytes() {
        let seen: Vec<(u64, u64)> = [first_action(), second_action()]
            .iter()
            .map(fingerprint)
            .collect();
        assert_eq!(
            seen,
            vec![
                (15847398442484491045, 990041152941210662),
                (6692074476528602686, 12460218268460040994),
            ]
        );
    }

    fn assert_same_state(game: &Game, loaded: &Game) {
        assert_eq!(game.checksum(), loaded.checksum());
        assert_eq!(game.save(), loaded.save());
    }

    #[test]
    fn switching_futures_keeps_the_same_state_hash() {
        let mut game = second_action();
        let mut loaded = Game::load(&game.save()).expect("second");
        let mut seen = vec![fingerprint(&game)];
        for side in [&mut game, &mut loaded] {
            side.step(&command(Command::SkipTurn));
            step_until(side, |game| game.phase == Phase::TimeChoice);
        }
        assert_same_state(&game, &loaded);
        seen.push(fingerprint(&game));
        loaded = Game::load(&game.save()).expect("choice");
        for buttons in [Buttons::LEFT, Buttons::RIGHT, Buttons::LEFT] {
            for side in [&mut game, &mut loaded] {
                side.step(&TickInput {
                    buttons,
                    commands: Vec::new(),
                });
            }
            assert_same_state(&game, &loaded);
            seen.push(fingerprint(&game));
        }
        assert_eq!(
            seen,
            [
                (6692074476528602686, 12460218268460040994),
                (12371436271962985483, 7110922337544389664),
                (9485116654388079925, 14569027358265326488),
                (17271061543200394182, 7597884480206467159),
                (9657274358153469387, 17312965518602486226),
            ]
        );
    }

    #[test]
    fn a_time_split_keeps_the_walker_kind_and_the_missile_target() {
        let mut game = second_action();
        let index = usize::from(game.active_unit.expect("active unit"));
        game.spawn_walker(index, WalkerKind::Sheep);
        game.projectiles.push(Projectile {
            weapon: WeaponKind::HomingMissile,
            owner: index as u8,
            pos: Default::default(),
            vel: Default::default(),
            age: 3,
            fuse: None,
            load: Load::Weapon,
            homing: Some(IVec2 { x: 40, y: 50 }),
            hunted: None,
        });
        let (walkers, projectiles) = (game.walkers.clone(), game.projectiles.clone());
        let (stored, _) = game.freeze();
        game.walkers.clear();
        game.projectiles.clear();
        assert!(game.thaw(&stored));
        assert_eq!(game.walkers, walkers);
        assert_eq!(game.projectiles, projectiles);
    }

    #[test]
    fn load_rejects_a_damaged_future() {
        for game in [first_action(), choice()] {
            assert_rejected(&game, |game| split(game).stored[5] ^= 0xff);
            assert_rejected(&game, |game| split(game).stored.clear());
            assert_rejected(&game, |game| split(game).stored.truncate(3));
            assert_rejected(&game, |game| {
                let length = split(game).stored.len();
                split(game).stored.truncate(length / 2);
            });
            assert_rejected(&game, |game| split(game).sum ^= 1);
            assert_rejected(&game, |game| {
                let size = (MAX_FROZEN + 1) as u32;
                split(game).stored[..4].copy_from_slice(&size.to_le_bytes());
            });
        }
    }

    #[test]
    fn load_survives_any_flipped_byte() {
        let game = choice();
        let length = game.time_split().expect("split").stored.len();
        for index in (0..length).step_by(41) {
            let mut changed = game.clone();
            split(&mut changed).stored[index] ^= 0xff;
            if let Ok(mut loaded) = Game::load(&changed.save()) {
                loaded.step(&TickInput {
                    buttons: Buttons::LEFT,
                    commands: Vec::new(),
                });
            }
        }
    }

    #[test]
    fn load_rejects_a_nested_split() {
        let game = first_action();
        assert_rejected(&game, |game| {
            let inner = game.clone();
            let outer = split(game);
            outer.stored = lz4_flex::compress_prepend_size(&inner.save());
            outer.sum = inner.checksum();
        });
    }

    #[test]
    fn load_rejects_a_choice_without_a_split() {
        assert_rejected(&choice(), |game| game.time_split = None);
    }

    #[test]
    fn load_rejects_a_foreign_owner() {
        assert_rejected(&first_action(), |game| {
            split(game).owner = 1 - split(game).owner;
        });
        assert_rejected(&first_action(), |game| split(game).owner = 200);
    }

    #[test]
    fn load_rejects_a_split_that_breaks_its_rules() {
        assert_rejected(&choice(), |game| split(game).shown = 2);
        assert_rejected(&first_action(), |game| split(game).shown = 1);
        assert_rejected(&first_action(), |game| split(game).forfeited = 4);
        assert_rejected(&first_action(), |game| {
            split(game).stage = TimeStage::Choice;
        });
        assert_rejected(&choice(), |game| split(game).stage = TimeStage::Second);
        assert_rejected(&first_action(), |game| game.tick -= 2);
        assert_rejected(&first_action(), |game| game.round += 1);
        assert_rejected(&first_action(), |game| game.settings.unit_hp += 1);
        assert_rejected(&first_action(), |game| split(game).forfeited = 1);
        assert_rejected(&first_action(), |game| split(game).forfeited = 2);
        assert_rejected(&first_action(), |game| game.phase = Phase::RoundOver);
        assert_rejected(&first_action(), |game| {
            let mut past = load_frozen(&split(game).stored).expect("past");
            past.phase = Phase::Settle;
            split(game).sum = past.checksum();
            split(game).stored = lz4_flex::compress_prepend_size(&past.save());
        });
    }
}
