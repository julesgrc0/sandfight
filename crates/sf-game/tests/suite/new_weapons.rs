use crate::support::{
    calm_settings, fill, flat_map, flat_map_of, held, idle, step_until, to_phase,
};
use sf_core::{FxVec2, IRect, IVec2};
use sf_game::tuning::{
    ACID_DAMAGE, CLONE_MAX_TICKS, CLONE_MIN_TICKS, CLONE_STUCK_TICKS, MAX_HP, POWER_TICKS,
    RESOLVE_MAX_TICKS,
};
use sf_game::{
    Buttons, Command, CrateKind, CrateRate, DevCommand, Facing, Game, GameEvent, GameSettings,
    MapSize, Motion, Phase, TickInput, Unit, Walker, WeaponKind, clone_ticks, sight_line, xray_end,
    xray_targets,
};
use sf_sim::{Material, World};

const GROUND_OFFSET: i32 = 70;
const XRAY_DAMAGE: i32 = 35;

fn settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        ..calm_settings()
    }
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn skip_to_unit(game: &mut Game, unit: u8) {
    for _ in 0..game.units().len() {
        if game.active_unit() == Some(unit) {
            return;
        }
        let current = game.active_unit();
        game.step(&command(Command::SkipTurn));
        assert!(step_until(game, 5000, |game| {
            game.phase() == Phase::Action && game.active_unit() != current
        }));
    }
    assert_eq!(game.active_unit(), Some(unit));
}

fn armed_game(settings: GameSettings, map: &World, xs: &[i32], weapon: WeaponKind) -> Game {
    let spawns: Vec<IVec2> = xs.iter().map(|&x| IVec2 { x, y: 0 }).collect();
    let mut game = Game::with_spawns(settings, 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    skip_to_unit(&mut game, 0);
    game.step(&command(Command::SelectWeapon(weapon)));
    assert_eq!(game.selected_weapon(), weapon);
    game.drain_events();
    game
}

fn resolve(game: &mut Game) -> Vec<GameEvent> {
    let mut events = game.drain_events();
    for _ in 0..3000 {
        if game.phase() == Phase::TurnIntro {
            break;
        }
        game.step(&idle());
        events.extend(game.drain_events());
    }
    assert_eq!(game.phase(), Phase::TurnIntro);
    events
}

fn beam(game: &mut Game) -> Vec<GameEvent> {
    game.step(&held(Buttons::FIRE));
    resolve(game)
}

fn throw(game: &mut Game, aim_ticks: u32, power_ticks: u32) -> Vec<GameEvent> {
    for _ in 0..aim_ticks {
        game.step(&held(Buttons::UP));
    }
    for _ in 0..power_ticks {
        game.step(&held(Buttons::FIRE));
    }
    game.step(&idle());
    resolve(game)
}

fn damaged(events: &[GameEvent], victim: u8) -> Vec<Option<u8>> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::UnitDamaged { unit, by, .. } if unit == victim => Some(by),
            _ => None,
        })
        .collect()
}

fn explosions(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::Explosion { .. }))
        .count()
}

fn fragmentations(events: &[GameEvent]) -> Vec<IVec2> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::Fragmented { x, y } => Some(IVec2 { x, y }),
            _ => None,
        })
        .collect()
}

