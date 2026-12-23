mod support;

use proptest::prelude::*;
use sf_core::{Angle, Fx, FxVec2, IRect, IVec2, Rng};
use sf_game::path::line_walk;
use sf_game::tuning::{
    GRAPPLE_RANGE, OUTSIDE_DAMAGE, OUTSIDE_DAMAGE_TICKS, POWER_TICKS, ROPE_MAX, ROPE_MAX_ANCHORS,
    ROPE_MIN, ROPE_SLACK_MAX, SEA_MARGIN,
};
use sf_game::{
    Anchor, Buttons, Command, DevCommand, Game, GameEvent, GameSettings, MapSize, Motion, Phase,
    Rope, RopeControl, TerrainMode, TickInput, Unit, WeaponKind, hook_point, rope_center,
    sight_line, step_rope,
};
use sf_sim::{Material, World};
use support::{calm_settings, fill, flat_map, flat_map_of, held, idle, step_until, to_phase};

const PIVOT: IVec2 = IVec2 { x: 120, y: 24 };

fn sky() -> World {
    let mut world = World::new(240, 160, 11);
    fill(&mut world, IRect::new(0, 20, 239, 23), Material::Rock);
    world
}

fn blocked(world: &World, rect: IRect) -> bool {
    (rect.min_y..=rect.max_y).any(|y| {
        (rect.min_x..=rect.max_x)
            .any(|x| world.is_blocking(x, y) && world.material(x, y) != Material::Body)
    })
}

fn point(cell: IVec2) -> FxVec2 {
    FxVec2::new(
        Fx::from_int(cell.x) + Fx::HALF,
        Fx::from_int(cell.y) + Fx::HALF,
    )
}

fn hanging(x: i32, y: i32) -> (Unit, Rope) {
    let mut unit = Unit::new(0, 0, IVec2 { x, y }, 100);
    unit.motion = Motion::Roped;
    let rope = Rope {
        unit: 0,
        anchors: vec![Anchor {
            cell: PIVOT,
            hook: IVec2 {
                x: PIVOT.x,
                y: PIVOT.y - 1,
            },
            side: 0,
        }],
        length: (rope_center(&unit) - point(PIVOT)).length(),
    };
    (unit, rope)
}

fn distance(unit: &Unit, rope: &Rope) -> Fx {
    let last = rope.anchors.last().expect("anchor");
    (rope_center(unit) - point(last.cell)).length()
}

fn tick(world: &World, unit: &mut Unit, rope: &mut Rope, control: RopeControl) {
    assert!(step_rope(rope, unit, world, control));
    assert!(!blocked(world, unit.rect()), "inside terrain at {unit:?}");
    assert!(
        distance(unit, rope) <= rope.free() + Fx::from_int(2),
        "stretched: {unit:?} {rope:?}"
    );
}

#[test]
fn the_hook_grabs_the_first_solid_cell() {
    let mut world = sky();
    fill(&mut world, IRect::new(0, 16, 239, 19), Material::Rock);
    let anchor = hook_point(
        &world,
        IVec2 { x: 50, y: 100 },
        FxVec2::new(Fx::ZERO, -Fx::ONE),
    )
    .expect("hooked");
    assert_eq!(anchor.cell, IVec2 { x: 50, y: 24 });
    assert_eq!(anchor.hook, IVec2 { x: 50, y: 23 });
    assert_eq!(anchor.side, 0);
}

#[test]
fn the_hook_ignores_units() {
    let mut world = sky();
    world.stamp_body(IRect::from_pos_size(48, 60, 5, 9));
    let up = FxVec2::new(Fx::ZERO, -Fx::ONE);
    let anchor = hook_point(&world, IVec2 { x: 50, y: 100 }, up).expect("hooked");
    assert_eq!(anchor.hook, IVec2 { x: 50, y: 23 });
}

