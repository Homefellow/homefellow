//! The backup vault: snapshots of the household, each one folder, written whole or not at all.
//!
//! ```text
//! <vault>/2026-11-28T101500.123Z/
//!     household.hfbackup        the household, sealed to its recovery code (Device::write_backup)
//!     files/000001.sealed       each photo and file with its id, sealed to the same recovery code
//!     manifest.json             what's in it, with every file's length and SHA-256
//! ```
//!
//! `write_backup` leaves out photos and files (they'd make every backup huge), so the vault keeps them beside
//! it, each in a sealed box to the household's recovery key: nothing in a snapshot opens without the 24 words,
//! so a snapshot can go to a NAS or a cloud bucket (`post_hook`) like the backup file itself. Files are numbered,
//! not named by their ids (an id is made from the contents), and the manifest holds no name: like the mailbox,
//! a snapshot says nothing about the household to whoever holds it. A household with no recovery code yet gets
//! no snapshot and a warning, never a crash.
//!
//! A snapshot is written in a staging folder beside the others and renamed into place once whole. Retention
//! keeps the newest few and the newest of each recent day, week and month, and deletes only folders that are
//! snapshots (they have a manifest).

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use homefellow_core::{Device, SyncError, MAX_FILE_BYTES};
use homefellow_protocol::copy::{open_sealed_bytes, seal_bytes_to};
use homefellow_protocol::mailbox::DAY_MS;
use homefellow_protocol::{Moment, RecoveryCode, RowId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::keystore::{make_private_dir, write_private};
use crate::{NodeError, NodeResult};

/// The manifest's name in a snapshot.
pub const MANIFEST: &str = "manifest.json";
/// The household's backup file in a snapshot.
pub const HFBACKUP: &str = "household.hfbackup";
/// The folder of sealed files in a snapshot.
pub const FILES_DIR: &str = "files";
/// What a manifest says it is.
pub const FORMAT: &str = "homefellow-node-backup/1";
/// How a household file's path in a snapshot starts.
const FILES_PREFIX: &str = "files/";
/// How the files in a snapshot are sealed.
pub const SEALED_TO_RECOVERY: &str = "recovery_key";
/// How long a post-backup hook may run before it's stopped.
pub const HOOK_TIMEOUT: Duration = Duration::from_secs(60 * 60);

const STAGING: &str = ".staging-";
/// The largest manifest read: room for hundreds of thousands of files.
const MAX_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;

/// How many snapshots are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retention {
    /// The newest ones, always.
    pub keep_last: usize,
    /// The newest of each of this many days.
    pub keep_daily: usize,
    /// The newest of each of this many weeks (Monday to Sunday, UTC).
    pub keep_weekly: usize,
    /// The newest of each of this many months.
    pub keep_monthly: usize,
}

/// Where the vault is and how it's kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultSettings {
    /// The vault's folder.
    pub dir: PathBuf,
    /// Retention.
    pub retention: Retention,
    /// A program to run after each snapshot.
    pub post_hook: Vec<String>,
}

/// One file in a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    /// Its path in the snapshot, with `/`.
    pub path: String,
    /// Its length.
    pub bytes: u64,
    /// Its SHA-256, in hex.
    pub sha256: String,
}

impl ManifestEntry {
    /// Whether it's one of the household's files (under `files/`).
    pub fn is_file(&self) -> bool {
        self.path.starts_with(FILES_PREFIX)
    }
}

/// `manifest.json`: what a snapshot holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// [`FORMAT`].
    pub format: String,
    /// When it was made.
    pub created_at: String,
    /// The household's id.
    pub household: String,
    /// The device that made it (the hub).
    pub made_by: String,
    /// How far the household's history it holds goes.
    pub position: u64,
    /// How many entries the backup file holds.
    pub records: u64,
    /// How the files under `files/` are sealed: [`SEALED_TO_RECOVERY`]. Each opens to its 16-byte id, then
    /// its contents.
    pub files_sealed_to: String,
    /// How many files it holds.
    pub files: u64,
    /// How many files the household has whose bytes the hub didn't hold when it was made.
    pub missing_files: u64,
    /// Every file in the snapshot but this one.
    pub entries: Vec<ManifestEntry>,
}

