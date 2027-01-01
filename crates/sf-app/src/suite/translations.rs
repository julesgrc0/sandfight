use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use sf_assets::skin::{Canopy, Headgear, Outfit, Visor};
use sf_assets::{FONT_CHARS, Team, chat_data};
use sf_game::tutorial::{Defeat, LESSONS, Level, Mission, Tip};
use sf_game::{AimGuide, MapSize, TerrainMode, WeaponCategory, WeaponKind};
use sf_lang::{Lang, set, tr};
use sf_sim::Material;

use crate::access::Access;
use crate::bindings::ALL_ACTIONS;
use crate::brush::Tool;
use crate::chat_table::{ChatPool, table};
use crate::draw_stats::Category;
use crate::gamepad::ALL_BUTTONS;
use crate::general_settings::GENERAL_OPTIONS;
use crate::graphics::{GraphicsOption, PRESETS, options};
use crate::hints::{Hatch, label};
use crate::input::ALL_KEYS;
use crate::lesson_layout::tool_text;
use crate::screens::{DEV_ITEMS, menu_items, online_items, play_items};
use crate::settings_screen::SETTINGS_TABS;
use crate::setup::{LocalSetup, RULE_FIELDS, SHAPED_FIELDS, SetupField, SetupTab};
use crate::time_view::BUTTON_LABELS;
use crate::tutorial::{VEHICLES, VEHICLES_TAB, defeat_text, subjects, vehicle_name};

const CATALOG: &str = include_str!("../../../sf-lang/data/en.lang");

const UNTRANSLATED_ACCENTS: [&str; 6] = [
    "ÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ",
    "Profil enregistré : {path}",
    "shader net indisponible, shader par défaut",
    "son non remplacé : {error}",
    "aperçu indisponible : {error}",
    "aperçu de carte non calculé : {error}",
];

const UNTRANSLATED_FILES: [&str; 3] = ["fit_audit.rs", "test_game.rs", "profiling.rs"];

const PLAYER_ERRORS: [&str; 31] = [
    "Version différente",
    "Connexion refusée : identité invalide",
    "Hôte non fiable : partie arrêtée",
    "Désaccord répété avec l'hôte",
    "Aléa indisponible : partie impossible",
    "Code de table : {0}",
    "Salon plein",
    "Partie déjà commencée",
    "délai de connexion dépassé",
    "connexion perdue",
    "salon introuvable : vérifiez le code",
    "description de connexion trop grosse",
    "connexion au salon impossible",
    "connexion au serveur de mise en relation perdue",
    "réseau indisponible",
    "connexion fermée",
    "description locale absente",
    "connexion WebRTC échouée",
    "configuration WebRTC invalide",
    "création de la connexion WebRTC impossible",
    "création du canal WebRTC impossible",
    "négociation WebRTC impossible",
    "adresse invalide",
    "offre WebRTC invalide",
    "réponse WebRTC invalide",
    "identifiant déjà utilisé",
    "Activez le Bluetooth",
    "Activez la localisation",
    "Autorisez le Bluetooth dans les réglages",
    "Bluetooth indisponible",
    "Cet appareil ne peut pas héberger en Bluetooth",
];

struct Literal {
    text: String,
    translated: bool,
}

fn keys() -> BTreeSet<&'static str> {
    let mut lines = CATALOG.lines();
    let mut found = BTreeSet::new();
    while let Some(line) = lines.next() {
        if !line.trim().is_empty() {
            found.insert(line);
            lines.next();
        }
    }
    found
}

