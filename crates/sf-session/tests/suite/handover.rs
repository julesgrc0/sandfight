use crate::support::{RawPeer, Rig};
use sf_game::mapgen::generate_scene;
use sf_game::{
    Buttons, Caves, Climate, Command, Game, GameEvent, GameSettings, Lakes, LavaPools, MapOptions,
    MapSize, Phase, Relief, Structures, TerrainMode, TickInput, Vegetation, WeaponKind,
};
use sf_net::LinkProfile;
use sf_session::{Beat, CHECKSUM_INTERVAL, ClientPhase, HostPhase, Message, Report, Run};

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 2,
        build_seconds: 15,
        turn_seconds: 5,
        ..GameSettings::default()
    }
}

const WAIT_LIMIT: u32 = 3000;

fn wait_for_client_turn(rig: &mut Rig) {
    for _ in 0..WAIT_LIMIT {
        if rig.controller() == Some(1) && rig.game_of(1).phase() == Phase::Action {
            return;
        }
        rig.tick();
    }
    panic!("the client never played");
}

#[test]
fn the_active_player_sees_a_command_at_once() {
    let mut rig = Rig::new(settings());
    rig.network.set_latency(150, 0);
    rig.start_match(2);
    wait_for_client_turn(&mut rig);
    rig.give(
        1,
        TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SelectWeapon(WeaponKind::Dynamite)],
        },
    );
    rig.tick();
    assert_eq!(rig.game_of(1).selected_weapon(), WeaponKind::Dynamite);
    assert_ne!(rig.game_of(0).selected_weapon(), WeaponKind::Dynamite);
    rig.tick_n(60);
    assert_eq!(rig.game_of(0).selected_weapon(), WeaponKind::Dynamite);
}

fn raw_room() -> (Rig, RawPeer) {
    let settings = settings();
    let mut rig = Rig::new(settings.clone());
    let raw = rig.start_match_with_raw(0, &settings);
    (rig, raw)
}

fn writing_tick(rig: &mut Rig, raw: &mut RawPeer) {
    raw.collect();
    if raw.leads(1) {
        raw.write(Beat::Step(TickInput::default()));
    } else {
        raw.follow();
    }
    rig.tick();
}

fn following_tick(rig: &mut Rig, raw: &mut RawPeer) {
    raw.collect();
    raw.follow();
    rig.tick();
}

fn host_tick(rig: &Rig) -> u64 {
    rig.host.game().unwrap().tick()
}

fn until_taken_over(rig: &mut Rig, raw: &mut RawPeer, step: fn(&mut Rig, &mut RawPeer)) {
    for _ in 0..WAIT_LIMIT {
        if rig.host.takeovers() == 1 {
            return;
        }
        step(rig, raw);
    }
    panic!("the host never took the pen back");
}

#[test]
fn a_writer_that_keeps_the_pen_after_its_turn_loses_it() {
    let (mut rig, mut raw) = raw_room();
    until_taken_over(&mut rig, &mut raw, writing_tick);
    let start = host_tick(&rig);
    for _ in 0..600 {
        writing_tick(&mut rig, &mut raw);
    }
    assert_eq!(rig.host.takeovers(), 1);
    let advanced = host_tick(&rig) - start;
    assert!(advanced >= 500, "{advanced}");
}

#[test]
fn a_reachable_writer_that_stops_loses_the_pen() {
    let (mut rig, mut raw) = raw_room();
    until_taken_over(&mut rig, &mut raw, following_tick);
    let start = host_tick(&rig);
    for _ in 0..300 {
        following_tick(&mut rig, &mut raw);
    }
    let advanced = host_tick(&rig) - start;
    assert!(advanced >= 250, "{advanced}");
}

fn slow_tick(rig: &mut Rig, raw: &mut RawPeer) {
    if rig.now % 1_600 == 100 {
        writing_tick(rig, raw);
    } else {
        following_tick(rig, raw);
    }
}

#[test]
fn a_writer_that_dawdles_loses_the_pen() {
    let (mut rig, mut raw) = raw_room();
    until_taken_over(&mut rig, &mut raw, slow_tick);
}

