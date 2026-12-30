use sf_core::{IRect, IVec2};
use sf_game::mapgen::generate;
use sf_game::{
    Bot, BotLevel, CAVERN_MARGIN, Command, CrateKind, CrateRate, Game, GameEvent, GameSettings,
    Lakes, Landform, Load, MapOptions, MapSize, Motion, Phase, Projectile, ProjectileStep,
    SeasonMode, Structures, TerrainMode, TickInput, WeaponKind, step_projectile,
};
use sf_sim::{Material, MaterialKind, World};

const SEEDS: std::ops::RangeInclusive<u64> = 1..=12;
const GAME_SEEDS: std::ops::RangeInclusive<u64> = 1..=4;
const SOCLE_TOP: i32 = 4;
const SOCLE_BOTTOM: i32 = 2;
const SOCLE_SIDE: i32 = 8;
const WALL_REACH: i32 = 14;
const HEADROOM: i32 = 40;
const PILLAR_COLUMNS: usize = 4 * 20;
const REST_TICKS: u32 = 300;
const SETTLE_LIMIT: u32 = 20_000;
const TICK_LIMIT: u32 = 200_000;
const CRATE_TURNS: u32 = 30;
const SPACING: i32 = 16;
const ARRIVAL_FIRST: u64 = 30;
const ARRIVAL_STEP: u64 = 14;

fn settings(size: MapSize) -> GameSettings {
    GameSettings {
        map_size: size,
        terrain: TerrainMode::Generated,
        map: MapOptions {
            landform: Landform::Cavern,
            ..MapOptions::default()
        },
        ..GameSettings::default()
    }
}

fn each_map(mut check: impl FnMut(MapSize, u64, &World)) {
    for size in MapSize::ALL {
        for seed in SEEDS {
            let world = generate(&settings(size), 2, seed);
            check(size, seed, &world);
        }
    }
}

fn open(world: &World, x: i32, y: i32) -> bool {
    !world.is_blocking(x, y)
}

#[test]
fn the_cavern_is_closed_on_every_side() {
    each_map(|size, seed, world| {
        let (width, height) = (world.width(), world.height());
        assert_eq!(width, size.dimensions().0 + 2 * CAVERN_MARGIN);
        for x in 0..width {
            for y in (0..SOCLE_TOP).chain(height - SOCLE_BOTTOM..height) {
                assert_eq!(
                    world.material(x, y),
                    Material::Bedrock,
                    "{size:?} {seed} {x} {y}"
                );
            }
        }
        for y in 0..height {
            for x in (0..SOCLE_SIDE).chain(width - SOCLE_SIDE..width) {
                assert_eq!(
                    world.material(x, y),
                    Material::Bedrock,
                    "{size:?} {seed} {x} {y}"
                );
            }
        }
    });
}

fn longest_open_run(world: &World, x: i32) -> i32 {
    (0..world.height())
        .fold((0, 0), |(best, run), y| {
            let run = if open(world, x, y) { run + 1 } else { 0 };
            (best.max(run), run)
        })
        .0
}

fn reached_from(world: &World, start: IVec2) -> Vec<bool> {
    let width = world.width();
    let mut seen = vec![false; (width * world.height()) as usize];
    let mut queue = vec![start];
    while let Some(at) = queue.pop() {
        if !world.bounds().contains(at.x, at.y) || !open(world, at.x, at.y) {
            continue;
        }
        let index = (at.y * width + at.x) as usize;
        if std::mem::replace(&mut seen[index], true) {
            continue;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            queue.push(IVec2 {
                x: at.x + dx,
                y: at.y + dy,
            });
        }
    }
    seen
}

#[test]
fn the_hall_spans_the_whole_map() {
    each_map(|size, seed, world| {
        let width = world.width();
        let inner = CAVERN_MARGIN + WALL_REACH..width - CAVERN_MARGIN - WALL_REACH;
        let middle = width / 2;
        let start = (0..world.height())
            .find(|&y| open(world, middle, y))
            .expect("open middle column");
        let seen = reached_from(
            world,
            IVec2 {
                x: middle,
                y: start,
            },
        );
        for x in inner.clone() {
            assert!(
                (0..world.height()).any(|y| seen[(y * width + x) as usize]),
                "{size:?} {seed}: column {x} is cut off"
            );
        }
        let narrow = inner
            .filter(|&x| longest_open_run(world, x) < HEADROOM)
            .count();
        assert!(narrow <= PILLAR_COLUMNS, "{size:?} {seed}: {narrow}");
    });
}

