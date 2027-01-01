use crate::language::{self, LanguageChoice};
use crate::layout::Rect;
use crate::menu_plan::MenuMetrics;
use crate::settings::Settings;
use crate::touch_settings::TouchOption;
use sf_lang::{Lang, fill, tr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneralOption {
    Language,
    Volume,
    ZoomSensitivity,
    Touch(TouchOption),
    Vibration,
    PlayerBubbles,
    GameHelp,
    ShowStats,
}

const SILENT_GENERAL_OPTIONS: [GeneralOption; 8] = [
    GeneralOption::Language,
    GeneralOption::Volume,
    GeneralOption::ZoomSensitivity,
    GeneralOption::Touch(TouchOption::Controls),
    GeneralOption::Touch(TouchOption::Opacity),
    GeneralOption::PlayerBubbles,
    GeneralOption::GameHelp,
    GeneralOption::ShowStats,
];

pub fn general_options(vibrates: bool) -> &'static [GeneralOption] {
    if vibrates {
        &GENERAL_OPTIONS
    } else {
        &SILENT_GENERAL_OPTIONS
    }
}

pub const GENERAL_OPTIONS: [GeneralOption; 9] = [
    GeneralOption::Language,
    GeneralOption::Volume,
    GeneralOption::ZoomSensitivity,
    GeneralOption::Touch(TouchOption::Controls),
    GeneralOption::Touch(TouchOption::Opacity),
    GeneralOption::Vibration,
    GeneralOption::PlayerBubbles,
    GeneralOption::GameHelp,
    GeneralOption::ShowStats,
];

impl GeneralOption {
    pub fn label(self) -> &'static str {
        match self {
            GeneralOption::Language => "Langue",
            GeneralOption::Volume => "Volume",
            GeneralOption::ZoomSensitivity => "Sensibilité du zoom",
            GeneralOption::Touch(option) => option.label(),
            GeneralOption::Vibration => "Vibrations",
            GeneralOption::PlayerBubbles => "Bulles des joueurs",
            GeneralOption::GameHelp => "Aides en jeu",
            GeneralOption::ShowStats => "Afficher les performances",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            GeneralOption::Language => "Langue des menus et des messages",
            GeneralOption::Volume => "Niveau sonore de tous les effets",
            GeneralOption::ZoomSensitivity => "Vitesse du zoom à la molette et au pincement",
            GeneralOption::Touch(option) => option.help(),
            GeneralOption::Vibration => "Le téléphone vibre aux appuis, aux tirs et aux dégâts.",
            GeneralOption::PlayerBubbles => {
                "Répliques au-dessus des joueurs humains. Les bots parlent toujours."
            }
            GeneralOption::GameHelp => {
                "Commandes à utiliser près d'un véhicule et rappel des boutons en bataille."
            }
            GeneralOption::ShowStats => {
                "Affiche les images par seconde et le coût de la simulation (F3)"
            }
        }
    }
}

fn language_value(choice: LanguageChoice, system: Lang) -> String {
    match choice {
        LanguageChoice::Auto => fill(tr("Système ({0})"), &[&system.native_name()]),
        LanguageChoice::Fixed(lang) => lang.native_name().to_string(),
    }
}

fn short_language_value(choice: LanguageChoice) -> &'static str {
    match choice {
        LanguageChoice::Auto => tr("Système"),
        LanguageChoice::Fixed(Lang::Id) => "Indonesia",
        LanguageChoice::Fixed(Lang::Pt) => "Portug.",
        LanguageChoice::Fixed(lang) => lang.native_name(),
    }
}

pub fn fitted_language_value(
    choice: LanguageChoice,
    system: Lang,
    room: i32,
    width: impl Fn(&str) -> i32,
) -> String {
    let long = language_value(choice, system);
    if width(&long) <= room {
        long
    } else {
        short_language_value(choice).to_string()
    }
}

const NARROW_TEXT_PAD: i32 = 2;

pub fn value_room(value: &Rect, metrics: MenuMetrics, text_width: i32) -> i32 {
    let usual = value.w - 2 * metrics.text_pad() * metrics.scale;
    if text_width <= usual {
        usual
    } else {
        value.w - 2 * NARROW_TEXT_PAD * metrics.scale
    }
}

fn yes_no(value: bool) -> String {
    tr(if value { "Oui" } else { "Non" }).to_string()
}

impl Settings {
    pub fn general_value(&self, option: GeneralOption) -> String {
        match option {
            GeneralOption::Language => language_value(self.language, language::system()),
            GeneralOption::Volume => tr(self.volume.label()).to_string(),
            GeneralOption::ZoomSensitivity => self.zoom_sensitivity.label(),
            GeneralOption::Touch(option) => tr(self.touch.value_label(option)).to_string(),
            GeneralOption::Vibration => yes_no(self.vibration),
            GeneralOption::PlayerBubbles => yes_no(self.player_bubbles),
            GeneralOption::GameHelp => yes_no(self.game_help),
            GeneralOption::ShowStats => yes_no(self.graphics.show_stats),
        }
    }

