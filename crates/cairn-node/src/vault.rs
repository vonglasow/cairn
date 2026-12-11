//! The key of each workspace folder, which seals the documents of its board.

use crate::places::Env;
use cairn_core::refusal::{Reason, Refusal};
use cairn_crypto::{Folder, Keep, Key, KeyError, PersonKey, SEALED};
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The keys open in this process, by folder.
static OPEN: Mutex<BTreeMap<PathBuf, Key>> = Mutex::new(BTreeMap::new());

const LOCK: &str = "lock.json";

/// The keychain of the system, read once in this process.
#[cfg(not(test))]
static SYSTEM: cairn_crypto::Bundle<cairn_crypto::Keychain> =
    cairn_crypto::Bundle::new(cairn_crypto::Keychain::system());

/// The keychain of the system, or the folder CAIRN_KEYCHAIN names.
pub(crate) fn keep(env: &Env) -> Box<dyn Keep> {
    match env.vars.get("CAIRN_KEYCHAIN") {
        Some(d) if !d.is_empty() => Box::new(Folder(d.into())),
        #[cfg(test)]
        _ => Box::new(Folder(env.data.join("keys"))),
        #[cfg(not(test))]
        _ => Box::new(&SYSTEM),
    }
}

/// The key the devices of the person seal what they send with: kept in the keychain, made once.
pub(crate) fn group(env: &Env) -> Result<Key, Refusal> {
    let keep = keep(env);
    if let Some(k) = keep.read("group").map_err(failed)? {
        return k.try_into().map_err(|_| failed(KeyError::NotAKey));
    }
    let key = cairn_crypto::new_key().map_err(failed)?;
    keep.write("group", &key).map_err(failed)?;
    Ok(key)
}

/// When the key of the group was made, in ms; 0 for the first one.
pub(crate) fn group_at(env: &Env) -> u64 {
    let read = keep(env)
        .read("group-at")
        .ok()
        .flatten()
        .unwrap_or_default();
    read.try_into().map(u64::from_le_bytes).unwrap_or(0)
}

/// Makes a new key of the group, which a device removed does not have.
pub(crate) fn new_group(env: &Env, at: u64) -> Result<(), Refusal> {
    let key = cairn_crypto::new_key().map_err(failed)?;
    let keep = keep(env);
    keep.write("group", &key).map_err(failed)?;
    keep.write("group-at", &at.to_le_bytes()).map_err(failed)
}

/// Takes the key of the group another device of the person uses, unless the one here is newer.
pub(crate) fn join_group(env: &Env, key: &str, at: u64) -> Result<(), Refusal> {
    if at < group_at(env) {
        return Ok(());
    }
    let key: Key = unhex(key)
        .try_into()
        .map_err(|_| failed(KeyError::NotAKey))?;
    let keep = keep(env);
    keep.write("group", &key).map_err(failed)?;
    keep.write("group-at", &at.to_le_bytes()).map_err(failed)
}

fn failed(e: KeyError) -> Refusal {
    Refusal::new(Reason::StoreUnusable, e.to_string())
}