#[test]
fn the_hook_misses_beyond_its_range() {
    let mut world = World::new(240, 320, 11);
    fill(&mut world, IRect::new(0, 20, 239, 23), Material::Rock);
    let up = FxVec2::new(Fx::ZERO, -Fx::ONE);
    let edge = 23 + GRAPPLE_RANGE;
    assert!(hook_point(&world, IVec2 { x: 50, y: edge }, up).is_some());
    assert!(hook_point(&world, IVec2 { x: 50, y: edge + 1 }, up).is_none());
}

#[test]
fn the_hook_misses_outside_the_grid() {
    let world = sky();
    let right = FxVec2::new(Fx::ONE, Fx::ZERO);
    assert!(hook_point(&world, IVec2 { x: 200, y: 100 }, right).is_none());
}

#[test]
fn the_unit_swings_like_a_pendulum() {
    let world = sky();
    let (mut unit, mut rope) = hanging(66, 50);
    let mut side = -1;
    let mut reach = Fx::ZERO;
    let mut reaches = Vec::new();
    for _ in 0..600 {
        tick(&world, &mut unit, &mut rope, RopeControl::default());
        let offset = rope_center(&unit).x - point(PIVOT).x;
        if offset.signum() == -side {
            side = -side;
            reaches.push(reach);
            reach = Fx::ZERO;
        }
        reach = reach.max(offset.abs());
    }
    assert!(reaches.len() >= 4, "{reaches:?}");
    assert!(
        reaches.windows(2).all(|pair| pair[1] < pair[0]),
        "{reaches:?}"
    );
}

#[test]
fn the_rope_never_stretches() {
    let world = sky();
    let (mut unit, mut rope) = hanging(66, 50);
    let length = rope.length;
    for _ in 0..1000 {
        let right = unit.vel.x >= Fx::ZERO;
        let control = RopeControl {
            right,
            left: !right,
            ..RopeControl::default()
        };
        tick(&world, &mut unit, &mut rope, control);
        assert_eq!(rope.length, length);
    }
}

#[test]
fn the_rope_wraps_around_a_corner_and_unwinds() {
    let mut world = sky();
    fill(&mut world, IRect::new(128, 40, 132, 44), Material::Rock);
    let (mut unit, mut rope) = hanging(90, 73);
    let length = rope.length;
    let mut counts = vec![rope.anchors.len()];
    for _ in 0..200 {
        tick(&world, &mut unit, &mut rope, RopeControl::default());
        assert_eq!(rope.length, length);
        if counts.last() != Some(&rope.anchors.len()) {
            counts.push(rope.anchors.len());
        }
    }
    assert!(counts.starts_with(&[1, 2, 1]), "{counts:?}");
}

#[test]
fn climbing_into_a_ceiling_never_stretches_the_rope() {
    let mut world = sky();
    fill(&mut world, IRect::new(118, 49, 118, 50), Material::Rock);
    let (mut unit, mut rope) = hanging(118, 80);
    let control = RopeControl {
        up: true,
        ..RopeControl::default()
    };
    let start = rope.length;
    for _ in 0..200 {
        let before = rope.length;
        tick(&world, &mut unit, &mut rope, control);
        assert!(rope.length <= before, "{before:?} {:?}", rope.length);
    }
    assert!(rope.length < start);
    assert!(unit.rect().min_y >= 51);
    let mut reach = |control: RopeControl| {
        let mut span = (unit.pos.x, unit.pos.x);
        for _ in 0..120 {
            tick(&world, &mut unit, &mut rope, control);
            span = (span.0.min(unit.pos.x), span.1.max(unit.pos.x));
        }
        span
    };
    let left = reach(RopeControl {
        left: true,
        ..RopeControl::default()
    });
    let right = reach(RopeControl {
        right: true,
        ..RopeControl::default()
    });
    assert!(left.0 < Fx::from_int(116), "{left:?}");
    assert!(right.1 > Fx::from_int(130), "{right:?}");
}

fn roofed_map() -> World {
    let mut world = flat_map();
    fill(&mut world, IRect::new(100, 100, 380, 103), Material::Rock);
    world
}

fn rope_settings() -> GameSettings {
    let mut settings = GameSettings {
        units_per_player: 1,
        ..calm_settings()
    };
    settings.ammo[WeaponKind::Grapple.index()] = 2;
    settings
}

