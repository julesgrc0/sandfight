use crate::support::{calm_settings, flat_map, flat_map_of, held, idle, step_until, to_phase};
use sf_core::{Fx, IVec2};
use sf_game::tuning::{AIRSTRIKE_MISSILES, AIRSTRIKE_SPACING, airstrike_start_y};
use sf_game::tuning::{
    BOMBER_HEIGHT, CARGO_HEIGHT, CRATE_SIZE, JET_HEIGHT, PLANE_BRAKE_CELLS, PLANE_MARGIN,
    PLANE_RECOVER_CELLS, RELEASE_OPEN_TICKS, UNIT_WIDTH, cargo_bay_row, cargo_top, jet_top,
};
use sf_game::tuning::{DROP_MAX_TICKS, SUPPLY_INTRO_TICKS, TURN_INTRO_TICKS, UNIT_HEIGHT};
use sf_game::{
    Buttons, Command, CrateRate, Flyover, FlyoverKind, Game, GameEvent, GameSettings, LoadError,
    MapSize, Motion, Pace, Phase, TerrainMode, TickInput, Unit, UnitControl, WeaponKind,
    damage_units, mapgen, step_unit,
};

const WIDTH: i32 = 400;

fn flyover(from_left: bool) -> Flyover {
    Flyover {
        kind: FlyoverKind::Transport,
        started: 10,
        from_left,
        cargo: Vec::new(),
        released_at: None,
        slow_from: 0,
        slow_to: 0,
    }
}

fn crowded_settings() -> GameSettings {
    GameSettings {
        units_per_player: 4,
        ..calm_settings()
    }
}

fn dropping_game(settings: GameSettings, players: usize) -> Game {
    let mut game = Game::new(
        settings,
        players,
        &flat_map_of(MapSize::Small.dimensions()),
        7,
    );
    to_phase(&mut game, Phase::Drop);
    game.step(&idle());
    game
}

fn aboard_count(game: &Game) -> usize {
    game.units()
        .iter()
        .filter(|unit| unit.motion == Motion::Aboard)
        .count()
}

#[test]
fn flyover_center_crosses_the_whole_map() {
    let rightward = flyover(true);
    let leftward = flyover(false);
    let end = 10 + rightward.duration(WIDTH);
    assert_eq!(rightward.center_x(10, WIDTH), -PLANE_MARGIN);
    assert_eq!(rightward.center_x(end, WIDTH), WIDTH + PLANE_MARGIN);
    assert_eq!(leftward.center_x(10, WIDTH), WIDTH + PLANE_MARGIN);
    assert_eq!(leftward.center_x(end, WIDTH), -PLANE_MARGIN);
    assert_eq!(rightward.center_x(end + 500, WIDTH), WIDTH + PLANE_MARGIN);
    let mut previous_right = i32::MIN;
    let mut previous_left = i32::MAX;
    for tick in 10..=end {
        let right = rightward.center_x(tick, WIDTH);
        let left = leftward.center_x(tick, WIDTH);
        assert!(right >= previous_right);
        assert!(left <= previous_left);
        previous_right = right;
        previous_left = left;
    }
    assert!(!rightward.finished(end - 1, WIDTH));
    assert!(rightward.finished(end, WIDTH));
}

fn planned(kind: FlyoverKind, from_left: bool, width: i32, charges: (i32, i32)) -> Flyover {
    let travel = |x: i32| {
        if from_left {
            x + PLANE_MARGIN
        } else {
            width + PLANE_MARGIN - x
        }
    };
    let (first, last) = if from_left {
        charges
    } else {
        (charges.1, charges.0)
    };
    Flyover {
        kind,
        slow_from: travel(first) - PLANE_BRAKE_CELLS,
        slow_to: travel(last) + PLANE_RECOVER_CELLS,
        ..flyover(from_left)
    }
}

