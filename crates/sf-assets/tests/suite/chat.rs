use sf_assets::{
    ChatErrorKind, ChatLine, MAX_QUICK_MESSAGES, QuickEntry, chat_data, parse_chat, write_chat,
};

const SHIPPED: &str = include_str!("../../data/chat.sft");

#[test]
fn chat_file_round_trips() {
    let data = parse_chat(SHIPPED).unwrap();
    assert_eq!(write_chat(&data), SHIPPED);
    assert_eq!(&data, chat_data());
    let mut edited = data.clone();
    edited.pools[0].lines.push(ChatLine {
        text: "Ça gratte".to_string(),
        weight: 3,
        cooldown: 12,
    });
    let text = write_chat(&edited);
    assert!(text.contains("line w=3 c=12 Ça gratte"));
    assert_eq!(parse_chat(&text).unwrap(), edited);
}

#[test]
fn chat_file_rejects_more_than_sixteen_quick_messages() {
    let mut data = parse_chat(SHIPPED).unwrap();
    while data.quick.len() < MAX_QUICK_MESSAGES {
        let index = data.quick.len();
        data.quick.push(QuickEntry {
            id: format!("extra{index}"),
            emote: "Heart".to_string(),
            text: format!("Extra {index}"),
        });
    }
    assert_eq!(parse_chat(&write_chat(&data)).unwrap(), data);
    data.quick.push(QuickEntry {
        id: "trop".to_string(),
        emote: "Heart".to_string(),
        text: "Trop".to_string(),
    });
    let error = parse_chat(&write_chat(&data)).unwrap_err();
    assert_eq!(error.kind, ChatErrorKind::TooManyQuick);
}

#[test]
fn chat_file_rejects_malformed_input() {
    let kind = |text: &str| parse_chat(text).unwrap_err().kind;
    assert_eq!(kind("wat x"), ChatErrorKind::UnknownDirective);
    assert_eq!(kind("line Salut"), ChatErrorKind::LineOutsidePool);
    assert_eq!(kind("pool inconnu"), ChatErrorKind::UnknownPool);
    assert_eq!(kind("quick Bad Heart Salut"), ChatErrorKind::BadId);
    assert_eq!(kind("quick ok Rire Salut"), ChatErrorKind::UnknownEmote);
    assert_eq!(kind("quick ok Heart \u{2014}"), ChatErrorKind::BadText);
    assert_eq!(
        kind("quick a Heart Salut\nquick b Sad Salut"),
        ChatErrorKind::DuplicateText
    );
    assert_eq!(
        kind("quick a Heart Un\nquick a Sad Deux"),
        ChatErrorKind::DuplicateId
    );
    assert_eq!(kind("pool hurt\nline w=0 Aie"), ChatErrorKind::BadOption);
    assert!(matches!(
        kind("pool hurt\nline Aie"),
        ChatErrorKind::MissingPool(_)
    ));
}

#[test]
fn shipped_texts_are_valid_for_the_font() {
    let data = chat_data();
    assert_eq!(data.quick.len(), 8);
    assert_eq!(data.pools.len(), sf_assets::POOL_NAMES.len());
    assert!(data.pools.iter().all(|pool| pool.lines.len() >= 6));
}