fn rock_cells(world: &World) -> usize {
    (0..world.height())
        .flat_map(|y| (0..world.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| world.material(x, y) == Material::Rock)
        .count()
}

fn walled_map() -> World {
    let mut map = flat_map();
    let top = map.height() - GROUND_OFFSET;
    fill(
        &mut map,
        IRect::new(150, top - 30, 189, top - 1),
        Material::Rock,
    );
    map
}

fn crater(game: &Game) -> (i32, i32) {
    let world = game.world();
    let top = world.height() - GROUND_OFFSET;
    let dug: Vec<(i32, i32)> = (top..world.height())
        .flat_map(|y| (0..world.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| world.material(x, y) != Material::Rock)
        .collect();
    let first = dug.iter().map(|cell| cell.0).min().expect("a crater");
    let last = dug.iter().map(|cell| cell.0).max().expect("a crater");
    let bottom = dug.iter().map(|cell| cell.1).max().expect("a crater");
    (last - first + 1, bottom - top + 1)
}

fn lob(weapon: WeaponKind) -> (Game, Vec<GameEvent>) {
    let mut game = armed_game(settings(), &flat_map(), &[200, 420], weapon);
    let events = throw(&mut game, 90, 15);
    (game, events)
}

#[test]
fn the_xray_crosses_rock() {
    let mut game = armed_game(settings(), &walled_map(), &[100, 250], WeaponKind::XRay);
    let before = game.units()[1].hp;
    beam(&mut game);
    assert_eq!(game.units()[1].hp, before - XRAY_DAMAGE);
}

#[test]
fn the_xray_hits_everyone_on_the_line_once() {
    let squads = GameSettings {
        units_per_player: 2,
        ..settings()
    };
    let mut game = armed_game(squads, &flat_map(), &[60, 160, 260, 360], WeaponKind::XRay);
    let events = beam(&mut game);
    assert!(damaged(&events, 0).is_empty());
    for victim in 1..4 {
        assert_eq!(damaged(&events, victim), [Some(0)], "unit {victim}");
    }
}

#[test]
fn the_xray_reaches_the_far_edge() {
    let large = GameSettings {
        map_size: MapSize::Huge,
        ..settings()
    };
    let map = flat_map_of((1600, 648));
    let mut game = armed_game(large, &map, &[4, 1590], WeaponKind::XRay);
    let events = beam(&mut game);
    assert_eq!(damaged(&events, 1), [Some(0)]);
}

#[test]
fn the_xray_leaves_the_terrain_intact() {
    let mut game = armed_game(settings(), &walled_map(), &[100, 250], WeaponKind::XRay);
    let before = rock_cells(game.world());
    let events = beam(&mut game);
    assert_eq!(rock_cells(game.world()), before);
    assert_eq!(explosions(&events), 0);
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::Beam { unit: 0, .. }))
    );
}

#[test]
fn a_frag_grenade_spreads_wider_than_a_grenade() {
    let (plain, _) = lob(WeaponKind::Grenade);
    let (frag, _) = lob(WeaponKind::FragGrenade);
    let (plain_width, plain_depth) = crater(&plain);
    let (frag_width, frag_depth) = crater(&frag);
    assert!(frag_width >= plain_width * 2, "{frag_width} {plain_width}");
    assert!(frag_depth <= plain_depth, "{frag_depth} {plain_depth}");
}

#[test]
fn shards_never_split_again() {
    let (_, events) = lob(WeaponKind::FragGrenade);
    assert_eq!(fragmentations(&events).len(), 1);
    assert_eq!(explosions(&events), 9);
}

#[test]
fn shards_credit_the_thrower() {
    let mut game = armed_game(
        settings(),
        &flat_map(),
        &[200, 244],
        WeaponKind::FragGrenade,
    );
    let events = throw(&mut game, 90, 15);
    let hits = damaged(&events, 1);
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&by| by == Some(0)), "{hits:?}");
}

#[test]
fn a_frag_grenade_at_the_map_edge_is_safe() {
    let mut edge = armed_game(settings(), &flat_map(), &[0, 300], WeaponKind::FragGrenade);
    edge.step(&held(Buttons::LEFT));
    let events = throw(&mut edge, 90, 15);
    let split = fragmentations(&events);
    assert_eq!(split.len(), 1);
    assert!(split[0].x < 8, "{split:?}");

    let mut map = flat_map();
    let (top, bottom) = (map.height() - GROUND_OFFSET, map.height() - 1);
    fill(&mut map, IRect::new(0, top, 8, bottom), Material::Empty);
    let mut corner = armed_game(settings(), &map, &[9, 300], WeaponKind::FragGrenade);
    corner.step(&held(Buttons::LEFT));
    let events = throw(&mut corner, 0, 2);
    let split = fragmentations(&events);
    assert_eq!(split.len(), 1);
    assert!(split[0].x < 8 && split[0].y > bottom - 8, "{split:?}");
}

