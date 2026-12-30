use ed25519_dalek::{Signature as Ed25519Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

pub type PublicKey = [u8; 32];

pub const NO_IDENTITY: &str = "Aléa indisponible : partie impossible";

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NoEntropy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signature([u8; 32], [u8; 32]);

impl Signature {
    fn of(bytes: [u8; 64]) -> Signature {
        let mut halves = ([0; 32], [0; 32]);
        halves.0.copy_from_slice(&bytes[..32]);
        halves.1.copy_from_slice(&bytes[32..]);
        Signature(halves.0, halves.1)
    }

    fn bytes(&self) -> [u8; 64] {
        let mut bytes = [0; 64];
        bytes[..32].copy_from_slice(&self.0);
        bytes[32..].copy_from_slice(&self.1);
        bytes
    }
}

pub struct Identity {
    key: SigningKey,
}

impl Identity {
    pub fn generate() -> Result<Identity, NoEntropy> {
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).map_err(|_| NoEntropy)?;
        Ok(Identity::from_seed(seed))
    }

    pub fn from_seed(seed: [u8; 32]) -> Identity {
        Identity {
            key: SigningKey::from_bytes(&seed),
        }
    }

    pub fn public(&self) -> PublicKey {
        self.key.verifying_key().to_bytes()
    }

    pub fn sign(&self, domain: &[u8], body: &[u8]) -> Signature {
        Signature::of(self.key.sign(&[domain, body].concat()).to_bytes())
    }
}

fn verifying_key(key: &PublicKey) -> Option<VerifyingKey> {
    VerifyingKey::from_bytes(key)
        .ok()
        .filter(|key| !key.is_weak())
}

pub(crate) fn is_a_key(key: &PublicKey) -> bool {
    verifying_key(key).is_some()
}

pub fn verifies(key: &PublicKey, domain: &[u8], body: &[u8], signature: &Signature) -> bool {
    verifying_key(key).is_some_and(|key| {
        let signature = Ed25519Signature::from_bytes(&signature.bytes());
        key.verify_strict(&[domain, body].concat(), &signature)
            .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOMAIN: &[u8] = b"essai 1";

    #[test]
    fn a_signature_is_checked_against_its_key_domain_and_body() {
        let identity = Identity::from_seed([3; 32]);
        let other = Identity::from_seed([4; 32]);
        let signature = identity.sign(DOMAIN, b"corps");
        let key = identity.public();
        assert!(verifies(&key, DOMAIN, b"corps", &signature));
        assert!(!verifies(&key, DOMAIN, b"corpt", &signature));
        assert!(!verifies(&key, b"essai 2", b"corps", &signature));
        assert!(!verifies(&other.public(), DOMAIN, b"corps", &signature));
        let mut bytes = signature.bytes();
        bytes[5] ^= 1;
        assert!(!verifies(&key, DOMAIN, b"corps", &Signature::of(bytes)));
    }

    #[test]
    fn a_weak_or_broken_key_is_no_key() {
        let mut neutral = [0; 32];
        neutral[0] = 1;
        assert!(!is_a_key(&neutral));
        assert!(is_a_key(&Identity::from_seed([3; 32]).public()));
        assert_ne!(
            Identity::generate().unwrap().public(),
            Identity::generate().unwrap().public()
        );
    }
}
