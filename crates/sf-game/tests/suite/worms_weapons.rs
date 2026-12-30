use crate::support::{calm_settings, fill, flat_map, held, idle, step_until, to_phase};
use sf_core::{Fx, FxVec2, IRect, IVec2};
use sf_game::tuning::{GIRDER_MAX_FLIGHT_TICKS, GIRDER_UNFOLD_TICKS};
use sf_game::{
    Behavior, Buttons, Command, CrateKind, CrateRate, DevCommand, Facing, Game, GameEvent,
    GameSettings, Landform, Load, Motion, Phase, Projectile, ProjectileStep, RESOLVE_MAX_TICKS,
    TickInput, VehicleKind, WalkerKind, WeaponCategory, WeaponKind, aim_trajectory,
    step_projectile, wall_preview,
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
    settle_girder(game);
    cells_of(game, Material::Rock)
        .into_iter()
        .filter(|cell| !before.contains(cell))
        .collect()
}

fn settle_girder(game: &mut Game) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..GIRDER_MAX_FLIGHT_TICKS + GIRDER_UNFOLD_TICKS {
        if game.projectiles().is_empty() {
            break;
        }
        game.step(&idle());
        events.extend(game.drain_events());
    }
    assert!(game.projectiles().is_empty());
    events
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
    assert!(!wall_preview(game, None).is_some_and(|preview| preview.allowed));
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
            (1, 2, Fx::from_ratio(1, 4)),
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
        let shots = if weapon == WeaponKind::MachineGun {
            40
        } else {
            1
        };
        assert_eq!((spec.shots, spec.default_ammo), (shots, ammo));
        assert_eq!((spec.radius, spec.damage, spec.knockback), blast);
        assert!(!spec.uses_fuse && !spec.wind);
        assert_eq!(weapon.behavior(), behavior);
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

fn gunner() -> Game {
    let mut game = game_on(&flat_map(), SHOOTER_X + 25);
    face_victim(&mut game);
    select(&mut game, WeaponKind::MachineGun);
    game.drain_events();
    game
}

fn hold(game: &mut Game, buttons: Buttons, ticks: u32) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        game.step(&held(buttons));
        events.extend(game.drain_events());
    }
    events
}

fn bullets(events: &[GameEvent]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, GameEvent::WeaponFired { .. }))
        .count()
}

