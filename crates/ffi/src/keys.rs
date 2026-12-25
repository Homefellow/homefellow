//! Where a device's keys are kept. The core takes a `KeyStore`; this layer hands it one shared handle, so the
//! session can also read the key ring (for `try_open_bundle`). On a phone the store is the app's Keychain,
//! supplied by Swift through [`Keychain`]; on a simulator or the command-line device it is the core's file store.

use std::sync::{Arc, Mutex, PoisonError};

use homefellow_core::{KeyItem, KeyStore, KeyStoreError};
use zeroize::Zeroizing;

/// One key store, shared by the core's device and this layer.
#[derive(Clone)]
pub struct SharedKeys(Arc<Mutex<Box<dyn KeyStore>>>);

impl SharedKeys {
    /// Wraps a key store.
    pub fn new(store: Box<dyn KeyStore>) -> SharedKeys {
        SharedKeys(Arc::new(Mutex::new(store)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Box<dyn KeyStore>> {
        // A panic while holding the lock leaves the store as it was; the items themselves are whole.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl std::fmt::Debug for SharedKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SharedKeys")
    }
}

impl KeyStore for SharedKeys {
    fn get(&self, item: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        self.lock().get(item)
    }
    fn put(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        self.lock().put(item, bytes)
    }
    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError> {
        self.lock().delete(item)
    }
    fn put_following(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        self.lock().put_following(item, bytes)
    }
    fn follows(&self, item: KeyItem) -> Result<bool, KeyStoreError> {
        self.lock().follows(item)
    }
}

/// Why the Keychain refused: the `OSStatus` it gave.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Error)]
pub enum KeychainError {
    /// The Keychain's own status code.
    Failed { status: i64 },
}

impl std::fmt::Display for KeychainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeychainError::Failed { status } => write!(f, "the Keychain refused: {status}"),
        }
    }
}

impl std::error::Error for KeychainError {}

impl From<uniffi::UnexpectedUniFFICallbackError> for KeychainError {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        // Swift threw something that isn't a KeychainError: treat it as the Keychain refusing.
        KeychainError::Failed { status: -1 }
    }
}

/// The phone's secure storage, implemented in Swift over the Keychain. Items are named by
/// `KeyItem::name()`; each must stay on this device, out of backups, readable after the first unlock. The one
/// exception is `recovery_key`, the household's recovery key: the core keeps it with `put_following`, and it may
/// follow the person to their other devices (synchronizable in iCloud Keychain).
#[uniffi::export(with_foreign)]
pub trait Keychain: Send + Sync {
    /// The item's bytes, or nothing if it isn't there.
    fn get(&self, name: String) -> Result<Option<Vec<u8>>, KeychainError>;
    /// Keeps the item, replacing what was there.
    fn put(&self, name: String, bytes: Vec<u8>) -> Result<(), KeychainError>;
    /// Forgets the item; forgetting one that isn't there is fine.
    fn delete(&self, name: String) -> Result<(), KeychainError>;
    /// Keeps an item that may follow the person to their other devices: only ever `recovery_key`. Replaces what
    /// was there, wherever it was kept.
    fn put_following(&self, name: String, bytes: Vec<u8>) -> Result<(), KeychainError>;
    /// Whether the item, as kept, follows the person (false if it isn't there, or stays on this device).
    fn follows(&self, name: String) -> Result<bool, KeychainError>;
}

/// The largest item read back from the Keychain: far more than any item needs, so a damaged one can't size
/// memory or be taken as a key.
const MAX_ITEM_BYTES: usize = 64 * 1024;

/// The core's `KeyStore` over a [`Keychain`].
pub struct KeychainStore(pub Arc<dyn Keychain>);

fn refused(e: KeychainError) -> KeyStoreError {
    match e {
        KeychainError::Failed { status } => KeyStoreError::Platform(status),
    }
}

impl KeyStore for KeychainStore {
    fn get(&self, item: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        match self.0.get(item.name().to_owned()).map_err(refused)? {
            None => Ok(None),
            Some(bytes) if bytes.len() > MAX_ITEM_BYTES => Err(KeyStoreError::Damaged(item)),
            Some(bytes) => Ok(Some(Zeroizing::new(bytes))),
        }
    }
    fn put(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        self.0
            .put(item.name().to_owned(), bytes.to_vec())
            .map_err(refused)
    }
    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError> {
        self.0.delete(item.name().to_owned()).map_err(refused)
    }
    fn put_following(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        if !item.follows_person() {
            return self.put(item, bytes);
        }
        self.0
            .put_following(item.name().to_owned(), bytes.to_vec())
            .map_err(refused)
    }
    fn follows(&self, item: KeyItem) -> Result<bool, KeyStoreError> {
        self.0.follows(item.name().to_owned()).map_err(refused)
    }
}
