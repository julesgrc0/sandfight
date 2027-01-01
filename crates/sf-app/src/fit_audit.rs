use crate::access::Access;
use crate::bindings::ALL_ACTIONS;
use crate::bindings::Bindings;
use crate::brush::Tool;
use crate::chat_table::table;
use crate::compact_plan::{compact_plan, screen_title_scale};
use crate::dialog::{LINK_QUESTION, LINK_QUESTION_JOIN, LINK_QUESTION_STAY, link_question_layout};
use crate::fit::fit_text;
use crate::gamepad::PadBindings;
use crate::general_settings::{GENERAL_OPTIONS, fitted_language_value, value_room};
use crate::graphics::{PRESETS, options};
use crate::hint_bulb::{
    HINT_TITLE, Hinting, hint_bubble, hint_cap_width, hint_lines, most_hint_lines,
};
use crate::hints::{Cap, Controls, Device, Hatch};
use crate::hud::{
    NO_PLANE_UNDERGROUND, ammo_label, clip_label, hud_layout, player_name, power_label,
    round_title, vehicle_readout, weapon_card_icon, weapon_card_line, weapon_card_text,
    weapon_card_top,
};
use crate::key_names::KeyNames;
use crate::language::LanguageChoice;
use crate::layout::safe_area;
use crate::layout::{
    Insets, PAD, PanelView, Rect, SCROLLBAR_HIT, SWATCH_INSET, SWATCH_MARGIN, TEXT_ROWS,
    fitted_material_label, layout, material_label_rect, mission_scale, skyline_layout, ui_scale,
};
use crate::lesson_layout::{LessonTools, SAMPLE, lesson_content, lesson_screen, tool_text};
use crate::map_preview::fitted;
use crate::menu_plan::{MENU_WIDTH, MenuMetrics, MenuPlan, join_code_row, join_items};
use crate::mission_framing::{TextMetrics, chip_size, panel_content};
use crate::mission_layout::{
    MissionPanel, PanelContent, SHORT_STAR, counter_text, end_card, iconed_room, mission_panel,
    title_scale,
};
use crate::mission_layout::{sentence, sentence_chips};
use crate::online::{
    BAD_KEY_TEXT, CONNECT_HINT_TEXT, DISPUTED_HOST_TEXT, NEARBY_HINT_TEXT, OTHER_VERSION,
    SEARCHING, UNTRUSTED_HOST_TEXT, VISIBLE_NEARBY,
};
use crate::safe_layout::{NOTCHES, SafeScreen, layout_cases, within};
use crate::screens::{DEV_ITEMS, menu_items, online_items, play_items};
use crate::settings::Settings;
use crate::settings_screen::{OPTION_LABEL_WIDTH, SETTINGS_TABS, SettingsTab, settings_layout};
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
use crate::time_view::{BUTTON_LABELS, PROMPT, WAITING, choice_buttons, prompt_rect};
use crate::touch::{FACE_CONTROLS, PadControl};
use crate::touch_view::{face_plan, face_words_fit};
use crate::tutorial::{
    VEHICLES, end_content, lesson_end_content, lessons, level_total, limit_text, mission_status,
    short_limit_text, short_status,
};
use crate::tutorial_layout::{
    CardTail, Entry, LEVEL_HEIGHT, LEVEL_WIDTH, PageText, Section, TutorialLayout, subject_name,
    tutorial_layout,
};
use crate::vehicle_view::ridden_icon_places;
use crate::waiting_view::waiting_label;
use sf_assets::skin::{Canopy, Skin};
use sf_assets::{FONT_CHARS, Font, SpriteId};
use sf_game::tutorial::{Defeat, Level, MAX_STARS, Mission, Outcome, Par, Subject};
use sf_game::tutorial::{LESSONS, Workshop};
use sf_game::{MapSize, Season, TerrainMode, VehicleKind, WeaponCategory, WeaponKind};
use sf_lang::{Lang, current, fill, set, tr};
use sf_session::{MAX_NAME_CHARS, NO_IDENTITY};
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

    fn fits(&self, text: &str, width: i32, lines: usize) -> bool {
        !fit_text(text, width, lines, |part| self.width(part)).truncated
    }

    fn check(&mut self, what: &str, text: &str, width: i32, height: i32) {
        self.check_lines(what, text, width, self.lines_for(height));
    }

    fn check_hint(&mut self, what: &str, text: &str, width: i32, height: i32) {
        let size = self.font.height() as i32 * self.scale;
        if height < 2 * size && self.width(text) > width {
            self.fail(format!("{what}: {text} (height {height})"));
        }
        self.check_lines(what, text, width, 2);
    }

    fn check_lines(&mut self, what: &str, text: &str, width: i32, lines: usize) {
        if !self.fits(text, width, lines) {
            self.fail(format!("{what}: {text} ({width}, {})", self.width(text)));
        }
    }

    fn fail(&mut self, failure: String) {
        self.failures
            .push(format!("{} {failure}", current().code()));
    }

    fn assert_clean(mut self) {
        self.failures.sort_unstable();
        self.failures.dedup();
        assert!(self.failures.is_empty(), "{:#?}", self.failures);
    }
}

