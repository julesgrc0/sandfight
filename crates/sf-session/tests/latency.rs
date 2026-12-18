mod support;

use sf_game::{Buttons, Command, GameSettings, MapSize, Phase, TickInput};
use std::collections::HashMap;
use support::Rig;

const CLIENTS: usize = 3;
const STEP_MS: u64 = 16;
const SAMPLE_INTERVAL: u64 = 30;
const MARKER_PERIOD: u32 = 45;
const MARKER_TIMEOUT_MS: u64 = 6000;
const SETTLE_MS: u64 = 4000;
const SYNC_TICKS: u32 = 900;
const REPORT_TICKS: u32 = 3000;
const JITTER_MS: u32 = 30;
const PROFILES: [(u32, u32); 6] = [(50, 2), (50, 5), (150, 2), (150, 5), (300, 2), (300, 5)];

#[derive(Copy, Clone, Debug)]
struct Profile {
    latency_ms: u32,
    jitter_ms: u32,
    loss_percent: u32,
}

#[derive(Debug, Default)]
struct Measure {
    input_delays_ms: Vec<u64>,
    lost_inputs: u32,
    stalled_client_ticks: u32,
    longest_stall_ms: u64,
    peak_frames_behind: u32,
    host_bytes_per_second: u64,
    clients_bytes_per_second: u64,
    desynced_peers: u32,
    mismatches: u32,
    final_tick_gap: u64,
    final_checksums_equal: bool,
}

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 4,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

fn scripted(tick: u32) -> TickInput {
    let mut buttons = Buttons::empty();
    match (tick / 20) % 5 {
        0 => buttons |= Buttons::RIGHT,
        1 => buttons |= Buttons::LEFT | Buttons::JUMP,
        2 => buttons |= Buttons::UP,
        3 => buttons |= Buttons::FIRE,
        _ => {}
    }
    TickInput {
        buttons,
        commands: Vec::new(),
    }
}

fn mean(values: &[u64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<u64>() as f64 / values.len() as f64
    }
}

fn percentile(values: &[u64], fraction: f64) -> u64 {
    let mut ordered = values.to_vec();
    ordered.sort_unstable();
    if ordered.is_empty() {
        return 0;
    }
    let rank = (fraction * ordered.len() as f64).ceil() as usize;
    ordered[rank.clamp(1, ordered.len()) - 1]
}

struct Marker {
    player: u8,
    fuse: u8,
    sent_at: u64,
}

