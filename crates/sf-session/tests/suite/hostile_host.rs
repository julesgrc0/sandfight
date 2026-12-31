use crate::support::{test_identity, test_key};
use sf_game::mapgen::generate_scene;
use sf_game::{Game, GameSettings, MapSize, Skyline, TerrainMode};
use sf_net::{MemoryNetwork, MemoryTransport, Transport, compress};
use sf_session::{ClientPhase, ClientSession, LobbyPlayer, Message, delta, encode};
use sf_sim::{Material, World};

const SEED: u64 = 9;
const CLIENT: u16 = 1;

struct Hostile {
    network: MemoryNetwork,
    host: MemoryTransport,
    client: ClientSession<MemoryTransport>,
    now: u64,
}

fn generated() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Generated,
        max_players: 4,
        units_per_player: 1,
        ..GameSettings::default()
    }
    .sanitized()
}

fn drawn() -> GameSettings {
    GameSettings {
        terrain: TerrainMode::Drawn,
        ..generated()
    }
    .sanitized()
}

fn player(index: u8, name: &str) -> LobbyPlayer {
    LobbyPlayer {
        peer: u16::from(index),
        index,
        name: name.to_string(),
        skin: [0; 5],
        key: test_key(index),
    }
}

fn two_players() -> Vec<LobbyPlayer> {
    vec![player(0, "Hôte"), player(1, "Zoé")]
}

fn state_of(settings: &GameSettings, players: usize) -> Vec<u8> {
    let (world, buried) = generate_scene(settings, players, SEED);
    let game = Game::new(settings.clone(), players, &world, SEED).with_buried_crates(buried);
    compress(&delta::describe(&game.save(), &[]))
}

fn resync(seq: u64, writer: u8, state: Vec<u8>) -> Message {
    Message::Resync {
        epoch: 1,
        seq,
        writer,
        seed: SEED,
        state,
        digest: [0; 32],
    }
}

impl Hostile {
    fn connected() -> Hostile {
        let network = MemoryNetwork::new(7);
        let host = network.host();
        let client = ClientSession::new(network.join(), "Zoé").with_identity(test_identity(1));
        let mut hostile = Hostile {
            network,
            host,
            client,
            now: 0,
        };
        hostile.pump(200);
        hostile
    }

    fn welcomed() -> Hostile {
        let mut hostile = Hostile::connected();
        hostile.send(&Message::Welcome { index: 1 });
        hostile
    }

    fn in_lobby(settings: GameSettings) -> Hostile {
        let mut hostile = Hostile::welcomed();
        hostile.send(&Message::LobbyState {
            settings,
            players: two_players(),
        });
        hostile
    }

    fn playing() -> Hostile {
        let mut hostile = Hostile::in_lobby(generated());
        hostile.send(&Message::MatchStart {
            index: 1,
            player_count: 2,
            seed: SEED,
            map: None,
        });
        assert_eq!(*hostile.client.phase(), ClientPhase::Playing);
        hostile
    }

    fn pump(&mut self, ms: u64) {
        for _ in 0..ms / 16 {
            self.now += 16;
            self.network.advance(16);
            self.client.update(self.now);
            self.client.tick();
            let mut events = Vec::new();
            self.host.poll(&mut events);
        }
    }

    fn send(&mut self, message: &Message) {
        self.host.send(CLIENT, &encode(message));
        self.pump(200);
    }

    fn refused(&self) -> bool {
        *self.client.phase() == ClientPhase::Over
    }
}

#[test]
fn lobby_settings_out_of_bounds_end_the_session() {
    let hostile = Hostile::in_lobby(GameSettings {
        max_players: 200,
        ..generated()
    });
    assert!(hostile.refused());
}

