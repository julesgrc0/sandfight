use std::sync::OnceLock;

use crate::FONT_CHARS;

const CHAT_TEXT: &str = include_str!("../data/chat.sft");

pub const MAX_QUICK_MESSAGES: usize = 16;
pub const MAX_LINES_PER_POOL: usize = 32;
pub const MAX_TEXT_CHARS: usize = 40;
pub const MAX_ID_CHARS: usize = 24;
pub const MAX_WEIGHT: u8 = 9;
pub const MAX_COOLDOWN: u8 = 60;

pub const EMOTE_NAMES: [&str; 9] = [
    "Alert", "Laugh", "Cold", "Hot", "Sad", "Heart", "Dizzy", "Sweat", "Bubbles",
];

pub const POOL_NAMES: [&str; 16] = [
    "hurt", "relief", "miss", "mock", "hit", "friendly", "mourn", "panic", "drown", "hot", "cold",
    "kill", "vow", "betrayed", "selfhit", "wary",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickEntry {
    pub id: String,
    pub emote: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatLine {
    pub text: String,
    pub weight: u8,
    pub cooldown: u8,
}

impl ChatLine {
    pub fn plain(text: &str) -> ChatLine {
        ChatLine {
            text: text.to_string(),
            weight: 1,
            cooldown: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pool {
    pub name: String,
    pub lines: Vec<ChatLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatData {
    pub quick: Vec<QuickEntry>,
    pub pools: Vec<Pool>,
}

impl ChatData {
    pub fn pool(&self, name: &str) -> Option<&Pool> {
        self.pools.iter().find(|pool| pool.name == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChatErrorKind {
    #[error("directive inconnue")]
    UnknownDirective,
    #[error("identifiant invalide")]
    BadId,
    #[error("identifiant en double")]
    DuplicateId,
    #[error("emoticone inconnue")]
    UnknownEmote,
    #[error("texte vide, trop long ou avec des caracteres absents de la police")]
    BadText,
    #[error("texte en double")]
    DuplicateText,
    #[error("trop de messages rapides")]
    TooManyQuick,
    #[error("trop de repliques dans la serie")]
    TooManyLines,
    #[error("serie inconnue")]
    UnknownPool,
    #[error("serie en double")]
    DuplicatePool,
    #[error("replique hors d'une serie")]
    LineOutsidePool,
    #[error("option de replique invalide")]
    BadOption,
    #[error("serie manquante ou vide : {0}")]
    MissingPool(String),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("chat.sft ligne {line} : {kind}")]
pub struct ChatError {
    pub line: usize,
    pub kind: ChatErrorKind,
}

fn fail(line: usize, kind: ChatErrorKind) -> ChatError {
    ChatError { line, kind }
}

pub fn valid_text(text: &str) -> bool {
    let count = text.chars().count();
    count > 0
        && count <= MAX_TEXT_CHARS
        && text == text.trim()
        && text.chars().all(|ch| FONT_CHARS.contains(ch))
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn parse_line(rest: &str, line: usize) -> Result<ChatLine, ChatError> {
    let mut weight = 1;
    let mut cooldown = 0;
    let mut remaining = rest;
    while let Some((token, after)) = remaining.split_once(' ') {
        if let Some(value) = token.strip_prefix("w=") {
            weight = value
                .parse::<u8>()
                .ok()
                .filter(|value| (1..=MAX_WEIGHT).contains(value))
                .ok_or_else(|| fail(line, ChatErrorKind::BadOption))?;
        } else if let Some(value) = token.strip_prefix("c=") {
            cooldown = value
                .parse::<u8>()
                .ok()
                .filter(|value| *value <= MAX_COOLDOWN)
                .ok_or_else(|| fail(line, ChatErrorKind::BadOption))?;
        } else {
            break;
        }
        remaining = after;
    }
    if !valid_text(remaining) {
        return Err(fail(line, ChatErrorKind::BadText));
    }
    Ok(ChatLine {
        text: remaining.to_string(),
        weight,
        cooldown,
    })
}

pub fn parse_chat(text: &str) -> Result<ChatData, ChatError> {
    let mut data = ChatData {
        quick: Vec::new(),
        pools: Vec::new(),
    };
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        if raw.trim().is_empty() {
            continue;
        }
        let (directive, rest) = raw.split_once(' ').unwrap_or((raw, ""));
        match directive {
            "quick" => parse_quick(&mut data, rest, line)?,
            "pool" => {
                if !POOL_NAMES.contains(&rest) {
                    return Err(fail(line, ChatErrorKind::UnknownPool));
                }
                if data.pool(rest).is_some() {
                    return Err(fail(line, ChatErrorKind::DuplicatePool));
                }
                data.pools.push(Pool {
                    name: rest.to_string(),
                    lines: Vec::new(),
                });
            }
            "line" => {
                let pool = data
                    .pools
                    .last_mut()
                    .ok_or_else(|| fail(line, ChatErrorKind::LineOutsidePool))?;
                if pool.lines.len() >= MAX_LINES_PER_POOL {
                    return Err(fail(line, ChatErrorKind::TooManyLines));
                }
                pool.lines.push(parse_line(rest, line)?);
            }
            _ => return Err(fail(line, ChatErrorKind::UnknownDirective)),
        }
    }
    let last = text.lines().count();
    for name in POOL_NAMES {
        if data.pool(name).is_none_or(|pool| pool.lines.is_empty()) {
            return Err(fail(last, ChatErrorKind::MissingPool(name.to_string())));
        }
    }
    Ok(data)
}

fn parse_quick(data: &mut ChatData, rest: &str, line: usize) -> Result<(), ChatError> {
    let mut parts = rest.splitn(3, ' ');
    let id = parts.next().unwrap_or("");
    let emote = parts.next().unwrap_or("");
    let text = parts.next().unwrap_or("");
    if !valid_id(id) {
        return Err(fail(line, ChatErrorKind::BadId));
    }
    if !EMOTE_NAMES.contains(&emote) {
        return Err(fail(line, ChatErrorKind::UnknownEmote));
    }
    if !valid_text(text) {
        return Err(fail(line, ChatErrorKind::BadText));
    }
    if data.quick.len() >= MAX_QUICK_MESSAGES {
        return Err(fail(line, ChatErrorKind::TooManyQuick));
    }
    if data.quick.iter().any(|entry| entry.id == id) {
        return Err(fail(line, ChatErrorKind::DuplicateId));
    }
    if data.quick.iter().any(|entry| entry.text == text) {
        return Err(fail(line, ChatErrorKind::DuplicateText));
    }
    data.quick.push(QuickEntry {
        id: id.to_string(),
        emote: emote.to_string(),
        text: text.to_string(),
    });
    Ok(())
}

pub fn write_chat(data: &ChatData) -> String {
    let mut out = String::new();
    for entry in &data.quick {
        out.push_str(&format!(
            "quick {} {} {}\n",
            entry.id, entry.emote, entry.text
        ));
    }
    for pool in &data.pools {
        out.push_str(&format!("\npool {}\n", pool.name));
        for line in &pool.lines {
            out.push_str("line ");
            if line.weight != 1 {
                out.push_str(&format!("w={} ", line.weight));
            }
            if line.cooldown != 0 {
                out.push_str(&format!("c={} ", line.cooldown));
            }
            out.push_str(&line.text);
            out.push('\n');
        }
    }
    out
}

pub fn chat_data() -> &'static ChatData {
    static DATA: OnceLock<ChatData> = OnceLock::new();
    DATA.get_or_init(|| match parse_chat(CHAT_TEXT) {
        Ok(data) => data,
        Err(error) => panic!("data/chat.sft invalide : {error}"),
    })
}

pub const CHAT_FILE: &str = "data/chat.sft";
