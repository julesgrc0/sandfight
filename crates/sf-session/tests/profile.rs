mod support;

use std::cell::Cell;

use sf_game::{GameSettings, MapSize, TerrainMode};
use sf_profile::{Config, Name, Recording, Timeline, Track};
use support::Rig;

const STEP_MS: u64 = 16;

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

fn clock() -> u64 {
    NOW.set(NOW.get() + 1_000);
    NOW.get()
}

fn start(rig: &Rig) {
    NOW.set(rig.now * 1_000_000);
    sf_profile::start(Config {
        capacity: 1 << 18,
        clock,
        tracks: Track::ALL,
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
        .filter(|sample| sample.name == name.index())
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
    let sent_while_catching_up = timeline.slices.iter().any(|slice| {
        slice.name == Name::Send.index() && under(&timeline, slice.parent, Name::CatchUp)
    });
    assert!(sent_while_catching_up);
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
    rig.network.set_latency(1_000, 0);
    follow(&mut rig, 150);
    let timeline = Timeline::of(&stop());
    let stalls: Vec<u64> = timeline
        .intervals
        .iter()
        .filter(|interval| interval.name == Name::Stall.index())
        .map(|interval| interval.duration_ns)
        .collect();
    assert_eq!(stalls.len(), 1, "{stalls:?}");
    assert!(stalls[0] >= 900_000_000, "{stalls:?}");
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
