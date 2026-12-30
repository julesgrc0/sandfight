use crate::support::{RawPeer, Rig, test_key};
use sf_core::IRect;
use sf_game::{
    BuildCanvas, Buttons, Command, Game, GameSettings, MapSize, TickInput, ZoneData, zone_rect,
};
use sf_net::{HOST, MemoryTransport, Transport, TransportEvent};
use sf_session::{HostPhase, Message, PROTOCOL_VERSION, encode};

const TICKS_PER_SECOND: usize = 62;

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 2,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

fn was_dropped(transport: &mut MemoryTransport) -> bool {
    let mut events = Vec::new();
    transport.poll(&mut events);
    events
        .iter()
        .any(|event| matches!(event, TransportEvent::Disconnected(_)))
}

fn alive_units(game: &Game, player: u8) -> usize {
    game.units()
        .iter()
        .filter(|unit| unit.player == player && unit.alive)
        .count()
}

fn end_the_turn(rig: &mut Rig) {
    let before = rig.game_of(0).active_player();
    for _ in 0..20_000 {
        if rig.game_of(0).active_player() != before {
            return;
        }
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
    }
    panic!("the turn never ended");
}

fn table() -> (Rig, RawPeer) {
    let mut rig = Rig::new(settings());
    let mut raw = rig.start_match_with_raw(2, &settings());
    assert!(!was_dropped(&mut raw.transport));
    (rig, raw)
}

fn assert_the_honest_agree(rig: &mut Rig) {
    rig.pump(1000);
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
}

#[test]
fn a_report_flood_expels_the_attacker_and_spares_the_others() {
    let (mut rig, mut raw) = table();
    for _ in 0..3 * TICKS_PER_SECOND {
        for _ in 0..160 {
            raw.acknowledge();
        }
        rig.tick();
    }
    assert!(was_dropped(&mut raw.transport));
    end_the_turn(&mut rig);
    assert_eq!(alive_units(rig.host.game().unwrap(), 3), 0);
    assert!(alive_units(rig.host.game().unwrap(), 1) > 0);
    assert_the_honest_agree(&mut rig);
}

#[test]
fn a_backlog_of_twenty_seconds_expels_nobody() {
    let (mut rig, mut raw) = table();
    for _ in 0..450 {
        raw.acknowledge();
    }
    rig.pump(1000);
    assert!(!was_dropped(&mut raw.transport));
    rig.muted.push(0);
    rig.tick_n(20 * TICKS_PER_SECOND as u32);
    rig.muted.clear();
    rig.tick_n(10 * TICKS_PER_SECOND as u32);
    assert!(!was_dropped(&mut raw.transport));
    assert_the_honest_agree(&mut rig);
}

#[test]
fn a_tab_back_after_minutes_is_not_a_cheat() {
    let (mut rig, mut raw) = table();
    rig.muted.push(0);
    rig.tick_n(200 * TICKS_PER_SECOND as u32);
    rig.muted.clear();
    rig.tick_n(10 * TICKS_PER_SECOND as u32);
    assert!(!was_dropped(&mut raw.transport));
    assert_eq!(rig.host.game().unwrap().player_count(), 4);
    assert!(alive_units(rig.host.game().unwrap(), 1) > 0);
    assert_the_honest_agree(&mut rig);
}

fn flood_while_the_host_is_away(away_ms: u64) -> bool {
    let (mut rig, mut raw) = table();
    for _ in 0..2_000 {
        raw.acknowledge();
    }
    rig.now += away_ms;
    rig.network.advance(200);
    rig.pump(1000);
    was_dropped(&mut raw.transport)
}

#[test]
fn a_host_back_from_the_background_reads_its_backlog() {
    assert!(!flood_while_the_host_is_away(60_000));
    assert!(flood_while_the_host_is_away(0));
}

#[test]
fn chat_is_throttled_without_expelling() {
    let (mut rig, mut raw) = table();
    for _ in 0..200 {
        raw.send(&Message::Chat {
            from: 3,
            text: "encore".to_string(),
        });
    }
    rig.pump(3000);
    for received in [
        rig.host.drain_chat(),
        rig.clients[0].drain_chat(),
        rig.clients[1].drain_chat(),
    ] {
        assert!((5..=8).contains(&received.len()), "{}", received.len());
    }
    assert!(!was_dropped(&mut raw.transport));
}

#[test]
fn a_full_table_of_honest_talkers_is_heard_whole() {
    let mut rig = Rig::new(GameSettings {
        max_players: 8,
        ..settings()
    });
    for number in 1..8 {
        rig.add_client(&format!("Joueur{number}"));
        rig.pump(200);
    }
    rig.pump(1000);
    assert_eq!(rig.host.players().len(), 8);
    rig.clients[0].drain_chat();
    let speak = |rig: &mut Rig| {
        rig.host.send_chat("bonjour");
        for client in &mut rig.clients[1..] {
            client.send_chat("bonjour");
        }
    };
    let mut heard = 0;
    for _ in 0..5 {
        speak(&mut rig);
    }
    for _ in 0..10 {
        rig.pump(1100);
        heard += rig.clients[0].drain_chat().len();
        speak(&mut rig);
    }
    rig.pump(1000);
    heard += rig.clients[0].drain_chat().len();
    assert_eq!(heard, 7 * 15);
}

#[test]
fn unread_chat_is_bounded() {
    let (mut rig, mut raw) = table();
    for line in 0..80 {
        raw.send(&Message::Chat {
            from: 3,
            text: format!("ligne {line}"),
        });
        rig.pump(1000);
    }
    for received in [rig.host.drain_chat(), rig.clients[0].drain_chat()] {
        assert_eq!(received.len(), 64);
        assert_eq!(received.last().unwrap().1, "ligne 79");
    }
}