    pub fn shown_general_value(
        &self,
        option: GeneralOption,
        room: i32,
        width: impl Fn(&str) -> i32,
    ) -> String {
        match option {
            GeneralOption::Language => {
                fitted_language_value(self.language, language::system(), room, width)
            }
            _ => self.general_value(option),
        }
    }

    pub fn step_general(&mut self, option: GeneralOption, direction: i32) {
        match option {
            GeneralOption::Language => self.language = self.language.stepped(direction),
            GeneralOption::Volume => self.volume = self.volume.stepped(direction),
            GeneralOption::ZoomSensitivity => {
                self.zoom_sensitivity = self.zoom_sensitivity.stepped(direction);
            }
            GeneralOption::Touch(option) => self.touch.step(option, direction),
            GeneralOption::Vibration => self.vibration = !self.vibration,
            GeneralOption::PlayerBubbles => self.player_bubbles = !self.player_bubbles,
            GeneralOption::GameHelp => self.game_help = !self.game_help,
            GeneralOption::ShowStats => self.graphics.show_stats = !self.graphics.show_stats,
        }
    }

    pub fn reset_general(&mut self) {
        self.language = Default::default();
        self.volume = Default::default();
        self.zoom_sensitivity = Default::default();
        self.touch = Default::default();
        self.vibration = true;
        self.player_bubbles = false;
        self.game_help = true;
        self.graphics.show_stats = false;
    }

