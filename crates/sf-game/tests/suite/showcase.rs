use sf_game::showcase::{Exhibit, Showcase};
use sf_game::{FlyoverKind, GameEvent, VehicleKind, WeaponKind};

const SEEDS: [u64; 2] = [1, 7];
const TICK_LIMIT: u32 = 3000;

fn play(exhibit: Exhibit, seed: u64) -> (Vec<GameEvent>, u64) {
    let (mut game, mut showcase) = Showcase::open(exhibit, seed);
    let mut events = Vec::new();
    for _ in 0..TICK_LIMIT {
        if showcase.finished() {
            return (events, game.checksum());
        }
        let input = showcase.input(&mut game);
        game.step(&input);
        events.extend(game.drain_events());
    }
    panic!("{} seed {seed}: still playing", exhibit.name());
}

fn fired(events: &[GameEvent], weapon: WeaponKind) -> bool {
    events.iter().any(|event| match event {
        GameEvent::WeaponFired { weapon: used, .. } => *used == weapon,
        GameEvent::RopeHooked { .. } => weapon == WeaponKind::Grapple,
        GameEvent::TimePillTaken { .. } => weapon == WeaponKind::TimePill,
        _ => false,
    })
}

fn reacted(events: &[GameEvent], weapon: WeaponKind) -> bool {
    events.iter().any(|event| match weapon {
        WeaponKind::Turret => matches!(event, GameEvent::BuildingFired { .. }),
        WeaponKind::Tesla => matches!(event, GameEvent::Electrified { .. }),
        WeaponKind::Interceptor => matches!(event, GameEvent::Intercepted { .. }),
        _ => true,
    })
}

fn flew(events: &[GameEvent], wanted: FlyoverKind) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::FlyoverStarted { kind } if *kind == wanted))
}

fn shown(exhibit: Exhibit, events: &[GameEvent]) -> bool {
    let shot = events
        .iter()
        .any(|event| matches!(event, GameEvent::VehicleFired { .. }));
    let flight = events
        .iter()
        .any(|event| matches!(event, GameEvent::FlightStarted { .. }));
    let bored = events
        .iter()
        .any(|event| matches!(event, GameEvent::Drilled { .. }));
    match exhibit {
        Exhibit::Weapon(weapon) => fired(events, weapon) && reacted(events, weapon),
        Exhibit::Vehicle(VehicleKind::Tank) => shot,
        Exhibit::Vehicle(VehicleKind::Helicopter) => shot && flight,
        Exhibit::Vehicle(VehicleKind::Borer) => bored,
        Exhibit::Vehicle(VehicleKind::Submarine) => shot && flight,
        Exhibit::Landing => flew(events, FlyoverKind::Transport),
        Exhibit::Supply => flew(events, FlyoverKind::Supply),
        Exhibit::Hauler => flew(events, FlyoverKind::Hauler),
        Exhibit::TeslaWater => struck_through_water(events) == [true] && water_charged(events),
    }
}

fn struck_through_water(events: &[GameEvent]) -> Vec<bool> {
    events
        .iter()
        .filter_map(|event| match *event {
            GameEvent::Electrified { through_water, .. } => Some(through_water),
            _ => None,
        })
        .collect()
}

fn water_charged(events: &[GameEvent]) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::WaterCharged { .. }))
}

#[test]
fn the_water_scene_electrifies_its_target_through_the_pool_alone() {
    for seed in SEEDS {
        let (events, _) = play(Exhibit::TeslaWater, seed);
        assert_eq!(struck_through_water(&events), [true], "seed {seed}");
        assert!(water_charged(&events), "seed {seed}");
    }
}

#[test]
fn every_exhibit_plays_to_its_end() {
    let mut failures = Vec::new();
    for exhibit in Exhibit::all() {
        for seed in SEEDS {
            let (events, checksum) = play(exhibit, seed);
            if !shown(exhibit, &events) {
                failures.push(format!("{} seed {seed}", exhibit.name()));
            }
            assert_eq!(
                play(exhibit, seed).1,
                checksum,
                "{} seed {seed}",
                exhibit.name()
            );
        }
    }
    assert!(failures.is_empty(), "nothing to see: {failures:?}");
}

#[test]
fn names_round_trip() {
    for exhibit in Exhibit::all() {
        assert_eq!(Exhibit::from_name(&exhibit.name()), Some(exhibit));
    }
    assert_eq!(Exhibit::Weapon(WeaponKind::XRay).name(), "x_ray");
    assert_eq!(
        Exhibit::Weapon(WeaponKind::MachineGun).name(),
        "machine_gun"
    );
    assert_eq!(Exhibit::TeslaWater.name(), "tesla_water");
    assert_eq!(Exhibit::from_name("nothing"), None);
}

#[test]
fn the_teleporter_lands_next_to_its_target() {
    for seed in SEEDS {
        let exhibit = Exhibit::Weapon(WeaponKind::Teleporter);
        let (mut game, mut showcase) = Showcase::open(exhibit, seed);
        let mut gap = None;
        for _ in 0..TICK_LIMIT {
            let before = game.units().first().map(|unit| unit.center().x);
            let input = showcase.input(&mut game);
            game.step(&input);
            let jumped = game
                .drain_events()
                .into_iter()
                .any(|event| matches!(event, GameEvent::Teleported { .. }));
            if jumped {
                let target = game.units()[1].center().x;
                let side = (before.unwrap() - target).signum();
                gap = Some((game.units()[0].center().x - target) * side);
                break;
            }
        }
        assert_eq!(gap, Some(20), "seed {seed}");
    }
}
