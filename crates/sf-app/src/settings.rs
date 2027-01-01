use crate::bindings::Bindings;
use crate::gamepad::PadBindings;
use crate::graphics::GraphicsSettings;
use crate::language::LanguageChoice;
use crate::touch_settings::TouchSettings;
use crate::tutorial::TutorialProgress;
use crate::volume::Volume;
use crate::zoom_sensitivity::ZoomSensitivity;
use serde::{Deserialize, Deserializer, Serialize};
use sf_assets::skin::{Skin, SkinCode};
#[cfg(not(target_os = "emscripten"))]
use std::path::{Path, PathBuf};

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub bindings: Bindings,
    #[serde(deserialize_with = "lenient_gamepad")]
    pub gamepad: PadBindings,
    #[serde(deserialize_with = "lenient_graphics")]
    pub graphics: GraphicsSettings,
    #[serde(deserialize_with = "lenient_touch")]
    pub touch: TouchSettings,
    #[serde(deserialize_with = "lenient_volume")]
    pub volume: Volume,
    #[serde(deserialize_with = "lenient_zoom_sensitivity")]
    pub zoom_sensitivity: ZoomSensitivity,
    #[serde(deserialize_with = "lenient_skins")]
    pub skins: SkinSettings,
    #[serde(deserialize_with = "lenient_tutorial")]
    pub tutorial: TutorialProgress,
    pub player_bubbles: bool,
    pub game_help: bool,
    pub vibration: bool,
    pub language: LanguageChoice,
}

pub const SKIN_SEATS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SkinSettings {
    #[serde(deserialize_with = "completed_seats")]
    pub seats: [SkinCode; SKIN_SEATS],
    #[serde(deserialize_with = "upgraded_skin")]
    pub online: SkinCode,
}

impl Default for SkinSettings {
    fn default() -> Self {
        SkinSettings {
            seats: std::array::from_fn(|seat| Skin::default_for(seat).to_code()),
            online: Skin::default_for(0).to_code(),
        }
    }
}

fn completed_seats<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<[SkinCode; SKIN_SEATS], D::Error> {
    let stored = Vec::<Vec<u8>>::deserialize(deserializer)?;
    let mut seats = SkinSettings::default().seats;
    for (seat, code) in seats.iter_mut().zip(stored) {
        *seat = upgraded(&code)?;
    }
    Ok(seats)
}

fn upgraded<E: serde::de::Error>(stored: &[u8]) -> Result<SkinCode, E> {
    Skin::upgraded_code(stored).ok_or_else(|| E::custom("invalid skin code"))
}

fn upgraded_skin<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SkinCode, D::Error> {
    upgraded(&Vec::<u8>::deserialize(deserializer)?)
}

