use serde::{Deserialize, Serialize};

pub const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
pub const CODE_LEN: usize = 6;
pub const PEER_PREFIX: &str = "sandfight-v1-";

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RoomCode(String);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CodeError {
    #[error("le code doit contenir 6 caractères ({0} reçus)")]
    WrongLength(usize),
    #[error("caractère invalide dans le code : {0}")]
    InvalidChar(char),
}

impl RoomCode {
    pub fn generate(entropy: u64) -> RoomCode {
        let code = (0..CODE_LEN)
            .map(|position| {
                let shift = 5 * (CODE_LEN - 1 - position);
                let index = (entropy >> shift) & 0x1F;
                char::from(CODE_ALPHABET[index as usize])
            })
            .collect();
        RoomCode(code)
    }

    pub fn parse(input: &str) -> Result<RoomCode, CodeError> {
        let normalized: Vec<char> = input
            .trim()
            .chars()
            .filter(|c| *c != ' ' && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if normalized.len() != CODE_LEN {
            return Err(CodeError::WrongLength(normalized.len()));
        }
        if let Some(invalid) = normalized
            .iter()
            .find(|c| !c.is_ascii() || !CODE_ALPHABET.contains(&(**c as u8)))
        {
            return Err(CodeError::InvalidChar(*invalid));
        }
        Ok(RoomCode(normalized.into_iter().collect()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn host_peer_id(&self) -> String {
        format!("{PEER_PREFIX}{}", self.0)
    }

    pub fn joiner_peer_id(&self, entropy: u64) -> String {
        format!("{}-{:08x}", self.host_peer_id(), entropy as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_is_msb_first() {
        assert_eq!(RoomCode::generate(0).as_str(), "AAAAAA");
        assert_eq!(RoomCode::generate(1).as_str(), "AAAAAB");
        assert_eq!(RoomCode::generate((1 << 30) - 1).as_str(), "999999");
        assert_eq!(RoomCode::generate(1 << 30).as_str(), "AAAAAA");
    }

    #[test]
    fn parse_normalizes_and_validates() {
        assert_eq!(RoomCode::parse(" abc-def ").unwrap().as_str(), "ABCDEF");
        assert_eq!(RoomCode::parse("ab cd ef").unwrap().as_str(), "ABCDEF");
        assert_eq!(RoomCode::parse("ABCDE"), Err(CodeError::WrongLength(5)));
        assert_eq!(RoomCode::parse("ABCDE0"), Err(CodeError::InvalidChar('0')));
        assert_eq!(RoomCode::parse("ABCDEI"), Err(CodeError::InvalidChar('I')));
    }

    #[test]
    fn peer_ids() {
        let code = RoomCode::parse("K7Q2PX").unwrap();
        assert_eq!(code.host_peer_id(), "sandfight-v1-K7Q2PX");
        assert_eq!(
            code.joiner_peer_id(0xDEAD_BEEF),
            "sandfight-v1-K7Q2PX-deadbeef"
        );
        assert_eq!(
            code.joiner_peer_id(0x1_0000_0001),
            "sandfight-v1-K7Q2PX-00000001"
        );
    }
}