#[test]
fn planes_slow_down_for_the_drop() {
    let kinds = [
        (FlyoverKind::Transport, 300, 200),
        (FlyoverKind::Supply, 300, 120),
        (FlyoverKind::Strike { owner: 0 }, 400, 200),
        (FlyoverKind::Bomber { owner: 0 }, 300, 150),
        (FlyoverKind::Hauler, 250, 100),
    ];
    for (size, terrain, width, _) in map_widths() {
        for (kind, cruise, slow) in kinds {
            assert_eq!(kind.pace(), Pace { cruise, slow });
            for from_left in [true, false] {
                let charges = (width / 2 - 20, width / 2 + 20);
                let plane = planned(kind, from_left, width, charges);
                let label = format!("{size:?} {terrain:?} {kind:?} {from_left}");
                let span = width + 2 * PLANE_MARGIN;
                let end = 10 + plane.duration(width);
                let step = |tick| {
                    (plane.center_hundredths(tick + 1, width)
                        - plane.center_hundredths(tick, width))
                    .abs()
                };
                for tick in 10..end - 1 {
                    let moved = step(tick);
                    assert!((slow - 1..=cruise).contains(&moved), "{label} {moved}");
                }
                if plane.slow_from * 100 > 45 * (cruise as i32 + slow as i32) / 2 {
                    assert_eq!(step(10), cruise, "{label}");
                }
                for x in [charges.0, charges.1] {
                    let release = plane.release_tick(width, x);
                    assert!(plane.reached(release, width, x), "{label}");
                    assert!(!plane.reached(release - 1, width, x), "{label}");
                    assert!((slow - 1..=slow + 1).contains(&step(release)), "{label}");
                }
                let rest = plane.center_hundredths(end, width) - plane.center_hundredths(10, width);
                assert_eq!(rest.abs(), i64::from(span) * 100, "{label}");
                assert!(!plane.finished(end - 1, width));
                assert!(plane.finished(end, width));
            }
        }
    }
    let early = planned(FlyoverKind::Transport, true, 1472, (400, 400));
    let speed =
        |tick| early.center_hundredths(tick + 1, 1472) - early.center_hundredths(tick, 1472);
    assert_eq!(speed(10), 300);
    let late = 10 + early.duration(1472) - 2;
    assert_eq!(speed(late), 300);
    let near = planned(FlyoverKind::Transport, true, 1472, (0, 0));
    assert_eq!(
        near.center_hundredths(11, 1472) - near.center_hundredths(10, 1472),
        200
    );
}

#[test]
fn transport_drops_every_unit_in_flight_order() {
    let mut game = dropping_game(crowded_settings(), 4);
    assert_eq!(game.units().len(), 16);
    assert_eq!(aboard_count(&game), 16);
    assert_eq!(game.flyovers().len(), 1);
    let planned: Vec<IVec2> = game.units().iter().map(|unit| unit.pos.floor()).collect();
    let mut expected: Vec<usize> = (0..16).collect();
    expected.sort_by_key(|&id| planned[id].x);
    let mut released_at = vec![None; 16];
    for _ in 0..1000 {
        for unit in game.units() {
            let id = usize::from(unit.id);
            if released_at[id].is_none() && unit.motion != Motion::Aboard {
                released_at[id] = Some(game.tick());
                assert_eq!(unit.motion, Motion::Parachute);
                assert_eq!(unit.pos.floor().y, cargo_bay_row(game.world().height()));
                assert_eq!(unit.pos.floor().x, planned[id].x);
            }
        }
        if released_at.iter().all(Option::is_some) {
            break;
        }
        game.step(&idle());
    }
    assert!(released_at.iter().all(Option::is_some));
    let ticks: Vec<u64> = expected
        .iter()
        .map(|&id| released_at[id].unwrap())
        .collect();
    assert!(ticks.windows(2).all(|pair| pair[0] <= pair[1]));
    assert!(ticks.first() < ticks.last());
}

#[test]
fn drop_phase_waits_for_the_transport() {
    let mut game = dropping_game(crowded_settings(), 2);
    for _ in 0..1200 {
        if aboard_count(&game) > 0 {
            assert_eq!(game.phase(), Phase::Drop);
        }
        if game.phase() != Phase::Drop {
            break;
        }
        game.step(&idle());
    }
    assert_ne!(game.phase(), Phase::Drop);
    assert_eq!(aboard_count(&game), 0);
}

#[test]
fn aboard_units_are_neither_simulated_nor_hurt() {
    let mut game = Game::new(crowded_settings(), 2, &flat_map(), 7);
    to_phase(&mut game, Phase::Drop);
    game.step(&idle());
    let world = game.world().clone();
    for _ in 0..3 {
        game.step(&held(Buttons::empty()));
        let bodies = world.bounds();
        assert_eq!(
            game.world()
                .count_in_rect(bodies, |material| material == sf_sim::Material::Body),
            0
        );
    }
    let mut units: Vec<Unit> = game.units().to_vec();
    let before = units.clone();
    let center = units[0].center();
    let outcome = damage_units(&mut units, center, 30, 80, Fx::from_int(3), None);
    assert!(outcome.hits.is_empty());
    for unit in &mut units {
        step_unit(unit, &world, UnitControl::default(), 5, true);
    }
    assert_eq!(units, before);
}