#[test]
fn the_xray_sight_crosses_rock() {
    let game = armed_game(settings(), &walled_map(), &[100, 250], WeaponKind::XRay);
    let shooter = &game.units()[0];
    let (from, full) = sight_line(&game, shooter, None);
    assert_eq!(
        full,
        IVec2 {
            x: game.world().width() - 1,
            y: from.y
        }
    );
    let (_, short) = sight_line(&game, shooter, Some(100));
    assert_eq!(
        short,
        IVec2 {
            x: from.x + 100,
            y: from.y
        }
    );
}

#[test]
fn the_xray_stops_at_every_edge() {
    let world = flat_map();
    let from = IVec2 { x: 10, y: 20 };
    let end = |x, y| xray_end(&world, from, FxVec2::from_ints(x, y));
    assert_eq!(end(0, -1), IVec2 { x: 10, y: 0 });
    assert_eq!(
        end(0, 1),
        IVec2 {
            x: 10,
            y: world.height() - 1
        }
    );
    assert_eq!(end(-1, 0), IVec2 { x: 0, y: 20 });
    assert_eq!(
        end(1, 0),
        IVec2 {
            x: world.width() - 1,
            y: 20
        }
    );
    let corner = IVec2 { x: 0, y: 0 };
    assert_eq!(xray_end(&world, corner, FxVec2::from_ints(-1, 0)), corner);
}

#[test]
fn the_xray_ignores_the_dead_and_the_passengers() {
    let mut units: Vec<Unit> = (0..4u8)
        .map(|id| {
            let top_left = IVec2 {
                x: i32::from(id) * 20,
                y: 10,
            };
            Unit::new(id, id, top_left, 100)
        })
        .collect();
    units[1].alive = false;
    units[2].motion = Motion::Aboard;
    let (from, to) = (units[0].center(), IVec2 { x: 200, y: 14 });
    assert_eq!(xray_targets(&units, 0, from, to), [3]);
}

fn sturdy_squads() -> GameSettings {
    GameSettings {
        units_per_player: 2,
        unit_hp: MAX_HP,
        ..settings()
    }
}

fn drop_bomb(game: &mut Game, target: IVec2) {
    game.step(&command(Command::SetTarget(target)));
    game.step(&held(Buttons::FIRE));
}

fn until_turn_end(game: &mut Game) -> Vec<GameEvent> {
    let mut events = game.drain_events();
    for _ in 0..3000 {
        if over(&events) {
            return events;
        }
        game.step(&idle());
        events.extend(game.drain_events());
    }
    panic!("the turn never ended");
}

fn over(events: &[GameEvent]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            GameEvent::TurnStarted { .. } | GameEvent::RoundOver { .. }
        )
    })
}

fn until_impact(game: &mut Game) -> (IVec2, Vec<GameEvent>) {
    let mut events = game.drain_events();
    for _ in 0..3000 {
        game.step(&idle());
        let fresh = game.drain_events();
        let at = impacts(&fresh).first().copied();
        events.extend(fresh);
        if let Some(at) = at {
            return (at, events);
        }
    }
    panic!("the bomb never landed");
}

fn impacts(events: &[GameEvent]) -> Vec<IVec2> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::AtomicImpact { x, y } => Some(IVec2 { x, y }),
            _ => None,
        })
        .collect()
}

fn amounts(events: &[GameEvent], victim: u8) -> Vec<i32> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::UnitDamaged { unit, amount, .. } if unit == victim => Some(amount),
            _ => None,
        })
        .collect()
}