fn locked(folder: &Path) -> Refusal {
    Refusal::new(Reason::WorkspaceLocked, folder.display().to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .filter_map(|i| u8::from_str_radix(s.get(2 * i..2 * i + 2)?, 16).ok())
        .collect()
}

fn lock_of(folder: &Path) -> J {
    fs::read(folder.join(LOCK))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(J::Null)
}

fn name(lock: &J) -> String {
    format!("workspace-{}", lock["id"].as_str().unwrap_or_default())
}

fn cached(folder: &Path) -> Option<Key> {
    OPEN.lock().ok()?.get(folder).copied()
}

fn hold(folder: &Path, key: Key) {
    if let Ok(mut o) = OPEN.lock() {
        o.insert(folder.to_path_buf(), key);
    }
}

fn sealed(folder: &Path) -> bool {
    fs::read(folder.join("board.loro")).is_ok_and(|b| b.starts_with(SEALED))
}

/// Opens the key of a folder: kept in the keychain, or made; refused while a password locks it.
pub(crate) fn open(folder: &Path, keep: &dyn Keep) -> Result<(), Refusal> {
    let mut open = OPEN
        .lock()
        .map_err(|e| Refusal::new(Reason::StoreUnusable, e.to_string()))?;
    if open.contains_key(folder) {
        return Ok(());
    }
    let lock = lock_of(folder);
    if lock["password"].is_string() {
        return Err(locked(folder));
    }
    let key = match lock["id"].is_string() {
        true => keep.read(&name(&lock)).map_err(failed)?,
        false if sealed(folder) => None,
        false => {
            let lock = json!({"id": hex(&cairn_crypto::new_key().map_err(failed)?[..8])});
            let key = cairn_crypto::new_key().map_err(failed)?;
            keep.write(&name(&lock), &key).map_err(failed)?;
            fs::create_dir_all(folder).map_err(|e| failed(KeyError::Keychain(e.to_string())))?;
            crate::store::write(&folder.join(LOCK), lock.to_string().as_bytes())?;
            Some(key.to_vec())
        }
    };
    let key: Key = key
        .and_then(|k| k.try_into().ok())
        .ok_or_else(|| Refusal::new(Reason::StoreUnusable, "the key of this workspace is lost"))?;
    open.insert(folder.to_path_buf(), key);
    Ok(())
}

/// A document of the folder, opened with its key; none when the file is not there.
pub(crate) fn read(folder: &Path, file: &Path) -> Result<Option<Vec<u8>>, Refusal> {
    let Ok(bytes) = fs::read(file) else {
        return Ok(None);
    };
    if !bytes.starts_with(SEALED) {
        return Ok(Some(bytes));
    }
    let key = cached(folder).ok_or_else(|| locked(folder))?;
    cairn_crypto::open(&key, &bytes)
        .map(Some)
        .map_err(|e| Refusal::new(Reason::StoreUnreadable, e.to_string()))
}

/// Writes a document of the folder, sealed with its key.
pub(crate) fn write(folder: &Path, file: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    let key = cached(folder).ok_or_else(|| locked(folder))?;
    crate::store::write(file, &cairn_crypto::seal(&key, bytes).map_err(failed)?)
}

/// Sets or changes the password: the key leaves the keychain, sealed under the password and the recovery words.
pub(crate) fn set(
    folder: &Path,
    keep: &dyn Keep,
    password: &str,
    sealing: &[u8; 32],
) -> Result<(), Refusal> {
    let key = cached(folder).ok_or_else(|| locked(folder))?;
    let mut lock = lock_of(folder);
    lock["password"] = hex(&cairn_crypto::by_password(&key, password).map_err(failed)?).into();
    lock["recovery"] = hex(&cairn_crypto::by_recovery(&key, sealing).map_err(failed)?).into();
    crate::store::write(&folder.join(LOCK), lock.to_string().as_bytes())?;
    keep.delete(&name(&lock)).map_err(failed)
}

/// Seals the key again for new recovery words, when a password locks it.
pub(crate) fn reseal(folder: &Path, sealing: &[u8; 32]) -> Result<(), Refusal> {
    let (Some(key), mut lock) = (cached(folder), lock_of(folder)) else {
        return Ok(());
    };
    if lock["password"].is_string() {
        lock["recovery"] = hex(&cairn_crypto::by_recovery(&key, sealing).map_err(failed)?).into();
        crate::store::write(&folder.join(LOCK), lock.to_string().as_bytes())?;
    }
    Ok(())
}

/// Takes the password off: the key goes back to the keychain.
pub(crate) fn remove(folder: &Path, keep: &dyn Keep) -> Result<(), Refusal> {
    let key = cached(folder).ok_or_else(|| locked(folder))?;
    let mut lock = lock_of(folder);
    keep.write(&name(&lock), &key).map_err(failed)?;
    if let Some(o) = lock.as_object_mut() {
        o.remove("password");
        o.remove("recovery");
    }
    crate::store::write(&folder.join(LOCK), lock.to_string().as_bytes())
}

/// A password locks the folder.
pub(crate) fn has_password(folder: &Path) -> bool {
    lock_of(folder)["password"].is_string()
}

/// Closes the lock: the key leaves this process.
pub(crate) fn close(folder: &Path) -> Result<(), Refusal> {
    if !lock_of(folder)["password"].is_string() {
        return Err(Refusal::new(
            Reason::NoPassword,
            folder.display().to_string(),
        ));
    }
    forget(folder);
    Ok(())
}

/// Forgets the key of a folder in this process.
pub(crate) fn forget(folder: &Path) {
    if let Ok(mut o) = OPEN.lock() {
        o.remove(folder);
    }
}

/// Opens the lock with the password.
pub(crate) fn unlock(folder: &Path, password: &str) -> Result<(), Refusal> {
    let lock = lock_of(folder);
    let Some(sealed) = lock["password"].as_str() else {
        return Err(Refusal::new(
            Reason::NoPassword,
            folder.display().to_string(),
        ));
    };
    let key = cairn_crypto::with_password(&unhex(sealed), password)
        .map_err(|_| Refusal::new(Reason::WrongPassword, ""))?;
    hold(folder, key);
    Ok(())
}

/// Opens the lock with the recovery words.
pub(crate) fn recover(folder: &Path, words: &PersonKey) -> Result<(), Refusal> {
    let lock = lock_of(folder);
    let Some(sealed) = lock["recovery"].as_str() else {
        return Err(Refusal::new(
            Reason::NoPassword,
            folder.display().to_string(),
        ));
    };
    let key = words
        .unseal(&unhex(sealed))
        .map_err(|_| Refusal::new(Reason::OtherWords, ""))?;
    hold(folder, key);
    Ok(())
}