#[test]
fn a_slightly_slow_writer_keeps_the_pen() {
    let (mut rig, mut raw) = raw_room();
    let mut actor = None;
    let mut action_ticks = 0u32;
    for tick in 0..2_000u32 {
        if tick % 4 == 3 {
            following_tick(&mut rig, &mut raw);
        } else {
            writing_tick(&mut rig, &mut raw);
        }
        let game = rig.host.game().unwrap();
        if game.phase() == Phase::Action {
            assert_eq!(rig.host.takeovers(), 0, "tick {tick}");
            actor = game.active_player();
            action_ticks += 1;
        } else if actor == Some(1) {
            break;
        }
    }
    assert!(action_ticks >= 600, "{action_ticks}");
}

#[test]
fn repairs_are_spaced_out() {
    let (mut rig, mut raw) = raw_room();
    for _ in 0..600 {
        raw.collect();
        raw.report(&[Beat::Forfeit(9)]);
        rig.tick();
    }
    let repairs = rig.host.repairs();
    assert!((2..=11).contains(&repairs), "{repairs}");
}

#[test]
fn a_host_that_slept_leaves_the_pen_to_a_reachable_writer() {
    let mut rig = Rig::new(settings());
    rig.start_match(1);
    wait_for_client_turn(&mut rig);
    rig.now += 5_000;
    let now = rig.now;
    rig.host.update(now);
    for _ in 0..30 {
        rig.host.tick();
    }
    rig.tick_n(120);
    assert_eq!(rig.host.takeovers(), 0);
    rig.pump(500);
    let (host, client) = (rig.game_of(0), rig.game_of(1));
    assert_eq!(client.tick(), host.tick());
    assert_eq!(client.checksum(), host.checksum());
}

#[test]
fn passing_the_pen_does_not_renew_the_patience_of_the_host() {
    let (mut rig, mut raw) = raw_room();
    let mut held = 0u32;
    let mut turn = 0u32;
    for _ in 0..10_000 {
        raw.collect();
        if raw.leads(1) {
            held += 1;
            if held >= 800 {
                raw.write(Beat::Lead(0));
            } else if held % 100 == 1 {
                raw.write(Beat::Step(TickInput::default()));
            } else {
                raw.follow();
            }
        } else {
            held = 0;
            raw.follow();
        }
        rig.tick();
        if rig.host.game().unwrap().active_player() == Some(1) {
            turn += 1;
        } else if turn > 0 {
            break;
        }
    }
    assert!((1..=2_000).contains(&turn), "{turn}");
}

#[test]
fn a_worn_out_writer_gets_the_pen_back_at_its_next_turn() {
    let settings = GameSettings {
        turn_seconds: 30,
        ..settings()
    };
    let mut rig = Rig::new(settings.clone());
    let mut raw = rig.start_match_with_raw(0, &settings);
    for _ in 0..WAIT_LIMIT {
        if rig.host.game().unwrap().active_player() == Some(1) {
            break;
        }
        slow_tick(&mut rig, &mut raw);
    }
    until_taken_over(&mut rig, &mut raw, slow_tick);
    for _ in 0..WAIT_LIMIT {
        if !raw.leads(1) {
            break;
        }
        following_tick(&mut rig, &mut raw);
    }
    for _ in 0..WAIT_LIMIT {
        if rig.host.game().unwrap().active_player() != Some(1) {
            break;
        }
        following_tick(&mut rig, &mut raw);
        raw.collect();
        assert!(!raw.leads(1), "tick {}", host_tick(&rig));
    }
    assert_ne!(rig.host.game().unwrap().active_player(), Some(1));
    assert_eq!(rig.host.takeovers(), 1);
    for _ in 0..WAIT_LIMIT {
        if raw.leads(1) {
            return;
        }
        following_tick(&mut rig, &mut raw);
    }
    panic!("the host never gave the pen back");
}

