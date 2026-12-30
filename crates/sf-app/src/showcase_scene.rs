use crate::profile::query_pairs;
use sf_game::showcase::{Exhibit, Showcase};
use sf_game::{Game, TickInput};

const DEFAULT_SEED: u64 = 1;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SceneRequest {
    pub exhibit: Exhibit,
    pub seed: u64,
}

impl SceneRequest {
    pub fn from_search(search: &str) -> Result<Option<SceneRequest>, String> {
        let pairs = query_pairs(search);
        let get = |key: &str| {
            pairs
                .iter()
                .find(|(known, _)| known == key)
                .map(|(_, value)| value.as_str())
        };
        let Some(name) = get("vitrine") else {
            return Ok(None);
        };
        let exhibit = Exhibit::from_name(name).ok_or_else(|| {
            let known = Exhibit::all()
                .into_iter()
                .map(Exhibit::name)
                .collect::<Vec<_>>()
                .join(", ");
            format!("vitrine : nom inconnu \"{name}\" : {known}")
        })?;
        let seed = get("graine").map_or(Ok(DEFAULT_SEED), |value| {
            value
                .parse()
                .map_err(|_| format!("vitrine : graine invalide \"{value}\""))
        })?;
        Ok(Some(SceneRequest { exhibit, seed }))
    }
}

pub struct Stage {
    showcase: Showcase,
}

impl Stage {
    pub fn open(request: SceneRequest) -> (Game, Stage) {
        let (game, showcase) = Showcase::open(request.exhibit, request.seed);
        (game, Stage { showcase })
    }

    pub fn input(&mut self, game: &mut Game) -> TickInput {
        self.showcase.input(game)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::WeaponKind;

    #[test]
    fn an_address_without_the_key_opens_the_menu() {
        assert_eq!(SceneRequest::from_search(""), Ok(None));
        assert_eq!(SceneRequest::from_search("?profile=10&graine=3"), Ok(None));
    }

    #[test]
    fn a_scene_and_its_seed_are_read() {
        let rocket = Exhibit::Weapon(WeaponKind::Rocket);
        let read = |search: &str| SceneRequest::from_search(search).expect("valid");
        assert_eq!(
            read("?vitrine=rocket"),
            Some(SceneRequest {
                exhibit: rocket,
                seed: 1
            })
        );
        assert_eq!(
            read("?theme=ete&vitrine=landing&graine=7"),
            Some(SceneRequest {
                exhibit: Exhibit::Landing,
                seed: 7
            })
        );
    }

    #[test]
    fn an_unknown_name_or_seed_is_reported() {
        let error = SceneRequest::from_search("?vitrine=canon").expect_err("unknown name");
        assert!(error.contains("canon"), "{error}");
        assert!(error.contains("machine_gun"), "{error}");
        assert!(SceneRequest::from_search("?vitrine=rocket&graine=-1").is_err());
    }
}
