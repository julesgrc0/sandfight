use crate::screens::ScreenEvent;
use sf_game::{BotLevel, GameSettings, MapSize};

pub const MIN_SEATS: usize = 2;
pub const MAX_SEATS: usize = 4;
pub const TURN_SECONDS_CHOICES: [u32; 3] = [30, 45, 60];
pub const UNIT_CHOICES: [u8; 4] = [1, 2, 3, 4];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Seat {
    Human,
    Bot(BotLevel),
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocalSetup {
    pub settings: GameSettings,
    pub seats: Vec<Seat>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SetupAction {
    CycleSeat(usize),
    AddSeat,
    RemoveSeat,
    MapSize(MapSize),
    Units(u8),
    TurnSeconds(u32),
    ToggleWind,
    ToggleFallDamage,
    Start,
    Back,
}

pub fn seat_label(seat: Seat) -> &'static str {
    match seat {
        Seat::Human => "Humain",
        Seat::Bot(BotLevel::Facile) => "Bot facile",
        Seat::Bot(BotLevel::Moyen) => "Bot moyen",
        Seat::Bot(BotLevel::Difficile) => "Bot difficile",
    }
}

impl Default for LocalSetup {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalSetup {
    pub fn new() -> LocalSetup {
        LocalSetup {
            settings: GameSettings {
                max_players: 4,
                ..GameSettings::default()
            },
            seats: vec![Seat::Human, Seat::Bot(BotLevel::Moyen)],
        }
    }

    pub fn set_seat_count(&mut self, count: usize) {
        let count = count.clamp(MIN_SEATS, MAX_SEATS);
        self.seats.resize(count, Seat::Bot(BotLevel::Moyen));
        self.settings.max_players = count as u8;
    }

    pub fn cycle_seat(&mut self, index: usize) {
        let Some(seat) = self.seats.get_mut(index) else {
            return;
        };
        *seat = match *seat {
            Seat::Human => Seat::Bot(BotLevel::Facile),
            Seat::Bot(BotLevel::Facile) => Seat::Bot(BotLevel::Moyen),
            Seat::Bot(BotLevel::Moyen) => Seat::Bot(BotLevel::Difficile),
            Seat::Bot(BotLevel::Difficile) => Seat::Human,
        };
    }

    pub fn human_count(&self) -> usize {
        self.seats
            .iter()
            .filter(|seat| matches!(seat, Seat::Human))
            .count()
    }

    pub fn apply(&mut self, action: SetupAction) -> Option<ScreenEvent> {
        match action {
            SetupAction::CycleSeat(index) => self.cycle_seat(index),
            SetupAction::AddSeat => self.set_seat_count(self.seats.len() + 1),
            SetupAction::RemoveSeat => self.set_seat_count(self.seats.len().saturating_sub(1)),
            SetupAction::MapSize(size) => self.settings.map_size = size,
            SetupAction::Units(count) => self.settings.units_per_player = count.clamp(1, 4),
            SetupAction::TurnSeconds(seconds) => self.settings.turn_seconds = seconds,
            SetupAction::ToggleWind => self.settings.wind = !self.settings.wind,
            SetupAction::ToggleFallDamage => self.settings.fall_damage = !self.settings.fall_damage,
            SetupAction::Start => return Some(ScreenEvent::StartLocal),
            SetupAction::Back => return Some(ScreenEvent::Back),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_setup_has_a_human_and_a_medium_bot() {
        let setup = LocalSetup::new();
        assert_eq!(setup.seats, vec![Seat::Human, Seat::Bot(BotLevel::Moyen)]);
        assert_eq!(setup.settings.max_players, 4);
        assert_eq!(setup.human_count(), 1);
    }

    #[test]
    fn seat_count_is_clamped() {
        let mut setup = LocalSetup::new();
        setup.set_seat_count(9);
        assert_eq!(setup.seats.len(), 4);
        assert_eq!(setup.settings.max_players, 4);
        assert_eq!(setup.seats[3], Seat::Bot(BotLevel::Moyen));
        setup.set_seat_count(0);
        assert_eq!(setup.seats.len(), 2);
        assert_eq!(setup.settings.max_players, 2);
        assert_eq!(setup.seats[0], Seat::Human);
    }

    #[test]
    fn seat_cycle() {
        let mut setup = LocalSetup::new();
        let mut seen = Vec::new();
        for _ in 0..4 {
            setup.cycle_seat(0);
            seen.push(setup.seats[0]);
        }
        assert_eq!(
            seen,
            vec![
                Seat::Bot(BotLevel::Facile),
                Seat::Bot(BotLevel::Moyen),
                Seat::Bot(BotLevel::Difficile),
                Seat::Human,
            ]
        );
        setup.cycle_seat(7);
        assert_eq!(setup.seats.len(), 2);
    }

    #[test]
    fn actions_edit_the_settings() {
        let mut setup = LocalSetup::new();
        assert_eq!(setup.apply(SetupAction::AddSeat), None);
        assert_eq!(setup.seats.len(), 3);
        assert_eq!(setup.apply(SetupAction::RemoveSeat), None);
        assert_eq!(setup.seats.len(), 2);
        setup.apply(SetupAction::MapSize(MapSize::Large));
        setup.apply(SetupAction::Units(3));
        setup.apply(SetupAction::TurnSeconds(60));
        setup.apply(SetupAction::ToggleWind);
        setup.apply(SetupAction::ToggleFallDamage);
        assert_eq!(setup.settings.map_size, MapSize::Large);
        assert_eq!(setup.settings.units_per_player, 3);
        assert_eq!(setup.settings.turn_seconds, 60);
        assert!(!setup.settings.wind);
        assert!(!setup.settings.fall_damage);
        assert_eq!(
            setup.apply(SetupAction::Start),
            Some(ScreenEvent::StartLocal)
        );
        assert_eq!(setup.apply(SetupAction::Back), Some(ScreenEvent::Back));
    }

    #[test]
    fn seat_labels_are_french() {
        assert_eq!(seat_label(Seat::Human), "Humain");
        assert_eq!(seat_label(Seat::Bot(BotLevel::Facile)), "Bot facile");
        assert_eq!(seat_label(Seat::Bot(BotLevel::Moyen)), "Bot moyen");
        assert_eq!(seat_label(Seat::Bot(BotLevel::Difficile)), "Bot difficile");
    }
}