    pub fn reset_graphics(&mut self) {
        let show_stats = self.graphics.show_stats;
        self.graphics = Default::default();
        self.graphics.show_stats = show_stats;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::LanguageChoice;
    use crate::touch_settings::TouchControls;
    use crate::volume::Volume;

    #[test]
    fn general_options_follow_the_menu_order() {
        let labels: Vec<_> = GENERAL_OPTIONS
            .iter()
            .map(|option| option.label())
            .collect();
        assert_eq!(
            labels,
            [
                "Langue",
                "Volume",
                "Sensibilité du zoom",
                "Commandes tactiles",
                "Opacité",
                "Vibrations",
                "Bulles des joueurs",
                "Aides en jeu",
                "Afficher les performances"
            ]
        );
        assert!(
            GENERAL_OPTIONS
                .iter()
                .all(|option| !option.help().is_empty())
        );
    }

    #[test]
    fn the_vibration_row_needs_a_device_that_vibrates() {
        let option = GeneralOption::Vibration;
        assert!(general_options(true).contains(&option));
        let silent = general_options(false);
        assert!(!silent.contains(&option));
        assert_eq!(silent.len() + 1, general_options(true).len());
        assert_eq!(
            general_options(true)
                .iter()
                .filter(|other| **other != option)
                .collect::<Vec<_>>(),
            silent.iter().collect::<Vec<_>>()
        );
    }

    #[test]
    fn vibrations_start_on_and_step_off() {
        let mut settings = Settings::default();
        assert_eq!(settings.general_value(GeneralOption::Vibration), "Oui");
        settings.step_general(GeneralOption::Vibration, 1);
        assert_eq!(settings.general_value(GeneralOption::Vibration), "Non");
        settings.reset_general();
        assert!(settings.vibration);
        let old = Settings::parse(r#"{"version":1,"game_help":false}"#).expect("old save");
        assert!(old.vibration && !old.game_help);
        let kept = Settings::parse(r#"{"version":1,"vibration":false}"#).expect("save");
        assert!(!kept.vibration);
    }

    #[test]
    fn the_general_tab_lists_player_bubbles() {
        assert!(GENERAL_OPTIONS.contains(&GeneralOption::PlayerBubbles));
        let mut settings = Settings::default();
        assert_eq!(settings.general_value(GeneralOption::PlayerBubbles), "Non");
        settings.step_general(GeneralOption::PlayerBubbles, 1);
        assert!(settings.player_bubbles);
        assert_eq!(settings.general_value(GeneralOption::PlayerBubbles), "Oui");
        assert_eq!(
            GeneralOption::PlayerBubbles.help(),
            "Répliques au-dessus des joueurs humains. Les bots parlent toujours."
        );
        settings.reset_general();
        assert!(!settings.player_bubbles);
    }

    #[test]
    fn in_game_help_is_on_unless_turned_off() {
        let mut settings = Settings::default();
        let option = GeneralOption::GameHelp;
        assert_eq!(settings.general_value(option), "Oui");
        assert!(Settings::parse("{}").expect("old settings").game_help);
        settings.step_general(option, 1);
        assert!(!settings.game_help);
        assert_eq!(settings.general_value(option), "Non");
        let stored = Settings::parse(&settings.to_json()).expect("settings");
        assert!(!stored.game_help);
        settings.reset_general();
        assert!(settings.game_help);
    }

    #[test]
    fn labels_fit_the_option_label_column() {
        let font = sf_assets::Font::load();
        for option in GENERAL_OPTIONS {
            let (width, _) = font.measure(option.label());
            assert!(width as i32 + 4 <= crate::settings_screen::OPTION_LABEL_WIDTH);
        }
    }

    #[test]
    fn the_language_option_only_offers_drawable_languages() {
        let option = GeneralOption::Language;
        assert_eq!(GENERAL_OPTIONS[0], option);
        let mut settings = Settings::default();
        assert_eq!(settings.general_value(option), "Système (Français)");
        let mut seen = Vec::new();
        loop {
            settings.step_general(option, 1);
            let LanguageChoice::Fixed(lang) = settings.language else {
                break;
            };
            assert_eq!(settings.general_value(option), lang.native_name());
            seen.push(lang);
        }
        let drawable: Vec<Lang> = Lang::ALL.into_iter().filter(|l| l.drawable()).collect();
        assert_eq!(seen, drawable);
        settings.step_general(option, -1);
        assert_eq!(
            settings.language,
            LanguageChoice::Fixed(*drawable.last().unwrap())
        );
        settings.reset_general();
        assert_eq!(settings.language, LanguageChoice::Auto);
    }

    #[test]
    fn the_language_value_shortens_when_it_does_not_fit() {
        let width = |text: &str| text.chars().count() as i32;
        let option = GeneralOption::Language;
        let mut settings = Settings::default();
        assert_eq!(
            settings.shown_general_value(option, 18, width),
            "Système (Français)"
        );
        assert_eq!(settings.shown_general_value(option, 17, width), "Système");
        settings.language = LanguageChoice::Fixed(Lang::Id);
        assert_eq!(
            settings.shown_general_value(option, 16, width),
            "Bahasa Indonesia"
        );
        assert_eq!(settings.shown_general_value(option, 15, width), "Indonesia");
        settings.language = LanguageChoice::Fixed(Lang::Pt);
        assert_eq!(settings.shown_general_value(option, 9, width), "Português");
        assert_eq!(settings.shown_general_value(option, 8, width), "Portug.");
        settings.language = LanguageChoice::Fixed(Lang::Es);
        assert_eq!(settings.shown_general_value(option, 1, width), "Español");
        assert_eq!(
            settings.shown_general_value(GeneralOption::Volume, 1, width),
            "75 %"
        );
    }

    #[test]
    fn a_value_box_narrows_its_margin_only_for_text_that_needs_it() {
        let value = Rect {
            x: 0,
            y: 0,
            w: 108,
            h: 40,
        };
        let metrics = MenuMetrics {
            scale: 2,
            coarse: true,
        };
        assert_eq!(value_room(&value, metrics, 68), 68);
        assert_eq!(value_room(&value, metrics, 69), 100);
        assert_eq!(value_room(&value, metrics, 500), 100);
    }

    #[test]
    fn stepping_edits_the_matching_field() {
        let mut settings = Settings::default();
        assert_eq!(settings.general_value(GeneralOption::Volume), "75 %");
        settings.step_general(GeneralOption::Volume, 1);
        assert_eq!(settings.volume, Volume::Full);
        settings.step_general(GeneralOption::Touch(TouchOption::Controls), 1);
        assert_eq!(settings.touch.controls, TouchControls::Always);
        assert_eq!(settings.general_value(GeneralOption::ShowStats), "Non");
        settings.step_general(GeneralOption::ShowStats, 1);
        assert!(settings.graphics.show_stats);
        assert_eq!(settings.general_value(GeneralOption::ShowStats), "Oui");
    }

    #[test]
    fn the_zoom_sensitivity_steps_and_resets() {
        let mut settings = Settings::default();
        let option = GeneralOption::ZoomSensitivity;
        assert_eq!(settings.general_value(option), "100 %");
        settings.step_general(option, 1);
        assert_eq!(settings.general_value(option), "125 %");
        settings.reset_general();
        assert_eq!(settings.general_value(option), "100 %");
    }

    #[test]
    fn resets_only_touch_the_current_tab() {
        let mut settings = Settings::default();
        settings.step_general(GeneralOption::Volume, -1);
        settings.step_general(GeneralOption::ShowStats, 1);
        settings.graphics.vsync = false;
        settings.reset_graphics();
        assert!(settings.graphics.vsync);
        assert!(settings.graphics.show_stats);
        assert_eq!(settings.volume, Volume::Half);
        settings.reset_general();
        assert_eq!(settings.volume, Volume::default());
        assert!(!settings.graphics.show_stats);
    }
}
