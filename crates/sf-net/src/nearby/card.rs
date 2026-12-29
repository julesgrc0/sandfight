pub const NEARBY_VERSION: u8 = 1;

const CARD_SIZE: usize = 22;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub version: u8,
    pub name: String,
}

impl Card {
    pub fn encode(&self) -> Vec<u8> {
        let mut length = self.name.len().min(CARD_SIZE - 1);
        while !self.name.is_char_boundary(length) {
            length -= 1;
        }
        let mut bytes = vec![self.version];
        bytes.extend_from_slice(&self.name.as_bytes()[..length]);
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Card> {
        let (&version, name) = bytes.split_first()?;
        if bytes.len() > CARD_SIZE {
            return None;
        }
        Some(Card {
            version,
            name: std::str::from_utf8(name).ok()?.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str) -> Card {
        Card {
            version: NEARBY_VERSION,
            name: name.to_string(),
        }
    }

    #[test]
    fn a_card_survives_a_round_trip() {
        let card = card("Hélène");
        assert_eq!(Card::decode(&card.encode()), Some(card));
    }

    #[test]
    fn a_long_accented_name_is_cut_on_a_character_boundary() {
        let bytes = card(&"é".repeat(30)).encode();
        assert_eq!(bytes.len(), 21);
        assert_eq!(Card::decode(&bytes).unwrap().name, "é".repeat(10));
        assert_eq!(card(&"a".repeat(30)).encode().len(), 22);
    }

    #[test]
    fn unreadable_cards_are_refused() {
        assert_eq!(Card::decode(&[]), None);
        assert_eq!(Card::decode(&[1, 0xff, 0xfe]), None);
        assert_eq!(Card::decode(&[b'a'; 23]), None);
    }
}