#[test]
fn drop_positions_are_unchanged() {
    let settings = GameSettings {
        units_per_player: 2,
        ..calm_settings()
    };
    let game = dropping_game(settings, 2);
    let xs: Vec<i32> = game.units().iter().map(|unit| unit.pos.floor().x).collect();
    assert_eq!(xs, vec![257, 230, 116, 149]);
    assert!(game.units().iter().all(|unit| unit.pos.floor().y == 0));
}

fn strike_game(retreat_seconds: u32) -> Game {
    let settings = GameSettings {
        units_per_player: 1,
        retreat_seconds,
        crates: CrateRate::Off,
        ..calm_settings()
    };
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    game
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn call_strike(game: &mut Game, x: i32) {
    game.step(&command(Command::SelectWeapon(WeaponKind::Airstrike)));
    game.step(&command(Command::SetTarget(IVec2 { x, y: 60 })));
    game.step(&held(Buttons::FIRE));
    game.drain_events();
}

fn frequent_game() -> Game {
    let settings = GameSettings {
        units_per_player: 2,
        crates: CrateRate::Frequent,
        ..calm_settings()
    };
    Game::new(settings, 2, &flat_map_of(MapSize::Small.dimensions()), 7)
}

fn crate_drops(game: &mut Game, wanted: usize) -> Vec<(i32, sf_game::CrateKind)> {
    let mut drops = Vec::new();
    for _ in 0..40_000 {
        game.step(&idle());
        for event in game.drain_events() {
            if let GameEvent::CrateDropped { x, kind } = event {
                drops.push((x, kind));
            }
        }
        if drops.len() >= wanted {
            break;
        }
    }
    drops
}

#[test]
fn supply_crate_appears_when_the_plane_passes() {
    let mut game = frequent_game();
    let mut announced = None;
    for _ in 0..40_000 {
        game.step(&idle());
        let events = game.drain_events();
        if announced.is_none()
            && events.iter().any(|event| {
                matches!(
                    event,
                    GameEvent::FlyoverStarted {
                        kind: FlyoverKind::Supply
                    }
                )
            })
        {
            announced = Some(game.tick());
            assert!(game.crates().is_empty());
            assert_eq!(game.flyovers().len(), 1);
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, GameEvent::CrateDropped { .. }))
            );
        }
        if events
            .iter()
            .any(|event| matches!(event, GameEvent::CrateDropped { .. }))
        {
            break;
        }
        if announced.is_some() {
            assert!(game.crates().is_empty());
        }
    }
    let announced = announced.expect("supply plane announced");
    assert_eq!(game.crates().len(), 1);
    let delay = game.tick() - announced;
    assert!(delay > 0 && delay <= u64::from(SUPPLY_INTRO_TICKS));
}

#[test]
fn supply_keeps_crate_draws() {
    use sf_game::CrateKind;
    let mut game = frequent_game();
    let drops = crate_drops(&mut game, 3);
    assert_eq!(
        drops,
        vec![
            (283, CrateKind::Health),
            (187, CrateKind::Health),
            (130, CrateKind::Health)
        ]
    );
}