/// A snapshot written, as the console lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRecord {
    /// The snapshot's folder name.
    pub snapshot: String,
    /// When it was made.
    pub created_at: String,
    /// How far the household's history it holds goes.
    pub position: u64,
    /// How many photos and files it holds.
    pub files: u64,
    /// Count listed by the household but unavailable at snapshot time.
    #[serde(default)]
    pub missing_files: u64,
    /// Its size, all files together.
    pub bytes: u64,
    /// The backup file's SHA-256.
    pub hfbackup_sha256: String,
    /// How the post-backup hook went, once it has run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
}

/// What a backup did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupOutcome {
    /// A snapshot is in the vault.
    Written(BackupRecord),
    /// The household has no recovery code yet: nothing to seal a backup to. Nothing was written.
    NoRecoveryCode,
}

/// A snapshot in the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Its folder name.
    pub name: String,
    /// Its folder.
    pub path: PathBuf,
    /// Its manifest.
    pub manifest: Manifest,
    /// When it was made, in milliseconds.
    pub at_ms: i64,
}

/// What restoring a snapshot did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restored {
    /// The backup's position.
    pub position: u64,
    /// How many entries were new to this device.
    pub added: u64,
    /// Files put back.
    pub files_restored: u64,
    /// Files already here.
    pub files_already_here: u64,
}

/// The vault.
#[derive(Debug, Clone)]
pub struct Vault {
    settings: VaultSettings,
}

fn backup_err(m: impl Into<String>) -> NodeError {
    NodeError::Backup(m.into())
}

fn io(doing: impl Into<String>) -> impl FnOnce(std::io::Error) -> NodeError {
    let doing = doing.into();
    move |e| NodeError::io(doing, e)
}

/// The SHA-256 and length of a file, read in pieces.
pub fn sha256_file(path: &Path) -> std::io::Result<(u64, String)> {
    let mut f = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        total += n as u64;
    }
    Ok((total, hex::encode(hash.finalize())))
}

/// A snapshot's folder name for a moment: its text without colons, so every system's file names take it.
pub fn snapshot_name(at: Moment) -> String {
    at.to_text().replace(':', "")
}

impl Vault {
    /// The vault with these settings.
    pub fn new(settings: VaultSettings) -> Vault {
        Vault { settings }
    }

    /// The vault's folder.
    pub fn dir(&self) -> &Path {
        &self.settings.dir
    }

    /// The post-backup hook.
    pub fn post_hook(&self) -> &[String] {
        &self.settings.post_hook
    }

    /// Writes a snapshot of the household as `device` holds it, verifies it, and renames it into place. A
    /// household with no recovery code is [`BackupOutcome::NoRecoveryCode`], with nothing written. Retention
    /// is separate ([`Vault::prune`]).
    pub fn write(&self, device: &mut Device) -> NodeResult<BackupOutcome> {
        let Some(list) = device.members()? else {
            return Err(NodeError::NotJoined);
        };
        let Some(recovery) = list.recovery.clone() else {
            return Ok(BackupOutcome::NoRecoveryCode);
        };
        let household = device.household()?.ok_or(NodeError::NotJoined)?;
        let vault = self.dir().to_path_buf();
        make_private_dir(&vault)?;
        self.clear_staging();

        let now = Moment::now();
        let mut name = snapshot_name(now);
        let mut n = 1;
        while vault.join(&name).exists() {
            n += 1;
            name = format!("{}-{n}", snapshot_name(now));
        }
        let staging = vault.join(format!("{STAGING}{name}"));
        make_private_dir(&staging)?;
        let written = self.write_into(
            device,
            &staging,
            &recovery.sealing_key,
            Manifest {
                format: FORMAT.to_owned(),
                created_at: now.to_text(),
                household: household.to_text(),
                made_by: device.device_id()?.to_text(),
                position: 0,
                records: 0,
                files_sealed_to: SEALED_TO_RECOVERY.to_owned(),
                files: 0,
                missing_files: 0,
                entries: Vec::new(),
            },
        );
        let manifest = match written {
            Ok(Some(m)) => m,
            Ok(None) => {
                let _ = fs::remove_dir_all(&staging);
                return Ok(BackupOutcome::NoRecoveryCode);
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(e);
            }
        };
        let target = vault.join(&name);
        fs::rename(&staging, &target).map_err(io(format!("renaming {}", staging.display())))?;
        if let Ok(d) = File::open(&vault) {
            let _ = d.sync_all();
        }
        let hfbackup = manifest
            .entries
            .iter()
            .find(|e| e.path == HFBACKUP)
            .map(|e| e.sha256.clone())
            .unwrap_or_default();
        Ok(BackupOutcome::Written(BackupRecord {
            snapshot: name,
            created_at: manifest.created_at.clone(),
            position: manifest.position,
            files: manifest.files,
            missing_files: manifest.missing_files,
            bytes: manifest.entries.iter().map(|e| e.bytes).sum(),
            hfbackup_sha256: hfbackup,
            hook: None,
        }))
    }