fn paths(events: &[GameEvent]) -> Vec<(IVec2, IVec2)> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::ShotTraced { from, to, .. } => Some((from, to)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_held_trigger_empties_the_clip_for_a_single_ammo() {
    let mut game = gunner();
    let events = hold(&mut game, Buttons::FIRE, 160);
    assert_eq!(bullets(&events), 40);
    assert_eq!(paths(&events).len(), 40);
    let damage = damage_to(&events, 1);
    assert!((20..=80).contains(&damage), "{damage}");
    assert_eq!(game.ammo(0, WeaponKind::MachineGun), 2);
    assert_eq!(game.shots_left(), 0);
    assert_eq!(game.phase(), Phase::Retreat);
}

#[test]
fn a_bullet_leaves_on_the_press_then_every_four_ticks() {
    let mut game = gunner();
    assert_eq!(bullets(&hold(&mut game, Buttons::FIRE, 1)), 1);
    hold(&mut game, Buttons::FIRE, 3);
    let settled = game.shots_left();
    assert_eq!(bullets(&hold(&mut game, Buttons::FIRE, 40)), 10);
    assert_eq!(game.shots_left(), settled - 10);
}

#[test]
fn releasing_the_trigger_pauses_the_clip() {
    let mut game = gunner();
    hold(&mut game, Buttons::FIRE, 20);
    let left = game.shots_left();
    assert!(left > 0 && left < 40);
    assert_eq!(bullets(&hold(&mut game, Buttons::empty(), 60)), 0);
    assert_eq!(game.shots_left(), left);
    assert_eq!(game.phase(), Phase::Action);
    assert_eq!(bullets(&hold(&mut game, Buttons::FIRE, 1)), 1);
    assert_eq!(game.ammo(0, WeaponKind::MachineGun), 2);
}

#[test]
fn aiming_during_the_burst_moves_the_next_bullets() {
    let mut game = gunner();
    let level = paths(&hold(&mut game, Buttons::FIRE, 32));
    let raised = paths(&hold(&mut game, Buttons::FIRE | Buttons::UP, 60));
    let last = raised.last().expect("raised bullet");
    let rise = |(from, to): (IVec2, IVec2)| (from.y - to.y) * 100 / (to.x - from.x).abs().max(1);
    assert!(rise(*last) > rise(level[0]) + 50, "{level:?} {last:?}");
}

#[test]
fn choosing_the_gun_with_the_trigger_held_fires_nothing() {
    let mut game = game_on(&flat_map(), SHOOTER_X + 25);
    game.step(&TickInput {
        buttons: Buttons::FIRE,
        commands: vec![Command::SelectWeapon(WeaponKind::MachineGun)],
    });
    assert_ne!(game.selected_weapon(), WeaponKind::MachineGun);
    let mut game = gunner();
    game.step(&TickInput {
        buttons: Buttons::FIRE,
        commands: vec![Command::SelectWeapon(WeaponKind::MachineGun)],
    });
    assert_eq!(bullets(&game.drain_events()), 0);
    assert_eq!(bullets(&hold(&mut game, Buttons::FIRE, 12)), 0);
}

#[test]
fn the_clock_ends_a_turn_with_a_started_clip() {
    let mut game = gunner();
    hold(&mut game, Buttons::FIRE, 20);
    let turn = game.turns_played();
    assert!(step_until(&mut game, 8_000, |game| game.turns_played() > turn));
    assert_eq!(game.ammo(0, WeaponKind::MachineGun), 2);
}

#[test]
fn a_game_saved_mid_burst_goes_on_alike() {
    let mut game = gunner();
    hold(&mut game, Buttons::FIRE, 30);
    let mut restored = Game::load(&game.save()).expect("burst save");
    assert_eq!(restored.checksum(), game.checksum());
    hold(&mut game, Buttons::FIRE, 90);
    hold(&mut restored, Buttons::FIRE, 90);
    assert_eq!(restored.shots_left(), game.shots_left());
    assert_eq!(restored.checksum(), game.checksum());
}

#[test]
fn a_girder_is_a_bar_of_rock_centred_on_the_target() {
    let mut game = girder_game();
    let target = sky_target(&game);
    game.step(&command(Command::SetTarget(target)));
    assert_eq!(
        wall_preview(&game, None).map(|preview| preview.cells.len()),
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
    let preview = wall_preview(&game, None).expect("a place for the girder");
    assert!(preview.allowed);
    let preview = preview.cells;
    for cell in &preview {
        let before = game.world().material(cell.x, cell.y);
        assert!(
            matches!(before, Material::Empty | Material::Water),
            "{before:?}"
        );
    }
    fire(&mut game);
    settle_girder(&mut game);
    for cell in preview {
        assert_eq!(game.world().material(cell.x, cell.y), Material::Rock);
    }
    assert_eq!(game.world().material(255, 199), Material::Sand);
}

const SKY_ANGLE: u32 = 60;
const THROW_POWER: u32 = 40;
const LONG_WAIT: u32 = 6000;

#[test]
fn the_second_worms_weapons_match_the_design() {
    let rows = [
        (
            WeaponKind::BlessedGrenade,
            "Grenade bénie",
            ("AngleAndPower", true, 1, false),
            (26, 90, Fx::from_int(4)),
            Behavior::Bouncing,
        ),
        (
            WeaponKind::Banana,
            "Banane explosive",
            ("AngleAndPower", true, 1, false),
            (9, 45, Fx::from_ratio(5, 2)),
            Behavior::Bouncing,
        ),
        (
            WeaponKind::Napalm,
            "Frappe au napalm",
            ("Target", false, 1, true),
            (6, 10, Fx::HALF),
            Behavior::Napalm,
        ),
    ];
    for (index, (weapon, name, shape, blast, behavior)) in rows.into_iter().enumerate() {
        let spec = weapon.spec();
        let (aiming, uses_fuse, ammo, wind) = shape;
        assert_eq!(weapon.index(), 24 + index);
        assert_eq!(spec.name_fr, name);
        assert_eq!(format!("{:?}", spec.aiming), aiming);
        assert_eq!((spec.uses_fuse, spec.wind), (uses_fuse, wind));
        assert_eq!((spec.shots, spec.default_ammo), (1, ammo));
        assert_eq!((spec.radius, spec.damage, spec.knockback), blast);
        assert_eq!(weapon.behavior(), behavior);
    }
}

fn armed(map: &World, weapon: WeaponKind) -> Game {
    let mut game = game_on(map, FAR_X);
    face_victim(&mut game);
    select(&mut game, weapon);
    game
}

fn lob(game: &mut Game) {
    aim_up(game, SKY_ANGLE);
    game.drain_events();
    for _ in 0..THROW_POWER {
        game.step(&held(Buttons::FIRE));
    }
    game.step(&idle());
    assert!(!game.projectiles().is_empty());
}

#[test]
fn the_blessed_grenade_sings_one_second_before_it_blows() {
    for seconds in [1, 3, 5] {
        let mut game = armed(&flat_map(), WeaponKind::BlessedGrenade);
        game.step(&command(Command::SetFuse(seconds)));
        lob(&mut game);
        let mut sung = Vec::new();
        let mut blown = Vec::new();
        for tick in 0..600 {
            game.step(&idle());
            for event in game.drain_events() {
                match event {
                    GameEvent::Blessing { .. } => sung.push(tick),
                    GameEvent::Explosion { radius, .. } => {
                        assert_eq!(radius, 26);
                        blown.push(tick);
                    }
                    _ => {}
                }
            }
        }
        assert_eq!((sung.len(), blown.len()), (1, 1), "{seconds}");
        let lead = blown[0] - sung[0];
        assert!((57..=60).contains(&lead), "{seconds} {lead}");
    }
}

#[test]
fn the_sight_accepts_the_blessed_radius() {
    let mut game = armed(&flat_map(), WeaponKind::BlessedGrenade);
    aim_up(&mut game, SKY_ANGLE);
    let shooter = game.units()[0].clone();
    let path = aim_trajectory(
        &game,
        &shooter,
        WeaponKind::BlessedGrenade,
        THROW_POWER,
        600,
    );
    assert!(!path.points.is_empty());
}

fn pieces(game: &Game) -> usize {
    game.projectiles()
        .iter()
        .filter(|projectile| projectile.load == Load::Banana)
        .count()
}

#[test]
fn a_banana_splits_into_five() {
    let mut game = armed(&flat_map(), WeaponKind::Banana);
    lob(&mut game);
    let mut most = 0;
    let mut radii = Vec::new();
    for _ in 0..900 {
        game.step(&idle());
        most = most.max(pieces(&game));
        for event in game.drain_events() {
            if let GameEvent::Explosion { radius, .. } = event {
                radii.push(radius);
            }
        }
    }
    assert_eq!(most, 5);
    assert_eq!(radii, [9; 6]);
    assert_eq!(pieces(&game), 0);
}

#[test]
fn banana_pieces_leave_the_blast_upwards() {
    let mut game = armed(&flat_map(), WeaponKind::Banana);
    lob(&mut game);
    for _ in 0..600 {
        game.step(&idle());
        if pieces(&game) > 0 {
            break;
        }
    }
    let flying: Vec<_> = game
        .projectiles()
        .iter()
        .filter(|projectile| projectile.load == Load::Banana)
        .collect();
    assert_eq!(flying.len(), 5);
    assert!(
        flying
            .iter()
            .all(|piece| piece.vel.y < Fx::ZERO && piece.owner == 0)
    );
    assert!(flying.windows(2).all(|pair| pair[0].vel.x < pair[1].vel.x));
    for _ in 0..4 {
        game.step(&idle());
    }
    assert_eq!(pieces(&game), 5);
}

#[test]
fn the_banana_and_the_napalm_are_saved_in_flight() {
    let mut game = armed(&flat_map(), WeaponKind::Banana);
    lob(&mut game);
    for _ in 0..600 {
        game.step(&idle());
        if pieces(&game) > 0 {
            break;
        }
    }
    let restored = Game::load(&game.save()).expect("banana save");
    assert_eq!(pieces(&restored), 5);
    let mut game = armed(&flat_map(), WeaponKind::Napalm);
    strike(&mut game);
    let restored = Game::load(&game.save()).expect("napalm save");
    assert_eq!(restored.checksum(), game.checksum());
}

fn strike(game: &mut Game) {
    let victim = game.units()[1].center();
    game.step(&command(Command::SetTarget(victim)));
    let fired = fire(game);
    assert!(
        fired
            .iter()
            .any(|event| matches!(event, GameEvent::WeaponFired { .. }))
    );
}

fn burning(game: &Game) -> usize {
    cells_of(game, Material::Fire).len()
}

fn forest_map() -> World {
    let mut map = flat_map();
    for x in (300..500).step_by(20) {
        fill(&mut map, IRect::new(x, 100, x + 3, 129), Material::Wood);
        fill(&mut map, IRect::new(x - 6, 88, x + 9, 99), Material::Leaves);
    }
    map
}

fn water_map() -> World {
    let mut map = flat_map();
    fill(&mut map, IRect::new(360, 120, 440, 129), Material::Water);
    map
}

#[test]
fn napalm_sets_the_ground_on_fire() {
    let mut game = armed(&flat_map(), WeaponKind::Napalm);
    strike(&mut game);
    let (mut fire, mut oil, mut blasts) = (0, 0, 0);
    for _ in 0..600 {
        game.step(&idle());
        fire = fire.max(burning(&game));
        oil = oil.max(cells_of(&game, Material::Oil).len());
        blasts += game
            .drain_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Explosion { radius: 6, .. }))
            .count();
    }
    assert_eq!(blasts, 5);
    assert!(fire > 0 && oil > 0, "{fire} {oil}");
}

