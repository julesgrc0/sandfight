use crate::profile::query_pairs;
use crate::tutorial::subjects;
use sf_game::showcase::Exhibit;
use sf_game::tutorial::{LESSONS, Level, Subject};
use sf_sim::Material;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LevelRequest {
    Mission(Subject, Level),
    Lesson(Material),
}

impl LevelRequest {
    pub fn all() -> Vec<LevelRequest> {
        subjects()
            .flat_map(|subject| Level::ALL.map(|level| LevelRequest::Mission(subject, level)))
            .chain(
                LESSONS
                    .iter()
                    .map(|lesson| LevelRequest::Lesson(lesson.element)),
            )
            .collect()
    }

    pub fn name(self) -> String {
        match self {
            LevelRequest::Mission(subject, level) => {
                let exhibit = match subject {
                    Subject::Weapon(weapon) => Exhibit::Weapon(weapon),
                    Subject::Vehicle(kind) => Exhibit::Vehicle(kind),
                };
                format!(
                    "{}-{}",
                    exhibit.name(),
                    level.name_fr().to_ascii_lowercase()
                )
            }
            LevelRequest::Lesson(element) => {
                format!("lecon-{}", format!("{element:?}").to_ascii_lowercase())
            }
        }
    }

    pub fn from_name(name: &str) -> Option<LevelRequest> {
        LevelRequest::all()
            .into_iter()
            .find(|level| level.name() == name)
    }

    pub fn from_search(search: &str) -> Result<Option<LevelRequest>, String> {
        let pairs = query_pairs(search);
        let Some((_, name)) = pairs.iter().find(|(key, _)| key == "niveau") else {
            return Ok(None);
        };
        LevelRequest::from_name(name).map(Some).ok_or_else(|| {
            let known = LevelRequest::all()
                .into_iter()
                .map(LevelRequest::name)
                .collect::<Vec<_>>()
                .join(", ");
            format!("niveau : nom inconnu \"{name}\" : {known}")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::VehicleKind;
    use sf_game::WeaponKind;
    use std::collections::HashSet;

    #[test]
    fn every_subject_and_material_has_its_own_name() {
        let all = LevelRequest::all();
        let names: HashSet<String> = all.iter().map(|level| level.name()).collect();
        assert_eq!(all.len(), subjects().count() * 3 + LESSONS.len());
        assert_eq!(all.len(), 130);
        assert_eq!(names.len(), all.len());
    }

    #[test]
    fn a_name_leads_back_to_its_level() {
        for level in LevelRequest::all() {
            assert_eq!(LevelRequest::from_name(&level.name()), Some(level));
        }
    }

    #[test]
    fn the_names_follow_the_subject_the_level_and_the_material() {
        let tesla = Subject::Weapon(WeaponKind::Tesla);
        let submarine = Subject::Vehicle(VehicleKind::Submarine);
        let read = |search: &str| LevelRequest::from_search(search).expect("valid");
        assert_eq!(
            read("?niveau=tesla-facile"),
            Some(LevelRequest::Mission(tesla, Level::Easy))
        );
        assert_eq!(
            read("?theme=ete&niveau=submarine-difficile"),
            Some(LevelRequest::Mission(submarine, Level::Hard))
        );
        assert_eq!(
            read("?niveau=lecon-rock"),
            Some(LevelRequest::Lesson(Material::Rock))
        );
        assert_eq!(
            LevelRequest::Mission(Subject::Weapon(WeaponKind::MachineGun), Level::Medium).name(),
            "machine_gun-moyen"
        );
    }

    #[test]
    fn the_three_levels_of_a_subject_follow_each_other() {
        let all = LevelRequest::all();
        let first: Vec<String> = all.iter().take(3).map(|level| level.name()).collect();
        let stem = first[0].trim_end_matches("-facile").to_string();
        assert_eq!(
            first,
            ["facile", "moyen", "difficile"].map(|level| format!("{stem}-{level}"))
        );
    }

    #[test]
    fn an_address_without_the_key_opens_the_menu() {
        assert_eq!(LevelRequest::from_search(""), Ok(None));
        assert_eq!(LevelRequest::from_search("?vitrine=rocket"), Ok(None));
    }

    #[test]
    fn an_unknown_name_is_reported_with_the_list() {
        let error = LevelRequest::from_search("?niveau=liste").expect_err("unknown name");
        assert!(
            error.starts_with("niveau : nom inconnu \"liste\" : "),
            "{error}"
        );
        assert!(error.contains("tesla-facile, tesla-moyen"), "{error}");
        assert!(error.contains("lecon-rock"), "{error}");
    }
}
