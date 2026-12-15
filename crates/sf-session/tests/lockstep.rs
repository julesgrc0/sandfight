mod support;

use sf_game::{Buttons, Command, GameSettings, MapSize, Phase, TickInput};
use sf_session::{CHECKSUM_INTERVAL, MAX_CATCH_UP_TICKS, Message};
use std::collections::HashMap;
use support::Rig;

const SAMPLE_INTERVAL: u64 = 30;

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players: 4,
        units_per_player: 2,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

fn scripted(tick: u32) -> TickInput {
    let mut buttons = Buttons::empty();
    match (tick / 20) % 5 {
        0 => buttons |= Buttons::RIGHT,
        1 => buttons |= Buttons::LEFT | Buttons::JUMP,
        2 => buttons |= Buttons::UP,
        3 => buttons |= Buttons::FIRE,
        _ => {}
    }
    let commands = if tick.is_multiple_of(97) {
        vec![Command::SetFuse(3)]
    } else {
        Vec::new()
    };
    TickInput { buttons, commands }
}

fn client_tick(rig: &Rig, index: usize) -> u64 {
    rig.clients[index].game().unwrap().tick()
}

#[test]
fn all_peers_stay_identical() {
    let mut rig = Rig::new(settings());
    rig.network.set_latency(50, 30);
    rig.start_match(2);
    let mut host_checksums: HashMap<u64, u64> = HashMap::new();
    let mut counter = 0u32;
    for _ in 0..3000 {
        rig.play_scripted(1, |_, _| {
            counter += 1;
            scripted(counter)
        });
        let game = rig.host.game().unwrap();
        if game.tick().is_multiple_of(SAMPLE_INTERVAL) {
            host_checksums.insert(game.tick(), game.checksum());
        }
        for client in &rig.clients {
            let game = client.game().unwrap();
            if game.tick().is_multiple_of(SAMPLE_INTERVAL)
                && let Some(expected) = host_checksums.get(&game.tick())
            {
                assert_eq!(game.checksum(), *expected, "tick {}", game.tick());
            }
        }
    }
    rig.pump(1000);
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
}

#[test]
fn late_client_catches_up() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    rig.muted.push(0);
    rig.tick_n(60);
    rig.muted.clear();
    let mut peak_behind = 0;
    let mut previous = client_tick(&rig, 0);
    for _ in 0..80 {
        rig.tick();
        let now = client_tick(&rig, 0);
        assert!(now - previous <= u64::from(MAX_CATCH_UP_TICKS));
        assert!(now <= rig.host.game().unwrap().tick());
        previous = now;
        peak_behind = peak_behind.max(rig.clients[0].frames_behind());
    }
    assert!(peak_behind > MAX_CATCH_UP_TICKS);
    rig.pump(500);
    assert_eq!(client_tick(&rig, 0), rig.host.game().unwrap().tick());
    assert_eq!(rig.clients[0].frames_behind(), 0);
}

#[test]
fn inactive_client_inputs_are_ignored() {
    let settings = settings();
    let mut spammed = Rig::new(settings.clone());
    let mut control = Rig::new(settings.clone());
    let mut raw = spammed.start_match_with_raw(0, &settings);
    control.start_match_with_raw(0, &settings);
    let hostile = TickInput {
        buttons: Buttons::RIGHT | Buttons::FIRE,
        commands: vec![Command::SkipTurn, Command::SetFuse(5)],
    };
    for _ in 0..600 {
        let active = spammed.host.game().unwrap().active_player();
        if active != Some(1) {
            raw.send(&Message::Input {
                tick: 0,
                input: hostile.clone(),
            });
        }
        spammed.tick();
        control.tick();
    }
    spammed.pump(300);
    control.pump(300);
    let left = spammed.host.game().unwrap();
    let right = control.host.game().unwrap();
    assert_eq!(left.tick(), right.tick());
    assert_eq!(left.checksum(), right.checksum());
}

#[test]
fn commands_apply_once() {
    let settings = settings();
    let mut rig = Rig::new(settings.clone());
    let mut raw = rig.start_match_with_raw(0, &settings);
    for _ in 0..4000 {
        if rig.host.game().unwrap().active_player() == Some(1) {
            break;
        }
        rig.tick();
    }
    assert_eq!(rig.host.game().unwrap().active_player(), Some(1));
    raw.collect();
    raw.inbox.clear();
    raw.send(&Message::Input {
        tick: 0,
        input: TickInput {
            buttons: Buttons::empty(),
            commands: vec![Command::SetFuse(4)],
        },
    });
    for _ in 0..120 {
        rig.tick();
        raw.collect();
    }
    let carrying = raw
        .inbox
        .iter()
        .filter(|message| match message {
            Message::Frame { input, .. } => input.commands.contains(&Command::SetFuse(4)),
            _ => false,
        })
        .count();
    assert_eq!(carrying, 1);
}

#[test]
fn desync_is_detected_and_repaired() {
    let mut rig = Rig::new(settings());
    rig.start_match(2);
    while rig.host.game().unwrap().phase() != Phase::Action {
        rig.tick();
    }
    rig.tick_n(5);
    rig.clients[0].corrupt_for_test();
    rig.tick_n(2 * CHECKSUM_INTERVAL as u32);
    assert_eq!(rig.host.desynced_peers(), 1);
    rig.pump(500);
    let host = rig.host.game().unwrap();
    for client in &rig.clients {
        let game = client.game().unwrap();
        assert_eq!(game.tick(), host.tick());
        assert_eq!(game.checksum(), host.checksum());
    }
}