#[test]
fn napalm_burns_out_and_the_turn_ends() {
    for (name, map) in [
        ("flat", flat_map()),
        ("forest", forest_map()),
        ("water", water_map()),
    ] {
        let mut game = armed(&map, WeaponKind::Napalm);
        strike(&mut game);
        let turn = game.turns_played();
        let (mut resolving, mut waited) = (0, 0);
        while game.turns_played() == turn && game.phase() != Phase::RoundOver {
            game.step(&idle());
            resolving += u32::from(game.phase() == Phase::Resolve);
            waited += 1;
            assert!(waited < LONG_WAIT, "{name}");
        }
        assert!(resolving <= RESOLVE_MAX_TICKS, "{name} {resolving}");
        for _ in 0..LONG_WAIT {
            game.step(&idle());
        }
        assert_eq!(burning(&game), 0, "{name}");
    }
}

#[test]
fn napalm_needs_the_open_sky() {
    let mut cavern = settings();
    cavern.terrain = sf_game::TerrainMode::Generated;
    cavern.map.landform = Landform::Cavern;
    assert!(!cavern.allows(WeaponKind::Napalm));
    assert!(cavern.allows(WeaponKind::Banana));
    assert!(settings().allows(WeaponKind::Napalm));
}

const PIT_WALL_TOP: i32 = 150;
const FLOOR_Y: i32 = 200;

