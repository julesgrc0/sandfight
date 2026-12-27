use sf_game::{Buttons, Command, GameSettings, MapSize, TerrainMode, TickInput};
use sf_net::{Card, Finder, MemoryRadio, MemoryRadios, NEARBY_VERSION, NearbyTransport, Radio};
use sf_session::{ClientPhase, ClientSession, HostPhase, HostSession};
use std::collections::HashMap;

const STEP_MS: u64 = 16;
const MATCH_TICKS: u64 = 600;

type Peer = NearbyTransport<MemoryRadio>;

struct Room {
    radios: MemoryRadios,
    host: HostSession<Peer>,
    clients: Vec<ClientSession<Peer>>,
    now: u64,
    checksums: HashMap<u64, u64>,
    compared: u32,
}

fn found(radios: &MemoryRadios, name: &str, ms: u64) -> (Vec<String>, MemoryRadio) {
    let mut finder = Finder::new(radios.radio(name));
    for _ in 0..ms / STEP_MS {
        radios.advance(STEP_MS as u32);
        finder.poll();
    }
    let places = finder
        .places()
        .iter()
        .map(|place| place.id.clone())
        .collect();
    (places, finder.into_radio())
}

impl Room {
    fn new() -> Room {
        let radios = MemoryRadios::new(17);
        radios.set_loss(5);
        radios.set_latency(40, 0);
        let card = Card {
            version: NEARBY_VERSION,
            name: "Hôte".to_string(),
        };
        let settings = GameSettings {
            map_size: MapSize::Small,
            terrain: TerrainMode::Generated,
            max_players: 4,
            units_per_player: 2,
            ..GameSettings::default()
        };
        let transport = NearbyTransport::host(radios.radio("hôte"), &card);
        Room {
            host: HostSession::new(transport, settings, "Hôte", 4242),
            radios,
            clients: Vec::new(),
            now: 0,
            checksums: HashMap::new(),
            compared: 0,
        }
    }

    fn join(&mut self, number: usize) {
        let (places, radio) = found(&self.radios, &format!("invité{number}"), 2000);
        assert_eq!(places, ["hôte"]);
        assert!(radio.now_ms() > 0);
        let transport = NearbyTransport::join(radio, &places[0]);
        self.clients
            .push(ClientSession::new(transport, &format!("Joueur{number}")));
        self.run(3000);
        assert_eq!(*self.clients[number - 1].phase(), ClientPhase::Lobby);
    }

    fn step(&mut self) {
        self.now += STEP_MS;
        self.radios.advance(STEP_MS as u32);
        self.host.update(self.now);
        self.host.tick();
        for client in &mut self.clients {
            client.update(self.now);
            client.tick();
        }
        self.compare();
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms.div_ceil(STEP_MS) {
            self.step();
        }
    }

    fn compare(&mut self) {
        let games = std::iter::once(self.host.game())
            .chain(self.clients.iter().map(ClientSession::game))
            .flatten();
        for game in games.filter(|game| game.tick().is_multiple_of(30)) {
            let checksum = *self
                .checksums
                .entry(game.tick())
                .or_insert_with(|| game.checksum());
            assert_eq!(game.checksum(), checksum, "tick {}", game.tick());
            self.compared += 1;
        }
    }

    fn play_until(&mut self, tick: u64) {
        for turn in 0..40_000u32 {
            let input = TickInput {
                buttons: Buttons::empty(),
                commands: if turn % 90 == 0 {
                    vec![Command::SkipTurn]
                } else {
                    Vec::new()
                },
            };
            if self.host.controls() {
                self.host.set_local_input(input.clone());
            }
            for client in &mut self.clients {
                if client.controls() {
                    client.set_local_input(input.clone());
                }
            }
            self.step();
            if self.host.game().is_some_and(|game| game.tick() >= tick) {
                return;
            }
        }
        panic!("le tick {tick} n'est jamais atteint");
    }
}

fn alive_units(game: &sf_game::Game, player: u8) -> usize {
    game.units()
        .iter()
        .filter(|unit| unit.player == player && unit.alive)
        .count()
}

#[test]
fn a_host_and_three_guests_play_over_nearby_radios() {
    let mut room = Room::new();
    for number in 1..=3 {
        room.join(number);
    }
    assert_eq!(room.host.players().len(), 4);
    room.host.start_build(room.now);
    assert_eq!(*room.host.phase(), HostPhase::Playing);
    let (places, _) = found(&room.radios, "curieux", 3000);
    assert!(places.is_empty(), "{places:?}");
    room.run(1000);
    room.play_until(MATCH_TICKS);
    room.run(2000);
    for client in &room.clients {
        assert_eq!(*client.phase(), ClientPhase::Playing);
        assert!(client.game().unwrap().tick() >= MATCH_TICKS);
    }
    assert!(room.compared > 40);

    let gone = room.clients[2].index().unwrap();
    assert!(alive_units(room.host.game().unwrap(), gone) > 0);
    room.radios.cut(3);
    let target = room.host.game().unwrap().tick() + 900;
    room.play_until(target);
    assert_eq!(alive_units(room.host.game().unwrap(), gone), 0);
    assert_eq!(alive_units(room.clients[0].game().unwrap(), gone), 0);
    assert_eq!(*room.clients[2].phase(), ClientPhase::Over);
}