fn without_test_modules(source: &str) -> String {
    let mut kept = source.to_string();
    let mut from = 0;
    while let Some(found) = kept[from..].find("#[cfg(test)]\n") {
        let start = from + found;
        let after = &kept[start..];
        let header = after.lines().nth(1).unwrap_or_default();
        let opens = header.trim_start().contains("mod ") && header.ends_with('{');
        if opens {
            let end = after
                .find("\n}\n")
                .map_or(kept.len(), |end| start + end + 3);
            kept.replace_range(start..end, "");
            from = start;
        } else {
            from = start + 1;
        }
    }
    kept
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

fn follows_tr(before: &[char]) -> bool {
    let trimmed: Vec<char> = before
        .iter()
        .rev()
        .skip_while(|letter| letter.is_whitespace())
        .take(4)
        .copied()
        .collect();
    matches!(trimmed.as_slice(), ['(', 'r', 't', rest @ ..] if !rest.first().is_some_and(|&letter| is_word(letter)))
}

fn escaped(letters: &[char], at: &mut usize, text: &mut String) {
    *at += 1;
    match letters[*at] {
        'n' => text.push('\n'),
        't' => text.push('\t'),
        'r' => text.push('\r'),
        '0' => text.push('\0'),
        'u' => {
            let digits: String = letters[*at + 2..]
                .iter()
                .take_while(|&&letter| letter != '}')
                .collect();
            *at += digits.len() + 2;
            text.extend(
                u32::from_str_radix(&digits, 16)
                    .ok()
                    .and_then(char::from_u32),
            );
        }
        '\n' => {
            while letters[*at + 1].is_whitespace() {
                *at += 1;
            }
        }
        other => text.push(other),
    }
    *at += 1;
}

fn literals(source: &str) -> Vec<Literal> {
    let letters: Vec<char> = source.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        match letters[at] {
            '\'' if letters.get(at + 1) == Some(&'\\') => {
                at += 3;
                while letters.get(at).is_some_and(|&letter| letter != '\'') {
                    at += 1;
                }
            }
            '\'' if letters.get(at + 2) == Some(&'\'') => at += 2,
            'r' if !at
                .checked_sub(1)
                .is_some_and(|before| is_word(letters[before])) =>
            {
                let hashes = letters[at + 1..]
                    .iter()
                    .take_while(|&&letter| letter == '#')
                    .count();
                if letters.get(at + 1 + hashes) == Some(&'"') {
                    let closing: Vec<char> = std::iter::once('"')
                        .chain(std::iter::repeat_n('#', hashes))
                        .collect();
                    at += hashes + 2;
                    while at < letters.len() && !letters[at..].starts_with(&closing) {
                        at += 1;
                    }
                    at += hashes;
                }
            }
            '"' => {
                let translated = follows_tr(&letters[..at]);
                let mut text = String::new();
                at += 1;
                while at < letters.len() && letters[at] != '"' {
                    if letters[at] == '\\' {
                        escaped(&letters, &mut at, &mut text);
                    } else {
                        text.push(letters[at]);
                        at += 1;
                    }
                }
                found.push(Literal { text, translated });
            }
            _ => {}
        }
        at += 1;
    }
    found
}

fn files_under(root: &Path, extension: &str, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, extension, found);
        } else if path.extension().is_some_and(|kind| kind == extension) {
            found.push(path);
        }
    }
}

fn crates_root() -> PathBuf {
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..")
}

fn app_literals() -> Vec<(String, Literal)> {
    let root = crates_root().join("sf-app").join("src");
    let mut sources = Vec::new();
    files_under(&root, "rs", &mut sources);
    let mut found = Vec::new();
    for path in sources {
        let inside = path.strip_prefix(&root).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if inside.starts_with("dev")
            || inside.starts_with("suite")
            || name.starts_with("bench")
            || name.starts_with("profile")
            || UNTRANSLATED_FILES.contains(&name.as_str())
        {
            continue;
        }
        let source = without_test_modules(&fs::read_to_string(&path).unwrap());
        for literal in literals(&source) {
            found.push((name.clone(), literal));
        }
    }
    assert!(found.len() > 200);
    found
}

fn missing<'a>(texts: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let keys = keys();
    texts
        .into_iter()
        .filter(|text| !text.is_empty() && !keys.contains(text))
        .map(str::to_string)
        .collect()
}

fn assert_translated<'a>(texts: impl IntoIterator<Item = &'a str>) {
    let absent = missing(texts);
    assert!(absent.is_empty(), "{absent:#?}");
}

fn worded(text: &str) -> bool {
    text.chars().count() > 1
        && text.chars().any(char::is_alphabetic)
        && !text.chars().any(|letter| letter.is_ascii_digit())
}

#[test]
fn every_tr_literal_is_in_the_catalogue() {
    let literals = app_literals();
    let translated = literals
        .iter()
        .filter(|(_, literal)| literal.translated)
        .map(|(_, literal)| literal.text.as_str());
    assert!(translated.clone().count() > 100);
    assert_translated(translated);
}

#[test]
fn accented_literals_are_translated() {
    let literals = app_literals();
    let accented = literals
        .iter()
        .map(|(_, literal)| literal.text.as_str())
        .filter(|text| !text.is_ascii() && !UNTRANSLATED_ACCENTS.contains(text))
        .filter(|text| DEV_ITEMS.iter().all(|(_, label)| label != text));
    assert_translated(accented);
}