fn action_game(settings: GameSettings, world: &World, first_x: i32, second_x: i32) -> Game {
    let spawns = [
        IVec2 { x: first_x, y: 150 },
        IVec2 {
            x: second_x,
            y: 150,
        },
    ];
    let mut game = Game::with_spawns(settings, 2, world, 1, &spawns);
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

fn hold_for(game: &mut Game, buttons: Buttons, ticks: u32) {
    for _ in 0..ticks {
        game.step(&held(buttons));
    }
}

fn select(game: &mut Game, weapon: WeaponKind) {
    game.step(&command(Command::SelectWeapon(weapon)));
    assert_eq!(game.selected_weapon(), weapon);
}

fn active(game: &Game) -> usize {
    usize::from(game.active_unit().expect("active unit"))
}

fn throw_hook(game: &mut Game, aim_ticks: u32) {
    select(game, WeaponKind::Grapple);
    hold_for(game, Buttons::UP, aim_ticks);
    game.drain_events();
    game.step(&held(Buttons::FIRE));
}

fn hooked_game_with(settings: GameSettings) -> Game {
    let mut game = action_game(settings, &roofed_map(), 200, 280);
    throw_hook(&mut game, 90);
    assert!(game.rope().is_some());
    game
}

fn hooked_game() -> Game {
    let mut game = hooked_game_with(rope_settings());
    game.step(&idle());
    game
}

fn assert_released(game: &Game, id: usize) {
    assert!(game.rope().is_none());
    assert_ne!(game.units()[id].motion, Motion::Roped);
    assert!(Game::load(&game.save()).is_ok());
}

#[test]
fn a_missed_hook_costs_nothing() {
    let mut game = action_game(rope_settings(), &roofed_map(), 200, 280);
    let id = active(&game);
    throw_hook(&mut game, 0);
    let events = game.drain_events();
    assert!(events.contains(&GameEvent::RopeMissed { unit: id as u8 }));
    assert!(game.rope().is_none());
    assert_eq!(game.ammo(id as u8, WeaponKind::Grapple), 2);
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(game.selected_weapon(), WeaponKind::Grapple);
}

#[test]
fn a_hooked_unit_keeps_its_shot() {
    let mut settings = rope_settings();
    settings.ammo[WeaponKind::Grapple.index()] = 1;
    let mut game = hooked_game_with(settings);
    let id = active(&game);
    let events = game.drain_events();
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::RopeHooked { unit, at } if usize::from(*unit) == id && at.y == 103
    )));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::WeaponFired { .. }))
    );
    assert!(events.contains(&GameEvent::WeaponSelected {
        weapon: WeaponKind::Rocket
    }));
    assert_eq!(game.ammo(id as u8, WeaponKind::Grapple), 0);
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
    assert_eq!(game.units()[id].motion, Motion::Roped);
    hold_for(&mut game, Buttons::FIRE, 5);
    assert!(!game.charging());
}

#[test]
fn the_grapple_sight_stops_at_the_hook_and_ignores_units() {
    let mut game = action_game(rope_settings(), &roofed_map(), 200, 280);
    let id = active(&game);
    select(&mut game, WeaponKind::Grapple);
    let level = sight_line(&game, &game.units()[id], None);
    assert_eq!(level.1.x - level.0.x, GRAPPLE_RANGE);
    hold_for(&mut game, Buttons::UP, 90);
    let (_, to) = sight_line(&game, &game.units()[id], None);
    assert_eq!(to.y, 103);
}

#[test]
fn the_jump_releases_the_rope() {
    let mut game = hooked_game();
    let id = active(&game);
    hold_for(&mut game, Buttons::UP, 40);
    hold_for(&mut game, Buttons::RIGHT, 10);
    let speed = game.units()[id].vel;
    assert!(speed.x > Fx::ZERO);
    game.drain_events();
    game.step(&held(Buttons::JUMP));
    assert!(
        game.drain_events()
            .contains(&GameEvent::RopeReleased { unit: id as u8 })
    );
    assert_released(&game, id);
    assert_eq!(game.units()[id].motion, Motion::Airborne);
    assert!(game.units()[id].vel.x > Fx::ZERO);
}

