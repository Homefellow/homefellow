//! The hub's secure storage: each [`KeyItem`] in its own file, sealed with XChaCha20-Poly1305 under a 32-byte
//! master key that lives somewhere else (a systemd credential, a Docker secret, a file on another disk).
//!
//! A phone keeps these items in its Keychain; a computer has no such thing, so the hub keeps them in files that
//! are useless without the master key. The database and the household's files beside it are **not** sealed by
//! this: the host needs full-disk encryption for those (docs/home-node.md, "What it protects").
//!
//! Each file is `HFNK`, a version byte, a random 24-byte nonce, then the sealed item. The item's name is sealed
//! in as associated data, so one item's file renamed to another's doesn't open. Files are written beside,
//! synced, then renamed over, readable only by this user (`0600`, in a `0700` folder).
//!
//! Beside the core's items it keeps the hub's own ([`HubItem`]), sealed the same way: the tunnel's iroh key, so
//! the hub's `iroh://` address stays the same across restarts and its private half is never in a plain file.
//!
//! Without a master key the hub refuses to start, unless `--dev-file-keys` asks for plain files: a throwaway
//! test hub only.

use std::fmt;
use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use homefellow_core::{KeyItem, KeyStore, KeyStoreError};
use rand_core::{OsRng, RngCore};
use zeroize::Zeroizing;

use crate::{NodeError, NodeResult};

/// The environment variable naming the master key file.
pub const MASTER_KEY_ENV: &str = "HOMEFELLOW_NODE_MASTER_KEY_FILE";
/// The credential's name under systemd's `LoadCredential=` (found in `$CREDENTIALS_DIRECTORY`).
pub const CREDENTIAL_NAME: &str = "master_key";

const MAGIC: &[u8; 4] = b"HFNK";
const FORMAT: u8 = 1;
const NONCE_BYTES: usize = 24;
const TAG_BYTES: usize = 16;
const HEADER_BYTES: usize = MAGIC.len() + 1 + NONCE_BYTES;
/// The largest item kept: far more than any item needs, so a damaged file can't size memory.
const MAX_ITEM_BYTES: usize = 64 * 1024;
/// What every item's associated data starts with, before its name.
const CONTEXT: &[u8] = b"homefellow-node/keystore/v1\n";
/// The most a master key file is read: a key in hex with spaces and a newline fits many times over.
const MAX_MASTER_FILE_BYTES: u64 = 1024;

const SEALED: &str = "sealed";
const PLAIN: &str = "plain";

/// Every item the core keeps.
const ALL_ITEMS: [KeyItem; 6] = [
    KeyItem::Identity,
    KeyItem::HouseholdKeys,
    KeyItem::RecoveryWords,
    KeyItem::RecoveryCodeInUse,
    KeyItem::RecoveryKey,
    KeyItem::PendingInvite,
];

/// A key of the hub's own, kept beside the core's items and sealed the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubItem {
    /// The tunnel's iroh secret key: the hub's `iroh://` address is its public half.
    TunnelKey,
}

impl HubItem {
    /// A stable name for its file: never one of the core's items' names.
    pub fn name(self) -> &'static str {
        match self {
            HubItem::TunnelKey => "hub-tunnel-key",
        }
    }
}

/// Every item of the hub's own.
const ALL_HUB_ITEMS: [HubItem; 1] = [HubItem::TunnelKey];

/// The 32-byte key the items are sealed with. Zeroed when dropped; never printed.
pub struct MasterKey(Zeroizing<[u8; 32]>);

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MasterKey(…)")
    }
}

impl MasterKey {
    /// A new random key.
    pub fn generate() -> MasterKey {
        let mut key = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(key.as_mut());
        MasterKey(key)
    }

    /// A key from its bytes.
    pub fn from_bytes(bytes: [u8; 32]) -> MasterKey {
        MasterKey(Zeroizing::new(bytes))
    }

