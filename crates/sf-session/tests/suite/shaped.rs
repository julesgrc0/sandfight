use crate::support::Rig;
use sf_core::IVec2;
use sf_game::mapgen::generate_shaped;
use sf_game::{Game, GameSettings, MapSize, Phase, Skyline, TerrainMode, ZoneData};
use sf_session::{CHECKSUM_INTERVAL, HostPhase};

fn settings(players: u8) -> GameSettings {
    GameSettings {
        map_size: MapSize::Small,
        terrain: TerrainMode::Shaped,
        max_players: players,
        units_per_player: 1,
        build_seconds: 15,
        ..GameSettings::default()
    }
    .sanitized()
}

fn building(players: u8) -> Rig {
    let mut rig = Rig::new(settings(players));
    for index in 1..players {
        rig.add_client(&format!("Joueur{index}"));
        rig.pump(300);
    }
    rig.begin_build();
    rig
}

fn draw(canvas: &mut sf_game::BuildCanvas, row: i32) -> ZoneData {
    let zone = canvas.zone();
    let from = IVec2 {
        x: zone.min_x,
        y: row,
    };
    let to = IVec2 {
        x: zone.max_x,
        y: row + 40,
    };
    assert!(canvas.trace(from, to));
    canvas.submit()
}

fn expected(players: u8, zones: &[ZoneData], seed: u64) -> u64 {
    let settings = settings(players);
    let skyline = Skyline::of_zones(&settings, usize::from(players), zones);
    let (world, buried) = generate_shaped(&settings, usize::from(players), &skyline, seed);
    Game::new(settings, usize::from(players), &world, seed)
        .with_buried_crates(buried)
        .world()
        .checksum()
}

fn assert_everyone_has(rig: &Rig, players: u8, zones: &[ZoneData], clients: &[usize]) {
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    let host = rig.host.game().expect("host game");
    let wanted = expected(players, zones, host.world().seed());
    assert_eq!(host.world().checksum(), wanted);
    for &index in clients {
        let game = rig.clients[index].game().expect("client game");
        assert_eq!(game.world().checksum(), wanted, "client {index}");
    }
}

#[test]
fn two_and_four_players_play_the_same_drawn_map() {
    for players in [2, 4] {
        let mut rig = building(players);
        let mut zones = vec![draw(rig.host.canvas_mut().expect("canvas"), 80)];
        for (row, client) in (90..).step_by(20).zip(&mut rig.clients) {
            zones.push(draw(client.canvas_mut().expect("canvas"), row));
        }
        rig.host.submit_zone();
        for client in &mut rig.clients {
            client.submit_zone();
        }
        rig.pump(3000);
        let clients: Vec<usize> = (0..rig.clients.len()).collect();
        assert_everyone_has(&rig, players, &zones, &clients);
        assert_ne!(
            rig.host.game().unwrap().world().checksum(),
            expected(players, &[], rig.host.game().unwrap().world().seed())
        );
    }
}

#[test]
fn a_departed_or_late_player_leaves_a_flat_zone() {
    let mut rig = building(4);
    let zones = vec![draw(rig.host.canvas_mut().expect("canvas"), 80)];
    draw(rig.clients[0].canvas_mut().expect("canvas"), 100);
    rig.clients[0].leave();
    rig.muted.push(1);
    let mut all = zones.clone();
    all.push(draw(rig.clients[2].canvas_mut().expect("canvas"), 120));
    rig.host.submit_zone();
    rig.clients[2].submit_zone();
    rig.pump(30_000);
    assert_everyone_has(&rig, 4, &all, &[2]);
}

#[test]
fn a_desynced_guest_gets_the_drawn_map_back() {
    let mut rig = building(2);
    draw(rig.host.canvas_mut().expect("canvas"), 80);
    rig.host.submit_zone();
    rig.clients[0].submit_zone();
    rig.pump(3000);
    while rig.host.game().unwrap().phase() != Phase::Action {
        rig.tick();
    }
    rig.tick_n(5);
    rig.clients[0].corrupt_for_test();
    rig.tick_n(2 * CHECKSUM_INTERVAL as u32);
    rig.pump(1000);
    assert!(rig.clients[0].take_resynced());
    let host = rig.host.game().unwrap();
    assert_eq!(rig.clients[0].game().unwrap().checksum(), host.checksum());
}
