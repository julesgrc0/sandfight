use crate::support::{calm_settings, fill, flat_map_of, held, idle, step_until, to_phase};
use sf_core::{IRect, IVec2};
use sf_game::tuning::{BUILD_RANGE, TURRET_HP, TURRET_RANGE, TURRET_ROUNDS};
use sf_game::{
    Behavior, BuildingKind, Buttons, Command, CrateRate, DevCommand, Game, GameEvent, GameSettings,
    Phase, TickInput, TimeStage, WeaponCategory, WeaponKind,
};
use sf_sim::{Material, World};

const SIZE: (i32, i32) = (600, 270);
const GROUND: i32 = 200;
const BUILDER_X: i32 = 200;
const SITE: IVec2 = IVec2 {
    x: 240,
    y: GROUND - 1,
};
const TURRET: WeaponKind = WeaponKind::Turret;

pub(crate) fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

pub(crate) fn game_on(map: &World, spawns: &[i32]) -> Game {
    let settings = GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        turn_seconds: 90,
        ..calm_settings()
    };
    let spawns: Vec<IVec2> = spawns.iter().map(|&x| IVec2 { x, y: 0 }).collect();
    let mut game = Game::with_spawns(settings, spawns.len(), map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    turn_of(&mut game, 0);
    game
}

fn built_game(spawns: &[i32]) -> Game {
    let mut game = game_on(&flat_map_of(SIZE), spawns);
    build(&mut game, SITE);
    settle(&mut game);
    assert_eq!(game.buildings().len(), 1);
    game
}

pub(crate) fn turn_of(game: &mut Game, unit: u8) {
    for _ in 0..8000 {
        if game.phase() == Phase::Action && game.active_unit() == Some(unit) {
            return;
        }
        if game.phase() == Phase::Action {
            game.step(&command(Command::SkipTurn));
        }
        game.step(&idle());
    }
    panic!("unit {unit} never played");
}

fn build(game: &mut Game, site: IVec2) {
    game.step(&command(Command::SelectWeapon(TURRET)));
    assert_eq!(game.selected_weapon(), TURRET);
    game.step(&command(Command::SetTarget(site)));
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
}

pub(crate) fn settle(game: &mut Game) {
    assert!(step_until(game, 2000, |game| game.projectiles().is_empty()
        && game.buildings().iter().all(|building| building.grounded)));
}

fn walk(game: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        game.step(&held(Buttons::RIGHT));
    }
}

fn shots(events: &[GameEvent]) -> Vec<IVec2> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::BuildingFired { to, .. } => Some(to),
            _ => None,
        })
        .collect()
}

#[test]
fn the_turret_is_the_first_building() {
    let spec = TURRET.spec();
    assert_eq!(spec.name_fr, "Tourelle");
    assert_eq!(format!("{:?}", spec.aiming), "Target");
    assert_eq!((spec.shots, spec.default_ammo), (1, 1));
    assert_eq!(TURRET.index(), 30);
    assert_eq!(TURRET.category(), WeaponCategory::Buildings);
    assert_eq!(WeaponCategory::ALL.last(), Some(&WeaponCategory::Buildings));
    assert_eq!(TURRET.behavior(), Behavior::Build(BuildingKind::Turret));
    assert_eq!(BuildingKind::Turret.size(), (11, 12));
    assert_eq!(
        (TURRET_HP, TURRET_ROUNDS, TURRET_RANGE, BUILD_RANGE),
        (60, 20, 110, 60)
    );
}

#[test]
fn a_thrown_turret_stands_on_its_foot() {
    let game = built_game(&[BUILDER_X, 500]);
    let turret = &game.buildings()[0];
    assert_eq!(turret.kind, BuildingKind::Turret);
    assert_eq!((turret.hp, turret.charges, turret.owner), (60, 20, 0));
    assert_eq!(turret.rect(), IRect::new(235, GROUND - 12, 245, GROUND - 1));
    assert_eq!(game.ammo(0, TURRET), 0);
    assert_eq!(game.world().material(240, GROUND - 2), Material::Body);
}

