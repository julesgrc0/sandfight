use crate::support::{calm_settings, fill, flat_map, held, idle, to_phase};
use sf_core::{Fx, IRect, IVec2};
use sf_game::{
    Behavior, Bot, BotLevel, Buttons, Command, CrateKind, CrateRate, DevCommand, Facing, Game,
    GameEvent, GameSettings, Motion, Phase, TickInput, VehicleKind, WeaponKind, wall_preview,
};
use sf_sim::{Material, World};

const SHOOTER_X: i32 = 225;
const FAR_X: i32 = 400;
const BAR_CELLS: usize = 112;

fn settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        ..calm_settings()
    }
}

fn game_on(map: &World, victim_x: i32) -> Game {
    let spawns = [SHOOTER_X, victim_x].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings(), 2, map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    if shooter(&game) != 0 {
        game.step(&command(Command::SkipTurn));
        for _ in 0..5000 {
            if game.phase() == Phase::Action && shooter(&game) == 0 {
                break;
            }
            game.step(&idle());
        }
    }
    assert_eq!(shooter(&game), 0);
    game.drain_events();
    game
}

fn shooter(game: &Game) -> usize {
    usize::from(game.active_unit().expect("active unit"))
}

fn command(command: Command) -> TickInput {
    TickInput {
        buttons: Buttons::empty(),
        commands: vec![command],
    }
}

fn select(game: &mut Game, weapon: WeaponKind) {
    game.step(&command(Command::SelectWeapon(weapon)));
    assert_eq!(game.selected_weapon(), weapon);
}

fn face_victim(game: &mut Game) {
    let toward = if game.units()[1].pos.x > game.units()[0].pos.x {
        Buttons::RIGHT
    } else {
        Buttons::LEFT
    };
    let wanted = if toward == Buttons::RIGHT {
        Facing::Right
    } else {
        Facing::Left
    };
    for _ in 0..30 {
        if game.units()[0].facing == wanted {
            return;
        }
        game.step(&held(toward));
    }
    assert_eq!(game.units()[0].facing, wanted);
}

fn aim_up(game: &mut Game, degrees: u32) {
    for _ in 0..degrees {
        game.step(&held(Buttons::UP));
    }
}

fn fire(game: &mut Game) -> Vec<GameEvent> {
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    game.drain_events()
}

fn damage_to(events: &[GameEvent], victim: u8) -> i32 {
    events
        .iter()
        .map(|event| match *event {
            GameEvent::UnitDamaged { unit, amount, .. } if unit == victim => amount,
            _ => 0,
        })
        .sum()
}

fn cells_of(game: &Game, material: Material) -> Vec<IVec2> {
    let world = game.world();
    (0..world.height())
        .flat_map(|y| (0..world.width()).map(move |x| IVec2 { x, y }))
        .filter(|cell| world.material(cell.x, cell.y) == material)
        .collect()
}

fn bounds(cells: &[IVec2]) -> IRect {
    cells.iter().fold(IRect::EMPTY, |rect, cell| {
        rect.union(&IRect::new(cell.x, cell.y, cell.x, cell.y))
    })
}

fn built_at(game: &mut Game, target: IVec2) -> Vec<IVec2> {
    let before = cells_of(game, Material::Rock);
    game.step(&command(Command::SetTarget(target)));
    fire(game);
    cells_of(game, Material::Rock)
        .into_iter()
        .filter(|cell| !before.contains(cell))
        .collect()
}

fn sky_target(game: &Game) -> IVec2 {
    let center = game.units()[0].center();
    IVec2 {
        x: center.x + 40,
        y: center.y - 40,
    }
}

fn girder_game() -> Game {
    let mut game = game_on(&flat_map(), FAR_X);
    face_victim(&mut game);
    select(&mut game, WeaponKind::Girder);
    game
}

fn assert_refused(game: &mut Game, target: IVec2) {
    let ammo = game.ammo(0, WeaponKind::Girder);
    game.step(&command(Command::SetTarget(target)));
    assert_eq!(wall_preview(game), None);
    let before = cells_of(game, Material::Rock).len();
    let events = fire(game);
    assert_eq!(cells_of(game, Material::Rock).len(), before);
    assert_eq!(game.ammo(0, WeaponKind::Girder), ammo);
    assert_eq!(game.phase(), Phase::Action);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::WeaponFired { .. }))
    );
}