    /// Reads a key file's contents: exactly 32 raw bytes, or 64 hex characters (spaces and newlines around them
    /// are fine). A key of all zeros is refused: it's a placeholder, not a key.
    pub fn parse(contents: &[u8]) -> NodeResult<MasterKey> {
        let mut key = Zeroizing::new([0u8; 32]);
        if contents.len() == 32 {
            key.copy_from_slice(contents);
        } else {
            let text = std::str::from_utf8(contents)
                .map_err(|_| bad_key_file())?
                .trim_matches(|c: char| c.is_ascii_whitespace());
            if text.len() != 64 {
                return Err(bad_key_file());
            }
            hex::decode_to_slice(text, key.as_mut()).map_err(|_| bad_key_file())?;
        }
        if key.iter().all(|b| *b == 0) {
            return Err(NodeError::MasterKey(
                "the master key is all zeros; make a random one with `homefellow-node gen-master-key`".into(),
            ));
        }
        Ok(MasterKey(key))
    }

    /// Reads the key from a file (a systemd credential, a Docker secret).
    pub fn load(path: &Path) -> NodeResult<MasterKey> {
        let file = File::open(path)
            .map_err(|e| NodeError::MasterKey(format!("can't open {}: {e}", path.display())))?;
        let mut contents = Zeroizing::new(Vec::new());
        file.take(MAX_MASTER_FILE_BYTES + 1)
            .read_to_end(&mut contents)
            .map_err(|e| NodeError::MasterKey(format!("can't read {}: {e}", path.display())))?;
        if contents.len() as u64 > MAX_MASTER_FILE_BYTES {
            return Err(bad_key_file());
        }
        MasterKey::parse(&contents)
    }

    /// Where the master key is: the file `HOMEFELLOW_NODE_MASTER_KEY_FILE` names, else the systemd credential
    /// `master_key` (`$CREDENTIALS_DIRECTORY/master_key`) if there is one.
    pub fn locate() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os(MASTER_KEY_ENV).filter(|p| !p.is_empty()) {
            return Some(PathBuf::from(p));
        }
        let dir = std::env::var_os("CREDENTIALS_DIRECTORY").filter(|p| !p.is_empty())?;
        let p = Path::new(&dir).join(CREDENTIAL_NAME);
        p.is_file().then_some(p)
    }

    /// Makes a new random key and writes it to `path` as hex, readable only by this user. Refuses to write over a
    /// file that's there: losing a master key loses the keys it sealed.
    pub fn write_new(path: &Path) -> NodeResult<MasterKey> {
        let key = MasterKey::generate();
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut f = options
            .open(path)
            .map_err(|e| NodeError::io(format!("writing {}", path.display()), e))?;
        let mut text = key.to_hex();
        text.push('\n');
        f.write_all(text.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| NodeError::io(format!("writing {}", path.display()), e))?;
        Ok(key)
    }

    /// The key as 64 hex characters.
    pub fn to_hex(&self) -> Zeroizing<String> {
        Zeroizing::new(hex::encode(self.0.as_ref()))
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(Key::from_slice(self.0.as_ref()))
    }
}

fn bad_key_file() -> NodeError {
    NodeError::MasterKey("the master key file holds neither 32 bytes nor 64 hex characters".into())
}

/// How the items are kept.
#[derive(Debug)]
pub enum KeyMode {
    /// Sealed with the master key: how a hub runs.
    Sealed(MasterKey),
    /// Plain files, for a throwaway test hub only (`--dev-file-keys`).
    DevPlainFiles,
}

impl KeyMode {
    /// The mode for this run: sealed with the master key [`MasterKey::locate`] finds, else plain files only when
    /// `dev_file_keys` asks for them; otherwise refused.
    pub fn choose(dev_file_keys: bool) -> NodeResult<KeyMode> {
        KeyMode::choose_from(MasterKey::locate(), dev_file_keys)
    }

    /// [`KeyMode::choose`] with the master key's location given.
    pub fn choose_from(located: Option<PathBuf>, dev_file_keys: bool) -> NodeResult<KeyMode> {
        match located {
            Some(path) => Ok(KeyMode::Sealed(MasterKey::load(&path)?)),
            None if dev_file_keys => Ok(KeyMode::DevPlainFiles),
            None => Err(NodeError::MasterKey(format!(
                "no master key: set {MASTER_KEY_ENV} to a file holding 32 random bytes or 64 hex characters \
                 (`homefellow-node gen-master-key <file>` makes one; systemd's LoadCredential=master_key:<file> \
                 also works), or pass --dev-file-keys for a throwaway test hub"
            ))),
        }
    }

