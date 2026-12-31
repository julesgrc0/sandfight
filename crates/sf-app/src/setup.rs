use crate::screens::{ScreenEvent, SkinTarget};
use serde::{Deserialize, Serialize};
use sf_assets::Icon;
use sf_core::Rng;
use sf_game::{
    AimGuide, BotLevel, Caves, Climate, GameSettings, Lakes, Landform, LavaPools, MapSize, Relief,
    Season, SeasonMode, Structures, TerrainMode, Vegetation,
};
use sf_lang::{fill, tr};

pub const MIN_SEATS: usize = 2;
pub const MAX_SEATS: usize = 8;
pub const TURN_SECONDS_CHOICES: [u32; 9] = [10, 15, 20, 30, 45, 60, 90, 120, 180];
pub const BUILD_SECONDS_CHOICES: [u32; 5] = [30, 60, 90, 120, 180];
pub const UNIT_CHOICES: [u8; 4] = [1, 2, 3, 4];

const SEAT_CHOICES: [Seat; 4] = [
    Seat::Human,
    Seat::Bot(BotLevel::Faible),
    Seat::Bot(BotLevel::Moyen),
    Seat::Bot(BotLevel::Fort),
];
const REMOVE_LABEL: &str = "Retirer";
const CLOSED_LABEL: &str = "Sans";

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seat {
    Human,
    Bot(BotLevel),
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetupTab {
    #[default]
    Map,
    Players,
    Rules,
}

impl SetupTab {
    pub const ALL: [SetupTab; 3] = [SetupTab::Map, SetupTab::Players, SetupTab::Rules];

    pub fn label(self) -> &'static str {
        match self {
            SetupTab::Map => "Carte",
            SetupTab::Players => "Joueurs",
            SetupTab::Rules => "Règles",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SetupField {
    Seat(usize),
    MapSize,
    Landform,
    GreatBridge,
    Climate,
    Relief,
    Caves,
    Structures,
    Lakes,
    Lava,
    Vegetation,
    Drawing,
    BuildTime,
    Units,
    TurnTime,
    Seasons,
    AimGuide,
    Wind,
    FallDamage,
    Vehicles,
}

pub const GENERATED_FIELDS: [SetupField; 10] = [
    SetupField::MapSize,
    SetupField::Landform,
    SetupField::GreatBridge,
    SetupField::Climate,
    SetupField::Relief,
    SetupField::Caves,
    SetupField::Structures,
    SetupField::Lakes,
    SetupField::Lava,
    SetupField::Vegetation,
];
pub const DRAWN_FIELDS: [SetupField; 3] = [
    SetupField::MapSize,
    SetupField::Drawing,
    SetupField::BuildTime,
];
pub const SHAPED_FIELDS: [SetupField; 9] = [
    SetupField::MapSize,
    SetupField::Drawing,
    SetupField::BuildTime,
    SetupField::Climate,
    SetupField::Caves,
    SetupField::Structures,
    SetupField::Lakes,
    SetupField::Lava,
    SetupField::Vegetation,
];
const DRAWING_CHOICES: [TerrainMode; 2] = [TerrainMode::Drawn, TerrainMode::Shaped];
pub const RULE_FIELDS: [SetupField; 7] = [
    SetupField::Units,
    SetupField::TurnTime,
    SetupField::Seasons,
    SetupField::AimGuide,
    SetupField::Wind,
    SetupField::FallDamage,
    SetupField::Vehicles,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub icon: Option<Icon>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalSetup {
    pub settings: GameSettings,
    pub seats: Vec<Seat>,
    pub tab: SetupTab,
    pub seed: u64,
    pub open: Option<SetupField>,
    #[serde(default)]
    pub drawing: TerrainMode,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SetupAction {
    Open(SetupField),
    Close,
    Choose(SetupField, usize),
    Switch(SetupField),
    Terrain(TerrainMode),
    NewMap,
    AddSeat,
    Tab(SetupTab),
    Skin(usize),
    CopyLink,
    Start,
    Back,
}

pub fn seat_label(seat: Seat) -> &'static str {
    match seat {
        Seat::Human => "Humain",
        Seat::Bot(BotLevel::Faible) => "Bot faible",
        Seat::Bot(BotLevel::Moyen) => "Bot moyen",
        Seat::Bot(BotLevel::Fort) => "Bot fort",
    }
}

pub fn seconds_label(seconds: u32) -> String {
    match (seconds / 60, seconds % 60) {
        (0, rest) => fill(tr("{0} s"), &[&rest]),
        (minutes, 0) => fill(tr("{0} min"), &[&minutes]),
        (minutes, rest) => fill(tr("{0} min {1}"), &[&minutes, &format_args!("{rest:02}")]),
    }
}

fn season_label(mode: SeasonMode) -> &'static str {
    match mode {
        SeasonMode::Off => CLOSED_LABEL,
        SeasonMode::Auto => "Au fil du jeu",
        SeasonMode::Fixed(season) => season.name_fr(),
    }
}

fn season_icon(mode: SeasonMode) -> Icon {
    match mode {
        SeasonMode::Fixed(Season::Printemps) => Icon::TreePine,
        SeasonMode::Fixed(Season::Ete) => Icon::Sun,
        SeasonMode::Fixed(Season::Hiver) => Icon::Snowflake,
        SeasonMode::Off | SeasonMode::Auto | SeasonMode::Fixed(Season::Automne) => Icon::Leaf,
    }
}

fn aim_label(guide: AimGuide) -> &'static str {
    match guide {
        AimGuide::Off => CLOSED_LABEL,
        AimGuide::Short => "Courte",
        AimGuide::Full => "Complète",
    }
}

fn climate_icon(climate: Climate) -> Icon {
    match climate {
        Climate::Any => Icon::Thermometer,
        Climate::Temperate => Icon::CloudSun,
        Climate::Desert => Icon::Sun,
        Climate::Frozen => Icon::Snowflake,
    }
}

fn drawing_label(mode: TerrainMode) -> &'static str {
    match mode {
        TerrainMode::Shaped => mode.name_fr(),
        TerrainMode::Drawn | TerrainMode::Generated => "Terrain libre",
    }
}

fn plain(labels: impl IntoIterator<Item = String>) -> Vec<Choice> {
    labels
        .into_iter()
        .map(|label| Choice { label, icon: None })
        .collect()
}

fn with_icons(entries: impl IntoIterator<Item = (&'static str, Icon)>) -> Vec<Choice> {
    entries
        .into_iter()
        .map(|(label, icon)| Choice {
            label: tr(label).to_string(),
            icon: Some(icon),
        })
        .collect()
}

fn position<T: PartialEq>(all: &[T], current: T) -> Option<usize> {
    all.iter().position(|value| *value == current)
}

fn pick<T: Copy>(target: &mut T, all: &[T], index: usize) {
    if let Some(value) = all.get(index) {
        *target = *value;
    }
}

impl SetupField {
    pub fn label(self) -> &'static str {
        match self {
            SetupField::Seat(_) => "",
            SetupField::MapSize => "Taille",
            SetupField::Landform => "Terrain",
            SetupField::GreatBridge => "Grand pont",
            SetupField::Climate => "Climat",
            SetupField::Relief => "Relief",
            SetupField::Caves => "Grottes",
            SetupField::Structures => "Structures",
            SetupField::Lakes => "Lacs",
            SetupField::Lava => "Lave",
            SetupField::Vegetation => "Végétation",
            SetupField::Drawing => "Dessin",
            SetupField::BuildTime => "Temps de dessin",
            SetupField::Units => "Unités par joueur",
            SetupField::TurnTime => "Temps par tour",
            SetupField::Seasons => "Saisons",
            SetupField::AimGuide => "Visée",
            SetupField::Wind => "Vent",
            SetupField::FallDamage => "Chutes",
            SetupField::Vehicles => "Engins",
        }
    }

    pub fn is_switch(self) -> bool {
        matches!(
            self,
            SetupField::GreatBridge
                | SetupField::Wind
                | SetupField::FallDamage
                | SetupField::Vehicles
        )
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
                terrain: TerrainMode::Generated,
                max_players: 4,
                ..GameSettings::default()
            },
            seats: vec![Seat::Human, Seat::Bot(BotLevel::Moyen)],
            tab: SetupTab::default(),
            seed: 0,
            open: None,
            drawing: TerrainMode::Drawn,
        }
    }

    pub fn open_page(&mut self, tab: SetupTab, seed: u64) {
        self.tab = tab;
        self.seed = seed;
        self.open = None;
    }

    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    pub fn map_fields(&self) -> &'static [SetupField] {
        match self.settings.terrain {
            TerrainMode::Generated => &GENERATED_FIELDS,
            TerrainMode::Drawn => &DRAWN_FIELDS,
            TerrainMode::Shaped => &SHAPED_FIELDS,
        }
    }

    pub fn full_width_fields(&self) -> usize {
        match self.settings.terrain {
            TerrainMode::Shaped => DRAWN_FIELDS.len(),
            TerrainMode::Generated | TerrainMode::Drawn => 0,
        }
    }

    pub fn enabled(&self, field: SetupField) -> bool {
        let underground = self.settings.is_underground();
        match field {
            SetupField::GreatBridge => self.settings.map.landform == Landform::Twins,
            SetupField::Caves | SetupField::Vegetation | SetupField::Vehicles => !underground,
            SetupField::Lava => underground || self.settings.map.caves != Caves::None,
            SetupField::Seasons => self.settings.terrain.is_natural() && !underground,
            _ => true,
        }
    }

    pub fn icon(&self, field: SetupField) -> Icon {
        match field {
            SetupField::Seat(index) => match self.seats.get(index) {
                Some(Seat::Bot(_)) => Icon::Bot,
                _ => Icon::User,
            },
            SetupField::MapSize => Icon::Maximize,
            SetupField::Landform => Icon::Map,
            SetupField::GreatBridge => Icon::Link,
            SetupField::Climate => climate_icon(self.settings.map.climate),
            SetupField::Relief => Icon::Mountain,
            SetupField::Caves => Icon::Pickaxe,
            SetupField::Structures => Icon::Castle,
            SetupField::Lakes => Icon::Droplets,
            SetupField::Lava => Icon::Flame,
            SetupField::Vegetation => Icon::TreePine,
            SetupField::Drawing => Icon::Paintbrush,
            SetupField::BuildTime => Icon::Hammer,
            SetupField::Units => Icon::Users,
            SetupField::TurnTime => Icon::Timer,
            SetupField::Seasons if self.enabled(field) => season_icon(self.settings.seasons),
            SetupField::Seasons => Icon::Leaf,
            SetupField::AimGuide => Icon::Crosshair,
            SetupField::Wind => Icon::Wind,
            SetupField::FallDamage => Icon::HeartCrack,
            SetupField::Vehicles => Icon::Truck,
        }
    }

    pub fn value_label(&self, field: SetupField) -> String {
        if !self.enabled(field) {
            return tr(CLOSED_LABEL).to_string();
        }
        let settings = &self.settings;
        let map = &settings.map;
        let label = match field {
            SetupField::Seat(index) => self.seats.get(index).map_or("", |seat| seat_label(*seat)),
            SetupField::MapSize => settings.map_size.name_fr(),
            SetupField::Landform => map.landform.name_fr(),
            SetupField::Climate => map.climate.name_fr(),
            SetupField::Relief => map.relief.name_fr(),
            SetupField::Caves => map.caves.name_fr(),
            SetupField::Structures => map.structures.name_fr(),
            SetupField::Lakes => map.lakes.name_fr(),
            SetupField::Lava => map.lava.name_fr(),
            SetupField::Vegetation => map.vegetation.name_fr(),
            SetupField::Drawing => drawing_label(self.drawing),
            SetupField::BuildTime => return seconds_label(settings.build_seconds),
            SetupField::Units => return settings.units_per_player.to_string(),
            SetupField::TurnTime => return seconds_label(settings.turn_seconds),
            SetupField::Seasons => season_label(settings.seasons),
            SetupField::AimGuide => aim_label(settings.aim_guide),
            SetupField::GreatBridge
            | SetupField::Wind
            | SetupField::FallDamage
            | SetupField::Vehicles => {
                if self.switched_on(field) {
                    "Oui"
                } else {
                    "Non"
                }
            }
        };
        tr(label).to_string()
    }

    pub fn choices(&self, field: SetupField) -> Vec<Choice> {
        match field {
            SetupField::Seat(_) => {
                let icons = [Icon::User, Icon::Bot, Icon::Bot, Icon::Bot];
                let mut choices = with_icons(SEAT_CHOICES.map(seat_label).into_iter().zip(icons));
                if offers_remove_seat(self.seats.len()) {
                    choices.extend(with_icons([(REMOVE_LABEL, Icon::Minus)]));
                }
                choices
            }
            SetupField::MapSize => plain(MapSize::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Landform => plain(Landform::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Climate => with_icons(Climate::ALL.map(|v| v.name_fr()).into_iter().zip([
                Icon::Dices,
                Icon::CloudSun,
                Icon::Sun,
                Icon::Snowflake,
            ])),
            SetupField::Relief => plain(Relief::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Caves => plain(Caves::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Structures => plain(Structures::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Lakes => plain(Lakes::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Lava => plain(LavaPools::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Vegetation => plain(Vegetation::ALL.map(|v| tr(v.name_fr()).to_string())),
            SetupField::Drawing => with_icons(
                DRAWING_CHOICES
                    .map(drawing_label)
                    .into_iter()
                    .zip([Icon::Paintbrush, Icon::Mountain]),
            ),
            SetupField::BuildTime => plain(BUILD_SECONDS_CHOICES.map(seconds_label)),
            SetupField::Units => plain(UNIT_CHOICES.map(|v| v.to_string())),
            SetupField::TurnTime => plain(TURN_SECONDS_CHOICES.map(seconds_label)),
            SetupField::Seasons => with_icons(SeasonMode::ALL.map(|mode| {
                let icon = match mode {
                    SeasonMode::Off => Icon::Close,
                    SeasonMode::Auto => Icon::Refresh,
                    SeasonMode::Fixed(_) => season_icon(mode),
                };
                (season_label(mode), icon)
            })),
            SetupField::AimGuide => plain(AimGuide::ALL.map(|v| tr(aim_label(v)).to_string())),
            SetupField::GreatBridge
            | SetupField::Wind
            | SetupField::FallDamage
            | SetupField::Vehicles => Vec::new(),
        }
    }

    pub fn selected(&self, field: SetupField) -> Option<usize> {
        let settings = &self.settings;
        let map = &settings.map;
        match field {
            SetupField::Seat(index) => position(&SEAT_CHOICES, *self.seats.get(index)?),
            SetupField::MapSize => position(&MapSize::ALL, settings.map_size),
            SetupField::Landform => position(&Landform::ALL, map.landform),
            SetupField::Climate => position(&Climate::ALL, map.climate),
            SetupField::Relief => position(&Relief::ALL, map.relief),
            SetupField::Caves => position(&Caves::ALL, map.caves),
            SetupField::Structures => position(&Structures::ALL, map.structures),
            SetupField::Lakes => position(&Lakes::ALL, map.lakes),
            SetupField::Lava => position(&LavaPools::ALL, map.lava),
            SetupField::Vegetation => position(&Vegetation::ALL, map.vegetation),
            SetupField::Drawing => position(&DRAWING_CHOICES, self.drawing),
            SetupField::BuildTime => position(&BUILD_SECONDS_CHOICES, settings.build_seconds),
            SetupField::Units => position(&UNIT_CHOICES, settings.units_per_player),
            SetupField::TurnTime => position(&TURN_SECONDS_CHOICES, settings.turn_seconds),
            SetupField::Seasons => position(&SeasonMode::ALL, settings.seasons),
            SetupField::AimGuide => position(&AimGuide::ALL, settings.aim_guide),
            SetupField::GreatBridge
            | SetupField::Wind
            | SetupField::FallDamage
            | SetupField::Vehicles => None,
        }
    }

    pub fn switched_on(&self, field: SetupField) -> bool {
        match field {
            SetupField::GreatBridge => self.enabled(field) && self.settings.map.great_bridge,
            SetupField::Wind => self.settings.wind,
            SetupField::FallDamage => self.settings.fall_damage,
            SetupField::Vehicles => self.enabled(field) && self.settings.vehicles,
            _ => false,
        }
    }

    fn choose(&mut self, field: SetupField, index: usize) {
        if !self.enabled(field) {
            return;
        }
        let settings = &mut self.settings;
        let map = &mut settings.map;
        match field {
            SetupField::Seat(seat) => self.choose_seat(seat, index),
            SetupField::MapSize => pick(&mut settings.map_size, &MapSize::ALL, index),
            SetupField::Landform => pick(&mut map.landform, &Landform::ALL, index),
            SetupField::Climate => pick(&mut map.climate, &Climate::ALL, index),
            SetupField::Relief => pick(&mut map.relief, &Relief::ALL, index),
            SetupField::Caves => pick(&mut map.caves, &Caves::ALL, index),
            SetupField::Structures => pick(&mut map.structures, &Structures::ALL, index),
            SetupField::Lakes => pick(&mut map.lakes, &Lakes::ALL, index),
            SetupField::Lava => pick(&mut map.lava, &LavaPools::ALL, index),
            SetupField::Vegetation => pick(&mut map.vegetation, &Vegetation::ALL, index),
            SetupField::Drawing => {
                if let Some(&mode) = DRAWING_CHOICES.get(index) {
                    self.drawing = mode;
                    settings.terrain = mode;
                }
            }
            SetupField::BuildTime => {
                pick(&mut settings.build_seconds, &BUILD_SECONDS_CHOICES, index)
            }
            SetupField::Units => pick(&mut settings.units_per_player, &UNIT_CHOICES, index),
            SetupField::TurnTime => pick(&mut settings.turn_seconds, &TURN_SECONDS_CHOICES, index),
            SetupField::Seasons => pick(&mut settings.seasons, &SeasonMode::ALL, index),
            SetupField::AimGuide => pick(&mut settings.aim_guide, &AimGuide::ALL, index),
            SetupField::GreatBridge
            | SetupField::Wind
            | SetupField::FallDamage
            | SetupField::Vehicles => {}
        }
    }

    fn choose_seat(&mut self, seat: usize, index: usize) {
        if seat >= self.seats.len() {
            return;
        }
        if let Some(choice) = SEAT_CHOICES.get(index) {
            self.seats[seat] = *choice;
        } else if index == SEAT_CHOICES.len() && offers_remove_seat(self.seats.len()) {
            self.seats.remove(seat);
            self.settings.max_players = self.seats.len() as u8;
        }
    }

    pub fn set_seat_count(&mut self, count: usize) {
        let count = count.clamp(MIN_SEATS, MAX_SEATS);
        self.seats.resize(count, Seat::Bot(BotLevel::Moyen));
        self.settings.max_players = count as u8;
    }

    pub fn apply(&mut self, action: SetupAction) -> Option<ScreenEvent> {
        match action {
            SetupAction::Open(field) => {
                if self.enabled(field) && !field.is_switch() {
                    self.open = Some(field);
                }
            }
            SetupAction::Close => self.open = None,
            SetupAction::Choose(field, index) => {
                self.choose(field, index);
                self.open = None;
            }
            SetupAction::Switch(SetupField::GreatBridge) => {
                if self.enabled(SetupField::GreatBridge) {
                    self.settings.map.great_bridge = !self.settings.map.great_bridge;
                }
            }
            SetupAction::Switch(SetupField::Wind) => self.settings.wind = !self.settings.wind,
            SetupAction::Switch(SetupField::FallDamage) => {
                self.settings.fall_damage = !self.settings.fall_damage;
            }
            SetupAction::Switch(SetupField::Vehicles) => {
                if self.enabled(SetupField::Vehicles) {
                    self.settings.vehicles = !self.settings.vehicles;
                }
            }
            SetupAction::Switch(_) | SetupAction::CopyLink => {}
            SetupAction::Terrain(mode) => {
                self.settings.terrain = mode;
                if mode.is_handmade() {
                    self.drawing = mode;
                }
                self.open = None;
            }
            SetupAction::NewMap => self.seed = Rng::new(self.seed).next_u64(),
            SetupAction::AddSeat => self.set_seat_count(self.seats.len() + 1),
            SetupAction::Tab(tab) => {
                self.tab = tab;
                self.open = None;
            }
            SetupAction::Skin(index) => {
                self.open = None;
                return Some(ScreenEvent::OpenSkins(SkinTarget::Seat(index)));
            }
            SetupAction::Start => {
                self.open = None;
                return Some(ScreenEvent::StartLocal);
            }
            SetupAction::Back => {
                self.open = None;
                return Some(ScreenEvent::Back);
            }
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
    use sf_game::WeaponKind;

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
    fn settings_without_an_aim_guide_field_load_as_short() {
        let mut value = serde_json::to_value(GameSettings::default()).expect("serialize");
        let object = value.as_object_mut().expect("object");
        assert!(object.remove("aim_guide").is_some());
        let loaded: GameSettings = serde_json::from_value(value).expect("deserialize");
        assert_eq!(loaded.aim_guide, AimGuide::Short);
    }

    #[test]
    fn aim_guide_choice_switches_the_guide() {
        let mut setup = LocalSetup::new();
        assert_eq!(setup.settings.aim_guide, AimGuide::Short);
        assert_eq!(
            setup.apply(SetupAction::Choose(SetupField::AimGuide, 2)),
            None
        );
        assert_eq!(setup.settings.aim_guide, AimGuide::Full);
        setup.apply(SetupAction::Choose(SetupField::AimGuide, 0));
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
        assert_eq!(setup.seats.len(), 8);
        assert_eq!(setup.settings.max_players, 8);
        assert_eq!(setup.seats[3], Seat::Bot(BotLevel::Moyen));
        setup.set_seat_count(0);
        assert_eq!(setup.seats.len(), 2);
        assert_eq!(setup.settings.max_players, 2);
        assert_eq!(setup.seats[0], Seat::Human);
    }

    #[test]
    fn actions_edit_the_settings() {
        let mut setup = LocalSetup::new();
        assert_eq!(setup.apply(SetupAction::AddSeat), None);
        assert_eq!(setup.seats.len(), 3);
        setup.apply(SetupAction::Choose(SetupField::MapSize, 2));
        setup.apply(SetupAction::Choose(SetupField::Units, 2));
        setup.apply(SetupAction::Choose(SetupField::TurnTime, 5));
        setup.apply(SetupAction::Switch(SetupField::Wind));
        setup.apply(SetupAction::Switch(SetupField::FallDamage));
        assert_eq!(setup.settings.map_size, MapSize::Large);
        assert_eq!(setup.settings.units_per_player, 3);
        assert_eq!(setup.settings.turn_seconds, 60);
        assert!(!setup.settings.wind);
        assert!(!setup.settings.fall_damage);
        assert_eq!(setup.apply(SetupAction::CopyLink), None);
        assert_eq!(
            setup.apply(SetupAction::Start),
            Some(ScreenEvent::StartLocal)
        );
        assert_eq!(setup.apply(SetupAction::Back), Some(ScreenEvent::Back));
    }

    #[test]
    fn seconds_are_written_in_minutes_from_one_minute() {
        let labels = [45, 60, 90, 65, 120].map(seconds_label);
        assert_eq!(labels, ["45 s", "1 min", "1 min 30", "1 min 05", "2 min"]);
    }

    #[test]
    fn every_choice_can_be_picked() {
        let fields = GENERATED_FIELDS
            .into_iter()
            .chain(DRAWN_FIELDS)
            .chain(RULE_FIELDS)
            .chain([SetupField::Seat(0)])
            .filter(|field| !field.is_switch());
        for field in fields {
            let count = LocalSetup::new().choices(field).len();
            assert!(count >= 2, "{field:?}");
            for index in 0..count {
                let mut setup = LocalSetup::new();
                let choice = setup.choices(field)[index].clone();
                if choice.label == REMOVE_LABEL {
                    continue;
                }
                setup.apply(SetupAction::Open(field));
                assert_eq!(setup.open, Some(field));
                setup.apply(SetupAction::Choose(field, index));
                assert_eq!(setup.selected(field), Some(index), "{field:?}");
                assert_eq!(setup.value_label(field), choice.label, "{field:?}");
                assert_eq!(setup.open, None);
            }
            let mut setup = LocalSetup::new();
            let before = setup.clone();
            setup.apply(SetupAction::Open(field));
            setup.apply(SetupAction::Choose(field, 99));
            assert_eq!(setup, before, "{field:?}");
        }
    }

    #[test]
    fn the_terrain_is_the_first_option_after_the_size() {
        assert_eq!(
            GENERATED_FIELDS[..3],
            [
                SetupField::MapSize,
                SetupField::Landform,
                SetupField::GreatBridge
            ]
        );
        let setup = LocalSetup::new();
        assert_eq!(SetupField::Landform.label(), "Terrain");
        assert_eq!(SetupField::GreatBridge.label(), "Grand pont");
        assert!(SetupField::GreatBridge.is_switch());
        let labels: Vec<String> = setup
            .choices(SetupField::Landform)
            .into_iter()
            .map(|choice| choice.label)
            .collect();
        assert_eq!(labels, ["Île", "Deux îles", "Caverne"]);
    }

    #[test]
    fn the_great_bridge_needs_two_islands() {
        let mut setup = LocalSetup::new();
        assert!(!setup.enabled(SetupField::GreatBridge));
        setup.apply(SetupAction::Switch(SetupField::GreatBridge));
        assert!(!setup.settings.map.great_bridge);
        setup.apply(SetupAction::Choose(SetupField::Landform, 1));
        assert!(setup.enabled(SetupField::GreatBridge));
        setup.apply(SetupAction::Switch(SetupField::GreatBridge));
        assert!(setup.settings.map.great_bridge);
        assert!(setup.switched_on(SetupField::GreatBridge));
        assert_eq!(setup.value_label(SetupField::GreatBridge), "Oui");
        setup.apply(SetupAction::Choose(SetupField::Landform, 0));
        assert!(!setup.switched_on(SetupField::GreatBridge));
    }

    #[test]
    fn turn_times_go_from_ten_seconds_to_three_minutes() {
        let setup = LocalSetup::new();
        let labels: Vec<String> = setup
            .choices(SetupField::TurnTime)
            .into_iter()
            .map(|choice| choice.label)
            .collect();
        assert_eq!(
            labels,
            [
                "10 s", "15 s", "20 s", "30 s", "45 s", "1 min", "1 min 30", "2 min", "3 min"
            ]
        );
        for seconds in TURN_SECONDS_CHOICES {
            let settings = GameSettings {
                turn_seconds: seconds,
                ..GameSettings::default()
            };
            assert_eq!(settings.sanitized().turn_seconds, seconds);
        }
    }

    #[test]
    fn an_unlisted_value_still_has_a_label() {
        let mut setup = LocalSetup::new();
        setup.settings.turn_seconds = 50;
        assert_eq!(setup.selected(SetupField::TurnTime), None);
        assert_eq!(setup.value_label(SetupField::TurnTime), "50 s");
    }

    #[test]
    fn removing_a_seat_keeps_the_others() {
        let mut setup = LocalSetup::new();
        setup.set_seat_count(3);
        setup.seats = vec![
            Seat::Human,
            Seat::Bot(BotLevel::Faible),
            Seat::Bot(BotLevel::Fort),
        ];
        let remove = setup.choices(SetupField::Seat(1)).len() - 1;
        assert_eq!(
            setup.choices(SetupField::Seat(1))[remove].label,
            REMOVE_LABEL
        );
        setup.apply(SetupAction::Choose(SetupField::Seat(1), remove));
        assert_eq!(setup.seats, vec![Seat::Human, Seat::Bot(BotLevel::Fort)]);
        assert_eq!(setup.settings.max_players, 2);
    }

    #[test]
    fn two_seats_cannot_be_removed() {
        let mut setup = LocalSetup::new();
        assert_eq!(setup.choices(SetupField::Seat(0)).len(), SEAT_CHOICES.len());
        setup.apply(SetupAction::Choose(SetupField::Seat(0), SEAT_CHOICES.len()));
        assert_eq!(setup.seats.len(), MIN_SEATS);
    }

    fn assert_closed(setup: &mut LocalSetup, field: SetupField) {
        assert!(!setup.enabled(field));
        assert_eq!(setup.value_label(field), "Sans");
        setup.apply(SetupAction::Open(field));
        assert_eq!(setup.open, None);
    }

    #[test]
    fn lava_needs_caves() {
        let mut setup = LocalSetup::new();
        assert!(setup.enabled(SetupField::Lava));
        setup.apply(SetupAction::Choose(SetupField::Caves, 0));
        assert_eq!(setup.settings.map.caves, Caves::None);
        assert_closed(&mut setup, SetupField::Lava);
    }

    #[test]
    fn seasons_need_a_generated_map() {
        let mut setup = LocalSetup::new();
        setup.apply(SetupAction::Choose(SetupField::Seasons, 1));
        assert_eq!(setup.settings.seasons, SeasonMode::Auto);
        setup.apply(SetupAction::Terrain(TerrainMode::Drawn));
        assert_closed(&mut setup, SetupField::Seasons);
        setup.apply(SetupAction::Choose(SetupField::Seasons, 0));
        assert_eq!(setup.settings.seasons, SeasonMode::Auto);
        assert_eq!(setup.settings.sanitized().seasons, SeasonMode::Off);
    }

    #[test]
    fn the_drawn_button_keeps_the_last_drawing() {
        let mut setup = LocalSetup::new();
        assert_eq!(setup.drawing, TerrainMode::Drawn);
        setup.apply(SetupAction::Terrain(TerrainMode::Drawn));
        assert_eq!(setup.map_fields(), DRAWN_FIELDS);
        setup.apply(SetupAction::Choose(SetupField::Drawing, 1));
        assert_eq!(setup.settings.terrain, TerrainMode::Shaped);
        assert_eq!(setup.map_fields(), SHAPED_FIELDS);
        assert_eq!(setup.value_label(SetupField::Drawing), "Forme de la carte");
        assert!(setup.enabled(SetupField::Seasons));
        setup.apply(SetupAction::Terrain(TerrainMode::Generated));
        assert_eq!(setup.drawing, TerrainMode::Shaped);
        assert!(!setup.map_fields().contains(&SetupField::Drawing));
        setup.apply(SetupAction::Terrain(setup.drawing));
        assert_eq!(setup.settings.terrain, TerrainMode::Shaped);
        setup.apply(SetupAction::Choose(SetupField::Drawing, 0));
        assert_eq!(setup.settings.terrain, TerrainMode::Drawn);
        assert_eq!(setup.value_label(SetupField::Drawing), "Terrain libre");
    }

    #[test]
    fn the_plane_weapons_come_back_with_the_island() {
        let mut setup = LocalSetup::new();
        setup.apply(SetupAction::Choose(SetupField::Seasons, 1));
        let before = setup.settings.clone();
        setup.apply(SetupAction::Choose(SetupField::Landform, 2));
        assert_eq!(setup.settings.map.landform, Landform::Cavern);
        for field in [
            SetupField::Caves,
            SetupField::Vegetation,
            SetupField::Seasons,
        ] {
            assert_closed(&mut setup, field);
        }
        assert!(setup.enabled(SetupField::Lava));
        assert!(setup.enabled(SetupField::Structures));
        assert!(!setup.settings.allows(WeaponKind::Airstrike));
        assert_eq!(setup.settings.sanitized().ammo, before.ammo);
        setup.apply(SetupAction::Choose(SetupField::Landform, 0));
        assert!(setup.settings.allows(WeaponKind::Airstrike));
        assert_eq!(setup.settings, before);
        assert!(setup.enabled(SetupField::Caves));
        assert!(setup.enabled(SetupField::Seasons));
    }

    #[test]
    fn vehicles_are_off_by_default_and_closed_underground() {
        let mut setup = LocalSetup::new();
        assert!(RULE_FIELDS.contains(&SetupField::Vehicles));
        assert_eq!(SetupField::Vehicles.label(), "Engins");
        assert!(SetupField::Vehicles.is_switch());
        assert_eq!(setup.icon(SetupField::Vehicles), Icon::Truck);
        assert_eq!(setup.value_label(SetupField::Vehicles), "Non");
        setup.apply(SetupAction::Switch(SetupField::Vehicles));
        assert!(setup.settings.vehicles);
        assert_eq!(setup.value_label(SetupField::Vehicles), "Oui");
        setup.settings.map.landform = Landform::Cavern;
        assert_closed(&mut setup, SetupField::Vehicles);
        setup.apply(SetupAction::Switch(SetupField::Vehicles));
        setup.settings.map.landform = Landform::Island;
        assert!(setup.switched_on(SetupField::Vehicles));
        setup.settings.map.landform = Landform::Cavern;
        setup.apply(SetupAction::Terrain(TerrainMode::Drawn));
        assert!(setup.enabled(SetupField::Vehicles));
        assert!(setup.switched_on(SetupField::Vehicles));
    }

    #[test]
    fn switches_flip_their_setting() {
        for field in RULE_FIELDS.into_iter().filter(|field| field.is_switch()) {
            let mut setup = LocalSetup::new();
            let starts_on = field != SetupField::Vehicles;
            let shown = |on: bool| if on { "Oui" } else { "Non" };
            assert_eq!(setup.switched_on(field), starts_on);
            assert_eq!(setup.value_label(field), shown(starts_on));
            setup.apply(SetupAction::Open(field));
            assert_eq!(setup.open, None);
            setup.apply(SetupAction::Switch(field));
            assert_eq!(setup.switched_on(field), !starts_on);
            assert_eq!(setup.value_label(field), shown(!starts_on));
            setup.apply(SetupAction::Switch(field));
            assert_eq!(setup, LocalSetup::new());
        }
    }

    #[test]
    fn a_new_map_changes_only_the_seed() {
        let mut setup = LocalSetup::new();
        let mut again = LocalSetup::new();
        let before = setup.settings.clone();
        let mut seeds = vec![setup.seed];
        for _ in 0..5 {
            setup.apply(SetupAction::NewMap);
            again.apply(SetupAction::NewMap);
            assert_eq!(setup.seed, again.seed);
            assert!(!seeds.contains(&setup.seed));
            seeds.push(setup.seed);
        }
        assert_eq!(setup.settings, before);
    }

    #[test]
    fn opening_the_page_sets_the_seed_and_closes_the_list() {
        let mut setup = LocalSetup::new();
        setup.apply(SetupAction::Open(SetupField::MapSize));
        assert!(setup.close());
        assert!(!setup.close());
        setup.apply(SetupAction::Open(SetupField::MapSize));
        setup.open_page(SetupTab::Players, 7);
        assert_eq!(
            (setup.tab, setup.seed, setup.open),
            (SetupTab::Players, 7, None)
        );
    }

    #[test]
    fn tab_switches_without_touching_settings() {
        let mut setup = LocalSetup::new();
        let before = setup.settings.clone();
        assert_eq!(setup.tab, SetupTab::Map);
        setup.apply(SetupAction::Open(SetupField::Units));
        assert_eq!(setup.apply(SetupAction::Tab(SetupTab::Rules)), None);
        assert_eq!((setup.tab, setup.open), (SetupTab::Rules, None));
        assert_eq!(setup.settings, before);
        assert_eq!(setup.seats.len(), 2);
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
