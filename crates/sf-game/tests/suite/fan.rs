use crate::buildings::{command, game_on, settle, turn_of};
use crate::support::{flat_map_of, held, idle, step_until};
use sf_core::IVec2;
use sf_game::tuning::{WIND_MACHINE_HP, WIND_MACHINE_REACH, WIND_MACHINE_TURNS};
use sf_game::{
    Behavior, BuildingKind, Buttons, Command, Game, Phase, WeaponCategory, WeaponKind,
    aim_trajectory,
};

const GROUND: i32 = 200;
const FAN: WeaponKind = WeaponKind::Fan;

fn thrown_fan() -> Game {
    let mut game = game_on(&flat_map_of((600, 270)), &[200, 420]);
    game.step(&command(Command::SelectWeapon(FAN)));
    assert_eq!(game.selected_weapon(), FAN);
    game.step(&command(Command::SetTarget(IVec2 {
        x: 230,
        y: GROUND - 1,
    })));
    game.step(&held(Buttons::FIRE));
    assert!(step_until(&mut game, 2000, |game| !game
        .buildings()
        .is_empty()));
    settle(&mut game);
    game
}

#[test]
fn the_wind_machine_is_defined_as_designed() {
    let spec = FAN.spec();
    assert_eq!(spec.name_fr, "Soufflerie");
    assert_eq!((spec.shots, spec.default_ammo), (1, 1));
    assert_eq!(FAN.index(), 35);
    assert_eq!(FAN.category(), WeaponCategory::Buildings);
    assert_eq!(FAN.behavior(), Behavior::Build(BuildingKind::Fan));
    assert_eq!(BuildingKind::Fan.size(), (12, 14));
    assert_eq!(
        (WIND_MACHINE_HP, WIND_MACHINE_TURNS, WIND_MACHINE_REACH),
        (50, 6, 70)
    );
}

#[test]
fn a_thrown_wind_machine_lasts_six_turns_and_every_turn_still_ends() {
    let mut game = thrown_fan();
    let mut resumed = Game::load(&game.save()).expect("standing fan");
    assert_eq!(resumed.buildings(), game.buildings());
    for _ in 0..600 {
        game.step(&idle());
        resumed.step(&idle());
        assert_eq!(game.checksum(), resumed.checksum());
    }
    for turn in 0..WIND_MACHINE_TURNS {
        turn_of(&mut game, turn % 2);
        game.step(&command(Command::SkipTurn));
        assert!(step_until(&mut game, 4000, |game| game.phase() == Phase::TurnIntro));
    }
    assert!(game.buildings().is_empty());
}

#[test]
fn the_announced_path_matches_the_flight_through_the_wind() {
    let mut game = thrown_fan();
    turn_of(&mut game, 0);
    game.step(&command(Command::SelectWeapon(WeaponKind::Rocket)));
    for _ in 0..60 {
        game.step(&held(Buttons::UP));
    }
    game.step(&idle());
    let shooter = game.units()[0].clone();
    let path = aim_trajectory(&game, &shooter, WeaponKind::Rocket, 40, 600);
    for _ in 0..40 {
        game.step(&held(Buttons::FIRE));
    }
    game.step(&idle());
    let mut flown = Vec::new();
    while let Some(projectile) = game.projectiles().first() {
        flown.push(projectile.pos.floor());
        game.step(&idle());
    }
    assert!(flown.len() > 10);
    assert!(
        flown.iter().all(|point| path.points.contains(point)),
        "{flown:?} {:?}",
        path.points
    );
}
