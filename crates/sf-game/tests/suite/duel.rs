use sf_game::duel::{DuelConfig, MatchResult, Outcome, Tally, duel, duel_unless, duel_within};
use sf_game::{BotLevel, Brains, MapSize};
use std::sync::Arc;

const PAIRS: u32 = 2;

fn config(seed: u64) -> DuelConfig {
    DuelConfig {
        level: BotLevel::Moyen,
        rival: BotLevel::Moyen,
        matches: 2 * PAIRS,
        seed,
        size: MapSize::Small,
    }
}

fn played(config: DuelConfig, brains: &Arc<Brains>) -> Vec<MatchResult> {
    (0..config.matches)
        .map(|index| duel(config, brains, brains, index))
        .collect()
}

fn tallied(results: &[MatchResult]) -> Tally {
    let mut tally = Tally::default();
    for result in results {
        tally.add(result);
    }
    tally
}

#[test]
fn a_brain_against_itself_is_even() {
    let results = played(config(1), Brains::shipped());
    let tally = tallied(&results);
    assert_eq!(tally.wins, tally.losses, "{tally:?}");
    assert_eq!(tally.wins + tally.losses + tally.draws, 2 * PAIRS);
    assert!(tally.wins > 0, "{tally:?}");
    for pair in results.chunks(2) {
        assert_eq!(pair[0].turns, pair[1].turns);
        assert_eq!(pair[0].outcome, pair[1].outcome.seen_by_the_rival());
    }
    assert!(tally.damage_dealt > 0, "{tally:?}");
    assert!(tally.hits > 0 && tally.hits <= tally.shots, "{tally:?}");
}

#[test]
fn the_same_seed_gives_the_same_tally() {
    let brains = Brains::shipped();
    let first = tallied(&played(config(5), brains));
    let second = tallied(&played(config(5), brains));
    assert_eq!(first, second);
    assert_ne!(first, tallied(&played(config(9), brains)));
}

#[test]
fn a_match_past_the_tick_limit_is_a_draw() {
    let brains = Brains::shipped();
    for index in 0..2 {
        let result = duel_within(config(1), brains, brains, index, 600);
        assert_eq!(result.outcome, Outcome::Draw);
        assert_eq!(result.ticks, 600);
    }
}

#[test]
fn the_margin_narrows_with_more_decided_matches() {
    let tally = |wins, losses| Tally {
        wins,
        losses,
        draws: 50,
        ..Tally::default()
    };
    assert!((tally(30, 10).win_percent() - 75.0).abs() < 0.001);
    assert!((tally(50, 50).margin_percent() - 9.8).abs() < 0.001);
    assert!(tally(200, 200).margin_percent() < tally(50, 50).margin_percent());
    assert!((tally(0, 0).win_percent() - 0.0).abs() < 0.001);
    assert!((tally(0, 0).margin_percent() - 100.0).abs() < 0.001);
}

#[test]
fn a_cancelled_match_gives_no_result() {
    let config = config(1);
    let brains = Brains::shipped();
    assert_eq!(duel_unless(config, brains, brains, 0, &|| true), None);
    assert_eq!(
        duel_unless(config, brains, brains, 0, &|| false),
        Some(duel(config, brains, brains, 0))
    );
}