#[test]
fn airstrike_missiles_leave_the_jet_one_by_one() {
    let mut game = strike_game(3);
    call_strike(&mut game, 240);
    let flyover = game.flyovers()[0].clone();
    let FlyoverKind::Strike { owner } = flyover.kind else {
        panic!("strike expected");
    };
    assert_eq!(owner, game.active_unit().unwrap());
    assert!(game.projectiles().is_empty());
    let mut expected: Vec<i32> = (0..AIRSTRIKE_MISSILES)
        .map(|missile| 240 + (missile - AIRSTRIKE_MISSILES / 2) * AIRSTRIKE_SPACING)
        .collect();
    if !flyover.from_left {
        expected.reverse();
    }
    let mut appearances: Vec<(u64, i32)> = Vec::new();
    for _ in 0..200 {
        game.step(&idle());
        for missile in game.projectiles().iter().filter(|missile| missile.age == 1) {
            let y = missile.pos.floor().y;
            let start = airstrike_start_y(game.world().height());
            assert!((start..=start + 4).contains(&y));
            assert_eq!(missile.owner, owner);
            appearances.push((game.tick(), missile.pos.floor().x));
        }
    }
    let xs: Vec<i32> = appearances.iter().map(|&(_, x)| x).collect();
    assert_eq!(xs, expected);
    assert!(appearances.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    assert!(appearances.first().unwrap().0 < appearances.last().unwrap().0);
}

fn strike_plane(game: &Game) -> &Flyover {
    game.flyovers()
        .iter()
        .find(|flyover| matches!(flyover.kind, FlyoverKind::Strike { .. }))
        .expect("strike plane")
}

#[test]
fn strike_enters_from_the_nearest_edge_with_enough_approach() {
    for (target, from_left) in [(100, false), (200, true), (280, false), (450, true)] {
        let mut game = strike_game(3);
        call_strike(&mut game, target);
        assert_eq!(strike_plane(&game).from_left, from_left, "{target}");
    }
}

#[test]
fn resolve_waits_for_the_plane_cargo() {
    let mut game = strike_game(0);
    call_strike(&mut game, 240);
    assert!(step_until(&mut game, 10, |game| game.phase() == Phase::Resolve));
    assert!(!game.flyovers().is_empty());
    let loaded = |game: &Game| {
        game.flyovers()
            .iter()
            .any(|flyover| !flyover.cargo.is_empty())
    };
    for _ in 0..1000 {
        if !loaded(&game) {
            break;
        }
        assert_eq!(game.phase(), Phase::Resolve);
        game.step(&idle());
    }
    assert!(!loaded(&game));
}

fn plane_run(seed: u64) -> Vec<u64> {
    let settings = GameSettings {
        units_per_player: 1,
        turn_seconds: 5,
        crates: CrateRate::Frequent,
        ..calm_settings()
    };
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), seed, &spawns);
    to_phase(&mut game, Phase::Action);
    call_strike(&mut game, 240);
    let mut hashes = Vec::new();
    let mut crate_flights = 0;
    for _ in 0..3000 {
        game.step(&idle());
        crate_flights += game
            .drain_events()
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    GameEvent::FlyoverStarted {
                        kind: FlyoverKind::Supply
                    }
                )
            })
            .count();
        hashes.push(game.checksum());
    }
    assert!(crate_flights > 0);
    hashes
}

#[test]
fn two_runs_stay_identical_with_planes() {
    assert_eq!(plane_run(9), plane_run(9));
}

#[test]
fn flyovers_survive_save_and_load() {
    let mut original = dropping_game(crowded_settings(), 2);
    for _ in 0..40 {
        original.step(&idle());
    }
    assert!(!original.flyovers().is_empty());
    let mut loaded = Game::load(&original.save()).expect("load");
    assert_eq!(loaded.flyovers(), original.flyovers());
    assert_eq!(loaded.checksum(), original.checksum());
    for _ in 0..600 {
        original.step(&idle());
        loaded.step(&idle());
        assert_eq!(loaded.checksum(), original.checksum());
    }
}

#[test]
fn version_three_saves_are_rejected() {
    let mut bytes = dropping_game(crowded_settings(), 2).save();
    bytes[0] = 3;
    assert!(matches!(Game::load(&bytes), Err(LoadError::BadVersion(3))));
}

#[test]
fn planes_stay_inside_the_sky_without_overlapping() {
    for size in MapSize::ALL {
        let height = size.dimensions().1;
        let cargo = flyover(true);
        let jet = Flyover {
            kind: FlyoverKind::Strike { owner: 0 },
            ..flyover(true)
        };
        let bomber = Flyover {
            kind: FlyoverKind::Bomber { owner: 0 },
            ..flyover(true)
        };
        assert_eq!(bomber.top(height), cargo_top(height));
        assert!(cargo_top(height) + BOMBER_HEIGHT <= height / 4, "{size:?}");
        assert_eq!(cargo.top(height), cargo_top(height));
        assert_eq!(jet.top(height), jet_top(height));
        assert!(jet.top(height) >= 0);
        assert!(
            jet.top(height) + JET_HEIGHT <= cargo.top(height),
            "{size:?}"
        );
        assert!(cargo_bay_row(height) <= height / 5, "{size:?}");
        assert_eq!(cargo_bay_row(height), cargo.top(height) + CARGO_HEIGHT);
        assert_eq!(airstrike_start_y(height), jet.top(height) + JET_HEIGHT);
    }
}

