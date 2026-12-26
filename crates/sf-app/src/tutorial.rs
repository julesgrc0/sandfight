use crate::hud::{menu_slot, menu_weapon};
use serde::{Deserialize, Deserializer, Serialize};
use sf_assets::Icon;
use sf_assets::Team;
use sf_assets::skin::{Headgear, Outfit, Skin, Visor};
use sf_game::tutorial::{Defeat, Goal, Outcome, Role, Step};
use sf_game::{WeaponCategory, WeaponKind};

pub const MISSIONS: usize = WeaponKind::COUNT;

const TARGET_SKIN: Skin = Skin {
    color: Team::Red,
    headgear: Headgear::Casque,
    visor: Visor::Rubis,
    outfit: Outfit::Acier,
};

const GUIDE_SKIN: Skin = Skin {
    color: Team::Green,
    headgear: Headgear::Chantier,
    visor: Visor::Lunettes,
    outfit: Outfit::Neige,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TutorialProgress {
    #[serde(deserialize_with = "known_weapons")]
    weapons: Vec<WeaponKind>,
}

fn known_weapons<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<WeaponKind>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let names = value.as_array().cloned().unwrap_or_default();
    Ok(names
        .into_iter()
        .filter_map(|name| serde_json::from_value(name).ok())
        .collect())
}

pub fn missions() -> impl DoubleEndedIterator<Item = WeaponKind> {
    (0..MISSIONS).filter_map(menu_weapon)
}

impl TutorialProgress {
    pub fn finish(&mut self, weapon: WeaponKind) {
        if !self.is_done(weapon) {
            self.weapons.push(weapon);
        }
    }

    pub fn is_done(&self, weapon: WeaponKind) -> bool {
        self.weapons.contains(&weapon)
    }

    pub fn done(&self) -> usize {
        missions().filter(|weapon| self.is_done(*weapon)).count()
    }

    pub fn done_in(&self, category: WeaponCategory) -> usize {
        category
            .weapons()
            .iter()
            .filter(|weapon| self.is_done(**weapon))
            .count()
    }

    pub fn suggested(&self) -> Option<WeaponKind> {
        missions().find(|weapon| !self.is_done(*weapon))
    }

    pub fn next_after(&self, weapon: WeaponKind) -> WeaponKind {
        let slot = menu_slot(weapon);
        missions()
            .skip(slot + 1)
            .chain(missions().take(slot))
            .find(|weapon| !self.is_done(*weapon))
            .or_else(|| menu_weapon((slot + 1) % MISSIONS))
            .unwrap_or(weapon)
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
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndAction {
    Next,
    Replay,
    Missions,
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
const MISSION_LIST: EndButton = button(EndAction::Missions, "Missions", Icon::GraduationCap);
const SKIP: EndButton = button(EndAction::Next, "Suivante", Icon::ChevronRight);

pub fn end_content(outcome: Outcome, done: usize, name: &'static str) -> EndContent {
    let count = format!("{done} / {MISSIONS} missions");
    match outcome {
        Outcome::Won if done < MISSIONS => EndContent {
            won: true,
            title: "Mission réussie",
            name,
            note: count,
            primary: button(EndAction::Next, "Mission suivante", Icon::ChevronRight),
            others: [REPLAY, MISSION_LIST],
        },
        Outcome::Won => EndContent {
            won: true,
            title: "Tutoriel terminé",
            name,
            note: count,
            primary: MISSION_LIST,
            others: [REPLAY, SKIP],
        },
        Outcome::Lost(defeat) => EndContent {
            won: false,
            title: "Mission ratée",
            name,
            note: defeat_text(defeat).to_string(),
            primary: button(EndAction::Replay, "Réessayer", Icon::Refresh),
            others: [SKIP, MISSION_LIST],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weapon_is_on_the_page_once() {
        let listed: Vec<WeaponKind> = missions().collect();
        assert_eq!(listed.len(), WeaponKind::COUNT);
        for weapon in WeaponKind::ALL {
            assert_eq!(listed.iter().filter(|kind| **kind == weapon).count(), 1);
        }
    }

    #[test]
    fn a_finished_mission_counts_once() {
        let mut progress = TutorialProgress::default();
        assert_eq!(progress.done(), 0);
        progress.finish(WeaponKind::Rocket);
        progress.finish(WeaponKind::Rocket);
        assert!(progress.is_done(WeaponKind::Rocket));
        assert_eq!(progress.done(), 1);
        assert_eq!(progress.done_in(WeaponCategory::Shots), 1);
        assert_eq!(progress.done_in(WeaponCategory::Tools), 0);
    }

    #[test]
    fn the_first_mission_left_is_suggested() {
        let mut progress = TutorialProgress::default();
        assert_eq!(progress.suggested(), menu_weapon(0));
        for weapon in missions().take(3) {
            progress.finish(weapon);
        }
        assert_eq!(progress.suggested(), menu_weapon(3));
        for weapon in missions() {
            progress.finish(weapon);
        }
        assert_eq!(progress.suggested(), None);
    }

    #[test]
    fn the_next_mission_skips_the_finished_ones_and_wraps() {
        let mut progress = TutorialProgress::default();
        let page: Vec<WeaponKind> = missions().collect();
        assert_eq!(progress.next_after(page[0]), page[1]);
        progress.finish(page[1]);
        assert_eq!(progress.next_after(page[0]), page[2]);
        assert_eq!(progress.next_after(page[19]), page[0]);
        for weapon in &page {
            progress.finish(*weapon);
        }
        assert_eq!(progress.next_after(page[4]), page[5]);
        assert_eq!(progress.next_after(page[19]), page[0]);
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
        assert_eq!(won.note, "7 / 20 missions");
        assert_eq!(
            actions(&won),
            [EndAction::Next, EndAction::Replay, EndAction::Missions]
        );
        let all = end_content(Outcome::Won, MISSIONS, "Tir en cloche");
        assert_eq!(all.title, "Tutoriel terminé");
        assert_eq!(
            actions(&all),
            [EndAction::Missions, EndAction::Replay, EndAction::Next]
        );
        let lost = end_content(Outcome::Lost(Defeat::Hurt), 7, "Pose et cours");
        assert!(!lost.won);
        assert_eq!(lost.note, "Vous avez été blessé");
        assert_eq!(
            actions(&lost),
            [EndAction::Replay, EndAction::Next, EndAction::Missions]
        );
    }

    #[test]
    fn unknown_weapons_in_a_saved_file_are_dropped() {
        let read = |text: &str| serde_json::from_str::<TutorialProgress>(text).unwrap();
        let progress = read(r#"{"weapons":["Rocket","Laser",3,"Mine"]}"#);
        assert!(progress.is_done(WeaponKind::Rocket));
        assert!(progress.is_done(WeaponKind::Mine));
        assert_eq!(progress.done(), 2);
        assert_eq!(read(r#"{"weapons":7}"#), TutorialProgress::default());
        assert_eq!(read("{}"), TutorialProgress::default());
        let written = serde_json::to_string(&progress).unwrap();
        assert_eq!(read(&written), progress);
    }
}