fn in_every_language(mut run: impl FnMut()) {
    for lang in Lang::ALL.into_iter().filter(|lang| lang.drawable()) {
        set(lang);
        run();
    }
    set(Lang::Fr);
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
    in_every_language(|| {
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
            audit.check("menu", tr(label), button_text, button_height);
        }
        for label in ["Reprendre", "Recommencer", "Réglages", "Quitter la mission"] {
            audit.check("mission pause", tr(label), button_text, button_height);
        }
        let cell = MENU_WIDTH * scale;
        let settings = Settings::default();
        for web in [false, true] {
            for tab in SETTINGS_TABS {
                let layout = settings_layout(tab, SCREEN, scale, false, web);
                let tab_width = layout.tabs[0].w - 2 * inset;
                audit.check("tab", tr(tab.label()), tab_width, layout.tabs[0].h);
                if tab == SettingsTab::Graphics {
                    for preset in PRESETS {
                        let rect = layout.presets[0];
                        audit.check("preset", tr(preset.label()), rect.w - 2 * inset, rect.h);
                    }
                }
                if tab.has_options() {
                    let rects = layout.option_rects(0);
                    if tab == SettingsTab::General {
                        for option in GENERAL_OPTIONS {
                            audit.check(
                                "general",
                                tr(option.label()),
                                rects.label.w,
                                rects.label.h,
                            );
                            audit.check(
                                "help",
                                tr(option.help()),
                                layout.notice.w,
                                layout.notice.h,
                            );
                        }
                    } else {
                        for option in options(web) {
                            audit.check(
                                "graphics",
                                tr(option.label()),
                                rects.label.w,
                                rects.label.h,
                            );
                            audit.check(
                                "help",
                                tr(option.help()),
                                layout.notice.w,
                                layout.notice.h,
                            );
                        }
                        audit.check("graphics", tr("Préréglage"), rects.label.w, rects.label.h);
                        for preset in PRESETS {
                            let name = tr(preset.label());
                            audit.check("preset value", name, rects.value.w, rects.value.h);
                        }
                        for (label, value) in graphics_values(&settings, web) {
                            audit.check(&label, &value, rects.value.w, rects.value.h);
                        }
                    }
                } else {
                    let (label, slots) = layout.row_rects(0);
                    for action in ALL_ACTIONS {
                        audit.check("action", tr(action.label()), label.w, label.h);
                    }
                    for text in [
                        "Appuyez sur une touche",
                        "Appuyez sur un bouton",
                        "Appuyez sur un bouton (Options annule)",
                    ] {
                        audit.check("capture", tr(text), layout.notice.w, layout.notice.h);
                    }
                    audit.check("slot", tr("Aucune"), slots[0].w - 2 * inset, slots[0].h);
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
            audit.check("lobby", tr(text), cell, button_height);
        }
        let row = Rect {
            x: 0,
            y: 0,
            w: cell,
            h: button_height,
        };
        let (name, reason) = incompatible_parts(&row, audit.width(tr(OTHER_VERSION)), scale);
        audit.check("nearby", tr(OTHER_VERSION), reason.w, reason.h);
        audit.check("nearby", tr("Joueur"), name.w, name.h);
        let gap = metrics.gap() * scale;
        audit.check_hint(
            "hint",
            tr(MISSING_CODE_HINT),
            (cell - gap) / 2,
            button_height,
        );
        let row = (cell, button_height);
        for message in table().messages() {
            audit.check("quick chat", tr(message.text), row.0 - 2 * inset, row.1);
        }
    });
    audit.assert_clean();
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
    in_every_language(|| {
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
            audit.check_hint(&at("join"), tr(MISSING_CODE_HINT), half, button);
            let mut join = MenuPlan::new(screen, &metrics, &join_items());
            join.take();
            join.take();
            let (_, paste) = join_code_row(&join.take(), &metrics);
            audit.check(&at("paste"), tr("Coller"), paste.w - iconed, paste.h);
            let text = audit.font.height() as i32 * scale;
            let question = link_question_layout(screen, &metrics, text);
            let title = question.title;
            audit.check(&at("link question"), tr(LINK_QUESTION), title.w, title.h);
            for (button, label) in question
                .buttons
                .iter()
                .zip([LINK_QUESTION_JOIN, LINK_QUESTION_STAY])
            {
                audit.check(&at("link answer"), tr(label), button.w - plain, button.h);
            }
            audit.check(&at("back"), tr("Retour"), plan.back.w - iconed, plan.back.h);
            audit.check(&at("action"), tr("Valider"), action.w - iconed, action.h);
            audit.check(&at("action"), tr("Par défaut"), action.w - plain, action.h);
            for title in ["Apparence", "Réglages"] {
                audit.check(&at("title"), tr(title), plan.title.w, plan.title.h);
            }
            let skin = skin_layout(screen, metrics);
            audit.check(
                &at("skin back"),
                tr("Retour"),
                skin.back.w - iconed,
                skin.back.h,
            );
            audit.check(
                &at("skin confirm"),
                tr("Valider"),
                skin.confirm.w - iconed,
                skin.confirm.h,
            );
            audit.check(
                &at("skin title"),
                tr("Apparence"),
                skin.title.w,
                skin.title.h,
            );
            let shuffle = icon_side_label(
                tr(SHUFFLE_LABEL),
                &skin.shuffle,
                metrics,
                audit.width(tr(SHUFFLE_LABEL)),
            );
            audit.check(
                &at("skin"),
                shuffle,
                skin.shuffle.w - iconed,
                skin.shuffle.h,
            );
            if LANDSCAPE_PHONES.contains(&screen) {
                let cramped = [(640, 360), (667, 375)].contains(&screen);
                if current() == Lang::Fr || !cramped {
                    assert_eq!(shuffle.is_empty(), cramped, "{:?} {screen:?}", current());
                }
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
                        audit.check(&at("settings back"), tr("Retour"), back.w - iconed, back.h);
                        let defaults = layout.defaults;
                        audit.check(
                            &at("settings defaults"),
                            tr("Par défaut"),
                            defaults.w - plain,
                            defaults.h,
                        );
                        let title = layout.title;
                        for text in [
                            "Réglages",
                            "Appuyez sur une touche",
                            "Appuyez sur un bouton",
                        ] {
                            audit.check(&at("settings title"), tr(text), title.w, title.h);
                        }
                    }
                    for (rect, tab) in layout.tabs.iter().zip(SETTINGS_TABS) {
                        audit.check(&at("settings tab"), tr(tab.label()), rect.w - plain, rect.h);
                    }
                }
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn every_end_card_label_fits() {
    let outcomes = [
        (Outcome::Won, 1),
        (Outcome::Won, 2),
        (Outcome::Won, level_total()),
        (Outcome::Lost(Defeat::Dead), 0),
        (Outcome::Lost(Defeat::Hurt), 0),
        (Outcome::Lost(Defeat::Stuck), 0),
        (Outcome::Lost(Defeat::Empty), 0),
        (Outcome::Lost(Defeat::OutOfTurns), 0),
        (Outcome::Lost(Defeat::Wrecked), 0),
    ];
    let mut audit = Audit::new();
    in_every_language(|| {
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
            let card = end_card(&area, &metrics, 1, true, 0);
            let plain = 2 * metrics.text_pad() * scale;
            for weapon in WeaponKind::ALL {
                let name = Mission::of(Subject::Weapon(weapon), Level::Easy).title;
                audit.check(
                    &format!("{screen:?} name"),
                    tr(name),
                    card.name.w,
                    card.name.h,
                );
            }
            let lessons = Material::paintable()
                .flat_map(|element| [1, lessons()].map(|done| lesson_end_content(done, element)));
            let pars = [
                Par::Shots { three: 1, two: 2 },
                Par::Shots { three: 12, two: 13 },
                Par::Seconds {
                    three: 120,
                    two: 240,
                },
            ];
            let contents = outcomes.iter().flat_map(|&(outcome, done)| {
                pars.into_iter().flat_map(move |par| {
                    [1, 2, MAX_STARS]
                        .map(|stars| end_content(outcome, done, done == 1, "", stars, par))
                })
            });
            for content in contents.chain(lessons) {
                let what = format!("{screen:?} end card");
                let lines = if audit.width(&content.note) <= card.note.w {
                    1
                } else {
                    2
                };
                let starred = content.stars.is_some();
                let mut card = end_card(&area, &metrics, lines, starred, 0);
                match content.others[..] {
                    [first, second] => card.share_others(
                        [first, second].map(|button| audit.width(button.label) + plain),
                    ),
                    _ => card.span_single_other(),
                }
                if card.frame.y < 0 || card.frame.y + card.frame.h > screen.1 {
                    audit.fail(format!("{what}: card leaves the screen {:?}", card.frame));
                }
                audit.check(&what, content.name, card.name.w, card.name.h);
                audit.check(&what, &content.note, card.note.w, card.note.h);
                audit.scale = 2 * scale;
                let double = audit.width(content.title);
                audit.scale = title_scale(double, card.title.w, scale);
                audit.check_lines(&what, content.title, card.title.w, 1);
                audit.scale = scale;
                let others = card.others.into_iter().zip(content.others.iter().copied());
                let buttons = std::iter::once((card.primary, content.primary)).chain(others);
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
    });
    audit.assert_clean();
}

fn tutorial_page(audit: &Audit, screen: (i32, i32), coarse: bool) -> TutorialLayout {
    let width = |text: &str| audit.width(text) / audit.scale;
    let text = PageText {
        width: &width,
        line: audit.font.height() as i32,
    };
    let metrics = MenuMetrics {
        scale: audit.scale,
        coarse,
    };
    let next = Some((Subject::Weapon(WeaponKind::Rocket), Level::Easy));
    tutorial_layout(screen, &metrics, &text, next)
}

#[test]
fn every_tutorial_page_label_fits() {
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, insets, coarse) in layout_cases() {
            let area = safe_area(screen, insets.balanced());
            audit.screen = screen;
            audit.scale = ui_scale((area.w, area.h), coarse);
            let scale = audit.scale;
            let metrics = MenuMetrics { scale, coarse };
            let page = tutorial_page(&audit, (area.w, area.h), coarse);
            let what = format!("{screen:?}");
            let back = page.back;
            audit.check(&what, tr("Retour"), iconed_room(&back, &metrics), back.h);
            let count = page.count;
            audit.check(&what, "352 / 352", count.w - 19 * scale, count.h);
            if page.named {
                for (rect, section) in page.sections.iter().zip(Section::all()) {
                    let room = rect.w - 44 * scale;
                    audit.check_lines(&what, tr(section.name_fr()), room, 1);
                }
            }
            for level in [Level::Easy, Level::Medium] {
                let needed = tr(level.name_fr());
                let notice = fill(tr("Une étoile en {0} ouvre ce niveau"), &[&needed]);
                audit.check_lines(&what, &notice, page.view.w - 16 * scale, 2);
            }
            let mut parts = Vec::new();
            if let Some(card) = page.resume {
                audit.check_lines(&what, subject_name(card.subject), card.name.w, 1);
                audit.check_lines(&what, tr("Jouer"), card.play.w - 44 * scale, 1);
                parts.extend([card.icon, card.name, card.level_line, card.play]);
                tutorial_parts_hold(&mut audit, &what, card.frame, &parts, &page);
            }
            for block in &page.blocks {
                let name = tr(block.section.name_fr());
                audit.check_lines(&what, name, block.heading.w - 70 * scale, 2);
                for card in &block.cards {
                    let lines = audit.lines_for(card.name.h);
                    let mut parts = vec![card.icon, card.name];
                    match (card.entry, card.tail) {
                        (Entry::Subject(subject), CardTail::Levels(buttons)) => {
                            let name = subject_name(subject);
                            audit.check_lines(&what, name, card.name.w, lines);
                            for (button, level) in buttons.into_iter().zip(Level::ALL) {
                                let room = button.w - 4 * scale;
                                audit.check_lines(&what, tr(level.name_fr()), room, 1);
                                if button.w < LEVEL_WIDTH * scale || button.h < LEVEL_HEIGHT * scale
                                {
                                    audit.fail(format!("{what}: small button {button:?}"));
                                }
                                parts.push(button);
                            }
                        }
                        (Entry::Element(element), CardTail::Learned(mark)) => {
                            let width = |text: &str| audit.width(text);
                            let name = fitted_material_label(element, card.name.w, width);
                            audit.check_lines(&what, name, card.name.w, lines);
                            parts.push(mark);
                        }
                        _ => audit.fail(format!("{what}: {:?} badly drawn", card.entry)),
                    }
                    tutorial_parts_hold(&mut audit, &what, card.frame, &parts, &page);
                }
            }
            let frames: Vec<Rect> = page
                .resume
                .map(|card| card.frame)
                .into_iter()
                .chain(page.blocks.iter().flat_map(|block| {
                    let cards = block.cards.iter().map(|card| card.frame);
                    std::iter::once(block.heading).chain(cards)
                }))
                .collect();
            for (index, frame) in frames.iter().enumerate() {
                if frames[index + 1..]
                    .iter()
                    .any(|other| frame.intersects(other))
                {
                    audit.fail(format!("{what}: overlap {frame:?}"));
                }
            }
        }
    });
    audit.assert_clean();
}

fn tutorial_parts_hold(
    audit: &mut Audit,
    what: &str,
    frame: Rect,
    parts: &[Rect],
    page: &TutorialLayout,
) {
    let list_end = page.view.x + page.view.w - SCROLLBAR_HIT * page.scale;
    if frame.x < page.view.x || frame.x + frame.w > list_end {
        audit.fail(format!("{what}: wide card {frame:?}"));
    }
    for (index, part) in parts.iter().enumerate() {
        let inside = part.x >= frame.x
            && part.y >= frame.y
            && part.x + part.w <= frame.x + frame.w
            && part.y + part.h <= frame.y + frame.h;
        if !inside || part.w <= 0 || part.h <= 0 {
            audit.fail(format!("{what}: {part:?} leaves {frame:?}"));
        }
        if parts[index + 1..]
            .iter()
            .any(|other| part.intersects(other))
        {
            audit.fail(format!("{what}: {part:?} overlaps"));
        }
    }
}

#[test]
fn every_lesson_text_fits_its_panel_and_its_bar() {
    let mut audit = Audit::new();
    in_every_language(|| {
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
                            lesson_screen(
                                &safe,
                                &metrics,
                                lesson,
                                &tools,
                                free,
                                &text,
                                (Hinting::default(), None),
                            )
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
                                .map(|task| (tr(lesson.title), tr(task.text)))
                                .collect()
                        };
                        let panel = &found.panel;
                        let lines = (panel.objective.h / line).clamp(1, 3) as usize;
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
                                audit.check_lines(&what, tr(element.props().name_fr), room, 1);
                            }
                        }
                    }
                }
            }
        }
    });
    audit.assert_clean();
}