#[test]
fn destroying_the_anchor_drops_the_unit() {
    let mut game = hooked_game();
    let id = active(&game);
    let hook = game.rope().expect("rope").anchors[0].hook;
    game.apply_dev(DevCommand::Explode {
        at: hook,
        radius: 6,
    });
    assert!(game.rope().is_some());
    game.drain_events();
    game.step(&idle());
    assert!(
        game.drain_events()
            .contains(&GameEvent::RopeReleased { unit: id as u8 })
    );
    assert_released(&game, id);
    assert_eq!(game.units()[id].motion, Motion::Airborne);
}

#[test]
fn a_roped_unit_can_shoot() {
    let mut game = hooked_game();
    let id = active(&game);
    let start = game.rope().expect("rope").length;
    hold_for(&mut game, Buttons::UP, 20);
    assert_eq!(game.units()[id].aim_degrees, 90);
    let climbed = game.rope().expect("rope").length;
    assert!(climbed < start);
    hold_for(&mut game, Buttons::PRECISE | Buttons::DOWN, 90);
    assert_eq!(game.units()[id].aim_degrees, 0);
    hold_for(&mut game, Buttons::PRECISE | Buttons::UP, 10);
    assert_eq!(game.units()[id].aim_degrees, 10);
    assert_eq!(game.rope().expect("rope").length, climbed);
    hold_for(&mut game, Buttons::FIRE, 20);
    game.step(&idle());
    assert_eq!(game.projectiles().len(), 1);
    assert_eq!(game.projectiles()[0].weapon, WeaponKind::Rocket);
    assert_eq!(game.phase(), Phase::Retreat);
    assert!(game.rope().is_some());
}

#[test]
fn there_is_time_to_come_down_after_the_shot() {
    let mut game = hooked_game();
    hold_for(&mut game, Buttons::PRECISE | Buttons::DOWN, 90);
    hold_for(&mut game, Buttons::FIRE, 20);
    game.step(&idle());
    assert_eq!(game.phase(), Phase::Retreat);
    assert!(game.phase_ticks_left() >= 590);
    game.step(&held(Buttons::JUMP));
    let retreat = GameSettings::ticks(game.settings().retreat_seconds);
    assert!(game.rope().is_none());
    assert!(game.phase_ticks_left() <= retreat);
}

#[test]
fn an_explosion_breaks_the_hold() {
    let mut game = hooked_game();
    let id = active(&game);
    let at = game.units()[id].center();
    game.apply_dev(DevCommand::Explode { at, radius: 4 });
    assert_released(&game, id);
}

#[test]
fn a_point_blank_rocket_throws_the_shooter_off_the_rope() {
    let mut game = hooked_game();
    let id = active(&game);
    hold_for(&mut game, Buttons::UP, 130);
    hold_for(&mut game, Buttons::FIRE, POWER_TICKS - 1);
    assert!(game.rope().is_some());
    assert!(game.projectiles().is_empty());
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    let events = game.drain_events();
    let shooter = id as u8;
    assert!(events.contains(&GameEvent::WeaponFired {
        unit: shooter,
        weapon: WeaponKind::Rocket
    }));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::UnitDamaged { unit, by, .. } if *unit == shooter && *by == Some(shooter)
    )));
    assert!(events.contains(&GameEvent::RopeReleased { unit: shooter }));
    assert_released(&game, id);
}

#[test]
fn teleporting_breaks_the_hold() {
    let mut game = hooked_game();
    let id = active(&game);
    select(&mut game, WeaponKind::Teleporter);
    game.step(&command(Command::SetTarget(IVec2 { x: 420, y: 150 })));
    game.step(&held(Buttons::FIRE));
    assert_released(&game, id);
    let retreat = GameSettings::ticks(game.settings().retreat_seconds);
    assert!(game.phase_ticks_left() <= retreat);
}

