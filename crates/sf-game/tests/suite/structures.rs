use crate::buildings::{command, game_on, turn_of};
use crate::support::{fill, flat_map_of, held, idle, step_until};
use sf_core::{IRect, IVec2};
use sf_game::tuning::{FORT_LIFT, STAIRS_RANGE};
use sf_game::{
    Behavior, Buttons, Command, DevCommand, Facing, Game, GameEvent, Phase, WeaponCategory,
    WeaponKind, wall_preview,
};
use sf_sim::{Material, World};

const SIZE: (i32, i32) = (600, 270);
const GROUND: i32 = 200;
const BUILDER_X: i32 = 200;
const BASE: i32 = GROUND - 1;
const CENTER: i32 = BUILDER_X + 2;
const STAIRS: WeaponKind = WeaponKind::Stairs;
const FORT: WeaponKind = WeaponKind::Fort;

fn flat() -> World {
    flat_map_of(SIZE)
}

fn face(game: &mut Game, buttons: Buttons) {
    game.step(&held(buttons));
    game.step(&idle());
}

fn aim_stairs(game: &mut Game, foot: IVec2) {
    game.step(&command(Command::SelectWeapon(STAIRS)));
    game.step(&command(Command::SetTarget(foot)));
}

fn pull(game: &mut Game) -> Vec<GameEvent> {
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
    game.drain_events()
}

fn raise_stairs(game: &mut Game, foot: IVec2) {
    aim_stairs(game, foot);
    pull(game);
    assert!(step_until(game, 400, |game| game.projectiles().is_empty()));
}

fn fort_game(map: &World, spawns: &[i32]) -> (Game, Vec<GameEvent>) {
    let mut game = game_on(map, spawns);
    game.step(&command(Command::SelectWeapon(FORT)));
    assert_eq!(game.selected_weapon(), FORT);
    let events = pull(&mut game);
    (game, events)
}

fn feet(game: &Game, unit: usize) -> (i32, i32) {
    let rect = game.units()[unit].rect();
    (game.units()[unit].center().x, rect.max_y)
}

fn built(game: &Game) -> Vec<IVec2> {
    let world = game.world();
    (0..GROUND)
        .flat_map(|y| (0..world.width()).map(move |x| IVec2 { x, y }))
        .filter(|cell| {
            matches!(
                world.material(cell.x, cell.y),
                Material::Wood | Material::Rock
            )
        })
        .collect()
}

fn sorted(cells: &[IVec2]) -> Vec<(i32, i32)> {
    let mut cells: Vec<(i32, i32)> = cells.iter().map(|cell| (cell.y, cell.x)).collect();
    cells.sort_unstable();
    cells
}

fn walk_until(game: &mut Game, buttons: Buttons, done: impl Fn((i32, i32)) -> bool) -> bool {
    let unit = usize::from(game.active_unit().expect("an active unit"));
    for _ in 0..1500 {
        if done(feet(game, unit)) {
            return true;
        }
        game.step(&held(buttons));
    }
    false
}

#[test]
fn the_stairs_and_the_fort_are_buildings() {
    let stairs = STAIRS.spec();
    let fort = FORT.spec();
    assert_eq!((stairs.name_fr, fort.name_fr), ("Escalier", "Fort"));
    assert_eq!(format!("{:?}", stairs.aiming), "Target");
    assert_eq!(format!("{:?}", fort.aiming), "None");
    assert_eq!((stairs.default_ammo, fort.default_ammo), (2, 1));
    assert_eq!((STAIRS.index(), FORT.index()), (31, 32));
    assert_eq!(STAIRS.category(), WeaponCategory::Buildings);
    assert_eq!(FORT.category(), WeaponCategory::Buildings);
    assert_eq!(STAIRS.behavior(), Behavior::Stairs);
    assert_eq!(FORT.behavior(), Behavior::Fort);
    assert_eq!((STAIRS_RANGE, FORT_LIFT), (90, 19));
}

#[test]
fn the_stairs_are_climbed_and_descended_on_foot_both_ways() {
    for (side, sign) in [(Buttons::RIGHT, 1), (Buttons::LEFT, -1)] {
        let back = if sign > 0 {
            Buttons::LEFT
        } else {
            Buttons::RIGHT
        };
        let start = 300;
        let foot = start + sign * 20;
        let mut game = game_on(&flat(), &[start, 560]);
        face(&mut game, side);
        raise_stairs(&mut game, IVec2 { x: foot, y: BASE });
        assert_eq!(game.ammo(0, STAIRS), 1);
        turn_of(&mut game, 1);
        turn_of(&mut game, 0);
        let top = foot + sign * 34;
        assert!(
            walk_until(&mut game, side, |(x, _)| (x - top) * sign >= 0),
            "{sign}"
        );
        assert_eq!(feet(&game, 0).1, BASE - 24, "{sign}");
        let below = foot - sign * 6;
        assert!(
            walk_until(&mut game, back, |(x, _)| (x - below) * sign <= 0),
            "{sign}"
        );
        assert_eq!(feet(&game, 0).1, BASE, "{sign}");
    }
}

