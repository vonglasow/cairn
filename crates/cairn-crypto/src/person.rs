//! The key of the person: 32 random bytes, written down as 24 words.

use crate::KeyError;
use bip39::{Language, Mnemonic};
use ed25519_dalek::SigningKey;

/// The key of the person, which 24 words give back.
pub struct PersonKey(pub(crate) [u8; 32]);

/// Why words give back no key.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum WordsError {
    /// Not 24 words of the list, or their check fails.
    #[error("not 24 recovery words: {0}")]
    NotTheWords(String),
}

impl PersonKey {
    /// A new key, from the random bytes of the system.
    pub fn new() -> Result<PersonKey, KeyError> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| KeyError::Random(e.to_string()))?;
        Ok(PersonKey(bytes))
    }

    /// The key the words give back.
    pub fn of_words(said: &str) -> Result<PersonKey, WordsError> {
        let said = said
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let m = Mnemonic::parse_in(Language::English, &said)
            .map_err(|e| WordsError::NotTheWords(e.to_string()))?;
        let bytes = <[u8; 32]>::try_from(m.to_entropy().as_slice())
            .map_err(|_| WordsError::NotTheWords("not 24 words".into()))?;
        Ok(PersonKey(bytes))
    }

    /// The 24 words that give the key back.
    pub fn words(&self) -> Vec<String> {
        Mnemonic::from_entropy_in(Language::English, &self.0)
            .map(|m| m.words().map(String::from).collect())
            .unwrap_or_default()
    }

    /// The public key, which says the words are the person's.
    pub fn public(&self) -> [u8; 32] {
        SigningKey::from_bytes(&self.0).verifying_key().to_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_give_the_key_back_and_other_words_none() {
        let key = PersonKey::new().unwrap();
        let words = key.words();
        assert_eq!(words.len(), 24);
        let back =
            PersonKey::of_words(&format!("  {}\n", words.join("  ").to_uppercase())).unwrap();
        assert_eq!(back.public(), key.public());
        let mut swapped = words.clone();
        swapped.swap(0, 1);
        let wrong = [
            words[..23].join(" "),
            swapped.join(" "),
            "cairn ".repeat(24),
        ];
        for w in wrong {
            assert!(
                matches!(PersonKey::of_words(&w), Err(WordsError::NotTheWords(_))),
                "{w}"
            );
        }
    }
}