#[test]
fn a_lobby_that_makes_no_sense_is_ignored() {
    let mut crowd: Vec<LobbyPlayer> = (0..8).map(|index| player(index, "Zoé")).collect();
    crowd.push(player(7, "Zoé"));
    let lists = [
        Vec::new(),
        crowd,
        vec![player(0, "Hôte"), player(0, "Zoé")],
        vec![player(0, "Hôte"), player(8, "Zoé")],
        vec![player(0, "Hôte"), player(1, "<b>Zoé</b>")],
        vec![player(0, "Hôte"), player(1, &"a".repeat(40))],
    ];
    for players in lists {
        let mut hostile = Hostile::in_lobby(generated());
        hostile.send(&Message::LobbyState {
            settings: generated(),
            players: players.clone(),
        });
        assert_eq!(*hostile.client.phase(), ClientPhase::Lobby, "{players:?}");
        assert_eq!(hostile.client.players(), two_players(), "{players:?}");
    }
}

fn start_build(settings: GameSettings, player_count: u8, seconds: u32) -> Hostile {
    let mut hostile = Hostile::in_lobby(drawn());
    hostile.send(&Message::StartBuild {
        settings,
        player_count,
        index: 1,
        seconds,
        seed: SEED,
    });
    hostile
}

#[test]
fn a_build_within_bounds_starts() {
    let hostile = start_build(drawn(), 2, drawn().build_seconds);
    assert_eq!(*hostile.client.phase(), ClientPhase::Build);
}

#[test]
fn a_build_out_of_bounds_ends_the_session() {
    let seconds = drawn().build_seconds;
    let inflated = GameSettings {
        unit_hp: 1_000_000,
        ..drawn()
    };
    assert!(start_build(inflated, 2, seconds).refused());
    assert!(start_build(drawn(), 2, seconds + 1).refused());
    assert!(start_build(drawn(), 2, u32::MAX).refused());
    assert!(start_build(drawn(), 1, seconds).refused());
    assert!(start_build(drawn(), 5, seconds).refused());
}

#[test]
fn a_match_of_one_player_ends_the_session() {
    let mut hostile = Hostile::in_lobby(generated());
    hostile.send(&Message::MatchStart {
        index: 0,
        player_count: 1,
        seed: SEED,
        map: None,
    });
    assert!(hostile.refused());
}

fn drawn_match(map: Vec<u8>) -> Hostile {
    let mut hostile = Hostile::in_lobby(drawn());
    hostile.send(&Message::MatchStart {
        index: 1,
        player_count: 2,
        seed: SEED,
        map: Some(map),
    });
    hostile
}

#[test]
fn the_busiest_map_is_accepted_and_a_longer_one_is_not() {
    let (width, height) = drawn().grid_size();
    let mut world = World::new(width, height, SEED);
    for y in 0..height {
        for x in 0..width {
            if (y * width + x) % 2 == 0 {
                world.place(x, y, Material::Dirt);
            }
        }
    }
    let busiest = world.encode_materials(world.bounds());
    let limit = 1 + 2 * (width * height) as usize;
    assert_eq!(busiest.len(), limit);
    assert_eq!(
        *drawn_match(compress(&busiest)).client.phase(),
        ClientPhase::Playing
    );
    assert!(drawn_match(compress(&vec![1; limit + 1])).refused());
}

fn shaped() -> GameSettings {
    GameSettings {
        terrain: TerrainMode::Shaped,
        ..generated()
    }
    .sanitized()
}

fn shaped_match(map: Option<Vec<u8>>) -> Hostile {
    let mut hostile = Hostile::in_lobby(shaped());
    hostile.send(&Message::MatchStart {
        index: 1,
        player_count: 2,
        seed: SEED,
        map,
    });
    hostile
}

