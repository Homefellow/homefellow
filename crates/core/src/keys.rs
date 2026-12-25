//! Keys kept outside the database: the device's signing and sealing keys, the household keys, and the recovery
//! code while it is being shown. They live in the device's secure storage (the Keychain, on an iPhone), never in
//! the database, never in a backup, and never in a log.

use std::collections::HashMap;
use std::fmt;
#[cfg(feature = "simulator-file-keys")]
use std::io::Write as _;
#[cfg(feature = "simulator-file-keys")]
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use homefellow_protocol::{DeviceId, DeviceSigningKey, HouseholdKey, KeyRing, SealingSecretKey};
use zeroize::Zeroizing;

/// One thing kept in secure storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyItem {
    /// This device's id with its signing key and sealing key.
    Identity,
    /// Every household key this device holds, by number.
    HouseholdKeys,
    /// The recovery code's words, only while they are being shown to the person who set them.
    RecoveryWords,
    /// The recovery code's words on a device recovering with them, only until it has checked the household
    /// keys it was handed against the ones adults sealed to the code.
    RecoveryCodeInUse,
    /// The household's recovery key, as its words: made when the household is started (or set since) on an
    /// adult's device, kept for good. It may follow the person to their other devices
    /// (`KeyItem::follows_person`), so a new phone of theirs can recover with no words typed.
    RecoveryKey,
    /// The invite a device joined with, while the copy left with it may still be fetched (it was cut off).
    PendingInvite,
}

impl KeyItem {
    /// A stable name, for a file or a Keychain item.
    pub fn name(self) -> &'static str {
        match self {
            KeyItem::Identity => "identity",
            KeyItem::HouseholdKeys => "household-keys",
            KeyItem::RecoveryWords => "recovery-words",
            KeyItem::RecoveryCodeInUse => "recovery-code-in-use",
            KeyItem::RecoveryKey => "recovery_key",
            KeyItem::PendingInvite => "pending-invite",
        }
    }
    /// Whether the item may follow the person to their other devices where the platform offers that (iCloud
    /// Keychain on Apple devices). Only the recovery key may; every other item stays on this device.
    pub fn follows_person(self) -> bool {
        matches!(self, KeyItem::RecoveryKey)
    }
}

/// Why secure storage failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyStoreError {
    /// Reading or writing failed underneath.
    Io(std::io::ErrorKind),
    /// What was kept doesn't read back as what's written there.
    Damaged(KeyItem),
    /// The platform's secure storage refused, with its own status code.
    Platform(i64),
}

impl fmt::Display for KeyStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyStoreError::Io(k) => write!(f, "secure storage: {k}"),
            KeyStoreError::Damaged(i) => write!(f, "secure storage: {} is damaged", i.name()),
            KeyStoreError::Platform(c) => write!(f, "secure storage refused: {c}"),
        }
    }
}

impl std::error::Error for KeyStoreError {}

impl From<std::io::Error> for KeyStoreError {
    fn from(e: std::io::Error) -> Self {
        KeyStoreError::Io(e.kind())
    }
}

/// The device's secure storage: a few named items of bytes. The app supplies the Keychain through this trait.
pub trait KeyStore: Send {
    /// The item's bytes, if it is there.
    fn get(&self, item: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError>;
    /// Keeps the item, replacing what was there, durably before returning.
    fn put(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError>;
    /// Forgets the item. Forgetting one that isn't there is fine.
    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError>;
    /// Keeps an item that may follow the person to their other devices (`KeyItem::follows_person`). A store
    /// with no such place (files, tests) keeps it like any other item.
    fn put_following(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        self.put(item, bytes)
    }
    /// Whether the item, as kept, follows the person to their other devices (the platform's own answer: the
    /// person may have that turned off). False for a store with no such place.
    fn follows(&self, item: KeyItem) -> Result<bool, KeyStoreError> {
        let _ = item;
        Ok(false)
    }
}

/// Secure storage in memory, for tests. Clones share the same items, so a test can keep one across a restart of
/// the device that owns the other.
#[derive(Clone, Default)]
pub struct MemoryKeyStore {
    items: Arc<Mutex<HashMap<KeyItem, Zeroizing<Vec<u8>>>>>,
}

impl MemoryKeyStore {
    /// An empty store.
    pub fn new() -> Self {
        MemoryKeyStore::default()
    }
    /// Every item's bytes, for a test that searches files and logs for them.
    pub fn all_secret_bytes(&self) -> Vec<Zeroizing<Vec<u8>>> {
        self.lock().values().cloned().collect()
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<KeyItem, Zeroizing<Vec<u8>>>> {
        // A panic while holding this lock can't leave a half-written item: every change is one insert or remove.
        self.items.lock().unwrap_or_else(|p| p.into_inner())
    }
}

impl fmt::Debug for MemoryKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MemoryKeyStore(…)")
    }
}

impl KeyStore for MemoryKeyStore {
    fn get(&self, item: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        Ok(self.lock().get(&item).cloned())
    }
    fn put(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        self.lock().insert(item, Zeroizing::new(bytes.to_vec()));
        Ok(())
    }
    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError> {
        self.lock().remove(&item);
        Ok(())
    }
}

/// Secure storage as plain files in one folder, readable only by this user, for the thin build's simulators.
/// Built only with the `simulator-file-keys` feature, which is off by default and which the app never enables.
///
/// **Not for real phones.** A file is not secure storage: it is copied into backups and readable by anything
/// running as this user. The app on a phone supplies the Keychain through [`KeyStore`] instead.
#[cfg(feature = "simulator-file-keys")]
#[derive(Debug, Clone)]
pub struct FileKeyStore {
    dir: PathBuf,
}

#[cfg(feature = "simulator-file-keys")]
/// The largest item a file store reads: far more than every item needs, so a damaged file can't size memory.
const MAX_ITEM_BYTES: u64 = 64 * 1024;

#[cfg(feature = "simulator-file-keys")]
impl FileKeyStore {
    /// Keeps items in `dir`, making it if needed, readable only by this user.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, KeyStoreError> {
        let dir = dir.as_ref().to_path_buf();
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&dir)?;
        // A folder that was already there gets the same.
        #[cfg(unix)]
        std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        Ok(FileKeyStore { dir })
    }
    fn path(&self, item: KeyItem) -> PathBuf {
        self.dir.join(item.name())
    }
}