    /// Whether this is plain files.
    pub fn is_plain(&self) -> bool {
        matches!(self, KeyMode::DevPlainFiles)
    }
}

/// The hub's [`KeyStore`]: one file per item in one folder, sealed with the master key.
pub struct EncryptedFileKeyStore {
    dir: PathBuf,
    /// None: plain files (`--dev-file-keys`).
    master: Option<MasterKey>,
}

impl fmt::Debug for EncryptedFileKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncryptedFileKeyStore")
            .field("dir", &self.dir)
            .field("sealed", &self.master.is_some())
            .finish()
    }
}

impl EncryptedFileKeyStore {
    /// Keeps items in `dir` (made if needed, readable only by this user). Refuses a folder holding items kept the
    /// other way (plain where sealing is asked, or the reverse) and sealed items that don't open with this master
    /// key, so a wrong key is said at start rather than as a damaged identity later.
    pub fn open(dir: impl AsRef<Path>, mode: KeyMode) -> NodeResult<EncryptedFileKeyStore> {
        let dir = dir.as_ref().to_path_buf();
        make_private_dir(&dir)?;
        let master = match mode {
            KeyMode::Sealed(k) => Some(k),
            KeyMode::DevPlainFiles => None,
        };
        let store = EncryptedFileKeyStore { dir, master };
        store.check()?;
        Ok(store)
    }

    /// The folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Whether items are sealed (false: `--dev-file-keys`).
    pub fn is_sealed(&self) -> bool {
        self.master.is_some()
    }

    fn check(&self) -> NodeResult<()> {
        let (other, other_says) = if self.master.is_some() {
            (
                PLAIN,
                "kept in plain files by a test hub (--dev-file-keys); keep using --dev-file-keys, or start this \
                 hub over in a new data folder",
            )
        } else {
            (
                SEALED,
                "sealed with a master key; set HOMEFELLOW_NODE_MASTER_KEY_FILE instead of --dev-file-keys",
            )
        };
        let names = ALL_ITEMS
            .iter()
            .map(|i| i.name())
            .chain(ALL_HUB_ITEMS.iter().map(|i| i.name()));
        for name in names {
            if self.path_as(name, other).exists() {
                return Err(NodeError::KeyFiles(format!(
                    "the keys in {} are {other_says}",
                    self.dir.display()
                )));
            }
            if self.master.is_some() {
                if let Err(KeyStoreError::Io(std::io::ErrorKind::InvalidData)) =
                    self.read_named(name)
                {
                    return Err(NodeError::KeyFiles(format!(
                        "{} doesn't open with this master key (a different key, or the file was changed)",
                        self.path(name).display()
                    )));
                }
            }
        }
        Ok(())
    }

    fn ext(&self) -> &'static str {
        if self.master.is_some() {
            SEALED
        } else {
            PLAIN
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.path_as(name, self.ext())
    }

    fn path_as(&self, name: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{name}.{ext}"))
    }

    /// The item named `name`, opened; `InvalidData` when it's damaged or sealed with another master key.
    fn read_named(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        let file = match File::open(self.path(name)) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let limit = match self.master {
            Some(_) => HEADER_BYTES + MAX_ITEM_BYTES + TAG_BYTES,
            None => MAX_ITEM_BYTES,
        };
        let damaged = KeyStoreError::Io(std::io::ErrorKind::InvalidData);
        let mut bytes = Zeroizing::new(Vec::new());
        file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > limit {
            return Err(damaged);
        }
        match &self.master {
            None => Ok(Some(bytes)),
            Some(key) => open_item(key, name, &bytes).map(Some).ok_or(damaged),
        }
    }

