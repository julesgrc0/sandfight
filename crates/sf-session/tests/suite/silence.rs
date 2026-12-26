use crate::support::Rig;
use sf_game::{Buttons, GameSettings, MapSize, Phase, TickInput};
use sf_net::{LinkProfile, PeerId};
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

const LATENCY_MS: f64 = 50.0;
const WAIT_LIMIT: u32 = 3_000;

fn steady() -> LinkProfile {
    LinkProfile::new(LATENCY_MS, 0.0, 0.0)
}

fn busy_tick(rig: &mut Rig) {
    if let Some(peer) = rig.controller() {
        let buttons = if (rig.now / 16).is_multiple_of(2) {
            Buttons::UP
        } else {
            Buttons::DOWN
        };
        rig.give(
            peer,
            TickInput {
                buttons,
                commands: Vec::new(),
            },
        );
    }
    rig.tick();
}

fn busy_ticks(rig: &mut Rig, count: u64) {
    for _ in 0..count {
        busy_tick(rig);
    }
}

fn cut_client(rig: &mut Rig, client: PeerId, ms: u64) {
    rig.network.set_link(client, steady().cut());
    busy_ticks(rig, ms / 16);
    rig.network.set_link(client, steady());
}

fn watching_client() -> Rig {
    let mut rig = Rig::new(settings());
    rig.start_match(1);
    rig.network.set_link(1, steady());
    let acting = |rig: &Rig| rig.controller() == Some(0) && rig.game_of(0).phase() == Phase::Action;
    for _ in 0..WAIT_LIMIT {
        if acting(&rig) {
            break;
        }
        busy_tick(&mut rig);
    }
    assert!(acting(&rig), "the host never played");
    busy_ticks(&mut rig, 120);
    rig
}

fn assert_resumes_within_half_a_second(rig: &mut Rig) {
    let before = rig.game_of(1).tick();
    let restored = rig.now;
    while rig.game_of(1).tick() == before {
        assert!(rig.now - restored <= 500, "still blocked at tick {before}");
        busy_tick(rig);
    }
}

#[test]
fn a_watcher_back_from_a_cut_resumes_within_half_a_second() {
    let mut rig = watching_client();
    cut_client(&mut rig, 1, 3_200);
    assert_resumes_within_half_a_second(&mut rig);
}

#[test]
fn a_cut_of_nine_seconds_does_not_end_the_match() {
    let mut rig = watching_client();
    cut_client(&mut rig, 1, 9_000);
    assert_resumes_within_half_a_second(&mut rig);
    busy_ticks(&mut rig, 625);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Playing);
}

#[test]
fn a_sign_of_life_never_accuses_the_writer() {
    for cut_ms in (1_000..=3_500).step_by(500) {
        let mut rig = Rig::new(GameSettings {
            max_players: 4,
            turn_seconds: 5,
            ..settings()
        });
        rig.start_match(2);
        rig.network.set_link(1, steady());
        let playing =
            |rig: &Rig| rig.controller() == Some(1) && rig.game_of(1).phase() == Phase::Action;
        for _ in 0..WAIT_LIMIT {
            if playing(&rig) {
                break;
            }
            busy_tick(&mut rig);
        }
        assert!(playing(&rig), "the client never played");
        cut_client(&mut rig, 1, cut_ms);
        busy_ticks(&mut rig, 300);
        rig.pump(2000);
        assert_eq!(rig.host.desynced_peers(), 0, "cut of {cut_ms} ms");
        let host = rig.game_of(0);
        for peer in 1..=2 {
            let client = rig.game_of(peer);
            assert_eq!(client.tick(), host.tick(), "cut of {cut_ms} ms");
            assert_eq!(client.checksum(), host.checksum(), "cut of {cut_ms} ms");
        }
    }
}
