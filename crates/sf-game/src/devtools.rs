use crate::event::GameEvent;
use crate::flyover::{Cargo, FlyoverKind};
use crate::game::Game;
use crate::objects::CrateKind;
use crate::season::Season;
use serde::{Deserialize, Serialize};
use sf_core::{Fx, IVec2};
use sf_sim::Material;

pub const DEV_BLAST_DAMAGE_PER_RADIUS: i32 = 3;
pub const DEV_BLAST_KNOCKBACK: i32 = 2;
pub const DEV_MAX_BLAST_RADIUS: i32 = 64;
pub const DEV_MAX_POUR_RADIUS: i32 = 24;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DevPlane {
    Transport,
    Supply,
    Strike,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DevCommand {
    SpawnCrate {
        at: IVec2,
        kind: CrateKind,
    },
    Explode {
        at: IVec2,
        radius: i32,
    },
    Pour {
        at: IVec2,
        radius: i32,
        lava: bool,
    },
    Plane {
        kind: DevPlane,
        from_left: bool,
        x: i32,
    },
    SetSeason(Option<Season>),
}

impl Game {
    pub fn apply_dev(&mut self, command: DevCommand) {
        match command {
            DevCommand::SpawnCrate { at, kind } => self.spawn_crate(at, kind),
            DevCommand::Explode { at, radius } => {
                if self.world.in_bounds(at.x, at.y) {
                    let radius = radius.clamp(1, DEV_MAX_BLAST_RADIUS);
                    self.explode_at(
                        at,
                        radius,
                        radius * DEV_BLAST_DAMAGE_PER_RADIUS,
                        Fx::from_int(DEV_BLAST_KNOCKBACK),
                        None,
                    );
                }
            }
            DevCommand::Pour { at, radius, lava } => {
                if self.world.in_bounds(at.x, at.y) {
                    let material = if lava {
                        Material::Lava
                    } else {
                        Material::Water
                    };
                    let radius = radius.clamp(1, DEV_MAX_POUR_RADIUS);
                    self.world.spawn_blob(at.x, at.y, radius, material);
                }
            }
            DevCommand::Plane { kind, from_left, x } => {
                let (flyover, cargo) = match kind {
                    DevPlane::Transport => (FlyoverKind::Transport, Vec::new()),
                    DevPlane::Supply => (
                        FlyoverKind::Supply,
                        vec![Cargo::Crate {
                            kind: CrateKind::Health,
                            x,
                        }],
                    ),
                    DevPlane::Strike => {
                        (FlyoverKind::Strike { owner: 0 }, vec![Cargo::Missile { x }])
                    }
                };
                self.launch_flyover(flyover, from_left, cargo);
            }
            DevCommand::SetSeason(season) => {
                self.season = season;
                if let Some(season) = season {
                    self.events.push(GameEvent::SeasonChanged { season });
                }
            }
        }
        self.drop_broken_holds();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::TickInput;
    use crate::settings::GameSettings;
    use sf_sim::World;

    fn ground() -> World {
        let mut world = World::new(160, 90, 1);
        for y in 70..90 {
            for x in 0..160 {
                world.place(x, y, Material::Rock);
            }
        }
        world
    }

    fn game() -> Game {
        Game::new(GameSettings::default(), 2, &ground(), 5)
    }

    fn run(commands: &[DevCommand]) -> (u64, usize, usize) {
        let mut game = game();
        for command in commands {
            game.apply_dev(*command);
        }
        for _ in 0..120 {
            game.step(&TickInput::default());
        }
        (
            game.world().checksum(),
            game.crates().len(),
            game.flyovers().len(),
        )
    }

    #[test]
    fn dev_commands_replay_identically() {
        let commands = [
            DevCommand::SpawnCrate {
                at: IVec2 { x: 40, y: 20 },
                kind: CrateKind::Health,
            },
            DevCommand::Explode {
                at: IVec2 { x: 80, y: 72 },
                radius: 12,
            },
            DevCommand::Pour {
                at: IVec2 { x: 100, y: 40 },
                radius: 8,
                lava: false,
            },
            DevCommand::Plane {
                kind: DevPlane::Supply,
                from_left: true,
                x: 60,
            },
        ];
        assert_eq!(run(&commands), run(&commands));
        assert_ne!(run(&commands).0, run(&[]).0);
    }

    #[test]
    fn dev_commands_outside_the_map_do_nothing() {
        let mut game = game();
        let before = game.world().checksum();
        game.apply_dev(DevCommand::Explode {
            at: IVec2 { x: -50, y: 10 },
            radius: 10,
        });
        game.apply_dev(DevCommand::Pour {
            at: IVec2 { x: 900, y: 10 },
            radius: 10,
            lava: true,
        });
        assert_eq!(game.world().checksum(), before);
    }

    #[test]
    fn set_season_changes_the_season_and_announces_it() {
        let mut game = game();
        assert_eq!(game.season(), None);
        game.apply_dev(DevCommand::SetSeason(Some(Season::Hiver)));
        assert_eq!(game.season(), Some(Season::Hiver));
        assert!(matches!(
            game.drain_events().last(),
            Some(GameEvent::SeasonChanged {
                season: Season::Hiver
            })
        ));
    }

    #[test]
    fn planes_launch_with_their_cargo() {
        let mut game = game();
        game.apply_dev(DevCommand::Plane {
            kind: DevPlane::Strike,
            from_left: false,
            x: 70,
        });
        let flyover = &game.flyovers()[0];
        assert_eq!(flyover.kind, FlyoverKind::Strike { owner: 0 });
        assert_eq!(flyover.cargo, vec![Cargo::Missile { x: 70 }]);
    }
}
