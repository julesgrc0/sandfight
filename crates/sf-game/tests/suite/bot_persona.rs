use sf_core::{IRect, IVec2};
use sf_game::mapgen::generate;
use sf_game::{
    Bot, BotLevel, Command, CrateRate, Game, GameEvent, GameSettings, MapSize, Personality, Phase,
    TerrainMode, TickInput, WeaponKind,
};
use sf_sim::{Material, World};
use std::collections::BTreeSet;

const SEED: u64 = 7;
const MATCHES: u64 = 16;
const MATCH_TURNS: u32 = 40;
const MATCH_TICKS: u32 = 200_000;
const PLAYED_TURNS_EACH: u32 = 3;
const PHASE_LIMIT: u32 = 5_000;

fn to_action(game: &mut Game) {
    for _ in 0..PHASE_LIMIT {
        if game.phase() == Phase::Action {
            return;
        }
        game.step(&TickInput::default());
    }
    panic!("never reached the action phase");
}

fn flat_map() -> World {
    let (width, height) = MapSize::Medium.dimensions();
    let mut world = World::new(width, height, 11);
    let floor = IRect::new(0, height - 70, width - 1, height - 1);
    for y in floor.min_y..=floor.max_y {
        for x in floor.min_x..=floor.max_x {
            world.place(x, y, Material::Rock);
        }
    }
    world
}

#[test]
fn seats_of_one_match_have_different_personalities() {
    let mut first_seat = Vec::new();
    for seed in 0..50u64 {
        let mut drawn: Vec<Personality> = Vec::new();
        for player in 0..4u8 {
            let personality = Personality::for_seat(player, seed ^ u64::from(player));
            assert!(!drawn.contains(&personality), "{seed} {player}");
            drawn.push(personality);
        }
        first_seat.push(drawn[0]);
    }
    for personality in Personality::ALL {
        assert!(first_seat.contains(&personality), "{personality:?}");
    }
}

fn weapons_of_match(personality: Personality, seed: u64) -> Vec<WeaponKind> {
    let settings = GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        units_per_player: 2,
        rounds_to_win: 1,
        ..GameSettings::default()
    };
    let map = generate(&settings, 2, seed);
    let mut game = Game::new(settings, 2, &map, seed);
    let mut bots: Vec<Bot> = (0..2u8)
        .map(|player| {
            Bot::new(player, BotLevel::Moyen, seed ^ u64::from(player))
                .with_personality(personality)
        })
        .collect();
    let mut fired = Vec::new();
    for _ in 0..MATCH_TICKS {
        if game.phase() == Phase::MatchOver || game.turns_played() > MATCH_TURNS {
            break;
        }
        let input = match game.active_player() {
            Some(player) => bots[usize::from(player)].input(&game),
            None => TickInput::default(),
        };
        game.step(&input);
        for event in game.drain_events() {
            match event {
                GameEvent::WeaponFired { weapon, .. } => fired.push(weapon),
                GameEvent::TimePillTaken { .. } => fired.push(WeaponKind::TimePill),
                GameEvent::RopeHooked { .. } => fired.push(WeaponKind::Grapple),
                _ => {}
            }
        }
    }
    fired
}

fn weapons_of(personality: Personality) -> BTreeSet<usize> {
    let matches: Vec<_> = (1..=MATCHES)
        .map(|seed| std::thread::spawn(move || weapons_of_match(personality, seed)))
        .collect();
    matches
        .into_iter()
        .flat_map(|played| played.join().expect("a match"))
        .map(WeaponKind::index)
        .collect()
}

#[test]
fn a_joker_uses_more_kinds_of_weapons() {
    let mut all = BTreeSet::new();
    let mut kinds = Vec::new();
    for personality in Personality::ALL {
        let used = weapons_of(personality);
        kinds.push((personality, used.len()));
        all.extend(used);
    }
    let count = |wanted| {
        kinds
            .iter()
            .find(|(personality, _)| *personality == wanted)
            .map(|&(_, count)| count)
    };
    assert!(
        count(Personality::Farceur) >= count(Personality::Artilleur),
        "{kinds:?}"
    );
    assert!(all.len() >= 14, "{} {kinds:?}", all.len());
}

#[test]
fn the_atomic_bomb_waits_for_its_turn() {
    let mut ammo = [0; WeaponKind::COUNT];
    ammo[WeaponKind::AtomicBomb.index()] = 1;
    ammo[WeaponKind::Fist.index()] = -1;
    let settings = GameSettings {
        units_per_player: 1,
        sudden_death_turn: None,
        wind: false,
        crates: CrateRate::Off,
        ammo,
        ..GameSettings::default()
    };
    let spawns = [IVec2 { x: 150, y: 0 }, IVec2 { x: 350, y: 0 }];
    let mut game = Game::with_spawns(settings, 2, &flat_map(), 1, &spawns);
    to_action(&mut game);
    while game.turns_played() < PLAYED_TURNS_EACH * 2 {
        game.step(&TickInput {
            commands: vec![Command::SkipTurn],
            ..TickInput::default()
        });
        to_action(&mut game);
    }
    let player = game.active_player().expect("active player");
    let weapon = |personality| {
        Bot::new(player, BotLevel::Moyen, SEED)
            .with_personality(personality)
            .plan_turn(&game)
            .and_then(|plan| plan.shot)
            .map(|shot| shot.weapon)
    };
    assert_ne!(weapon(Personality::Prudent), Some(WeaponKind::AtomicBomb));
    assert_eq!(weapon(Personality::Fonceur), Some(WeaponKind::AtomicBomb));
}