#[test]
fn the_first_worms_weapons_match_the_design() {
    let rows = [
        (
            WeaponKind::Bat,
            "Batte",
            "Angle",
            2,
            (0, 20, Fx::from_int(7)),
            Behavior::Bat,
        ),
        (
            WeaponKind::MachineGun,
            "Mitraillette",
            "Angle",
            3,
            (1, 6, Fx::HALF),
            Behavior::Burst,
        ),
        (
            WeaponKind::Girder,
            "Poutre",
            "Target",
            2,
            (0, 0, Fx::ZERO),
            Behavior::Girder,
        ),
    ];
    for (index, (weapon, name, aiming, ammo, blast, behavior)) in rows.into_iter().enumerate() {
        let spec = weapon.spec();
        assert_eq!(weapon.index(), 21 + index);
        assert_eq!(spec.name_fr, name);
        assert_eq!(format!("{:?}", spec.aiming), aiming);
        assert_eq!((spec.shots, spec.default_ammo), (1, ammo));
        assert_eq!((spec.radius, spec.damage, spec.knockback), blast);
        assert!(!spec.uses_fuse && !spec.wind);
        assert_eq!(weapon.behavior(), behavior);
    }
}

#[test]
fn bots_leave_the_new_weapons_alone() {
    for level in [BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort] {
        let game = game_on(&flat_map(), SHOOTER_X + 6);
        let player = game.active_player().expect("active player");
        let plan = Bot::new(player, level, 1).plan_turn(&game).expect("a plan");
        let chosen = plan.shot.map(|shot| shot.weapon);
        assert!(
            !matches!(
                chosen,
                Some(WeaponKind::Bat | WeaponKind::MachineGun | WeaponKind::Girder)
            ),
            "{level:?} {chosen:?}"
        );
    }
}

#[test]
fn the_bat_sends_its_target_where_it_aims() {
    let mut game = game_on(&flat_map(), SHOOTER_X + 6);
    face_victim(&mut game);
    select(&mut game, WeaponKind::Bat);
    aim_up(&mut game, 60);
    let sign = game.units()[0].facing.sign();
    let hp = game.units()[1].hp;
    fire(&mut game);
    let victim = &game.units()[1];
    assert_eq!(victim.hp, hp - 20);
    assert_eq!(victim.motion, Motion::Airborne);
    assert_eq!(victim.vel.x.signum(), sign);
    assert!(victim.vel.x.abs() < Fx::from_int(4), "{:?}", victim.vel);
    assert!(victim.vel.y < -Fx::from_int(5), "{:?}", victim.vel);
    assert_eq!(game.ammo(0, WeaponKind::Bat), 1);
}

#[test]
fn the_bat_misses_out_of_reach() {
    let mut game = game_on(&flat_map(), SHOOTER_X + 30);
    face_victim(&mut game);
    select(&mut game, WeaponKind::Bat);
    let events = fire(&mut game);
    assert_eq!(damage_to(&events, 1), 0);
}

#[test]
fn the_machine_gun_fires_ten_bullets() {
    let mut game = game_on(&flat_map(), SHOOTER_X + 25);
    face_victim(&mut game);
    select(&mut game, WeaponKind::MachineGun);
    let events = fire(&mut game);
    let bullets = events
        .iter()
        .filter(|event| matches!(event, GameEvent::Explosion { radius: 1, .. }))
        .count();
    assert_eq!(bullets, 10);
    let fired = events
        .iter()
        .filter(|event| matches!(event, GameEvent::WeaponFired { .. }))
        .count();
    assert_eq!(fired, 1);
    let damage = damage_to(&events, 1);
    assert!((20..=60).contains(&damage), "{damage}");
    assert_eq!(game.ammo(0, WeaponKind::MachineGun), 2);
    assert_eq!(game.phase(), Phase::Retreat);
}