    /// Writes the item named `name`, sealed when items are.
    fn write_named(&self, name: &str, bytes: &[u8]) -> Result<(), KeyStoreError> {
        if bytes.len() > MAX_ITEM_BYTES {
            return Err(KeyStoreError::Io(std::io::ErrorKind::InvalidInput));
        }
        let contents = match &self.master {
            Some(key) => Zeroizing::new(seal_item(key, name, bytes)?),
            None => Zeroizing::new(bytes.to_vec()),
        };
        write_private(&self.path(name), &contents)?;
        Ok(())
    }

    /// One of the hub's own 32-byte secrets: the one kept, or a new random one, kept from now on (sealed with the
    /// master key, as every item is).
    pub fn hub_secret(&self, item: HubItem) -> NodeResult<Zeroizing<[u8; 32]>> {
        let path = self.path(item.name());
        let damaged = || {
            NodeError::KeyFiles(format!(
                "{} is damaged or doesn't open with this master key",
                path.display()
            ))
        };
        let reading = |e: KeyStoreError| match e {
            KeyStoreError::Io(std::io::ErrorKind::InvalidData) => damaged(),
            e => NodeError::Keys(e),
        };
        if let Some(kept) = self.read_named(item.name()).map_err(reading)? {
            let mut out = Zeroizing::new([0u8; 32]);
            if kept.len() != 32 {
                return Err(damaged());
            }
            out.copy_from_slice(&kept);
            return Ok(out);
        }
        let mut fresh = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(fresh.as_mut());
        self.write_named(item.name(), fresh.as_ref())
            .map_err(NodeError::Keys)?;
        Ok(fresh)
    }
}

/// What each item's seal is bound to: the format and the item's name.
fn associated(name: &str) -> Vec<u8> {
    let mut aad = CONTEXT.to_vec();
    aad.extend_from_slice(name.as_bytes());
    aad
}

fn seal_item(key: &MasterKey, name: &str, bytes: &[u8]) -> Result<Vec<u8>, KeyStoreError> {
    let mut nonce = [0u8; NONCE_BYTES];
    OsRng.fill_bytes(&mut nonce);
    let aad = associated(name);
    let sealed = key
        .cipher()
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: bytes,
                aad: &aad,
            },
        )
        .map_err(|_| KeyStoreError::Io(std::io::ErrorKind::InvalidInput))?;
    let mut out = Vec::with_capacity(HEADER_BYTES + sealed.len());
    out.extend_from_slice(MAGIC);
    out.push(FORMAT);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

fn open_item(key: &MasterKey, name: &str, file: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
    if file.len() < HEADER_BYTES + TAG_BYTES
        || &file[..MAGIC.len()] != MAGIC
        || file[MAGIC.len()] != FORMAT
    {
        return None;
    }
    let nonce = XNonce::from_slice(&file[MAGIC.len() + 1..HEADER_BYTES]);
    let aad = associated(name);
    key.cipher()
        .decrypt(
            nonce,
            Payload {
                msg: &file[HEADER_BYTES..],
                aad: &aad,
            },
        )
        .ok()
        .map(Zeroizing::new)
}

/// Makes `dir` (and its parents) and leaves it readable only by this user.
pub(crate) fn make_private_dir(dir: &Path) -> NodeResult<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(dir)
        .map_err(|e| NodeError::io(format!("making {}", dir.display()), e))?;
    #[cfg(unix)]
    fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))
        .map_err(|e| NodeError::io(format!("setting {}'s permissions", dir.display()), e))?;
    Ok(())
}

/// Writes `bytes` to `path` whole or not at all, readable only by this user: beside it first, synced, renamed
/// over, then the folder synced.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(".{name}.new"));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let written = (|| {
        let mut f = options.open(&tmp)?;
        // A leftover file from before keeps its old mode through `open`; set it again.
        #[cfg(unix)]
        f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
        return written;
    }
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

impl KeyStore for EncryptedFileKeyStore {
    fn get(&self, item: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        self.read_named(item.name()).map_err(|e| match e {
            KeyStoreError::Io(std::io::ErrorKind::InvalidData) => KeyStoreError::Damaged(item),
            e => e,
        })
    }

    fn put(&mut self, item: KeyItem, bytes: &[u8]) -> Result<(), KeyStoreError> {
        self.write_named(item.name(), bytes)
    }