#[test]
fn a_checksum_counts_only_when_everything_played_arrived() {
    const CARRIED: u8 = 100;
    let (mut rig, mut raw) = raw_room();
    for _ in 0..WAIT_LIMIT {
        if raw.leads(1) {
            break;
        }
        following_tick(&mut rig, &mut raw);
    }
    assert!(raw.leads(1), "the raw player never led");
    following_tick(&mut rig, &mut raw);
    let first = raw.end();
    let tick = host_tick(&rig);
    let claimed = first + tick.next_multiple_of(CHECKSUM_INTERVAL) - tick + 1;
    let runs = vec![Run {
        count: CARRIED,
        beat: Beat::Step(TickInput::default()),
    }];
    let seals = raw.seals_for(first, &runs);
    let carried = first + u64::from(CARRIED);
    let repairs = rig.host.repairs();
    let lie = raw.vote(claimed, 0);
    raw.cast(vec![lie]);
    rig.tick_n(10);
    raw.send_fast(&Message::Report(Report {
        epoch: 0,
        first,
        played: carried,
        runs,
        votes: Vec::new(),
        seals,
    }));
    rig.tick_n(80);
    assert!(
        host_tick(&rig) > tick + claimed - first,
        "{}",
        host_tick(&rig)
    );
    assert_eq!(rig.host.desynced_peers(), 0);
    assert_eq!(rig.host.repairs(), repairs);
    raw.cast(vec![raw.vote(claimed, 1)]);
    rig.tick_n(10);
    assert_eq!(rig.host.desynced_peers(), 1);
    assert_eq!(rig.host.repairs(), repairs + 1);
}

#[test]
fn a_cut_writer_comes_back_and_agrees() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    wait_for_client_turn(&mut rig);
    rig.network.set_link(1, LinkProfile::default().cut());
    let client_start = rig.game_of(1).tick();
    let host_start = host_tick(&rig);
    rig.tick_n(200);
    let written = rig.game_of(1).tick() - client_start;
    assert!(written <= 130, "{written}");
    assert_eq!(rig.clients[0].waiting_for(), Some(0));
    assert_eq!(rig.host.takeovers(), 1);
    assert!(host_tick(&rig) > host_start);
    rig.network.set_link(1, LinkProfile::default());
    rig.tick_n(300);
    rig.pump(2000);
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
    assert!(rig.clients[0].take_resynced());
    assert_eq!(rig.host.desynced_peers(), 0);
}

fn ends_the_match(game: &Game) -> bool {
    if game.phase() != Phase::RoundOver {
        return false;
    }
    let mut ahead = Game::load(&game.save()).expect("saved game");
    while ahead.phase() == Phase::RoundOver {
        ahead.step(&TickInput::default());
    }
    ahead.phase() == Phase::MatchOver
}

#[test]
fn the_end_reaches_a_player_cut_off_during_the_last_seconds() {
    let settings = GameSettings {
        units_per_player: 1,
        rounds_to_win: 1,
        sudden_death_turn: Some(6),
        turn_seconds: GameSettings::default().turn_seconds,
        ..settings()
    };
    let mut rig = Rig::new(settings);
    rig.start_match(2);
    let mut last_controller = None;
    let mut action_ticks = 0u32;
    let mut cut = false;
    for _ in 0..200_000 {
        if *rig.host.phase() == HostPhase::Over {
            break;
        }
        let controller = rig.controller();
        if let Some(peer) = controller {
            let acting = rig.game_of(peer).phase() == Phase::Action;
            action_ticks = if acting && controller == last_controller {
                action_ticks + 1
            } else {
                0
            };
            let commands = if action_ticks == 60 {
                vec![Command::SkipTurn]
            } else {
                Vec::new()
            };
            rig.give(
                peer,
                TickInput {
                    buttons: Buttons::empty(),
                    commands,
                },
            );
        }
        last_controller = controller;
        rig.tick();
        let game = rig.host.game().unwrap();
        if !cut && ends_the_match(game) {
            rig.network.set_link(1, LinkProfile::default().cut());
            cut = true;
        }
    }
    assert!(cut);
    assert_eq!(*rig.host.phase(), HostPhase::Over);
    rig.network.set_link(1, LinkProfile::default());
    rig.pump(5000);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Over);
    let host = rig.host.game().unwrap();
    let client = rig.clients[0].game().unwrap();
    assert_eq!(client.tick(), host.tick());
    assert_eq!(client.checksum(), host.checksum());
}

