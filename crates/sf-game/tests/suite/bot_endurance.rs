use sf_game::bot::FORECAST_STEPS_PER_TICK;
use sf_game::mapgen::generate;
use sf_game::{
    Bot, BotLevel, Buttons, Command, CrateRate, Facing, Game, GameEvent, GameSettings, MapSize,
    Personality, Phase, TerrainMode, TickInput,
};

const TICK_LIMIT: u32 = 200_000;
const TURN_PATIENCE_TICKS: u32 = 30;
const SKIP_TICKS: u32 = 3_000;
const AFTERMATH_TICKS: u32 = 180;

struct Scenario {
    seed: u64,
    size: MapSize,
    players: usize,
    units: u8,
    level: BotLevel,
    crates: CrateRate,
    sudden_death: Option<u32>,
    turn_seconds: u32,
    retreat_seconds: u32,
    unit_hp: i32,
}

#[derive(Default)]
struct Tally {
    own_kills: u32,
    cut_by_timer: u32,
    shots: u32,
    most_steps: u32,
    longest_stale: u32,
    wasted_lives: u32,
}

fn survives_a_skip(start: &Game, unit: u8) -> bool {
    let mut game = start.clone();
    let turn = game.turns_played();
    let mut after = 0;
    for _ in 0..SKIP_TICKS {
        let input = TickInput {
            commands: if game.phase() == Phase::Action && game.turns_played() == turn {
                vec![Command::SkipTurn]
            } else {
                Vec::new()
            },
            ..TickInput::default()
        };
        game.step(&input);
        after += u32::from(game.turns_played() != turn || game.phase() == Phase::RoundOver);
        if after > AFTERMATH_TICKS {
            break;
        }
    }
    game.units()[usize::from(unit)].alive
}

fn stance(game: &Game) -> Option<(u8, Facing, sf_core::FxVec2)> {
    let id = game.active_unit()?;
    let unit = &game.units()[usize::from(id)];
    Some((id, unit.facing, unit.pos))
}

fn play(scenario: &Scenario, tally: &mut Tally) -> bool {
    let settings = GameSettings {
        map_size: scenario.size,
        terrain: TerrainMode::Generated,
        units_per_player: scenario.units,
        unit_hp: scenario.unit_hp,
        retreat_seconds: scenario.retreat_seconds,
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
    let mut start: Option<Game> = None;
    let mut stale = 0;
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
        if acting
            && start
                .as_ref()
                .is_none_or(|start| start.turns_played() != game.turns_played())
        {
            start = Some(game.clone());
        }
        let before = stance(&game);
        game.step(&input);
        let turned_back = before.is_some_and(|(_, facing, _)| {
            input.buttons
                == match facing {
                    Facing::Right => Buttons::LEFT,
                    Facing::Left => Buttons::RIGHT,
                }
        });
        stale = if acting && turned_back && before == stance(&game) {
            stale + 1
        } else {
            0
        };
        tally.longest_stale = tally.longest_stale.max(stale);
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
                GameEvent::UnitDied { unit, by: None } => {
                    let avoidable = start.as_ref().is_some_and(|start| {
                        start.turns_played() == game.turns_played()
                            && start.active_unit() == Some(unit)
                            && survives_a_skip(start, unit)
                    });
                    tally.wasted_lives += u32::from(avoidable);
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
        assert_eq!(tally.wasted_lives, 0, "seed {}", scenario.seed);
        assert!(
            tally.longest_stale <= TURN_PATIENCE_TICKS,
            "seed {} {}",
            scenario.seed,
            tally.longest_stale
        );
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
        retreat_seconds: 3,
        unit_hp: 60,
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

fn pick<T: Copy>(seed: u64, salt: u64, all: &[T]) -> T {
    let mut mixed =
        seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed ^= mixed >> 31;
    mixed = mixed.wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^= mixed >> 29;
    all[(mixed % all.len() as u64) as usize]
}

fn drawn_from(seed: u64) -> Scenario {
    Scenario {
        seed,
        size: pick(
            seed,
            1,
            &[
                MapSize::Small,
                MapSize::Medium,
                MapSize::Large,
                MapSize::Huge,
            ],
        ),
        players: pick(seed, 2, &[2, 3, 4]),
        level: pick(
            seed,
            3,
            &[BotLevel::Faible, BotLevel::Moyen, BotLevel::Fort],
        ),
        sudden_death: pick(seed, 4, &[None, Some(1), Some(6), Some(20)]),
        crates: pick(
            seed,
            5,
            &[
                CrateRate::Off,
                CrateRate::Rare,
                CrateRate::Normal,
                CrateRate::Frequent,
            ],
        ),
        turn_seconds: pick(seed, 6, &[5, 15, 45, 45, 45, 90]),
        units: pick(seed, 7, &[1, 2, 2, 3, 4]),
        retreat_seconds: pick(seed, 8, &[0, 3, 3, 10]),
        unit_hp: 100,
    }
}

#[test]
fn bots_never_throw_a_unit_away() {
    let scenarios: Vec<Scenario> = [40083, 40115, 40194, 40198, 40312, 50058]
        .into_iter()
        .map(drawn_from)
        .collect();
    endure(&scenarios);
}
