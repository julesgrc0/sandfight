use crate::chain::{Digest, Seal};
use crate::council::Vote;
use crate::identity::PublicKey;
use crate::journal::Run;
use serde::{Deserialize, Serialize};
use sf_game::{GameSettings, ZoneData};
use sf_net::PeerId;
use sf_profile::Name;

pub const PROTOCOL_VERSION: u16 = 19;
pub const SKIN_BYTES: usize = 5;
pub type SkinCode = [u8; SKIN_BYTES];
pub const MAX_MESSAGE: usize = 8 * 1024 * 1024;
pub const MAX_NAME_CHARS: usize = 16;
pub const MAX_CHAT_CHARS: usize = 200;
pub const CHECKSUM_INTERVAL: u64 = 60;
pub const MAX_CATCH_UP_TICKS: u32 = 8;
pub const BUILD_GRACE_MS: u64 = 5_000;
pub const PING_INTERVAL_MS: u64 = 2_000;
pub(crate) const ZONE_SUBMIT_TAG: u8 = 5;
pub const HOST_SILENCE_MS: u64 = 15_000;

const DEFAULT_NAME: &str = "Joueur";
const FRENCH_LETTERS: &str = "éèêëàâäùûüîïôöçÉÈÊËÀÂÄÙÛÜÎÏÔÖÇ";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyPlayer {
    pub peer: PeerId,
    pub index: u8,
    pub name: String,
    pub skin: SkinCode,
    pub key: PublicKey,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectReason {
    Full,
    BadVersion,
    AlreadyStarted,
    BadKey,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub epoch: u32,
    pub first: u64,
    pub played: u64,
    pub runs: Vec<Run>,
    pub votes: Vec<Vote>,
    pub seals: Vec<Seal>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Message {
    Hello {
        version: u16,
        name: String,
        skin: SkinCode,
        key: PublicKey,
    },
    Welcome {
        index: u8,
    },
    Reject(RejectReason),
    LobbyState {
        settings: GameSettings,
        players: Vec<LobbyPlayer>,
    },
    StartBuild {
        settings: GameSettings,
        player_count: u8,
        index: u8,
        seconds: u32,
        seed: u64,
    },
    ZoneSubmit(ZoneData),
    MatchStart {
        index: u8,
        player_count: u8,
        seed: u64,
        map: Option<Vec<u8>>,
    },
    Report(Report),
    Resync {
        epoch: u32,
        seq: u64,
        writer: u8,
        seed: u64,
        state: Vec<u8>,
        digest: Digest,
    },
    Ping {
        nonce: u32,
    },
    Pong {
        nonce: u32,
    },
    Chat {
        from: u8,
        text: String,
    },
    Departed {
        player: u8,
    },
    Leave,
    SetSkin {
        skin: SkinCode,
    },
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("message trop grand")]
    TooLarge,
    #[error("message illisible")]
    Malformed,
}

pub fn encode(message: &Message) -> Vec<u8> {
    postcard::to_allocvec(message).unwrap_or_default()
}

pub(crate) fn outgoing(message: &Message) -> Vec<u8> {
    let bytes = encode(message);
    sf_profile::counter(Name::Packets, 1);
    sf_profile::counter(Name::Bytes, bytes.len() as u32);
    bytes
}

pub fn decode(bytes: &[u8]) -> Result<Message, ProtocolError> {
    if bytes.len() > MAX_MESSAGE {
        return Err(ProtocolError::TooLarge);
    }
    let (message, rest) =
        postcard::take_from_bytes::<Message>(bytes).map_err(|_| ProtocolError::Malformed)?;
    if rest.is_empty() {
        Ok(message)
    } else {
        Err(ProtocolError::Malformed)
    }
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || FRENCH_LETTERS.contains(c) || matches!(c, ' ' | '-' | '_')
}

pub fn sanitize_name(raw: &str) -> String {
    let kept: String = raw.chars().filter(|&c| is_name_char(c)).collect();
    let cut: String = kept.trim().chars().take(MAX_NAME_CHARS).collect();
    let name = cut.trim_end();
    if name.is_empty() {
        DEFAULT_NAME.to_string()
    } else {
        name.to_string()
    }
}

pub fn unique_name(wanted: &str, taken: &[&str]) -> String {
    if !taken.contains(&wanted) {
        return wanted.to_string();
    }
    (2u32..)
        .map(|number| {
            let suffix = format!(" {number}");
            let room = MAX_NAME_CHARS.saturating_sub(suffix.chars().count());
            let base: String = wanted.chars().take(room).collect();
            format!("{}{suffix}", base.trim_end())
        })
        .find(|candidate| !taken.contains(&candidate.as_str()))
        .unwrap_or_else(|| wanted.to_string())
}

pub fn sanitize_chat(raw: &str) -> String {
    let kept: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_CHAT_CHARS)
        .collect();
    kept.trim().to_string()
}
