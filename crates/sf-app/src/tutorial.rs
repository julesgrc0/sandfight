use crate::hud::menu_weapon;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use sf_assets::Icon;
use sf_assets::Team;
use sf_assets::skin::{Canopy, Headgear, Outfit, Skin, Visor};
use sf_game::tutorial::{
    Defeat, Goal, Lesson, Level, MAX_STARS, Outcome, Par, Role, Signal, Step, Subject,
};
use sf_game::{VehicleKind, WeaponKind};
use sf_lang::{fill, tr};
use sf_sim::Material;

const STAR_SECONDS: f32 = 0.2;
pub const VEHICLES_TAB: &str = "Véhicules";
pub const ELEMENTS_TAB: &str = "Bac à sable";
pub const MISSIONS: usize = WeaponKind::COUNT;
pub const VEHICLES: [VehicleKind; 4] = [
    VehicleKind::Tank,
    VehicleKind::Helicopter,
    VehicleKind::Borer,
    VehicleKind::Submarine,
];

const TARGET_SKIN: Skin = Skin {
    color: Team::Red,
    headgear: Headgear::Casque,
    visor: Visor::Rubis,
    outfit: Outfit::Acier,
    canopy: Canopy::Classique,
};

const GUIDE_SKIN: Skin = Skin {
    color: Team::Green,
    headgear: Headgear::Chantier,
    visor: Visor::Lunettes,
    outfit: Outfit::Neige,
    canopy: Canopy::Classique,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredProgress")]
pub struct TutorialProgress {
    stars: Vec<(Subject, Level, u8)>,
    elements: Vec<Material>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StoredProgress {
    #[serde(deserialize_with = "known")]
    weapons: Vec<WeaponKind>,
    #[serde(deserialize_with = "known")]
    levels: Vec<(Subject, Level)>,
    #[serde(deserialize_with = "known")]
    stars: Vec<(Subject, Level, i64)>,
    #[serde(deserialize_with = "known")]
    elements: Vec<Material>,
}

impl From<StoredProgress> for TutorialProgress {
    fn from(stored: StoredProgress) -> TutorialProgress {
        let mut progress = TutorialProgress {
            stars: Vec::new(),
            elements: stored.elements,
        };
        let weapons = stored.weapons.into_iter();
        let easy = weapons.map(|weapon| (Subject::Weapon(weapon), Level::Easy));
        for (subject, level) in easy.chain(stored.levels) {
            progress.finish(subject, level, 1);
        }
        for (subject, level, stars) in stored.stars {
            let stars = stars.clamp(1, i64::from(MAX_STARS)) as u8;
            progress.finish(subject, level, stars);
        }
        progress
    }
}

fn known<'de, T: DeserializeOwned, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let names = value.as_array().cloned().unwrap_or_default();
    Ok(names
        .into_iter()
        .filter_map(|name| serde_json::from_value(name).ok())
        .collect())
}

pub fn lessons() -> usize {
    Material::paintable().count()
}

pub fn missions() -> impl DoubleEndedIterator<Item = WeaponKind> {
    (0..MISSIONS).filter_map(menu_weapon)
}

pub fn subjects() -> impl Iterator<Item = Subject> {
    missions()
        .map(Subject::Weapon)
        .chain(VEHICLES.into_iter().map(Subject::Vehicle))
}

pub fn level_total() -> usize {
    subjects().count() * Level::ALL.len()
}

pub fn vehicle_name(kind: VehicleKind) -> &'static str {
    match kind {
        VehicleKind::Tank => "Char",
        VehicleKind::Helicopter => "Hélicoptère",
        VehicleKind::Borer => "Foreuse",
        VehicleKind::Submarine => "Sous-marin",
    }
}

pub fn turns_text(turns: u8) -> String {
    match turns {
        1 => tr("1 tour").to_string(),
        _ => fill(tr("{0} tours"), &[&turns]),
    }
}

pub fn mission_status(level: Level, ammo: Option<u8>, turns: Option<u8>) -> String {
    let name = tr(level.name_fr());
    match mission_limit(ammo, turns) {
        Some(limit) => format!("{name} - {limit}"),
        None => name.to_string(),
    }
}

pub fn short_status(level: Level, ammo: Option<u8>, turns: Option<u8>) -> String {
    mission_limit(ammo, turns).unwrap_or_else(|| tr(level.name_fr()).to_string())
}