#[test]
fn the_stairs_burn() {
    let mut game = game_on(&flat(), &[BUILDER_X, 560]);
    raise_stairs(&mut game, IVec2 { x: 220, y: BASE });
    let whole = built(&game).len();
    for x in [224, 236, 248] {
        game.apply_dev(DevCommand::Pour {
            at: IVec2 { x, y: 160 },
            radius: 5,
            lava: true,
        });
    }
    for _ in 0..900 {
        game.step(&idle());
    }
    let left = game
        .world()
        .count_in_rect(IRect::new(215, 160, 260, BASE), |material| {
            material == Material::Wood
        }) as usize;
    assert!(left < whole / 2, "{left} of {whole}");
}

#[test]
fn the_preview_shows_exactly_the_stairs_that_are_laid() {
    for side in [Buttons::RIGHT, Buttons::LEFT] {
        let mut game = game_on(&flat(), &[300, 560]);
        face(&mut game, side);
        let x = if side == Buttons::RIGHT { 320 } else { 280 };
        aim_stairs(&mut game, IVec2 { x, y: BASE });
        let preview = wall_preview(&game, None).expect("a place for the stairs");
        assert!(preview.allowed);
        pull(&mut game);
        assert!(step_until(&mut game, 400, |game| game
            .projectiles()
            .is_empty()));
        assert_eq!(sorted(&built(&game)), sorted(&preview.cells));
    }
}

#[test]
fn the_stairs_unfold_step_by_step_and_survive_a_save() {
    let mut game = game_on(&flat(), &[BUILDER_X, 560]);
    aim_stairs(&mut game, IVec2 { x: 220, y: BASE });
    pull(&mut game);
    assert!(step_until(&mut game, 400, |game| !built(game).is_empty()));
    let first = built(&game).len();
    assert_eq!(game.projectiles().len(), 1);
    let mut restored = Game::load(&game.save()).expect("stairs save");
    for side in [&mut game, &mut restored] {
        assert!(step_until(side, 400, |game| game.projectiles().is_empty()));
    }
    assert!(built(&game).len() > first * 4);
    assert_eq!(game.checksum(), restored.checksum());
}

#[test]
fn stairs_never_cover_or_enclose_a_building_or_a_unit() {
    let mut game = game_on(&flat(), &[BUILDER_X, 250]);
    aim_stairs(&mut game, IVec2 { x: 220, y: BASE });
    assert!(!wall_preview(&game, None).expect("a preview").allowed);
    let events = pull(&mut game);
    assert!(events.contains(&GameEvent::BuildRefused { unit: 0 }));
    assert_eq!(game.ammo(0, STAIRS), 2);
    let mut game = game_on(&flat(), &[BUILDER_X, 560]);
    game.step(&command(Command::SelectWeapon(WeaponKind::Turret)));
    game.step(&command(Command::SetTarget(IVec2 { x: 248, y: BASE })));
    pull(&mut game);
    assert!(step_until(&mut game, 600, |game| game
        .projectiles()
        .is_empty()
        && game.buildings().iter().all(|building| building.grounded)));
    turn_of(&mut game, 1);
    turn_of(&mut game, 0);
    aim_stairs(&mut game, IVec2 { x: 220, y: BASE });
    let events = pull(&mut game);
    assert!(events.contains(&GameEvent::BuildRefused { unit: 0 }));
    assert_eq!(game.ammo(0, STAIRS), 2);
}

#[test]
fn stairs_are_cut_by_the_edge_of_the_world() {
    let mut game = game_on(&flat(), &[560, 100]);
    raise_stairs(&mut game, IVec2 { x: 580, y: BASE });
    let cells = built(&game);
    assert!(!cells.is_empty());
    assert!(cells.iter().all(|cell| (580..SIZE.0).contains(&cell.x)));
}

#[test]
fn stairs_out_of_reach_are_refused() {
    let mut game = game_on(&flat(), &[BUILDER_X, 560]);
    aim_stairs(
        &mut game,
        IVec2 {
            x: BUILDER_X + STAIRS_RANGE + 8,
            y: BASE,
        },
    );
    let events = pull(&mut game);
    assert!(events.contains(&GameEvent::BuildRefused { unit: 0 }));
    assert_eq!(game.ammo(0, STAIRS), 2);
}

