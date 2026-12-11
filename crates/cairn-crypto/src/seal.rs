//! Sealing: the files of a workspace, its key under a password, and under the recovery words.

use crate::{KeyError, PersonKey};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use curve25519_dalek::MontgomeryPoint;
use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};

/// The key of a workspace.
pub type Key = [u8; 32];

/// What starts a sealed file.
pub const SEALED: &[u8] = b"cairn-sealed-1\n";

fn random<const N: usize>() -> Result<[u8; N], KeyError> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| KeyError::Random(e.to_string()))?;
    Ok(b)
}

/// A new key, from the random bytes of the system.
pub fn new_key() -> Result<Key, KeyError> {
    random()
}

/// The bytes sealed with the key: they open only with it.
pub fn seal(key: &Key, plain: &[u8]) -> Result<Vec<u8>, KeyError> {
    let nonce: [u8; 24] = random()?;
    let sealed = XChaCha20Poly1305::new(key.into())
        .encrypt(&XNonce::from(nonce), plain)
        .map_err(|_| KeyError::NotOpened)?;
    Ok([SEALED, &nonce, &sealed].concat())
}

/// The bytes a key sealed.
pub fn open(key: &Key, sealed: &[u8]) -> Result<Vec<u8>, KeyError> {
    let rest = sealed.strip_prefix(SEALED).ok_or(KeyError::NotOpened)?;
    let (nonce, body) = rest.split_at_checked(24).ok_or(KeyError::NotOpened)?;
    XChaCha20Poly1305::new(key.into())
        .decrypt(
            &XNonce::try_from(nonce).map_err(|_| KeyError::NotOpened)?,
            body,
        )
        .map_err(|_| KeyError::NotOpened)
}

fn of_password(password: &str, salt: &[u8]) -> Result<Key, KeyError> {
    let mut out = [0u8; 32];
    argon2::Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut out)
        .map_err(|_| KeyError::NotOpened)?;
    Ok(out)
}

/// The key sealed under a password.
pub fn by_password(key: &Key, password: &str) -> Result<Vec<u8>, KeyError> {
    let salt: [u8; 16] = random()?;
    Ok([&salt[..], &seal(&of_password(password, &salt)?, key)?].concat())
}

/// The key a password opens.
pub fn with_password(sealed: &[u8], password: &str) -> Result<Key, KeyError> {
    let (salt, rest) = sealed.split_at_checked(16).ok_or(KeyError::NotOpened)?;
    let key = open(&of_password(password, salt)?, rest)?;
    key.try_into().map_err(|_| KeyError::NotAKey)
}

fn shared(point: MontgomeryPoint, secret: &SigningKey) -> Key {
    Sha256::digest((point * secret.to_scalar()).to_bytes()).into()
}

/// The key sealed for the person whose recovery words give this public key.
pub fn by_recovery(key: &Key, public: &[u8; 32]) -> Result<Vec<u8>, KeyError> {
    let once = SigningKey::from_bytes(&random()?);
    let mine = once.verifying_key().to_montgomery().to_bytes();
    let sealed = seal(&shared(MontgomeryPoint(*public), &once), key)?;
    Ok([&mine[..], &sealed].concat())
}

impl PersonKey {
    /// The public key workspace keys are sealed for.
    pub fn sealing(&self) -> [u8; 32] {
        self.sealer().verifying_key().to_montgomery().to_bytes()
    }

    fn sealer(&self) -> SigningKey {
        SigningKey::from_bytes(
            &Sha256::digest([b"cairn sealing ".as_slice(), &self.0].concat()).into(),
        )
    }

    /// The key sealed for these words.
    pub fn unseal(&self, sealed: &[u8]) -> Result<Key, KeyError> {
        let (theirs, rest) = sealed.split_at_checked(32).ok_or(KeyError::NotOpened)?;
        let point = MontgomeryPoint(theirs.try_into().map_err(|_| KeyError::NotOpened)?);
        let key = open(&shared(point, &self.sealer()), rest)?;
        key.try_into().map_err(|_| KeyError::NotAKey)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_opens_what_it_sealed_and_nothing_else_does() {
        let (key, other) = (new_key().unwrap(), new_key().unwrap());
        let sealed = seal(&key, b"board").unwrap();
        assert!(sealed.starts_with(SEALED));
        assert_eq!(open(&key, &sealed).unwrap(), b"board");
        assert!(open(&other, &sealed).is_err());
        let by = by_password(&key, "horse").unwrap();
        assert_eq!(with_password(&by, "horse").unwrap(), key);
        assert!(with_password(&by, "house").is_err());
        let (words, stranger) = (PersonKey::new().unwrap(), PersonKey::new().unwrap());
        let kept = by_recovery(&key, &words.sealing()).unwrap();
        assert_eq!(words.unseal(&kept).unwrap(), key);
        assert!(stranger.unseal(&kept).is_err());
    }
}
