mod support;

use proptest::prelude::*;
use sf_core::IVec2;
use sf_game::{Buttons, Command, GameSettings, MapSize, Phase, TickInput, zone_rect};
use sf_session::{CHECKSUM_INTERVAL, ClientPhase, HostPhase, Message};
use sf_sim::Material;
use support::{RawPeer, Rig};

fn settings(max_players: u8) -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players,
        units_per_player: 2,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

fn wait_for_action_of(rig: &mut Rig, player: u8) {
    for _ in 0..20_000 {
        let game = rig.host.game().unwrap();
        if game.phase() == Phase::Action && game.active_player() == Some(player) {
            return;
        }
        rig.tick();
    }
    panic!("le joueur {player} n'a jamais joué");
}

fn alive_units(game: &sf_game::Game, player: u8) -> usize {
    game.units()
        .iter()
        .filter(|unit| unit.player == player && unit.alive)
        .count()
}

#[test]
fn client_leaving_forfeits() {
    let mut rig = Rig::new(settings(3));
    rig.start_match(2);
    wait_for_action_of(&mut rig, 1);
    rig.network.sever(1);
    rig.tick_n(300);
    rig.pump(500);
    let host = rig.host.game().unwrap();
    let survivor = rig.clients[1].game().unwrap();
    assert_eq!(alive_units(host, 1), 0);
    assert_eq!(alive_units(survivor, 1), 0);
    assert!(alive_units(host, 0) > 0);
    assert_ne!(host.active_player(), Some(1));
    assert_eq!(survivor.tick(), host.tick());
    assert_eq!(survivor.checksum(), host.checksum());
}

const ROUND_LIMIT: u32 = 100_000;

fn short_rounds() -> GameSettings {
    GameSettings {
        sudden_death_turn: Some(1),
        ..settings(3)
    }
}

#[derive(Default)]
struct Turns {
    last_active: Option<u8>,
    action_ticks: u32,
}

impl Turns {
    fn tick(&mut self, rig: &mut Rig, raw: Option<&mut RawPeer>) {
        let game = rig.host.game().unwrap();
        let active = game.active_player();
        if game.phase() == Phase::Action && active == self.last_active {
            self.action_ticks += 1;
        } else {
            self.action_ticks = 0;
        }
        self.last_active = active;
        let input = TickInput {
            buttons: Buttons::empty(),
            commands: if self.action_ticks == 60 {
                vec![Command::SkipTurn]
            } else {
                Vec::new()
            },
        };
        match (active, raw) {
            (Some(0), _) => rig.host.set_local_input(input),
            (Some(2), Some(raw)) => raw.send(&Message::Input { tick: 0, input }),
            (Some(player), _) => {
                if let Some(client) = rig.clients.get_mut(usize::from(player) - 1) {
                    client.set_local_input(input);
                }
            }
            (None, _) => {}
        }
        rig.tick();
    }
}

fn second_round_turn(game: &sf_game::Game) -> bool {
    game.round() == 2 && game.phase() == Phase::Action
}

fn without_player_one() -> Rig {
    let mut rig = Rig::new(short_rounds());
    rig.start_match(2);
    wait_for_action_of(&mut rig, 1);
    rig.network.sever(1);
    rig.tick_n(5);
    rig
}

fn reach_second_round(rig: &mut Rig, turns: &mut Turns) {
    for _ in 0..ROUND_LIMIT {
        if second_round_turn(rig.host.game().unwrap()) {
            return;
        }
        turns.tick(rig, None);
    }
    panic!("la manche 2 n'a jamais commencé");
}

fn assert_survivor_matches(rig: &mut Rig) {
    rig.pump(500);
    let host = rig.host.game().unwrap();
    let survivor = rig.clients[1].game().unwrap();
    assert_eq!(survivor.tick(), host.tick());
    assert_eq!(survivor.checksum(), host.checksum());
    assert_eq!(alive_units(host, 1), 0);
    assert_eq!(alive_units(survivor, 1), 0);
}