#[test]
fn the_third_worms_weapons_match_the_design() {
    let rows = [
        (
            WeaponKind::Sheep,
            "Mouton explosif",
            "None",
            (14, 60, Fx::from_int(3)),
            Behavior::Sheep,
            WeaponCategory::Support,
        ),
        (
            WeaponKind::HomingMissile,
            "Missile guidé",
            "TargetAndPower",
            (10, 45, Fx::from_ratio(5, 2)),
            Behavior::Homing,
            WeaponCategory::Shots,
        ),
    ];
    assert_eq!(WeaponKind::COUNT, 36);
    for (index, (weapon, name, aiming, blast, behavior, category)) in rows.into_iter().enumerate() {
        let spec = weapon.spec();
        assert_eq!(weapon.index(), 27 + index);
        assert_eq!(spec.name_fr, name);
        assert_eq!(format!("{:?}", spec.aiming), aiming);
        assert_eq!((spec.shots, spec.default_ammo), (1, 1));
        assert_eq!((spec.radius, spec.damage, spec.knockback), blast);
        assert!(!spec.uses_fuse && !spec.wind);
        assert_eq!(weapon.behavior(), behavior);
        assert_eq!(weapon.category(), category);
    }
    assert!(!WeaponKind::Sheep.spec().aiming.charges());
    assert!(WeaponKind::HomingMissile.spec().aiming.charges());
    let shots = WeaponCategory::Shots.weapons();
    assert_eq!(
        shots[2..],
        [
            WeaponKind::MachineGun,
            WeaponKind::GrenadeLauncher,
            WeaponKind::HomingMissile,
            WeaponKind::XRay
        ]
    );
    let support = WeaponCategory::Support.weapons();
    assert_eq!(
        support[2..5],
        [WeaponKind::AtomicBomb, WeaponKind::Sheep, WeaponKind::Clone]
    );
}