fn acid_cells(world: &World) -> u32 {
    world.count_in_rect(world.bounds(), |material| material == Material::Acid)
}

fn above_ground(world: &World, x: i32) -> IVec2 {
    IVec2 {
        x,
        y: world.height() - GROUND_OFFSET - 5,
    }
}

fn near_miss() -> Game {
    let mut game = armed_game(
        sturdy_squads(),
        &flat_map(),
        &[40, 440, 258, 278],
        WeaponKind::AtomicBomb,
    );
    let target = above_ground(game.world(), 240);
    drop_bomb(&mut game, target);
    game
}

#[test]
fn a_direct_hit_kills_a_full_health_unit() {
    let mut game = armed_game(
        sturdy_squads(),
        &flat_map(),
        &[60, 130, 300, 420],
        WeaponKind::AtomicBomb,
    );
    assert_eq!(game.units()[2].hp, MAX_HP);
    let target = game.units()[2].center();
    drop_bomb(&mut game, target);
    let (_, events) = until_impact(&mut game);
    let hit = events
        .iter()
        .position(|event| {
            *event
                == GameEvent::UnitDamaged {
                    unit: 2,
                    amount: MAX_HP,
                    by: Some(0),
                }
        })
        .expect("direct hit");
    assert_eq!(
        events[hit + 1],
        GameEvent::UnitDied {
            unit: 2,
            by: Some(0)
        }
    );
    assert_eq!(amounts(&events, 2), [MAX_HP]);
    assert!(!game.units()[2].alive);
}

#[test]
fn a_bomb_on_the_shooter_can_draw_the_round() {
    let mut game = armed_game(settings(), &flat_map(), &[240, 248], WeaponKind::AtomicBomb);
    let hp = game.units()[0].hp;
    let target = game.units()[0].center();
    drop_bomb(&mut game, target);
    let events = until_turn_end(&mut game);
    assert_eq!(amounts(&events, 0), [hp]);
    for victim in [0, 1] {
        let deaths = events
            .iter()
            .filter(|event| matches!(event, GameEvent::UnitDied { unit, .. } if *unit == victim))
            .count();
        assert_eq!(deaths, 1);
    }
    assert!(events.contains(&GameEvent::RoundOver { winner: None }));
}

#[test]
fn a_near_miss_hurts_by_distance() {
    let mut game = near_miss();
    let (at, events) = until_impact(&mut game);
    assert_eq!(at.x, 240);
    let near = amounts(&events, 2);
    let far = amounts(&events, 3);
    assert_eq!((near.len(), far.len()), (1, 1), "{near:?} {far:?}");
    assert!(near[0] > far[0] && far[0] > 0, "{near:?} {far:?}");
    assert!(game.units()[2].alive && game.units()[3].alive);
}

#[test]
fn acid_remains_after_the_blast() {
    let mut game = near_miss();
    until_impact(&mut game);
    assert!(acid_cells(game.world()) > 600);
    for _ in 0..60 {
        game.step(&idle());
    }
    assert!(acid_cells(game.world()) > 0);
}

#[test]
fn acid_damage_is_credited_to_the_bomber() {
    let mut game = near_miss();
    let (_, mut events) = until_impact(&mut game);
    let mut burns = Vec::new();
    for _ in 0..3000 {
        if over(&events) {
            break;
        }
        game.step(&idle());
        events = game.drain_events();
        for event in &events {
            if let GameEvent::UnitDamaged { unit, amount, by } = *event {
                let around = game.units()[usize::from(unit)].rect().expand(1);
                let soaked = game
                    .world()
                    .count_in_rect(around, |material| material == Material::Acid);
                if amount == ACID_DAMAGE && soaked > 0 {
                    burns.push(by);
                }
            }
        }
    }
    assert!(!burns.is_empty());
    assert!(burns.iter().all(|&by| by == Some(0)), "{burns:?}");
}