#[test]
fn no_sea_underground() {
    for size in MapSize::ALL {
        for seed in SEEDS {
            let mut config = settings(size);
            config.map.lakes = Lakes::None;
            config.map.structures = Structures::None;
            let world = generate(&config, 2, seed);
            assert_eq!(
                world.count_in_rect(world.bounds(), |m| m == Material::Water),
                0,
                "{size:?} {seed}"
            );
        }
    }
}

#[test]
fn the_cavern_is_at_rest() {
    each_map(|size, seed, world| {
        let mut moving = world.clone();
        for _ in 0..REST_TICKS {
            moving.step();
        }
        let moved = (0..world.height())
            .flat_map(|y| (0..world.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let before = world.material(x, y);
                matches!(before.kind(), MaterialKind::Static | MaterialKind::Powder)
                    && moving.material(x, y) != before
            })
            .count();
        assert_eq!(moved, 0, "{size:?} {seed}");
    });
}

fn started(config: GameSettings, players: usize, seed: u64) -> Game {
    let world = generate(&config, players, seed);
    Game::new(config, players, &world, seed)
}

fn until_action(game: &mut Game) -> Vec<(u64, GameEvent)> {
    let mut events = Vec::new();
    for _ in 0..SETTLE_LIMIT {
        if game.phase() == Phase::Action {
            break;
        }
        game.step(&TickInput::default());
        let tick = game.tick();
        events.extend(game.drain_events().into_iter().map(|event| (tick, event)));
    }
    assert_eq!(game.phase(), Phase::Action);
    events
}

fn assert_firm_ground(game: &Game, seed: u64) {
    let world = game.world();
    let (first, last) = game.play_bounds();
    for unit in game.units() {
        let rect = unit.rect();
        assert!(unit.alive, "{seed} unit {}", unit.id);
        assert_eq!(unit.motion, Motion::Grounded, "{seed} unit {}", unit.id);
        assert!(!unit.floating(), "{seed} unit {}", unit.id);
        assert!(rect.min_x >= first && rect.max_x <= last, "{seed} {rect:?}");
        let below = IRect::new(rect.min_x, rect.max_y + 1, rect.max_x, rect.max_y + 1);
        assert!(world.rect_blocked(below), "{seed} unit {}", unit.id);
        assert_eq!(
            world.count_in_rect(rect, |m| matches!(m, Material::Water | Material::Lava)),
            0,
            "{seed} unit {}",
            unit.id
        );
    }
}

fn arrivals(events: &[(u64, GameEvent)]) -> Vec<(u64, u8)> {
    events
        .iter()
        .filter_map(|(tick, event)| match *event {
            GameEvent::Arrived { unit } => Some((*tick, unit)),
            _ => None,
        })
        .collect()
}

#[test]
fn everyone_arrives_on_firm_ground() {
    for seed in SEEDS {
        let config = GameSettings {
            units_per_player: 4,
            max_players: 8,
            ..settings(MapSize::Small)
        };
        let mut game = started(config, 8, seed);
        let events = until_action(&mut game);
        let mut ids: Vec<u8> = arrivals(&events).iter().map(|&(_, unit)| unit).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..32).collect::<Vec<u8>>(), "{seed}");
        assert_eq!(game.units().len(), 32);
        assert_firm_ground(&game, seed);
    }
}

#[test]
fn units_arrive_one_after_another_and_apart() {
    for seed in SEEDS {
        let config = settings(MapSize::Small);
        let mut game = started(config, 2, seed);
        let events = until_action(&mut game);
        let drop = events
            .iter()
            .find(|(_, event)| *event == GameEvent::PhaseChanged(Phase::Drop))
            .map(|&(tick, _)| tick)
            .expect("drop phase");
        let expected: Vec<(u64, u8)> = (0..4)
            .map(|id| (drop + ARRIVAL_FIRST + u64::from(id) * ARRIVAL_STEP + 1, id))
            .collect();
        assert_eq!(arrivals(&events), expected, "{seed}");
        for (index, unit) in game.units().iter().enumerate() {
            for other in &game.units()[index + 1..] {
                let gap = (unit.center().x - other.center().x).abs();
                assert!(gap >= SPACING, "{seed}: {gap}");
            }
        }
        assert!(game.flyovers().is_empty(), "{seed}");
    }
}