    /// Writes the backup file, the sealed files and the manifest into `staging`. None: no recovery code after all.
    fn write_into(
        &self,
        device: &mut Device,
        staging: &Path,
        recovery_key: &homefellow_protocol::SealingPublicKey,
        mut manifest: Manifest,
    ) -> NodeResult<Option<Manifest>> {
        let hfbackup = staging.join(HFBACKUP);
        let (made, coverage) = match device.write_backup_with_coverage(&hfbackup) {
            Ok(m) => m,
            Err(SyncError::NoRecoveryCode) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        if !coverage.ready() {
            return Err(backup_err("waiting for a current, complete household copy"));
        }
        // Checked as written: its length and hash as the core made them, and its header as this household's,
        // sealed to the current recovery code, by a device that belongs.
        let (bytes, sha256) =
            sha256_file(&hfbackup).map_err(io(format!("reading {}", hfbackup.display())))?;
        if bytes != made.bytes || sha256 != made.sha256 {
            return Err(backup_err("the backup file doesn't read back as written"));
        }
        let info = device.backup_info(&hfbackup)?;
        if !(info.this_household
            && info.current_key
            && (info.maker_belongs || info.recovery_signed))
        {
            return Err(backup_err(
                "the backup file's header isn't this household's current one",
            ));
        }
        manifest.position = made.position;
        manifest.records = made.records;
        manifest.entries.push(ManifestEntry {
            path: HFBACKUP.to_owned(),
            bytes,
            sha256,
        });

        let files_dir = staging.join(FILES_DIR);
        make_private_dir(&files_dir)?;
        let rows = device
            .store()
            .rows("file", false)
            .map_err(SyncError::from)?;
        for row in rows {
            let Ok(id) = RowId::parse(&row.id) else {
                continue;
            };
            let Some(path) = device.file_path(&id) else {
                manifest.missing_files += 1;
                continue;
            };
            let contents = match read_household_file(&path, &id) {
                Some(c) => c,
                None => {
                    log_line!("warn", "file {id} is damaged here; left out of the backup");
                    manifest.missing_files += 1;
                    continue;
                }
            };
            // A file's id is 16 bytes, written as hex.
            let mut raw = [0u8; 16];
            if hex::decode_to_slice(id.to_text(), &mut raw).is_err() {
                continue;
            }
            let mut boxed = Vec::with_capacity(16 + contents.len());
            boxed.extend_from_slice(&raw);
            boxed.extend_from_slice(&contents);
            let sealed = seal_bytes_to(recovery_key, &boxed)
                .map_err(|e| backup_err(format!("sealing file {id}: {e}")))?;
            manifest.files += 1;
            let rel = format!("{FILES_PREFIX}{:06}.sealed", manifest.files);
            let out = staging.join(&rel);
            write_private(&out, &sealed).map_err(io(format!("writing {}", out.display())))?;
            manifest.entries.push(ManifestEntry {
                path: rel,
                bytes: sealed.len() as u64,
                sha256: hex::encode(Sha256::digest(&sealed)),
            });
        }
        let current = device.members()?.ok_or(NodeError::NotJoined)?;
        if current.version != coverage.list_version
            || current.key_number != coverage.key_number
            || current.recovery.as_ref().map(|code| &code.sealing_key) != Some(recovery_key)
        {
            return Err(backup_err("membership changed while sealing the files"));
        }
        let json = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| backup_err(format!("writing the manifest: {e}")))?;
        write_private(&staging.join(MANIFEST), &json)
            .map_err(io(format!("writing {}", staging.join(MANIFEST).display())))?;
        Ok(Some(manifest))
    }