#[test]
fn the_bomber_drops_over_the_target() {
    let huge = GameSettings {
        map_size: MapSize::Huge,
        ..settings()
    };
    let cases = [
        (settings(), flat_map(), [100, 300], [3, 240, 476]),
        (huge, flat_map_of((1600, 648)), [400, 1200], [3, 800, 1596]),
    ];
    for (settings, map, spawns, targets) in cases {
        for x in targets {
            let mut game = armed_game(settings.clone(), &map, &spawns, WeaponKind::AtomicBomb);
            let target = above_ground(game.world(), x);
            drop_bomb(&mut game, target);
            let (at, _) = until_impact(&mut game);
            assert_eq!(at.x, x);
        }
    }
}

#[test]
fn a_bomb_at_the_map_corner_is_safe() {
    let map = flat_map();
    let right = IVec2 {
        x: map.width() - 1,
        y: map.height() - 1,
    };
    for target in [IVec2 { x: 0, y: 0 }, right] {
        let mut game = armed_game(settings(), &map, &[100, 300], WeaponKind::AtomicBomb);
        drop_bomb(&mut game, target);
        let events = until_turn_end(&mut game);
        let landed = impacts(&events);
        assert_eq!(landed.len(), 1, "{target:?}");
        assert_eq!(landed[0].x, target.x);
    }
}

#[test]
fn the_turn_waits_for_the_bomber() {
    let huge = GameSettings {
        map_size: MapSize::Huge,
        retreat_seconds: 0,
        ..settings()
    };
    let map = flat_map_of((1600, 648));
    let mut game = armed_game(huge, &map, &[400, 1200], WeaponKind::AtomicBomb);
    let target = above_ground(game.world(), 1596);
    drop_bomb(&mut game, target);
    assert!(step_until(&mut game, 5, |game| game.phase() == Phase::Resolve));
    assert!(!step_until(&mut game, RESOLVE_MAX_TICKS, |game| {
        !game.projectiles().is_empty()
    }));
    let events = until_turn_end(&mut game);
    assert_eq!(impacts(&events).len(), 1);
}

const CLONE_RADIUS: i32 = 12;
const FLAT_TOP: i32 = 200;

fn send_clone(game: &mut Game, power_ticks: u32) -> Vec<GameEvent> {
    for _ in 0..power_ticks {
        game.step(&held(Buttons::FIRE));
    }
    if power_ticks < POWER_TICKS {
        game.step(&idle());
    }
    assert_eq!(game.walkers().len(), 1);
    game.drain_events()
}

fn clone_game(map: &World, xs: &[i32]) -> Game {
    armed_game(settings(), map, xs, WeaponKind::Clone)
}

fn walker(game: &Game) -> &Walker {
    &game.walkers()[0]
}

fn column(game: &Game) -> i32 {
    walker(game).body.center().x
}

fn until_gone(game: &mut Game) -> (i32, Vec<GameEvent>) {
    let mut last = column(game);
    let mut events = Vec::new();
    for _ in 0..CLONE_MAX_TICKS + 5 {
        if game.walkers().is_empty() {
            return (last, events);
        }
        last = column(game);
        game.step(&idle());
        events.extend(game.drain_events());
    }
    panic!("the clone never exploded");
}

fn blasts(events: &[GameEvent]) -> Vec<i32> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::Explosion { radius, .. } => Some(radius),
            _ => None,
        })
        .collect()
}

#[test]
fn more_power_walks_longer() {
    assert_eq!(clone_ticks(0), CLONE_MIN_TICKS);
    assert_eq!(clone_ticks(POWER_TICKS), CLONE_MAX_TICKS);
    assert_eq!(clone_ticks(POWER_TICKS + 50), CLONE_MAX_TICKS);
    assert_eq!((CLONE_MIN_TICKS, CLONE_MAX_TICKS), (60, 480));
    assert!((0..POWER_TICKS).all(|power| clone_ticks(power) < clone_ticks(power + 1)));
    let reach = |power_ticks: u32| {
        let mut game = clone_game(&flat_map(), &[100, 420]);
        let events = send_clone(&mut game, power_ticks);
        assert!(events.contains(&GameEvent::CloneSpawned { unit: 0 }));
        assert!(game.projectiles().is_empty());
        assert_eq!(game.ammo(0, WeaponKind::Clone), 0);
        until_gone(&mut game).0
    };
    assert!(reach(POWER_TICKS) > reach(10) + 50);
}