#[test]
fn units_stay_aboard_until_they_arrive() {
    let mut game = started(settings(MapSize::Small), 2, 3);
    for _ in 0..SETTLE_LIMIT {
        if game.phase() == Phase::Drop && !game.units().is_empty() {
            break;
        }
        game.step(&TickInput::default());
    }
    assert!(
        game.units()
            .iter()
            .all(|unit| unit.motion == Motion::Aboard)
    );
}

fn skipping(game: &Game) -> TickInput {
    if matches!(game.phase(), Phase::TurnIntro | Phase::Action) {
        TickInput {
            commands: vec![Command::SkipTurn],
            ..TickInput::default()
        }
    } else {
        TickInput::default()
    }
}

struct Match {
    events: Vec<GameEvent>,
    finished: bool,
}

fn bot_match(seed: u64) -> Match {
    let config = GameSettings {
        units_per_player: 1,
        rounds_to_win: 2,
        crates: CrateRate::Frequent,
        unit_hp: 40,
        ..settings(MapSize::Small)
    };
    let mut game = started(config, 2, seed);
    let mut bots = [
        Bot::new(0, BotLevel::Fort, seed),
        Bot::new(1, BotLevel::Moyen, seed + 1),
    ];
    let mut events = Vec::new();
    for _ in 0..TICK_LIMIT {
        if game.phase() == Phase::MatchOver {
            break;
        }
        let input = game
            .active_player()
            .map(|player| bots[usize::from(player)].input(&game))
            .unwrap_or_default();
        game.step(&input);
        events.extend(game.drain_events());
    }
    Match {
        finished: game.phase() == Phase::MatchOver,
        events,
    }
}

#[test]
fn bots_finish_a_cavern_match() {
    for seed in GAME_SEEDS {
        let outcome = bot_match(seed);
        assert!(outcome.finished, "{seed}");
    }
}

#[test]
fn no_plane_ever_flies_underground() {
    for seed in GAME_SEEDS {
        let outcome = bot_match(seed);
        assert!(
            !outcome
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::FlyoverStarted { .. })),
            "{seed}"
        );
        assert!(
            outcome
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::Arrived { .. })),
            "{seed}"
        );
    }
}

const PLANE_WEAPONS: [WeaponKind; 3] = [
    WeaponKind::Airstrike,
    WeaponKind::AtomicBomb,
    WeaponKind::Napalm,
];

#[test]
fn plane_weapons_are_locked_underground() {
    let config = GameSettings {
        units_per_player: 1,
        ..settings(MapSize::Small)
    };
    assert!(config.is_underground());
    for weapon in WeaponKind::ALL {
        assert_eq!(
            config.allows(weapon),
            !PLANE_WEAPONS.contains(&weapon),
            "{weapon:?}"
        );
    }
    assert_eq!(config.sanitized().ammo, GameSettings::default().ammo);
    let mut game = started(config, 2, 5);
    until_action(&mut game);
    let unit = game.active_unit().expect("active unit");
    assert_ne!(game.ammo(unit, WeaponKind::Rocket), 0);
    for weapon in PLANE_WEAPONS {
        assert_eq!(game.ammo(unit, weapon), 0, "{weapon:?}");
        let before = game.selected_weapon();
        game.step(&TickInput {
            commands: vec![Command::SelectWeapon(weapon)],
            ..TickInput::default()
        });
        assert_eq!(game.selected_weapon(), before, "{weapon:?}");
    }
    game.forfeit(0);
    for _ in 0..SETTLE_LIMIT {
        if game.round() == 2 && game.phase() == Phase::Action {
            break;
        }
        game.step(&TickInput::default());
    }
    assert_eq!(game.round(), 2);
    for weapon in PLANE_WEAPONS {
        assert_eq!(game.ammo(0, weapon), 0, "{weapon:?}");
    }
}

