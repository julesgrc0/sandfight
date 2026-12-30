use crate::support::{fill, held, idle, step_until, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::{
    Buttons, Command, Game, GameSettings, Phase, TickInput, VehicleKind, VehicleMotion, WeaponKind,
    mapgen,
};
use sf_sim::{Material, MaterialKind, World};
use std::collections::HashSet;

const SEEDS: std::ops::RangeInclusive<u64> = 1..=24;
const SPECK: usize = 3;
const SHAFTS: [i32; 2] = [225, 315];
const AREA: i32 = 40;
const PACE_TICKS: u32 = 45;
const REST_TICKS: u32 = 400;

fn solid(world: &World, x: i32, y: i32) -> bool {
    let mat = world.material(x, y);
    mat != Material::Body && matches!(mat.kind(), MaterialKind::Static | MaterialKind::Powder)
}

fn around(x: i32, y: i32) -> impl Iterator<Item = (i32, i32)> {
    (-1..=1)
        .flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
        .filter(move |&at| at != (x, y))
}

fn floating_specks(world: &World, area: IRect) -> Vec<Vec<(i32, i32)>> {
    let area = area.intersect(&world.bounds());
    let mut seen = HashSet::new();
    let mut specks = Vec::new();
    for y in area.min_y..=area.max_y {
        for x in area.min_x..=area.max_x {
            if !solid(world, x, y) || !seen.insert((x, y)) {
                continue;
            }
            let mut cells = vec![(x, y)];
            let mut next = 0;
            while next < cells.len() && cells.len() <= SPECK {
                let (cx, cy) = cells[next];
                next += 1;
                for (nx, ny) in around(cx, cy) {
                    if world.in_bounds(nx, ny) && solid(world, nx, ny) && !cells.contains(&(nx, ny))
                    {
                        cells.push((nx, ny));
                        seen.insert((nx, ny));
                    }
                }
            }
            let hanging = cells.len() <= SPECK
                && cells.iter().all(|&(cx, cy)| {
                    around(cx, cy).all(|at| {
                        cells.contains(&at) || world.material(at.0, at.1) == Material::Empty
                    })
                });
            if hanging {
                specks.push(cells);
            }
        }
    }
    specks
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

#[test]
fn drilling_leaves_no_floating_speck() {
    let mut map = World::new(480, 270, 11);
    fill(&mut map, IRect::new(0, 200, 479, 269), Material::Rock);
    for x in SHAFTS {
        fill(
            &mut map,
            IRect::new(x + 6, 215, x + 11, 219),
            Material::Empty,
        );
        fill(&mut map, IRect::new(x + 6, 217, x + 8, 217), Material::Rock);
    }
    let settings = GameSettings {
        units_per_player: 1,
        wind: false,
        ..GameSettings::default()
    };
    let spawns = SHAFTS.map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, &map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.step(&command(Command::SelectWeapon(WeaponKind::Drill)));
    game.step(&held(Buttons::FIRE));
    for _ in 0..200 {
        game.step(&held(Buttons::FIRE | Buttons::DOWN));
    }
    let driller = &game.units()[usize::from(game.drill().expect("drill").unit)];
    assert!(driller.rect().min_y > 219, "{:?}", driller.rect());
    for _ in 0..REST_TICKS {
        game.step(&idle());
    }
    let specks = floating_specks(game.world(), game.world().bounds());
    assert!(specks.is_empty(), "{specks:?}");
}

fn bombed(seed: u64) -> Option<(Game, IRect)> {
    let settings = GameSettings {
        units_per_player: 1,
        wind: false,
        ..GameSettings::default()
    };
    let map = mapgen::generate(&settings, 2, seed);
    let mut game = Game::new(settings, 2, &map, seed);
    to_phase(&mut game, Phase::Action);
    let shooter = game.active_player().expect("player");
    let target = game
        .units()
        .iter()
        .find(|unit| unit.player != shooter)
        .expect("enemy")
        .center();
    game.step(&command(Command::SelectWeapon(WeaponKind::Airstrike)));
    game.step(&command(Command::SetTarget(target)));
    game.step(&held(Buttons::FIRE));
    let moving = step_until(&mut game, 5000, |game| {
        game.phase() == Phase::Action && game.active_player() != Some(shooter)
    });
    if !moving {
        return None;
    }
    for buttons in [Buttons::LEFT, Buttons::LEFT | Buttons::JUMP, Buttons::RIGHT] {
        for _ in 0..PACE_TICKS {
            game.step(&held(buttons));
        }
        game.step(&idle());
    }
    for _ in 0..REST_TICKS {
        game.step(&idle());
    }
    let area = IRect::new(
        target.x - AREA,
        target.y - AREA,
        target.x + AREA,
        target.y + AREA,
    );
    Some((game, area))
}

#[test]
fn blasts_on_units_leave_no_floating_speck() {
    let mut checked = 0;
    let mut failures = Vec::new();
    for seed in SEEDS {
        let Some((game, area)) = bombed(seed) else {
            continue;
        };
        checked += 1;
        let specks = floating_specks(game.world(), area);
        if !specks.is_empty() {
            failures.push((seed, specks));
        }
    }
    assert!(checked >= 20, "{checked}");
    assert!(failures.is_empty(), "{failures:?}");
}

fn landed_helicopter(map: &World) -> (Game, IRect) {
    let settings = GameSettings {
        units_per_player: 1,
        wind: false,
        vehicles: false,
        sudden_death_turn: None,
        ..GameSettings::default()
    };
    let spawns = [200, 420].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    while game.active_unit() != Some(0) || game.phase() != Phase::Action {
        game.step(&command(Command::SkipTurn));
        to_phase(&mut game, Phase::Action);
    }
    let (_, height) = VehicleKind::Helicopter.size();
    game.spawn_vehicle(
        VehicleKind::Helicopter,
        IVec2 {
            x: 212,
            y: 200 - height,
        },
    )
    .expect("helicopter");
    for _ in 0..3 {
        game.step(&idle());
    }
    game.step(&held(Buttons::BACKFLIP));
    game.step(&idle());
    for (buttons, ticks) in [
        (Buttons::UP, 120),
        (Buttons::RIGHT, 90),
        (Buttons::empty(), 60),
    ] {
        for _ in 0..ticks {
            game.step(&held(buttons));
        }
    }
    game.step(&held(Buttons::BACKFLIP));
    let grounded = step_until(&mut game, 1000, |game| {
        game.vehicles()[0].motion == VehicleMotion::Grounded
    });
    assert!(grounded);
    for _ in 0..REST_TICKS {
        game.step(&idle());
    }
    let rect = game.vehicles()[0].rect();
    (game, rect)
}

#[test]
fn vehicles_leave_no_floating_speck() {
    let mut map = World::new(480, 270, 11);
    fill(&mut map, IRect::new(0, 200, 479, 269), Material::Rock);
    let (_, spot) = landed_helicopter(&map);
    assert!(spot.min_x > 250, "{spot:?}");
    let beam = IRect::new(spot.max_x - 4, 180, spot.max_x + 2, 180);
    fill(&mut map, beam, Material::Wood);
    let (game, rect) = landed_helicopter(&map);
    assert_eq!(rect, spot);
    assert_eq!(game.world().material(spot.max_x, 180), Material::Empty);
    let specks = floating_specks(game.world(), game.world().bounds());
    assert!(specks.is_empty(), "{specks:?}");
}
