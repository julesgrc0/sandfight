use crate::hud::menu_weapon;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use sf_assets::Icon;
use sf_assets::Team;
use sf_assets::skin::{Canopy, Headgear, Outfit, Skin, Visor};
use sf_game::tutorial::{Defeat, Goal, Lesson, Level, Outcome, Role, Step, Subject};
use sf_game::{VehicleKind, WeaponCategory, WeaponKind};
use sf_lang::{fill, tr};
use sf_sim::Material;

pub const MISSIONS: usize = WeaponKind::COUNT;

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
    levels: Vec<(Subject, Level)>,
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
    elements: Vec<Material>,
}

impl From<StoredProgress> for TutorialProgress {
    fn from(stored: StoredProgress) -> TutorialProgress {
        let mut progress = TutorialProgress {
            levels: stored.levels,
            elements: stored.elements,
        };
        for weapon in stored.weapons {
            progress.finish(Subject::Weapon(weapon), Level::Easy);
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
    let vehicles = [VehicleKind::Tank, VehicleKind::Helicopter];
    missions()
        .map(Subject::Weapon)
        .chain(vehicles.into_iter().map(Subject::Vehicle))
}

impl TutorialProgress {
    pub fn finish(&mut self, subject: Subject, level: Level) {
        if !self.is_done(subject, level) {
            self.levels.push((subject, level));
        }
    }

    pub fn is_done(&self, subject: Subject, level: Level) -> bool {
        self.levels.contains(&(subject, level))
    }

    pub fn done_levels(&self, subject: Subject) -> usize {
        Level::ALL
            .into_iter()
            .filter(|level| self.is_done(subject, *level))
            .count()
    }

    pub fn is_started(&self, weapon: WeaponKind) -> bool {
        self.is_done(Subject::Weapon(weapon), Level::Easy)
    }

    pub fn done(&self) -> usize {
        missions().filter(|weapon| self.is_started(*weapon)).count()
    }

    pub fn done_in(&self, category: WeaponCategory) -> usize {
        category
            .weapons()
            .iter()
            .filter(|weapon| self.is_started(**weapon))
            .count()
    }

    pub fn suggested(&self) -> Option<(Subject, Level)> {
        Level::ALL
            .into_iter()
            .flat_map(|level| subjects().map(move |subject| (subject, level)))
            .find(|&(subject, level)| !self.is_done(subject, level))
    }

    pub fn suggested_weapon(&self) -> Option<WeaponKind> {
        match self.suggested() {
            Some((Subject::Weapon(weapon), _)) => Some(weapon),
            _ => None,
        }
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

    pub fn suggested_lesson(&self) -> Option<Material> {
        Material::paintable().find(|element| !self.is_learned(*element))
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

    pub fn next_after(&self, subject: Subject, level: Level) -> (Subject, Level) {
        let page: Vec<Subject> = subjects().collect();
        let slot = page.iter().position(|other| *other == subject).unwrap_or(0);
        Level::ALL
            .into_iter()
            .cycle()
            .skip(level as usize)
            .take(Level::ALL.len())
            .flat_map(|tried| {
                let around = page.iter().cycle().skip(slot + 1).take(page.len());
                around.map(move |&other| (other, tried))
            })
            .find(|&next| next != (subject, level) && !self.is_done(next.0, next.1))
            .unwrap_or((page[(slot + 1) % page.len()], level))
    }
}

pub fn cast_skin(role: Role) -> Skin {
    match role {
        Role::Target | Role::Walker { .. } => TARGET_SKIN,
        Role::Guide => GUIDE_SKIN,
    }
}

pub fn goal_icon(step: &Step) -> Icon {
    match step.goal {
        Goal::Destroy | Goal::See(_, None) => Icon::Target,
        Goal::Reach(_) => Icon::Flag,
        Goal::AtLeast(..) | Goal::See(_, Some(_)) => Icon::Crosshair,
    }
}

pub fn defeat_text(defeat: Defeat) -> &'static str {
    match defeat {
        Defeat::Dead => "Vous n'avez pas survécu",
        Defeat::Hurt => "Vous avez été blessé",
        Defeat::Stuck => "Objectif hors d'atteinte",
        Defeat::Empty => "Plus de munitions",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emblem {
    Weapon(WeaponKind),
    Element(Material),
    Tool(Icon),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndAction {
    Next,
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
    pub others: [EndButton; 2],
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
            others: [translated(EXPERIMENT), translated(LESSON_LIST)],
        }
    } else {
        EndContent {
            won: true,
            title: tr("Leçons terminées"),
            name,
            note,
            primary: translated(EXPERIMENT),
            others: [translated(SKIP), translated(LESSON_LIST)],
        }
    }
}

pub fn end_content(outcome: Outcome, done: usize, name: &'static str) -> EndContent {
    let name = tr(name);
    let count = fill(tr("{0} / {1} missions"), &[&done, &MISSIONS]);
    match outcome {
        Outcome::Won if done < MISSIONS => EndContent {
            won: true,
            title: tr("Mission réussie"),
            name,
            note: count,
            primary: button(EndAction::Next, tr("Mission suivante"), Icon::ChevronRight),
            others: [translated(REPLAY), translated(MISSION_LIST)],
        },
        Outcome::Won => EndContent {
            won: true,
            title: tr("Tutoriel terminé"),
            name,
            note: count,
            primary: translated(MISSION_LIST),
            others: [translated(REPLAY), translated(SKIP)],
        },
        Outcome::Lost(defeat) => EndContent {
            won: false,
            title: tr("Mission ratée"),
            name,
            note: tr(defeat_text(defeat)).to_string(),
            primary: button(EndAction::Replay, tr("Réessayer"), Icon::Refresh),
            others: [translated(SKIP), translated(MISSION_LIST)],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lessons_are_counted_suggested_and_chained() {
        use sf_sim::Material::{Acid, Dirt, Rock, Sand};
        let mut progress = TutorialProgress::default();
        assert_eq!(progress.lessons_done(), 0);
        assert_eq!(progress.suggested_lesson(), Some(Rock));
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
        assert_eq!(progress.suggested_lesson(), None);
        assert_eq!(progress.next_lesson_after(Acid), Rock);
        assert_eq!(progress.next_lesson_after(Rock), Dirt);
    }

    #[test]
    fn saved_settings_without_lessons_are_still_read() {
        use sf_sim::Material;
        let read = |text: &str| serde_json::from_str::<TutorialProgress>(text).unwrap();
        let old = read(r#"{"weapons":["Rocket"]}"#);
        assert_eq!(old.done(), 1);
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
    fn a_finished_mission_counts_once() {
        let mut progress = TutorialProgress::default();
        assert_eq!(progress.done(), 0);
        let rocket = weapon(WeaponKind::Rocket);
        progress.finish(rocket, Level::Easy);
        progress.finish(rocket, Level::Easy);
        assert!(progress.is_done(rocket, Level::Easy));
        assert!(!progress.is_done(rocket, Level::Medium));
        progress.finish(rocket, Level::Hard);
        assert_eq!(progress.done_levels(rocket), 2);
        assert_eq!(progress.done(), 1);
        assert_eq!(progress.done_in(WeaponCategory::Shots), 1);
        assert_eq!(progress.done_in(WeaponCategory::Tools), 0);
    }

    #[test]
    fn old_weapons_become_easy_and_levels_survive_unknown_entries() {
        let read = |text: &str| serde_json::from_str::<TutorialProgress>(text).unwrap();
        let progress = read(
            r#"{"weapons":["Rocket"],"elements":["Sand"],"levels":[[{"Weapon":"Rocket"},"Easy"],[{"Weapon":"Laser"},"Easy"],[{"Vehicle":"Tank"},"Hard"],7]}"#,
        );
        assert_eq!(progress.done_levels(weapon(WeaponKind::Rocket)), 1);
        assert!(progress.is_done(Subject::Vehicle(VehicleKind::Tank), Level::Hard));
        assert_eq!(progress.lessons_done(), 1);
        let written = serde_json::to_string(&progress).unwrap();
        assert!(!written.contains("weapons"));
        assert_eq!(read(&written), progress);
    }

    #[test]
    fn every_easy_mission_is_suggested_before_any_medium_one() {
        let mut progress = TutorialProgress::default();
        let page: Vec<Subject> = subjects().collect();
        assert_eq!(page.len(), MISSIONS + 2);
        assert_eq!(progress.suggested(), Some((page[0], Level::Easy)));
        for subject in &page[..3] {
            progress.finish(*subject, Level::Easy);
        }
        assert_eq!(progress.suggested(), Some((page[3], Level::Easy)));
        for level in Level::ALL {
            for subject in &page {
                progress.finish(*subject, level);
            }
            let next = Level::ALL.get(level as usize + 1);
            assert_eq!(progress.suggested(), next.map(|&level| (page[0], level)));
        }
    }

    #[test]
    fn the_next_mission_skips_the_finished_ones_and_wraps() {
        let mut progress = TutorialProgress::default();
        let page: Vec<Subject> = subjects().collect();
        let last = page.len() - 1;
        let after =
            |progress: &TutorialProgress, slot: usize| progress.next_after(page[slot], Level::Easy);
        assert_eq!(after(&progress, 0), (page[1], Level::Easy));
        progress.finish(page[1], Level::Easy);
        assert_eq!(after(&progress, 0), (page[2], Level::Easy));
        assert_eq!(after(&progress, last), (page[0], Level::Easy));
        for subject in &page {
            progress.finish(*subject, Level::Easy);
        }
        assert_eq!(after(&progress, 4), (page[5], Level::Medium));
        for level in Level::ALL {
            for subject in &page {
                progress.finish(*subject, level);
            }
        }
        assert_eq!(after(&progress, 4), (page[5], Level::Easy));
        assert_eq!(after(&progress, last), (page[0], Level::Easy));
    }

    #[test]
    fn each_role_wears_its_own_skin() {
        assert_eq!(
            cast_skin(Role::Target),
            cast_skin(Role::Walker { ticks: 30 })
        );
        assert_ne!(cast_skin(Role::Target), cast_skin(Role::Guide));
    }

    #[test]
    fn the_end_card_offers_what_the_outcome_calls_for() {
        let actions = |content: &EndContent| {
            [content.primary, content.others[0], content.others[1]].map(|button| button.action)
        };
        let won = end_content(Outcome::Won, 7, "Tir en cloche");
        assert_eq!(won.note, "7 / 30 missions");
        assert_eq!(
            actions(&won),
            [EndAction::Next, EndAction::Replay, EndAction::List]
        );
        let all = end_content(Outcome::Won, MISSIONS, "Tir en cloche");
        assert_eq!(all.title, "Tutoriel terminé");
        assert_eq!(
            actions(&all),
            [EndAction::List, EndAction::Replay, EndAction::Next]
        );
        let lost = end_content(Outcome::Lost(Defeat::Hurt), 7, "Pose et cours");
        assert!(!lost.won);
        assert_eq!(lost.note, "Vous avez été blessé");
        assert_eq!(
            actions(&lost),
            [EndAction::Replay, EndAction::Next, EndAction::List]
        );
    }

    #[test]
    fn the_lesson_card_offers_the_next_one_until_all_are_done() {
        let actions = |content: &EndContent| {
            [content.primary, content.others[0], content.others[1]].map(|button| button.action)
        };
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
        assert!(progress.is_done(weapon(WeaponKind::Rocket), Level::Easy));
        assert!(progress.is_done(weapon(WeaponKind::Mine), Level::Easy));
        assert_eq!(progress.done(), 2);
        assert_eq!(read(r#"{"weapons":7}"#), TutorialProgress::default());
        assert_eq!(read("{}"), TutorialProgress::default());
        let written = serde_json::to_string(&progress).unwrap();
        assert_eq!(read(&written), progress);
    }
}
