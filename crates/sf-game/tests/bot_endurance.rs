use sf_game::bot::FORECAST_STEPS_PER_TICK;
use sf_game::mapgen::generate;
use sf_game::{
    Bot, BotLevel, CrateRate, Game, GameEvent, GameSettings, MapSize, Personality, Phase,
    TerrainMode, TickInput,
};

const TICK_LIMIT: u32 = 200_000;

struct Scenario {
    seed: u64,
    size: MapSize,
    players: usize,
    units: u8,
    level: BotLevel,
    crates: CrateRate,
    sudden_death: Option<u32>,
    turn_seconds: u32,
}

#[derive(Default)]
struct Tally {
    own_kills: u32,
    cut_by_timer: u32,
    shots: u32,
    most_steps: u32,
}

fn play(scenario: &Scenario, tally: &mut Tally) -> bool {
    let settings = GameSettings {
        map_size: scenario.size,
        terrain: TerrainMode::Generated,
        units_per_player: scenario.units,
        unit_hp: 60,
        rounds_to_win: 1,
        crates: scenario.crates,
        sudden_death_turn: scenario.sudden_death,
        turn_seconds: scenario.turn_seconds,
        ..GameSettings::default()
    };
    let world = generate(&settings, scenario.players, scenario.seed);
    let mut game = Game::new(settings, scenario.players, &world, scenario.seed);
    let mut bots: Vec<Bot> = (0..scenario.players)
        .map(|seat| {
            let persona = (scenario.seed as usize + seat) % Personality::ALL.len();
            Bot::new(seat as u8, scenario.level, scenario.seed ^ seat as u64)
                .with_personality(Personality::ALL[persona])
        })
        .collect();
    for _ in 0..TICK_LIMIT {
        if game.phase() == Phase::MatchOver {
            return true;
        }
        let input = match game.active_player() {
            Some(player) => bots[usize::from(player)].input(&game),
            None => TickInput::default(),
        };
        tally.most_steps = bots
            .iter()
            .map(Bot::forecast_steps)
            .fold(tally.most_steps, u32::max);
        let time_left = game.phase_ticks_left();
        let acting = game.phase() == Phase::Action;
        game.step(&input);
        for bot in &mut bots {
            bot.observe(game.events(), &game);
        }
        for event in game.drain_events() {
            let team = |unit: u8| game.units()[usize::from(unit)].player;
            match event {
                GameEvent::WeaponFired { .. } if acting => {
                    tally.shots += 1;
                    tally.cut_by_timer += u32::from(time_left <= 1);
                }
                GameEvent::UnitDied { unit, by: Some(by) } if team(unit) == team(by) => {
                    tally.own_kills += 1;
                }
                _ => {}
            }
        }
    }
    false
}

fn endure(scenarios: &[Scenario]) {
    let mut tally = Tally::default();
    for scenario in scenarios {
        assert!(play(scenario, &mut tally), "seed {}", scenario.seed);
        assert_eq!(tally.own_kills, 0, "seed {}", scenario.seed);
        assert_eq!(tally.cut_by_timer, 0, "seed {}", scenario.seed);
    }
    assert!(tally.shots > 0);
    assert!(tally.most_steps <= FORECAST_STEPS_PER_TICK);
}

fn scenario(seed: u64, size: MapSize, players: usize, level: BotLevel) -> Scenario {
    Scenario {
        seed,
        size,
        players,
        units: 1,
        level,
        crates: CrateRate::Normal,
        sudden_death: Some(6),
        turn_seconds: 45,
    }
}

#[test]
fn bots_endure_every_size_and_level() {
    endure(&[
        Scenario {
            units: 2,
            ..scenario(301, MapSize::Small, 2, BotLevel::Faible)
        },
        Scenario {
            crates: CrateRate::Frequent,
            ..scenario(302, MapSize::Medium, 3, BotLevel::Moyen)
        },
        Scenario {
            crates: CrateRate::Off,
            sudden_death: Some(1),
            ..scenario(303, MapSize::Large, 4, BotLevel::Fort)
        },
        Scenario {
            crates: CrateRate::Rare,
            ..scenario(304, MapSize::Huge, 4, BotLevel::Moyen)
        },
        Scenario {
            units: 4,
            ..scenario(305, MapSize::Huge, 4, BotLevel::Fort)
        },
    ]);
}

#[test]
fn bots_endure_the_shortest_turns_and_no_lava() {
    endure(&[
        Scenario {
            turn_seconds: 5,
            units: 2,
            ..scenario(311, MapSize::Small, 2, BotLevel::Fort)
        },
        Scenario {
            turn_seconds: 5,
            ..scenario(312, MapSize::Medium, 4, BotLevel::Faible)
        },
        Scenario {
            sudden_death: None,
            ..scenario(313, MapSize::Small, 3, BotLevel::Moyen)
        },
    ]);
}
