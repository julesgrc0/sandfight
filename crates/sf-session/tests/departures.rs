mod support;

use proptest::prelude::*;
use sf_core::IVec2;
use sf_game::{Buttons, Command, GameSettings, MapSize, Phase, TickInput, zone_rect};
use sf_session::{ClientPhase, HostPhase, Message};
use sf_sim::Material;
use support::Rig;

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