#[test]
fn skin_spam_is_broadcast_at_most_ten_times_a_second() {
    let mut rig = Rig::new(settings());
    let mut talker = rig.join_raw();
    let mut listener = rig.join_raw();
    listener.collect();
    listener.inbox.clear();
    for second in 0..4 {
        for tick in 0..TICKS_PER_SECOND {
            if second < 3 {
                for turn in 0..5u8 {
                    talker.send(&Message::SetSkin {
                        skin: [(tick % 7) as u8, turn, 0, 0, 0],
                    });
                }
            }
            rig.pump(16);
        }
        listener.collect();
        let states = std::mem::take(&mut listener.inbox)
            .into_iter()
            .filter(|message| matches!(message, Message::LobbyState { .. }))
            .count();
        assert!(states <= 11, "{states} in second {second}");
    }
    assert_eq!(rig.host.players()[1].skin, [(61 % 7) as u8, 4, 0, 0, 0]);
    assert!(!was_dropped(&mut talker.transport));
}

#[test]
fn a_silent_peer_is_disconnected_after_ten_seconds() {
    let mut rig = Rig::new(settings());
    let mut mute = rig.network.join();
    let mut player = rig.join_raw();
    rig.pump(8_500);
    assert!(!was_dropped(&mut mute));
    rig.pump(1_500);
    assert!(was_dropped(&mut mute));
    rig.pump(5_000);
    assert!(!was_dropped(&mut player.transport));
    assert_eq!(rig.host.players().len(), 2);
}

fn hello(version: u16) -> Message {
    Message::Hello {
        version,
        name: "Brut".to_string(),
        skin: [0; 5],
        key: test_key(201),
    }
}

#[test]
fn a_peer_is_refused_only_once() {
    let mut rig = Rig::new(settings());
    let mut raw = rig.network.join();
    rig.pump(200);
    for _ in 0..5 {
        raw.send(HOST, &encode(&hello(PROTOCOL_VERSION + 1)));
    }
    raw.send(HOST, &encode(&hello(PROTOCOL_VERSION)));
    rig.pump(500);
    let mut events = Vec::new();
    raw.poll(&mut events);
    let answers = events
        .iter()
        .filter(|event| matches!(event, TransportEvent::Message(..)))
        .count();
    assert_eq!(answers, 1);
    assert_eq!(rig.host.players().len(), 1);
}

#[test]
fn oversized_packets_expel_a_stranger_and_a_player() {
    let mut rig = Rig::new(settings());
    let mut stranger = rig.network.join();
    rig.pump(200);
    for _ in 0..10 {
        stranger.send(HOST, &[0xff; 1025]);
    }
    rig.pump(300);
    assert!(was_dropped(&mut stranger));
    let (mut rig, mut raw) = table();
    for _ in 0..15 {
        raw.send_bytes(&[0xff; 4097]);
    }
    rig.pump(2000);
    assert!(was_dropped(&mut raw.transport));
}

fn busy_zone(index: u8, players: usize) -> (ZoneData, IRect) {
    let (width, height) = settings().map_size.dimensions();
    let rect = zone_rect(width, height, players, usize::from(index));
    let mut encoded = vec![1];
    for cell in 0..rect.area() {
        encoded.extend_from_slice(&[1, (cell % 2) as u8]);
    }
    (ZoneData { index, encoded }, rect)
}

#[test]
fn a_late_zone_costs_nothing() {
    let (mut rig, mut raw) = table();
    let (zone, _) = busy_zone(3, 4);
    assert!(zone.encoded.len() > 4096);
    for _ in 0..30 {
        raw.send(&Message::ZoneSubmit(zone.clone()));
    }
    rig.pump(500);
    assert!(!was_dropped(&mut raw.transport));
}

fn building_with_raw() -> (Rig, RawPeer) {
    let mut rig = Rig::new(settings());
    rig.add_client("Zoé");
    rig.pump(300);
    let raw = rig.join_raw();
    rig.begin_build();
    rig.host.submit_zone();
    rig.clients[0].submit_zone();
    rig.pump(300);
    (rig, raw)
}

#[test]
fn a_zone_longer_than_its_area_is_refused() {
    let (mut rig, mut raw) = building_with_raw();
    let (mut zone, _) = busy_zone(2, 3);
    zone.encoded.push(0);
    raw.send(&Message::ZoneSubmit(zone));
    rig.pump(500);
    assert!(matches!(rig.host.phase(), HostPhase::Build { .. }));
    raw.send(&Message::ZoneSubmit(
        BuildCanvas::new(&settings(), 3, 2, 5).submit(),
    ));
    rig.pump(500);
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    assert!(!was_dropped(&mut raw.transport));
}

#[test]
fn repeated_oversized_zones_expel() {
    let (mut rig, mut raw) = building_with_raw();
    let (mut zone, _) = busy_zone(2, 3);
    zone.encoded.push(0);
    for _ in 0..30 {
        raw.send(&Message::ZoneSubmit(zone.clone()));
    }
    rig.pump(2000);
    assert!(was_dropped(&mut raw.transport));
}

#[test]
fn messages_only_a_host_sends_expel() {
    let (mut rig, mut raw) = table();
    for _ in 0..20 {
        raw.send(&Message::Welcome { index: 1 });
    }
    rig.pump(500);
    assert!(was_dropped(&mut raw.transport));
}
