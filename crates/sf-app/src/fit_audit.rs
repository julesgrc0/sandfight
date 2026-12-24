use crate::bindings::ALL_ACTIONS;
use crate::chat_table::table;
use crate::compact_plan::{compact_plan, grid};
use crate::dialog::{LINK_QUESTION, LINK_QUESTION_JOIN, LINK_QUESTION_STAY, link_question_layout};
use crate::fit::{choices_fit_side_by_side, fit_text, selector_value_width};
use crate::general_settings::GENERAL_OPTIONS;
use crate::graphics::{PRESETS, options};
use crate::layout::safe_area;
use crate::layout::ui_scale;
use crate::menu_plan::{MENU_WIDTH, MenuMetrics, MenuPlan, join_code_row, join_items};
use crate::online::CONNECT_HINT_TEXT;
use crate::safe_layout::NOTCHES;
use crate::screens::{DEV_ITEMS, ONLINE_ITEMS, PLAY_ITEMS, menu_items};
use crate::settings::Settings;
use crate::settings_screen::{SETTINGS_TABS, SettingsTab, settings_layout};
use crate::setup::{
    FALL_DAMAGE_LABEL, MISSING_CODE_HINT, Seat, TURN_SECONDS_CHOICES, UNIT_CHOICES,
    WAITING_PLAYER_HINT, WIND_LABEL, aim_guide_choice_label, season_choice_label, seat_label,
    terrain_choice_label, turn_choice_label,
};
use crate::skin_screen::{SHUFFLE_LABEL, icon_side_label, option_captions, seat_cell, skin_layout};
use sf_assets::Font;
use sf_assets::skin::Skin;
use sf_game::{AimGuide, BotLevel, MapSize, SeasonMode, TerrainMode};

const SCREEN: (i32, i32) = (800, 600);
const ICON_SLOT: i32 = 6 + 16;

struct Audit {
    font: Font,
    scale: i32,
    failures: Vec<String>,
}

impl Audit {
    fn new() -> Audit {
        Audit {
            font: Font::load(),
            scale: ui_scale(SCREEN, false),
            failures: Vec::new(),
        }
    }

    fn width(&self, text: &str) -> i32 {
        self.font.measure(text).0 as i32 * self.scale
    }

    fn lines_for(&self, height: i32) -> usize {
        let size = self.font.height() as i32 * self.scale;
        if height >= 2 * size + 2 * self.scale {
            2
        } else {
            1
        }
    }

    fn check(&mut self, what: &str, text: &str, width: i32, height: i32) {
        self.check_lines(what, text, width, self.lines_for(height));
    }

    fn check_hint(&mut self, what: &str, text: &str, width: i32, height: i32) {
        let size = self.font.height() as i32 * self.scale;
        if height < 2 * size && self.width(text) > width {
            self.failures
                .push(format!("{what}: {text} (height {height})"));
        }
        self.check_lines(what, text, width, 2);
    }

    fn check_lines(&mut self, what: &str, text: &str, width: i32, lines: usize) {
        let fitted = fit_text(text, width, lines, |part| self.width(part));
        if fitted.truncated {
            self.failures.push(format!("{what}: {text} ({width})"));
        }
    }
}

fn graphics_values(settings: &Settings, web: bool) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for option in options(web) {
        let mut probe = settings.graphics;
        for _ in 0..16 {
            pairs.push((option.label().to_string(), probe.value_label(option)));
            probe.step(option, 1, web);
        }
    }
    pairs
}

const MIN_MARGIN: i32 = 8;
const COMPACT_SCREENS: [(i32, i32); 5] =
    [(390, 844), (360, 640), (320, 568), (844, 390), (667, 375)];