fn released(map: &World) -> Game {
    let mut game = armed(map, WeaponKind::Sheep);
    fire(&mut game);
    assert_eq!(game.walkers().len(), 1);
    assert_eq!(game.walkers()[0].kind, WalkerKind::Sheep);
    assert_eq!(game.phase(), Phase::Retreat);
    game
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
fn the_sheep_explodes_on_the_second_press() {
    let mut game = released(&flat_map());
    for _ in 0..40 {
        game.step(&held(Buttons::FIRE));
    }
    assert_eq!(game.walkers().len(), 1);
    assert_eq!(game.phase(), Phase::Retreat);
    game.step(&idle());
    assert_eq!(game.walkers().len(), 1);
    game.drain_events();
    game.step(&held(Buttons::FIRE));
    assert!(game.walkers().is_empty());
    assert_eq!(blasts(&game.drain_events()), [14]);
}

#[test]
fn the_retreating_unit_walks_while_the_sheep_runs() {
    let mut game = released(&flat_map());
    let before = game.units()[0].pos.x;
    for _ in 0..30 {
        game.step(&held(Buttons::LEFT));
    }
    assert!(game.units()[0].pos.x < before);
    assert_eq!(game.walkers().len(), 1);
}

#[test]
fn the_retreat_lasts_while_the_sheep_runs() {
    let mut game = released(&flat_map());
    for _ in 0..400 {
        game.step(&idle());
    }
    assert_eq!(game.phase(), Phase::Retreat);
    assert_eq!(game.walkers().len(), 1);
    game.step(&held(Buttons::FIRE));
    assert!(game.walkers().is_empty());
    game.step(&idle());
    assert_ne!(game.phase(), Phase::Retreat);
}

#[test]
fn an_early_blast_leaves_the_usual_retreat() {
    let mut game = released(&flat_map());
    game.step(&idle());
    game.step(&held(Buttons::FIRE));
    let left = game.phase_ticks_left();
    assert!((170..=180).contains(&left), "{left}");
}

fn ticks_until_gone(game: &mut Game, limit: u32) -> u32 {
    for tick in 1..=limit {
        game.step(&idle());
        if game.walkers().is_empty() {
            return tick;
        }
    }
    panic!("the sheep never exploded");
}

#[test]
fn a_stuck_sheep_still_ends_the_turn() {
    let mut pit = flat_map();
    for x in [SHOOTER_X - 8, SHOOTER_X + 12] {
        fill(
            &mut pit,
            IRect::new(x, PIT_WALL_TOP, x + 3, FLOOR_Y - 1),
            Material::Rock,
        );
    }
    let mut game = released(&pit);
    assert!((599..=600).contains(&ticks_until_gone(&mut game, 700)));
    assert!(step_until(&mut game, 1500, |game| game.phase() == Phase::TurnIntro));
}

#[test]
fn a_sheep_at_the_edge_of_the_map_still_ends_the_turn() {
    let map = flat_map();
    let spawns = [2, FAR_X].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings(), 2, &map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    while shooter(&game) != 0 {
        game.step(&command(Command::SkipTurn));
        to_phase(&mut game, Phase::Action);
    }
    for _ in 0..3 {
        game.step(&held(Buttons::LEFT));
    }
    select(&mut game, WeaponKind::Sheep);
    fire(&mut game);
    ticks_until_gone(&mut game, 700);
    assert!(step_until(&mut game, 1500, |game| game.phase() == Phase::TurnIntro));
}

#[test]
fn the_sheep_jumps_over_what_blocks_it() {
    let mut map = flat_map();
    fill(
        &mut map,
        IRect::new(SHOOTER_X + 20, FLOOR_Y - 7, SHOOTER_X + 23, FLOOR_Y - 1),
        Material::Rock,
    );
    let mut game = released(&map);
    let passed = (0..300).any(|_| {
        game.step(&idle());
        game.walkers()
            .iter()
            .any(|walker| walker.body.center().x > SHOOTER_X + 30)
    });
    assert!(passed);
}

#[test]
fn a_sheep_explodes_in_deep_water_lava_and_acid() {
    for material in [Material::Water, Material::Lava, Material::Acid] {
        let mut map = flat_map();
        let pool = IRect::new(SHOOTER_X + 16, FLOOR_Y, SHOOTER_X + 60, FLOOR_Y + 20);
        fill(&mut map, pool.expand(2), Material::Bedrock);
        fill(
            &mut map,
            IRect::new(pool.min_x, pool.min_y - 2, pool.max_x, pool.min_y - 1),
            Material::Empty,
        );
        fill(&mut map, pool, material);
        let mut game = released(&map);
        assert!(ticks_until_gone(&mut game, 700) < 300, "{material:?}");
    }
}

fn missile(vel: FxVec2, target: IVec2) -> Projectile {
    Projectile {
        weapon: WeaponKind::HomingMissile,
        owner: 0,
        pos: FxVec2::from_ints(1000, 600),
        vel,
        age: 0,
        fuse: None,
        load: Load::Weapon,
        homing: Some(target),
        hunted: None,
    }
}

fn open_sky() -> World {
    World::new(2000, 1400, 11)
}

fn flown(projectile: &mut Projectile, world: &World, wind: i32, ticks: u32) -> Vec<FxVec2> {
    (0..ticks)
        .map(|_| {
            let step = step_projectile(projectile, world, &[], wind);
            assert_eq!(step, ProjectileStep::Flying);
            projectile.vel
        })
        .collect()
}

fn turn_cosine(a: FxVec2, b: FxVec2) -> Fx {
    a.normalized().dot(b.normalized())
}

#[test]
fn the_missile_turns_towards_its_target() {
    let world = open_sky();
    let target = IVec2 { x: 600, y: 600 };
    let mut shot = missile(FxVec2::from_ints(3, 0), target);
    let free = flown(&mut shot, &world, 0, 30);
    assert!(free.iter().all(|vel| vel.x == Fx::from_int(3)));
    assert!(free[29].y > free[0].y);
    let guided = flown(&mut shot, &world, 0, 60);
    let four_degrees = Fx::from_ratio(9973, 10000);
    let mut previous = free[29];
    for vel in &guided {
        assert!((vel.length() - Fx::from_int(4)).abs() < Fx::from_ratio(1, 50));
        assert!(turn_cosine(previous, *vel) >= four_degrees);
        previous = *vel;
    }
    assert!(guided[59].x < Fx::ZERO);
}

#[test]
fn the_missile_reaches_a_target_ahead() {
    let world = open_sky();
    let target = IVec2 { x: 1200, y: 500 };
    let mut shot = missile(FxVec2::from_ints(3, -2), target);
    let mut closest = i32::MAX;
    for _ in 0..180 {
        step_projectile(&mut shot, &world, &[], 0);
        let at = shot.pos.floor();
        closest = closest.min((at.x - target.x).abs().max((at.y - target.y).abs()));
    }
    assert!(closest <= 4, "{closest}");
}

#[test]
fn the_missile_stops_seeking() {
    let world = open_sky();
    let mut shot = missile(FxVec2::from_ints(1, -1), IVec2 { x: 1100, y: 500 });
    let seeking = flown(&mut shot, &world, 0, 180);
    let falling = flown(&mut shot, &world, 0, 3);
    assert_eq!(falling[0].x, seeking[179].x);
    assert_eq!(falling[2].x, seeking[179].x);
    assert!(falling[0].y > seeking[179].y && falling[2].y > falling[0].y);
}

#[test]
fn the_wind_only_pushes_the_missile_outside_its_guidance() {
    let world = open_sky();
    let target = IVec2 { x: 1600, y: 600 };
    let mut calm = missile(FxVec2::from_ints(3, -2), target);
    let mut windy = calm.clone();
    let still = flown(&mut calm, &world, 0, 30);
    let pushed = flown(&mut windy, &world, 10, 30);
    assert!(pushed[29].x > still[29].x);
    windy.vel = calm.vel;
    windy.pos = calm.pos;
    let still = flown(&mut calm, &world, 0, 150);
    let pushed = flown(&mut windy, &world, 10, 150);
    assert_eq!(still, pushed);
    let still = flown(&mut calm, &world, 0, 5);
    let pushed = flown(&mut windy, &world, 10, 5);
    assert!(pushed[4].x > still[4].x);
}

#[test]
fn a_missile_aimed_behind_or_underground_always_ends() {
    let targets = [
        IVec2 { x: 20, y: 180 },
        IVec2 { x: 260, y: 260 },
        IVec2 { x: 300, y: 10 },
    ];
    for target in targets {
        let mut game = guided(target);
        assert!(
            step_until(&mut game, 1500, |game| game.projectiles().is_empty()),
            "{target:?}"
        );
    }
}

fn guided(target: IVec2) -> Game {
    let mut game = armed(&flat_map(), WeaponKind::HomingMissile);
    game.step(&command(Command::SetTarget(target)));
    lob(&mut game);
    game
}

#[test]
fn the_missile_keeps_its_target_on_screen() {
    let target = IVec2 { x: 320, y: 90 };
    let game = guided(target);
    assert_eq!(game.target(), Some(target));
    assert_eq!(game.projectiles()[0].homing, Some(target));
}

#[test]
fn the_missile_needs_a_target_before_it_charges() {
    let mut game = armed(&flat_map(), WeaponKind::HomingMissile);
    for _ in 0..30 {
        game.step(&held(Buttons::FIRE));
        assert!(!game.charging());
    }
    game.step(&idle());
    assert!(game.projectiles().is_empty());
    assert_eq!(game.ammo(0, WeaponKind::HomingMissile), 1);
    assert_eq!(game.phase(), Phase::Action);
    game.step(&command(Command::SetTarget(IVec2 { x: 300, y: 90 })));
    game.step(&held(Buttons::FIRE));
    assert!(game.charging());
}

#[test]
fn changing_weapon_forgets_the_target() {
    let mut game = armed(&flat_map(), WeaponKind::HomingMissile);
    let target = IVec2 { x: 300, y: 90 };
    game.step(&command(Command::SetTarget(target)));
    select(&mut game, WeaponKind::HomingMissile);
    assert_eq!(game.target(), Some(target));
    select(&mut game, WeaponKind::Rocket);
    assert_eq!(game.target(), None);
}

#[test]
fn the_sheep_and_the_missile_are_saved_on_the_way() {
    let mut game = released(&flat_map());
    game.step(&idle());
    let restored = Game::load(&game.save()).expect("sheep save");
    assert_eq!(restored.walkers(), game.walkers());
    assert_eq!(restored.checksum(), game.checksum());
    let game = guided(IVec2 { x: 320, y: 90 });
    let restored = Game::load(&game.save()).expect("missile save");
    assert_eq!(restored.projectiles(), game.projectiles());
    assert_eq!(restored.checksum(), game.checksum());
}

#[test]
fn a_save_from_an_earlier_version_is_refused() {
    let mut bytes = released(&flat_map()).save();
    bytes[0] = 13;
    assert!(matches!(
        Game::load(&bytes),
        Err(sf_game::LoadError::BadVersion(13))
    ));
}

fn thrown(game: &mut Game, target: IVec2) -> Vec<GameEvent> {
    game.step(&command(Command::SetTarget(target)));
    let events = fire(game);
    assert_eq!(game.projectiles().len(), 1, "{events:?}");
    events
}

fn ball(game: &Game) -> Projectile {
    game.projectiles().first().expect("a ball").clone()
}

fn fly_to_the_last_flight_tick(game: &mut Game) {
    while ball(game).fuse.expect("a fuse") > GIRDER_UNFOLD_TICKS {
        game.step(&idle());
    }
}

fn rock_added(game: &Game, before: &[IVec2]) -> Vec<IVec2> {
    cells_of(game, Material::Rock)
        .into_iter()
        .filter(|cell| !before.contains(cell))
        .collect()
}

#[test]
fn the_girder_ball_lands_on_its_target() {
    let leans = [
        (Buttons::UP, 0, (0, -10), (0, -60), (0, -120)),
        (Buttons::UP, 45, (-7, -7), (-42, -42), (-84, -84)),
        (Buttons::DOWN, 45, (7, -7), (42, -42), (84, -84)),
        (Buttons::UP, 90, (10, 0), (60, 0), (120, 0)),
    ];
    for (button, degrees, near, middle, far) in leans {
        for (dx, dy) in [near, middle, far] {
            let mut game = girder_game();
            for _ in 0..degrees {
                game.step(&held(button));
            }
            let center = game.units()[0].center();
            let target = IVec2 {
                x: center.x + dx,
                y: center.y + dy,
            };
            thrown(&mut game, target);
            fly_to_the_last_flight_tick(&mut game);
            let landed = ball(&game).pos.floor();
            assert!(
                (landed.x - target.x).abs() <= 2 && (landed.y - target.y).abs() <= 2,
                "{degrees} {target:?} {landed:?}"
            );
            game.step(&idle());
            assert_eq!(ball(&game).pos, FxVec2::from_ints(target.x, target.y));
            assert_eq!(ball(&game).vel, FxVec2::ZERO);
        }
    }
}

#[test]
fn the_girder_ball_ignores_terrain_and_wind() {
    let mut map = flat_map();
    fill(&mut map, IRect::new(255, 60, 262, 199), Material::Rock);
    let spawns = [SHOOTER_X, FAR_X].map(|x| IVec2 { x, y: 0 });
    let windy = GameSettings {
        wind: true,
        ..settings()
    };
    let mut game = Game::with_spawns(windy, 2, &map, 1, &spawns);
    to_phase(&mut game, Phase::Action);
    let index = shooter(&game);
    select(&mut game, WeaponKind::Girder);
    let center = game.units()[index].center();
    let toward = if center.x < 250 { 100 } else { -100 };
    let target = IVec2 {
        x: center.x + toward,
        y: center.y - 30,
    };
    thrown(&mut game, target);
    fly_to_the_last_flight_tick(&mut game);
    let landed = ball(&game).pos.floor();
    assert!((landed.x - target.x).abs() <= 2 && (landed.y - target.y).abs() <= 2);
}

#[test]
fn a_girder_unfolds_from_its_centre() {
    let mut game = girder_game();
    let target = sky_target(&game);
    game.step(&command(Command::SetTarget(target)));
    let preview = wall_preview(&game, None).expect("a preview");
    let before = cells_of(&game, Material::Rock);
    let thrown = fire(&mut game);
    assert!(rock_added(&game, &before).is_empty(), "{thrown:?}");
    fly_to_the_last_flight_tick(&mut game);
    assert!(rock_added(&game, &before).is_empty());
    let mut counts = Vec::new();
    let mut events = Vec::new();
    for _ in 0..GIRDER_UNFOLD_TICKS {
        game.step(&idle());
        events.extend(game.drain_events());
        counts.push(rock_added(&game, &before).len());
    }
    assert!(counts[0] > 0 && counts[0] < counts[3], "{counts:?}");
    assert_eq!(counts[7], BAR_CELLS);
    assert!(game.projectiles().is_empty());
    let mut built = rock_added(&game, &before);
    let mut expected = preview.cells;
    built.sort_by_key(|cell| (cell.y, cell.x));
    expected.sort_by_key(|cell| (cell.y, cell.x));
    assert_eq!(built, expected);
    let unfolded = GameEvent::GirderUnfolded {
        x: target.x,
        y: target.y,
    };
    assert_eq!(events.iter().filter(|event| **event == unfolded).count(), 1);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::WallBuilt { cells, .. } if *cells == BAR_CELLS as u32
    )));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::Explosion { .. }))
    );
}

