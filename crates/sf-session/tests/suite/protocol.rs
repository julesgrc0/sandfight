use sf_game::{Buttons, Command, GameSettings, TickInput, ZoneData};
use sf_session::{
    Beat, Identity, LobbyPlayer, MAX_CHAT_CHARS, MAX_MESSAGE, MAX_NAME_CHARS, Message,
    PROTOCOL_VERSION, ProtocolError, RejectReason, Report, Run, Seal, Vote, decode, encode,
    sanitize_chat, sanitize_name, unique_name,
};

fn sample_input() -> TickInput {
    TickInput {
        buttons: Buttons::LEFT | Buttons::FIRE,
        commands: vec![Command::SetFuse(3), Command::SkipTurn],
    }
}

fn sample_lobby() -> Message {
    Message::LobbyState {
        settings: GameSettings::default(),
        players: vec![
            LobbyPlayer {
                peer: 0,
                index: 0,
                name: "Hôte".to_string(),
                skin: [0, 0, 0, 0, 0],
                key: [2; 32],
            },
            LobbyPlayer {
                peer: 3,
                index: 1,
                name: "Zoé".to_string(),
                skin: [3, 2, 1, 4, 5],
                key: [2; 32],
            },
        ],
    }
}

fn one_of_each() -> Vec<Message> {
    vec![
        Message::Hello {
            version: PROTOCOL_VERSION,
            name: "Zoé".to_string(),
            skin: [3, 2, 1, 4, 5],
            key: [4; 32],
        },
        Message::SetSkin {
            skin: [7, 7, 4, 5, 2],
        },
        Message::Welcome { index: 2 },
        Message::Reject(RejectReason::Full),
        Message::Reject(RejectReason::BadVersion),
        Message::Reject(RejectReason::AlreadyStarted),
        sample_lobby(),
        Message::StartBuild {
            settings: GameSettings::default(),
            player_count: 3,
            index: 1,
            seconds: 90,
            seed: 77,
        },
        Message::ZoneSubmit(ZoneData {
            index: 1,
            encoded: vec![1, 2, 3],
        }),
        Message::MatchStart {
            index: 1,
            player_count: 3,
            seed: 5,
            map: Some(vec![9, 8, 7]),
        },
        Message::MatchStart {
            index: 2,
            player_count: 3,
            seed: 5,
            map: None,
        },
        Message::Report(Report {
            epoch: 1,
            first: 12,
            played: 10,
            runs: vec![
                Run {
                    count: 3,
                    beat: Beat::Step(sample_input()),
                },
                Run {
                    count: 1,
                    beat: Beat::Forfeit(2),
                },
                Run {
                    count: 1,
                    beat: Beat::Lead(1),
                },
            ],
            votes: vec![Vote::sign(
                &Identity::from_seed([6; 32]),
                &[2; 32],
                1,
                60,
                u64::MAX,
                Some(Vote::sign(&Identity::from_seed([7; 32]), &[2; 32], 0, 1, 2, None).as_echo()),
            )],
            seals: vec![Seal::sign(&Identity::from_seed([6; 32]), 1, 16, &[3; 32])],
        }),
        Message::Resync {
            epoch: 2,
            seq: 120,
            writer: 1,
            seed: u64::MAX,
            state: vec![4, 5, 6],
            digest: [8; 32],
        },
        Message::Ping { nonce: 42 },
        Message::Pong { nonce: 42 },
        Message::Chat {
            from: 1,
            text: "salut".to_string(),
        },
        Message::Departed { player: 2 },
        Message::Leave,
    ]
}

#[test]
fn every_message_round_trips() {
    for message in one_of_each() {
        assert_eq!(decode(&encode(&message)), Ok(message));
    }
}

#[test]
fn the_first_messages_keep_their_place() {
    let first = |message: Message| encode(&message)[0];
    assert_eq!(
        first(Message::Hello {
            version: PROTOCOL_VERSION,
            name: "Zoé".to_string(),
            skin: [0; 5],
            key: [4; 32],
        }),
        0
    );
    assert_eq!(first(Message::Welcome { index: 1 }), 1);
    assert_eq!(first(Message::Reject(RejectReason::BadVersion)), 2);
}

#[test]
fn oversized_is_rejected() {
    let bytes = vec![0u8; MAX_MESSAGE + 1];
    assert_eq!(decode(&bytes), Err(ProtocolError::TooLarge));
}

#[test]
fn truncated_is_malformed() {
    let bytes = encode(&sample_lobby());
    for length in 0..bytes.len() {
        assert_eq!(
            decode(&bytes[..length]),
            Err(ProtocolError::Malformed),
            "prefix {length}"
        );
    }
}

#[test]
fn trailing_bytes_are_malformed() {
    let mut bytes = encode(&Message::Leave);
    bytes.push(0);
    assert_eq!(decode(&bytes), Err(ProtocolError::Malformed));
}

#[test]
fn names_are_sanitized() {
    assert_eq!(sanitize_name("  <b>Zoé</b>  "), "bZoéb");
    assert_eq!(
        sanitize_name(&"a".repeat(40)).chars().count(),
        MAX_NAME_CHARS
    );
    assert_eq!(sanitize_name(""), "Joueur");
    assert_eq!(sanitize_name("<>"), "Joueur");
    assert_eq!(sanitize_name("Jean-Luc_2 ç"), "Jean-Luc_2 ç");
    let cut = sanitize_name("abcdefghijklmno pq");
    assert_eq!(cut, "abcdefghijklmno");
    assert_eq!(sanitize_name(&cut), cut);
}

#[test]
fn names_are_made_unique() {
    assert_eq!(unique_name("Joueur", &[]), "Joueur");
    assert_eq!(unique_name("Joueur", &["Hôte"]), "Joueur");
    assert_eq!(unique_name("Joueur", &["Joueur"]), "Joueur 2");
    assert_eq!(unique_name("Joueur", &["Joueur", "Joueur 2"]), "Joueur 3");
    assert_eq!(unique_name("Joueur", &["Joueur", "Joueur 3"]), "Joueur 2");
}

#[test]
fn unique_names_are_truncated_to_the_limit() {
    let long = "a".repeat(MAX_NAME_CHARS);
    let second = unique_name(&long, &[long.as_str()]);
    assert_eq!(second.chars().count(), MAX_NAME_CHARS);
    assert_eq!(second, format!("{} 2", "a".repeat(MAX_NAME_CHARS - 2)));
    let third = unique_name(&long, &[long.as_str(), second.as_str()]);
    assert_eq!(third, format!("{} 3", "a".repeat(MAX_NAME_CHARS - 2)));
}

#[test]
fn chat_is_sanitized() {
    assert_eq!(sanitize_chat("  bon\tjour\n  "), "bonjour");
    assert_eq!(
        sanitize_chat(&"x".repeat(500)).chars().count(),
        MAX_CHAT_CHARS
    );
    assert_eq!(sanitize_chat("\u{7}"), "");
}