#[test]
fn dropped_crates_appear_under_the_plane() {
    let mut game = frequent_game();
    for _ in 0..40_000 {
        game.step(&idle());
        if let Some(supply) = game.crates().first() {
            let plane = game
                .flyovers()
                .iter()
                .find(|flyover| flyover.kind == FlyoverKind::Supply)
                .expect("supply plane still flying");
            let center = plane.center_x(game.tick() - 1, game.world().width());
            assert_eq!(supply.pos.y, cargo_bay_row(game.world().height()));
            assert!((supply.pos.x + CRATE_SIZE / 2 - center).abs() <= 3);
            return;
        }
    }
    panic!("no crate dropped");
}

#[test]
fn dropped_units_leave_from_the_cargo_bay() {
    let mut game = dropping_game(crowded_settings(), 2);
    let row = cargo_bay_row(game.world().height());
    let mut released = vec![false; game.units().len()];
    for _ in 0..1000 {
        let before = game
            .flyovers()
            .first()
            .map(|plane| plane.center_x(game.tick(), game.world().width()));
        game.step(&idle());
        for unit in game.units() {
            let index = usize::from(unit.id);
            if released[index] || unit.motion == Motion::Aboard {
                continue;
            }
            released[index] = true;
            let before = before.expect("plane in flight");
            assert_eq!(unit.pos.floor().y, row);
            let unit_center = unit.pos.floor().x + UNIT_WIDTH / 2;
            assert!((unit_center - before).abs() <= 4);
        }
        if aboard_count(&game) == 0 {
            break;
        }
    }
    assert!(released.iter().all(|&done| done));
}

#[test]
fn bay_opens_before_each_release_and_closes_after() {
    let mut game = dropping_game(
        GameSettings {
            units_per_player: 1,
            ..calm_settings()
        },
        2,
    );
    let mut was_open = false;
    let mut closed_after_last = false;
    for _ in 0..1000 {
        let Some(plane) = game.flyovers().first() else {
            break;
        };
        let bay = game.bay(plane);
        if let Some(emerging) = bay.emerging {
            assert!(bay.open);
            assert!((0..=100).contains(&emerging.percent));
        }
        if plane.cargo.is_empty()
            && plane
                .released_at
                .is_some_and(|at| game.tick() > at + u64::from(RELEASE_OPEN_TICKS))
        {
            assert!(!bay.open);
            closed_after_last = true;
        }
        was_open |= bay.open;
        if !was_open {
            assert!(bay.emerging.is_none());
        }
        game.step(&idle());
    }
    assert!(was_open);
    assert!(closed_after_last);
}

fn map_widths() -> Vec<(MapSize, TerrainMode, i32, i32)> {
    let mut maps = Vec::new();
    for size in MapSize::ALL {
        for terrain in [TerrainMode::Generated, TerrainMode::Drawn] {
            let settings = GameSettings {
                map_size: size,
                terrain,
                ..calm_settings()
            };
            let (width, height) = settings.grid_size();
            maps.push((size, terrain, width, height));
        }
    }
    maps
}

