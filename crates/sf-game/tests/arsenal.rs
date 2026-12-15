mod support;

use sf_core::IVec2;
use sf_game::{
    Aiming, Buttons, Command, Game, GameEvent, GameSettings, Phase, TickInput, WeaponKind,
};
use sf_sim::Material;
use support::{calm_settings, flat_map, held, idle, to_phase};

const GROUND_OFFSET: i32 = 70;

fn duel_settings() -> GameSettings {
    GameSettings {
        units_per_player: 1,
        ..calm_settings()
    }
}

fn action_game(settings: GameSettings) -> Game {
    let spawns = [IVec2 { x: 225, y: 0 }, IVec2 { x: 315, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_phase(&mut game, Phase::Action);
    game.drain_events();
    game
}

fn ground_top(game: &Game) -> i32 {
    game.world().height() - GROUND_OFFSET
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

fn hold_for(game: &mut Game, buttons: Buttons, ticks: u32) {
    for _ in 0..ticks {
        game.step(&held(buttons));
    }
}

fn throw(game: &mut Game, power_ticks: u32) {
    hold_for(game, Buttons::FIRE, power_ticks);
    game.step(&idle());
}

fn active_player(game: &Game) -> u8 {
    game.active_player().expect("active player")
}

#[test]
fn every_power_weapon_charges_and_fires() {
    for weapon in WeaponKind::ALL
        .into_iter()
        .filter(|weapon| weapon.spec().aiming == Aiming::AngleAndPower)
    {
        let mut game = action_game(duel_settings());
        select(&mut game, weapon);
        throw(&mut game, 30);
        assert_eq!(game.projectiles().len(), 1, "{weapon:?}");
        assert_eq!(game.projectiles()[0].weapon, weapon);
        assert_eq!(game.phase(), Phase::Retreat, "{weapon:?}");
    }
}

#[test]
fn grenade_bounces_and_explodes_after_fuse() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Grenade);
    game.step(&command(Command::SetFuse(2)));
    hold_for(&mut game, Buttons::UP, 45);
    throw(&mut game, 40);
    game.drain_events();
    let ground = ground_top(&game);
    let mut previous_vy = game.projectiles()[0].vel.y;
    let mut bounced = false;
    let mut explosions = Vec::new();
    for tick in 1..=200 {
        game.step(&idle());
        if let Some(grenade) = game.projectiles().first() {
            if previous_vy.signum() > 0 && grenade.vel.y.signum() < 0 {
                bounced = true;
            }
            previous_vy = grenade.vel.y;
            assert!(grenade.pos.floor().y <= ground, "tick {tick}");
        }
        for event in game.drain_events() {
            if let GameEvent::Explosion { radius, .. } = event {
                explosions.push((tick, radius));
            }
        }
    }
    assert!(bounced);
    let blast = explosions
        .iter()
        .find(|&&(_, radius)| radius == 9)
        .expect("grenade explosion");
    assert!((115..=125).contains(&blast.0), "explosion at {}", blast.0);
}

#[test]
fn payload_spawns_material_without_damage() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::SandBomb);
    hold_for(&mut game, Buttons::UP, 30);
    let before = game.world().count(Material::Sand);
    throw(&mut game, 40);
    game.drain_events();
    let mut events = Vec::new();
    for _ in 0..600 {
        if game.projectiles().is_empty() {
            break;
        }
        game.step(&idle());
        events.extend(game.drain_events());
    }
    assert!(game.projectiles().is_empty());
    assert!(game.world().count(Material::Sand) >= before + 100);
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::UnitDamaged { .. }))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::Payload {
            weapon: WeaponKind::SandBomb,
            ..
        }
    )));
}

#[test]
fn dynamite_rests_then_explodes_after_five_seconds() {
    let mut game = action_game(duel_settings());
    select(&mut game, WeaponKind::Dynamite);
    let unit = &game.units()[usize::from(game.active_unit().unwrap())];
    let placed_x = unit.center().x + unit.facing.sign() * 3;
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.phase(), Phase::Retreat);
    game.drain_events();
    let mut found = Vec::new();
    for tick in 1..=310 {
        game.step(&idle());
        if tick == 30 {
            let dynamite = &game.projectiles()[0];
            assert!((dynamite.pos.floor().x - placed_x).abs() <= 1);
            assert_eq!(dynamite.vel.x.raw(), 0);
            assert_eq!(dynamite.vel.y.raw(), 0);
        }
        for event in game.drain_events() {
            if matches!(event, GameEvent::Explosion { radius: 18, .. }) {
                found.push(tick + 1);
            }
        }
    }
    assert_eq!(found.len(), 1);
    assert!((298..=302).contains(&found[0]), "explosion at {}", found[0]);
}

#[test]
fn finite_ammo_decrements_once() {
    let mut settings = duel_settings();
    settings.ammo[WeaponKind::Dynamite.index()] = 2;
    let mut game = action_game(settings);
    let player = active_player(&game);
    select(&mut game, WeaponKind::Dynamite);
    game.step(&held(Buttons::FIRE));
    assert_eq!(game.ammo(player, WeaponKind::Dynamite), 1);
}
