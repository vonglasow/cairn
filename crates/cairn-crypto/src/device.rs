//! The key of a device: made once, kept in the keychain of the system.

use ed25519_dalek::SigningKey;

/// What a key cannot be made or kept for.
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    /// The keychain refused to read or to write.
    #[error("keychain: {0}")]
    Keychain(String),
    /// The keychain holds something that is not a key.
    #[error("the keychain holds no key of 32 bytes")]
    NotAKey,
    /// The key given does not open what is sealed.
    #[error("the key does not open it")]
    NotOpened,
    /// The system gave no random bytes.
    #[error("random: {0}")]
    Random(String),
}

/// Where the secret of a key is kept.
pub trait Keep {
    /// The secret kept under this name, if any.
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, KeyError>;
    /// Keeps a secret under this name.
    fn write(&self, name: &str, secret: &[u8]) -> Result<(), KeyError>;
    /// Forgets the secret kept under this name, if any.
    fn delete(&self, name: &str) -> Result<(), KeyError>;
}

impl<T: Keep + ?Sized> Keep for &T {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, KeyError> {
        (**self).read(name)
    }
    fn write(&self, name: &str, secret: &[u8]) -> Result<(), KeyError> {
        (**self).write(name, secret)
    }
    fn delete(&self, name: &str) -> Result<(), KeyError> {
        (**self).delete(name)
    }
}

type Secrets = std::collections::BTreeMap<String, Vec<u8>>;

/// All secrets in one entry of a keep, read once: one keychain prompt, not one a secret and a read.
pub struct Bundle<K> {
    keep: K,
    held: std::sync::Mutex<Option<Secrets>>,
}

const BUNDLE: &str = "secrets";

impl<K: Keep> Bundle<K> {
    /// The secrets of this keep, not read yet.
    pub const fn new(keep: K) -> Bundle<K> {
        Bundle {
            keep,
            held: std::sync::Mutex::new(None),
        }
    }

    fn with<R>(
        &self,
        f: impl FnOnce(&K, &mut Secrets) -> Result<R, KeyError>,
    ) -> Result<R, KeyError> {
        let mut held = self
            .held
            .lock()
            .map_err(|e| KeyError::Keychain(e.to_string()))?;
        if held.is_none() {
            *held = Some(unpack(&self.keep.read(BUNDLE)?.unwrap_or_default()));
        }
        f(&self.keep, held.get_or_insert_default())
    }
}

fn pack(all: &Secrets) -> Vec<u8> {
    let line = |(n, s): (&String, &Vec<u8>)| {
        let hex: String = s.iter().map(|b| format!("{b:02x}")).collect();
        format!("{n} {hex}\n")
    };
    all.iter().map(line).collect::<String>().into_bytes()
}

fn unpack(read: &[u8]) -> Secrets {
    let text = String::from_utf8_lossy(read);
    let byte = |h: &str, i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    text.lines()
        .filter_map(|l| l.split_once(' '))
        .filter_map(|(n, h)| {
            Some((
                n.to_string(),
                (0..h.len())
                    .step_by(2)
                    .map(|i| byte(h, i))
                    .collect::<Option<Vec<u8>>>()?,
            ))
        })
        .collect()
}

impl<K: Keep> Keep for Bundle<K> {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, KeyError> {
        self.with(|keep, all| {
            if let Some(s) = all.get(name) {
                return Ok(Some(s.clone()));
            }
            let Some(old) = keep.read(name)? else {
                return Ok(None);
            };
            all.insert(name.into(), old.clone());
            keep.write(BUNDLE, &pack(all))?;
            keep.delete(name)?;
            Ok(Some(old))
        })
    }

    fn write(&self, name: &str, secret: &[u8]) -> Result<(), KeyError> {
        self.with(|keep, all| {
            all.insert(name.into(), secret.to_vec());
            keep.write(BUNDLE, &pack(all))
        })
    }

    fn delete(&self, name: &str) -> Result<(), KeyError> {
        self.with(|keep, all| {
            if all.remove(name).is_some() {
                keep.write(BUNDLE, &pack(all))?;
            }
            keep.delete(name)
        })
    }
}

