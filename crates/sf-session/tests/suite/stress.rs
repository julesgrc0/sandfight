use std::thread;

use crate::support::Table;
use sf_net::LinkProfile;
use sf_session::stress::{Cut, NetScenario, RoomMeasure, SCENARIOS};

const CLIENTS_OPEN_SEED: u64 = 2;
const HOST_LEADS_SEED: u64 = 1;
const HEAD_START_BEATS: u64 = 15;
const LAG_TOLERANCE: u64 = 5;
const PLAYED_STEPS: u64 = 900;
const SETTLE_STEPS: u64 = 600;
const EARLY_CUT: [Cut; 1] = [Cut {
    client: 1,
    from_s: 5.0,
    to_s: 8.0,
}];

struct Played {
    measure: RoomMeasure,
    packets: u64,
    host_played: bool,
}

fn play(scenario: NetScenario) -> (RoomMeasure, u64) {
    let played = play_seeded(scenario, CLIENTS_OPEN_SEED);
    (played.measure, played.packets)
}

fn play_seeded(scenario: NetScenario, seed: u64) -> Played {
    let mut table = Table::connected(scenario, seed);
    let before = table.network.traffic().packets;
    for _ in 0..PLAYED_STEPS {
        table.advance();
        table.room.step(table.now_ms);
    }
    let packets = table.network.traffic().packets - before;
    for _ in 0..SETTLE_STEPS {
        table.advance();
        table.room.settle(table.now_ms);
    }
    let host_played = table.host_played();
    Played {
        measure: table.room.finish(),
        packets,
        host_played,
    }
}

fn scenario(name: &str) -> NetScenario {
    SCENARIOS
        .into_iter()
        .find(|scenario| scenario.name == name)
        .expect("known scenario")
}

fn assert_in_sync(name: &str, measure: &RoomMeasure) {
    assert_eq!(measure.samples, PLAYED_STEPS, "{name}");
    assert_eq!(measure.desynced, 0, "{name}");
    assert!(measure.same_state, "{name}: {measure:?}");
    assert_eq!(measure.takeovers, 0, "{name}: {measure:?}");
    for client in &measure.clients {
        assert_eq!(client.unanswered, 0, "{name}: {measure:?}");
        assert!(
            client.delays_ms.iter().all(|&delay| delay == 0),
            "{name}: {measure:?}"
        );
    }
}

fn assert_never_blocks(measure: &RoomMeasure, max_lag: u64) {
    assert_in_sync("local", measure);
    for client in &measure.clients {
        assert_eq!(client.blocked, 0, "{measure:?}");
        assert!(client.longest_block_ms <= 17, "{measure:?}");
        assert!(client.worst_lag <= max_lag, "{measure:?}");
        assert_eq!(client.recovery_ms, None, "{measure:?}");
    }
    assert!(
        measure
            .clients
            .iter()
            .any(|client| !client.delays_ms.is_empty()),
        "{measure:?}"
    );
    assert!(!measure.watch_ms.is_empty(), "{measure:?}");
    assert!(
        measure.watch_ms.iter().all(|&delay| delay <= 150),
        "{measure:?}"
    );
}

#[test]
fn the_perfect_room_never_blocks() {
    let played = play_seeded(scenario("local"), CLIENTS_OPEN_SEED);
    assert!(
        !played.host_played,
        "the host took a turn with seed {CLIENTS_OPEN_SEED}"
    );
    assert_never_blocks(&played.measure, LAG_TOLERANCE);
}

#[test]
fn the_perfect_room_never_blocks_when_the_host_leads() {
    let played = play_seeded(scenario("local"), HOST_LEADS_SEED);
    assert!(
        played.host_played,
        "the host never took a turn with seed {HOST_LEADS_SEED}"
    );
    assert_never_blocks(&played.measure, HEAD_START_BEATS + LAG_TOLERANCE);
}

