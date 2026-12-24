use std::cell::Cell;

use sf_game::mapgen::generate;
use sf_game::stress::{PLAYERS, Scenario, Script, settings};
use sf_game::{Bot, BotLevel, Game, MapSize, Phase, TickInput};
use sf_profile::{Config, Name, Recording, Slice, Timeline, Track};

const SEED: u64 = 11;
const CAPACITY: usize = 1 << 18;

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

fn clock() -> u64 {
    NOW.set(NOW.get() + 1_000);
    NOW.get()
}

fn start() {
    sf_profile::start(Config {
        capacity: CAPACITY,
        clock,
        tracks: Track::ALL,
    });
}

fn stop() -> Recording {
    let recording = sf_profile::stop().expect("recording");
    assert_eq!(recording.dropped, 0);
    recording
}

fn recorded(play: impl FnOnce()) -> Timeline {
    start();
    play();
    Timeline::of(&stop())
}

fn new_game(player_count: usize) -> Game {
    let settings = settings(MapSize::Small);
    let world = generate(&settings, player_count, SEED);
    Game::new(settings, player_count, &world, SEED)
}

fn play(game: &mut Game, ticks: u32) {
    let mut script = Script::new(Scenario::Explosions, SEED);
    for tick in 0..ticks {
        script.apply(game, tick);
        game.step(&TickInput::default());
    }
}

fn named(timeline: &Timeline, name: Name) -> Vec<(usize, Slice)> {
    timeline
        .slices
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, slice)| slice.name == name.index())
        .collect()
}

fn counted(timeline: &Timeline, name: Name) -> Vec<(Option<usize>, u32)> {
    timeline
        .samples
        .iter()
        .filter(|sample| sample.name == name.index())
        .map(|sample| (sample.slice, sample.value))
        .collect()
}

fn tick_numbers(timeline: &Timeline) -> Vec<u32> {
    timeline
        .marks
        .iter()
        .filter(|mark| mark.name == Name::TickNumber.index())
        .map(|mark| mark.value)
        .collect()
}

fn inside(timeline: &Timeline, slice: &Slice, name: Name) -> bool {
    let mut parent = slice.parent;
    while let Some(index) = parent {
        if timeline.slices[index].name == name.index() {
            return true;
        }
        parent = timeline.slices[index].parent;
    }
    false
}

#[test]
fn a_tick_is_split_into_named_parts() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut game = new_game(PLAYERS);
    let timeline = recorded(|| play(&mut game, 200));
    let ticks = named(&timeline, Name::Tick);
    assert_eq!(ticks.len(), 200);
    let parts = [Name::Units, Name::Projectiles, Name::World].map(Name::index);
    for (tick, _) in ticks {
        let children: Vec<u16> = timeline
            .slices
            .iter()
            .filter(|slice| slice.parent == Some(tick) && parts.contains(&slice.name))
            .map(|slice| slice.name)
            .collect();
        assert_eq!(children, parts, "tick {tick}");
    }
}

#[test]
fn every_tick_carries_its_number() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut game = new_game(PLAYERS);
    let timeline = recorded(|| play(&mut game, 50));
    assert_eq!(tick_numbers(&timeline), (0..50).collect::<Vec<u32>>());
}

#[test]
fn the_unit_drop_is_measured_once_per_round() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut game = new_game(PLAYERS);
    let width = game.world().width() as u32;
    let timeline = recorded(|| {
        for _ in 0..5_000 {
            if game.phase() == Phase::TurnIntro {
                break;
            }
            game.step(&TickInput::default());
        }
    });
    assert_eq!(game.phase(), Phase::TurnIntro);
    let drops = named(&timeline, Name::Placement);
    assert_eq!(drops.len(), 1);
    let columns: Vec<u32> = counted(&timeline, Name::ReliefColumns)
        .into_iter()
        .filter(|&(slice, _)| slice == Some(drops[0].0))
        .map(|(_, value)| value)
        .collect();
    assert_eq!(columns.len(), 1);
    assert!(columns[0] > 0 && columns[0] < 2 * width, "{columns:?}");
}

#[test]
fn recording_does_not_change_the_simulation() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut quiet = new_game(PLAYERS);
    play(&mut quiet, 300);
    let mut watched = new_game(PLAYERS);
    recorded(|| play(&mut watched, 300));
    assert_eq!(watched.checksum(), quiet.checksum());
}

#[test]
fn saves_report_their_size() {
    if !sf_profile::ENABLED {
        return;
    }
    let game = new_game(PLAYERS);
    let mut size = 0;
    let timeline = recorded(|| {
        let bytes = game.save();
        size = bytes.len() as u32;
        assert!(Game::load(&bytes).is_ok());
    });
    let saves = named(&timeline, Name::Save);
    let loads = named(&timeline, Name::Load);
    assert_eq!(saves.len(), 1);
    assert_eq!(loads.len(), 1);
    assert_eq!(
        counted(&timeline, Name::SavedBytes),
        [(Some(saves[0].0), size), (Some(loads[0].0), size)]
    );
}

#[test]
fn a_forecast_counts_its_ticks_without_recording_them() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut game = new_game(2);
    let mut bots: Vec<Bot> = (0..2)
        .map(|player| Bot::new(player, BotLevel::Fort, SEED ^ u64::from(player)))
        .collect();
    let timeline = recorded(|| {
        for _ in 0..20_000 {
            let mut forecast = false;
            let input = match game.active_player() {
                Some(player)
                    if matches!(
                        game.phase(),
                        Phase::TurnIntro | Phase::Action | Phase::Retreat | Phase::TimeChoice
                    ) =>
                {
                    let bot = &mut bots[usize::from(player)];
                    let input = bot.input(&game);
                    forecast = bot.forecast_steps() > 0;
                    input
                }
                _ => TickInput::default(),
            };
            if forecast {
                return;
            }
            game.step(&input);
            game.drain_events();
        }
        panic!("no forecast");
    });
    let forecasts = named(&timeline, Name::Forecast);
    assert!(!forecasts.is_empty());
    let ticks = counted(&timeline, Name::ForecastTicks);
    assert_eq!(ticks[0].0, Some(forecasts[0].0));
    assert!((1..=40).contains(&ticks[0].1), "{ticks:?}");
    for (_, slice) in named(&timeline, Name::Tick) {
        assert!(!inside(&timeline, &slice, Name::Forecast));
    }
    let numbers = tick_numbers(&timeline);
    assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(!named(&timeline, Name::GameCopy).is_empty());
    assert!(!named(&timeline, Name::Bots).is_empty());
}
