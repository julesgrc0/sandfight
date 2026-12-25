use crate::support::Rig;
use sf_game::mapgen::generate_scene;
use sf_game::{Buttons, GameSettings, MapSize, TerrainMode, TickInput};
use sf_session::{ClientPhase, HostPhase};
use std::collections::HashMap;

const SAMPLE_INTERVAL: u64 = 30;

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        max_players: 4,
        units_per_player: 2,
        ..GameSettings::default()
    }
}

fn lobby(client_count: usize) -> Rig {
    let mut rig = Rig::new(settings());
    for index in 0..client_count {
        rig.add_client(&format!("Joueur{index}"));
        rig.pump(300);
    }
    rig
}

#[test]
fn the_host_skips_the_build_phase() {
    let mut rig = lobby(2);
    assert_eq!(*rig.host.phase(), HostPhase::Lobby);
    rig.host.start_build(rig.now);
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    assert!(rig.host.canvas_mut().is_none());
    assert!(rig.host.game().is_some());
}

#[test]
fn every_peer_starts_on_the_same_generated_map_without_building() {
    let mut rig = lobby(2);
    rig.host.start_build(rig.now);
    for _ in 0..40 {
        rig.pump(10);
        for client in &rig.clients {
            assert_ne!(*client.phase(), ClientPhase::Build);
        }
    }
    for client in &mut rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Playing);
        assert!(client.canvas_mut().is_none());
    }
    let host = rig.host.game().expect("host game");
    let reference = host.world().checksum();
    for client in &rig.clients {
        assert_eq!(
            client.game().expect("client game").world().checksum(),
            reference
        );
    }
}

#[test]
fn every_peer_starts_with_the_same_buried_crates() {
    let mut rig = lobby(2);
    rig.host.start_build(rig.now);
    let expected: Vec<_> = rig
        .host
        .game()
        .expect("host game")
        .crates()
        .iter()
        .map(|supply| (supply.pos, supply.kind))
        .collect();
    assert!(!expected.is_empty());
    for _ in 0..400 {
        if rig.clients.iter().all(|client| client.game().is_some()) {
            break;
        }
        rig.pump(10);
    }
    for client in &rig.clients {
        let found: Vec<_> = client
            .game()
            .expect("client game")
            .crates()
            .iter()
            .map(|supply| (supply.pos, supply.kind))
            .collect();
        assert_eq!(found, expected);
    }
}

#[test]
fn generated_matches_stay_in_lockstep() {
    let mut rig = lobby(2);
    rig.network.set_latency(40, 20);
    rig.host.start_build(rig.now);
    rig.pump(1000);
    let mut host_checksums: HashMap<u64, u64> = HashMap::new();
    let mut counter = 0u32;
    for _ in 0..1500 {
        rig.play_scripted(1, |_, _| {
            counter += 1;
            let buttons = if (counter / 20).is_multiple_of(2) {
                Buttons::RIGHT
            } else {
                Buttons::FIRE
            };
            TickInput {
                buttons,
                commands: Vec::new(),
            }
        });
        let game = rig.host.game().expect("host game");
        if game.tick().is_multiple_of(SAMPLE_INTERVAL) {
            host_checksums.insert(game.tick(), game.checksum());
        }
        for client in &rig.clients {
            let game = client.game().expect("client game");
            if game.tick().is_multiple_of(SAMPLE_INTERVAL)
                && let Some(expected) = host_checksums.get(&game.tick())
            {
                assert_eq!(game.checksum(), *expected, "tick {}", game.tick());
            }
        }
    }
    assert_eq!(rig.host.desynced_peers(), 0);
}

#[test]
fn the_lobby_seed_decides_the_map() {
    let mut rig = lobby(1);
    rig.host.set_seed(4_242);
    rig.host.start_build(rig.now);
    let expected = generate_scene(&settings(), 2, 4_242).0.checksum();
    assert_eq!(
        rig.host.game().expect("host game").world().checksum(),
        expected
    );
    rig.host.set_seed(1);
    for _ in 0..400 {
        if rig.clients[0].game().is_some() {
            break;
        }
        rig.pump(10);
    }
    let client = rig.clients[0].game().expect("client game");
    assert_eq!(client.world().checksum(), expected);
}