fn mission_limit(ammo: Option<u8>, turns: Option<u8>) -> Option<String> {
    match (turns, ammo) {
        (Some(turns), _) => Some(turns_text(turns)),
        (None, Some(ammo)) => Some(fill(tr("Munitions : {0}"), &[&ammo])),
        (None, None) => None,
    }
}

impl TutorialProgress {
    pub fn finish(&mut self, subject: Subject, level: Level, stars: u8) {
        let stars = stars.min(MAX_STARS);
        let known = self
            .stars
            .iter_mut()
            .find(|entry| (entry.0, entry.1) == (subject, level));
        match known {
            Some(entry) => entry.2 = entry.2.max(stars),
            None if stars > 0 => self.stars.push((subject, level, stars)),
            None => {}
        }
    }

    pub fn stars(&self, subject: Subject, level: Level) -> u8 {
        self.stars
            .iter()
            .find(|entry| (entry.0, entry.1) == (subject, level))
            .map_or(0, |entry| entry.2)
    }

    pub fn is_done(&self, subject: Subject, level: Level) -> bool {
        self.stars(subject, level) > 0
    }

    pub fn is_open(&self, subject: Subject, level: Level) -> bool {
        let before = Level::ALL[..level as usize].last();
        before.is_none_or(|&before| self.is_done(subject, before))
    }

    fn awaits(&self, subject: Subject, level: Level) -> bool {
        self.is_open(subject, level) && !self.is_done(subject, level)
    }

    pub fn done_levels(&self, subject: Subject) -> usize {
        Level::ALL
            .into_iter()
            .filter(|level| self.is_done(subject, *level))
            .count()
    }

    fn levels_among(&self, subjects: impl Iterator<Item = Subject>) -> usize {
        subjects.map(|subject| self.done_levels(subject)).sum()
    }

    pub fn levels_done(&self) -> usize {
        self.levels_among(subjects())
    }

    pub fn star_count(&self) -> (usize, usize) {
        let earned: usize = subjects()
            .flat_map(|subject| Level::ALL.map(|level| usize::from(self.stars(subject, level))))
            .sum();
        (
            earned + self.lessons_done(),
            level_total() * usize::from(MAX_STARS) + lessons(),
        )
    }

    pub fn suggested(&self) -> Option<(Subject, Level)> {
        Level::ALL
            .into_iter()
            .flat_map(|level| subjects().map(move |subject| (subject, level)))
            .find(|&(subject, level)| self.awaits(subject, level))
    }

    pub fn next_level(&self, subject: Subject, level: Level) -> Option<Level> {
        Level::ALL
            .get(level as usize + 1)
            .copied()
            .filter(|&next| self.awaits(subject, next))
    }

    pub fn finish_lesson(&mut self, element: Material) {
        if !self.is_learned(element) {
            self.elements.push(element);
        }
    }

    pub fn is_learned(&self, element: Material) -> bool {
        self.elements.contains(&element)
    }

    pub fn lessons_done(&self) -> usize {
        Material::paintable()
            .filter(|element| self.is_learned(*element))
            .count()
    }

    pub fn next_lesson_after(&self, element: Material) -> Material {
        let page: Vec<Material> = Material::paintable().collect();
        let slot = page.iter().position(|other| *other == element).unwrap_or(0);
        let mut following = page.iter().cycle().skip(slot + 1).take(page.len() - 1);
        following
            .find(|other| !self.is_learned(**other))
            .copied()
            .unwrap_or(page[(slot + 1) % page.len()])
    }

    pub fn next_after(&self, subject: Subject, level: Level) -> Option<(Subject, Level)> {
        if let Some(next) = self.next_level(subject, level) {
            return Some((subject, next));
        }
        let page: Vec<Subject> = subjects().collect();
        let slot = page.iter().position(|other| *other == subject).unwrap_or(0);
        page.iter()
            .cycle()
            .skip(slot + 1)
            .take(page.len())
            .flat_map(|&other| Level::ALL.map(|level| (other, level)))
            .find(|&next| next != (subject, level) && self.awaits(next.0, next.1))
    }
}

pub fn cast_skin(role: Role) -> Skin {
    match role {
        Role::Target | Role::Walker { .. } | Role::Gunner(_) => TARGET_SKIN,
        Role::Guide => GUIDE_SKIN,
    }
}

