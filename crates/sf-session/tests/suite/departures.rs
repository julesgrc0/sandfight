use crate::support::{RawPeer, Rig};
use proptest::prelude::*;
use sf_core::IVec2;
use sf_game::{Buttons, Command, GameSettings, MapSize, Phase, TickInput, WeaponKind, zone_rect};
use sf_session::{Beat, CHECKSUM_INTERVAL, ClientPhase, HostPhase, Message, Report, Run, encode};
use sf_sim::Material;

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
const DETECTION_LIMIT: u32 = 20 * CHECKSUM_INTERVAL as u32;

fn short_rounds() -> GameSettings {
    GameSettings {
        sudden_death_turn: Some(1),
        ..settings(3)
    }
}

#[derive(Default)]
struct Turns {
    last_controller: Option<usize>,
    action_ticks: u32,
}

impl Turns {
    fn tick(&mut self, rig: &mut Rig, raw: Option<&mut RawPeer>) {
        let controller = rig.controller();
        if let Some(peer) = controller {
            if rig.game_of(peer).phase() == Phase::Action && controller == self.last_controller {
                self.action_ticks += 1;
            } else {
                self.action_ticks = 0;
            }
            rig.give(
                peer,
                TickInput {
                    buttons: Buttons::empty(),
                    commands: if self.action_ticks == 60 {
                        vec![Command::SkipTurn]
                    } else {
                        Vec::new()
                    },
                },
            );
        } else {
            self.action_ticks = 0;
        }
        self.last_controller = controller;
        if let Some(raw) = raw {
            raw.collect();
            raw.acknowledge();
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
    let settings = GameSettings {
        turn_seconds: 5,
        ..short_rounds()
    };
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
    }
    assert!(second_round_turn(rig.host.game().unwrap()));
    for _ in 0..120 {
        turns.tick(&mut rig, Some(&mut raw));
    }
    raw.collect();
    let sent = raw
        .journal
        .values()
        .filter(|beat| matches!(beat, Beat::Forfeit(1)))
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
        if survivor.round() == 2 {
            rig.clients[1].corrupt_for_test();
            corrupted = true;
            break;
        }
    }
    assert!(corrupted);
    let phase = rig.host.game().unwrap().phase();
    assert!(matches!(phase, Phase::Settle | Phase::Drop), "{phase:?}");
    for _ in 0..DETECTION_LIMIT {
        if rig.host.desynced_peers() > 0 {
            break;
        }
        turns.tick(&mut rig, None);
    }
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

const DATAGRAM_ROOM: usize = 1_163;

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
            raw.send_fast_bytes(&bytes[..bytes.len().min(DATAGRAM_ROOM)]);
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

fn any_command() -> impl Strategy<Value = Command> {
    prop_oneof![
        prop::sample::select(vec![
            WeaponKind::Dynamite,
            WeaponKind::TimePill,
            WeaponKind::AtomicBomb,
            WeaponKind::Grapple,
            WeaponKind::Drill,
        ])
        .prop_map(Command::SelectWeapon),
        any::<u8>().prop_map(Command::SetFuse),
        (any::<i32>(), any::<i32>()).prop_map(|(x, y)| Command::SetTarget(IVec2 { x, y })),
        Just(Command::SkipTurn),
    ]
}

fn any_beat() -> impl Strategy<Value = Beat> {
    prop_oneof![
        (any::<u16>(), prop::collection::vec(any_command(), 0..=40)).prop_map(
            |(buttons, commands)| {
                Beat::Step(TickInput {
                    buttons: Buttons::from_bits_truncate(buttons),
                    commands,
                })
            }
        ),
        any::<u8>().prop_map(Beat::Forfeit),
        any::<u8>().prop_map(Beat::Lead),
    ]
}

fn any_position() -> impl Strategy<Value = u64> {
    prop_oneof![0..=2000u64, any::<u64>(), Just(u64::MAX)]
}

fn any_report() -> impl Strategy<Value = (Report, Option<(u64, u64)>)> {
    let epoch = prop_oneof![0..=3u32, any::<u32>()];
    let runs = prop::collection::vec(
        (any::<u8>(), any_beat()).prop_map(|(count, beat)| Run { count, beat }),
        0..=20,
    );
    let check = prop::option::of((any::<u64>(), any::<u64>()));
    (epoch, any_position(), any_position(), runs, check).prop_map(
        |(epoch, first, played, runs, check)| {
            let report = Report {
                epoch,
                first,
                played,
                runs,
                votes: Vec::new(),
                seals: Vec::new(),
            };
            (report, check)
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(6))]

    #[test]
    fn random_reports_never_break_the_host(
        reports in prop::collection::vec(any_report(), 64)
    ) {
        let settings = settings(3);
        let mut rig = Rig::new(settings.clone());
        let mut raw = rig.start_match_with_raw(1, &settings);
        for (mut report, claim) in reports {
            report.votes = claim
                .into_iter()
                .map(|(at, checksum)| raw.vote(at, checksum))
                .collect();
            while encode(&Message::Report(report.clone())).len() > DATAGRAM_ROOM {
                report.runs.pop();
            }
            raw.send_fast(&Message::Report(report));
            rig.tick();
        }
        rig.tick_n(300);
        rig.pump(500);
        prop_assert_eq!(rig.clients[0].phase(), &ClientPhase::Playing);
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
    let mut turns = Turns::default();
    let mut ticks = 0u32;
    while *rig.host.phase() == HostPhase::Playing && ticks < 200_000 {
        turns.tick(&mut rig, None);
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
