use crate::support::{Rig, test_key};
use sf_core::{IRect, IVec2};
use sf_game::{BuildCanvas, GameSettings, ZoneData, zone_rect};
use sf_net::{HOST, Transport, TransportEvent};
use sf_session::{ClientPhase, HostPhase, Message, PROTOCOL_VERSION, RejectReason, decode, encode};
use sf_sim::{Material, World};

fn settings(max_players: u8) -> GameSettings {
    GameSettings {
        max_players,
        build_seconds: 15,
        ..GameSettings::default()
    }
}

fn join_all(rig: &mut Rig, count: usize) {
    for index in 0..count {
        rig.add_client(&format!("Joueur{index}"));
        rig.pump(300);
    }
}

#[test]
fn duplicate_names_are_made_unique() {
    let mut rig = Rig::new(settings(4));
    rig.add_client("Joueur");
    rig.pump(300);
    rig.add_client("Joueur");
    rig.pump(300);
    rig.add_client("Joueur");
    rig.pump(300);
    let names: Vec<&str> = rig.clients[0]
        .players()
        .iter()
        .map(|player| player.name.as_str())
        .collect();
    assert_eq!(names, ["Hôte", "Joueur", "Joueur 2", "Joueur 3"]);
}

fn start_build(rig: &mut Rig) {
    rig.host.start_build(rig.now);
    rig.pump(200);
}

fn paint(canvas: &mut BuildCanvas, material: Material) {
    let zone = canvas.zone();
    let y = zone.max_y - 4;
    let from = IVec2 {
        x: zone.min_x + 10,
        y,
    };
    let to = IVec2 {
        x: zone.min_x + 40,
        y,
    };
    canvas.stroke(from, to, 3, material);
}

fn count(world: &World, rect: IRect, material: Material) -> u32 {
    world.count_in_rect(rect, |found| found == material)
}

fn whole(world: &World) -> IRect {
    IRect::new(0, 0, world.width() - 1, world.height() - 1)
}

fn zone_of(settings: &GameSettings, player_count: usize, index: usize) -> IRect {
    let (width, height) = settings.map_size.dimensions();
    zone_rect(width, height, player_count, index)
}

fn received(transport: &mut impl Transport) -> Vec<Message> {
    let mut events = Vec::new();
    transport.poll(&mut events);
    events
        .into_iter()
        .filter_map(|event| match event {
            TransportEvent::Message(_, bytes) => decode(&bytes).ok(),
            _ => None,
        })
        .collect()
}

#[test]
fn clients_join_and_see_the_lobby() {
    let mut rig = Rig::new(settings(4));
    join_all(&mut rig, 2);
    assert_eq!(rig.clients[0].index(), Some(1));
    assert_eq!(rig.clients[1].index(), Some(2));
    for client in &rig.clients {
        assert_eq!(*client.phase(), ClientPhase::Lobby);
        assert_eq!(client.players().len(), 3);
        assert_eq!(client.players()[0].peer, HOST);
        assert_eq!(client.players()[0].name, "Hôte");
        assert_eq!(client.players(), rig.host.players());
        assert!(client.settings().is_some());
    }
    assert_eq!(*rig.host.phase(), HostPhase::Lobby);
}

#[test]
fn full_lobby_rejects() {
    let mut rig = Rig::new(settings(2));
    join_all(&mut rig, 2);
    assert_eq!(*rig.clients[0].phase(), ClientPhase::Lobby);
    assert_eq!(
        *rig.clients[1].phase(),
        ClientPhase::Rejected(RejectReason::Full)
    );
    assert_eq!(rig.host.players().len(), 2);
}

#[test]
fn a_ninth_player_is_refused() {
    let mut rig = Rig::new(settings(8));
    join_all(&mut rig, 8);
    assert_eq!(rig.host.players().len(), 8);
    assert_eq!(*rig.clients[6].phase(), ClientPhase::Lobby);
    assert_eq!(
        *rig.clients[7].phase(),
        ClientPhase::Rejected(RejectReason::Full)
    );
}

#[test]
fn previous_protocol_version_rejects() {
    let mut rig = Rig::new(settings(4));
    let mut raw = rig.network.join();
    rig.pump(200);
    let hello = Message::Hello {
        version: PROTOCOL_VERSION - 1,
        name: "Ancien".to_string(),
        skin: [0; 5],
        key: test_key(201),
    };
    raw.send(HOST, &encode(&hello));
    rig.pump(500);
    assert!(received(&mut raw).contains(&Message::Reject(RejectReason::BadVersion)));
}

