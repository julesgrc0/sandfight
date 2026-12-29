use crate::access::Access;
use crate::bindings::ALL_ACTIONS;
use crate::brush::Tool;
use crate::chat_table::table;
use crate::compact_plan::compact_plan;
use crate::dialog::{LINK_QUESTION, LINK_QUESTION_JOIN, LINK_QUESTION_STAY, link_question_layout};
use crate::fit::fit_text;
use crate::general_settings::{GENERAL_OPTIONS, GeneralOption};
use crate::graphics::{PRESETS, options};
use crate::language::LanguageChoice;
use crate::layout::safe_area;
use crate::layout::{Insets, Rect, fitted_material_label, ui_scale};
use crate::lesson_layout::{LessonTools, SAMPLE, lesson_screen, tool_text};
use crate::map_preview::fitted;
use crate::menu_plan::{MENU_WIDTH, MenuMetrics, MenuPlan, join_code_row, join_items};
use crate::mission_framing::{TextMetrics, panel_content};
use crate::mission_layout::{counter_text, end_card, iconed_room, mission_panel, title_scale};
use crate::online::{
    CONNECT_HINT_TEXT, NEARBY_HINT_TEXT, OTHER_VERSION, SEARCHING, VISIBLE_NEARBY,
};
use crate::safe_layout::{NOTCHES, SafeScreen};
use crate::screens::{DEV_ITEMS, menu_items, online_items, play_items};
use crate::settings::Settings;
use crate::settings_screen::{SETTINGS_TABS, SettingsTab, settings_layout};
use crate::setup::{
    LocalSetup, MISSING_CODE_HINT, RULE_FIELDS, SetupAction, SetupField, SetupTab,
    WAITING_PLAYER_HINT,
};
use crate::setup_layout::{
    Adornments, FieldList, SWITCH_WIDTH, SetupContent, SetupLayout, TEST_SCREENS, choice_width,
    icons_fit, incompatible_parts, list_adornments, popup_layout, row_parts, seat_parts,
    setup_layout,
};
use crate::skin_screen::{SHUFFLE_LABEL, icon_side_label, option_captions, skin_layout};
use crate::tutorial::{MISSIONS, end_content, lesson_end_content, lessons};
use crate::tutorial_layout::{CardFace, TutorialTab, tutorial_layout};
use crate::ui::{ELEMENTS_TAB, WEAPONS_TAB};
use sf_assets::Font;
use sf_assets::skin::{Canopy, Skin};
use sf_game::tutorial::{Defeat, Mission, Outcome};
use sf_game::tutorial::{LESSONS, Workshop};
use sf_game::{MapSize, TerrainMode, WeaponCategory, WeaponKind};
use sf_lang::{Lang, fill, tr};
use sf_sim::Material;

const SCREEN: (i32, i32) = (800, 600);
const ICON_SLOT: i32 = 6 + 16;

struct Audit {
    screen: (i32, i32),
    font: Font,
    scale: i32,
    failures: Vec<String>,
}

impl Audit {
    fn new() -> Audit {
        Audit {
            screen: SCREEN,
            font: Font::load(),
            scale: ui_scale(SCREEN, false),
            failures: Vec::new(),
        }
    }