type Entry = Result<keyring_core::Entry, keyring_core::Error>;

/// A keychain: the one of the system, or another store of keyring.
pub struct Keychain(fn(&str) -> Entry);

/// The service the keychain files cairn's secrets under.
const SERVICE: &str = "cairn";

impl Keychain {
    /// The keychain of the system.
    pub const fn system() -> Keychain {
        Keychain(|name| keyring::Entry::new(SERVICE, name).map(|e| e.inner))
    }
}

fn refused(e: keyring_core::Error) -> KeyError {
    KeyError::Keychain(e.to_string())
}

impl Keep for Keychain {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, KeyError> {
        match (self.0)(name).map_err(refused)?.get_secret() {
            Ok(s) => Ok(Some(s)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(refused(e)),
        }
    }

    fn write(&self, name: &str, secret: &[u8]) -> Result<(), KeyError> {
        (self.0)(name)
            .and_then(|e| e.set_secret(secret))
            .map_err(refused)
    }

    fn delete(&self, name: &str) -> Result<(), KeyError> {
        match (self.0)(name).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(refused(e)),
        }
    }
}

/// A folder that keeps each secret in a file: for tests, never for a person.
pub struct Folder(pub std::path::PathBuf);

fn io(e: std::io::Error) -> KeyError {
    KeyError::Keychain(e.to_string())
}

impl Keep for Folder {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, KeyError> {
        match std::fs::read(self.0.join(name)) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(io(e)),
        }
    }

    fn write(&self, name: &str, secret: &[u8]) -> Result<(), KeyError> {
        std::fs::create_dir_all(&self.0).map_err(io)?;
        std::fs::write(self.0.join(name), secret).map_err(io)
    }

    fn delete(&self, name: &str) -> Result<(), KeyError> {
        match std::fs::remove_file(self.0.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io(e)),
            _ => Ok(()),
        }
    }
}

/// The key of this device.
pub struct DeviceKey(SigningKey);

impl DeviceKey {
    /// The key kept under this name, made and kept first when there is none.
    pub fn of(keep: &dyn Keep, name: &str) -> Result<DeviceKey, KeyError> {
        if let Some(s) = keep.read(name)? {
            let bytes: [u8; 32] = s.try_into().map_err(|_| KeyError::NotAKey)?;
            return Ok(DeviceKey(SigningKey::from_bytes(&bytes)));
        }
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| KeyError::Random(e.to_string()))?;
        keep.write(name, &bytes)?;
        Ok(DeviceKey(SigningKey::from_bytes(&bytes)))
    }

    /// The key of this secret.
    pub fn from_secret(secret: [u8; 32]) -> DeviceKey {
        DeviceKey(SigningKey::from_bytes(&secret))
    }

    /// The secret, for the endpoint that dials with it.
    pub fn secret(&self) -> [u8; 32] {
        self.0.to_bytes()
    }

    /// The signature of these bytes, which the public key checks.
    pub fn sign(&self, bytes: &[u8]) -> [u8; 64] {
        use ed25519_dalek::Signer;
        self.0.sign(bytes).to_bytes()
    }

    /// The public key other devices dial.
    pub fn public(&self) -> [u8; 32] {
        self.0.verifying_key().to_bytes()
    }
}