fn armed_game((width, height): (i32, i32), settings: GameSettings) -> Game {
    let y = height - 70 - UNIT_HEIGHT - 2;
    let spawns = [
        IVec2 {
            x: width / 2 - 45,
            y,
        },
        IVec2 {
            x: width / 2 + 45,
            y,
        },
    ];
    let settings = GameSettings {
        units_per_player: 1,
        ..settings
    };
    let mut game = Game::with_spawns(settings, 2, &flat_map_of((width, height)), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    game
}

#[test]
fn a_strike_leaves_time_to_see_the_plane() {
    for (size, terrain, width, height) in map_widths() {
        let settings = GameSettings {
            map_size: size,
            terrain,
            crates: CrateRate::Off,
            ..calm_settings()
        };
        let ready = armed_game((width, height), settings);
        for target in [0, width / 2, width - 1] {
            let mut game = ready.clone();
            call_strike(&mut game, target);
            let entered = strike_plane(&game).started;
            assert!(step_until(&mut game, 1000, |game| {
                !game.projectiles().is_empty()
            }));
            let seen = strike_plane(&game).released_at.expect("missile released") - entered;
            assert!(seen >= 45, "{size:?} {terrain:?} {target}: {seen}");
        }
    }
}

#[test]
fn an_empty_plane_does_not_hold_the_turn() {
    let settings = GameSettings {
        crates: CrateRate::Off,
        ..calm_settings()
    };
    let mut game = armed_game((1280, 270), settings);
    let first = game.active_unit();
    call_strike(&mut game, 400);
    assert!(step_until(&mut game, 2000, |game| {
        game.phase() == Phase::TurnIntro
    }));
    assert_ne!(game.active_unit(), first);
    assert!(strike_plane(&game).cargo.is_empty());
    assert!(step_until(&mut game, 2000, |game| game
        .flyovers()
        .is_empty()));
}

#[test]
fn the_intro_waits_for_the_supply_drop() {
    let settings = GameSettings {
        crates: CrateRate::Frequent,
        ..calm_settings()
    };
    let mut game = armed_game((1600, 270), settings);
    let mut plain = 0;
    let mut waited = 0;
    let mut capped = 0;
    for _ in 0..30 {
        game.step(&command(Command::SkipTurn));
        assert!(step_until(&mut game, 2000, |game| {
            game.phase() == Phase::TurnIntro
        }));
        let started = game.tick();
        let announced = game.phase_ticks_left();
        let supply = game
            .flyovers()
            .iter()
            .any(|flyover| flyover.kind == FlyoverKind::Supply && flyover.started + 1 == started);
        let mut dropped = None;
        game.drain_events();
        while game.phase() == Phase::TurnIntro {
            game.step(&idle());
            let now = game.tick() - started;
            assert_eq!(
                u64::from(game.phase_ticks_left()),
                if game.phase() == Phase::TurnIntro {
                    u64::from(announced) - now
                } else {
                    u64::from(game.settings().turn_seconds) * 60
                }
            );
            for event in game.drain_events() {
                if matches!(event, GameEvent::CrateDropped { .. }) {
                    dropped = Some(now);
                }
            }
        }
        let length = game.tick() - started;
        assert_eq!(length, u64::from(announced));
        if !supply {
            assert_eq!(announced, TURN_INTRO_TICKS);
            plain += 1;
        } else if announced == SUPPLY_INTRO_TICKS && dropped.is_none() {
            capped += 1;
        } else if announced > TURN_INTRO_TICKS {
            assert_eq!(dropped, Some(length));
            waited += 1;
        } else {
            assert!(dropped.is_some());
        }
    }
    assert!(plain > 0 && waited > 0, "{plain} {waited} {capped}");
    assert!(capped > 0);
}

#[test]
fn every_drop_ends_with_all_units_on_the_ground() {
    for size in MapSize::ALL {
        for seed in [1, 2] {
            let settings = GameSettings {
                map_size: size,
                terrain: TerrainMode::Generated,
                ..calm_settings()
            };
            let world = mapgen::generate(&settings, 4, seed);
            let mut game = Game::new(settings, 4, &world, seed);
            to_phase(&mut game, Phase::Drop);
            let began = game.tick();
            assert!(step_until(&mut game, DROP_MAX_TICKS + 1, |game| {
                game.phase() != Phase::Drop
            }));
            let length = game.tick() - began;
            assert!(length < u64::from(DROP_MAX_TICKS), "{size:?} {seed}");
            assert!(
                game.units()
                    .iter()
                    .filter(|unit| unit.alive)
                    .all(|unit| unit.motion == Motion::Grounded),
                "{size:?} {seed}"
            );
        }
    }
}

#[test]
fn the_turn_never_ends_with_missiles_aboard() {
    for (retreat_seconds, leaves) in [(3, true), (0, false)] {
        let settings = GameSettings {
            map_size: MapSize::Huge,
            retreat_seconds,
            crates: CrateRate::Off,
            ..calm_settings()
        };
        let mut game = armed_game((1600, 648), settings);
        let shooter = game.active_player().expect("active player");
        call_strike(&mut game, 159);
        if leaves {
            game.forfeit(shooter);
        }
        let mut explosions = 0;
        for _ in 0..2000 {
            if matches!(game.phase(), Phase::TurnIntro | Phase::RoundOver) {
                break;
            }
            game.step(&idle());
            explosions += game
                .drain_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Explosion { .. }))
                .count();
        }
        assert!(matches!(game.phase(), Phase::TurnIntro | Phase::RoundOver));
        assert!(strike_cargo_is_empty(&game), "{retreat_seconds} {leaves}");
        assert!(game.projectiles().is_empty());
        assert_eq!(explosions, AIRSTRIKE_MISSILES as usize);
    }
}

fn strike_cargo_is_empty(game: &Game) -> bool {
    game.flyovers()
        .iter()
        .all(|flyover| flyover.cargo.is_empty())
}