const DRAFT_HINT: &str = "Montez le canon à mi-hauteur puis maintenez Tirer : le vent pousse la roquette vers la droite, visez à gauche.";

#[test]
fn the_draft_hint_fits_its_bubble_on_every_screen() {
    assert_eq!(DRAFT_HINT.chars().count(), 110);
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = mission_scale(screen, coarse);
            let scale = audit.scale;
            let safe = SafeScreen::new(screen, Insets::default(), scale);
            let line = audit.font.height() as i32 * scale;
            let subjects = WeaponKind::ALL
                .map(Subject::Weapon)
                .into_iter()
                .chain(VEHICLES.map(Subject::Vehicle));
            for (subject, level) in
                subjects.flat_map(|subject| Level::ALL.map(|level| (subject, level)))
            {
                let mission = Mission::of(subject, level);
                let (plain, panel, bubble) = {
                    let measure = |text: &str| audit.width(text);
                    let text = TextMetrics {
                        scale,
                        line,
                        measure: &measure,
                    };
                    let cap =
                        (!coarse).then(|| hint_cap_width(Some(&Cap::Text("H".into())), &text));
                    let content = panel_content(mission, level, coarse, &text);
                    let hint = Some(cap.unwrap_or(0));
                    let panel = mission_panel(&safe, PanelContent { hint, ..content });
                    let bubble = hint_bubble(&safe.area, &panel.frame, DRAFT_HINT, &text);
                    (mission_panel(&safe, content), panel, bubble)
                };
                let what = format!("{screen:?} {subject:?} {level:?}");
                if !within(&panel.frame, &safe.area) || !within(&bubble.frame, &safe.area) {
                    audit.fail(format!("{what}: leaves the screen {:?}", bubble.frame));
                }
                if bubble.frame.intersects(&panel.frame)
                    || bubble.lines.len() > most_hint_lines(&safe.area)
                {
                    audit.fail(format!("{what}: misplaced bubble {:?}", bubble.frame));
                }
                if bubble.lines.join(" ") != DRAFT_HINT {
                    audit.fail(format!("{what}: {:?} ({})", bubble.lines, bubble.text.w));
                }
                audit.check_lines(&what, tr(HINT_TITLE), bubble.title.w, 1);
                let told = tr(mission.hint);
                let spoken = {
                    let measure = |text: &str| audit.width(text);
                    let text = TextMetrics {
                        scale,
                        line,
                        measure: &measure,
                    };
                    hint_bubble(&safe.area, &panel.frame, told, &text)
                };
                if !within(&spoken.frame, &safe.area)
                    || spoken.frame.intersects(&panel.frame)
                    || spoken.lines.len() > most_hint_lines(&safe.area)
                    || spoken.lines.join(" ") != told
                {
                    audit.fail(format!("{what}: {:?}", spoken.lines));
                }
                let rows = |panel: &MissionPanel| (panel.objective.h / line).clamp(1, 3) as usize;
                for step in mission.steps {
                    let text = tr(step.text);
                    if audit.fits(text, plain.objective.w, rows(&plain)) {
                        audit.check_lines(&what, text, panel.objective.w, rows(&panel));
                    }
                }
                let limits = [2, MAX_STARS]
                    .into_iter()
                    .filter_map(|stars| limit_text(mission.par, stars));
                for (text, before, after) in limits
                    .map(|limit| {
                        let kept = !plain.short && !panel.short;
                        (limit, plain.status.filter(|_| kept), panel.status)
                    })
                    .chain([(tr(mission.title).to_string(), plain.title, panel.title)])
                {
                    if let (Some(before), Some(after)) = (before, after)
                        && audit.fits(&text, before.w, 1)
                    {
                        let rows = (after.h / line).max(1) as usize;
                        audit.check_lines(&what, &text, after.w, rows);
                    }
                }
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn the_bulb_never_shortens_a_lesson_text() {
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = ui_scale(screen, coarse);
            let scale = audit.scale;
            let safe = SafeScreen::new(screen, Insets::default(), scale);
            let line = audit.font.height() as i32 * scale;
            for lesson in &LESSONS {
                let (plain, panel, bubble) = {
                    let measure = |text: &str| audit.width(text);
                    let text = TextMetrics {
                        scale,
                        line,
                        measure: &measure,
                    };
                    let cap =
                        (!coarse).then(|| hint_cap_width(Some(&Cap::Text("H".into())), &text));
                    let content = lesson_content(lesson, false, &text);
                    let hint = Some(cap.unwrap_or(0));
                    let panel = mission_panel(&safe, PanelContent { hint, ..content });
                    let bubble = hint_bubble(&safe.area, &panel.frame, DRAFT_HINT, &text);
                    (mission_panel(&safe, content), panel, bubble)
                };
                let what = format!("{screen:?} {:?}", lesson.element);
                if !within(&bubble.frame, &safe.area) || bubble.lines.join(" ") != DRAFT_HINT {
                    audit.fail(format!("{what}: {:?}", bubble.lines));
                }
                let rows = |panel: &MissionPanel| (panel.objective.h / line).clamp(1, 3) as usize;
                for task in lesson.tasks {
                    let text = tr(task.text);
                    if audit.fits(text, plain.objective.w, rows(&plain)) {
                        audit.check_lines(&what, text, panel.objective.w, rows(&panel));
                    }
                    if !task.hint.is_empty() {
                        let hint = tr(task.hint);
                        let lines = {
                            let measure = |text: &str| audit.width(text);
                            let text = TextMetrics {
                                scale,
                                line,
                                measure: &measure,
                            };
                            hint_bubble(&safe.area, &panel.frame, hint, &text).lines
                        };
                        if lines.join(" ") != hint {
                            audit.fail(format!("{what}: {lines:?}"));
                        }
                    }
                }
                if let (Some(before), Some(after)) = (plain.title, panel.title)
                    && audit.fits(tr(lesson.title), before.w, 1)
                {
                    audit.check_lines(&what, tr(lesson.title), after.w, 1);
                }
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn the_draft_hint_fits_the_lost_card_on_every_screen() {
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = ui_scale(screen, coarse);
            let scale = audit.scale;
            let metrics = MenuMetrics { scale, coarse };
            for insets in NOTCHES {
                let area = SafeScreen::new(screen, insets, scale).area;
                for note_lines in [1, 2] {
                    let width = end_card(&area, &metrics, note_lines, true, 0).title.w;
                    let lines = {
                        let measure = |text: &str| audit.width(text);
                        hint_lines(DRAFT_HINT, width, most_hint_lines(&area), &measure)
                    };
                    let card = end_card(&area, &metrics, note_lines, true, lines.len());
                    let what = format!("{screen:?} {insets:?} lost card");
                    let squeezed = area.h > area.w && insets.left + insets.right > 0;
                    if !squeezed && lines.join(" ") != DRAFT_HINT {
                        audit.fail(format!("{what}: {lines:?}"));
                    }
                    let hint = card.hint.expect("hint");
                    let parts = [
                        card.title,
                        card.portrait,
                        card.name,
                        card.note,
                        card.primary,
                        card.others[0],
                    ];
                    if card.primary.intersects(&card.others[0]) {
                        audit.fail(format!("{what}: buttons overlap"));
                    }
                    for (label, button) in [
                        (tr("Réessayer"), card.primary),
                        (tr("Missions"), card.others[0]),
                    ] {
                        audit.check_lines(&what, label, button.w - 4 * scale, 1);
                    }
                    if !within(&card.frame, &area) || !within(&hint, &card.frame) {
                        audit.fail(format!("{what}: leaves {:?} {area:?}", card.frame));
                    }
                    if parts
                        .iter()
                        .chain(card.stars.iter())
                        .any(|part| part.intersects(&hint))
                    {
                        audit.fail(format!("{what}: overlapped {hint:?}"));
                    }
                    let below = |part: Rect| part.y + part.h <= hint.y;
                    if !below(card.note) || card.primary.y < hint.y + hint.h {
                        audit.fail(format!("{what}: misplaced {hint:?}"));
                    }
                }
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn every_mission_text_fits_its_panel() {
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = mission_scale(screen, coarse);
            let scale = audit.scale;
            let safe = SafeScreen::new(screen, Insets::default(), scale);
            let line = audit.font.height() as i32 * scale;
            let vehicles = VEHICLES.map(Subject::Vehicle);
            for subject in WeaponKind::ALL
                .map(Subject::Weapon)
                .into_iter()
                .chain(vehicles)
            {
                let mission = Mission::of(subject, Level::Hard);
                let content = {
                    let measure = |text: &str| audit.width(text);
                    let text = TextMetrics {
                        scale,
                        line,
                        measure: &measure,
                    };
                    panel_content(mission, Level::Hard, coarse, &text)
                };
                let panel = mission_panel(&safe, content);
                let what = format!("{screen:?} {subject:?}");
                if panel.frame.x < 0 || panel.frame.x + panel.frame.w > screen.0 {
                    audit.fail(format!("{what}: panel leaves the screen {:?}", panel.frame));
                }
                if let Some(status) = panel.status {
                    let turns = mission.turns;
                    let ammo = (turns.is_none() && mission.ammo >= 0).then_some(mission.ammo as u8);
                    for stars in [2, MAX_STARS] {
                        let shown = if panel.short {
                            short_limit_text(mission.par, stars)
                                .map(|text| (text, status.w - SHORT_STAR * scale))
                        } else {
                            limit_text(mission.par, stars).map(|text| (text, status.w))
                        };
                        if let Some((limit, room)) = shown {
                            audit.check_lines(&what, &limit, room, 1);
                        }
                    }
                    let text = if panel.short {
                        short_status(Level::Hard, ammo, turns)
                    } else {
                        mission_status(Level::Hard, ammo, turns)
                    };
                    audit.check_lines(&what, &text, status.w, 1);
                }
                if let Some(title) = panel.title {
                    let rows = (title.h / line).max(1) as usize;
                    audit.check_lines(&what, tr(mission.title), title.w, rows);
                }
                let lines = (panel.objective.h / line).clamp(1, 3) as usize;
                for step in mission.steps {
                    audit.check_lines(&what, tr(step.text), panel.objective.w, lines);
                }
                if let Some(progress) = panel.progress {
                    let counter = counter_text(3, 3);
                    audit.check_lines(&what, &counter, progress.w, 1);
                }
            }
        }
    });
    audit.assert_clean();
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
                self.check(what, tr(field.label()), parts.label.w, parts.label.h);
                if switch {
                    if parts.value.w < width {
                        self.fail(format!("{what}: rail ({field:?})"));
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
        let drawn = setup.settings.terrain.is_handmade();
        let content = SetupContent {
            tab: setup.tab,
            lobby,
            map_fields: setup.map_fields().len(),
            full_width_fields: setup.full_width_fields(),
            tabs: SetupTab::ALL.map(|tab| self.width(tr(tab.label()))),
            seats: setup.seats.len(),
        };
        let layout = setup_layout(screen, metrics, &content);
        self.face(metrics, what, tr("Retour"), &layout.back, true);
        self.face(metrics, what, tr("Lancer"), &layout.action, true);
        if lobby.is_some() {
            let action = layout.action;
            self.check_lines(what, tr(WAITING_PLAYER_HINT), action.w, 2);
        }
        let labels = SetupTab::ALL.map(|tab| tr(tab.label()));
        let widths = labels.map(|label| self.width(label));
        let iconed = icons_fit(&layout.tabs, &widths, metrics);
        for (rect, label) in layout.tabs.iter().zip(labels) {
            self.face(metrics, what, label, rect, iconed);
        }
        if let Some(map) = &layout.map {
            for (rect, label) in map.modes.iter().zip(["Générée", "Dessinée"]) {
                self.face(metrics, what, tr(label), rect, rect.w >= 96 * scale);
            }
            if drawn {
                for size in MapSize::ALL {
                    let (width, height) = size.dimensions();
                    let room = (map.preview.w - 4 * scale, map.preview.h - 4 * scale);
                    let (width, _) = fitted((width as u32, height as u32), room);
                    let height = self.font.height() as i32 * scale;
                    self.check(what, tr("À vous de dessiner"), width as i32, height);
                }
            } else {
                self.face(metrics, what, tr("Nouvelle carte"), &map.shuffle, true);
                self.check(what, tr("Génération..."), map.preview.w, map.preview.h);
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
            self.check(what, tr(text), legend.w, legend.h);
        }
        if lobby.is_some() {
            let nearby = layout.clone().without_copy_link();
            let looks = nearby.people.expect("people").skin.expect("skin");
            self.face(metrics, what, tr("Apparence"), &looks, true);
            let code = people.code.expect("code");
            self.check(what, tr(VISIBLE_NEARBY), code.w, code.h);
            for label in ["Copier le lien", "Lien copié"] {
                let copy = people.copy.expect("copy");
                self.face(metrics, what, tr(label), &copy, false);
            }
            let skin = people.skin.expect("skin");
            self.face(metrics, what, tr("Apparence"), &skin, true);
            return;
        }
        let shown: Vec<(usize, Rect)> = (0..people.list.rows.len())
            .flat_map(|first| people.list.cells(first))
            .collect();
        for (index, row) in &shown {
            self.face(metrics, what, tr("Ajouter"), row, true);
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
    in_every_language(|| {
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
    });
    audit.assert_clean();
}

#[test]
fn every_general_value_fits_its_box() {
    let mut audit = Audit::new();
    in_every_language(|| {
        let menus = landscape_menu_areas().map(|screen| (screen, true));
        for (screen, coarse) in [(SCREEN, false)].into_iter().chain(menus) {
            audit.scale = ui_scale(screen, coarse);
            let metrics = MenuMetrics {
                scale: audit.scale,
                coarse,
            };
            let layout = settings_layout(SettingsTab::General, screen, audit.scale, coarse, false);
            let value = layout.option_rects(0).value;
            let widest = value_room(&value, metrics, i32::MAX);
            let mut texts = Vec::new();
            for option in GENERAL_OPTIONS {
                let mut settings = Settings::default();
                for direction in [-1, 1] {
                    for _ in 0..16 {
                        settings.step_general(option, direction);
                        texts.push(
                            settings.shown_general_value(option, widest, |text| audit.width(text)),
                        );
                    }
                }
            }
            for choice in LanguageChoice::offered() {
                for system in Lang::ALL.into_iter().filter(|lang| lang.drawable()) {
                    texts.push(fitted_language_value(choice, system, widest, |text| {
                        audit.width(text)
                    }));
                }
            }
            for text in texts {
                let room = value_room(&value, metrics, audit.width(&text));
                audit.check(&format!("{screen:?} value"), &text, room, value.h);
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn every_option_label_fits_the_option_label_column() {
    let mut audit = Audit::new();
    audit.scale = 1;
    in_every_language(|| {
        for option in GENERAL_OPTIONS {
            let label = tr(option.label());
            audit.check_lines("general column", label, OPTION_LABEL_WIDTH - 4, 1);
        }
    });
    audit.assert_clean();
}

#[test]
fn every_weapon_menu_and_card_name_fits() {
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.scale = ui_scale(screen, coarse);
            let scale = audit.scale;
            let what = format!("{screen:?}");
            let hud = hud_layout(screen, scale);
            if !hud.weapon_label_icons {
                for (category, label) in WeaponCategory::ALL.into_iter().zip(&hud.weapon_labels) {
                    audit.check_lines(&what, tr(category.name_fr()), label.w + scale, 1);
                }
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn every_online_ending_fits_its_line() {
    let mut audit = Audit::new();
    in_every_language(|| {
        let line = MENU_WIDTH * audit.scale;
        for text in [
            UNTRUSTED_HOST_TEXT,
            DISPUTED_HOST_TEXT,
            BAD_KEY_TEXT,
            NO_IDENTITY,
        ] {
            audit.check_lines("ending", tr(text), line, 1);
        }
        let code = fill(tr("Code de table : {0}"), &[&"WWWWWW"]);
        audit.check_lines("pause", &code, line, 1);
    });
    audit.assert_clean();
}

#[test]
fn every_battle_prompt_fits() {
    let mut audit = Audit::new();
    let widest = FONT_CHARS
        .chars()
        .filter(|letter| letter.is_alphabetic())
        .max_by_key(|&letter| audit.font.advance(letter))
        .expect("letter");
    let name: String = std::iter::repeat_n(widest, MAX_NAME_CHARS).collect();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = ui_scale(screen, coarse);
            let scale = audit.scale;
            let what = format!("{screen:?}");
            let prompt = SafeScreen::new(screen, Insets::default(), scale).prompt();
            let waiting = waiting_label(&name);
            audit.check_lines(&what, &waiting, prompt.w - 4 * scale, 1);
            let top = hud_layout(screen, scale).top_bar;
            let top = top.y + top.h;
            let prompt = prompt_rect(screen, scale, top);
            let chosen = fill(tr("{0} ({1} s)"), &[&tr(PROMPT), &10]);
            audit.check(&what, &chosen, prompt.w, prompt.h);
            for label in [BUTTON_LABELS[0], BUTTON_LABELS[1]] {
                let shared = fill(tr("{0} : {1}"), &[&tr(WAITING), &tr(label)]);
                audit.check(&what, &shared, prompt.w, prompt.h);
            }
            let buttons = choice_buttons(screen, scale, top);
            for (button, label) in buttons.iter().zip(BUTTON_LABELS) {
                audit.check(&what, tr(label), button.w, button.h);
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn the_lines_of_the_weapon_card_keep_apart() {
    let audit = Audit::new();
    assert_eq!(audit.font.height() as i32, TEXT_ROWS);
    for (screen, coarse) in TEST_SCREENS {
        let scale = ui_scale(screen, coarse);
        let hud = SafeScreen::new(screen, Insets::default(), scale).hud();
        let band = hud.weapon_card;
        let height = TEXT_ROWS * scale;
        for count in [2, 3] {
            let lines: Vec<i32> = (0..count)
                .map(|line| weapon_card_line(&band, scale, line, count))
                .collect();
            assert!(
                lines[lines.len() - 1] + height <= band.y + band.h - PAD * scale,
                "{screen:?}"
            );
            assert!(
                lines
                    .windows(2)
                    .all(|pair| pair[1] - pair[0] >= height + 2 * scale),
                "{screen:?}"
            );
            assert!(lines[0] >= weapon_card_top(&band, scale), "{screen:?}");
        }
        assert!(weapon_card_line(&band, scale, 0, 2) >= band.y, "{screen:?}");
    }
}

#[test]
fn every_battle_card_text_fits() {
    let mut audit = Audit::new();
    let catalog = sf_assets::Catalog::load();
    let width_of = |id: SpriteId| catalog.sprite(id).width as i32 / id.density();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = ui_scale(screen, coarse);
            let scale = audit.scale;
            let what = format!("{screen:?}");
            let hud = SafeScreen::new(screen, Insets::default(), scale).hud();
            let band = hud.weapon_card;
            let room = weapon_card_text(&band, scale).w;
            for weapon in WeaponKind::ALL {
                let mut texts = vec![
                    tr(weapon.spec().name_fr).to_string(),
                    ammo_label(-1).as_str().to_string(),
                    ammo_label(99).as_str().to_string(),
                    power_label(100).as_str().to_string(),
                    tr("Choisir une cible").to_string(),
                ];
                texts.extend(clip_label(weapon, 99).map(|clip| clip.as_str().to_string()));
                for text in texts {
                    audit.check_lines(&what, &text, room, 1);
                }
                let menu = hud.weapon_menu.w - 2 * scale;
                audit.check_lines(&what, tr(NO_PLANE_UNDERGROUND), menu, 1);
            }
            let icon = weapon_card_icon(&band, scale);
            for kind in [
                VehicleKind::Tank,
                VehicleKind::Helicopter,
                VehicleKind::Borer,
                VehicleKind::Submarine,
            ] {
                let (_, text_x) = ridden_icon_places(kind, &icon, scale, width_of);
                let room = band.x + band.w - PAD * scale - text_x;
                let readout = vehicle_readout(kind, false, 9);
                audit.check_lines(&what, readout.name, room, 1);
                audit.check_lines(&what, &readout.stock, room, 1);
            }
            let cell = hud.weapon_cells[0].w - 6 * scale;
            audit.check_lines(&what, "99", cell, 1);
            for season in Season::ALL {
                let banner = screen.0 - 16 * scale;
                let wide = 2 * audit.width(tr(season.name_fr()));
                if wide > banner {
                    audit.fail(format!("{what}: {} ({wide})", tr(season.name_fr())));
                }
            }
            let name = player_name(7);
            for message in table().messages() {
                let line = fill(tr("{0} : {1}"), &[&name, &tr(message.text)]);
                audit.check_lines(&what, &line, screen.0 - 4 * scale, 1);
            }
        }
    });
    audit.assert_clean();
}

const BAR_TITLES: [&str; 5] = [
    "Apparence",
    "Réglages",
    "Partie locale",
    "Salon",
    "Tutoriel",
];

const MENU_TITLES: [&str; 10] = [
    "Sand Fight",
    "Jouer",
    "En ligne",
    "Pause",
    "Développement",
    "Rejoindre",
    "À proximité",
    "Fin de la partie",
    "Erreur",
    "Bluetooth",
];

#[test]
fn every_screen_title_fits_at_the_shared_size() {
    let mut audit = Audit::new();
    in_every_language(|| {
        let menu: Vec<String> = MENU_TITLES
            .into_iter()
            .map(|title| tr(title).to_string())
            .chain([fill(tr("Tour de {0}"), &[&player_name(7)]), round_title(99)])
            .collect();
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = ui_scale(screen, coarse);
            let scale = audit.scale;
            let metrics = MenuMetrics { scale, coarse };
            let size = screen_title_scale(screen, metrics);
            let what = format!("{screen:?}");
            if size == scale {
                assert!(screen.0 < screen.1, "{} {what}", current().code());
                continue;
            }
            assert_eq!(size, 2 * scale, "{what}");
            let wide = |text: &str| audit.width(text) * 2;
            let settings = settings_layout(SettingsTab::General, screen, scale, coarse, false);
            let page = tutorial_page(&audit, screen, coarse);
            let content = SetupContent {
                tab: SetupTab::Map,
                lobby: None,
                map_fields: 10,
                full_width_fields: 0,
                tabs: [40 * scale; 3],
                seats: 2,
            };
            let setup = setup_layout(screen, metrics, &content);
            let bar_rooms = [
                ("skin", skin_layout(screen, metrics).title),
                ("settings", settings.title),
                ("tutorial", page.title),
                ("setup", setup.title),
            ];
            let row = audit.font.height() as i32 * size;
            let mut overflow = Vec::new();
            for (slot, room) in bar_rooms {
                if row > room.h + metrics.gap() * scale {
                    overflow.push(format!("{what} {slot}: height {}", room.h));
                }
                let title = match slot {
                    "skin" => tr("Apparence"),
                    "settings" => tr("Réglages"),
                    "tutorial" => tr("Tutoriel"),
                    _ => tr("Partie locale"),
                };
                if wide(title) > room.w {
                    overflow.push(format!("{what} {slot}: {title} ({})", room.w));
                }
            }
            for title in BAR_TITLES {
                let compact = compact_plan(screen, metrics, false, true).title.w;
                if wide(tr(title)) > compact {
                    overflow.push(format!("{what} bar: {}", tr(title)));
                }
            }
            overflow.extend(
                menu.iter()
                    .filter(|title| wide(title) > MENU_WIDTH * scale)
                    .map(|title| format!("{what} menu: {title}")),
            );
            for failure in overflow {
                audit.fail(failure);
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn every_blast_prompt_fits() {
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            audit.screen = screen;
            audit.scale = ui_scale(screen, coarse);
            let scale = audit.scale;
            let what = format!("{screen:?}");
            let safe = SafeScreen::new(screen, Insets::default(), scale);
            let hud = safe.hud();
            let text = weapon_card_text(&hud.weapon_card, scale);
            let room = text.w.min(screen.0 - text.x);
            audit.check_lines(&what, tr("Choisir une cible"), room, 1);

            let top = hud.top_bar.y + hud.top_bar.h;
            let zone = Rect {
                x: safe.area.x,
                y: top,
                w: safe.area.w,
                h: safe.notice(0, false).1 - top,
            };
            let line = audit.font.height() as i32 * scale;
            let pad: Vec<Rect> = safe
                .pad()
                .parts()
                .into_iter()
                .map(|(_, rect)| rect)
                .collect();
            for (device, hatch) in [Device::Keyboard, Device::Gamepad, Device::Touch]
                .into_iter()
                .flat_map(|device| {
                    [Hatch::Board, Hatch::Leave, Hatch::Detonate].map(|hatch| (device, hatch))
                })
            {
                let hint = Controls {
                    device,
                    keys: &Bindings::default(),
                    names: &KeyNames::default(),
                    pad: &PadBindings::default(),
                }
                .hatch_sentence(hatch);
                let buttons: &[Rect] = if device == Device::Touch { &pad } else { &[] };
                let (said, chips) = {
                    let measure = |text: &str| audit.width(text);
                    let metrics = TextMetrics {
                        scale,
                        line,
                        measure: &measure,
                    };
                    let caps = chip_size(&hint, None, &metrics).caps;
                    sentence_chips(
                        |room| sentence(hint.label, &caps, room, &metrics),
                        &[],
                        (&zone, scale),
                        &[],
                        top + 2 * scale,
                        buttons,
                    )
                };
                let frame = chips[0].frame;
                let inside = frame.x >= zone.x
                    && frame.x + frame.w <= zone.x + zone.w
                    && frame.y >= zone.y
                    && frame.y + frame.h <= screen.1;
                let covers = buttons.iter().any(|button| frame.intersects(button));
                if said.lines > 2 || !inside || covers {
                    audit.fail(format!(
                        "{what} {device:?} {hatch:?}: {} lines {} {frame:?} {covers}",
                        hint.label, said.lines
                    ));
                }
            }
        }
    });
    audit.assert_clean();
}

#[test]
fn every_face_button_keeps_its_symbol_in_place() {
    let mut audit = Audit::new();
    let line = audit.font.height() as i32;
    let states = [
        None,
        Some(Hatch::Board),
        Some(Hatch::Leave),
        Some(Hatch::Quit),
        Some(Hatch::Land),
        Some(Hatch::Waiting),
        Some(Hatch::Detonate),
    ];
    in_every_language(|| {
        for (screen, coarse) in TEST_SCREENS {
            let scale = ui_scale(screen, coarse);
            audit.scale = 1;
            let safe = SafeScreen::new(screen, Insets::default(), scale);
            let radius = safe.pad().face.radius;
            let mut places = Vec::new();
            for control in FACE_CONTROLS {
                let sights: &[bool] = if control == PadControl::Triangle {
                    &[false, true]
                } else {
                    &[false]
                };
                for (hatch, &sights_only) in states
                    .into_iter()
                    .flat_map(|hatch| sights.iter().map(move |only| (hatch, only)))
                {
                    let plan = face_plan(
                        radius,
                        scale,
                        control,
                        (hatch, sights_only),
                        line,
                        |text, size| audit.width(text) * size,
                    );
                    places.push((plan.symbol_drop, plan.baseline));
                    let what = format!("{screen:?} {} {control:?} {hatch:?}", current().code());
                    let written =
                        face_words_fit(radius, scale, line, |text, size| audit.width(text) * size);
                    let worded = control != PadControl::Cross
                        || matches!(hatch, None | Some(Hatch::Detonate));
                    let Some(legend) = plan.legend else {
                        if written && worded {
                            audit.failures.push(format!("{what}: no word"));
                        }
                        continue;
                    };
                    if !written {
                        audit.failures.push(format!(
                            "{what}: {} while the others are silent",
                            legend.text
                        ));
                    }
                    if legend.size != scale {
                        audit
                            .failures
                            .push(format!("{what}: {} at {}", legend.text, legend.size));
                    }
                    let across = legend.width as f32 / 2.0;
                    let down = plan.baseline as f32;
                    if across.hypot(down) > plan.radius - 2.0 {
                        audit
                            .failures
                            .push(format!("{what}: {} leaves the disc", legend.text));
                    }
                }
            }
            assert!(
                places.windows(2).all(|pair| pair[0] == pair[1]),
                "{screen:?} {places:?}"
            );
        }
    });
    audit.assert_clean();
}

#[test]
fn every_skyline_panel_label_fits() {
    let mut audit = Audit::new();
    in_every_language(|| {
        for (screen, coarse) in [
            ((800, 600), false),
            ((1280, 720), false),
            ((844, 390), true),
            ((740, 360), true),
            ((667, 375), true),
            ((568, 320), true),
        ] {
            let layout = skyline_layout(screen, coarse, PanelView::default());
            audit.scale = layout.scale;
            let panel = layout.skyline();
            let what = format!("{screen:?} skyline");
            let lines = (panel.hint.h / (audit.font.height() as i32 * layout.scale)) as usize;
            audit.check_lines(
                &what,
                tr("Tracez l'horizon de votre zone"),
                panel.hint.w,
                lines,
            );
            let metrics = MenuMetrics {
                scale: layout.scale,
                coarse,
            };
            audit.face(metrics, &what, tr("Au hasard"), &panel.reshape, true);
            audit.face(metrics, &what, tr("Effacer"), &panel.level, true);
        }
    });
    audit.assert_clean();
}

#[test]
fn every_build_panel_label_fits() {
    let mut audit = Audit::new();
    let count = Material::paintable().count();
    in_every_language(|| {
        for screen in [(800, 600), (1280, 720)] {
            let layout = layout(screen, count, false, PanelView::default());
            audit.scale = layout.scale;
            let side = layout.row * layout.scale - 4;
            for (rect, material) in layout.materials.iter().zip(Material::paintable()) {
                let room = rect.w - 2 - SWATCH_INSET - side - SWATCH_MARGIN;
                let what = format!("{screen:?} material");
                audit.check_lines(&what, tr(material.props().name_fr), room, 1);
            }
        }
        for screen in [(844, 390), (740, 360), (667, 375), (932, 430)] {
            let layout = layout(screen, count, true, PanelView::default());
            audit.scale = layout.scale;
            let side = layout.row * layout.scale - 4;
            for (rect, material) in layout.materials.iter().zip(Material::paintable()) {
                let room = material_label_rect(rect, side).w - 2;
                let name = fitted_material_label(material, room, |text| audit.width(text));
                audit.check_lines(&format!("{screen:?} material"), name, room, 1);
            }
        }
        let floating = layout(
            (844, 390),
            count,
            true,
            PanelView {
                scroll: 0,
                collapsed: true,
            },
        );
        audit.scale = floating.scale;
        if let Some(bar) = floating.floating {
            let player = fill(tr("Joueur {0}"), &[&4]);
            let timer = fill(tr("{0} : {1} s"), &[&player, &120]);
            let room = bar.timer.w - PAD * floating.scale;
            audit.check_lines("floating timer", &timer, room, 1);
            audit.check_lines("floating done", tr("Terminé"), bar.done.w - 4, 1);
        }
    });
    audit.assert_clean();
}