    /// Deletes what a backup stopped part way left.
    fn clear_staging(&self) {
        let Ok(entries) = fs::read_dir(self.dir()) else {
            return;
        };
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with(STAGING) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }

    /// Every snapshot in the vault (folders with a manifest that reads), oldest first.
    pub fn snapshots(&self) -> NodeResult<Vec<Snapshot>> {
        let entries = match fs::read_dir(self.dir()) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                return Err(NodeError::io(
                    format!("reading {}", self.dir().display()),
                    e,
                ))
            }
        };
        let mut out = Vec::new();
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !e.path().is_dir() {
                continue;
            }
            let Ok(manifest) = read_manifest(&e.path()) else {
                continue;
            };
            let Ok(at) = Moment::parse(&manifest.created_at) else {
                continue;
            };
            out.push(Snapshot {
                name,
                path: e.path(),
                manifest,
                at_ms: at.as_millis(),
            });
        }
        out.sort_by(|a, b| a.at_ms.cmp(&b.at_ms).then(a.name.cmp(&b.name)));
        Ok(out)
    }

    /// The newest `n` snapshots as records, newest first.
    pub fn records(&self, n: usize) -> Vec<BackupRecord> {
        self.snapshots()
            .unwrap_or_default()
            .into_iter()
            .rev()
            .take(n)
            .map(|s| record_of(&s))
            .collect()
    }

    /// The snapshot named `name`, if it's one in the vault.
    pub fn snapshot(&self, name: &str) -> Option<Snapshot> {
        self.snapshots().ok()?.into_iter().find(|s| s.name == name)
    }

    /// Deletes the snapshots retention doesn't keep. Returns their names.
    pub fn prune(&self) -> NodeResult<Vec<String>> {
        let all = self.snapshots()?;
        let items: Vec<(String, i64)> = all.iter().map(|s| (s.name.clone(), s.at_ms)).collect();
        let mut keep = retention_keep(&items, &self.settings.retention);
        // A reset clock, an older writer, a short copy on a NAS, or missing
        // photos must not evict the last good generation. Prefer position to
        // wall time, verifying each candidate before relying on it.
        let mut candidates: Vec<_> = all.iter().collect();
        candidates.sort_by_key(|s| (s.manifest.missing_files == 0, s.manifest.position, s.at_ms));
        let mut protected = BTreeSet::new();
        for s in candidates.into_iter().rev() {
            if !protected.contains(&s.manifest.household)
                && verify_snapshot(&s.path).as_ref().ok() == Some(&s.manifest)
            {
                protected.insert(s.manifest.household.clone());
                keep.insert(s.name.clone());
            }
        }
        let mut gone = Vec::new();
        for s in all {
            if !protected.contains(&s.manifest.household) || keep.contains(&s.name) {
                continue;
            }
            fs::remove_dir_all(&s.path).map_err(io(format!("deleting {}", s.path.display())))?;
            gone.push(s.name);
        }
        Ok(gone)
    }
}

/// The record for a snapshot already in the vault.
pub fn record_of(s: &Snapshot) -> BackupRecord {
    BackupRecord {
        snapshot: s.name.clone(),
        created_at: s.manifest.created_at.clone(),
        position: s.manifest.position,
        files: s.manifest.files,
        missing_files: s.manifest.missing_files,
        bytes: s.manifest.entries.iter().map(|e| e.bytes).sum(),
        hfbackup_sha256: s
            .manifest
            .entries
            .iter()
            .find(|e| e.path == HFBACKUP)
            .map(|e| e.sha256.clone())
            .unwrap_or_default(),
        hook: None,
    }
}

/// A household file read from the device's folder, if it's whole: never more than a file may be, and its id
/// is its contents'.
fn read_household_file(path: &Path, id: &RowId) -> Option<Vec<u8>> {
    let f = File::open(path).ok()?;
    let mut bytes = Vec::new();
    f.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= MAX_FILE_BYTES && RowId::file(&bytes) == *id).then_some(bytes)
}

fn read_manifest(dir: &Path) -> NodeResult<Manifest> {
    let path = dir.join(MANIFEST);
    let f = File::open(&path).map_err(io(format!("reading {}", path.display())))?;
    let mut bytes = Vec::new();
    f.take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io(format!("reading {}", path.display())))?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(backup_err("the manifest is too large"));
    }
    let m: Manifest = serde_json::from_slice(&bytes)
        .map_err(|e| backup_err(format!("{} isn't a manifest: {e}", path.display())))?;
    if m.format != FORMAT {
        return Err(backup_err(format!(
            "{} is a {:?} manifest; this build reads {FORMAT:?}",
            path.display(),
            m.format
        )));
    }
    Ok(m)
}

