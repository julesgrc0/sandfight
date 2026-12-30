use crate::buildings::{command, game_on, settle};
use crate::support::{flat_map_of, held, idle, step_until};
use sf_core::IVec2;
use sf_game::tuning::{SHOCK_TICKS, TESLA_DAMAGE, TESLA_HP, TESLA_RADIUS, TESLA_TURNS};
use sf_game::{
    Behavior, BuildingKind, Buttons, Command, Game, GameEvent, WeaponCategory, WeaponKind,
};

const GROUND: i32 = 200;
const TESLA: WeaponKind = WeaponKind::Tesla;

#[test]
fn the_tesla_tower_is_defined_as_designed() {
    let spec = TESLA.spec();
    assert_eq!(spec.name_fr, "Tesla");
    assert_eq!((spec.shots, spec.default_ammo), (1, 1));
    assert_eq!(TESLA.index(), 34);
    assert_eq!(TESLA.category(), WeaponCategory::Buildings);
    assert_eq!(TESLA.behavior(), Behavior::Build(BuildingKind::Tesla));
    assert_eq!(BuildingKind::Tesla.size(), (9, 20));
    assert_eq!(
        (
            TESLA_HP,
            TESLA_TURNS,
            TESLA_RADIUS,
            TESLA_DAMAGE,
            SHOCK_TICKS
        ),
        (50, 6, 45, 12, 120)
    );
}

#[test]
fn a_thrown_tesla_shocks_the_enemy_and_resumes_from_a_save() {
    let mut game = game_on(&flat_map_of((600, 270)), &[200, 262]);
    let before = game.units()[1].hp;
    game.step(&command(Command::SelectWeapon(TESLA)));
    assert_eq!(game.selected_weapon(), TESLA);
    game.step(&command(Command::SetTarget(IVec2 {
        x: 236,
        y: GROUND - 1,
    })));
    game.step(&held(Buttons::FIRE));
    game.drain_events();
    assert!(step_until(&mut game, 2000, |game| game.units()[1].shocked()));
    assert_eq!(game.units()[1].hp, before - TESLA_DAMAGE);
    assert!(game.drain_events().iter().any(|event| matches!(
        event,
        GameEvent::Electrified {
            unit: 1,
            through_water: false,
            ..
        }
    )));
    let mut resumed = Game::load(&game.save()).expect("mid shock");
    for _ in 0..SHOCK_TICKS + 30 {
        game.step(&idle());
        resumed.step(&idle());
        assert_eq!(game.checksum(), resumed.checksum());
    }
    assert!(!game.units()[1].shocked());
    settle(&mut game);
}
