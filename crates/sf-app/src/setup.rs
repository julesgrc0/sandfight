use crate::screens::{ScreenEvent, SkinTarget};
use sf_game::{AimGuide, BotLevel, GameSettings, MapSize, SeasonMode, TerrainMode};

pub const RULE_COUNT: usize = 8;

pub const MIN_SEATS: usize = 2;
pub const MAX_SEATS: usize = 4;
pub const TURN_SECONDS_CHOICES: [u32; 3] = [30, 45, 60];
pub const UNIT_CHOICES: [u8; 4] = [1, 2, 3, 4];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Seat {
    Human,
    Bot(BotLevel),
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum SetupTab {
    #[default]
    Players,
    Rules,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocalSetup {
    pub settings: GameSettings,
    pub seats: Vec<Seat>,
    pub tab: SetupTab,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SetupAction {
    CycleSeat(usize),
    AddSeat,
    RemoveSeat,
    MapSize(MapSize),
    Terrain(TerrainMode),
    Seasons(SeasonMode),
    Units(u8),
    TurnSeconds(u32),
    AimGuide(AimGuide),
    ToggleWind,
    ToggleFallDamage,
    Tab(SetupTab),
    Skin(usize),
    Start,
    Back,
}

pub const WIND_LABEL: &str = "Vent";
pub const FALL_DAMAGE_LABEL: &str = "Dégâts chute";

pub fn terrain_choice_label(mode: TerrainMode) -> String {
    format!("Terrain {}", mode.name_fr().to_lowercase())
}

pub fn turn_choice_label(seconds: u32) -> String {
    format!("Tour {seconds} s")
}

pub fn season_choice_label(mode: SeasonMode) -> String {
    format!("Saisons : {}", mode.name_fr())
}

pub fn aim_guide_short_name(guide: AimGuide) -> &'static str {
    match guide {
        AimGuide::Off => "aucune",
        AimGuide::Short => "début",
        AimGuide::Full => "complète",
    }
}

pub fn aim_guide_choice_label(guide: AimGuide) -> String {
    format!("Courbe : {}", aim_guide_short_name(guide))
}

pub fn seat_label(seat: Seat) -> &'static str {
    match seat {
        Seat::Human => "Humain",
        Seat::Bot(BotLevel::Faible) => "Bot faible",
        Seat::Bot(BotLevel::Moyen) => "Bot moyen",
        Seat::Bot(BotLevel::Fort) => "Bot fort",
    }
}

fn next_in<T: Copy + PartialEq>(all: &[T], current: T) -> T {
    let index = all.iter().position(|value| *value == current).unwrap_or(0);
    all[(index + 1) % all.len()]
}

fn yes_no(value: bool) -> &'static str {
    if value { "Oui" } else { "Non" }
}

pub fn rule_labels(settings: &GameSettings) -> [String; RULE_COUNT] {
    let seasons = if settings.terrain == TerrainMode::Generated {
        settings.seasons
    } else {
        SeasonMode::Off
    };
    [
        format!("Carte : {}", settings.map_size.name_fr()),
        format!("Terrain : {}", settings.terrain.name_fr()),
        format!("Saisons : {}", seasons.name_fr()),
        format!("Unités : {}", settings.units_per_player),
        format!("Tour : {} s", settings.turn_seconds),
        aim_guide_choice_label(settings.aim_guide),
        format!("Vent : {}", yes_no(settings.wind)),
        format!("Chute : {}", yes_no(settings.fall_damage)),
    ]
}