/// A manifest path that stays inside the snapshot: relative, with no `..`.
fn inside(dir: &Path, rel: &str) -> Option<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(dir.join(p))
}

/// Checks a snapshot: its manifest reads, it holds the backup file, and every file it lists is there with the
/// length and SHA-256 it says. Needs no recovery code.
pub fn verify_snapshot(dir: &Path) -> NodeResult<Manifest> {
    let m = read_manifest(dir)?;
    if !m.entries.iter().any(|e| e.path == HFBACKUP) {
        return Err(backup_err("the snapshot has no backup file"));
    }
    if m.entries.iter().filter(|e| e.is_file()).count() as u64 != m.files {
        return Err(backup_err(
            "the manifest's count of files doesn't match its list",
        ));
    }
    if m.files_sealed_to != SEALED_TO_RECOVERY {
        return Err(backup_err(format!(
            "files sealed to {:?}, which this build can't open",
            m.files_sealed_to
        )));
    }
    for e in &m.entries {
        let path = inside(dir, &e.path)
            .ok_or_else(|| backup_err(format!("the manifest names {:?}", e.path)))?;
        let (bytes, sha) = sha256_file(&path)
            .map_err(|err| backup_err(format!("{} is missing: {err}", e.path)))?;
        if bytes != e.bytes || sha != e.sha256 {
            return Err(backup_err(format!(
                "{} isn't what the manifest says (changed or cut short)",
                e.path
            )));
        }
    }
    Ok(m)
}

/// Restores a snapshot onto `device`, which must belong to the snapshot's household: verifies it, loads the
/// backup file with the recovery code's words (`Device::load_backup`: a union, so an older backup changes
/// nothing a fuller device holds), then opens each file with the same words and puts back those not here.
pub fn restore_snapshot(dir: &Path, device: &mut Device, words: &str) -> NodeResult<Restored> {
    let m = verify_snapshot(dir)?;
    let household = device.household()?.ok_or(NodeError::NotJoined)?;
    if household.to_text() != m.household {
        return Err(backup_err("this snapshot is of another household"));
    }
    let code = RecoveryCode::parse(words).map_err(|_| backup_err("those aren't recovery words"))?;
    let loaded = device.load_backup(&dir.join(HFBACKUP), Some(words))?;
    let key = code.recovery_key();
    let files_dir = device.files_dir();
    let mut restored = Restored {
        position: loaded.position,
        added: loaded.added,
        files_restored: 0,
        files_already_here: 0,
    };
    for e in m.entries.iter().filter(|e| e.is_file()) {
        let path = inside(dir, &e.path)
            .ok_or_else(|| backup_err(format!("the manifest names {:?}", e.path)))?;
        let sealed = fs::read(&path).map_err(io(format!("reading {}", path.display())))?;
        let opened = open_sealed_bytes(&key, &sealed).map_err(|_| {
            backup_err(format!("{} doesn't open with these recovery words", e.path))
        })?;
        if opened.len() <= 16 || opened.len() - 16 > MAX_FILE_BYTES {
            return Err(backup_err(format!("{} isn't a household file", e.path)));
        }
        let mut raw = [0u8; 16];
        raw.copy_from_slice(&opened[..16]);
        let id = RowId::from_bytes(raw);
        let contents = &opened[16..];
        if RowId::file(contents) != id {
            return Err(backup_err(format!("{} isn't the file it names", e.path)));
        }
        if device.file_path(&id).is_some() {
            restored.files_already_here += 1;
            continue;
        }
        make_private_dir(&files_dir)?;
        let out = files_dir.join(id.to_text());
        write_private(&out, contents).map_err(io(format!("writing {}", out.display())))?;
        restored.files_restored += 1;
    }
    Ok(restored)
}

