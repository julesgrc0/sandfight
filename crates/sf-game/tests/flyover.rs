mod support;

use sf_core::{Fx, IVec2};
use sf_game::tuning::{
    AIRSTRIKE_MISSILES, AIRSTRIKE_SPACING, SUPPLY_CROSSING_TICKS, airstrike_start_y,
};
use sf_game::tuning::{
    CARGO_HEIGHT, CRATE_SIZE, JET_HEIGHT, PLANE_MARGIN, RELEASE_OPEN_TICKS,
    TRANSPORT_CROSSING_TICKS, UNIT_WIDTH, cargo_bay_row, cargo_top, jet_top,
};
use sf_game::{
    Buttons, Command, CrateRate, Flyover, FlyoverKind, Game, GameEvent, GameSettings, LoadError,
    MapSize, Motion, Phase, TickInput, Unit, UnitControl, WeaponKind, damage_units, step_unit,
};
use support::{calm_settings, flat_map, flat_map_of, held, idle, step_until, to_phase};

const WIDTH: i32 = 400;

fn flyover(from_left: bool) -> Flyover {
    Flyover {
        kind: FlyoverKind::Transport,
        started: 10,
        from_left,
        cargo: Vec::new(),
        released_at: None,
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
    let end = 10 + rightward.duration();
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
    assert!(!rightward.finished(end - 1));
    assert!(rightward.finished(end));
}

#[test]
fn transport_duration_matches_tuning() {
    assert_eq!(
        flyover(true).duration(),
        u64::from(TRANSPORT_CROSSING_TICKS)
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
    assert!(delay > 0 && delay <= u64::from(SUPPLY_CROSSING_TICKS));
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

#[test]
fn strike_comes_from_behind_the_shooter() {
    for target in [100, 450] {
        let mut game = strike_game(3);
        let shooter = game.units()[usize::from(game.active_unit().unwrap())]
            .center()
            .x;
        call_strike(&mut game, target);
        assert_eq!(game.flyovers()[0].from_left, shooter <= target);
    }
}

#[test]
fn resolve_waits_for_planes() {
    let mut game = strike_game(0);
    call_strike(&mut game, 240);
    assert!(step_until(&mut game, 10, |game| game.phase() == Phase::Resolve));
    assert!(!game.flyovers().is_empty());
    for _ in 0..100 {
        if game.flyovers().is_empty() {
            break;
        }
        assert_eq!(game.phase(), Phase::Resolve);
        game.step(&idle());
    }
    assert!(game.flyovers().is_empty());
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
            let center = plane.center_x(game.tick(), game.world().width());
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
