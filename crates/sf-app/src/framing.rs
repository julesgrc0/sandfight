use crate::follow::is_loaded_attacker;
use crate::hud::hud_layout_for;
use crate::layout::ui_scale;
use sf_game::{Cargo, Flyover, FlyoverKind, Game, Load, Motion, Phase, VehicleMotion, WeaponKind};

const SKY_MARGIN: i32 = 6;
const TARGET_DEPTH: i32 = 12;
const LOOKAHEAD_SHARE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    pub focus: (f32, f32),
    pub level: i32,
}

fn framed_plane(game: &Game) -> Option<&Flyover> {
    let transport = game.flyovers().iter().find(|flyover| match flyover.kind {
        FlyoverKind::Transport => game.phase() == Phase::Drop,
        FlyoverKind::Hauler => !flyover.cargo.is_empty(),
        _ => false,
    });
    transport.or_else(|| {
        game.flyovers()
            .iter()
            .find(|flyover| is_loaded_attacker(flyover))
    })
}

#[derive(Clone, Copy)]
struct Falling {
    column: i32,
    row: i32,
    underside: i32,
}

fn falling_payload(game: &Game) -> Option<Falling> {
    if game.phase() == Phase::Drop {
        return game
            .units()
            .iter()
            .filter(|unit| unit.alive && unit.motion == Motion::Parachute)
            .max_by_key(|unit| unit.center().y)
            .map(|unit| Falling {
                column: unit.center().x,
                row: unit.center().y,
                underside: unit.rect().max_y + 1,
            });
    }
    if let Some(vehicle) = game
        .vehicles()
        .iter()
        .find(|vehicle| vehicle.motion == VehicleMotion::Parachute)
    {
        return Some(Falling {
            column: vehicle.center().x,
            row: vehicle.center().y,
            underside: vehicle.rect().max_y + 1,
        });
    }
    game.projectiles()
        .iter()
        .filter(|projectile| {
            matches!(
                projectile.weapon,
                WeaponKind::Airstrike | WeaponKind::AtomicBomb | WeaponKind::Napalm
            ) && projectile.load != Load::Shard
        })
        .map(|projectile| projectile.pos.floor())
        .max_by_key(|at| at.y)
        .map(|at| Falling {
            column: at.x,
            row: at.y,
            underside: at.y,
        })
}

fn spent_attacker(game: &Game) -> Option<&Flyover> {
    game.flyovers().iter().find(|flyover| {
        matches!(
            flyover.kind,
            FlyoverKind::Strike { .. } | FlyoverKind::Bomber { .. } | FlyoverKind::Hauler
        )
    })
}

fn fall_framing(
    game: &Game,
    falling: Falling,
    screen: (i32, i32),
    bar: i32,
    level: i32,
) -> Framing {
    let margin = ((bar + level - 1) / level).max(SKY_MARGIN);
    let from = (falling.row - margin) as f32;
    let to = (ground_row(game, falling.column, falling.underside) + TARGET_DEPTH) as f32;
    let height = screen.1 as f32 / level as f32;
    let y = if to - from <= height {
        (from + to) / 2.0
    } else {
        from + height / 2.0
    };
    Framing {
        focus: (falling.column as f32, y),
        level,
    }
}

fn ground_row(game: &Game, column: i32, from: i32) -> i32 {
    let world = game.world();
    let column = column.clamp(0, world.width() - 1);
    (from.max(0)..world.height())
        .find(|&row| world.is_blocking(column, row))
        .unwrap_or(world.height())
}

fn aimed_column(game: &Game, flyover: &Flyover, plane_x: i32) -> i32 {
    match flyover.cargo.first() {
        Some(&(Cargo::Missile { x } | Cargo::Atomic { x } | Cargo::Napalm { x }))
            if !flyover.reached(game.tick(), game.world().width(), x) =>
        {
            x
        }
        _ => plane_x,
    }
}

