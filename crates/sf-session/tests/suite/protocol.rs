use sf_game::{Buttons, Command, GameSettings, TickInput, ZoneData};
use sf_session::{
    LobbyPlayer, MAX_CHAT_CHARS, MAX_MESSAGE, MAX_NAME_CHARS, Message, PROTOCOL_VERSION,
    ProtocolError, RejectReason, decode, encode, sanitize_chat, sanitize_name, unique_name,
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
                skin: [0, 0, 0, 0],
            },
            LobbyPlayer {
                peer: 3,
                index: 1,
                name: "Zoé".to_string(),
                skin: [3, 2, 1, 4],
            },
        ],
    }
}

fn one_of_each() -> Vec<Message> {
    vec![
        Message::Hello {
            version: PROTOCOL_VERSION,
            name: "Zoé".to_string(),
            skin: [3, 2, 1, 4],
        },
        Message::SetSkin { skin: [7, 7, 4, 5] },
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
            map: vec![9, 8, 7],
            seed: 5,
            player_count: 3,
        },
        Message::Input {
            tick: 12,
            input: sample_input(),
        },
        Message::Frame {
            tick: 13,
            input: sample_input(),
        },
        Message::Checksum {
            tick: 60,
            value: u64::MAX,
        },
        Message::Resync {
            tick: 120,
            state: vec![4, 5, 6],
        },
        Message::RoundEnd { round: 2 },
        Message::Ping { nonce: 42 },
        Message::Pong { nonce: 42 },
        Message::Chat {
            from: 1,
            text: "salut".to_string(),
        },
        Message::Forfeit {
            tick: 12,
            player: 2,
        },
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