#[test]
fn drilling_breaks_the_hold() {
    let mut game = hooked_game();
    let id = active(&game);
    select(&mut game, WeaponKind::Drill);
    game.step(&held(Buttons::FIRE));
    assert!(game.drill().is_some());
    assert_released(&game, id);
}

#[test]
fn the_rope_ends_with_the_turn() {
    let mut game = hooked_game();
    let id = active(&game);
    assert!(step_until(&mut game, 5000, |game| game.phase() == Phase::Resolve));
    assert_released(&game, id);
}

#[test]
fn a_roped_unit_is_hurt_outside_the_play_area() {
    let island = MapSize::Small.dimensions().0;
    let mut world = flat_map_of((island + 2 * SEA_MARGIN, 270));
    let shore = SEA_MARGIN;
    fill(
        &mut world,
        IRect::new(shore - 90, 100, shore - 20, 103),
        Material::Rock,
    );
    let settings = GameSettings {
        terrain: TerrainMode::Generated,
        map_size: MapSize::Small,
        ..rope_settings()
    };
    let mut game = action_game(settings, &world, shore + 20, shore + 20);
    let id = active(&game);
    assert_eq!(game.play_bounds().0, shore);
    game.step(&held(Buttons::LEFT));
    throw_hook(&mut game, 50);
    assert!(game.rope().is_some(), "{:?}", game.units()[id]);
    hold_for(&mut game, Buttons::UP, 60);
    hold_for(&mut game, Buttons::empty(), 600);
    assert!(game.units()[id].center().x < shore);
    let hp = game.units()[id].hp;
    hold_for(&mut game, Buttons::empty(), 5 * OUTSIDE_DAMAGE_TICKS);
    assert_eq!(game.units()[id].motion, Motion::Roped);
    assert_eq!(hp - game.units()[id].hp, 5 * OUTSIDE_DAMAGE);
}

#[test]
fn a_second_hook_replaces_the_rope() {
    let mut game = hooked_game();
    let id = active(&game);
    hold_for(&mut game, Buttons::RIGHT, 30);
    let first = game.rope().expect("rope").anchors[0].hook;
    select(&mut game, WeaponKind::Grapple);
    game.step(&held(Buttons::FIRE));
    let rope = game.rope().expect("rope");
    assert_eq!(rope.anchors.len(), 1);
    assert_ne!(rope.anchors[0].hook, first);
    assert_eq!(game.ammo(id as u8, WeaponKind::Grapple), 0);
    assert_eq!(game.phase(), Phase::Action);
    assert!(Game::load(&game.save()).is_ok());
    game.step(&command(Command::SelectWeapon(WeaponKind::Grapple)));
    assert_eq!(game.selected_weapon(), WeaponKind::Rocket);
}

#[test]
fn every_early_end_releases_the_rope() {
    let endings: [fn(&mut Game, usize); 3] = [
        |game, _| game.step(&command(Command::SkipTurn)),
        |game, id| game.forfeit(game.units()[id].player),
        |game, id| {
            let at = game.units()[id].center();
            game.apply_dev(DevCommand::Explode { at, radius: 64 });
        },
    ];
    for end in endings {
        let mut game = hooked_game();
        let id = active(&game);
        end(&mut game, id);
        assert_released(&game, id);
        game.step(&idle());
        assert_released(&game, id);
    }
}

fn beside_a_wall(world: &World, rect: IRect) -> bool {
    [-1, 1].into_iter().any(|shift| {
        blocked(
            world,
            IRect::new(
                rect.min_x + shift,
                rect.min_y,
                rect.max_x + shift,
                rect.max_y,
            ),
        )
    })
}

fn pillared_map() -> World {
    let mut world = flat_map();
    fill(&mut world, IRect::new(60, 90, 420, 94), Material::Rock);
    for (x, bottom) in [(150, 130), (185, 150), (245, 120), (262, 165), (310, 140)] {
        fill(&mut world, IRect::new(x, 95, x + 3, bottom), Material::Rock);
    }
    for (x, y) in [(170, 140), (230, 160), (290, 125)] {
        fill(&mut world, IRect::new(x, y, x + 5, y + 3), Material::Rock);
    }
    world
}