#[test]
fn a_vehicle_arriving_under_the_girder_is_built_around() {
    let mut game = girder_game();
    let target = IVec2 {
        x: SHOOTER_X + 60,
        y: 185,
    };
    thrown(&mut game, target);
    game.spawn_vehicle(
        VehicleKind::Tank,
        IVec2 {
            x: target.x - 6,
            y: 180,
        },
    )
    .expect("a tank");
    settle_girder(&mut game);
    let rect = game.vehicles()[0].rect();
    let inside = cells_of(&game, Material::Rock)
        .into_iter()
        .filter(|cell| cell.y < 200 && rect.contains(cell.x, cell.y))
        .count();
    assert_eq!(inside, 0);
    assert!(
        cells_of(&game, Material::Rock)
            .iter()
            .any(|cell| cell.y < 200)
    );
}

#[test]
fn a_refused_girder_costs_nothing() {
    let mut game = girder_game();
    let center = game.units()[0].center();
    assert_refused(&mut game, center);
    assert!(game.projectiles().is_empty());
}

#[test]
fn a_girder_in_flight_survives_a_save() {
    for waited in [3, 17] {
        let mut game = girder_game();
        let target = sky_target(&game);
        thrown(&mut game, target);
        for _ in 0..waited {
            game.step(&idle());
        }
        assert!(!game.projectiles().is_empty(), "{waited}");
        let mut restored = Game::load(&game.save()).expect("girder save");
        assert_eq!(restored.projectiles(), game.projectiles());
        assert_eq!(restored.checksum(), game.checksum());
        for _ in 0..60 {
            game.step(&idle());
            restored.step(&idle());
        }
        assert_eq!(restored.checksum(), game.checksum(), "{waited}");
    }
}