#[test]
fn bad_version_rejects() {
    let mut rig = Rig::new(settings(4));
    let mut raw = rig.network.join();
    rig.pump(200);
    let hello = Message::Hello {
        version: PROTOCOL_VERSION + 98,
        name: "Vieux".to_string(),
        skin: [0; 5],
        key: test_key(201),
    };
    raw.send(HOST, &encode(&hello));
    rig.pump(500);
    assert!(received(&mut raw).contains(&Message::Reject(RejectReason::BadVersion)));
    assert_eq!(rig.host.players().len(), 1);
}

#[test]
fn late_join_rejected() {
    let mut rig = Rig::new(settings(4));
    join_all(&mut rig, 1);
    start_build(&mut rig);
    rig.add_client("Retard");
    rig.pump(500);
    assert_eq!(
        *rig.clients[1].phase(),
        ClientPhase::Rejected(RejectReason::AlreadyStarted)
    );
    assert_eq!(rig.host.players().len(), 2);
}

#[test]
fn leaving_lobby_frees_the_slot() {
    let mut rig = Rig::new(settings(4));
    join_all(&mut rig, 2);
    rig.network.sever(1);
    rig.pump(300);
    assert_eq!(rig.host.players().len(), 2);
    assert_eq!(rig.clients[1].players().len(), 2);
    rig.add_client("Nouveau");
    rig.pump(300);
    assert_eq!(rig.clients[2].index(), Some(1));
    assert_eq!(rig.host.players().len(), 3);
}

#[test]
fn build_then_match_start_is_identical_everywhere() {
    let settings = settings(3);
    let mut rig = Rig::new(settings.clone());
    join_all(&mut rig, 2);
    start_build(&mut rig);
    assert_eq!(rig.host.canvas_mut().map(|_| ()), Some(()));
    assert!(
        rig.clients
            .iter()
            .all(|client| *client.phase() == ClientPhase::Build)
    );
    let materials = [Material::Rock, Material::Dirt, Material::Sand];
    paint(rig.host.canvas_mut().unwrap(), materials[0]);
    rig.host.submit_zone();
    for (index, client) in rig.clients.iter_mut().enumerate() {
        paint(client.canvas_mut().unwrap(), materials[index + 1]);
        client.submit_zone();
        client.submit_zone();
    }
    rig.pump(1000);
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    assert!(
        rig.clients
            .iter()
            .all(|client| *client.phase() == ClientPhase::Playing)
    );
    let mut games = vec![rig.host.game().unwrap()];
    games.extend(rig.clients.iter().map(|client| client.game().unwrap()));
    let reference = games[0].checksum();
    let map = games[0].map_from(0).into_owned();
    for game in games {
        assert_eq!(game.checksum(), reference);
        assert_eq!(game.map_from(0), map);
        for (index, material) in materials.iter().enumerate() {
            let in_zone = count(game.world(), zone_of(&settings, 3, index), *material);
            assert!(in_zone > 0);
            assert_eq!(count(game.world(), whole(game.world()), *material), in_zone);
        }
    }
}

#[test]
fn missing_zone_is_empty_after_deadline() {
    let settings = settings(3);
    let mut rig = Rig::new(settings.clone());
    join_all(&mut rig, 2);
    start_build(&mut rig);
    rig.muted.push(1);
    paint(rig.host.canvas_mut().unwrap(), Material::Rock);
    rig.host.submit_zone();
    paint(rig.clients[0].canvas_mut().unwrap(), Material::Dirt);
    rig.clients[0].submit_zone();
    rig.pump(10_000);
    assert!(matches!(rig.host.phase(), HostPhase::Build { .. }));
    rig.pump(12_000);
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    let game = rig.host.game().unwrap();
    let solid = |index: usize| {
        game.world()
            .count_in_rect(zone_of(&settings, 3, index), |found| {
                found != Material::Empty
            })
    };
    assert!(solid(0) > 0);
    assert!(solid(1) > 0);
    assert_eq!(solid(2), 0);
}