#[test]
fn a_departed_player_stays_out_of_the_next_round() {
    let mut rig = without_player_one();
    let mut turns = Turns::default();
    reach_second_round(&mut rig, &mut turns);
    assert_eq!(alive_units(rig.host.game().unwrap(), 1), 0);
    assert_survivor_matches(&mut rig);
    for _ in 0..ROUND_LIMIT {
        if *rig.host.phase() != HostPhase::Playing {
            break;
        }
        assert_ne!(rig.host.game().unwrap().active_player(), Some(1));
        turns.tick(&mut rig, None);
    }
    assert_eq!(*rig.host.phase(), HostPhase::Over);
    assert_eq!(rig.host.game().unwrap().phase(), Phase::MatchOver);
    assert_eq!(rig.host.desynced_peers(), 0);
    assert_survivor_matches(&mut rig);
    assert_eq!(*rig.clients[1].phase(), ClientPhase::Over);
}

#[test]
fn a_departure_is_sent_once_per_round() {
    let settings = short_rounds();
    let mut rig = Rig::new(settings.clone());
    let mut raw = rig.start_match_with_raw(1, &settings);
    wait_for_action_of(&mut rig, 1);
    raw.collect();
    raw.inbox.clear();
    rig.network.sever(1);
    let mut turns = Turns::default();
    for _ in 0..ROUND_LIMIT {
        if second_round_turn(rig.host.game().unwrap()) {
            break;
        }
        turns.tick(&mut rig, Some(&mut raw));
        raw.collect();
    }
    assert!(second_round_turn(rig.host.game().unwrap()));
    rig.tick_n(120);
    raw.collect();
    let sent = raw
        .inbox
        .iter()
        .filter(|message| matches!(message, Message::Forfeit { player: 1, .. }))
        .count();
    assert_eq!(sent, 2);
}

#[test]
fn a_survivor_resynchronised_as_round_two_starts_stays_identical() {
    let mut rig = without_player_one();
    rig.network.set_latency(30, 0);
    let mut turns = Turns::default();
    let mut corrupted = false;
    for _ in 0..ROUND_LIMIT {
        turns.tick(&mut rig, None);
        let survivor = rig.clients[1].game().unwrap();
        if survivor.round() == 2 && alive_units(survivor, 1) > 0 {
            rig.clients[1].corrupt_for_test();
            corrupted = true;
            break;
        }
    }
    assert!(corrupted);
    assert_eq!(rig.host.game().unwrap().phase(), Phase::Drop);
    for _ in 0..2 * CHECKSUM_INTERVAL {
        turns.tick(&mut rig, None);
    }
    assert_eq!(rig.host.desynced_peers(), 1);
    assert_survivor_matches(&mut rig);
    reach_second_round(&mut rig, &mut turns);
    assert_survivor_matches(&mut rig);
}

#[test]
fn the_match_ends_when_the_second_client_leaves_in_round_two() {
    let mut rig = without_player_one();
    reach_second_round(&mut rig, &mut Turns::default());
    rig.network.sever(2);
    rig.pump(500);
    rig.tick();
    assert_eq!(*rig.host.phase(), HostPhase::Over);
}

#[test]
fn host_leaving_ends_match() {
    let mut rig = Rig::new(settings(3));
    rig.start_match(2);
    rig.tick_n(30);
    rig.network.sever(1);
    rig.network.sever(2);
    rig.pump(500);
    for client in &rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Over);
    }
}

#[test]
fn host_leave_disconnects_every_client() {
    let mut rig = Rig::new(settings(3));
    rig.start_match(2);
    rig.tick_n(30);
    rig.host.leave();
    rig.pump(500);
    assert_eq!(*rig.host.phase(), HostPhase::Over);
    for client in &rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Over);
    }
}

