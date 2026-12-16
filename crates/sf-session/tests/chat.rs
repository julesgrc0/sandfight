mod support;

use sf_game::{GameSettings, MapSize};
use sf_session::Message;
use support::Rig;

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 2,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

#[test]
fn client_chat_reaches_the_other_players() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    rig.clients[0].send_chat("Bravo !");
    rig.pump(300);
    assert_eq!(rig.host.drain_chat(), [(1, "Bravo !".to_string())]);
    assert_eq!(rig.clients[1].drain_chat(), [(1, "Bravo !".to_string())]);
    assert!(rig.clients[0].drain_chat().is_empty());
    assert!(rig.host.drain_chat().is_empty());
}

#[test]
fn host_chat_reaches_every_client() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    rig.host.send_chat("  Merci !  ");
    rig.host.send_chat("   ");
    rig.pump(300);
    for client in &mut rig.clients {
        assert_eq!(client.drain_chat(), [(0, "Merci !".to_string())]);
        assert!(client.drain_chat().is_empty());
    }
    assert!(rig.host.drain_chat().is_empty());
}

#[test]
fn the_host_sets_the_chat_sender() {
    let settings = settings();
    let mut rig = Rig::new(settings.clone());
    let mut raw = rig.start_match_with_raw(1, &settings);
    raw.send(&Message::Chat {
        from: 0,
        text: "salut".to_string(),
    });
    rig.pump(300);
    assert_eq!(rig.host.drain_chat(), [(2, "salut".to_string())]);
    assert_eq!(rig.clients[0].drain_chat(), [(2, "salut".to_string())]);
}