#[test]
fn rule_labels_keep_a_margin_in_compact_layouts() {
    let font = Font::load();
    for screen in COMPACT_SCREENS {
        let scale = ui_scale(screen, true);
        let cell = (MENU_WIDTH * scale).min(screen.0 - 2 * MIN_MARGIN * scale);
        let mut labels: Vec<String> = SeasonMode::ALL
            .into_iter()
            .map(season_choice_label)
            .collect();
        labels.extend(AimGuide::ALL.into_iter().map(aim_guide_choice_label));
        labels.extend(TerrainMode::ALL.into_iter().map(terrain_choice_label));
        labels.extend([WIND_LABEL.to_string(), FALL_DAMAGE_LABEL.to_string()]);
        for label in labels {
            let width = font.measure(&label).0 as i32 * scale;
            assert!(
                width + 2 * MIN_MARGIN * scale <= cell,
                "{screen:?} {label} {width} {cell}"
            );
        }
    }
}

#[test]
fn every_static_label_fits_its_box() {
    let mut audit = Audit::new();
    let metrics = MenuMetrics {
        scale: audit.scale,
        coarse: false,
    };
    let scale = audit.scale;
    let button_height = metrics.button() * scale;
    let inset = metrics.text_pad() * scale;
    let button_text = MENU_WIDTH * scale - 2 * inset.max(ICON_SLOT * scale);
    for (_, label) in menu_items(true, true)
        .into_iter()
        .chain(PLAY_ITEMS)
        .chain(ONLINE_ITEMS)
        .chain(DEV_ITEMS)
    {
        audit.check("menu", label, button_text, button_height);
    }
    for mode in SeasonMode::ALL {
        audit.check("season", mode.name_fr(), button_text, button_height);
    }
    for mode in TerrainMode::ALL {
        audit.check("terrain", mode.name_fr(), button_text, button_height);
    }
    for size in MapSize::ALL {
        audit.check("map", size.name_fr(), button_text, button_height);
    }
    for guide in AimGuide::ALL {
        audit.check("aim", guide.name_fr(), button_text, button_height);
    }
    let settings = Settings::default();
    for web in [false, true] {
        for tab in SETTINGS_TABS {
            let layout = settings_layout(tab, SCREEN, scale, false, web);
            let tab_width = layout.tabs[0].w - 2 * inset;
            audit.check("tab", tab.label(), tab_width, layout.tabs[0].h);
            if tab == SettingsTab::Graphics {
                for preset in PRESETS {
                    let rect = layout.presets[0];
                    audit.check("preset", preset.label(), rect.w - 2 * inset, rect.h);
                }
            }
            if tab.has_options() {
                let rects = layout.option_rects(0);
                if tab == SettingsTab::General {
                    for option in GENERAL_OPTIONS {
                        audit.check("general", option.label(), rects.label.w, rects.label.h);
                        audit.check("help", option.help(), layout.notice.w, layout.notice.h);
                        audit.check(
                            "general value",
                            &settings.general_value(option),
                            rects.value.w,
                            rects.value.h,
                        );
                    }
                } else {
                    for option in options(web) {
                        audit.check("graphics", option.label(), rects.label.w, rects.label.h);
                        audit.check("help", option.help(), layout.notice.w, layout.notice.h);
                    }
                    for (label, value) in graphics_values(&settings, web) {
                        audit.check(&label, &value, rects.value.w, rects.value.h);
                    }
                }
            } else {
                let (label, slots) = layout.row_rects(0);
                for action in ALL_ACTIONS {
                    audit.check("action", action.label(), label.w, label.h);
                }
                for text in [
                    "Appuyez sur une touche",
                    "Appuyez sur un bouton",
                    "Appuyez sur un bouton (Options annule)",
                ] {
                    audit.check("capture", text, layout.notice.w, layout.notice.h);
                }
                audit.check("slot", "Aucune", slots[0].w - 2 * inset, slots[0].h);
            }
        }
    }
    let cell = MENU_WIDTH * scale;
    let gap = metrics.gap() * scale;
    let choice_groups: Vec<Vec<String>> = vec![
        MapSize::ALL
            .iter()
            .map(|size| size.name_fr().to_string())
            .collect(),
        TerrainMode::ALL
            .iter()
            .copied()
            .map(terrain_choice_label)
            .collect(),
        TURN_SECONDS_CHOICES
            .iter()
            .copied()
            .map(turn_choice_label)
            .collect(),
        UNIT_CHOICES.iter().map(|count| count.to_string()).collect(),
    ];
    for labels in &choice_groups {
        let side_by_side =
            choices_fit_side_by_side(labels, cell, gap, inset, |text| audit.width(text));
        if !side_by_side {
            for label in labels {
                audit.check(
                    "rule selector",
                    label,
                    selector_value_width(cell, button_height, gap) - 2 * inset,
                    button_height,
                );
            }
        }
    }
    for mode in SeasonMode::ALL {
        audit.check(
            "rule",
            &season_choice_label(mode),
            cell - 2 * inset,
            button_height,
        );
    }
    for guide in AimGuide::ALL {
        audit.check(
            "rule",
            &aim_guide_choice_label(guide),
            cell - 2 * inset,
            button_height,
        );
    }
    let half = (cell - gap) / 2 - 2 * inset;
    for label in [WIND_LABEL, FALL_DAMAGE_LABEL] {
        audit.check("rule", label, half, button_height);
    }
    for text in [
        "Héberger",
        "Joueurs",
        "Code du salon",
        "Rejoindre",
        "Code ou lien",
        "Votre nom",
        "Apparence",
        "Connexion...",
        "En attente de l'hôte",
        CONNECT_HINT_TEXT,
    ] {
        audit.check("lobby", text, cell, button_height);
    }
    for hint in [WAITING_PLAYER_HINT, MISSING_CODE_HINT] {
        audit.check_hint("hint", hint, (cell - gap) / 2, button_height);
    }
    let row = (MENU_WIDTH * scale, button_height);
    for message in table().messages() {
        audit.check("quick chat", message.text, row.0 - 2 * inset, row.1);
    }
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}