#[test]
fn the_clone_walks_over_small_steps() {
    for height in 1..=3 {
        let mut map = flat_map();
        fill(
            &mut map,
            IRect::new(130, FLAT_TOP - height, 479, FLAT_TOP - 1),
            Material::Rock,
        );
        let mut game = clone_game(&map, &[100, 40]);
        send_clone(&mut game, POWER_TICKS);
        assert!(step_until(&mut game, 300, |game| {
            assert!(walker(game).stuck < CLONE_STUCK_TICKS);
            column(game) > 150
        }));
        assert_eq!(walker(&game).body.rect().max_y, FLAT_TOP - height - 1);
    }
}

fn pit_map() -> World {
    let mut map = flat_map();
    for (first, last) in [(150, 194), (216, 260)] {
        fill(
            &mut map,
            IRect::new(first, FLAT_TOP - 4, last, FLAT_TOP - 1),
            Material::Rock,
        );
    }
    map
}

#[test]
fn the_clone_jumps_when_stuck() {
    let mut game = clone_game(&pit_map(), &[200, 420]);
    send_clone(&mut game, POWER_TICKS);
    assert!(step_until(&mut game, 200, |game| {
        walker(game).stuck == CLONE_STUCK_TICKS
    }));
    assert!(walker(&game).body.vel.y >= sf_core::Fx::ZERO);
    assert_eq!(walker(&game).body.motion, Motion::Grounded);
    game.step(&idle());
    assert!(walker(&game).body.vel.y < sf_core::Fx::ZERO);
    assert_eq!(walker(&game).stuck, 0);
}

#[test]
fn the_clone_climbs_a_wall_without_jumping() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(130, FLAT_TOP - 30, 479, FLAT_TOP - 1),
        Material::Rock,
    );
    let mut game = clone_game(&map, &[100, 40]);
    send_clone(&mut game, POWER_TICKS);
    assert!(step_until(&mut game, 300, |game| {
        walker(game).body.motion == Motion::Climbing
    }));
    let start = walker(&game).body.center().y;
    let mut height = start;
    while walker(&game).body.motion == Motion::Climbing {
        game.step(&idle());
        assert!(walker(&game).stuck < CLONE_STUCK_TICKS);
        assert!(walker(&game).body.center().y <= height);
        height = walker(&game).body.center().y;
    }
    assert!(start - height >= 20, "climbed {}", start - height);
}

fn watch_facing(game: &mut Game, facing: Facing) -> bool {
    let mut burnt = false;
    while !game.walkers().is_empty() {
        assert_eq!(walker(game).body.facing, facing);
        burnt |= walker(game).body.burning();
        game.step(&idle());
    }
    burnt
}

#[test]
fn the_clone_never_turns_back() {
    for (facing, turn) in [
        (Facing::Right, Buttons::RIGHT),
        (Facing::Left, Buttons::LEFT),
    ] {
        let mut map = flat_map();
        for first in [150, 300] {
            fill(
                &mut map,
                IRect::new(first, FLAT_TOP, first + 29, FLAT_TOP + 5),
                Material::Acid,
            );
        }
        let mut game = clone_game(&map, &[230, 440]);
        game.step(&held(turn));
        assert_eq!(game.units()[0].facing, facing);
        send_clone(&mut game, POWER_TICKS);
        watch_facing(&mut game, facing);
    }
}

