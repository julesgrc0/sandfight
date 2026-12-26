use crate::support::{Checksums, Rig};
use sf_game::mapgen::generate_scene;
use sf_game::{Buttons, Command, GameSettings, MapSize, TerrainMode, TickInput};
use sf_session::{ClientPhase, HostPhase};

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
    let mut checksums = Checksums::default();
    let mut compared = 0;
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
        compared += checksums.compare(&rig, SAMPLE_INTERVAL);
    }
    assert!(compared >= 20, "{compared}");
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

#[test]
fn a_gap_left_in_the_lobby_does_not_shift_the_players() {
    for terrain in [TerrainMode::Generated, TerrainMode::Drawn] {
        let mut rig = Rig::new(GameSettings {
            terrain,
            ..settings()
        });
        for index in 0..3 {
            rig.add_client(&format!("Joueur{index}"));
            rig.pump(300);
        }
        rig.network.sever(1);
        rig.pump(300);
        rig.muted.push(0);
        rig.host.start_build(rig.now);
        rig.pump(200);
        rig.host.submit_zone();
        for client in &mut rig.clients[1..] {
            client.submit_zone();
        }
        rig.pump(1000);
        for (client, index) in rig.clients[1..].iter().zip(1u8..) {
            assert_eq!(client.index(), Some(index), "{terrain:?}");
            assert_eq!(client.players(), rig.host.players(), "{terrain:?}");
        }
        let mut controlled = [false; 2];
        for _ in 0..6000 {
            if let Some(peer) = rig.controller() {
                rig.give(
                    peer,
                    TickInput {
                        buttons: Buttons::empty(),
                        commands: vec![Command::SkipTurn],
                    },
                );
            }
            rig.tick();
            for (seen, client) in controlled.iter_mut().zip(&rig.clients[1..]) {
                *seen |= client.controls();
            }
        }
        assert_eq!(controlled, [true, true], "{terrain:?}");
    }
}