fn pressed(mask: u16) -> Buttons {
    [
        Buttons::LEFT,
        Buttons::RIGHT,
        Buttons::UP,
        Buttons::DOWN,
        Buttons::PRECISE,
    ]
    .into_iter()
    .enumerate()
    .filter(|&(bit, _)| mask & (1 << bit) != 0)
    .fold(Buttons::empty(), |all, (_, button)| all | button)
}

fn roped_on_pillars(left: bool, aim: u32) -> (Game, usize) {
    let mut game = action_game(rope_settings(), &pillared_map(), 215, 280);
    let id = active(&game);
    if left {
        game.step(&held(Buttons::LEFT));
    }
    throw_hook(&mut game, aim);
    (game, id)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_roped_unit_never_enters_solid_ground(
        left in any::<bool>(),
        aim in 45u32..=90,
        moves in prop::collection::vec((0u16..32, 1u32..=30), 40),
    ) {
        let (mut game, id) = roped_on_pillars(left, aim);
        let mut ticks = 0;
        for (mask, duration) in moves {
            let buttons = pressed(mask);
            for _ in 0..duration.min(400 - ticks) {
                game.step(&held(buttons));
                ticks += 1;
                prop_assert!(!blocked(game.world(), game.units()[id].rect()));
                if let Some(rope) = game.rope() {
                    prop_assert!(rope.anchors.len() <= ROPE_MAX_ANCHORS);
                }
            }
        }
        prop_assert!(Game::load(&game.save()).is_ok());
    }
}

#[test]
fn a_roped_unit_is_never_stuck_away_from_a_wall() {
    for seed in 0..64 {
        let mut rng = Rng::new(seed);
        let left = rng.range_i32(0, 1) == 1;
        let aim = rng.range_i32(45, 90) as u32;
        let (mut game, id) = roped_on_pillars(left, aim);
        let mut ticks = 0;
        for _ in 0..40 {
            let buttons = pressed(rng.range_i32(0, 31) as u16);
            let duration = rng.range_i32(1, 30) as u32;
            let duration = duration.min(400 - ticks);
            hold_for(&mut game, buttons, duration);
            ticks += duration;
        }
        if game.rope().is_none() {
            continue;
        }
        hold_for(&mut game, Buttons::empty(), 30);
        let start = game.units()[id].pos;
        let mut moved = false;
        for buttons in [Buttons::LEFT, Buttons::RIGHT] {
            for _ in 0..60 {
                game.step(&held(buttons));
                moved |= game.units()[id].pos != start;
            }
        }
        if game.rope().is_some() {
            assert!(
                moved || beside_a_wall(game.world(), game.units()[id].rect()),
                "seed {seed}: frozen at {:?} {:?}",
                game.units()[id].pos,
                game.rope()
            );
        }
    }
}

fn roof(world: &mut World) {
    let right = world.width() - 1;
    fill(world, IRect::new(0, 4, right, 7), Material::Rock);
}

fn roped_at(world: &World, from: IVec2, degrees: i32) -> Option<(Unit, Rope)> {
    let mut unit = Unit::new(0, 0, from, 100);
    if blocked(world, unit.rect()) {
        return None;
    }
    unit.motion = Motion::Roped;
    let anchor = hook_point(world, unit.center(), Angle::from_degrees(degrees).dir())?;
    let length = (rope_center(&unit) - point(anchor.cell))
        .length()
        .clamp(ROPE_MIN, ROPE_MAX);
    let rope = Rope {
        unit: 0,
        anchors: vec![anchor],
        length,
    };
    Some((unit, rope))
}

#[test]
fn the_hook_reaches_further() {
    assert_eq!(GRAPPLE_RANGE, 240);
    assert_eq!(ROPE_MAX, Fx::from_int(260));
    let mut world = World::new(320, 320, 11);
    roof(&mut world);
    let (unit, rope) = roped_at(&world, IVec2 { x: 100, y: 230 }, 90).expect("hooked");
    assert!(rope.length > Fx::from_int(220), "{:?}", rope.length);
    assert_eq!(rope.anchors[0].hook.y, 7);
    assert!(unit.rect().min_y - rope.anchors[0].hook.y > 200);
}

