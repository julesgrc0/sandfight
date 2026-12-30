use crate::profile::query_pairs;
use sf_core::IVec2;
use sf_game::showcase::{Exhibit, Showcase};
use sf_game::{Flyover, FlyoverKind, Game, GameEvent, Motion, TickInput};

const DEFAULT_SEED: u64 = 1;
const SPOT_TICKS: u32 = 45;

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
    exhibit: Exhibit,
    frame: u32,
    start: Option<u32>,
    spot: IVec2,
    spot_left: u32,
    focus: IVec2,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SceneState {
    pub frame: u32,
    pub start: Option<u32>,
    pub focus: IVec2,
    pub done: bool,
}

fn starts_action(exhibit: Exhibit, event: &GameEvent) -> bool {
    match event {
        GameEvent::WeaponFired { .. }
        | GameEvent::RopeHooked { .. }
        | GameEvent::TimePillTaken { .. }
        | GameEvent::VehicleFired { .. }
        | GameEvent::FlightStarted { .. }
        | GameEvent::VehicleEntered { .. }
        | GameEvent::BoringStarted { .. } => true,
        GameEvent::FlyoverStarted { kind } => shown_plane(exhibit, *kind),
        _ => false,
    }
}

fn shown_plane(exhibit: Exhibit, kind: FlyoverKind) -> bool {
    kind != FlyoverKind::Transport || exhibit == Exhibit::Landing
}

fn event_spot(game: &Game, event: &GameEvent) -> Option<IVec2> {
    match *event {
        GameEvent::Explosion { x, y, .. }
        | GameEvent::Intercepted { x, y, .. }
        | GameEvent::BuildingPlaced { x, y, .. }
        | GameEvent::Fragmented { x, y }
        | GameEvent::AtomicImpact { x, y } => Some(IVec2 { x, y }),
        GameEvent::BuildingFired { to, .. } => Some(to),
        GameEvent::Electrified { unit, .. } => {
            game.units().get(usize::from(unit)).map(|u| u.center())
        }
        _ => None,
    }
}

impl Stage {
    pub fn open(request: SceneRequest) -> (Game, Stage) {
        let (game, showcase) = Showcase::open(request.exhibit, request.seed);
        let stage = Stage {
            showcase,
            exhibit: request.exhibit,
            frame: 0,
            start: None,
            spot: IVec2::default(),
            spot_left: 0,
            focus: IVec2 {
                x: game.world().width() / 2,
                y: game.world().height() / 2,
            },
        };
        (game, stage)
    }

    pub fn input(&mut self, game: &mut Game) -> TickInput {
        self.showcase.input(game)
    }

    pub fn observe(&mut self, game: &Game, added: &[GameEvent]) {
        self.frame += 1;
        if self.start.is_none() && added.iter().any(|event| starts_action(self.exhibit, event)) {
            self.start = Some(self.frame);
        }
        self.spot_left = self.spot_left.saturating_sub(1);
        if let Some(spot) = added.iter().rev().find_map(|event| event_spot(game, event)) {
            self.spot = spot;
            self.spot_left = SPOT_TICKS;
        }
        self.focus = self.action_point(game).unwrap_or(self.focus);
    }

    pub fn state(&self) -> SceneState {
        SceneState {
            frame: self.frame,
            start: self.start,
            focus: self.focus,
            done: self.showcase.finished(),
        }
    }

    fn plane_point(&self, game: &Game, plane: &Flyover) -> Option<IVec2> {
        shown_plane(self.exhibit, plane.kind).then(|| IVec2 {
            x: plane.center_x(game.tick(), game.world().width()),
            y: plane.top(game.world().height()),
        })
    }

    fn action_point(&self, game: &Game) -> Option<IVec2> {
        let shot = game.projectiles().first().map(|shot| shot.pos.floor());
        let spot = (self.spot_left > 0).then_some(self.spot);
        let dropped = || {
            game.units()
                .iter()
                .find(|unit| unit.alive && unit.motion == Motion::Parachute)
                .map(|unit| unit.center())
        };
        let plane = || {
            game.flyovers()
                .iter()
                .find_map(|plane| self.plane_point(game, plane))
        };
        let active = || {
            let id = game.active_unit()?;
            game.vehicle_of(id)
                .map(|vehicle| vehicle.center())
                .or_else(|| game.units().get(usize::from(id)).map(|unit| unit.center()))
        };
        shot.or(spot)
            .or_else(dropped)
            .or_else(plane)
            .or_else(active)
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
    fn a_stage_marks_the_start_of_the_action() {
        let request = SceneRequest {
            exhibit: Exhibit::Weapon(WeaponKind::Rocket),
            seed: 1,
        };
        let (mut game, mut stage) = Stage::open(request);
        for _ in 0..3000 {
            let seen = game.events().len();
            let input = stage.input(&mut game);
            game.step(&input);
            stage.observe(&game, &game.events()[seen..]);
            if stage.state().done {
                break;
            }
        }
        let state = stage.state();
        assert!(state.done);
        assert!(state.start.is_some_and(|start| start < state.frame));
    }

    #[test]
    fn an_unknown_name_or_seed_is_reported() {
        let error = SceneRequest::from_search("?vitrine=canon").expect_err("unknown name");
        assert!(error.contains("canon"), "{error}");
        assert!(error.contains("machine_gun"), "{error}");
        assert!(SceneRequest::from_search("?vitrine=rocket&graine=-1").is_err());
    }
}