#[test]
fn a_blocked_site_costs_nothing() {
    let buried = IVec2 {
        x: SITE.x,
        y: GROUND + 3,
    };
    let far = IVec2 {
        x: BUILDER_X + BUILD_RANGE + 10,
        y: GROUND - 1,
    };
    let crowded = IVec2 {
        x: BUILDER_X,
        y: GROUND - 1,
    };
    for site in [buried, far, crowded] {
        let mut game = game_on(&flat_map_of(SIZE), &[BUILDER_X, 500]);
        game.drain_events();
        build(&mut game, site);
        let events = game.drain_events();
        assert!(
            events.contains(&GameEvent::BuildRefused { unit: 0 }),
            "{site:?}"
        );
        assert_eq!(game.ammo(0, TURRET), 1);
        assert_eq!(game.phase(), Phase::Action);
        assert!(game.projectiles().is_empty() && game.buildings().is_empty());
    }
}

#[test]
fn a_turret_ignores_a_still_enemy() {
    let mut game = built_game(&[BUILDER_X, 300]);
    turn_of(&mut game, 1);
    game.drain_events();
    for _ in 0..120 {
        game.step(&idle());
    }
    assert!(shots(&game.drain_events()).is_empty());
    assert_eq!(game.buildings()[0].charges, TURRET_ROUNDS);
}

#[test]
fn a_turret_shoots_the_nearest_enemy_once_someone_moves() {
    let mut game = built_game(&[BUILDER_X, 345, 300]);
    turn_of(&mut game, 1);
    game.drain_events();
    walk(&mut game, 100);
    for _ in 0..30 {
        game.step(&idle());
    }
    let events = game.drain_events();
    let aimed = shots(&events);
    assert!(aimed.len() >= 2);
    let near = game.units()[2].center();
    assert!(
        aimed.iter().all(|to| (to.x - near.x).abs() <= 3),
        "{aimed:?}"
    );
    assert!(game.units()[2].hp < 100);
    assert_eq!(game.units()[1].hp, 100);
    assert_eq!(
        usize::from(TURRET_ROUNDS - game.buildings()[0].charges),
        aimed.len()
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::BuildingHit { .. }))
    );
}

#[test]
fn a_turret_spares_its_own_camp() {
    let mut game = built_game(&[BUILDER_X, 500]);
    turn_of(&mut game, 0);
    game.drain_events();
    walk(&mut game, 60);
    assert!(shots(&game.drain_events()).is_empty());
    assert_eq!(game.units()[0].hp, 100);
}

#[test]
fn a_turret_needs_a_clear_line() {
    let mut map = flat_map_of(SIZE);
    fill(
        &mut map,
        IRect::new(265, GROUND - 40, 270, GROUND - 1),
        Material::Rock,
    );
    let mut game = game_on(&map, &[BUILDER_X, 300]);
    build(&mut game, SITE);
    settle(&mut game);
    turn_of(&mut game, 1);
    game.drain_events();
    walk(&mut game, 60);
    assert!(shots(&game.drain_events()).is_empty());
}

#[test]
fn a_turret_runs_out_of_rounds() {
    let mut game = built_game(&[BUILDER_X, 300, 320]);
    let mut expired = false;
    for _ in 0..30 {
        let enemy = if game.units()[1].alive { 1 } else { 2 };
        turn_of(&mut game, enemy);
        for step in 0..200 {
            let buttons = if (step / 15) % 2 == 0 {
                Buttons::RIGHT
            } else {
                Buttons::LEFT
            };
            game.step(&held(buttons));
        }
        expired |= game.drain_events().iter().any(|event| {
            matches!(
                event,
                GameEvent::BuildingExpired {
                    kind: BuildingKind::Turret,
                    ..
                }
            )
        });
        if expired {
            break;
        }
    }
    assert!(expired, "{:?}", game.buildings());
    assert!(game.buildings().is_empty());
}