/// The names retention keeps among `(name, made at in ms)`: the newest `keep_last`, and the newest of each of
/// the most recent `keep_daily` days, `keep_weekly` weeks and `keep_monthly` months that have one (UTC). The
/// newest is always kept.
pub fn retention_keep(items: &[(String, i64)], r: &Retention) -> BTreeSet<String> {
    let mut newest_first: Vec<&(String, i64)> = items.iter().collect();
    newest_first.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
    let mut keep: BTreeSet<String> = newest_first
        .iter()
        .take(r.keep_last.max(1))
        .map(|(n, _)| n.clone())
        .collect();
    let day = |ms: i64| ms.div_euclid(DAY_MS);
    // 1970-01-01 was a Thursday: three days on from a Monday.
    let week = |ms: i64| (day(ms) + 3).div_euclid(7);
    let month = |ms: i64| {
        Moment::from_millis(ms)
            .map(|m| m.to_text()[..7].to_owned())
            .unwrap_or_default()
    };
    let mut by = |n: usize, bucket: &dyn Fn(i64) -> String| {
        let mut seen = BTreeSet::new();
        for (name, at) in &newest_first {
            if seen.len() >= n {
                break;
            }
            if seen.insert(bucket(*at)) {
                keep.insert(name.clone());
            }
        }
    };
    by(r.keep_daily, &|ms| day(ms).to_string());
    by(r.keep_weekly, &|ms| week(ms).to_string());
    by(r.keep_monthly, &month);
    keep
}