const LANDSCAPE_PHONES: [(i32, i32); 6] = [
    (844, 390),
    (667, 375),
    (568, 320),
    (932, 430),
    (640, 360),
    (800, 360),
];

const NOTCHED_PHONES: [(i32, i32); 3] = [(812, 375), (844, 390), (932, 430)];

fn landscape_menu_areas() -> impl Iterator<Item = (i32, i32)> {
    let notched = NOTCHED_PHONES.into_iter().flat_map(|screen| {
        NOTCHES.into_iter().map(move |insets| {
            let area = safe_area(screen, insets.balanced());
            (area.w, area.h)
        })
    });
    LANDSCAPE_PHONES.into_iter().chain(notched)
}

#[test]
fn compact_screen_labels_fit_their_boxes() {
    let mut audit = Audit::new();
    for screen in landscape_menu_areas() {
        audit.scale = ui_scale(screen, true);
        let scale = audit.scale;
        let metrics = MenuMetrics {
            scale,
            coarse: true,
        };
        let plain = 2 * metrics.text_pad() * scale;
        let iconed = 2 * metrics.text_pad().max(ICON_SLOT) * scale;
        let plan = compact_plan(screen, metrics, true, true);
        let action = plan.action.expect("action");
        let tabs = plan.tabs.expect("tabs");
        let at = |what: &str| format!("{screen:?} {what}");
        audit.check_hint(&at("action"), WAITING_PLAYER_HINT, action.w, action.h);
        let half = (MENU_WIDTH * scale - metrics.gap() * scale) / 2;
        let button = metrics.button() * scale;
        audit.check_hint(&at("join"), MISSING_CODE_HINT, half, button);
        let mut join = MenuPlan::new(screen, &metrics, &join_items(), None);
        join.take();
        join.take();
        let (_, paste) = join_code_row(&join.take(), &metrics);
        audit.check(&at("paste"), "Coller", paste.w - iconed, paste.h);
        let text = audit.font.height() as i32 * scale;
        let question = link_question_layout(screen, &metrics, text);
        let title = question.title;
        audit.check(&at("link question"), LINK_QUESTION, title.w, title.h);
        for (button, label) in question
            .buttons
            .iter()
            .zip([LINK_QUESTION_JOIN, LINK_QUESTION_STAY])
        {
            audit.check(&at("link answer"), label, button.w - plain, button.h);
        }
        audit.check(&at("back"), "Retour", plan.back.w - iconed, plan.back.h);
        for label in ["Lancer", "Valider"] {
            audit.check(&at("action"), label, action.w - iconed, action.h);
        }
        audit.check(&at("action"), "Par défaut", action.w - plain, action.h);
        for title in ["Partie locale", "Salon", "Apparence", "Réglages"] {
            audit.check(&at("title"), title, plan.title.w, plan.title.h);
        }
        for (rect, label) in tabs.iter().zip(["Joueurs", "Règles"]) {
            audit.check(&at("tab"), label, rect.w - iconed, rect.h);
        }
        let players = grid(plan.body, metrics, 2, 3);
        for cell in &players {
            for label in ["Ajouter", "Retirer"] {
                audit.check(&at("player"), label, cell.w - iconed, cell.h);
            }
            let seat = seat_cell(*cell, &metrics);
            for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
                let label = seat_label(Seat::Bot(level));
                audit.check(&at("seat"), label, seat.label.w - plain, seat.label.h);
            }
            let label = seat_label(Seat::Human);
            audit.check(&at("seat"), label, seat.label.w - plain, seat.label.h);
        }
        for cell in grid(plan.body, metrics, 2, 4) {
            for label in ["Copier le lien", "Lien copié"] {
                audit.check(&at("lobby"), label, cell.w - plain, cell.h);
            }
            audit.check(&at("lobby"), "Apparence", cell.w - iconed, cell.h);
        }
        let skin = skin_layout(screen, metrics);
        audit.check(
            &at("skin back"),
            "Retour",
            skin.back.w - iconed,
            skin.back.h,
        );
        audit.check(
            &at("skin confirm"),
            "Valider",
            skin.confirm.w - iconed,
            skin.confirm.h,
        );
        audit.check(&at("skin title"), "Apparence", skin.title.w, skin.title.h);
        let shuffle = icon_side_label(
            SHUFFLE_LABEL,
            &skin.shuffle,
            metrics,
            audit.width(SHUFFLE_LABEL),
        );
        audit.check(
            &at("skin"),
            shuffle,
            skin.shuffle.w - iconed,
            skin.shuffle.h,
        );
        if LANDSCAPE_PHONES.contains(&screen) {
            assert_eq!(shuffle.is_empty(), screen == (640, 360), "{screen:?}");
        }
        for caption in option_captions(&Skin::default_for(0)) {
            let label = skin.rows[0].label;
            audit.check(&at("skin"), &caption, label.w, label.h);
        }
        for web in [false, true] {
            for tab in SETTINGS_TABS {
                let layout = settings_layout(tab, screen, scale, true, web);
                if layout.compact {
                    let back = layout.back;
                    audit.check(&at("settings back"), "Retour", back.w - iconed, back.h);
                    let defaults = layout.defaults;
                    audit.check(
                        &at("settings defaults"),
                        "Par défaut",
                        defaults.w - plain,
                        defaults.h,
                    );
                    let title = layout.title;
                    for text in [
                        "Réglages",
                        "Appuyez sur une touche",
                        "Appuyez sur un bouton",
                    ] {
                        audit.check(&at("settings title"), text, title.w, title.h);
                    }
                }
                for (rect, tab) in layout.tabs.iter().zip(SETTINGS_TABS) {
                    audit.check(&at("settings tab"), tab.label(), rect.w - plain, rect.h);
                }
            }
        }
    }
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}
