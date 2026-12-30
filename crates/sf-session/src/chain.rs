use crate::identity::{Identity, PublicKey, Signature, verifies};
use crate::journal::Beat;
use serde::{Deserialize, Serialize};
use sf_game::GameSettings;
use sf_net::RoomCode;
use sha2::{Digest as _, Sha256};

pub type Digest = [u8; 32];

const SEAL_DOMAIN: &[u8] = b"sandfight seal 1";

pub fn table_digest(
    settings: &GameSettings,
    seed: u64,
    map: Option<&[u8]>,
    keys: &[PublicKey],
) -> Digest {
    let table = postcard::to_allocvec(&(settings, seed, map, keys)).unwrap_or_default();
    Sha256::digest(table).into()
}

pub fn extend(digest: &Digest, beat: &Beat) -> Digest {
    let mut hasher = Sha256::new();
    hasher.update(digest);
    hasher.update(postcard::to_allocvec(beat).unwrap_or_default());
    hasher.finalize().into()
}

pub fn table_code(digest: &Digest) -> String {
    let mut entropy = [0; 8];
    entropy.copy_from_slice(&digest[..8]);
    RoomCode::generate(u64::from_le_bytes(entropy))
        .as_str()
        .to_string()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seal {
    pub author: u8,
    pub upto: u64,
    pub signature: Signature,
}

fn sealed_body(author: u8, upto: u64, digest: &Digest) -> Vec<u8> {
    [&[author][..], &upto.to_le_bytes(), digest].concat()
}

impl Seal {
    pub fn sign(identity: &Identity, author: u8, upto: u64, digest: &Digest) -> Seal {
        Seal {
            author,
            upto,
            signature: identity.sign(SEAL_DOMAIN, &sealed_body(author, upto, digest)),
        }
    }

    pub fn holds(&self, key: &PublicKey, digest: &Digest) -> bool {
        verifies(
            key,
            SEAL_DOMAIN,
            &sealed_body(self.author, self.upto, digest),
            &self.signature,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_game::{Buttons, TickInput};

    fn step(buttons: Buttons) -> Beat {
        Beat::Step(TickInput {
            buttons,
            commands: Vec::new(),
        })
    }

    #[test]
    fn the_order_of_the_beats_changes_the_digest() {
        let [left, right] = [step(Buttons::LEFT), step(Buttons::RIGHT)];
        let one = extend(&extend(&[0; 32], &left), &right);
        let other = extend(&extend(&[0; 32], &right), &left);
        assert_ne!(one, other);
        assert_eq!(one, extend(&extend(&[0; 32], &left), &right));
        assert_ne!(extend(&[1; 32], &left), extend(&[0; 32], &left));
    }

    #[test]
    fn every_part_of_the_table_counts() {
        let settings = GameSettings::default();
        let other = GameSettings {
            turn_seconds: settings.turn_seconds + 1,
            ..settings.clone()
        };
        let keys = [[1; 32], [2; 32]];
        let table = table_digest(&settings, 7, None, &keys);
        assert_eq!(table, table_digest(&settings, 7, None, &keys));
        for changed in [
            table_digest(&other, 7, None, &keys),
            table_digest(&settings, 8, None, &keys),
            table_digest(&settings, 7, Some(&[]), &keys),
            table_digest(&settings, 7, None, &[[2; 32], [1; 32]]),
        ] {
            assert_ne!(changed, table);
        }
        let code = table_code(&table);
        assert_eq!(code, RoomCode::parse(&code).unwrap().as_str());
    }

    #[test]
    fn a_seal_holds_only_for_what_was_signed() {
        let identity = Identity::from_seed([5; 32]);
        let key = identity.public();
        let seal = Seal::sign(&identity, 2, 40, &[9; 32]);
        assert!(seal.holds(&key, &[9; 32]));
        assert!(!seal.holds(&key, &[8; 32]));
        assert!(!Seal { author: 1, ..seal }.holds(&key, &[9; 32]));
        assert!(!Seal { upto: 41, ..seal }.holds(&key, &[9; 32]));
    }
}