#[test]
fn standing_still_does_not_pay_out_the_rope() {
    let mut world = World::new(240, 200, 11);
    roof(&mut world);
    fill(&mut world, IRect::new(0, 150, 239, 199), Material::Rock);
    fill(&mut world, IRect::new(160, 100, 200, 149), Material::Rock);
    for from in [
        IVec2 { x: 60, y: 141 },
        IVec2 { x: 180, y: 91 },
        IVec2 { x: 155, y: 141 },
    ] {
        let (mut unit, mut rope) = roped_at(&world, from, 90).expect("hooked");
        let start = unit.rect();
        for _ in 0..600 {
            tick(&world, &mut unit, &mut rope, down());
            let slack = rope.free() - distance(&unit, &rope);
            assert!(slack <= ROPE_SLACK_MAX + Fx::ONE, "{slack:?} {unit:?}");
        }
        assert_eq!(unit.rect(), start, "{from:?}");
    }
}

fn down() -> RopeControl {
    RopeControl {
        down: true,
        ..RopeControl::default()
    }
}

#[test]
fn a_hanging_unit_still_goes_down() {
    let mut world = World::new(240, 320, 11);
    roof(&mut world);
    let mut unit = Unit::new(0, 0, IVec2 { x: 118, y: 20 }, 100);
    unit.motion = Motion::Roped;
    let cell = IVec2 { x: 120, y: 8 };
    let mut rope = Rope {
        unit: 0,
        anchors: vec![Anchor {
            cell,
            hook: IVec2 { x: 120, y: 7 },
            side: 0,
        }],
        length: (rope_center(&unit) - point(cell)).length(),
    };
    let start = unit.pos.y;
    for _ in 0..240 {
        tick(&world, &mut unit, &mut rope, down());
    }
    assert!(
        unit.pos.y - start > Fx::from_int(150),
        "{:?}",
        unit.pos.y - start
    );
}

fn scattered(seed: u64) -> World {
    let mut rng = Rng::new(seed);
    let mut world = World::new(400, 300, 11);
    roof(&mut world);
    fill(&mut world, IRect::new(0, 280, 399, 299), Material::Rock);
    for _ in 0..rng.range_i32(10, 45) {
        let x = rng.range_i32(0, 380);
        let y = rng.range_i32(20, 260);
        let width = rng.range_i32(1, 18);
        let height = rng.range_i32(1, 18);
        fill(
            &mut world,
            IRect::new(x, y, x + width - 1, y + height - 1),
            Material::Rock,
        );
    }
    for _ in 0..rng.range_i32(0, 12) {
        let x = rng.range_i32(10, 390);
        let length = rng.range_i32(10, 120);
        fill(
            &mut world,
            IRect::new(x, 8, x + 1, 8 + length),
            Material::Rock,
        );
    }
    world
}

fn generated(seed: u64) -> World {
    let settings = GameSettings {
        terrain: TerrainMode::Generated,
        ..calm_settings()
    };
    let mut world = sf_game::mapgen::generate(&settings, 2, seed);
    roof(&mut world);
    world
}

fn thrown(world: &World, rng: &mut Rng) -> Option<(Unit, Rope)> {
    let mut best: Option<(Unit, Rope)> = None;
    for _ in 0..200 {
        let from = IVec2 {
            x: rng.range_i32(20, world.width() - 30),
            y: rng.range_i32(20, world.height() - 20),
        };
        let Some(found) = roped_at(world, from, rng.range_i32(30, 150)) else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|held| found.1.length > held.1.length)
        {
            best = Some(found);
        }
    }
    best
}