fn run_profile(profile: Profile, ticks: u32) -> Measure {
    let mut rig = Rig::new(settings());
    rig.start_match(CLIENTS);
    rig.network
        .set_latency(profile.latency_ms, profile.jitter_ms);
    rig.network.set_loss(profile.loss_percent);
    rig.pump(SETTLE_MS);
    let traffic_before = rig.network.traffic();
    let started_at = rig.now;
    let mut measure = Measure::default();
    let mut host_checksums: HashMap<u64, u64> = HashMap::new();
    let mut marker: Option<Marker> = None;
    let mut markers_sent = 0u32;
    let mut stall_runs_ms = [0u64; CLIENTS];
    let mut last_ticks = [0u64; CLIENTS];
    for step in 0..ticks {
        let active = rig.host.game().and_then(|game| game.active_player());
        if let Some(player) = active {
            let mut input = scripted(step);
            let due = step % MARKER_PERIOD == 0
                && marker.is_none()
                && player > 0
                && rig
                    .host
                    .game()
                    .is_some_and(|game| game.phase() == Phase::Action);
            if due {
                markers_sent += 1;
                let fuse = 2 + (markers_sent % 3) as u8;
                input.commands.push(Command::SetFuse(fuse));
                marker = Some(Marker {
                    player,
                    fuse,
                    sent_at: rig.now,
                });
            }
            if player == 0 {
                rig.host.set_local_input(input);
            } else if let Some(client) = rig.clients.get_mut(usize::from(player) - 1) {
                client.set_local_input(input);
            }
        }
        rig.tick();
        if let Some(pending) = &marker {
            let applied = rig
                .clients
                .get(usize::from(pending.player) - 1)
                .and_then(|client| client.game())
                .is_some_and(|game| game.fuse_seconds() == pending.fuse);
            if applied {
                measure.input_delays_ms.push(rig.now - pending.sent_at);
                marker = None;
            } else if rig.now - pending.sent_at > MARKER_TIMEOUT_MS {
                measure.lost_inputs += 1;
                marker = None;
            }
        }
        let host_tick = rig.host.game().map_or(0, |game| game.tick());
        for (index, client) in rig.clients.iter().enumerate() {
            let Some(game) = client.game() else {
                continue;
            };
            if game.tick() == last_ticks[index] && host_tick > game.tick() {
                measure.stalled_client_ticks += 1;
                stall_runs_ms[index] += STEP_MS;
                measure.longest_stall_ms = measure.longest_stall_ms.max(stall_runs_ms[index]);
            } else {
                stall_runs_ms[index] = 0;
            }
            last_ticks[index] = game.tick();
            measure.peak_frames_behind = measure.peak_frames_behind.max(client.frames_behind());
        }
        if let Some(game) = rig.host.game()
            && game.tick().is_multiple_of(SAMPLE_INTERVAL)
        {
            host_checksums.insert(game.tick(), game.checksum());
        }
        for client in &rig.clients {
            if let Some(game) = client.game()
                && game.tick().is_multiple_of(SAMPLE_INTERVAL)
                && let Some(expected) = host_checksums.get(&game.tick())
                && game.checksum() != *expected
            {
                measure.mismatches += 1;
            }
        }
    }
    let seconds = (rig.now - started_at).max(1) as f64 / 1000.0;
    let traffic = rig.network.traffic();
    measure.host_bytes_per_second =
        ((traffic.sent_by_host - traffic_before.sent_by_host) as f64 / seconds) as u64;
    measure.clients_bytes_per_second =
        ((traffic.sent_by_clients - traffic_before.sent_by_clients) as f64 / seconds) as u64;
    measure.desynced_peers = rig.host.desynced_peers();
    rig.pump(u64::from(profile.latency_ms) * 40 + SETTLE_MS);
    let host = rig.host.game().expect("host game");
    measure.final_tick_gap = rig
        .clients
        .iter()
        .filter_map(|client| client.game())
        .map(|game| host.tick().abs_diff(game.tick()))
        .max()
        .unwrap_or(u64::MAX);
    measure.final_checksums_equal = rig
        .clients
        .iter()
        .filter_map(|client| client.game())
        .all(|game| game.tick() == host.tick() && game.checksum() == host.checksum());
    measure
}

#[test]
fn latency_profile_keeps_peers_in_sync() {
    let profile = Profile {
        latency_ms: 150,
        jitter_ms: JITTER_MS,
        loss_percent: 5,
    };
    let measure = run_profile(profile, SYNC_TICKS);
    assert_eq!(measure.mismatches, 0);
    assert_eq!(measure.desynced_peers, 0);
    assert_eq!(measure.final_tick_gap, 0);
    assert!(measure.final_checksums_equal);
    assert!(!measure.input_delays_ms.is_empty());
}

#[test]
#[ignore]
fn latency_matrix_report() {
    println!(
        "{:<14} {:>8} {:>8} {:>8} {:>7} {:>7} {:>9} {:>9} {:>8} {:>8} {:>7}",
        "profil",
        "delai ms",
        "p95 ms",
        "max ms",
        "perdus",
        "arrets %",
        "arret ms",
        "retard",
        "hote B/s",
        "clients",
        "sync"
    );
    for (latency_ms, loss_percent) in PROFILES {
        let profile = Profile {
            latency_ms,
            jitter_ms: JITTER_MS,
            loss_percent,
        };
        let measure = run_profile(profile, REPORT_TICKS);
        let delays = &measure.input_delays_ms;
        println!(
            "{:<14} {:>8.0} {:>8} {:>8} {:>7} {:>7} {:>9} {:>9} {:>8} {:>8} {:>7}",
            format!("{latency_ms}ms {loss_percent}%"),
            mean(delays),
            percentile(delays, 0.95),
            percentile(delays, 1.0),
            measure.lost_inputs,
            measure.stalled_client_ticks * 100 / (REPORT_TICKS * CLIENTS as u32),
            measure.longest_stall_ms,
            measure.peak_frames_behind,
            measure.host_bytes_per_second,
            measure.clients_bytes_per_second,
            if measure.final_checksums_equal
                && measure.mismatches == 0
                && measure.desynced_peers == 0
            {
                "ok"
            } else {
                "DESYNC"
            },
        );
    }
}
