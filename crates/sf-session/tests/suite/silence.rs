use crate::support::Rig;
use sf_game::{GameSettings, MapSize};
use sf_session::{ClientPhase, HOST_SILENCE_MS};

fn settings() -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        max_players: 2,
        units_per_player: 2,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

fn advance_clients_only(rig: &mut Rig, ms: u64) {
    for _ in 0..ms / 16 {
        rig.now += 16;
        rig.network.advance(16);
        for client in &mut rig.clients {
            client.update(rig.now);
            client.tick();
        }
    }
}

#[test]
fn client_detects_a_silent_host() {
    let mut rig = Rig::new(settings());
    rig.start_match(1);
    rig.tick_n(60);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Playing);
    advance_clients_only(&mut rig, HOST_SILENCE_MS + 100);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Over);
}

#[test]
fn client_detects_a_silent_host_during_build() {
    let mut rig = Rig::new(settings());
    rig.add_client("Zoé");
    rig.pump(300);
    rig.begin_build();
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Build);
    advance_clients_only(&mut rig, HOST_SILENCE_MS + 100);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Over);
}

#[test]
fn a_live_host_is_never_declared_silent() {
    let mut rig = Rig::new(settings());
    rig.start_match(1);
    for _ in 0..(30_000 / 16) {
        rig.tick();
        assert_eq!(*rig.clients[0].phase(), ClientPhase::Playing);
    }
}

#[test]
fn a_live_host_is_never_declared_silent_during_build() {
    let mut rig = Rig::new(settings());
    rig.add_client("Zoé");
    rig.pump(300);
    rig.begin_build();
    for _ in 0..(12_000 / 16) {
        rig.pump(16);
        assert_eq!(*rig.clients[0].phase(), ClientPhase::Build);
    }
}

#[test]
fn a_client_that_slept_listens_before_giving_up() {
    let mut rig = Rig::new(settings());
    rig.start_match(1);
    rig.tick_n(60);
    rig.now += 20_000;
    let now = rig.now;
    rig.clients[0].update(now);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Playing);
    rig.tick_n(120);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Playing);
}