#[test]
fn the_preview_matches_the_final_girder() {
    let mut game = girder_game();
    let target = sky_target(&game);
    assert_eq!(wall_preview(&game, None), None);
    let hovered = wall_preview(&game, Some(target)).expect("a hovered preview");
    assert!(hovered.allowed);
    game.step(&command(Command::SetTarget(target)));
    let elsewhere = IVec2 {
        x: target.x - 60,
        y: target.y,
    };
    assert_eq!(
        wall_preview(&game, Some(elsewhere)).as_ref(),
        Some(&hovered)
    );
    let mut built = built_at(&mut game, target);
    let mut expected = hovered.cells;
    built.sort_by_key(|cell| (cell.y, cell.x));
    expected.sort_by_key(|cell| (cell.y, cell.x));
    assert_eq!(built, expected);
}

#[test]
fn a_far_girder_previews_as_refused() {
    let game = girder_game();
    let center = game.units()[0].center();
    for hovered in [
        IVec2 {
            x: center.x,
            y: center.y - 121,
        },
        center,
    ] {
        let preview = wall_preview(&game, Some(hovered)).expect("a refused preview");
        assert!(!preview.allowed, "{hovered:?}");
        assert_eq!(preview.cells.len(), BAR_CELLS);
    }
    let corner = wall_preview(&game, Some(IVec2 { x: 0, y: 0 })).expect("a clipped preview");
    assert!(!corner.allowed);
    assert!(corner.cells.len() < BAR_CELLS);
    assert!(corner.cells.iter().all(|cell| cell.x >= 0 && cell.y >= 0));
}