pub fn rule_cycles(settings: &GameSettings) -> [SetupAction; RULE_COUNT] {
    let seasons = if settings.terrain == TerrainMode::Generated {
        settings.seasons
    } else {
        SeasonMode::Off
    };
    [
        SetupAction::MapSize(next_in(&MapSize::ALL, settings.map_size)),
        SetupAction::Terrain(next_in(&TerrainMode::ALL, settings.terrain)),
        SetupAction::Seasons(seasons.next()),
        SetupAction::Units(next_in(&UNIT_CHOICES, settings.units_per_player)),
        SetupAction::TurnSeconds(next_in(&TURN_SECONDS_CHOICES, settings.turn_seconds)),
        SetupAction::AimGuide(settings.aim_guide.next()),
        SetupAction::ToggleWind,
        SetupAction::ToggleFallDamage,
    ]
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
                terrain: TerrainMode::Generated,
                max_players: 4,
                ..GameSettings::default()
            },
            seats: vec![Seat::Human, Seat::Bot(BotLevel::Moyen)],
            tab: SetupTab::Players,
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
            Seat::Human => Seat::Bot(BotLevel::Faible),
            Seat::Bot(BotLevel::Faible) => Seat::Bot(BotLevel::Moyen),
            Seat::Bot(BotLevel::Moyen) => Seat::Bot(BotLevel::Fort),
            Seat::Bot(BotLevel::Fort) => Seat::Human,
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
            SetupAction::Terrain(mode) => self.settings.terrain = mode,
            SetupAction::Seasons(mode) => {
                if self.settings.terrain == TerrainMode::Generated {
                    self.settings.seasons = mode;
                }
            }
            SetupAction::Units(count) => self.settings.units_per_player = count.clamp(1, 4),
            SetupAction::TurnSeconds(seconds) => self.settings.turn_seconds = seconds,
            SetupAction::AimGuide(guide) => self.settings.aim_guide = guide,
            SetupAction::ToggleWind => self.settings.wind = !self.settings.wind,
            SetupAction::ToggleFallDamage => self.settings.fall_damage = !self.settings.fall_damage,
            SetupAction::Tab(tab) => self.tab = tab,
            SetupAction::Skin(index) => {
                return Some(ScreenEvent::OpenSkins(SkinTarget::Seat(index)));
            }
            SetupAction::Start => return Some(ScreenEvent::StartLocal),
            SetupAction::Back => return Some(ScreenEvent::Back),
        }
        None
    }
}

pub const WAITING_PLAYER_HINT: &str = "En attente d'un joueur";
pub const MISSING_CODE_HINT: &str = "Entrez un code";

pub fn offers_add_seat(seats: usize, index: usize) -> bool {
    index == seats && index < MAX_SEATS
}

