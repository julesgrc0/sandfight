use crate::support::{calm_settings, flat_map_of, held, idle, step_until, to_phase};
use sf_core::IVec2;
use sf_game::tuning::{LAUNCHER_SALVO, POWER_TICKS};
use sf_game::{
    Behavior, Buttons, Command, CrateRate, Game, GameEvent, GameSettings, Phase, TickInput,
    WeaponCategory, WeaponKind,
};

const WIDE: (i32, i32) = (1400, 600);
const SHOOTER_X: i32 = 100;
const VICTIM_X: i32 = 1300;
const LAUNCHER: WeaponKind = WeaponKind::GrenadeLauncher;

fn launcher_game() -> Game {
    let settings = GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        ..calm_settings()
    };
    let spawns = [SHOOTER_X, VICTIM_X].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, &flat_map_of(WIDE), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    for _ in 0..5000 {
        if game.phase() == Phase::Action && game.active_unit() == Some(0) {
            break;
        }
        if game.phase() == Phase::Action {
            game.step(&TickInput {
                buttons: Buttons::empty(),
                commands: vec![Command::SkipTurn],
            });
        }
        game.step(&idle());
    }
    assert_eq!(game.active_unit(), Some(0));
    game.step(&TickInput {
        buttons: Buttons::empty(),
        commands: vec![Command::SelectWeapon(LAUNCHER)],
    });
    assert_eq!(game.selected_weapon(), LAUNCHER);
    game.drain_events();
    game
}

fn shoot(game: &mut Game, power: u32) {
    for _ in 0..power {
        game.step(&held(Buttons::FIRE));
    }
    if power < POWER_TICKS {
        game.step(&idle());
    }
}

#[test]
fn the_launcher_is_a_shot_with_a_small_blast() {
    let spec = LAUNCHER.spec();
    assert_eq!(spec.name_fr, "Lance-grenades");
    assert_eq!(format!("{:?}", spec.aiming), "AngleAndPower");
    assert_eq!((spec.shots, spec.default_ammo), (1, 2));
    assert_eq!(
        (spec.radius, spec.damage, spec.knockback),
        (5, 14, sf_core::Fx::ONE)
    );
    assert!(!spec.uses_fuse && !spec.wind);
    assert_eq!(LAUNCHER.behavior(), Behavior::Launcher);
    assert_eq!(LAUNCHER.index(), 29);
    assert_eq!(
        &WeaponCategory::Shots.weapons()[2..4],
        &[WeaponKind::MachineGun, LAUNCHER]
    );
    assert_eq!(
        LAUNCHER_SALVO,
        [
            (-60, 92),
            (-35, 104),
            (-12, 96),
            (12, 108),
            (35, 94),
            (60, 102)
        ]
    );
}

#[test]
fn one_shot_throws_six_grenades_at_once() {
    let mut game = launcher_game();
    shoot(&mut game, 40);
    assert_eq!(game.projectiles().len(), 6);
    assert_eq!(game.ammo(0, LAUNCHER), 1);
    assert_ne!(game.phase(), Phase::Action);
    let fired = game
        .drain_events()
        .iter()
        .filter(|event| matches!(event, GameEvent::WeaponFired { .. }))
        .count();
    assert_eq!(fired, 1);
    assert!(game.projectiles().iter().all(|shot| shot.fuse.is_none()));
}

#[test]
fn a_full_salvo_covers_an_area() {
    let mut game = launcher_game();
    for _ in 0..45 {
        game.step(&held(Buttons::UP));
    }
    assert_eq!(game.units()[0].aim_degrees, 45);
    shoot(&mut game, POWER_TICKS);
    let mut impacts = Vec::new();
    for _ in 0..2000 {
        game.step(&idle());
        impacts.extend(game.drain_events().iter().filter_map(|event| match *event {
            GameEvent::Explosion { x, .. } => Some(x),
            _ => None,
        }));
        if game.projectiles().is_empty() {
            break;
        }
    }
    assert_eq!(impacts.len(), 6, "{impacts:?}");
    let spread = impacts.iter().max().unwrap() - impacts.iter().min().unwrap();
    assert!(spread >= 30, "{impacts:?}");
}

#[test]
fn a_salvo_survives_a_save_in_flight() {
    let mut game = launcher_game();
    shoot(&mut game, 40);
    game.step(&idle());
    let mut loaded = Game::load(&game.save()).expect("save in flight");
    assert_eq!(loaded.projectiles(), game.projectiles());
    assert!(step_until(&mut game, 2000, |game| game
        .projectiles()
        .is_empty()));
    assert!(step_until(&mut loaded, 2000, |game| game
        .projectiles()
        .is_empty()));
    assert_eq!(loaded.checksum(), game.checksum());
}