    fn delete(&mut self, item: KeyItem) -> Result<(), KeyStoreError> {
        match fs::remove_file(self.path(item.name())) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

/// One key store shared between the household's device (which owns it, through [`KeyStore`]) and the hub's API,
/// which only reads the household keys and this device's id from it: the newest key seals each answer
/// (`hub_auth`), so a key the household moves on to is used the moment the device has it.
#[derive(Clone)]
pub struct SharedKeyStore(std::sync::Arc<std::sync::Mutex<Box<dyn KeyStore>>>);

impl fmt::Debug for SharedKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedKeyStore(…)")
    }
}

impl SharedKeyStore {
    /// Shares `inner`.
    pub fn new(inner: Box<dyn KeyStore>) -> SharedKeyStore {
        SharedKeyStore(std::sync::Arc::new(std::sync::Mutex::new(inner)))
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Box<dyn KeyStore>> {
        // Every use is one call on the store: a panic can't leave it half changed.
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// The household keys this device holds.
    pub fn key_ring(&self) -> Result<homefellow_protocol::KeyRing, KeyStoreError> {
        homefellow_core::keys::key_ring(&**self.lock())
    }
}

impl KeyStore for SharedKeyStore {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn key(byte: u8) -> MasterKey {
        MasterKey::from_bytes([byte; 32])
    }

    fn sealed(dir: &Path, byte: u8) -> EncryptedFileKeyStore {
        EncryptedFileKeyStore::open(dir, KeyMode::Sealed(key(byte))).unwrap()
    }

    #[test]
    fn items_round_trip_sealed_and_never_sit_in_plain_text() {
        let dir = tempfile::tempdir().unwrap();
        let keys = dir.path().join("keys");
        let mut store = sealed(&keys, 7);
        let secret =
            b"the Riveras' identity: 80 bytes of keys would go here, the test only needs some";
        for item in ALL_ITEMS {
            assert_eq!(store.get(item).unwrap(), None);
            store.put(item, secret).unwrap();
            assert_eq!(store.get(item).unwrap().unwrap().as_slice(), secret);
            let on_disk = fs::read(keys.join(format!("{}.sealed", item.name()))).unwrap();
            assert!(on_disk.starts_with(b"HFNK"));
            assert!(
                !on_disk
                    .windows(16)
                    .any(|w| secret.windows(16).any(|s| s == w)),
                "no run of the item is on disk as it was"
            );
        }
        // Replacing an item reseals it with a fresh nonce.
        let before = fs::read(keys.join("identity.sealed")).unwrap();
        store.put(KeyItem::Identity, secret).unwrap();
        assert_ne!(before, fs::read(keys.join("identity.sealed")).unwrap());
        // Reopened with the same key, everything reads back.
        let again = sealed(&keys, 7);
        assert_eq!(
            again
                .get(KeyItem::HouseholdKeys)
                .unwrap()
                .unwrap()
                .as_slice(),
            secret
        );
        for item in ALL_ITEMS {
            store.delete(item).unwrap();
            store.delete(item).unwrap();
            assert_eq!(store.get(item).unwrap(), None);
        }
        assert!(store.is_sealed());
        assert!(!format!("{store:?}").contains("7, 7"));
    }

    #[test]
    fn a_wrong_master_key_is_refused_at_open() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = sealed(dir.path(), 1);
        store.put(KeyItem::Identity, &[9; 80]).unwrap();
        let err = EncryptedFileKeyStore::open(dir.path(), KeyMode::Sealed(key(2))).unwrap_err();
        assert!(matches!(err, NodeError::KeyFiles(_)), "{err}");
        assert!(err
            .to_string()
            .contains("doesn't open with this master key"));
    }

    #[test]
    fn a_changed_cut_or_swapped_file_reads_as_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = sealed(dir.path(), 3);
        store.put(KeyItem::Identity, &[1; 80]).unwrap();
        store.put(KeyItem::HouseholdKeys, &[2; 36]).unwrap();
        let path = dir.path().join("identity.sealed");
        let good = fs::read(&path).unwrap();

        let mut flipped = good.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 0x01;
        fs::write(&path, &flipped).unwrap();
        assert_eq!(
            store.get(KeyItem::Identity).unwrap_err(),
            KeyStoreError::Damaged(KeyItem::Identity)
        );

        let mut nonce_changed = good.clone();
        nonce_changed[HEADER_BYTES - 1] ^= 0x80;
        fs::write(&path, &nonce_changed).unwrap();
        assert!(store.get(KeyItem::Identity).is_err());

        fs::write(&path, &good[..HEADER_BYTES + 4]).unwrap();
        assert!(store.get(KeyItem::Identity).is_err());

        fs::write(&path, vec![0u8; 80_000]).unwrap();
        assert!(store.get(KeyItem::Identity).is_err());

        // The identity's file under the household keys' name doesn't open: the name is sealed in.
        fs::write(dir.path().join("household-keys.sealed"), &good).unwrap();
        assert_eq!(
            store.get(KeyItem::HouseholdKeys).unwrap_err(),
            KeyStoreError::Damaged(KeyItem::HouseholdKeys)
        );
        // And a store opened over the tampered folder says so at once.
        assert!(EncryptedFileKeyStore::open(dir.path(), KeyMode::Sealed(key(3))).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn files_are_readable_only_by_this_user() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let keys = dir.path().join("keys");
        // A folder made too open beforehand is narrowed.
        fs::create_dir(&keys).unwrap();
        fs::set_permissions(&keys, fs::Permissions::from_mode(0o755)).unwrap();
        let mut store = sealed(&keys, 4);
        store.put(KeyItem::Identity, &[5; 80]).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&keys), 0o700);
        assert_eq!(mode(&keys.join("identity.sealed")), 0o600);
        // Nothing is left beside it.
        let names: Vec<String> = fs::read_dir(&keys)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["identity.sealed".to_owned()]);
    }

    #[test]
    fn plain_files_only_when_asked_and_never_mixed_with_sealed_ones() {
        let dir = tempfile::tempdir().unwrap();
        let missing = KeyMode::choose_from(None, false).unwrap_err();
        assert!(matches!(missing, NodeError::MasterKey(_)), "{missing}");
        assert!(missing.to_string().contains("--dev-file-keys"));
        let mode = KeyMode::choose_from(None, true).unwrap();
        assert!(mode.is_plain());

        let mut plain = EncryptedFileKeyStore::open(dir.path(), mode).unwrap();
        plain.put(KeyItem::Identity, b"plain").unwrap();
        assert_eq!(
            fs::read(dir.path().join("identity.plain")).unwrap(),
            b"plain"
        );
        assert_eq!(
            plain.get(KeyItem::Identity).unwrap().unwrap().as_slice(),
            b"plain"
        );
        assert!(!plain.is_sealed());
        // Sealed over a folder of plain keys: refused, rather than starting with no identity.
        let err = EncryptedFileKeyStore::open(dir.path(), KeyMode::Sealed(key(5))).unwrap_err();
        assert!(err.to_string().contains("plain files"), "{err}");

        let other = tempfile::tempdir().unwrap();
        sealed(other.path(), 6)
            .put(KeyItem::Identity, b"sealed")
            .unwrap();
        let err = EncryptedFileKeyStore::open(other.path(), KeyMode::DevPlainFiles).unwrap_err();
        assert!(
            err.to_string().contains("HOMEFELLOW_NODE_MASTER_KEY_FILE"),
            "{err}"
        );
    }

    #[test]
    fn master_key_files_hold_raw_bytes_or_hex() {
        let dir = tempfile::tempdir().unwrap();
        let raw = dir.path().join("raw");
        fs::write(&raw, [0xab; 32]).unwrap();
        assert_eq!(*MasterKey::load(&raw).unwrap().0, [0xab; 32]);

        let hexed = dir.path().join("hex");
        fs::write(&hexed, format!("  {}\n", "cd".repeat(32))).unwrap();
        assert_eq!(*MasterKey::load(&hexed).unwrap().0, [0xcd; 32]);
        let mode = KeyMode::choose_from(Some(hexed), false).unwrap();
        assert!(!mode.is_plain());

        for bad in [
            vec![1u8; 31],
            vec![1u8; 33],
            "zz".repeat(32).into_bytes(),
            "ab".repeat(31).into_bytes(),
            vec![0u8; 32],
            "00".repeat(32).into_bytes(),
        ] {
            assert!(MasterKey::parse(&bad).is_err(), "{bad:?}");
        }
        assert!(MasterKey::load(&dir.path().join("missing")).is_err());
        assert!(KeyMode::choose_from(Some(dir.path().join("missing")), true).is_err());
        let big = dir.path().join("big");
        fs::write(&big, vec![b'a'; 2000]).unwrap();
        assert!(MasterKey::load(&big).is_err());
        assert_eq!(format!("{:?}", key(1)), "MasterKey(…)");
    }

    #[test]
    fn a_new_master_key_file_is_private_and_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("master.key");
        let made = MasterKey::write_new(&path).unwrap();
        let read = MasterKey::load(&path).unwrap();
        assert_eq!(made.to_hex(), read.to_hex());
        assert!(MasterKey::write_new(&path).is_err());
        assert_eq!(MasterKey::load(&path).unwrap().to_hex(), made.to_hex());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn the_core_runs_on_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = sealed(&dir.path().join("keys"), 8);
        let device = homefellow_core::Device::open(
            dir.path().join("household.sqlite"),
            homefellow_core::StoreOptions::default(),
            Box::new(store),
            homefellow_core::fixed_mailbox(std::sync::Arc::new(
                homefellow_mailbox_client::HttpMailbox::new(
                    "http://127.0.0.1:9",
                    std::time::Duration::from_millis(10),
                ),
            )),
        )
        .unwrap();
        assert_eq!(device.status().unwrap(), homefellow_core::Status::NotSetUp);
    }

    #[test]
    fn the_tunnel_key_stays_the_same_sealed_and_is_never_in_plain_text() {
        let dir = tempfile::tempdir().unwrap();
        let first = sealed(dir.path(), 5)
            .hub_secret(HubItem::TunnelKey)
            .unwrap();
        let again = sealed(dir.path(), 5)
            .hub_secret(HubItem::TunnelKey)
            .unwrap();
        assert_eq!(
            *first, *again,
            "the same key, and so the same address, after a restart"
        );
        let file = fs::read(dir.path().join("hub-tunnel-key.sealed")).unwrap();
        assert_eq!(&file[..4], MAGIC);
        assert!(!file.windows(32).any(|w| w == first.as_ref()));
        // Another master key is refused when the store opens, the tunnel key's file too.
        assert!(EncryptedFileKeyStore::open(dir.path(), KeyMode::Sealed(key(6))).is_err());
        // A damaged file is said, never replaced with a new key (the address would change unseen).
        let mut changed = file.clone();
        *changed.last_mut().unwrap() ^= 1;
        fs::write(dir.path().join("hub-tunnel-key.sealed"), &changed).unwrap();
        assert!(EncryptedFileKeyStore::open(dir.path(), KeyMode::Sealed(key(5))).is_err());
        let store = EncryptedFileKeyStore {
            dir: dir.path().to_path_buf(),
            master: Some(key(5)),
        };
        assert!(matches!(
            store.hub_secret(HubItem::TunnelKey),
            Err(NodeError::KeyFiles(_))
        ));
        // A test hub's plain files keep it plain, and never beside sealed ones.
        let plain_dir = tempfile::tempdir().unwrap();
        let plain = EncryptedFileKeyStore::open(plain_dir.path(), KeyMode::DevPlainFiles).unwrap();
        let k = plain.hub_secret(HubItem::TunnelKey).unwrap();
        assert_eq!(
            fs::read(plain_dir.path().join("hub-tunnel-key.plain")).unwrap(),
            k.to_vec()
        );
        assert!(EncryptedFileKeyStore::open(plain_dir.path(), KeyMode::Sealed(key(5))).is_err());
        assert_ne!(HubItem::TunnelKey.name(), KeyItem::Identity.name());
        assert!(ALL_ITEMS
            .iter()
            .all(|i| i.name() != HubItem::TunnelKey.name()));
    }
}