#[test]
fn a_girder_is_a_bar_of_rock_centred_on_the_target() {
    let mut game = girder_game();
    let target = sky_target(&game);
    game.step(&command(Command::SetTarget(target)));
    assert_eq!(
        wall_preview(&game).map(|cells| cells.len()),
        Some(BAR_CELLS)
    );
    let cells = built_at(&mut game, target);
    assert_eq!(cells.len(), BAR_CELLS);
    assert_eq!(
        bounds(&cells),
        IRect::new(target.x - 14, target.y - 2, target.x + 13, target.y + 1)
    );
    assert_eq!(game.ammo(0, WeaponKind::Girder), 1);
    assert_eq!(game.phase(), Phase::Retreat);
}

#[test]
fn a_girder_leans_by_steps_of_forty_five_degrees() {
    let size = |degrees: u32| {
        let mut game = girder_game();
        aim_up(&mut game, degrees);
        let target = sky_target(&game);
        let rect = bounds(&built_at(&mut game, target));
        (rect.width(), rect.height())
    };
    assert_eq!(size(22), size(0));
    assert_eq!(size(23), size(45));
    assert_eq!(size(90), (4, 28));
    let (width, height) = size(45);
    assert_eq!(width, height);
    assert!((20..=24).contains(&width), "{width}");
}

#[test]
fn a_diagonal_girder_climbs_the_way_the_unit_aims() {
    let mut game = girder_game();
    aim_up(&mut game, 45);
    let sign = game.units()[0].facing.sign();
    let target = sky_target(&game);
    let cells = built_at(&mut game, target);
    assert!(!cells.is_empty());
    let climbing = cells
        .iter()
        .filter(|cell| (cell.x - target.x) * sign * (cell.y - target.y) < 0)
        .count();
    assert!(climbing * 4 > cells.len() * 3, "{climbing}");
}

#[test]
fn a_girder_stays_within_reach() {
    let mut game = girder_game();
    let center = game.units()[0].center();
    assert_refused(
        &mut game,
        IVec2 {
            x: center.x,
            y: center.y - 121,
        },
    );
    let edge = IVec2 {
        x: center.x,
        y: center.y - 120,
    };
    assert_eq!(built_at(&mut game, edge).len(), BAR_CELLS);
}

#[test]
fn a_girder_never_covers_a_unit() {
    let mut game = game_on(&flat_map(), SHOOTER_X + 40);
    select(&mut game, WeaponKind::Girder);
    let victim = game.units()[1].center();
    assert_refused(&mut game, victim);
    let own = game.units()[0].center();
    assert_refused(&mut game, own);
}

#[test]
fn a_girder_never_covers_a_crate_or_a_vehicle() {
    let mut game = girder_game();
    game.apply_dev(DevCommand::SpawnCrate {
        at: IVec2 {
            x: SHOOTER_X + 50,
            y: 190,
        },
        kind: CrateKind::Health,
    });
    game.step(&idle());
    let supply = game.crates().first().expect("a crate").center();
    assert_refused(&mut game, supply);

    let mut game = girder_game();
    game.spawn_vehicle(
        VehicleKind::Tank,
        IVec2 {
            x: SHOOTER_X + 40,
            y: 187,
        },
    )
    .expect("a tank");
    let rect = game.vehicles()[0].rect();
    assert_refused(
        &mut game,
        IVec2 {
            x: (rect.min_x + rect.max_x) / 2,
            y: (rect.min_y + rect.max_y) / 2,
        },
    );
}

#[test]
fn a_girder_only_replaces_air_and_liquids() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(250, 196, 300, 199), Material::Water);
    fill(&mut map, IRect::new(250, 196, 260, 199), Material::Sand);
    let mut game = game_on(&map, FAR_X);
    face_victim(&mut game);
    select(&mut game, WeaponKind::Girder);
    let target = IVec2 { x: 265, y: 198 };
    game.step(&command(Command::SetTarget(target)));
    let preview = wall_preview(&game).expect("a place for the girder");
    for cell in &preview {
        let before = game.world().material(cell.x, cell.y);
        assert!(
            matches!(before, Material::Empty | Material::Water),
            "{before:?}"
        );
    }
    fire(&mut game);
    for cell in preview {
        assert_eq!(game.world().material(cell.x, cell.y), Material::Rock);
    }
    assert_eq!(game.world().material(255, 199), Material::Sand);
}