/// Runs the post-backup hook for `snapshot` and says how it went: `ok`, `exited with <code>`, `timed out`, or
/// why it couldn't start. Its output goes to the hub's.
pub fn run_post_hook(argv: &[String], snapshot: &Path, vault: &Path, timeout: Duration) -> String {
    let Some((program, args)) = argv.split_first() else {
        return "none".to_owned();
    };
    let mut child = match Command::new(program)
        .args(args)
        .env("HOMEFELLOW_BACKUP_SNAPSHOT", snapshot)
        .env("HOMEFELLOW_BACKUP_DIR", vault)
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return format!("couldn't start {program}: {e}"),
    };
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return "ok".to_owned(),
            Ok(Some(status)) => {
                return match status.code() {
                    Some(c) => format!("exited with {c}"),
                    None => "stopped by a signal".to_owned(),
                }
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return "timed out".to_owned();
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return format!("lost track of it: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        Moment::parse(text).unwrap().as_millis()
    }

    fn names(set: &BTreeSet<String>) -> Vec<&str> {
        set.iter().map(String::as_str).collect()
    }

    #[test]
    fn retention_keeps_the_newest_then_one_per_day_week_and_month() {
        let mut items = Vec::new();
        // Four a day for the first ten days of November 2026, then one on each of three earlier months' 15th.
        for d in 1..=10 {
            for h in [1, 7, 13, 19] {
                let t = format!("2026-11-{d:02}T{h:02}:00:00.000Z");
                items.push((t.clone(), at(&t)));
            }
        }
        for m in [
            "2026-08-15T12:00:00.000Z",
            "2026-09-15T12:00:00.000Z",
            "2026-10-15T12:00:00.000Z",
        ] {
            items.push((m.to_owned(), at(m)));
        }
        let only_last = retention_keep(
            &items,
            &Retention {
                keep_last: 2,
                keep_daily: 0,
                keep_weekly: 0,
                keep_monthly: 0,
            },
        );
        assert_eq!(
            names(&only_last),
            vec!["2026-11-10T13:00:00.000Z", "2026-11-10T19:00:00.000Z"]
        );
        let daily = retention_keep(
            &items,
            &Retention {
                keep_last: 1,
                keep_daily: 3,
                keep_weekly: 0,
                keep_monthly: 0,
            },
        );
        assert_eq!(
            names(&daily),
            vec![
                "2026-11-08T19:00:00.000Z",
                "2026-11-09T19:00:00.000Z",
                "2026-11-10T19:00:00.000Z"
            ]
        );
        // November 9 2026 is a Monday: the weeks are Nov 9–10, Nov 2–8 and Oct 26–Nov 1.
        let weekly = retention_keep(
            &items,
            &Retention {
                keep_last: 1,
                keep_daily: 0,
                keep_weekly: 3,
                keep_monthly: 0,
            },
        );
        assert_eq!(
            names(&weekly),
            vec![
                "2026-11-01T19:00:00.000Z",
                "2026-11-08T19:00:00.000Z",
                "2026-11-10T19:00:00.000Z"
            ]
        );
        let monthly = retention_keep(
            &items,
            &Retention {
                keep_last: 1,
                keep_daily: 0,
                keep_weekly: 0,
                keep_monthly: 3,
            },
        );
        assert_eq!(
            names(&monthly),
            vec![
                "2026-09-15T12:00:00.000Z",
                "2026-10-15T12:00:00.000Z",
                "2026-11-10T19:00:00.000Z"
            ]
        );
        assert!(retention_keep(&[], &monthly_policy()).is_empty());
    }

    fn monthly_policy() -> Retention {
        Retention {
            keep_last: 1,
            keep_daily: 7,
            keep_weekly: 4,
            keep_monthly: 6,
        }
    }

    /// A snapshot folder written by hand: what verify sees.
    fn fake_snapshot(dir: &Path) -> Manifest {
        fs::create_dir_all(dir.join(FILES_DIR)).unwrap();
        fs::write(dir.join(HFBACKUP), b"sealed household").unwrap();
        fs::write(dir.join("files/000001.sealed"), b"sealed photo").unwrap();
        let entry = |path: &str, bytes: &[u8]| ManifestEntry {
            path: path.to_owned(),
            bytes: bytes.len() as u64,
            sha256: hex::encode(Sha256::digest(bytes)),
        };
        let m = Manifest {
            format: FORMAT.to_owned(),
            created_at: "2026-11-28T10:15:00.000Z".to_owned(),
            household: "0123456789abcdef0123456789abcdef".to_owned(),
            made_by: "fedcba9876543210fedcba9876543210".to_owned(),
            position: 12,
            records: 12,
            files_sealed_to: SEALED_TO_RECOVERY.to_owned(),
            files: 1,
            missing_files: 0,
            entries: vec![
                entry(HFBACKUP, b"sealed household"),
                entry("files/000001.sealed", b"sealed photo"),
            ],
        };
        fs::write(dir.join(MANIFEST), serde_json::to_vec(&m).unwrap()).unwrap();
        m
    }

    #[test]
    fn verify_finds_a_changed_missing_or_escaping_file() {
        let dir = tempfile::tempdir().unwrap();
        let snap = dir.path().join("s");
        let m = fake_snapshot(&snap);
        assert_eq!(verify_snapshot(&snap).unwrap(), m);

        let mut miscounted = m.clone();
        miscounted.files = 2;
        fs::write(
            snap.join(MANIFEST),
            serde_json::to_vec(&miscounted).unwrap(),
        )
        .unwrap();
        assert!(verify_snapshot(&snap)
            .unwrap_err()
            .to_string()
            .contains("count"));
        fs::write(snap.join(MANIFEST), serde_json::to_vec(&m).unwrap()).unwrap();

        fs::write(snap.join("files/000001.sealed"), b"sealed phoTo").unwrap();
        assert!(verify_snapshot(&snap)
            .unwrap_err()
            .to_string()
            .contains("000001.sealed"));
        fs::remove_file(snap.join("files/000001.sealed")).unwrap();
        assert!(verify_snapshot(&snap)
            .unwrap_err()
            .to_string()
            .contains("missing"));

        let mut escaping = m.clone();
        escaping.entries[1].path = "../outside".to_owned();
        fs::write(snap.join(MANIFEST), serde_json::to_vec(&escaping).unwrap()).unwrap();
        assert!(verify_snapshot(&snap).is_err());

        let mut other = m.clone();
        other.format = "homefellow-node-backup/9".to_owned();
        fs::write(snap.join(MANIFEST), serde_json::to_vec(&other).unwrap()).unwrap();
        assert!(verify_snapshot(&snap)
            .unwrap_err()
            .to_string()
            .contains("/9"));

        let mut no_backup = m;
        no_backup.entries.remove(0);
        fs::write(snap.join(MANIFEST), serde_json::to_vec(&no_backup).unwrap()).unwrap();
        assert!(verify_snapshot(&snap).is_err());
    }

    #[test]
    fn prune_deletes_only_snapshots_retention_lets_go() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::new(VaultSettings {
            dir: dir.path().to_path_buf(),
            retention: Retention {
                keep_last: 2,
                keep_daily: 0,
                keep_weekly: 0,
                keep_monthly: 0,
            },
            post_hook: Vec::new(),
        });
        for (i, t) in [
            "2026-11-01T10:00:00.000Z",
            "2026-11-02T10:00:00.000Z",
            "2026-11-03T10:00:00.000Z",
        ]
        .iter()
        .enumerate()
        {
            let snap = dir.path().join(format!("snap{i}"));
            let mut m = fake_snapshot(&snap);
            m.created_at = (*t).to_owned();
            fs::write(snap.join(MANIFEST), serde_json::to_vec(&m).unwrap()).unwrap();
        }
        // Not snapshots: never touched.
        fs::create_dir_all(dir.path().join("photos-from-the-nas")).unwrap();
        fs::create_dir_all(dir.path().join(".staging-x")).unwrap();
        assert_eq!(vault.snapshots().unwrap().len(), 3);
        assert_eq!(vault.records(1)[0].snapshot, "snap2");
        assert_eq!(vault.records(1)[0].files, 1);
        assert_eq!(vault.prune().unwrap(), vec!["snap0".to_owned()]);
        assert!(dir.path().join("photos-from-the-nas").exists());
        assert!(vault.snapshot("snap1").is_some());
        assert!(vault.snapshot("snap0").is_none());
        assert!(vault.snapshot("../x").is_none());
        vault.clear_staging();
        assert!(!dir.path().join(".staging-x").exists());
    }

    #[test]
    fn an_incomplete_or_damaged_vault_copy_cannot_retire_the_last_good_one() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::new(VaultSettings {
            dir: dir.path().to_path_buf(),
            retention: Retention {
                keep_last: 1,
                keep_daily: 0,
                keep_weekly: 0,
                keep_monthly: 0,
            },
            post_hook: Vec::new(),
        });
        let old = dir.path().join("old");
        fake_snapshot(&old);
        let later = dir.path().join("recent");
        let mut m = fake_snapshot(&later);
        m.created_at = "2026-11-29T10:00:00.000Z".to_owned();
        let update =
            |m: &Manifest| fs::write(later.join(MANIFEST), serde_json::to_vec(m).unwrap()).unwrap();
        m.position -= 1;
        update(&m);
        assert!(vault.prune().unwrap().is_empty());
        m.position += 2;
        m.missing_files = 1;
        update(&m);
        assert!(vault.prune().unwrap().is_empty());
        m.missing_files = 0;
        update(&m);
        fs::write(later.join(HFBACKUP), b"short").unwrap();
        assert!(vault.prune().unwrap().is_empty());
        fs::write(later.join(HFBACKUP), b"sealed household").unwrap();
        assert_eq!(vault.prune().unwrap(), ["old"]);
    }

    #[test]
    fn snapshot_names_have_no_colons() {
        let name = snapshot_name(Moment::parse("2026-11-28T10:15:00.123Z").unwrap());
        assert_eq!(name, "2026-11-28T101500.123Z");
    }

    #[cfg(unix)]
    #[test]
    fn the_hook_runs_with_the_snapshot_named_and_is_stopped_if_it_hangs() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("seen");
        let argv: Vec<String> = [
            "sh",
            "-c",
            &format!(
                "printf '%s' \"$HOMEFELLOW_BACKUP_SNAPSHOT\" > {}",
                out.display()
            ),
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let snap = dir.path().join("2026-11-28T101500.000Z");
        assert_eq!(
            run_post_hook(&argv, &snap, dir.path(), Duration::from_secs(10)),
            "ok"
        );
        assert_eq!(fs::read_to_string(&out).unwrap(), snap.to_string_lossy());
        let fails: Vec<String> = ["sh", "-c", "exit 3"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            run_post_hook(&fails, &snap, dir.path(), Duration::from_secs(10)),
            "exited with 3"
        );
        let hangs: Vec<String> = ["sleep", "30"].iter().map(|s| s.to_string()).collect();
        assert_eq!(
            run_post_hook(&hangs, &snap, dir.path(), Duration::from_millis(200)),
            "timed out"
        );
        assert!(run_post_hook(
            &["/no/such/program".to_owned()],
            &snap,
            dir.path(),
            Duration::from_secs(1)
        )
        .starts_with("couldn't start"));
        assert_eq!(
            run_post_hook(&[], &snap, dir.path(), Duration::from_secs(1)),
            "none"
        );
    }
}