#[test]
fn every_game_table_is_in_the_catalogue() {
    let mut texts: Vec<&str> = Vec::new();
    for weapon in WeaponKind::ALL {
        texts.push(weapon.spec().name_fr);
        for tip in [
            Tip::Move,
            Tip::Jump,
            Tip::Aim,
            Tip::Fire,
            Tip::Fuse,
            Tip::Point,
            Tip::Dig,
            Tip::Swing,
            Tip::Reel,
            Tip::Release,
            Tip::Compare,
            Tip::Board,
            Tip::Drive,
            Tip::Fly,
            Tip::Leave,
            Tip::Switch,
        ] {
            texts.push(label(tip, weapon));
        }
    }
    for subject in subjects() {
        for level in Level::ALL {
            let mission = Mission::of(subject, level);
            texts.extend([mission.title, mission.hint]);
            texts.extend(mission.steps.iter().map(|step| step.text));
        }
    }
    texts.extend(Level::ALL.map(Level::name_fr));
    for lesson in &LESSONS {
        texts.extend([lesson.title, lesson.fact]);
        texts.extend(lesson.tasks.iter().flat_map(|task| [task.text, task.hint]));
    }
    texts.extend(WeaponCategory::ALL.map(WeaponCategory::name_fr));
    texts.extend(MapSize::ALL.map(MapSize::name_fr));
    texts.extend(TerrainMode::ALL.map(TerrainMode::name_fr));
    texts.extend(AimGuide::ALL.map(AimGuide::name_fr));
    texts.extend(Material::ALL.map(|material| material.props().name_fr));
    texts.extend(sf_game::Season::ALL.map(sf_game::Season::name_fr));
    texts.extend(Headgear::ALL.map(Headgear::name_fr));
    texts.extend(Visor::ALL.map(Visor::name_fr));
    texts.extend(Outfit::ALL.map(Outfit::name_fr));
    texts.extend(Canopy::ALL.map(Canopy::name_fr));
    texts.extend(Team::ALL.map(Team::name));
    assert_translated(texts);
}

#[test]
fn every_menu_table_is_in_the_catalogue() {
    let mut texts: Vec<String> = Vec::new();
    let setup = LocalSetup::default();
    let fields: Vec<SetupField> = SHAPED_FIELDS
        .iter()
        .chain(&RULE_FIELDS)
        .copied()
        .chain([SetupField::Seat(0)])
        .collect();
    for field in fields {
        texts.push(field.label().to_string());
        texts.extend(setup.choices(field).into_iter().map(|choice| choice.label));
    }
    texts.extend(SetupTab::ALL.map(|tab| tab.label().to_string()));
    texts.extend(SETTINGS_TABS.map(|tab| tab.label().to_string()));
    for option in GENERAL_OPTIONS {
        texts.extend([option.label(), option.help()].map(str::to_string));
    }
    for option in options(false) {
        texts.extend([option.label(), option.help()].map(str::to_string));
        texts.push(crate::graphics::GraphicsSettings::default().value_label(option));
    }
    assert!(options(false).contains(&GraphicsOption::Vsync));
    texts.extend(PRESETS.map(|preset| preset.label().to_string()));
    texts.extend(ALL_ACTIONS.map(|action| action.label().to_string()));
    texts.extend(ALL_KEYS.iter().map(|key| key.label().to_string()));
    texts.extend(
        ALL_BUTTONS
            .iter()
            .flat_map(|button| [button.label(), button.short_label()].map(str::to_string)),
    );
    texts.extend(Category::ALL.map(|category| category.name_fr().to_string()));
    texts.extend(
        [
            Hatch::Board,
            Hatch::Leave,
            Hatch::Land,
            Hatch::Waiting,
            Hatch::Quit,
            Hatch::Detonate,
        ]
        .into_iter()
        .flat_map(|hatch| [hatch.label(), hatch.sentence()].map(str::to_string)),
    );
    assert_translated(texts.iter().map(String::as_str).filter(|text| worded(text)));
}