fn lenient_skins<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SkinSettings, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn lenient_graphics<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<GraphicsSettings, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn lenient_gamepad<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PadBindings, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn lenient_volume<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Volume, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn lenient_zoom_sensitivity<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<ZoomSensitivity, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn lenient_touch<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TouchSettings, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn lenient_tutorial<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<TutorialProgress, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: SETTINGS_VERSION,
            bindings: Bindings::default(),
            gamepad: PadBindings::default(),
            graphics: GraphicsSettings::default(),
            touch: TouchSettings::default(),
            volume: Volume::default(),
            zoom_sensitivity: ZoomSensitivity::default(),
            skins: SkinSettings::default(),
            tutorial: TutorialProgress::default(),
            player_bubbles: false,
            game_help: true,
            vibration: true,
            language: LanguageChoice::default(),
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings, serde_json::Error> {
        serde_json::from_str(text)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_stored(text: Option<&str>) -> Settings {
        let Some(text) = text else {
            return Settings::default();
        };
        match Settings::parse(text) {
            Ok(settings) => settings,
            Err(error) => {
                log::warn!("settings unreadable, using defaults: {error}");
                Settings::default()
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    pub home: Option<String>,
    pub xdg_config_home: Option<String>,
    pub app_data: Option<String>,
}

#[cfg(not(target_os = "emscripten"))]
fn non_empty(value: Option<&String>) -> Option<&str> {
    value.map(String::as_str).filter(|value| !value.is_empty())
}

#[cfg(not(target_os = "emscripten"))]
pub fn config_path(platform: Platform, env: &Environment) -> Option<PathBuf> {
    let home = non_empty(env.home.as_ref());
    match platform {
        Platform::MacOs => Some(
            PathBuf::from(home?)
                .join("Library")
                .join("Application Support")
                .join("Sand Fight")
                .join("settings.json"),
        ),
        Platform::Windows => Some(
            PathBuf::from(non_empty(env.app_data.as_ref())?)
                .join("Sand Fight")
                .join("settings.json"),
        ),
        Platform::Linux => {
            let base = match non_empty(env.xdg_config_home.as_ref()) {
                Some(xdg) => PathBuf::from(xdg),
                None => PathBuf::from(home?).join(".config"),
            };
            Some(base.join("sandfight").join("settings.json"))
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
pub fn settings_path(
    private: Option<PathBuf>,
    platform: Platform,
    env: &Environment,
) -> Option<PathBuf> {
    private
        .map(|directory| directory.join("settings.json"))
        .or_else(|| config_path(platform, env))
}

#[cfg(not(target_os = "emscripten"))]
fn current_platform() -> Platform {
    if cfg!(target_os = "macos") {
        Platform::MacOs
    } else if cfg!(windows) {
        Platform::Windows
    } else {
        Platform::Linux
    }
}

#[cfg(not(target_os = "emscripten"))]
fn current_environment() -> Environment {
    Environment {
        home: std::env::var("HOME").ok(),
        xdg_config_home: std::env::var("XDG_CONFIG_HOME").ok(),
        app_data: std::env::var("APPDATA").ok(),
    }
}

#[cfg(not(target_os = "emscripten"))]
fn stored_path() -> Option<PathBuf> {
    settings_path(
        crate::platform::data_dir(),
        current_platform(),
        &current_environment(),
    )
}

#[cfg(not(target_os = "emscripten"))]
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

#[cfg(not(target_os = "emscripten"))]
pub fn load() -> Settings {
    let Some(path) = stored_path() else {
        log::warn!("no settings directory, using defaults");
        return Settings::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => Settings::from_stored(Some(&text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(error) => {
            log::warn!("settings unreadable, using defaults: {error}");
            Settings::default()
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
pub fn save(settings: &Settings) {
    let Some(path) = stored_path() else {
        log::warn!("no settings directory, settings not saved");
        return;
    };
    if let Err(error) = write_atomic(&path, &settings.to_json()) {
        log::warn!("settings not saved: {error}");
    }
}

#[cfg(target_os = "emscripten")]
pub fn load() -> Settings {
    Settings::from_stored(crate::web::storage_read().as_deref())
}

#[cfg(target_os = "emscripten")]
pub fn save(settings: &Settings) {
    if !crate::web::storage_write(&settings.to_json()) {
        log::warn!("settings not saved");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::Action;
    use crate::graphics::Preset;
    use crate::input::Key;
    use sf_lang::Lang;

    #[test]
    fn old_settings_follow_the_system() {
        let old = Settings::parse(r#"{"version":1,"player_bubbles":true}"#).unwrap();
        assert_eq!(old.language, LanguageChoice::Auto);
        assert!(old.player_bubbles);
        assert!(old.to_json().contains(r#""language": "auto""#));
        let settings = Settings {
            language: LanguageChoice::Fixed(Lang::Pt),
            ..Settings::default()
        };
        assert!(settings.to_json().contains(r#""language": "pt""#));
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert_eq!(loaded.language, settings.language);
    }

    #[test]
    fn an_unknown_language_keeps_the_other_settings() {
        for stored in [r#""xx""#, r#""zh""#, "7", "null", "[1]"] {
            let text = format!(r#"{{"language":{stored},"player_bubbles":true}}"#);
            let loaded = Settings::parse(&text).unwrap();
            assert_eq!(loaded.language, LanguageChoice::Auto, "{stored}");
            assert!(loaded.player_bubbles, "{stored}");
        }
    }

    #[test]
    fn seat_skins_persist() {
        let old = Settings::parse("{\"version\":1}").unwrap();
        assert_eq!(old.skins, SkinSettings::default());
        assert_eq!(old.skins.seats[2], Skin::default_for(2).to_code());
        assert_eq!(old.skins.online, Skin::default_for(0).to_code());
        let broken = Settings::parse("{\"skins\":{\"seats\":\"x\"}}").unwrap();
        assert_eq!(broken.skins, SkinSettings::default());
        let mut settings = Settings::default();
        settings.skins.seats[1] = [5, 3, 2, 4, 6];
        settings.skins.online = [6, 1, 4, 2, 7];
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert_eq!(loaded.skins, settings.skins);
    }

    #[test]
    fn settings_with_four_seats_keep_their_skins() {
        let old = "{\"skins\":{\"seats\":[[1,1,1,1],[2,2,2,2],[3,3,3,3],[4,4,4,4]],\"online\":[5,3,2,4]}}";
        let loaded = Settings::parse(old).unwrap().skins;
        assert_eq!(
            loaded.seats[..4],
            [
                [1, 1, 1, 1, 0],
                [2, 2, 2, 2, 0],
                [3, 3, 3, 3, 0],
                [4, 4, 4, 4, 0]
            ]
        );
        for (seat, code) in loaded.seats.iter().enumerate().skip(4) {
            assert_eq!(*code, Skin::default_for(seat).to_code());
        }
        assert_eq!(SKIN_SEATS, 8);
        assert_eq!(loaded.online, [5, 3, 2, 4, 0]);
    }

    #[test]
    fn a_code_of_a_wrong_length_gives_the_default_skins() {
        let broken = Settings::parse(r#"{"skins":{"online":[1,2,3]}}"#).unwrap();
        assert_eq!(broken.skins, SkinSettings::default());
    }

    #[test]
    fn finished_missions_persist() {
        let old = Settings::parse("{\"version\":1}").unwrap();
        assert_eq!(old.tutorial.levels_done(), 0);
        let broken = Settings::parse("{\"tutorial\":[1,2]}").unwrap();
        assert_eq!(broken.tutorial.levels_done(), 0);
        let mut settings = Settings::default();
        let drill = sf_game::tutorial::Subject::Weapon(sf_game::WeaponKind::Drill);
        let easy = sf_game::tutorial::Level::Easy;
        settings.tutorial.finish(drill, easy, 1);
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert!(loaded.tutorial.is_done(drill, easy));
        assert_eq!(loaded.tutorial.levels_done(), 1);
    }

    #[test]
    fn player_bubbles_default_to_off() {
        assert!(!Settings::default().player_bubbles);
        let settings = Settings {
            player_bubbles: true,
            ..Settings::default()
        };
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert!(loaded.player_bubbles);
    }

    #[test]
    fn a_settings_file_without_player_bubbles_keeps_them_off() {
        let old = Settings::parse(r#"{"version":1,"graphics":{"show_stats":true}}"#).unwrap();
        assert!(!old.player_bubbles);
    }

    #[test]
    fn touch_section_defaults_and_survives_garbage() {
        let old = Settings::parse("{\"version\":1}").unwrap();
        assert_eq!(old.touch, TouchSettings::default());
        let broken = Settings::parse("{\"touch\":{\"controls\":\"Bogus\"}}").unwrap();
        assert_eq!(broken.touch, TouchSettings::default());
        let mut settings = Settings::default();
        settings.touch.controls = crate::touch_settings::TouchControls::Never;
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert_eq!(
            loaded.touch.controls,
            crate::touch_settings::TouchControls::Never
        );
    }

    #[test]
    fn volume_defaults_for_old_files_and_round_trips() {
        let old = Settings::parse(r#"{"version":1,"graphics":{"show_stats":true}}"#).unwrap();
        assert_eq!(old.volume, Volume::ThreeQuarters);
        assert!(old.graphics.show_stats);
        let broken = Settings::parse(r#"{"volume":"Loud"}"#).unwrap();
        assert_eq!(broken.volume, Volume::ThreeQuarters);
        let settings = Settings {
            volume: Volume::Muted,
            ..Settings::default()
        };
        assert_eq!(
            Settings::parse(&settings.to_json()).unwrap().volume,
            Volume::Muted
        );
    }

    #[test]
    fn previous_release_file_stays_readable() {
        let text = r#"{
            "version": 1,
            "touch": {"controls": "Never", "opacity": "High"},
            "graphics": {"preset": "Quality", "vsync": false, "show_stats": true}
        }"#;
        let loaded = Settings::parse(text).unwrap();
        assert_eq!(
            loaded.touch.controls,
            crate::touch_settings::TouchControls::Never
        );
        assert_eq!(
            loaded.touch.opacity,
            crate::touch_settings::PadOpacity::High
        );
        assert_eq!(loaded.graphics.preset, Preset::Quality);
        assert!(!loaded.graphics.vsync);
        assert!(loaded.graphics.show_stats);
        assert_eq!(loaded.volume, Volume::default());
    }

    #[test]
    fn json_round_trip() {
        let mut settings = Settings::default();
        settings.bindings.assign(Action::Fire, 1, Key::F, Some('f'));
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert_eq!(loaded, settings);
    }

    #[test]
    fn partial_file_keeps_defaults() {
        let loaded = Settings::parse(r#"{"bindings":{"Fire":[{"key":"F"}]}}"#).unwrap();
        assert_eq!(loaded.version, SETTINGS_VERSION);
        assert_eq!(
            loaded.bindings.keys(Action::Fire).collect::<Vec<_>>(),
            [Key::F]
        );
        assert_eq!(
            loaded.bindings.keys(Action::Jump).collect::<Vec<_>>(),
            [Key::Enter]
        );
        assert_eq!(Settings::parse("{}").unwrap(), Settings::default());
    }

    #[test]
    fn old_settings_files_get_the_default() {
        let loaded = Settings::parse(r#"{"version":1,"volume":"Half"}"#).unwrap();
        assert_eq!(loaded.zoom_sensitivity.percent(), 100);
        assert_eq!(loaded.volume, Volume::Half);
    }

    #[test]
    fn a_damaged_value_falls_back_to_the_default() {
        for value in [r#""fast""#, "-5", "1.5", "null", "[1]"] {
            let text = format!(r#"{{"zoom_sensitivity":{value},"volume":"Half"}}"#);
            let loaded = Settings::parse(&text).unwrap();
            assert_eq!(loaded.zoom_sensitivity.percent(), 100, "{value}");
            assert_eq!(loaded.volume, Volume::Half);
        }
        let high = Settings::parse(r#"{"zoom_sensitivity":5000}"#).unwrap();
        assert_eq!(high.zoom_sensitivity.percent(), 300);
    }

    #[test]
    fn the_zoom_sensitivity_round_trips() {
        let settings = Settings {
            zoom_sensitivity: ZoomSensitivity::from_percent(175),
            ..Settings::default()
        };
        assert_eq!(Settings::parse(&settings.to_json()).unwrap(), settings);
    }

    #[test]
    fn gamepad_bindings_round_trip() {
        let mut settings = Settings::default();
        settings
            .gamepad
            .assign(Action::Fire, 1, crate::gamepad::Button::R1);
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert_eq!(loaded, settings);
    }

    #[test]
    fn missing_or_broken_gamepad_section_keeps_defaults() {
        let missing = Settings::parse(r#"{"bindings":{"Fire":[{"key":"F"}]}}"#).unwrap();
        assert_eq!(missing.gamepad, PadBindings::default());
        let broken =
            Settings::parse(r#"{"gamepad":[1,2],"bindings":{"Fire":[{"key":"F"}]}}"#).unwrap();
        assert_eq!(broken.gamepad, PadBindings::default());
        assert_eq!(
            broken.bindings.keys(Action::Fire).collect::<Vec<_>>(),
            [Key::F]
        );
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let loaded = Settings::parse(r#"{"version":1,"graphics":{"x":1},"extra":true}"#).unwrap();
        assert_eq!(loaded, Settings::default());
    }

    #[test]
    fn graphics_round_trip() {
        let settings = Settings {
            graphics: GraphicsSettings {
                vsync: false,
                show_stats: true,
                ..GraphicsSettings::for_preset(Preset::Ultra, false)
            },
            ..Settings::default()
        };
        let loaded = Settings::parse(&settings.to_json()).unwrap();
        assert_eq!(loaded, settings);
    }

    #[test]
    fn partial_graphics_keep_defaults() {
        let loaded = Settings::parse(r#"{"graphics":{"interpolation":true}}"#).unwrap();
        assert!(loaded.graphics.interpolation);
        assert_eq!(
            GraphicsSettings {
                interpolation: false,
                ..loaded.graphics
            },
            GraphicsSettings::default()
        );
    }

    #[test]
    fn bad_graphics_values_keep_the_bindings() {
        let text = r#"{"bindings":{"Fire":[{"key":"F"}]},"graphics":{"particles":"Lots"}}"#;
        let loaded = Settings::parse(text).unwrap();
        assert_eq!(loaded.graphics, GraphicsSettings::default());
        assert_eq!(
            loaded.bindings.keys(Action::Fire).collect::<Vec<_>>(),
            [Key::F]
        );
    }

    #[test]
    fn invalid_content_gives_defaults() {
        assert_eq!(Settings::from_stored(Some("not json")), Settings::default());
        assert_eq!(Settings::from_stored(Some("[1,2]")), Settings::default());
        assert_eq!(Settings::from_stored(None), Settings::default());
    }

    #[cfg(not(target_os = "emscripten"))]
    fn environment(home: &str, xdg: &str, app_data: &str) -> Environment {
        let some = |value: &str| (!value.is_empty()).then(|| value.to_string());
        Environment {
            home: some(home),
            xdg_config_home: some(xdg),
            app_data: some(app_data),
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn paths_per_platform() {
        let env = environment("/home/ada", "", "");
        assert_eq!(
            config_path(Platform::MacOs, &env).unwrap(),
            PathBuf::from("/home/ada")
                .join("Library")
                .join("Application Support")
                .join("Sand Fight")
                .join("settings.json")
        );
        assert_eq!(
            config_path(Platform::Linux, &env).unwrap(),
            PathBuf::from("/home/ada")
                .join(".config")
                .join("sandfight")
                .join("settings.json")
        );
        let xdg = environment("/home/ada", "/cfg", "");
        assert_eq!(
            config_path(Platform::Linux, &xdg).unwrap(),
            PathBuf::from("/cfg")
                .join("sandfight")
                .join("settings.json")
        );
        let windows = environment("", "", "C:\\Users\\ada\\AppData\\Roaming");
        assert_eq!(
            config_path(Platform::Windows, &windows).unwrap(),
            PathBuf::from("C:\\Users\\ada\\AppData\\Roaming")
                .join("Sand Fight")
                .join("settings.json")
        );
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn settings_live_in_the_private_directory() {
        let env = environment("/home/ada", "", "");
        let private = PathBuf::from("/data/user/0/julesgrc0.sandfight.game/files");
        assert_eq!(
            settings_path(Some(private.clone()), Platform::Linux, &env).unwrap(),
            private.join("settings.json")
        );
        assert_eq!(
            settings_path(None, Platform::Linux, &env),
            config_path(Platform::Linux, &env)
        );
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn missing_variables_give_no_path() {
        let empty = Environment::default();
        for platform in [Platform::MacOs, Platform::Windows, Platform::Linux] {
            assert_eq!(config_path(platform, &empty), None);
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn atomic_write_creates_directories_and_replaces() {
        let root = std::env::temp_dir().join(format!("sandfight-settings-{}", std::process::id()));
        let path = root.join("nested").join("settings.json");
        write_atomic(&path, "first").unwrap();
        write_atomic(&path, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        assert!(!root.join("nested").join("settings.json.tmp").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