#[test]
fn a_truncated_or_out_of_bounds_skyline_is_refused() {
    let line = Skyline::flat(&shaped()).encode();
    assert_eq!(
        *shaped_match(Some(compress(&line))).client.phase(),
        ClientPhase::Playing
    );
    let mut sky = line.clone();
    sky[..2].fill(0);
    let long = [line.clone(), vec![0, 0]].concat();
    for map in [
        None,
        Some(compress(&line[2..])),
        Some(compress(&sky)),
        Some(compress(&long)),
        Some(line),
    ] {
        assert!(shaped_match(map).refused());
    }
}

#[test]
fn chat_needs_another_known_player() {
    let mut hostile = Hostile::in_lobby(generated());
    for from in [5, 1, 0, 200] {
        hostile.send(&Message::Chat {
            from,
            text: format!("de {from}"),
        });
    }
    assert_eq!(hostile.client.drain_chat(), [(0, "de 0".to_string())]);
}

#[test]
fn a_sound_resync_is_loaded() {
    let mut hostile = Hostile::playing();
    hostile.send(&resync(100, 0, state_of(&generated(), 2)));
    assert_eq!(*hostile.client.phase(), ClientPhase::Playing);
    assert!(hostile.client.take_resynced());
    hostile.send(&Message::Resync {
        epoch: 2,
        seq: 100,
        writer: 0,
        seed: SEED,
        state: state_of(&generated(), 2),
        digest: [0; 32],
    });
    assert!(hostile.client.take_resynced());
}

#[test]
fn a_resync_out_of_bounds_ends_the_session() {
    let altered = GameSettings {
        turn_seconds: generated().turn_seconds + 1,
        ..generated()
    };
    let smaller = compress(&delta::describe(
        &Game::new(generated(), 2, &World::new(120, 90, SEED), SEED).save(),
        &[],
    ));
    let refused = [
        ("writer", resync(100, 2, state_of(&generated(), 2))),
        ("seq", resync(u64::MAX, 0, state_of(&generated(), 2))),
        ("settings", resync(100, 0, state_of(&altered, 2))),
        ("players", resync(100, 0, state_of(&generated(), 3))),
        ("dimensions", resync(100, 0, smaller)),
    ];
    for (name, message) in refused {
        let mut hostile = Hostile::playing();
        hostile.send(&message);
        assert!(hostile.refused(), "{name}");
    }
}

#[test]
fn a_resync_cannot_go_back_in_time() {
    let mut hostile = Hostile::playing();
    hostile.send(&resync(100, 0, state_of(&generated(), 2)));
    hostile.send(&Message::Resync {
        epoch: 2,
        seq: 99,
        writer: 0,
        seed: SEED,
        state: state_of(&generated(), 2),
        digest: [0; 32],
    });
    assert!(hostile.refused());
}

#[test]
fn unreadable_packets_from_the_host_end_the_session() {
    let mut hostile = Hostile::playing();
    for _ in 0..9 {
        hostile.host.send(CLIENT, &[0xff; 8]);
    }
    hostile.pump(200);
    assert!(!hostile.refused());
    hostile.host.send(CLIENT, &[0xff; 8]);
    hostile.pump(200);
    assert!(hostile.refused());
}

#[test]
fn a_flooding_host_is_dropped() {
    let mut hostile = Hostile::playing();
    let ping = encode(&Message::Ping { nonce: 1 });
    for _ in 0..2_000 {
        hostile.host.send(CLIENT, &ping);
    }
    hostile.pump(200);
    assert!(!hostile.refused());
    for _ in 0..1_000 {
        hostile.host.send(CLIENT, &ping);
    }
    hostile.pump(200);
    assert!(hostile.refused());
}

#[test]
fn the_host_cannot_bury_the_client_in_chat() {
    let mut hostile = Hostile::playing();
    for _ in 0..200 {
        hostile.host.send(
            CLIENT,
            &encode(&Message::Chat {
                from: 0,
                text: "encore".to_string(),
            }),
        );
    }
    hostile.pump(1_000);
    let received = hostile.client.drain_chat().len();
    assert!((35..=42).contains(&received), "{received}");
    assert!(!hostile.refused());
}