#[test]
fn a_burning_clone_keeps_its_heading() {
    for (facing, turn) in [
        (Facing::Right, Buttons::RIGHT),
        (Facing::Left, Buttons::LEFT),
    ] {
        let mut game = clone_game(&flat_map(), &[230, 440]);
        game.step(&held(turn));
        send_clone(&mut game, POWER_TICKS);
        for _ in 0..100 {
            game.step(&idle());
        }
        let ahead = IVec2 {
            x: column(&game) + 8 * facing.sign(),
            y: FLAT_TOP - 3,
        };
        game.apply_dev(DevCommand::Pour {
            at: ahead,
            radius: 4,
            lava: true,
        });
        assert!(watch_facing(&mut game, facing));
    }
}

#[test]
fn the_clone_explodes_on_time() {
    let mut game = clone_game(&flat_map(), &[100, 196]);
    let mut events = send_clone(&mut game, POWER_TICKS);
    let mut ticks = 1;
    while !game.walkers().is_empty() {
        game.step(&idle());
        ticks += 1;
        events.extend(game.drain_events());
        assert!(ticks <= CLONE_MAX_TICKS + 1);
    }
    assert!(ticks.abs_diff(CLONE_MAX_TICKS) <= 1, "{ticks}");
    assert_eq!(blasts(&events), [CLONE_RADIUS]);
    assert_eq!(damaged(&events, 1), [Some(0)]);
}

#[test]
fn a_blast_sets_off_the_clone_early() {
    let mut game = clone_game(&flat_map(), &[100, 420]);
    send_clone(&mut game, POWER_TICKS);
    for _ in 0..200 {
        game.step(&idle());
    }
    game.drain_events();
    let at = walker(&game).body.center();
    game.apply_dev(DevCommand::Explode { at, radius: 40 });
    assert!(!walker(&game).body.alive);
    assert_eq!(blasts(&game.drain_events()), [40]);
    game.step(&idle());
    assert!(game.walkers().is_empty());
    assert_eq!(blasts(&game.drain_events()), [CLONE_RADIUS]);
}

#[test]
fn the_turn_waits_for_the_clone() {
    let hasty = GameSettings {
        retreat_seconds: 0,
        ..settings()
    };
    let mut game = armed_game(hasty, &flat_map(), &[100, 420], WeaponKind::Clone);
    send_clone(&mut game, POWER_TICKS);
    assert!(step_until(&mut game, 5, |game| game.phase() == Phase::Resolve));
    let events = until_turn_end(&mut game);
    assert_eq!(blasts(&events), [CLONE_RADIUS]);
    assert!(game.walkers().is_empty());
}

#[test]
fn a_clone_does_not_keep_a_dead_team_alive() {
    let mut game = clone_game(&flat_map(), &[100, 420]);
    send_clone(&mut game, POWER_TICKS);
    game.forfeit(0);
    assert_eq!(game.walkers().len(), 1);
    let events = until_turn_end(&mut game);
    assert_eq!(blasts(&events), [CLONE_RADIUS]);
    assert!(events.contains(&GameEvent::RoundOver { winner: Some(1) }));
}

#[test]
fn a_clone_ignores_crates_and_mines() {
    let mut game = clone_game(&flat_map(), &[100, 420]);
    game.place_mine(
        IVec2 {
            x: 140,
            y: FLAT_TOP - 1,
        },
        1,
    );
    game.apply_dev(DevCommand::SpawnCrate {
        at: IVec2 {
            x: 160,
            y: FLAT_TOP - 3,
        },
        kind: CrateKind::Health,
    });
    send_clone(&mut game, POWER_TICKS);
    assert!(step_until(&mut game, CLONE_MAX_TICKS, |game| column(game) > 175));
    assert_eq!(game.mines().len(), 1);
    assert_eq!(game.mines()[0].fuse, None);
    assert_eq!(game.crates().len(), 1);
    assert!(!game.drain_events().iter().any(|event| matches!(
        event,
        GameEvent::CratePicked { .. } | GameEvent::MineTriggered { .. }
    )));
}
