use crate::buildings::{command, settle, turn_of};
use crate::support::{calm_settings, flat_map_of, held, idle, step_until, to_phase};
use sf_core::IVec2;
use sf_game::tuning::{INTERCEPTOR_HP, INTERCEPTOR_MISSILES, INTERCEPTOR_RADIUS};
use sf_game::{
    Behavior, BuildingKind, Buttons, Command, CrateRate, Game, GameEvent, GameSettings, Phase,
    WeaponCategory, WeaponKind,
};
use sf_sim::Material;

const SIZE: (i32, i32) = (600, 270);
const GROUND: i32 = 200;
const HOME: i32 = 200;
const AWAY: i32 = 500;
const DEFENCE: WeaponKind = WeaponKind::Interceptor;
const SITE: IVec2 = IVec2 {
    x: 230,
    y: GROUND - 1,
};

fn defended() -> Game {
    let mut settings = GameSettings {
        units_per_player: 1,
        crates: CrateRate::Off,
        turn_seconds: 90,
        ..calm_settings()
    };
    for weapon in [WeaponKind::Airstrike, WeaponKind::AtomicBomb, DEFENCE] {
        settings.ammo[weapon.index()] = 5;
    }
    let spawns = [HOME, AWAY].map(|x| IVec2 { x, y: 0 });
    let mut game = Game::with_spawns(settings, 2, &flat_map_of(SIZE), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    turn_of(&mut game, 0);
    aim_at(&mut game, DEFENCE, SITE);
    settle(&mut game);
    assert_eq!(game.buildings().len(), 1);
    game
}

fn aim_at(game: &mut Game, weapon: WeaponKind, target: IVec2) {
    game.step(&command(Command::SelectWeapon(weapon)));
    assert_eq!(game.selected_weapon(), weapon);
    game.step(&command(Command::SetTarget(target)));
    game.step(&held(Buttons::FIRE));
    game.step(&idle());
}

fn strike(game: &mut Game, weapon: WeaponKind, target: IVec2) -> Vec<GameEvent> {
    game.drain_events();
    aim_at(game, weapon, target);
    let mut events = game.drain_events();
    for _ in 0..1500 {
        game.step(&idle());
        events.extend(game.drain_events());
    }
    events
}

fn count(events: &[GameEvent], wanted: impl Fn(&GameEvent) -> bool) -> usize {
    events.iter().filter(|event| wanted(event)).count()
}

fn intercepted(events: &[GameEvent]) -> usize {
    count(events, |event| {
        matches!(event, GameEvent::Intercepted { .. })
    })
}

fn explosions(events: &[GameEvent]) -> usize {
    count(events, |event| matches!(event, GameEvent::Explosion { .. }))
}

fn home() -> IVec2 {
    IVec2 {
        x: HOME,
        y: GROUND - 1,
    }
}

#[test]
fn the_missile_defence_is_the_last_building() {
    let spec = DEFENCE.spec();
    assert_eq!(spec.name_fr, "Missile de défense");
    assert_eq!(format!("{:?}", spec.aiming), "Target");
    assert_eq!((spec.shots, spec.default_ammo), (1, 1));
    assert_eq!(DEFENCE.index(), 33);
    assert_eq!(DEFENCE.category(), WeaponCategory::Buildings);
    assert_eq!(
        DEFENCE.behavior(),
        Behavior::Build(BuildingKind::Interceptor)
    );
    assert_eq!(BuildingKind::Interceptor.size(), (11, 13));
    assert_eq!(
        (INTERCEPTOR_HP, INTERCEPTOR_MISSILES, INTERCEPTOR_RADIUS),
        (50, 5, 80)
    );
}

#[test]
fn five_missiles_stop_a_whole_airstrike_and_the_tower_leaves() {
    let mut game = defended();
    turn_of(&mut game, 1);
    let hp = game.units()[0].hp;
    let rock = game.world().count(Material::Rock);
    let events = strike(&mut game, WeaponKind::Airstrike, home());
    assert_eq!(intercepted(&events), 5);
    assert_eq!(explosions(&events), 0);
    assert_eq!(game.units()[0].hp, hp);
    assert!(game.buildings().is_empty());
    assert_eq!(game.world().count(Material::Rock), rock);
}

#[test]
fn an_atomic_bomb_dies_in_the_air() {
    let mut game = defended();
    turn_of(&mut game, 1);
    let events = strike(&mut game, WeaponKind::AtomicBomb, home());
    assert_eq!(intercepted(&events), 1);
    assert_eq!(explosions(&events), 0);
    assert!(game.units()[0].alive);
    assert_eq!(game.buildings()[0].charges, 4);
}

#[test]
fn friendly_fire_goes_through() {
    let mut game = defended();
    turn_of(&mut game, 1);
    turn_of(&mut game, 0);
    let events = strike(
        &mut game,
        WeaponKind::Airstrike,
        IVec2 {
            x: SITE.x + 30,
            y: SITE.y,
        },
    );
    assert_eq!(intercepted(&events), 0);
    assert!(explosions(&events) > 0);
}

#[test]
fn a_strike_outside_the_radius_is_ignored() {
    let mut game = defended();
    turn_of(&mut game, 1);
    let far = IVec2 {
        x: SITE.x + INTERCEPTOR_RADIUS + 60,
        y: SITE.y,
    };
    let events = strike(&mut game, WeaponKind::Airstrike, far);
    assert_eq!(intercepted(&events), 0);
    assert_eq!(game.buildings()[0].charges, INTERCEPTOR_MISSILES);
}

#[test]
fn a_pursuit_survives_a_save() {
    let mut game = defended();
    turn_of(&mut game, 1);
    aim_at(&mut game, WeaponKind::Airstrike, home());
    assert!(step_until(&mut game, 1500, |game| game
        .projectiles()
        .iter()
        .any(|projectile| projectile.hunted.is_some())));
    let mut loaded = Game::load(&game.save()).unwrap();
    assert_eq!(loaded.checksum(), game.checksum());
    for _ in 0..600 {
        game.step(&idle());
        loaded.step(&idle());
        assert_eq!(loaded.checksum(), game.checksum());
    }
    assert!(game.buildings().is_empty());
}