/// Whether the device of this public key signed these bytes.
pub fn signed(public: &[u8; 32], bytes: &[u8], signature: &[u8; 64]) -> bool {
    ed25519_dalek::VerifyingKey::from_bytes(public).is_ok_and(|k| {
        k.verify_strict(bytes, &ed25519_dalek::Signature::from_bytes(signature))
            .is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Memory(RefCell<HashMap<String, Vec<u8>>>);

    impl Keep for Memory {
        fn read(&self, name: &str) -> Result<Option<Vec<u8>>, KeyError> {
            Ok(self.0.borrow().get(name).cloned())
        }
        fn write(&self, name: &str, secret: &[u8]) -> Result<(), KeyError> {
            self.0.borrow_mut().insert(name.into(), secret.to_vec());
            Ok(())
        }
        fn delete(&self, name: &str) -> Result<(), KeyError> {
            self.0.borrow_mut().remove(name);
            Ok(())
        }
    }

    fn mock(name: &str) -> Entry {
        use keyring_core::api::CredentialStoreApi;
        static STORE: std::sync::OnceLock<std::sync::Arc<keyring_core::mock::Store>> =
            std::sync::OnceLock::new();
        STORE
            .get_or_init(|| keyring_core::mock::Store::new().unwrap())
            .build(SERVICE, name, None)
    }

    #[derive(Default)]
    struct Counted(Memory, RefCell<Vec<String>>);

    impl Keep for Counted {
        fn read(&self, name: &str) -> Result<Option<Vec<u8>>, KeyError> {
            self.1.borrow_mut().push(name.into());
            self.0.read(name)
        }
        fn write(&self, name: &str, secret: &[u8]) -> Result<(), KeyError> {
            self.0.write(name, secret)
        }
        fn delete(&self, name: &str) -> Result<(), KeyError> {
            self.0.delete(name)
        }
    }

    #[test]
    fn a_bundle_reads_the_keychain_once_and_takes_in_the_old_entries() {
        let inner = Counted::default();
        inner.write("device", b"d").unwrap();
        inner.write("group", b"g").unwrap();
        let b = Bundle::new(&inner);
        assert_eq!(b.read("device").unwrap(), Some(b"d".to_vec()));
        assert_eq!(b.read("group").unwrap(), Some(b"g".to_vec()));
        assert_eq!(b.read("device").unwrap(), Some(b"d".to_vec()));
        b.write("workspace-1", b"w").unwrap();
        b.delete("group").unwrap();
        assert_eq!(inner.0.read("device").unwrap(), None);
        inner.1.borrow_mut().clear();
        let again = Bundle::new(&inner);
        assert_eq!(again.read("device").unwrap(), Some(b"d".to_vec()));
        assert_eq!(again.read("workspace-1").unwrap(), Some(b"w".to_vec()));
        assert_eq!(again.read("group").unwrap(), None);
        assert_eq!(*inner.1.borrow(), ["secrets", "group"]);
    }

    #[test]
    fn a_keychain_keeps_the_key_and_says_what_it_refused() {
        let k = Keychain(mock);
        let made = DeviceKey::of(&k, "device").unwrap();
        assert_eq!(DeviceKey::of(&k, "device").unwrap().public(), made.public());
        let broken = Keychain(|_| Err(keyring_core::Error::NoStorageAccess("locked".into())));
        assert!(matches!(broken.read("device"), Err(KeyError::Keychain(_))));
        assert!(matches!(
            broken.write("device", b"x"),
            Err(KeyError::Keychain(_))
        ));
        let _ = Keychain::system();
    }

    #[test]
    fn a_folder_keeps_the_key_in_a_file() {
        let kept = tempfile::tempdir().unwrap();
        let dir = kept.path().join("keys");
        let k = Folder(dir.clone());
        let made = DeviceKey::of(&k, "device").unwrap();
        assert_eq!(
            DeviceKey::of(&Folder(dir.clone()), "device")
                .unwrap()
                .public(),
            made.public()
        );
        assert_eq!(k.read("other").unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, b"not a folder").unwrap();
        assert!(matches!(
            k.write("device", b"x"),
            Err(KeyError::Keychain(_))
        ));
        assert!(matches!(k.read("device"), Err(KeyError::Keychain(_))));
        std::fs::remove_file(&dir).unwrap();
    }

    #[test]
    fn a_device_key_is_made_once_and_kept() {
        let keep = Memory::default();
        let first = DeviceKey::of(&keep, "device").unwrap();
        let again = DeviceKey::of(&keep, "device").unwrap();
        assert_eq!(first.public(), again.public());
        assert_ne!(
            first.public(),
            DeviceKey::of(&keep, "other").unwrap().public()
        );
        assert_eq!(keep.read("device").unwrap(), Some(first.secret().to_vec()));
        keep.write("broken", b"short").unwrap();
        assert!(matches!(
            DeviceKey::of(&keep, "broken"),
            Err(KeyError::NotAKey)
        ));
    }
}