#[test]
fn the_fort_lifts_its_unit_onto_the_floor() {
    let (mut game, events) = fort_game(&flat(), &[BUILDER_X, 560]);
    assert!(events.contains(&GameEvent::FortRaised { unit: 0 }));
    assert_eq!(game.ammo(0, FORT), 0);
    for _ in 0..90 {
        game.step(&idle());
    }
    assert_eq!(feet(&game, 0), (CENTER, BASE - FORT_LIFT));
    let at = |dx: i32, dy: i32| game.world().material(CENTER + dx, BASE - dy);
    assert_eq!(at(-13, 21), Material::Rock);
    assert_eq!(at(13, 19), Material::Rock);
    assert_eq!(at(0, 18), Material::Wood);
    assert_eq!(at(9, 16), Material::Wood);
    assert_eq!(at(0, 0), Material::Wood);
    assert_eq!(at(5, 4), Material::Empty);
    assert_eq!(at(13, 0), Material::Rock);
    assert_eq!(at(7, 22), Material::Empty);
}

#[test]
fn the_preview_shows_exactly_the_fort_that_is_raised() {
    let mut game = game_on(&flat(), &[BUILDER_X, 560]);
    game.step(&command(Command::SelectWeapon(FORT)));
    let preview = wall_preview(&game, None).expect("a place for the fort");
    assert!(preview.allowed);
    pull(&mut game);
    assert_eq!(sorted(&built(&game)), sorted(&preview.cells));
}

#[test]
fn the_walls_go_down_to_the_ground_at_most_twelve_cells() {
    for (depth, filled) in [(5, 5), (30, 12)] {
        let mut map = flat();
        fill(
            &mut map,
            IRect::new(210, GROUND, 216, GROUND + depth - 1),
            Material::Empty,
        );
        let (game, _) = fort_game(&map, &[BUILDER_X, 560]);
        let rocks = game.world().count_in_rect(
            IRect::new(213, GROUND, 213, GROUND + depth - 1),
            |material| material == Material::Rock,
        );
        assert_eq!(rocks, filled, "{depth}");
    }
}

#[test]
fn a_rocket_fired_flat_stops_at_the_fort() {
    let (mut game, _) = fort_game(&flat(), &[BUILDER_X, 240]);
    let hp = game.units()[0].hp;
    turn_of(&mut game, 1);
    face(&mut game, Buttons::LEFT);
    game.step(&command(Command::SelectWeapon(WeaponKind::Rocket)));
    game.drain_events();
    for _ in 0..40 {
        game.step(&held(Buttons::FIRE));
    }
    let mut burst = None;
    for _ in 0..300 {
        game.step(&idle());
        for event in game.drain_events() {
            if let GameEvent::Explosion { x, .. } = event {
                burst.get_or_insert(x);
            }
        }
    }
    let x = burst.expect("the rocket burst");
    assert!((CENTER + 10..=CENTER + 16).contains(&x), "{x}");
    assert_eq!(game.units()[0].hp, hp);
}

#[test]
fn the_unit_shoots_over_the_crenels() {
    let (mut game, _) = fort_game(&flat(), &[BUILDER_X, 300]);
    turn_of(&mut game, 1);
    turn_of(&mut game, 0);
    face(&mut game, Buttons::RIGHT);
    game.step(&command(Command::SelectWeapon(WeaponKind::Rifle)));
    let events = pull(&mut game);
    let end = events
        .iter()
        .find_map(|event| match *event {
            GameEvent::ShotTraced { to, .. } => Some(to.x),
            _ => None,
        })
        .expect("a traced shot");
    assert!(end > BUILDER_X + 20, "{end}");
}

fn refused(game: &Game, events: &[GameEvent]) {
    assert!(events.contains(&GameEvent::BuildRefused { unit: 0 }));
    assert_eq!(game.ammo(0, FORT), 1);
    assert!(game.phase() == Phase::Action);
}

#[test]
fn the_fort_is_refused_under_a_ceiling() {
    let mut map = flat();
    fill(
        &mut map,
        IRect::new(230, BASE - 30, 290, BASE - 29),
        Material::Bedrock,
    );
    let mut game = game_on(&map, &[BUILDER_X, 560]);
    assert!(walk_until(&mut game, Buttons::RIGHT, |(x, _)| x >= 260));
    game.step(&idle());
    game.step(&command(Command::SelectWeapon(FORT)));
    assert!(!wall_preview(&game, None).expect("a preview").allowed);
    let events = pull(&mut game);
    refused(&game, &events);
}

#[test]
fn the_fort_is_refused_beside_a_neighbour() {
    let (game, events) = fort_game(&flat(), &[BUILDER_X, BUILDER_X + 12]);
    refused(&game, &events);
}

#[test]
fn the_fort_is_cut_by_the_edge_of_the_world() {
    let (game, events) = fort_game(&flat(), &[9, 560]);
    assert!(events.contains(&GameEvent::FortRaised { unit: 0 }));
    assert_eq!(game.world().material(0, BASE), Material::Rock);
    Game::load(&game.save()).expect("a fort on the edge");
}

#[test]
fn a_fort_keeps_its_facing() {
    let mut game = game_on(&flat(), &[BUILDER_X, 560]);
    face(&mut game, Buttons::LEFT);
    game.step(&command(Command::SelectWeapon(FORT)));
    pull(&mut game);
    assert_eq!(game.units()[0].facing, Facing::Left);
}
