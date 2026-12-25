use std::cell::Cell;
use std::collections::BTreeMap;

use crate::support::{Rig, Table};
use sf_game::{GameSettings, MapSize, TerrainMode};
use sf_profile::{Config, Name, Recording, Timeline, Track};
use sf_session::stress::SCENARIOS;

const STEP_MS: u64 = 16;

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

fn clock() -> u64 {
    NOW.set(NOW.get() + 1_000);
    NOW.get()
}

fn start(rig: &Rig) {
    start_at(rig.now, Track::ALL);
}

fn start_at(now_ms: u64, tracks: u32) {
    NOW.set(now_ms * 1_000_000);
    sf_profile::start(Config {
        capacity: 1 << 18,
        clock,
        tracks,
    });
}

fn stop() -> Recording {
    let recording = sf_profile::stop().expect("recording");
    assert_eq!(recording.dropped, 0);
    recording
}

fn follow(rig: &mut Rig, ticks: u32) {
    for _ in 0..ticks {
        NOW.set((rig.now + STEP_MS) * 1_000_000);
        rig.tick();
    }
}

fn rig(latency_ms: u32, client_count: usize) -> Rig {
    let mut rig = Rig::new(GameSettings {
        terrain: TerrainMode::Generated,
        map_size: MapSize::Small,
        ..GameSettings::default()
    });
    rig.network.set_latency(latency_ms, 0);
    rig.start_match(client_count);
    rig
}

fn counted(timeline: &Timeline, name: Name) -> Vec<(Option<usize>, u32)> {
    timeline
        .samples
        .iter()
        .filter(|sample| sample.name == name.index() && sample.track == Track::NETWORK.0)
        .map(|sample| (sample.slice, sample.value))
        .collect()
}

fn under(timeline: &Timeline, slice: Option<usize>, name: Name) -> bool {
    slice.is_some_and(|index| timeline.slices[index].name == name.index())
}

#[test]
fn a_client_records_its_buffer_and_its_sends() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut rig = rig(30, 1);
    follow(&mut rig, 30);
    start(&rig);
    follow(&mut rig, 130);
    let timeline = Timeline::of(&stop());
    for name in [
        Name::NetTurn,
        Name::Receive,
        Name::Decode,
        Name::CatchUp,
        Name::Send,
    ] {
        assert!(
            timeline
                .slices
                .iter()
                .any(|slice| slice.name == name.index()),
            "{name:?}"
        );
    }
    let buffered = counted(&timeline, Name::Buffered);
    assert!(!buffered.is_empty());
    assert!(
        buffered
            .iter()
            .all(|&(slice, _)| under(&timeline, slice, Name::CatchUp))
    );
    let packets = counted(&timeline, Name::Packets);
    assert!(
        packets
            .iter()
            .all(|&(slice, value)| value == 1 && under(&timeline, slice, Name::Send))
    );
    let bytes = counted(&timeline, Name::Bytes);
    assert_eq!(bytes.len(), packets.len());
    assert!(bytes.iter().all(|&(_, value)| value > 0));
}

#[test]
fn a_latency_jump_shows_as_one_stall() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut rig = rig(0, 1);
    follow(&mut rig, 30);
    start(&rig);
    follow(&mut rig, 10);
    rig.network.set_latency(300, 0);
    follow(&mut rig, 150);
    let timeline = Timeline::of(&stop());
    let stalls: Vec<u64> = timeline
        .intervals
        .iter()
        .filter(|interval| interval.name == Name::Stall.index())
        .map(|interval| interval.duration_ns)
        .collect();
    assert_eq!(stalls.len(), 1, "{stalls:?}");
    assert!(stalls[0] >= 200_000_000, "{stalls:?}");
}

#[test]
fn the_host_measures_the_round_trip_of_each_peer() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut rig = rig(50, 2);
    start(&rig);
    follow(&mut rig, 200);
    let timeline = Timeline::of(&stop());
    for peer in [1, 2] {
        let round_trip = rig.host.round_trip_ms(peer).expect("round trip");
        assert!((100..=140).contains(&round_trip), "{peer}: {round_trip}");
        assert!(
            timeline.samples.iter().any(|sample| {
                sample.name == Name::RoundTrip.index() && sample.track == Track::peer(peer as u8).0
            }),
            "{peer}"
        );
    }
}

#[test]
fn the_host_counts_what_each_player_receives() {
    if !sf_profile::ENABLED {
        return;
    }
    let mut rig = rig(50, 2);
    follow(&mut rig, 60);
    start(&rig);
    follow(&mut rig, 320);
    let timeline = Timeline::of(&stop());
    for peer in [1, 2] {
        let seen = |name: Name| -> Vec<u32> {
            timeline
                .samples
                .iter()
                .filter(|sample| sample.name == name.index() && sample.track == Track::peer(peer).0)
                .map(|sample| sample.value)
                .collect()
        };
        let packets = seen(Name::Packets);
        assert!((4..=6).contains(&packets.len()), "{packets:?}");
        assert!(
            packets.iter().all(|count| (10..=35).contains(count)),
            "{packets:?}"
        );
        let bytes = seen(Name::Bytes);
        assert_eq!(bytes.len(), packets.len());
        assert!(
            bytes
                .iter()
                .zip(&packets)
                .all(|(bytes, packets)| bytes > packets)
        );
        let behind = seen(Name::Behind);
        assert_eq!(behind.len(), packets.len());
        assert!(
            behind.iter().all(|ticks| (1..=40).contains(ticks)),
            "{behind:?}"
        );
    }
}

#[test]
fn each_command_shows_its_trip_then_its_application() {
    if !sf_profile::ENABLED {
        return;
    }
    let scenario = SCENARIOS
        .into_iter()
        .find(|scenario| scenario.name == "moyen")
        .expect("known scenario");
    let mut table = Table::connected(scenario, 1);
    start_at(table.now_ms, Track::PEERS);
    for _ in 0..1_200 {
        table.advance();
        NOW.set(table.now_ms * 1_000_000);
        table.room.step(table.now_ms);
    }
    let timeline = Timeline::of(&stop());
    let of = |name: Name| {
        timeline
            .intervals
            .iter()
            .filter(move |interval| interval.name == name.index())
    };
    let peers: Vec<u8> = (0..4).map(|peer| Track::peer(peer).0).collect();
    for &track in &peers {
        assert!(of(Name::Order).any(|order| order.track == track), "{track}");
    }
    for order in of(Name::Order) {
        assert!(
            of(Name::Trip).any(|trip| trip.track == order.track
                && trip.start_ns == order.start_ns
                && trip.duration_ns <= order.duration_ns),
            "{order:?}"
        );
    }
    let one_way_ns = (scenario.links[0].latency_ms * 1_000_000.0) as u64;
    let mut commands: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for trip in of(Name::Trip) {
        commands
            .entry(trip.start_ns)
            .or_default()
            .push(trip.duration_ns);
    }
    for trips in commands.values() {
        let authored = trips.iter().filter(|&&trip| trip <= 17_000_000).count();
        let carried = trips.iter().filter(|&&trip| trip >= one_way_ns / 2).count();
        assert_eq!((authored, carried), (1, trips.len() - 1), "{trips:?}");
    }
    assert!(commands.values().any(|trips| trips.len() == peers.len()));
}