    fn width(&self, text: &str) -> i32 {
        let advance: u32 = text.chars().map(|ch| self.font.advance(ch)).sum();
        advance as i32 * self.scale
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
        .chain(play_items(Access::Internet))
        .chain(online_items(Access::Internet, true))
        .chain(DEV_ITEMS)
    {
        audit.check("menu", label, button_text, button_height);
    }
    for label in ["Recommencer", "Quitter la mission"] {
        audit.check("mission pause", label, button_text, button_height);
    }
    let cell = MENU_WIDTH * scale;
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
                    for choice in LanguageChoice::offered() {
                        let chosen = Settings {
                            language: choice,
                            ..Settings::default()
                        };
                        audit.check(
                            "language",
                            &chosen.general_value(GeneralOption::Language),
                            rects.value.w,
                            rects.value.h,
                        );
                    }
                    for lang in Lang::ALL.into_iter().filter(|lang| lang.drawable()) {
                        audit.check(
                            "system language",
                            &fill(tr("Système ({0})"), &[&lang.native_name()]),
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
    for text in [
        "Rejoindre",
        "Code ou lien",
        "Votre nom",
        "Apparence",
        "Connexion...",
        "En attente de l'hôte",
        CONNECT_HINT_TEXT,
        NEARBY_HINT_TEXT,
        "À proximité",
        SEARCHING,
    ] {
        audit.check("lobby", text, cell, button_height);
    }
    let row = Rect {
        x: 0,
        y: 0,
        w: cell,
        h: button_height,
    };
    let (name, reason) = incompatible_parts(&row, audit.width(OTHER_VERSION), scale);
    audit.check("nearby", OTHER_VERSION, reason.w, reason.h);
    audit.check("nearby", "Joueur", name.w, name.h);
    let gap = metrics.gap() * scale;
    audit.check_hint("hint", MISSING_CODE_HINT, (cell - gap) / 2, button_height);
    let row = (cell, button_height);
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
        let at = |what: &str| format!("{screen:?} {what}");
        let half = (MENU_WIDTH * scale - metrics.gap() * scale) / 2;
        let button = metrics.button() * scale;
        audit.check_hint(&at("join"), MISSING_CODE_HINT, half, button);
        let mut join = MenuPlan::new(screen, &metrics, &join_items());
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
        audit.check(&at("action"), "Valider", action.w - iconed, action.h);
        audit.check(&at("action"), "Par défaut", action.w - plain, action.h);
        for title in ["Apparence", "Réglages"] {
            audit.check(&at("title"), title, plan.title.w, plan.title.h);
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
            let cramped = [(640, 360), (667, 375)].contains(&screen);
            assert_eq!(shuffle.is_empty(), cramped, "{screen:?}");
        }
        for canopy in Canopy::ALL {
            let worn = Skin {
                canopy,
                ..Skin::default_for(0)
            };
            for (caption, row) in option_captions(&worn).iter().zip(&skin.rows) {
                audit.check(&at("skin"), caption, row.label.w, row.label.h);
            }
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

#[test]
fn every_end_card_label_fits() {
    let outcomes = [
        (Outcome::Won, 1),
        (Outcome::Won, MISSIONS),
        (Outcome::Lost(Defeat::Dead), 0),
        (Outcome::Lost(Defeat::Hurt), 0),
        (Outcome::Lost(Defeat::Stuck), 0),
    ];
    let mut audit = Audit::new();
    for (screen, coarse) in TEST_SCREENS {
        audit.screen = screen;
        audit.scale = ui_scale(screen, coarse);
        let scale = audit.scale;
        let metrics = MenuMetrics { scale, coarse };
        let area = Rect {
            x: 0,
            y: 0,
            w: screen.0,
            h: screen.1,
        };
        let card = end_card(&area, &metrics, 1);
        let plain = 2 * metrics.text_pad() * scale;
        for weapon in WeaponKind::ALL {
            let name = Mission::of(weapon).title;
            audit.check(&format!("{screen:?} name"), name, card.name.w, card.name.h);
        }
        let lessons = Material::paintable()
            .flat_map(|element| [1, lessons()].map(|done| lesson_end_content(done, element)));
        let contents = outcomes
            .iter()
            .map(|&(outcome, done)| end_content(outcome, done, ""));
        for content in contents.chain(lessons) {
            let what = format!("{screen:?} end card");
            let lines = if audit.width(&content.note) <= card.note.w {
                1
            } else {
                2
            };
            let mut card = end_card(&area, &metrics, lines);
            card.share_others(
                content
                    .others
                    .map(|button| audit.width(button.label) + plain),
            );
            audit.check(&what, content.name, card.name.w, card.name.h);
            audit.check(&what, &content.note, card.note.w, card.note.h);
            audit.scale = 2 * scale;
            let double = audit.width(content.title);
            audit.scale = title_scale(double, card.title.w, scale);
            audit.check_lines(&what, content.title, card.title.w, 1);
            audit.scale = scale;
            let buttons = [
                (card.primary, content.primary),
                (card.others[0], content.others[0]),
                (card.others[1], content.others[1]),
            ];
            for (rect, button) in buttons {
                let iconed = iconed_room(&rect, &metrics);
                let room = if audit.width(button.label) <= iconed {
                    iconed
                } else {
                    rect.w - plain
                };
                audit.check(&what, button.label, room, rect.h);
            }
        }
    }
    audit.failures.sort_unstable();
    audit.failures.dedup();
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}

#[test]
fn every_tutorial_page_label_fits() {
    let mut audit = Audit::new();
    for (screen, coarse) in TEST_SCREENS {
        audit.screen = screen;
        audit.scale = ui_scale(screen, coarse);
        let scale = audit.scale;
        let metrics = MenuMetrics { scale, coarse };
        let weapons = TutorialTab::Weapons(WeaponCategory::Shots);
        let lessons = audit.width(ELEMENTS_TAB);
        let layout = tutorial_layout(screen, &metrics, weapons, lessons);
        let elements = tutorial_layout(screen, &metrics, TutorialTab::Elements, lessons);
        let what = format!("{screen:?}");
        let back = layout.back;
        audit.check(&what, "Retour", iconed_room(&back, &metrics), back.h);
        let count = layout.count;
        audit.check(&what, "30 / 30", count.w - 19 * scale, count.h);
        for page in [&layout, &elements] {
            let Some(tab) = page.pages.last() else {
                audit
                    .failures
                    .push(format!("{what}: {ELEMENTS_TAB} absent"));
                continue;
            };
            let plain = tab.w - 2 * metrics.text_pad() * scale;
            audit.check(&what, ELEMENTS_TAB, plain, tab.h);
            if let [armes, sandbox] = page.pages[..] {
                let plain = armes.w - 2 * metrics.text_pad() * scale;
                audit.check(&what, WEAPONS_TAB, plain, armes.h);
                if layout.shelves.len() == 4 {
                    let room = iconed_room(&armes, &metrics);
                    audit.check(&what, &format!("{WEAPONS_TAB} 20/20"), room, armes.h);
                    audit.check(&what, &format!("{ELEMENTS_TAB} 10/10"), room, sandbox.h);
                }
            }
        }
        for (card, element) in elements.elements.iter().zip(Material::paintable()) {
            let width = card.w / scale;
            let room = match elements.face {
                CardFace::Tall => width - 6,
                CardFace::Wide if width >= 120 => width - 44,
                CardFace::Wide => width - 28,
            } * scale;
            let name = fitted_material_label(element, room, |text| audit.width(text));
            audit.check_lines(&what, name, room, 1);
        }
        for (shelf, category) in layout.shelves.iter().zip(WeaponCategory::ALL) {
            if let Some(heading) = shelf.heading {
                let room = heading.w - 18 * scale;
                audit.check(&what, category.name_fr(), room, heading.h);
            }
        }
    }
    audit.failures.sort_unstable();
    audit.failures.dedup();
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}

#[test]
fn every_lesson_text_fits_its_panel_and_its_bar() {
    let mut audit = Audit::new();
    for (screen, coarse) in TEST_SCREENS {
        audit.screen = screen;
        audit.scale = ui_scale(screen, coarse);
        let scale = audit.scale;
        let metrics = MenuMetrics { scale, coarse };
        let safe = SafeScreen::new(screen, Insets::default(), scale);
        let line = audit.font.height() as i32 * scale;
        for lesson in &LESSONS {
            for free in [false, true] {
                let tools: Vec<LessonTools> = if free {
                    let workshop = Workshop::free(lesson.element).unwrap();
                    vec![LessonTools::of(&workshop)]
                } else {
                    lesson.tasks.iter().map(LessonTools::from).collect()
                };
                for tools in tools {
                    let found = {
                        let measure = |text: &str| audit.width(text);
                        let text = TextMetrics {
                            scale,
                            line,
                            measure: &measure,
                        };
                        lesson_screen(&safe, &metrics, lesson, &tools, free, &text)
                    };
                    let what = format!("{screen:?} {:?} {free}", lesson.element);
                    let texts: Vec<(&str, &str)> = if free {
                        LESSONS
                            .iter()
                            .map(|lesson| Tool::Paint(lesson.element))
                            .chain([Tool::Erase, Tool::Explode])
                            .map(tool_text)
                            .collect()
                    } else {
                        lesson
                            .tasks
                            .iter()
                            .map(|task| (lesson.title, task.text))
                            .collect()
                    };
                    let panel = &found.panel;
                    let lines = (panel.objective.h / line).clamp(1, 2) as usize;
                    for (title, objective) in texts {
                        if let Some(rect) = panel.title {
                            audit.check_lines(&what, title, rect.w, 1);
                        }
                        audit.check_lines(&what, objective, panel.objective.w, lines);
                    }
                    if found.bar.named {
                        let named = Material::paintable().zip(&found.bar.buttons);
                        for (element, button) in named.take(tools.elements) {
                            let room = button.w - (10 + SAMPLE + 4) * scale;
                            audit.check_lines(&what, element.props().name_fr, room, 1);
                        }
                    }
                }
            }
        }
    }
    audit.failures.sort_unstable();
    audit.failures.dedup();
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}

#[test]
fn every_mission_text_fits_its_panel() {
    let mut audit = Audit::new();
    for (screen, coarse) in TEST_SCREENS {
        audit.screen = screen;
        audit.scale = ui_scale(screen, coarse);
        let scale = audit.scale;
        let safe = SafeScreen::new(screen, Insets::default(), scale);
        let line = audit.font.height() as i32 * scale;
        for weapon in WeaponKind::ALL {
            let mission = Mission::of(weapon);
            let content = {
                let measure = |text: &str| audit.width(text);
                let text = TextMetrics {
                    scale,
                    line,
                    measure: &measure,
                };
                panel_content(mission, !coarse, &text)
            };
            let panel = mission_panel(&safe, content);
            let what = format!("{screen:?} {weapon:?}");
            if let Some(title) = panel.title {
                audit.check_lines(&what, mission.title, title.w, 1);
            }
            let lines = (panel.objective.h / line).clamp(1, 2) as usize;
            for step in mission.steps {
                audit.check_lines(&what, step.text, panel.objective.w, lines);
            }
            if let Some(progress) = panel.progress {
                let counter = counter_text(3, 3, progress.w, scale);
                audit.check_lines(&what, &counter, progress.w, 1);
            }
        }
    }
    audit.failures.sort_unstable();
    audit.failures.dedup();
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}

impl Audit {
    fn face(&mut self, metrics: MenuMetrics, what: &str, label: &str, rect: &Rect, icon: bool) {
        let room = rect.w - choice_width(metrics, 0, icon);
        self.check(what, label, room, rect.h);
    }

    fn choices(
        &mut self,
        metrics: MenuMetrics,
        what: &str,
        layout: &SetupLayout,
        anchor: &Rect,
        setup: &LocalSetup,
        field: SetupField,
    ) {
        let choices = setup.choices(field);
        let widest = choices
            .iter()
            .map(|choice| choice_width(metrics, self.width(&choice.label), choice.icon.is_some()))
            .max()
            .unwrap_or(0);
        let popup = popup_layout(&layout.area, anchor, metrics, choices.len(), widest);
        for (choice, cell) in choices.iter().zip(&popup.cells) {
            self.face(metrics, what, &choice.label, cell, choice.icon.is_some());
        }
    }

    fn option_list(
        &mut self,
        metrics: MenuMetrics,
        what: &str,
        layout: &SetupLayout,
        list: &FieldList,
        setup: &LocalSetup,
        fields: &[SetupField],
    ) {
        let scale = metrics.scale;
        let shown: Vec<(usize, Rect)> = (0..list.rows.len())
            .flat_map(|first| list.cells(first))
            .collect();
        for (index, rect) in shown {
            let field = fields[index];
            let switch = field.is_switch();
            if !switch && setup.enabled(field) {
                self.choices(metrics, what, layout, &rect, setup, field);
            }
            let states: Vec<LocalSetup> = if switch {
                let mut flipped = setup.clone();
                flipped.apply(SetupAction::Switch(field));
                vec![setup.clone(), flipped]
            } else {
                (0..setup.choices(field).len())
                    .map(|choice| {
                        let mut picked = setup.clone();
                        picked.apply(SetupAction::Choose(field, choice));
                        picked
                    })
                    .collect()
            };
            for state in states {
                let adorn = list_adornments(&state, fields, &list.widths(), scale, |text| {
                    self.width(text)
                });
                let value = state.value_label(field);
                let (adorn, width) = if switch {
                    let adorn = Adornments {
                        mark: false,
                        ..adorn
                    };
                    (adorn, SWITCH_WIDTH * scale)
                } else {
                    (adorn, self.width(&value))
                };
                let parts = row_parts(&rect, adorn, width, scale);
                self.check(what, field.label(), parts.label.w, parts.label.h);
                if switch {
                    if parts.value.w < width {
                        self.failures.push(format!("{what}: rail ({field:?})"));
                    }
                } else {
                    self.check(what, &value, parts.value.w, parts.value.h);
                }
            }
        }
    }

    fn setup_page(
        &mut self,
        metrics: MenuMetrics,
        what: &str,
        setup: &LocalSetup,
        lobby: Option<usize>,
    ) {
        let screen = self.screen;
        let scale = metrics.scale;
        let drawn = setup.settings.terrain == TerrainMode::Drawn;
        let content = SetupContent {
            tab: setup.tab,
            lobby,
            drawn,
            tabs: SetupTab::ALL.map(|tab| self.width(tab.label())),
            seats: setup.seats.len(),
        };
        let layout = setup_layout(screen, metrics, &content);
        self.face(metrics, what, "Retour", &layout.back, true);
        self.face(metrics, what, "Lancer", &layout.action, true);
        if lobby.is_some() {
            let action = layout.action;
            self.check_lines(what, WAITING_PLAYER_HINT, action.w, 2);
        }
        let labels = SetupTab::ALL.map(SetupTab::label);
        let widths = labels.map(|label| self.width(label));
        let iconed = icons_fit(&layout.tabs, &widths, metrics);
        for (rect, label) in layout.tabs.iter().zip(labels) {
            self.face(metrics, what, label, rect, iconed);
        }
        if let Some(map) = &layout.map {
            for (rect, label) in map.modes.iter().zip(["Générée", "Dessinée"]) {
                self.face(metrics, what, label, rect, rect.w >= 96 * scale);
            }
            if drawn {
                for size in MapSize::ALL {
                    let (width, height) = size.dimensions();
                    let room = (map.preview.w - 4 * scale, map.preview.h - 4 * scale);
                    let (width, _) = fitted((width as u32, height as u32), room);
                    let height = self.font.height() as i32 * scale;
                    self.check(what, "À vous de dessiner", width as i32, height);
                }
            } else {
                self.face(metrics, what, "Nouvelle carte", &map.shuffle, true);
                self.check(what, "Génération...", map.preview.w, map.preview.h);
            }
            self.option_list(metrics, what, &layout, &map.list, setup, setup.map_fields());
        }
        if let Some(rules) = &layout.rules {
            self.option_list(metrics, what, &layout, &rules.list, setup, &RULE_FIELDS);
        }
        let Some(people) = &layout.people else {
            return;
        };
        if let Some(legend) = people.legend {
            let text = if lobby.is_some() { "Salon" } else { "Joueurs" };
            self.check(what, text, legend.w, legend.h);
        }
        if lobby.is_some() {
            let nearby = layout.clone().without_copy_link();
            let looks = nearby.people.expect("people").skin.expect("skin");
            self.face(metrics, what, "Apparence", &looks, true);
            let code = people.code.expect("code");
            self.check(what, VISIBLE_NEARBY, code.w, code.h);
            for label in ["Copier le lien", "Lien copié"] {
                let copy = people.copy.expect("copy");
                self.face(metrics, what, label, &copy, false);
            }
            let skin = people.skin.expect("skin");
            self.face(metrics, what, "Apparence", &skin, true);
            return;
        }
        let shown: Vec<(usize, Rect)> = (0..people.list.rows.len())
            .flat_map(|first| people.list.cells(first))
            .collect();
        for (index, row) in &shown {
            self.face(metrics, what, "Ajouter", row, true);
            let field = SetupField::Seat(0);
            let parts = seat_parts(row, metrics);
            for choice in 0..4 {
                let mut picked = setup.clone();
                picked.apply(SetupAction::Choose(field, choice));
                let value = picked.value_label(field);
                let what = format!("{what} seat {index}");
                self.check(&what, &value, parts.value.w, parts.value.h);
            }
            let mut full = setup.clone();
            full.set_seat_count(setup.seats.len());
            self.choices(metrics, what, &layout, &parts.cell.label, &full, field);
        }
    }
}

#[test]
fn every_option_fits_its_row() {
    let mut audit = Audit::new();
    for (screen, coarse) in TEST_SCREENS {
        audit.screen = screen;
        audit.scale = ui_scale(screen, coarse);
        let metrics = MenuMetrics {
            scale: audit.scale,
            coarse,
        };
        for tab in [SetupTab::Map, SetupTab::Players, SetupTab::Rules] {
            for terrain in TerrainMode::ALL {
                for (seats, lobby) in [(2, None), (4, Some(4)), (8, None), (8, Some(8))] {
                    let mut setup = LocalSetup::new();
                    setup.set_seat_count(seats);
                    setup.tab = tab;
                    setup.settings.terrain = terrain;
                    let what = format!("{screen:?} {tab:?} {terrain:?} {seats} {lobby:?}");
                    audit.setup_page(metrics, &what, &setup, lobby);
                }
            }
        }
    }
    audit.failures.sort_unstable();
    audit.failures.dedup();
    assert!(audit.failures.is_empty(), "{:#?}", audit.failures);
}
