use sf_game::mapgen::generate;
use sf_game::{
    AimGuide, Game, GameSettings, MapSize, POWER_TICKS, PROJECTILE_MAX_TICKS, Phase, TerrainMode,
    TickInput, WeaponKind, aim_trajectory, sight_line,
};

fn battle() -> Game {
    let settings = GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        wind: false,
        ..GameSettings::default()
    };
    let world = generate(&settings, 2, 7);
    let mut game = Game::new(settings, 2, &world, 7);
    for _ in 0..1200 {
        if game.phase() == Phase::Action {
            break;
        }
        game.step(&TickInput::default());
    }
    game
}

fn shooter(game: &Game) -> sf_game::Unit {
    let id = game.active_unit().expect("active unit");
    game.units()[usize::from(id)].clone()
}

#[test]
fn short_trajectory_has_at_most_twenty_five_points() {
    let game = battle();
    let unit = shooter(&game);
    let path = aim_trajectory(&game, &unit, WeaponKind::Rocket, POWER_TICKS / 2, 25);
    assert!(!path.points.is_empty());
    assert!(path.points.len() <= 25);
}

#[test]
fn full_trajectory_ends_at_the_impact() {
    let game = battle();
    let unit = shooter(&game);
    let path = aim_trajectory(&game, &unit, WeaponKind::Rocket, POWER_TICKS, 400);
    let impact = path.impact.expect("impact");
    assert_eq!(path.points.last(), Some(&impact));
    assert!(path.points.len() <= PROJECTILE_MAX_TICKS as usize);
}

#[test]
fn trajectory_changes_with_the_power() {
    let game = battle();
    let unit = shooter(&game);
    let weak = aim_trajectory(&game, &unit, WeaponKind::Rocket, 20, 10);
    let strong = aim_trajectory(&game, &unit, WeaponKind::Rocket, 80, 10);
    assert_ne!(weak.points, strong.points);
}

#[test]
fn sight_line_is_shorter_when_limited() {
    let game = battle();
    let unit = shooter(&game);
    let (from, full) = sight_line(&game, &unit, None);
    let (_, short) = sight_line(&game, &unit, Some(10));
    let distance = |cell: sf_core::IVec2| (cell.x - from.x).pow(2) + (cell.y - from.y).pow(2);
    assert!(distance(short) <= distance(full));
    assert!(distance(short) <= 11 * 11);
}

#[test]
fn aim_guide_defaults_to_short() {
    assert_eq!(GameSettings::default().aim_guide, AimGuide::Short);
}

#[test]
fn aim_guide_survives_sanitizing_and_has_french_names() {
    let settings = GameSettings {
        aim_guide: AimGuide::Full,
        ..GameSettings::default()
    };
    assert_eq!(settings.sanitized().aim_guide, AimGuide::Full);
    assert_eq!(AimGuide::Off.next(), AimGuide::Short);
    assert_eq!(AimGuide::Short.next(), AimGuide::Full);
    assert_eq!(AimGuide::Full.next(), AimGuide::Off);
    let names: Vec<&str> = AimGuide::ALL.iter().map(|guide| guide.name_fr()).collect();
    assert_eq!(names, ["Désactivée", "Début de courbe", "Complète"]);
}