pub fn offers_remove_seat(seats: usize) -> bool {
    seats > MIN_SEATS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_action_opens_the_editor_for_its_seat() {
        let mut setup = LocalSetup::new();
        assert_eq!(
            setup.apply(SetupAction::Skin(1)),
            Some(ScreenEvent::OpenSkins(SkinTarget::Seat(1)))
        );
    }

    #[test]
    fn new_setup_has_a_human_and_a_medium_bot() {
        let setup = LocalSetup::new();
        assert_eq!(setup.seats, vec![Seat::Human, Seat::Bot(BotLevel::Moyen)]);
        assert_eq!(setup.settings.max_players, 4);
        assert_eq!(setup.human_count(), 1);
    }

    #[test]
    fn new_setup_generates_the_terrain() {
        assert_eq!(LocalSetup::new().settings.terrain, TerrainMode::Generated);
        assert_eq!(GameSettings::default().terrain, TerrainMode::Drawn);
    }

    #[test]
    fn settings_without_a_terrain_field_load_as_drawn() {
        let mut value = serde_json::to_value(GameSettings::default()).expect("serialize");
        let object = value.as_object_mut().expect("object");
        assert!(object.remove("terrain").is_some());
        let loaded: GameSettings = serde_json::from_value(value).expect("deserialize");
        assert_eq!(loaded.terrain, TerrainMode::Drawn);
    }

    #[test]
    fn settings_without_a_seasons_field_load_as_off() {
        let settings = GameSettings {
            seasons: SeasonMode::Auto,
            ..GameSettings::default()
        };
        let mut value = serde_json::to_value(settings).expect("serialize");
        let object = value.as_object_mut().expect("object");
        assert!(object.remove("seasons").is_some());
        let loaded: GameSettings = serde_json::from_value(value).expect("deserialize");
        assert_eq!(loaded.seasons, SeasonMode::Off);
    }

    #[test]
    fn seasons_action_needs_a_generated_terrain() {
        let mut setup = LocalSetup::new();
        setup.apply(SetupAction::Seasons(SeasonMode::Auto));
        assert_eq!(setup.settings.seasons, SeasonMode::Auto);
        setup.apply(SetupAction::Terrain(TerrainMode::Drawn));
        setup.apply(SetupAction::Seasons(SeasonMode::Off));
        assert_eq!(setup.settings.seasons, SeasonMode::Auto);
        assert_eq!(setup.settings.sanitized().seasons, SeasonMode::Off);
    }

    #[test]
    fn settings_without_an_aim_guide_field_load_as_short() {
        let mut value = serde_json::to_value(GameSettings::default()).expect("serialize");
        let object = value.as_object_mut().expect("object");
        assert!(object.remove("aim_guide").is_some());
        let loaded: GameSettings = serde_json::from_value(value).expect("deserialize");
        assert_eq!(loaded.aim_guide, AimGuide::Short);
    }

    #[test]
    fn aim_guide_action_switches_the_guide() {
        let mut setup = LocalSetup::new();
        assert_eq!(setup.settings.aim_guide, AimGuide::Short);
        assert_eq!(setup.apply(SetupAction::AimGuide(AimGuide::Full)), None);
        assert_eq!(setup.settings.aim_guide, AimGuide::Full);
        setup.apply(SetupAction::AimGuide(AimGuide::Off));
        assert_eq!(setup.settings.aim_guide, AimGuide::Off);
    }

    #[test]
    fn terrain_action_switches_the_mode() {
        let mut setup = LocalSetup::new();
        assert_eq!(setup.apply(SetupAction::Terrain(TerrainMode::Drawn)), None);
        assert_eq!(setup.settings.terrain, TerrainMode::Drawn);
        setup.apply(SetupAction::Terrain(TerrainMode::Generated));
        assert_eq!(setup.settings.terrain, TerrainMode::Generated);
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
                Seat::Bot(BotLevel::Faible),
                Seat::Bot(BotLevel::Moyen),
                Seat::Bot(BotLevel::Fort),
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
    fn rules_cycle_wraps() {
        let lengths = [4, 2, 6, 4, 3, 3, 2, 2];
        for (rule, length) in lengths.into_iter().enumerate() {
            let mut setup = LocalSetup::new();
            let start = setup.settings.clone();
            for step in 1..=length {
                let action = rule_cycles(&setup.settings)[rule];
                assert_eq!(setup.apply(action), None);
                assert_eq!(
                    setup.settings == start,
                    step == length,
                    "rule {rule} step {step}"
                );
            }
        }
    }

    #[test]
    fn rule_labels_show_the_current_values() {
        let mut setup = LocalSetup::new();
        setup.apply(SetupAction::Units(3));
        setup.apply(SetupAction::TurnSeconds(45));
        setup.apply(SetupAction::ToggleWind);
        let labels = rule_labels(&setup.settings);
        assert_eq!(
            labels[0],
            format!("Carte : {}", GameSettings::default().map_size.name_fr())
        );
        assert_eq!(labels[3], "Unités : 3");
        assert_eq!(labels[4], "Tour : 45 s");
        assert_eq!(labels[6], "Vent : Non");
        assert_eq!(labels[7], "Chute : Oui");
        setup.apply(SetupAction::Terrain(TerrainMode::Drawn));
        assert_eq!(rule_labels(&setup.settings)[2], "Saisons : Désactivées");
    }

    #[test]
    fn tab_switches_without_touching_settings() {
        let mut setup = LocalSetup::new();
        let before = setup.settings.clone();
        assert_eq!(setup.tab, SetupTab::Players);
        assert_eq!(setup.apply(SetupAction::Tab(SetupTab::Rules)), None);
        assert_eq!(setup.tab, SetupTab::Rules);
        assert_eq!(setup.settings, before);
        assert_eq!(setup.seats.len(), 2);
        setup.apply(SetupAction::Tab(SetupTab::Players));
        assert_eq!(setup.tab, SetupTab::Players);
    }

    #[test]
    fn seat_labels_are_french() {
        assert_eq!(seat_label(Seat::Human), "Humain");
        assert_eq!(seat_label(Seat::Bot(BotLevel::Faible)), "Bot faible");
        assert_eq!(seat_label(Seat::Bot(BotLevel::Moyen)), "Bot moyen");
        assert_eq!(seat_label(Seat::Bot(BotLevel::Fort)), "Bot fort");
    }

    #[test]
    fn seat_buttons_show_only_where_they_act() {
        for count in MIN_SEATS..=MAX_SEATS {
            let added: Vec<usize> = (0..MAX_SEATS)
                .filter(|&index| offers_add_seat(count, index))
                .collect();
            let expected: Vec<usize> = (count < MAX_SEATS).then_some(count).into_iter().collect();
            assert_eq!(added, expected, "{count}");
            assert_eq!(offers_remove_seat(count), count > MIN_SEATS, "{count}");
        }
    }
}