#[test]
fn every_screen_label_is_in_the_catalogue() {
    let mut texts: Vec<&str> = Vec::new();
    texts.extend(menu_items(true, true).into_iter().map(|(_, label)| label));
    for access in [Access::Nothing, Access::Bluetooth] {
        texts.extend(play_items(access).into_iter().map(|(_, label)| label));
        texts.extend(
            online_items(access, true)
                .into_iter()
                .map(|(_, label)| label),
        );
    }
    texts.extend(
        play_items(Access::Internet)
            .into_iter()
            .map(|(_, label)| label),
    );
    texts.extend(
        [
            Defeat::Dead,
            Defeat::Hurt,
            Defeat::Stuck,
            Defeat::Empty,
            Defeat::OutOfTurns,
            Defeat::Wrecked,
        ]
        .map(defeat_text),
    );
    texts.extend(BUTTON_LABELS.iter().copied().filter(|text| worded(text)));
    texts.extend(["Futur 1", "Futur 2"]);
    texts.extend(Level::ALL.map(Level::name_fr));
    texts.extend(VEHICLES.map(vehicle_name));
    texts.extend([VEHICLES_TAB, "Niveau suivant", "1 tour", "{0} tours"]);
    for material in Material::paintable() {
        let (title, fact) = tool_text(Tool::Paint(material));
        texts.extend([title, fact]);
    }
    for tool in [Tool::Erase, Tool::Explode] {
        let (title, fact) = tool_text(tool);
        texts.extend([title, fact]);
    }
    assert_translated(texts);
}

#[test]
fn every_chat_line_is_in_the_catalogue_and_keeps_its_rival() {
    let data = chat_data();
    let lines: Vec<&str> = data
        .quick
        .iter()
        .map(|entry| entry.text.as_str())
        .chain(
            data.pools
                .iter()
                .flat_map(|pool| pool.lines.iter().map(|line| line.text.as_str())),
        )
        .collect();
    assert_translated(lines.iter().copied());
    assert_translated(ChatPool::ALL.map(ChatPool::label));
    set(Lang::En);
    for line in lines {
        assert_eq!(
            tr(line).contains("{rival}"),
            line.contains("{rival}"),
            "{line}"
        );
    }
    set(Lang::Fr);
}

#[test]
fn an_addressed_line_is_read_in_the_current_language() {
    let template = table()
        .texts(ChatPool::Vow)
        .iter()
        .copied()
        .find(|line| line.starts_with("{rival}"))
        .unwrap();
    let spoken = table().addressed(template, Team::Red);
    assert_eq!(table().shown(spoken), spoken);
    set(Lang::En);
    let shown = table().shown(spoken);
    assert_eq!(shown, tr(template).replace("{rival}", "Red"));
    assert_ne!(shown, spoken);
    set(Lang::Fr);
}

#[test]
fn player_errors_are_in_the_catalogue() {
    assert_translated(PLAYER_ERRORS);
}

#[test]
fn every_translation_can_be_drawn() {
    let translations = Lang::ALL
        .into_iter()
        .filter(|&lang| lang.drawable() && lang != Lang::Fr);
    for lang in translations {
        set(lang);
        assert_ne!(tr("Jouer"), "Jouer", "{lang:?}");
        let unknown: BTreeSet<char> = keys()
            .into_iter()
            .flat_map(|key| tr(key).chars())
            .filter(|&letter| !FONT_CHARS.contains(letter))
            .collect();
        assert!(unknown.is_empty(), "{lang:?} {unknown:?}");
    }
    set(Lang::Fr);
}

#[test]
fn no_unused_key() {
    let root = crates_root();
    let mut sources = Vec::new();
    for entry in fs::read_dir(&root).unwrap() {
        let source = entry.unwrap().path().join("src");
        if source.is_dir() {
            files_under(&source, "rs", &mut sources);
        }
    }
    files_under(
        &root.join("..").join("mobile/android/app/src/main"),
        "kt",
        &mut sources,
    );
    let mut used = BTreeSet::new();
    for path in sources {
        let source = fs::read_to_string(&path).unwrap();
        if path.ends_with("suite/translations.rs") {
            continue;
        }
        used.extend(literals(&source).into_iter().map(|literal| literal.text));
    }
    let data = chat_data();
    used.extend(data.quick.iter().map(|entry| entry.text.clone()));
    used.extend(
        data.pools
            .iter()
            .flat_map(|pool| pool.lines.iter().map(|line| line.text.clone())),
    );
    let unused: Vec<&str> = keys()
        .into_iter()
        .filter(|key| !used.contains(*key))
        .collect();
    assert!(unused.is_empty(), "{unused:#?}");
}