pub fn goal_icon(step: &Step) -> Icon {
    match step.goal {
        Goal::Destroy => Icon::Target,
        Goal::Outlast => Icon::Target,
        Goal::Reach(_) | Goal::See(Signal::Boarded | Signal::Landed, _) => Icon::Flag,
        Goal::See(_, None) => Icon::Target,
        Goal::AtLeast(..) | Goal::See(_, Some(_)) => Icon::Crosshair,
    }
}

pub fn defeat_text(defeat: Defeat) -> &'static str {
    match defeat {
        Defeat::Dead => "Vous n'avez pas survécu",
        Defeat::Hurt => "Vous avez été blessé",
        Defeat::Stuck => "Objectif hors d'atteinte",
        Defeat::Empty => "Plus de munitions",
        Defeat::OutOfTurns => "Plus de tours",
        Defeat::Wrecked => "Véhicule détruit",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emblem {
    Weapon(WeaponKind),
    Vehicle(VehicleKind),
    Element(Material),
    Tool(Icon),
}

impl From<Subject> for Emblem {
    fn from(subject: Subject) -> Emblem {
        match subject {
            Subject::Weapon(weapon) => Emblem::Weapon(weapon),
            Subject::Vehicle(vehicle) => Emblem::Vehicle(vehicle),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndAction {
    Next,
    NextLevel,
    Replay,
    Experiment,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndButton {
    pub action: EndAction,
    pub label: &'static str,
    pub icon: Icon,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndContent {
    pub won: bool,
    pub title: &'static str,
    pub name: &'static str,
    pub note: String,
    pub primary: EndButton,
    pub others: Vec<EndButton>,
    pub stars: Option<u8>,
    pub hint: Option<&'static str>,
}

const DEFEATS_BEFORE_HINT: u32 = 2;

#[derive(Debug, Default)]
pub struct DefeatStreak {
    level: Option<(Subject, Level)>,
    count: u32,
}

impl DefeatStreak {
    pub fn enter(&mut self, subject: Subject, level: Level) {
        if self.level != Some((subject, level)) {
            self.level = Some((subject, level));
            self.count = 0;
        }
    }

    pub fn judge(&mut self, subject: Subject, level: Level, won: bool) {
        self.enter(subject, level);
        self.count = if won { 0 } else { self.count.saturating_add(1) };
    }

    pub fn offers_hint(&self) -> bool {
        self.count >= DEFEATS_BEFORE_HINT
    }
}

const fn button(action: EndAction, label: &'static str, icon: Icon) -> EndButton {
    EndButton {
        action,
        label,
        icon,
    }
}

const REPLAY: EndButton = button(EndAction::Replay, "Rejouer", Icon::Refresh);
const MISSION_LIST: EndButton = button(EndAction::List, "Missions", Icon::GraduationCap);
const SKIP: EndButton = button(EndAction::Next, "Suivante", Icon::ChevronRight);
const EXPERIMENT: EndButton = button(EndAction::Experiment, "Expérimenter", Icon::Paintbrush);
const LESSON_LIST: EndButton = button(EndAction::List, "Leçons", Icon::GraduationCap);

fn translated(button: EndButton) -> EndButton {
    EndButton {
        label: tr(button.label),
        ..button
    }
}

pub fn lesson_end_content(done: usize, element: Material) -> EndContent {
    let name = tr(element.props().name_fr);
    let note = Lesson::of(element)
        .map_or("", |lesson| tr(lesson.fact))
        .to_string();
    if done < lessons() {
        EndContent {
            won: true,
            title: tr("Leçon réussie"),
            name,
            note,
            primary: button(EndAction::Next, tr("Leçon suivante"), Icon::ChevronRight),
            others: vec![translated(EXPERIMENT), translated(LESSON_LIST)],
            stars: None,
            hint: None,
        }
    } else {
        EndContent {
            won: true,
            title: tr("Leçons terminées"),
            name,
            note,
            primary: translated(EXPERIMENT),
            others: vec![translated(SKIP), translated(LESSON_LIST)],
            stars: None,
            hint: None,
        }
    }
}

pub fn limit_text(par: Par, stars: u8) -> Option<String> {
    let (limit, shots) = match (par, stars) {
        (Par::Shots { three, .. }, 3) => (u16::from(three), true),
        (Par::Shots { two, .. }, 2) => (u16::from(two), true),
        (Par::Seconds { three, .. }, 3) => (three, false),
        (Par::Seconds { two, .. }, 2) => (two, false),
        _ => return None,
    };
    Some(match (shots, limit) {
        (true, 1) => fill(tr("{0} étoiles : en 1 tir"), &[&stars]),
        (true, _) => fill(tr("{0} étoiles : en {1} tirs"), &[&stars, &limit]),
        (false, _) => fill(tr("{0} étoiles : en {1} s"), &[&stars, &limit]),
    })
}

pub fn short_limit_text(par: Par, stars: u8) -> Option<String> {
    let text = match (par, stars) {
        (Par::Shots { three, .. }, 3) => shots_text(u16::from(three)),
        (Par::Shots { two, .. }, 2) => shots_text(u16::from(two)),
        (Par::Seconds { three, .. }, 3) => fill(tr("{0} s"), &[&three]),
        (Par::Seconds { two, .. }, 2) => fill(tr("{0} s"), &[&two]),
        _ => return None,
    };
    Some(text)
}

fn shots_text(shots: u16) -> String {
    match shots {
        1 => tr("1 tir").to_string(),
        _ => fill(tr("{0} tirs"), &[&shots]),
    }
}

pub fn lit_stars(earned: u8, seconds: f32, animated: bool) -> u8 {
    if animated {
        earned.min((seconds / STAR_SECONDS) as u8)
    } else {
        earned
    }
}

pub fn end_content(
    outcome: Outcome,
    done: usize,
    next_level: bool,
    name: &'static str,
    stars: u8,
    par: Par,
) -> EndContent {
    let name = tr(name);
    let total = level_total();
    let note = limit_text(par, stars + 1).unwrap_or_else(|| tr("Trois étoiles !").to_string());
    let won = |title, primary, others| EndContent {
        won: true,
        title,
        name,
        note: note.clone(),
        primary,
        others,
        stars: Some(stars),
        hint: None,
    };
    let listed = vec![translated(REPLAY), translated(MISSION_LIST)];
    match outcome {
        Outcome::Won if done < total && next_level => won(
            tr("Mission réussie"),
            button(
                EndAction::NextLevel,
                tr("Niveau suivant"),
                Icon::ChevronRight,
            ),
            listed,
        ),
        Outcome::Won if done < total => won(
            tr("Mission réussie"),
            button(EndAction::Next, tr("Mission suivante"), Icon::ChevronRight),
            listed,
        ),
        Outcome::Won => won(
            tr("Tutoriel terminé"),
            translated(MISSION_LIST),
            vec![translated(REPLAY)],
        ),
        Outcome::Lost(defeat) => EndContent {
            won: false,
            title: tr("Mission ratée"),
            name,
            note: tr(defeat_text(defeat)).to_string(),
            primary: button(EndAction::Replay, tr("Réessayer"), Icon::Refresh),
            others: vec![translated(MISSION_LIST)],
            stars: Some(0),
            hint: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_offers_its_hint_from_the_second_defeat_in_a_row() {
        let rocket = Subject::Weapon(sf_game::WeaponKind::Rocket);
        let grenade = Subject::Weapon(sf_game::WeaponKind::Grenade);
        let mut streak = DefeatStreak::default();
        streak.judge(rocket, Level::Easy, false);
        assert!(!streak.offers_hint());
        streak.enter(rocket, Level::Easy);
        streak.judge(rocket, Level::Easy, false);
        assert!(streak.offers_hint());
        streak.judge(rocket, Level::Easy, true);
        streak.judge(rocket, Level::Easy, false);
        assert!(!streak.offers_hint());
        streak.enter(grenade, Level::Easy);
        streak.enter(rocket, Level::Easy);
        streak.judge(rocket, Level::Easy, false);
        assert!(!streak.offers_hint());
        streak.judge(rocket, Level::Medium, false);
        assert!(!streak.offers_hint());
    }

    #[test]
    fn lessons_are_counted_suggested_and_chained() {
        use sf_sim::Material::{Acid, Dirt, Rock, Sand};
        let mut progress = TutorialProgress::default();
        assert_eq!(progress.lessons_done(), 0);
        assert_eq!(progress.next_lesson_after(Rock), Dirt);
        progress.finish_lesson(Dirt);
        progress.finish_lesson(Dirt);
        assert!(progress.is_learned(Dirt));
        assert_eq!(progress.lessons_done(), 1);
        assert_eq!(progress.next_lesson_after(Rock), Sand);
        assert_eq!(progress.next_lesson_after(Acid), Rock);
        for element in sf_sim::Material::paintable() {
            progress.finish_lesson(element);
        }
        assert_eq!(progress.next_lesson_after(Acid), Rock);
        assert_eq!(progress.next_lesson_after(Rock), Dirt);
    }

    #[test]
    fn saved_settings_without_lessons_are_still_read() {
        use sf_sim::Material;
        let read = |text: &str| serde_json::from_str::<TutorialProgress>(text).unwrap();
        let old = read(r#"{"weapons":["Rocket"]}"#);
        assert_eq!(old.levels_done(), 1);
        assert_eq!(old.lessons_done(), 0);
        let saved = read(r#"{"elements":["Sand","Plasma",4,"Fire"]}"#);
        assert!(saved.is_learned(Material::Sand));
        assert_eq!(saved.lessons_done(), 1);
        assert_eq!(read(r#"{"elements":3}"#).lessons_done(), 0);
        let written = serde_json::to_string(&saved).unwrap();
        assert_eq!(read(&written), saved);
    }

    #[test]
    fn every_weapon_is_on_the_page_once() {
        let listed: Vec<WeaponKind> = missions().collect();
        assert_eq!(listed.len(), WeaponKind::COUNT);
        for weapon in WeaponKind::ALL {
            assert_eq!(listed.iter().filter(|kind| **kind == weapon).count(), 1);
        }
    }

    fn weapon(kind: WeaponKind) -> Subject {
        Subject::Weapon(kind)
    }

    #[test]
    fn stars_are_counted_over_the_whole_page() {
        let mut progress = TutorialProgress::default();
        assert_eq!(progress.star_count(), (0, 370));
        progress.finish(weapon(WeaponKind::Rocket), Level::Easy, 3);
        progress.finish(weapon(WeaponKind::Rocket), Level::Medium, 1);
        progress.finish(Subject::Vehicle(VehicleKind::Tank), Level::Easy, 2);
        progress.finish_lesson(Material::Sand);
        assert_eq!(progress.star_count(), (7, 370));
    }

    #[test]
    fn the_best_number_of_stars_is_kept() {
        let mut progress = TutorialProgress::default();
        let rocket = weapon(WeaponKind::Rocket);
        assert_eq!(progress.stars(rocket, Level::Easy), 0);
        progress.finish(rocket, Level::Easy, 2);
        progress.finish(rocket, Level::Easy, 1);
        assert_eq!(progress.stars(rocket, Level::Easy), 2);
        progress.finish(rocket, Level::Easy, 9);
        assert_eq!(progress.stars(rocket, Level::Easy), 3);
        progress.finish(rocket, Level::Medium, 0);
        assert_eq!(progress.stars(rocket, Level::Medium), 0);
        assert_eq!(progress.levels_done(), 1);
    }

    #[test]
    fn a_star_opens_the_next_level_of_the_same_subject() {
        let mut progress = TutorialProgress::default();
        let rocket = weapon(WeaponKind::Rocket);
        let open =
            |progress: &TutorialProgress| Level::ALL.map(|level| progress.is_open(rocket, level));
        assert_eq!(open(&progress), [true, false, false]);
        progress.finish(rocket, Level::Easy, 1);
        assert_eq!(open(&progress), [true, true, false]);
        progress.finish(rocket, Level::Medium, 1);
        assert_eq!(open(&progress), [true, true, true]);
        assert!(!progress.is_open(weapon(WeaponKind::Mine), Level::Medium));
    }

    #[test]
    fn the_mission_status_names_the_level_and_the_limited_ammo() {
        assert_eq!(mission_status(Level::Easy, None, None), "Facile");
        assert_eq!(
            mission_status(Level::Hard, Some(2), None),
            "Difficile - Munitions : 2"
        );
        assert_eq!(
            mission_status(Level::Hard, None, Some(3)),
            "Difficile - 3 tours"
        );
        assert_eq!(
            mission_status(Level::Hard, None, Some(1)),
            "Difficile - 1 tour"
        );
    }

    #[test]
    fn both_old_formats_give_one_star_and_lose_nothing() {
        let read = |text: &str| serde_json::from_str::<TutorialProgress>(text).unwrap();
        let progress = read(
            r#"{"weapons":["Rocket"],"elements":["Sand"],"levels":[[{"Weapon":"Rocket"},"Easy"],[{"Weapon":"Laser"},"Easy"],[{"Vehicle":"Tank"},"Hard"],7]}"#,
        );
        assert_eq!(progress.stars(weapon(WeaponKind::Rocket), Level::Easy), 1);
        assert_eq!(
            progress.stars(Subject::Vehicle(VehicleKind::Tank), Level::Hard),
            1
        );
        assert_eq!(progress.levels_done(), 2);
        assert_eq!(progress.lessons_done(), 1);
        let written = serde_json::to_string(&progress).unwrap();
        assert!(!written.contains("weapons") && !written.contains("levels"));
        assert_eq!(read(&written), progress);
    }

    #[test]
    fn saved_stars_are_brought_back_between_one_and_three() {
        let read = |text: &str| serde_json::from_str::<TutorialProgress>(text).unwrap();
        let progress = read(
            r#"{"stars":[[{"Weapon":"Rocket"},"Easy",0],[{"Weapon":"Mine"},"Easy",40],[{"Weapon":"Laser"},"Easy",2],[{"Weapon":"Bat"},"Easy","x"],[{"Weapon":"Fist"},"Easy",2]]}"#,
        );
        assert_eq!(progress.stars(weapon(WeaponKind::Rocket), Level::Easy), 1);
        assert_eq!(progress.stars(weapon(WeaponKind::Mine), Level::Easy), 3);
        assert_eq!(progress.stars(weapon(WeaponKind::Fist), Level::Easy), 2);
        assert_eq!(progress.levels_done(), 3);
    }

    #[test]
    fn every_easy_mission_is_suggested_before_any_medium_one() {
        let mut progress = TutorialProgress::default();
        let page: Vec<Subject> = subjects().collect();
        assert_eq!(page.len(), MISSIONS + 4);
        assert_eq!(progress.suggested(), Some((page[0], Level::Easy)));
        for subject in &page[..3] {
            progress.finish(*subject, Level::Easy, 1);
        }
        assert_eq!(progress.suggested(), Some((page[3], Level::Easy)));
        for level in Level::ALL {
            for subject in &page {
                progress.finish(*subject, level, 1);
            }
            let next = Level::ALL.get(level as usize + 1);
            assert_eq!(progress.suggested(), next.map(|&level| (page[0], level)));
        }
    }

    #[test]
    fn a_won_level_leads_to_the_next_level_of_its_subject() {
        let mut progress = TutorialProgress::default();
        let page: Vec<Subject> = subjects().collect();
        progress.finish(page[0], Level::Easy, 1);
        assert_eq!(
            progress.next_after(page[0], Level::Easy),
            Some((page[0], Level::Medium))
        );
        progress.finish(page[0], Level::Medium, 1);
        assert_eq!(
            progress.next_after(page[0], Level::Easy),
            Some((page[1], Level::Easy))
        );
    }

    #[test]
    fn the_following_subjects_are_tried_in_page_order_and_wrap() {
        let mut progress = TutorialProgress::default();
        let page: Vec<Subject> = subjects().collect();
        let last = page.len() - 1;
        assert_eq!(
            progress.next_after(page[0], Level::Easy),
            Some((page[1], Level::Easy))
        );
        assert_eq!(
            progress.next_after(page[0], Level::Hard),
            Some((page[1], Level::Easy))
        );
        progress.finish(page[1], Level::Easy, 3);
        assert_eq!(
            progress.next_after(page[0], Level::Easy),
            Some((page[1], Level::Medium))
        );
        assert_eq!(
            progress.next_after(page[last], Level::Easy),
            Some((page[0], Level::Easy))
        );
    }

    #[test]
    fn nothing_follows_once_every_level_has_a_star() {
        let mut progress = TutorialProgress::default();
        let page: Vec<Subject> = subjects().collect();
        for level in Level::ALL {
            for subject in &page {
                progress.finish(*subject, level, 1);
            }
        }
        assert_eq!(progress.suggested(), None);
        assert_eq!(progress.next_after(page[4], Level::Easy), None);
        let mut one_left = TutorialProgress::default();
        for level in Level::ALL {
            for subject in &page {
                if (*subject, level) != (page[2], Level::Hard) {
                    one_left.finish(*subject, level, 1);
                }
            }
        }
        assert_eq!(
            one_left.next_after(page[4], Level::Easy),
            Some((page[2], Level::Hard))
        );
        assert_eq!(
            one_left.next_after(page[2], Level::Medium),
            Some((page[2], Level::Hard))
        );
    }

    #[test]
    fn each_role_wears_its_own_skin() {
        assert_eq!(
            cast_skin(Role::Target),
            cast_skin(Role::Walker { ticks: 30 })
        );
        assert_ne!(cast_skin(Role::Target), cast_skin(Role::Guide));
    }

    const TWO_SHOTS: Par = Par::Shots { three: 2, two: 3 };

    #[test]
    fn the_end_card_names_the_limit_of_the_next_star() {
        let note = |stars, par| {
            let content = end_content(Outcome::Won, 7, true, "Tir en cloche", stars, par);
            assert_eq!(content.stars, Some(stars));
            content.note
        };
        assert_eq!(note(1, TWO_SHOTS), "2 étoiles : en 3 tirs");
        assert_eq!(note(2, TWO_SHOTS), "3 étoiles : en 2 tirs");
        assert_eq!(note(3, TWO_SHOTS), "Trois étoiles !");
        let timed = Par::Seconds { three: 20, two: 40 };
        assert_eq!(note(2, timed), "3 étoiles : en 20 s");
        assert_eq!(note(1, timed), "2 étoiles : en 40 s");
        let single = Par::Shots { three: 1, two: 2 };
        assert_eq!(note(2, single), "3 étoiles : en 1 tir");
    }

    #[test]
    fn the_stars_of_the_end_card_light_up_one_after_another() {
        let lit = |seconds| lit_stars(2, seconds, true);
        assert_eq!([lit(0.0), lit(0.25), lit(0.45), lit(9.0)], [0, 1, 2, 2]);
        assert_eq!(lit_stars(3, 0.0, false), 3);
    }

    #[test]
    fn the_end_card_offers_what_the_outcome_calls_for() {
        let card =
            |outcome, done, next| end_content(outcome, done, next, "Tir en cloche", 3, TWO_SHOTS);
        let level = card(Outcome::Won, 7, true);
        assert_eq!(level.primary.label, "Niveau suivant");
        assert_eq!(
            actions(&level),
            [EndAction::NextLevel, EndAction::Replay, EndAction::List]
        );
        let subject = card(Outcome::Won, 7, false);
        assert_eq!(subject.primary.label, "Mission suivante");
        assert_eq!(
            actions(&subject),
            [EndAction::Next, EndAction::Replay, EndAction::List]
        );
        let all = card(Outcome::Won, level_total(), false);
        assert_eq!(all.title, "Tutoriel terminé");
        assert_eq!(actions(&all), [EndAction::List, EndAction::Replay]);
        let lost = card(Outcome::Lost(Defeat::Hurt), 7, true);
        assert!(!lost.won);
        assert_eq!(lost.stars, Some(0));
        assert_eq!(lost.note, "Vous avez été blessé");
        assert_eq!(lost.primary.label, "Réessayer");
        assert_eq!(actions(&lost), [EndAction::Replay, EndAction::List]);
    }

    fn actions(content: &EndContent) -> Vec<EndAction> {
        std::iter::once(&content.primary)
            .chain(&content.others)
            .map(|button| button.action)
            .collect()
    }

    #[test]
    fn the_lesson_card_offers_the_next_one_until_all_are_done() {
        let some = lesson_end_content(3, Material::Sand);
        assert_eq!((some.title, some.name), ("Leçon réussie", "Sable"));
        assert_eq!(some.note, "Il coule et forme des talus");
        assert_eq!(
            actions(&some),
            [EndAction::Next, EndAction::Experiment, EndAction::List]
        );
        let all = lesson_end_content(lessons(), Material::Acid);
        assert_eq!(all.title, "Leçons terminées");
        assert_eq!(
            actions(&all),
            [EndAction::Experiment, EndAction::Next, EndAction::List]
        );
    }

    #[test]
    fn unknown_weapons_in_a_saved_file_are_dropped() {
        let read = |text: &str| serde_json::from_str::<TutorialProgress>(text).unwrap();
        let progress = read(r#"{"weapons":["Rocket","Laser",3,"Mine"]}"#);
        assert_eq!(progress.stars(weapon(WeaponKind::Rocket), Level::Easy), 1);
        assert_eq!(progress.stars(weapon(WeaponKind::Mine), Level::Easy), 1);
        assert_eq!(progress.levels_done(), 2);
        assert_eq!(read(r#"{"weapons":7}"#), TutorialProgress::default());
        assert_eq!(read("{}"), TutorialProgress::default());
        let written = serde_json::to_string(&progress).unwrap();
        assert_eq!(read(&written), progress);
    }
}