#[test]
fn leaving_during_build_drops_the_zone() {
    let settings = settings(3);
    let mut rig = Rig::new(settings.clone());
    for index in 0..2 {
        rig.add_client(&format!("Joueur{index}"));
        rig.pump(300);
    }
    rig.begin_build();
    let zone = |index: usize| {
        let (width, height) = settings.map_size.dimensions();
        zone_rect(width, height, 3, index)
    };
    for client in rig.clients.iter_mut().take(1) {
        let canvas = client.canvas_mut().unwrap();
        let area = canvas.zone();
        canvas.stroke(
            IVec2 {
                x: area.min_x + 10,
                y: area.max_y - 4,
            },
            IVec2 {
                x: area.min_x + 40,
                y: area.max_y - 4,
            },
            3,
            Material::Dirt,
        );
        client.submit_zone();
    }
    rig.pump(300);
    rig.network.sever(1);
    rig.pump(300);
    rig.host.submit_zone();
    rig.clients[1].submit_zone();
    rig.pump(1000);
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    while rig.host.game().unwrap().units().is_empty() {
        rig.tick();
    }
    rig.tick_n(5);
    rig.pump(300);
    let host = rig.host.game().unwrap();
    assert!(host.units().iter().any(|unit| unit.player == 1));
    assert_eq!(alive_units(host, 0), 2);
    assert_eq!(alive_units(host, 2), 2);
    assert_eq!(
        host.world()
            .count_in_rect(zone(1), |found| found == Material::Dirt),
        0
    );
    assert_eq!(alive_units(host, 1), 0);
    let remaining = rig.clients[1].game().unwrap();
    assert_eq!(alive_units(remaining, 1), 0);
    assert_eq!(remaining.checksum(), host.checksum());
}

#[test]
fn chat_sender_is_overwritten() {
    let settings = settings(3);
    let mut rig = Rig::new(settings.clone());
    let mut talker = rig.join_raw();
    let mut listener = rig.join_raw();
    rig.begin_build();
    rig.host.submit_zone();
    for (index, raw) in [(1, &mut talker), (2, &mut listener)] {
        let canvas = sf_game::BuildCanvas::new(&settings, 3, index, 5);
        raw.send(&Message::ZoneSubmit(canvas.submit()));
    }
    rig.pump(1000);
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    talker.send(&Message::Chat {
        from: 0,
        text: "salut".to_string(),
    });
    rig.pump(300);
    listener.collect();
    assert!(listener.inbox.contains(&Message::Chat {
        from: 1,
        text: "salut".to_string(),
    }));
}

fn random_strings() -> impl Strategy<Value = Vec<Vec<u8>>> {
    prop::collection::vec(prop::collection::vec(any::<u8>(), 0..2000), 64)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]

    #[test]
    fn random_bytes_never_break_the_host(strings in random_strings()) {
        let settings = settings(3);
        let mut rig = Rig::new(settings.clone());
        let mut raw = rig.start_match_with_raw(1, &settings);
        for bytes in &strings {
            raw.send_bytes(bytes);
            rig.tick();
        }
        rig.tick_n(300);
        rig.pump(500);
        let host = rig.host.game().unwrap();
        let client = rig.clients[0].game().unwrap();
        prop_assert_eq!(client.tick(), host.tick());
        prop_assert_eq!(client.checksum(), host.checksum());
    }
}

#[test]
fn endurance_match_terminates() {
    let settings = GameSettings {
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 1,
        rounds_to_win: 1,
        sudden_death_turn: Some(6),
        build_seconds: 15,
        ..GameSettings::default()
    };
    let mut rig = Rig::new(settings);
    rig.start_match(3);
    let mut last_active = None;
    let mut action_ticks = 0u32;
    let mut ticks = 0u32;
    while *rig.host.phase() == HostPhase::Playing && ticks < 200_000 {
        let game = rig.host.game().unwrap();
        let active = game.active_player();
        if game.phase() == Phase::Action && active == last_active {
            action_ticks += 1;
        } else {
            action_ticks = 0;
        }
        last_active = active;
        let commands = if action_ticks == 60 {
            vec![Command::SkipTurn]
        } else {
            Vec::new()
        };
        let input = TickInput {
            buttons: Buttons::empty(),
            commands,
        };
        match active {
            Some(0) => rig.host.set_local_input(input),
            Some(player) => rig.clients[usize::from(player) - 1].set_local_input(input),
            None => {}
        }
        rig.tick();
        ticks += 1;
    }
    assert_eq!(*rig.host.phase(), HostPhase::Over);
    rig.pump(1000);
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Over);
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
}