#[test]
fn a_building_falls_with_its_ground() {
    let mut map = flat_map_of(SIZE);
    fill(
        &mut map,
        IRect::new(236, GROUND - 30, 244, GROUND - 28),
        Material::Leaves,
    );
    let mut game = game_on(&map, &[BUILDER_X, 500]);
    build(
        &mut game,
        IVec2 {
            x: 240,
            y: GROUND - 31,
        },
    );
    settle(&mut game);
    let perched = game.buildings()[0].pos.y;
    turn_of(&mut game, 0);
    game.apply_dev(DevCommand::Explode {
        at: IVec2 {
            x: 240,
            y: GROUND - 28,
        },
        radius: 8,
    });
    for _ in 0..120 {
        game.step(&idle());
    }
    settle(&mut game);
    assert!(game.buildings()[0].pos.y > perched);
    assert!(game.buildings()[0].rect().max_y >= GROUND - 4);
}

#[test]
fn explosions_wreck_a_building() {
    let mut game = built_game(&[BUILDER_X, 500]);
    turn_of(&mut game, 0);
    game.drain_events();
    for _ in 0..2 {
        game.apply_dev(DevCommand::Explode {
            at: IVec2 {
                x: 240,
                y: GROUND - 6,
            },
            radius: 12,
        });
    }
    assert!(step_until(&mut game, 200, |game| game
        .buildings()
        .is_empty()));
    assert!(game.drain_events().iter().any(|event| matches!(
        event,
        GameEvent::BuildingDestroyed {
            kind: BuildingKind::Turret,
            ..
        }
    )));
}

#[test]
fn a_dead_owner_keeps_the_building_running() {
    let mut game = built_game(&[BUILDER_X, 300, 500]);
    turn_of(&mut game, 1);
    game.forfeit(0);
    turn_of(&mut game, 1);
    game.drain_events();
    walk(&mut game, 60);
    assert!(!shots(&game.drain_events()).is_empty());
}

#[test]
fn buildings_survive_save_and_time_pill() {
    let mut game = built_game(&[BUILDER_X, 300]);
    turn_of(&mut game, 1);
    walk(&mut game, 50);
    assert!(game.buildings()[0].charges < TURRET_ROUNDS);
    let mut loaded = Game::load(&game.save()).expect("save with a turret");
    assert_eq!(loaded.buildings(), game.buildings());
    for _ in 0..200 {
        game.step(&held(Buttons::RIGHT));
        loaded.step(&held(Buttons::RIGHT));
        assert_eq!(loaded.checksum(), game.checksum());
    }

    let mut game = built_game(&[BUILDER_X, 300]);
    turn_of(&mut game, 1);
    game.step(&command(Command::SelectWeapon(WeaponKind::TimePill)));
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
    assert!(game.time_split().is_some());
    let frozen = game.buildings().to_vec();
    walk(&mut game, 60);
    assert!(game.buildings()[0].charges < frozen[0].charges);
    let mut loaded = Game::load(&game.save()).expect("split with a turret");
    game.step(&command(Command::SkipTurn));
    loaded.step(&command(Command::SkipTurn));
    assert!(step_until(&mut game, 3000, |game| game
        .time_split()
        .is_some_and(|split| split.stage == TimeStage::Second)));
    assert_eq!(game.buildings()[0].charges, frozen[0].charges);
    assert!(step_until(&mut loaded, 3000, |game| game
        .time_split()
        .is_some_and(|split| split.stage == TimeStage::Second)));
    assert_eq!(loaded.checksum(), game.checksum());
}

#[test]
fn a_kit_in_flight_survives_a_save() {
    let mut game = game_on(&flat_map_of(SIZE), &[BUILDER_X, 500]);
    build(&mut game, SITE);
    assert_eq!(game.projectiles().len(), 1);
    let mut loaded = Game::load(&game.save()).expect("kit in flight");
    settle(&mut game);
    settle(&mut loaded);
    assert_eq!(loaded.buildings(), game.buildings());
    assert_eq!(loaded.checksum(), game.checksum());
}