fn give_and_tick(rig: &mut Rig, buttons: Buttons, commands: Vec<Command>) {
    rig.give(1, TickInput { buttons, commands });
    rig.tick_n(2);
}

fn deadly_settings(rounds_to_win: u8) -> GameSettings {
    GameSettings {
        terrain: TerrainMode::Generated,
        units_per_player: 1,
        unit_hp: 10,
        ammo: [-1; WeaponKind::COUNT],
        rounds_to_win,
        ..settings()
    }
}

fn cut_after_a_deadly_shot(settings: GameSettings) -> Rig {
    let mut rig = Rig::new(settings);
    rig.start_match(1);
    wait_for_client_turn(&mut rig);
    let game = rig.game_of(1);
    let own = game.units()[usize::from(game.active_unit().unwrap())].center();
    give_and_tick(
        &mut rig,
        Buttons::empty(),
        vec![
            Command::SelectWeapon(WeaponKind::AtomicBomb),
            Command::SetTarget(own),
        ],
    );
    give_and_tick(&mut rig, Buttons::FIRE, Vec::new());
    give_and_tick(&mut rig, Buttons::empty(), Vec::new());
    rig.tick_n(20);
    rig.network.set_link(1, LinkProfile::default().cut());
    rig
}

#[test]
fn a_cut_writer_comes_back_in_the_next_round() {
    let mut rig = cut_after_a_deadly_shot(deadly_settings(GameSettings::default().rounds_to_win));
    repair_across_rounds(&mut rig);
}

#[test]
fn a_repair_on_a_map_with_chosen_options_matches_the_host() {
    let chosen = GameSettings {
        map: MapOptions {
            climate: Climate::Desert,
            relief: Relief::Steep,
            caves: Caves::None,
            structures: Structures::Many,
            lakes: Lakes::Many,
            lava: LavaPools::None,
            vegetation: Vegetation::None,
            ..MapOptions::default()
        },
        ..deadly_settings(GameSettings::default().rounds_to_win)
    };
    let unchosen = GameSettings {
        map: MapOptions::default(),
        ..chosen.clone()
    };
    let mut rig = cut_after_a_deadly_shot(chosen);
    let seed = rig.game_of(0).world().seed();
    assert_ne!(
        rig.game_of(0).world().checksum(),
        generate_scene(&unchosen, 2, seed).0.checksum()
    );
    repair_across_rounds(&mut rig);
    assert_eq!(rig.game_of(1).save(), rig.game_of(0).save());
}

fn repair_across_rounds(rig: &mut Rig) {
    for _ in 0..900 {
        if rig.game_of(0).round() == 2 {
            break;
        }
        rig.tick();
    }
    assert_eq!(rig.game_of(0).round(), 2);
    assert_eq!(rig.game_of(1).round(), 1);
    let sent = rig.network.traffic().wire_bytes;
    rig.network.set_link(1, LinkProfile::default());
    rig.tick_n(60);
    rig.pump(2000);
    let sent = rig.network.traffic().wire_bytes - sent;
    assert!(sent < 20_000, "{sent} bytes");
    assert_eq!(rig.host.repairs(), 1);
    assert_eq!(rig.host.desynced_peers(), 0);
    let (host, client) = (rig.game_of(0), rig.game_of(1));
    assert_eq!(client.tick(), host.tick());
    assert_eq!(client.checksum(), host.checksum());
}

#[test]
fn a_repair_after_the_end_carries_the_winner_without_events() {
    let mut rig = cut_after_a_deadly_shot(deadly_settings(1));
    for _ in 0..900 {
        if *rig.host.phase() == HostPhase::Over {
            break;
        }
        rig.tick();
    }
    assert_eq!(*rig.host.phase(), HostPhase::Over);
    rig.clients[0].drain_game_events();
    rig.network.set_link(1, LinkProfile::default());
    rig.pump(2000);
    rig.tick();
    assert!(rig.clients[0].take_resynced());
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Over);
    let client = rig.game_of(1);
    assert_eq!(client.phase(), Phase::MatchOver);
    let winner = rig.game_of(0).winner();
    assert_ne!(winner, None);
    assert_eq!(client.winner(), winner);
    let events = rig.clients[0].drain_game_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::MatchOver { .. }))
    );
}