#[test]
fn a_drawn_map_keeps_its_planes_and_its_seasons() {
    let drawn = GameSettings {
        terrain: TerrainMode::Drawn,
        ..settings(MapSize::Small)
    };
    assert!(!drawn.is_underground());
    assert!(PLANE_WEAPONS.iter().all(|&weapon| drawn.allows(weapon)));
    assert_eq!(drawn.sea_margin(), 0);
}

#[test]
fn seasons_are_off_underground() {
    let config = GameSettings {
        seasons: SeasonMode::Auto,
        ..settings(MapSize::Small)
    };
    assert_eq!(config.sanitized().seasons, SeasonMode::Off);
    assert_eq!(config.sanitized().map, config.map);
}

struct Crates {
    arrived: Vec<(i32, i32, CrateKind)>,
}

fn crate_turns(seed: u64) -> (Game, Crates) {
    let config = GameSettings {
        crates: CrateRate::Frequent,
        units_per_player: 1,
        ..settings(MapSize::Small)
    };
    let mut game = started(config, 2, seed);
    let mut arrived = Vec::new();
    let mut turns = 0;
    for _ in 0..TICK_LIMIT {
        let input = skipping(&game);
        game.step(&input);
        for event in game.drain_events() {
            match event {
                GameEvent::CrateArrived { x, y, kind } => {
                    let supply = game
                        .crates()
                        .iter()
                        .find(|supply| supply.center() == IVec2 { x, y })
                        .expect("crate where announced");
                    assert!(supply.grounded, "{seed}");
                    let rect = supply.rect();
                    let below = IRect::new(rect.min_x, rect.max_y + 1, rect.max_x, rect.max_y + 1);
                    assert!(game.world().rect_blocked(below), "{seed}");
                    assert_eq!(
                        game.world()
                            .count_in_rect(rect, |m| matches!(m, Material::Water | Material::Lava)),
                        0,
                        "{seed}"
                    );
                    arrived.push((x, y, kind));
                }
                GameEvent::TurnStarted { .. } => turns += 1,
                GameEvent::FlyoverStarted { .. } => panic!("{seed}: a plane flew"),
                _ => {}
            }
        }
        if turns >= CRATE_TURNS {
            break;
        }
    }
    (game, Crates { arrived })
}

#[test]
fn crates_arrive_by_teleport() {
    for seed in GAME_SEEDS {
        let (_, crates) = crate_turns(seed);
        assert!(!crates.arrived.is_empty(), "{seed}");
    }
}

#[test]
fn crates_never_hold_a_locked_weapon() {
    let mut ammo_crates = 0;
    for seed in SEEDS {
        let (_, crates) = crate_turns(seed);
        for (_, _, kind) in crates.arrived {
            if let CrateKind::Ammo(weapon) = kind {
                assert!(!PLANE_WEAPONS.contains(&weapon), "{seed} {weapon:?}");
                ammo_crates += 1;
            }
        }
    }
    assert!(ammo_crates > 40, "{ammo_crates}");
}

#[test]
fn shots_stop_at_the_ceiling() {
    let config = settings(MapSize::Small);
    for seed in GAME_SEEDS {
        let world = generate(&config, 2, seed);
        let x = world.width() / 2;
        let y = 20
            + (0..world.height())
                .find(|&y| open(&world, x, y))
                .expect("open cell");
        let mut shot = Projectile {
            weapon: WeaponKind::Rocket,
            owner: 0,
            pos: sf_core::FxVec2::from_ints(x, y),
            vel: sf_core::FxVec2::from_ints(0, -6),
            age: 0,
            fuse: None,
            load: Load::Weapon,
            homing: None,
            hunted: None,
        };
        let outcome = (0..200)
            .map(|_| step_projectile(&mut shot, &world, &[], 0))
            .find(|step| *step != ProjectileStep::Flying);
        let Some(ProjectileStep::Impact(at)) = outcome else {
            panic!("{seed}: {outcome:?}");
        };
        assert!(at.y < y && at.y > 0, "{seed}: {at:?}");
    }
}