fn crossings(world: &World, unit: &Unit, rope: &Rope) -> usize {
    let free = |cell: IVec2| {
        !world.in_bounds(cell.x, cell.y)
            || !world.is_blocking(cell.x, cell.y)
            || world.material(cell.x, cell.y) == Material::Body
    };
    let mut points: Vec<IVec2> = rope.anchors.iter().map(|anchor| anchor.cell).collect();
    points.push(rope_center(unit).floor());
    points
        .windows(2)
        .filter(|pair| !free(pair[0]) || !line_walk(pair[0], pair[1]).all(free))
        .count()
}

#[test]
fn the_rope_never_crosses_the_ground() {
    let mut ropes = 0;
    let mut ticks = 0;
    let mut released = 0;
    let mut violations = Vec::new();
    for seed in 0..400 {
        let world = if seed % 2 == 0 {
            scattered(seed)
        } else {
            generated(seed)
        };
        let mut rng = Rng::new(seed ^ 0x5eed);
        let Some((mut unit, mut rope)) = thrown(&world, &mut rng) else {
            continue;
        };
        ropes += 1;
        let mut control = RopeControl::default();
        let mut remaining = 0;
        for step in 0..900 {
            if remaining == 0 {
                let mask = rng.range_i32(0, 15);
                control = RopeControl {
                    left: mask & 1 != 0,
                    right: mask & 2 != 0,
                    up: mask & 4 != 0,
                    down: mask & 8 != 0,
                };
                remaining = rng.range_i32(1, 90);
            }
            remaining -= 1;
            if !step_rope(&mut rope, &mut unit, &world, control) {
                released += 1;
                break;
            }
            ticks += 1;
            if crossings(&world, &unit, &rope) > 0 {
                violations.push((seed, step, rope.anchors.len()));
                break;
            }
        }
    }
    println!("ropes {ropes} ticks {ticks} released {released}");
    assert!(ropes >= 350, "{ropes}");
    assert!(
        violations.is_empty(),
        "{} {:?}",
        violations.len(),
        &violations[..violations.len().min(20)]
    );
    assert!(released * 50 <= ropes, "{released} of {ropes}");
}

#[test]
fn a_rope_cut_by_new_ground_lets_go() {
    let mut world = World::new(400, 300, 11);
    roof(&mut world);
    let (mut unit, mut rope) = roped_at(&world, IVec2 { x: 200, y: 200 }, 90).expect("hooked");
    tick(&world, &mut unit, &mut rope, RopeControl::default());
    fill(&mut world, IRect::new(60, 100, 340, 103), Material::Rock);
    assert!(!step_rope(
        &mut rope,
        &mut unit,
        &world,
        RopeControl::default()
    ));
}

#[test]
fn ground_appearing_across_the_rope_never_leaves_it_inside() {
    let mut wrapped = 0;
    let mut released = 0;
    for seed in 0..200 {
        let mut world = scattered(seed);
        let mut rng = Rng::new(seed ^ 0xfa11);
        let Some((mut unit, mut rope)) = thrown(&world, &mut rng) else {
            continue;
        };
        for step in 0..600 {
            if step % 60 == 30 {
                let cell = rope.anchors.last().expect("anchor").cell;
                let center = rope_center(&unit).floor();
                let x = (cell.x + center.x) / 2;
                let y = (cell.y + center.y) / 2;
                let half = rng.range_i32(0, 30);
                let slab = IRect::new((x - half).max(0), y, (x + half).min(world.width() - 1), y);
                if !slab_touches(&slab, unit.rect()) {
                    fill(&mut world, slab, Material::Rock);
                }
            }
            if !step_rope(&mut rope, &mut unit, &world, down()) {
                released += 1;
                break;
            }
            wrapped += usize::from(rope.anchors.len() > 1);
            assert_eq!(
                crossings(&world, &unit, &rope),
                0,
                "seed {seed} step {step}"
            );
        }
    }
    assert!(wrapped > 0 && released > 0, "{wrapped} {released}");
}

fn slab_touches(slab: &IRect, rect: IRect) -> bool {
    slab.min_x <= rect.max_x
        && slab.max_x >= rect.min_x
        && slab.min_y <= rect.max_y
        && slab.max_y >= rect.min_y
}