#[cfg(feature = "simulator-file-keys")]
impl KeyStore for FileKeyStore {
    fn get(&self, item: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        let file = match std::fs::File::open(self.path(item)) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let mut bytes = Zeroizing::new(Vec::new());
        std::io::Read::read_to_end(
            &mut std::io::Read::take(file, MAX_ITEM_BYTES + 1),
            &mut bytes,
        )?;
        if bytes.len() as u64 > MAX_ITEM_BYTES {
            return Err(KeyStoreError::Damaged(item));
        }
        Ok(Some(bytes))
    }
    fn put(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        // Written beside, synced, then renamed over: a crash leaves the old item or the new one, never half.
        let tmp = self.dir.join(format!(".{}.new", item.name()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut f = options.open(&tmp)?;
        // A leftover file from before keeps its old mode through `open`; set it again.
        #[cfg(unix)]
        f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, self.path(item))?;
        if let Ok(d) = std::fs::File::open(&self.dir) {
            let _ = d.sync_all();
        }
        Ok(())
    }
    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError> {
        match std::fs::remove_file(self.path(item)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

/// This device's id and its two secret keys.
pub(crate) struct Identity {
    pub device: DeviceId,
    pub signing: DeviceSigningKey,
    pub sealing: SealingSecretKey,
}

impl Identity {
    pub fn generate(device: DeviceId) -> Self {
        Identity {
            device,
            signing: DeviceSigningKey::generate(),
            sealing: SealingSecretKey::generate(),
        }
    }
}

const IDENTITY_BYTES: usize = 16 + 32 + 32;
const RING_ENTRY_BYTES: usize = 4 + 32;
/// Far more household keys than a household makes (each removal makes one), so a damaged item can't size memory.
const MAX_RING_KEYS: usize = 1024;

pub(crate) fn read_identity(store: &dyn KeyStore) -> Result<Option<Identity>, KeyStoreError> {
    let Some(b) = store.get(KeyItem::Identity)? else {
        return Ok(None);
    };
    if b.len() != IDENTITY_BYTES {
        return Err(KeyStoreError::Damaged(KeyItem::Identity));
    }
    let mut id = [0u8; 16];
    id.copy_from_slice(&b[..16]);
    let mut sign = Zeroizing::new([0u8; 32]);
    sign.copy_from_slice(&b[16..48]);
    let mut seal = Zeroizing::new([0u8; 32]);
    seal.copy_from_slice(&b[48..80]);
    Ok(Some(Identity {
        device: DeviceId::from_bytes(id),
        signing: DeviceSigningKey::from_secret_bytes(&sign),
        sealing: SealingSecretKey::from_secret_bytes(&seal),
    }))
}

pub(crate) fn write_identity(
    store: &mut dyn KeyStore,
    identity: &Identity,
) -> Result<(), KeyStoreError> {
    let mut b = Zeroizing::new(Vec::with_capacity(IDENTITY_BYTES));
    b.extend_from_slice(identity.device.as_bytes());
    b.extend_from_slice(identity.signing.to_secret_bytes().as_ref());
    b.extend_from_slice(identity.sealing.to_secret_bytes().as_ref());
    store.put(KeyItem::Identity, &b)
}

/// The household keys kept in `store`: for a test that checks what a device can and can't open.
pub fn key_ring(store: &dyn KeyStore) -> Result<KeyRing, KeyStoreError> {
    read_ring(store)
}

/// The device's id and signing key kept in `store`: for a test or the harness playing a device that sends
/// what an honest one wouldn't.
pub fn device_signing_key(
    store: &dyn KeyStore,
) -> Result<Option<(DeviceId, DeviceSigningKey)>, KeyStoreError> {
    Ok(read_identity(store)?.map(|i| (i.device, i.signing)))
}

pub(crate) fn read_ring(store: &dyn KeyStore) -> Result<KeyRing, KeyStoreError> {
    let Some(b) = store.get(KeyItem::HouseholdKeys)? else {
        return Ok(KeyRing::new());
    };
    if b.len() % RING_ENTRY_BYTES != 0 || b.len() / RING_ENTRY_BYTES > MAX_RING_KEYS {
        return Err(KeyStoreError::Damaged(KeyItem::HouseholdKeys));
    }
    let mut ring = KeyRing::new();
    for chunk in b.as_chunks::<RING_ENTRY_BYTES>().0 {
        let mut n = [0u8; 4];
        n.copy_from_slice(&chunk[..4]);
        let mut key = Zeroizing::new([0u8; 32]);
        key.copy_from_slice(&chunk[4..]);
        let number = u32::from_be_bytes(n);
        if number == 0 {
            return Err(KeyStoreError::Damaged(KeyItem::HouseholdKeys));
        }
        ring.insert(HouseholdKey::from_bytes(number, &key));
    }
    Ok(ring)
}

pub(crate) fn write_ring(store: &mut dyn KeyStore, ring: &KeyRing) -> Result<(), KeyStoreError> {
    let mut b = Zeroizing::new(Vec::new());
    for k in ring.iter() {
        b.extend_from_slice(&k.number().to_be_bytes());
        b.extend_from_slice(k.secret_bytes());
    }
    store.put(KeyItem::HouseholdKeys, &b)
}

/// Forgets everything kept for this device.
pub(crate) fn forget_all(store: &mut dyn KeyStore) -> Result<(), KeyStoreError> {
    store.delete(KeyItem::RecoveryWords)?;
    store.delete(KeyItem::RecoveryCodeInUse)?;
    store.delete(KeyItem::PendingInvite)?;
    // The recovery key that followed the person stays: it's theirs, not this device's, and it is how a device
    // starting over recovers.
    store.delete(KeyItem::HouseholdKeys)?;
    store.delete(KeyItem::Identity)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trips(store: &mut dyn KeyStore) {
        assert!(read_identity(store).unwrap().is_none());
        let id = Identity::generate(DeviceId::random());
        write_identity(store, &id).unwrap();
        let back = read_identity(store).unwrap().unwrap();
        assert_eq!(back.device, id.device);
        assert_eq!(back.signing.verifying_key(), id.signing.verifying_key());
        assert_eq!(back.sealing.public_key(), id.sealing.public_key());
        let ring: KeyRing = [HouseholdKey::generate(1), HouseholdKey::generate(2)]
            .into_iter()
            .collect();
        write_ring(store, &ring).unwrap();
        let back = read_ring(store).unwrap();
        assert_eq!(
            back.iter()
                .map(|k| (k.number(), *k.secret_bytes()))
                .collect::<Vec<_>>(),
            ring.iter()
                .map(|k| (k.number(), *k.secret_bytes()))
                .collect::<Vec<_>>()
        );
        store.put(KeyItem::HouseholdKeys, &[1, 2, 3]).unwrap();
        assert_eq!(
            read_ring(store).unwrap_err(),
            KeyStoreError::Damaged(KeyItem::HouseholdKeys)
        );
        store.put(KeyItem::HouseholdKeys, &[0; 36]).unwrap();
        assert_eq!(
            read_ring(store).unwrap_err(),
            KeyStoreError::Damaged(KeyItem::HouseholdKeys)
        );
        store.put(KeyItem::Identity, &[0; 79]).unwrap();
        assert!(read_identity(store).is_err());
        forget_all(store).unwrap();
        forget_all(store).unwrap();
        assert!(read_identity(store).unwrap().is_none());
        assert_eq!(read_ring(store).unwrap().iter().count(), 0);
    }

    #[test]
    fn memory_store_keeps_and_forgets() {
        round_trips(&mut MemoryKeyStore::new());
        assert_eq!(format!("{:?}", MemoryKeyStore::new()), "MemoryKeyStore(…)");
    }

    #[cfg(feature = "simulator-file-keys")]
    #[test]
    fn file_store_keeps_and_forgets_readable_only_by_this_user() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = FileKeyStore::open(dir.path().join("keys")).unwrap();
        round_trips(&mut files);
        // A file far too big for any item is refused rather than read.
        std::fs::write(dir.path().join("keys").join("identity"), vec![0u8; 70_000]).unwrap();
        assert_eq!(
            files.get(KeyItem::Identity).unwrap_err(),
            KeyStoreError::Damaged(KeyItem::Identity)
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            files.put(KeyItem::Identity, &[1; 80]).unwrap();
            let mode =
                |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&dir.path().join("keys")), 0o700);
            assert_eq!(mode(&dir.path().join("keys").join("identity")), 0o600);
        }
    }
}