#[test]
fn forged_zone_index_is_ignored() {
    let settings = settings(3);
    let mut rig = Rig::new(settings.clone());
    join_all(&mut rig, 1);
    let mut raw = rig.network.join();
    rig.pump(200);
    let hello = Message::Hello {
        version: PROTOCOL_VERSION,
        name: "Faux".to_string(),
        skin: [0; 5],
        key: test_key(201),
    };
    raw.send(HOST, &encode(&hello));
    rig.pump(300);
    start_build(&mut rig);
    let mut canvas = BuildCanvas::new(&settings, 3, 2, 1);
    paint(&mut canvas, Material::Sand);
    let forged = ZoneData {
        index: 0,
        encoded: canvas.submit().encoded,
    };
    raw.send(HOST, &encode(&Message::ZoneSubmit(forged)));
    paint(rig.host.canvas_mut().unwrap(), Material::Rock);
    rig.host.submit_zone();
    rig.clients[0].submit_zone();
    rig.pump(1000);
    assert_eq!(*rig.host.phase(), HostPhase::Playing);
    let world = rig.host.game().unwrap().world();
    assert!(count(world, zone_of(&settings, 3, 0), Material::Rock) > 0);
    assert_eq!(count(world, zone_of(&settings, 3, 0), Material::Sand), 0);
    assert_eq!(count(world, zone_of(&settings, 3, 1), Material::Sand), 0);
    assert!(count(world, zone_of(&settings, 3, 2), Material::Sand) > 0);
}

#[test]
fn hello_carries_the_skin() {
    let mut rig = Rig::new(settings(4));
    let mut raw = rig.network.join();
    rig.pump(200);
    let hello = Message::Hello {
        version: PROTOCOL_VERSION,
        name: "Zoe".to_string(),
        skin: [3, 2, 1, 4, 5],
        key: test_key(201),
    };
    raw.send(HOST, &encode(&hello));
    rig.pump(300);
    assert_eq!(rig.host.players()[1].skin, [3, 2, 1, 4, 5]);
    assert_eq!(rig.host.players()[0].skin, [0; 5]);
}

#[test]
fn the_canopy_travels_with_the_lobby() {
    let mut rig = Rig::new(settings(4));
    join_all(&mut rig, 2);
    rig.clients[0].set_skin([0, 0, 0, 0, 5]);
    rig.pump(300);
    assert_eq!(rig.host.players()[1].skin[4], 5);
    assert_eq!(rig.clients[1].players()[1].skin[4], 5);
}

#[test]
fn set_skin_updates_the_lobby() {
    let mut rig = Rig::new(settings(4));
    join_all(&mut rig, 2);
    rig.clients[0].set_skin([5, 1, 2, 3, 6]);
    rig.pump(300);
    assert_eq!(rig.host.players()[1].skin, [5, 1, 2, 3, 6]);
    assert_eq!(rig.clients[1].players()[1].skin, [5, 1, 2, 3, 6]);
    rig.host.set_skin([2, 4, 3, 1, 7]);
    rig.pump(300);
    assert_eq!(rig.clients[0].players()[0].skin, [2, 4, 3, 1, 7]);
    assert_eq!(rig.clients[1].players()[0].skin, [2, 4, 3, 1, 7]);
}

#[test]
fn set_skin_is_ignored_after_start() {
    let mut rig = Rig::new(settings(4));
    join_all(&mut rig, 1);
    start_build(&mut rig);
    let before = rig.host.players().to_vec();
    rig.clients[0].set_skin([5, 1, 2, 3, 6]);
    let mut raw = rig.network.join();
    rig.pump(300);
    raw.send(
        HOST,
        &encode(&Message::SetSkin {
            skin: [7, 7, 4, 5, 2],
        }),
    );
    rig.pump(300);
    rig.host.set_skin([4, 4, 4, 4, 4]);
    assert_eq!(rig.host.players(), before.as_slice());
}

#[test]
fn undecodable_hello_is_rejected_as_bad_version() {
    let mut rig = Rig::new(settings(4));
    let mut raw = rig.network.join();
    rig.pump(200);
    let mut old_hello = vec![0u8, 5, 5];
    old_hello.extend_from_slice(b"Ancie");
    raw.send(HOST, &old_hello);
    rig.pump(500);
    assert!(received(&mut raw).contains(&Message::Reject(RejectReason::BadVersion)));
    assert_eq!(rig.host.players().len(), 1);
}

#[test]
fn existing_message_indices_are_unchanged() {
    let hello = Message::Hello {
        version: PROTOCOL_VERSION,
        name: "Zoe".to_string(),
        skin: [0; 5],
        key: test_key(201),
    };
    assert_eq!(encode(&hello)[0], 0);
    assert_eq!(encode(&Message::Welcome { index: 1 })[0], 1);
    assert_eq!(encode(&Message::Reject(RejectReason::Full))[0], 2);
}