#[test]
fn a_rough_link_blocks_one_twentieth_of_the_time_at_most() {
    for name in ["bon", "moyen", "mauvais", "un-lent", "rafales"] {
        let (measure, packets) = play(scenario(name));
        assert_in_sync(name, &measure);
        let blocked: u64 = measure.clients.iter().map(|client| client.blocked).sum();
        let steps = PLAYED_STEPS * measure.clients.len() as u64;
        assert!(blocked * 20 <= steps, "{name}: {blocked} on {steps}");
        assert!(
            measure.host_blocked * 20 <= PLAYED_STEPS,
            "{name}: {}",
            measure.host_blocked
        );
        let per_second = packets * 60 / PLAYED_STEPS;
        assert!(per_second <= 150, "{name}: {per_second} packets per second");
    }
}

#[test]
fn a_slow_client_does_not_slow_the_others() {
    let (uneven, _) = play(scenario("un-lent"));
    let (even, _) = play(scenario("bon"));
    assert_in_sync("un-lent", &uneven);
    for index in 0..2 {
        assert_eq!(
            uneven.clients[index].worst_lag, even.clients[index].worst_lag,
            "{uneven:?} {even:?}"
        );
        assert!(
            uneven.clients[2].blocked > uneven.clients[index].blocked,
            "{uneven:?}"
        );
        assert!(
            uneven.clients[2].worst_lag > uneven.clients[index].worst_lag,
            "{uneven:?}"
        );
    }
}

#[test]
fn a_three_second_cut_is_recovered() {
    let early = NetScenario {
        cuts: &EARLY_CUT,
        ..scenario("coupure")
    };
    let (measure, _) = play(early);
    assert_in_sync("coupure", &measure);
    let cut = &measure.clients[0];
    assert!(cut.longest_block_ms >= 2_900, "{measure:?}");
    assert!(cut.longest_block_ms <= 3_600, "{measure:?}");
    assert!(cut.worst_lag >= 170, "{measure:?}");
    assert!(
        cut.recovery_ms.is_some_and(|recovery| recovery < 1_500),
        "{measure:?}"
    );
    for other in &measure.clients[1..] {
        assert!(other.longest_block_ms < 500, "{measure:?}");
        assert_eq!(other.recovery_ms, None, "{measure:?}");
    }
}

#[test]
fn a_late_arrival_catches_up() {
    let (measure, _) = play(scenario("arrivee"));
    assert_in_sync("arrivee", &measure);
    let late = &measure.clients[2];
    assert!(late.longest_block_ms >= 4_900, "{measure:?}");
    assert!(late.worst_lag >= 290, "{measure:?}");
    assert!(
        late.recovery_ms.is_some_and(|recovery| recovery < 6_000),
        "{measure:?}"
    );
}

#[test]
fn every_scenario_ends_in_sync() {
    let names: Vec<&str> = SCENARIOS.iter().map(|scenario| scenario.name).collect();
    assert_eq!(
        names,
        [
            "local", "bon", "moyen", "mauvais", "un-lent", "rafales", "coupure", "arrivee"
        ]
    );
    assert_eq!(
        LinkProfile::named("mauvais"),
        Some(scenario("mauvais").links[0])
    );
    assert_eq!(LinkProfile::named("inconnu"), None);
    let runs: Vec<_> = SCENARIOS
        .into_iter()
        .map(|scenario| (scenario.name, thread::spawn(move || play(scenario))))
        .collect();
    for (name, run) in runs {
        assert_in_sync(name, &run.join().expect("scenario").0);
    }
}

#[test]
fn every_cut_leaves_time_to_recover_in_a_default_match() {
    let needed = |name: &str| {
        scenario(name)
            .cuts
            .iter()
            .map(Cut::seconds_needed)
            .collect()
    };
    let coupure: Vec<f64> = needed("coupure");
    let arrivee: Vec<f64> = needed("arrivee");
    assert_eq!(coupure, [33.0]);
    assert_eq!(arrivee, [15.0]);
    assert!(
        SCENARIOS
            .iter()
            .flat_map(|scenario| scenario.cuts)
            .all(|cut| cut.seconds_needed() <= 50.0)
    );
}