fn drop_bottom(game: &Game, flyover: &Flyover, plane_x: i32, top: i32, reach: f32) -> i32 {
    let below = |column| ground_row(game, column, top) + 1;
    let landing = flyover
        .cargo
        .first()
        .map(|cargo| below(game.cargo_x(cargo)));
    game.units()
        .iter()
        .filter(|unit| unit.alive && unit.motion == Motion::Parachute)
        .filter(|unit| ((unit.center().x - plane_x).abs() as f32) < reach)
        .map(|unit| below(unit.center().x).max(unit.rect().max_y + 1))
        .chain(
            game.vehicles()
                .iter()
                .filter(|vehicle| vehicle.motion == VehicleMotion::Parachute)
                .map(|vehicle| below(vehicle.center().x)),
        )
        .chain(landing)
        .max()
        .unwrap_or(top + TARGET_DEPTH)
}

pub fn plane_framing(
    game: &Game,
    screen: (i32, i32),
    preferred: i32,
    lowest: i32,
) -> Option<Framing> {
    let falling = falling_payload(game);
    let loaded = framed_plane(game);
    let flyover = loaded.or_else(|| falling.and_then(|_| spent_attacker(game)))?;
    let transport = matches!(flyover.kind, FlyoverKind::Transport | FlyoverKind::Hauler);
    let plane_x = flyover.center_x(game.tick(), game.world().width());
    let top = flyover.top(game.world().height());
    let column = aimed_column(game, flyover, plane_x);
    let bar = hud_layout_for(screen, ui_scale(screen, true), game.scores().len())
        .top_bar
        .h;
    let lowest = lowest.max(1);
    let interval = |level: i32| {
        let margin = ((bar + level - 1) / level).max(SKY_MARGIN);
        let bottom = if transport {
            drop_bottom(
                game,
                flyover,
                plane_x,
                top,
                screen.0 as f32 / (2 * level) as f32,
            )
        } else {
            ground_row(game, column, top) + TARGET_DEPTH
        };
        ((top - margin) as f32, bottom as f32)
    };
    let height = |level: i32| screen.1 as f32 / level as f32;
    let fitting = (lowest..=preferred.max(lowest)).rev().find(|&level| {
        let (from, to) = interval(level);
        to - from <= height(level)
    });
    if let Some(falling) = falling.filter(|&falling| {
        let ground = ground_row(game, falling.column, falling.underside) + TARGET_DEPTH;
        let sky = top - ((bar + lowest - 1) / lowest).max(SKY_MARGIN);
        (ground - sky) as f32 > height(lowest)
    }) {
        return Some(fall_framing(game, falling, screen, bar, lowest));
    }
    loaded?;
    let level = fitting.unwrap_or(lowest);
    let (from, to) = interval(level);
    let y = match fitting {
        Some(_) => (from + to) / 2.0,
        None => from + height(level) / 2.0,
    };
    let reach = screen.0 as f32 / level as f32 * LOOKAHEAD_SHARE;
    let ahead = ((column - plane_x) as f32).clamp(-reach, reach);
    Some(Framing {
        focus: (plane_x as f32 + ahead, y),
        level,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Zooming {
    #[default]
    Idle,
    Framing {
        player: i32,
        wanted: i32,
    },
    Overridden,
}

#[derive(Default)]
pub struct AutoZoom {
    state: Zooming,
}

impl AutoZoom {
    pub fn is_framing(&self) -> bool {
        self.state != Zooming::Idle
    }

    pub fn preferred(&self, camera_level: i32) -> i32 {
        match self.state {
            Zooming::Framing { player, .. } => player,
            Zooming::Idle | Zooming::Overridden => camera_level,
        }
    }

    pub fn update(&mut self, wanted: Option<i32>, camera_level: i32, manual: bool) -> Option<i32> {
        let Some(wanted) = wanted else {
            let previous = std::mem::take(&mut self.state);
            return match previous {
                Zooming::Framing { player, .. } if !manual => Some(player),
                _ => None,
            };
        };
        self.state = match self.state {
            _ if manual => Zooming::Overridden,
            Zooming::Idle => Zooming::Framing {
                player: camera_level,
                wanted,
            },
            Zooming::Framing {
                player,
                wanted: held,
            } => Zooming::Framing {
                player,
                wanted: held.min(wanted),
            },
            Zooming::Overridden => Zooming::Overridden,
        };
        match self.state {
            Zooming::Framing { wanted, .. } => Some(wanted),
            Zooming::Idle | Zooming::Overridden => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::hud::hud_layout;
    use crate::test_game::game_in_action;
    use sf_core::IVec2;
    use sf_game::mapgen::generate;
    use sf_game::{Buttons, Command, GameSettings, MapSize, TerrainMode, TickInput};
    use sf_sim::{Material, World};

    const SCREENS: [(i32, i32); 2] = [(1280, 720), (844, 390)];

    fn dropping_game() -> Game {
        let settings = GameSettings {
            map_size: MapSize::Medium,
            terrain: TerrainMode::Generated,
            ..GameSettings::default()
        };
        let world = generate(&settings, 2, 7);
        let mut game = Game::new(settings, 2, &world, 7);
        let middle = game.world().width() / 2;
        for _ in 0..2000 {
            game.step(&TickInput::default());
            let width = game.world().width();
            let over_the_middle = game
                .flyovers()
                .iter()
                .any(|flyover| (flyover.center_x(game.tick(), width) - middle).abs() < 40);
            if game.phase() == Phase::Drop && over_the_middle {
                return game;
            }
        }
        panic!("the transport never reached the middle");
    }

    fn launched(weapon: WeaponKind) -> Game {
        let mut game = game_in_action();
        let command = |command| TickInput {
            buttons: Buttons::empty(),
            commands: vec![command],
        };
        game.step(&command(Command::SelectWeapon(weapon)));
        game.step(&command(Command::SetTarget(IVec2 { x: 80, y: 40 })));
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        });
        game
    }

    fn view(game: &Game, framing: Framing, screen: (i32, i32)) -> Camera {
        let grid = (game.world().width(), game.world().height());
        let mut camera = Camera::at(framing.level as f32, framing.focus);
        camera.clamp_inside(grid, screen);
        camera
    }

    fn screen_row(game: &Game, framing: Framing, screen: (i32, i32), row: i32) -> i32 {
        view(game, framing, screen)
            .cell_to_screen((0, row), screen)
            .1
    }

    fn top_bar(screen: (i32, i32)) -> i32 {
        hud_layout(screen, ui_scale(screen, true)).top_bar.h
    }

    fn assert_below_the_bar(game: &Game, framing: Framing, screen: (i32, i32)) {
        let top = game.flyovers()[0].top(game.world().height());
        assert!(screen_row(game, framing, screen, top) >= top_bar(screen));
    }

    #[test]
    fn the_drop_shows_the_plane_and_the_ground() {
        let game = dropping_game();
        let grid = (game.world().width(), game.world().height());
        for screen in SCREENS {
            let lowest = Camera::lowest_level(grid, screen, true);
            let player = Camera::fit_level(grid, screen).max(lowest) + 2;
            let framing = plane_framing(&game, screen, player, lowest).expect("framing");
            assert!(framing.level >= lowest && framing.level <= player);
            assert_below_the_bar(&game, framing, screen);
            let x = game.flyovers()[0].center_x(game.tick(), grid.0);
            assert_eq!(framing.focus.0, x as f32);
            let ground = ground_row(&game, x, 0);
            assert!(screen_row(&game, framing, screen, ground) < screen.1);
        }
    }

    fn game_with_a_central_floor() -> Game {
        let (width, height) = MapSize::Small.dimensions();
        let mut world = World::new(width, height, 3);
        for y in height - 70..height {
            for x in 100..width - 100 {
                world.place(x, y, Material::Rock);
            }
        }
        Game::new(GameSettings::default(), 2, &world, 5)
    }

    #[test]
    fn an_edge_without_ground_does_not_zoom_the_drop_out() {
        let mut game = game_with_a_central_floor();
        while game.phase() != Phase::Drop || game.flyovers().is_empty() {
            game.step(&TickInput::default());
        }
        let screen = (1280, 720);
        let width = game.world().width();
        let at_the_edge = plane_framing(&game, screen, 6, 1).expect("framing");
        let plane = game.flyovers()[0].center_x(game.tick(), width);
        assert!(plane < 0 || plane >= width);
        let column = game.cargo_x(&game.flyovers()[0].cargo[0]);
        while (game.flyovers()[0].center_x(game.tick(), width) - column).abs() > 4 {
            game.step(&TickInput::default());
        }
        let over_the_landing = plane_framing(&game, screen, 6, 1).expect("framing");
        assert_eq!(at_the_edge.level, over_the_landing.level);
    }

    #[test]
    fn the_loaded_bomber_shows_its_target() {
        let game = launched(WeaponKind::AtomicBomb);
        let screen = (1280, 720);
        let framing = plane_framing(&game, screen, 6, 1).expect("framing");
        assert!(framing.level <= 6);
        assert_below_the_bar(&game, framing, screen);
        assert!(screen_row(&game, framing, screen, 70 + 12) <= screen.1);
        let plane = framed_plane(&game)
            .expect("bomber")
            .center_x(game.tick(), 160) as f32;
        let quarter = screen.0 as f32 / framing.level as f32 / 4.0;
        assert_eq!(
            framing.focus.0,
            plane + (80.0 - plane).clamp(-quarter, quarter)
        );
    }

    #[test]
    fn an_empty_plane_does_not_take_the_camera() {
        let mut game = launched(WeaponKind::AtomicBomb);
        for _ in 0..600 {
            if game
                .flyovers()
                .iter()
                .all(|flyover| flyover.cargo.is_empty())
            {
                break;
            }
            game.step(&TickInput::default());
        }
        assert!(!game.flyovers().is_empty());
        assert_eq!(plane_framing(&game, (1280, 720), 4, 1), None);
        assert_eq!(plane_framing(&game_in_action(), (1280, 720), 4, 1), None);
    }

    #[test]
    fn the_plane_wins_when_everything_does_not_fit() {
        let game = launched(WeaponKind::AtomicBomb);
        let screen = (844, 390);
        let framing = plane_framing(&game, screen, 6, 6).expect("framing");
        assert_eq!(framing.level, 6);
        let top = game.flyovers()[0].top(game.world().height());
        let edge = framing.focus.1 - screen.1 as f32 / 12.0;
        let margin = (top_bar(screen) as f32 / 6.0).ceil().max(6.0);
        assert!((top as f32 - edge - margin).abs() < 0.01);
    }

    const SMALL_PHONE: (i32, i32) = (568, 320);

    fn immense_with_low_ground() -> Game {
        let settings = GameSettings {
            map_size: MapSize::Huge,
            ..GameSettings::default()
        };
        let (width, height) = settings.grid_size();
        let mut world = World::new(width, height, 3);
        for y in height - 40..height {
            for x in settings.sea_margin()..width - settings.sea_margin() {
                world.place(x, y, Material::Rock);
            }
        }
        Game::new(settings, 2, &world, 5)
    }

    fn framed(game: &Game) -> Option<(Framing, Camera)> {
        let grid = (game.world().width(), game.world().height());
        let lowest = Camera::lowest_level(grid, SMALL_PHONE, true);
        plane_framing(game, SMALL_PHONE, lowest + 1, lowest)
            .map(|framing| (framing, view(game, framing, SMALL_PHONE)))
    }

    fn on_screen(camera: &Camera, cell: (i32, i32)) -> bool {
        let (x, y) = camera.cell_to_screen(cell, SMALL_PHONE);
        (0..=SMALL_PHONE.0).contains(&x) && (0..=SMALL_PHONE.1).contains(&y)
    }

    #[test]
    fn a_small_phone_follows_the_dropped_unit_down_to_the_ground() {
        let mut game = immense_with_low_ground();
        let (mut approaches, mut falls, mut landings) = (0, 0, 0);
        for _ in 0..6000 {
            game.step(&TickInput::default());
            if game.phase() != Phase::Drop {
                if falls > 0 {
                    break;
                }
                continue;
            }
            let Some((framing, camera)) = framed(&game) else {
                continue;
            };
            let falling = game
                .units()
                .iter()
                .filter(|unit| unit.alive && unit.motion == Motion::Parachute)
                .max_by_key(|unit| unit.center().y);
            let Some(unit) = falling else {
                let flyover = framed_plane(&game).expect("plane");
                let top = flyover.top(game.world().height());
                let x = flyover.center_x(game.tick(), game.world().width());
                if falls == 0 && (0..game.world().width()).contains(&x) {
                    assert!(on_screen(&camera, (x, top)), "plane {x} {top} {framing:?}");
                    let ground = ground_row(&game, x, top);
                    assert!(!on_screen(&camera, (x, ground)), "{ground} {framing:?}");
                    approaches += 1;
                }
                continue;
            };
            let at = unit.center();
            assert!(on_screen(&camera, (at.x, at.y)), "unit {at:?} {framing:?}");
            falls += 1;
            let ground = ground_row(&game, at.x, at.y);
            if ground < game.world().height() && ground - at.y < SMALL_PHONE.1 / 2 {
                assert!(on_screen(&camera, (at.x, ground)), "{ground} {framing:?}");
                landings += 1;
            }
        }
        assert!(approaches > 0 && falls > 0 && landings > 0);
    }

    #[test]
    fn a_small_phone_follows_the_released_bomb_to_its_target() {
        let mut game = immense_with_low_ground();
        for _ in 0..6000 {
            if game.phase() == Phase::Action {
                break;
            }
            game.step(&TickInput::default());
        }
        let target = IVec2 {
            x: game.world().width() / 2,
            y: game.world().height() - 120,
        };
        for command in [
            Command::SelectWeapon(WeaponKind::AtomicBomb),
            Command::SetTarget(target),
        ] {
            game.step(&TickInput {
                buttons: Buttons::empty(),
                commands: vec![command],
            });
        }
        game.step(&TickInput {
            buttons: Buttons::FIRE,
            commands: Vec::new(),
        });
        let (mut approaches, mut falls, mut impacts) = (0, 0, 0);
        for _ in 0..3000 {
            game.step(&TickInput::default());
            let bomb = game
                .projectiles()
                .iter()
                .find(|projectile| projectile.weapon == WeaponKind::AtomicBomb)
                .map(|projectile| projectile.pos.floor());
            let Some(bomb) = bomb else {
                if falls > 0 {
                    break;
                }
                if let Some((_, camera)) = framed(&game) {
                    let flyover = framed_plane(&game).expect("loaded plane");
                    let x = flyover.center_x(game.tick(), game.world().width());
                    if (0..game.world().width()).contains(&x) {
                        let top = flyover.top(game.world().height());
                        assert!(on_screen(&camera, (x, top)), "plane {x} {top}");
                        approaches += 1;
                    }
                }
                continue;
            };
            let Some((framing, camera)) = framed(&game) else {
                continue;
            };
            assert!(on_screen(&camera, (bomb.x, bomb.y)), "{bomb:?} {framing:?}");
            falls += 1;
            let ground = ground_row(&game, bomb.x, bomb.y);
            if ground - bomb.y < SMALL_PHONE.1 / 2 {
                assert!(on_screen(&camera, (bomb.x, ground)), "{ground} {framing:?}");
                impacts += 1;
            }
        }
        assert!(
            approaches > 0 && falls > 0 && impacts > 0,
            "{approaches} {falls} {impacts}"
        );
    }

    #[test]
    fn the_player_level_comes_back_after_the_drop() {
        let mut zoom = AutoZoom::default();
        assert_eq!(zoom.preferred(4), 4);
        assert_eq!(zoom.update(Some(2), 4, false), Some(2));
        assert_eq!(zoom.preferred(2), 4);
        assert_eq!(zoom.update(Some(3), 2, false), Some(2));
        assert_eq!(zoom.update(None, 2, false), Some(4));
        assert_eq!(zoom.update(None, 4, false), None);
        assert!(!zoom.is_framing());
    }

    #[test]
    fn zooming_by_hand_stops_the_automatic_zoom() {
        let mut zoom = AutoZoom::default();
        zoom.update(Some(2), 4, false);
        assert_eq!(zoom.update(Some(2), 3, true), None);
        assert_eq!(zoom.update(Some(2), 3, false), None);
        assert_eq!(zoom.preferred(3), 3);
        assert_eq!(zoom.update(None, 3, false), None);
        assert_eq!(zoom.update(Some(2), 3, false), Some(2));
    }

    #[test]
    fn the_hauler_is_framed_like_the_transport() {
        let game = crate::test_game::game_with_a_hauler();
        assert!(crate::follow::transport_in_view(&game));
        let framing = plane_framing(&game, (1280, 720), 4, 1).expect("framing");
        let plane = game.flyovers()[0].center_x(game.tick(), game.world().width()) as f32;
        let reach = 1280.0 / framing.level as f32 * LOOKAHEAD_SHARE;
        assert!(
            (framing.focus.0 - plane).abs() <= reach,
            "{framing:?} {plane}"
        );
    }
}
