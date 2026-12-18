use crate::bindings::ALL_ACTIONS;
use crate::chat_table::table;
use crate::fit::{choices_fit_side_by_side, fit_text, selector_value_width};
use crate::general_settings::GENERAL_OPTIONS;
use crate::graphics::{PRESETS, options};
use crate::layout::ui_scale;
use crate::menu_plan::{MENU_WIDTH, MenuMetrics};
use crate::online::CONNECT_HINT_TEXT;
use crate::screens::{DEV_ITEMS, ONLINE_ITEMS, PLAY_ITEMS, menu_items};
use crate::settings::Settings;
use crate::settings_screen::{SETTINGS_TABS, SettingsTab, settings_layout};
use crate::setup::{
    FALL_DAMAGE_LABEL, TURN_SECONDS_CHOICES, UNIT_CHOICES, WIND_LABEL, aim_guide_choice_label,
    season_choice_label, terrain_choice_label, turn_choice_label,
};
use sf_assets::Font;
use sf_game::{AimGuide, MapSize, SeasonMode, TerrainMode};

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
        let fitted = fit_text(text, width, self.lines_for(height), |part| self.width(part));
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
    for (_, label, _) in menu_items(true)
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
    let row = (MENU_WIDTH * scale, button_height);
    for message in table().messages() {
        audit.check("quick chat", message.text, row.0 - 2 * inset, row.1);
    }
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}
