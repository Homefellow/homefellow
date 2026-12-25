//! Files (formats sections 2, 10 and 11; schema.md `file`): a photo added on one device reaches the others. Its
//! id is made from its contents; it's kept in a folder beside the database, sealed with the household's current
//! key and stored at the mailbox under the blind address made with the household's first key; the `file` row
//! goes through the door like any other. Every step can be stopped and done again.
//!
//! A device that joins late, or recovers, holds every household key so far (the welcome package and the
//! recovery change carry them all), so it opens a file sealed under any earlier key, and finds it at the same
//! address, which is always made with key 1.

use std::fmt;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use homefellow_protocol::mailbox::{GetFile, PutFile, SealedFile};
use homefellow_protocol::{Error, MailboxError, RowId, Value};

use super::{Device, SyncError, SyncResult};
use crate::edits::Done;
use crate::save::{SaveOptions, Who, Write};

/// The largest file a device adds or takes: 10 MB, well within the mailbox's limit once sealed.
pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
/// What sealing adds: the nonce and the tag.
const SEAL_OVERHEAD: usize = 24 + 16;
/// The most files one call sends or fetches, so a long list is worked through over several calls.
const MAX_PER_CALL: usize = 20;
/// Where a file waiting to be sent is remembered, by id, in the store's local settings.
const TO_SEND: &str = "files.send.";
/// Where a file that couldn't be fetched is remembered, so it's tried after the others next time.
const FAILED: &str = "files.failed.";

/// The checked contents and the identity and kind derived from them stay
/// together through the save, including when the file is already here.
struct NewFile<'a> {
    id: RowId,
    kind: Value,
    contents: &'a [u8],
}

/// Why a file couldn't be added, sent or fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileProblem {
    /// A file with nothing in it.
    Empty,
    /// Larger than [`MAX_FILE_BYTES`], or a sealed file larger than such a file sealed.
    TooLarge { limit: usize },
    /// A kind that's blank or longer than 64 bytes.
    BadKind,
    /// The contents fetched (or found in the folder) aren't the file named: wrong, cut short or tampered with.
    Damaged,
    /// A file this device was to send isn't in its folder any more.
    NotHeld,
    /// The folder beside the database failed.
    Folder(std::io::ErrorKind),
    /// Sealed with a household key this device doesn't hold.
    MissingKey(u32),
}

impl fmt::Display for FileProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileProblem::Empty => f.write_str("the file is empty"),
            FileProblem::TooLarge { limit } => write!(f, "larger than {limit} bytes"),
            FileProblem::BadKind => f.write_str("a file's kind is 1 to 64 bytes"),
            FileProblem::Damaged => f.write_str("the contents aren't the file named"),
            FileProblem::NotHeld => f.write_str("the file isn't on this device"),
            FileProblem::Folder(k) => write!(f, "the files folder: {k:?}"),
            FileProblem::MissingKey(n) => {
                write!(f, "sealed with household key {n}, which isn't held")
            }
        }
    }
}

impl std::error::Error for FileProblem {}

fn folder(e: std::io::Error) -> SyncError {
    SyncError::File(FileProblem::Folder(e.kind()))
}

/// What `send_files` did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesSent {
    /// Files the mailbox now holds.
    pub sent: Vec<RowId>,
    /// Files still to send: call again later (no answer, or more than one call sends).
    pub waiting: Vec<RowId>,
    /// Files that couldn't be sent, each with why; they're tried again next time.
    pub failed: Vec<(RowId, FileProblem)>,
}

/// What `fetch_files` did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesFetched {
    /// Files now in this device's folder.
    pub fetched: Vec<RowId>,
    /// Files not at the mailbox yet (the device that added them hasn't sent them), or not reached this time.
    pub waiting: Vec<RowId>,
    /// Files that couldn't be taken, each with why; they're tried again next time.
    pub failed: Vec<(RowId, FileProblem)>,
}

/// Writes a file whole or not at all: to a part file first, synced, then renamed over the name, and the folder
/// synced. A part file left by a stop is written over next time.
fn write_whole(dir: &Path, id: &RowId, contents: &[u8]) -> SyncResult<PathBuf> {
    std::fs::create_dir_all(dir).map_err(folder)?;
    let path = dir.join(id.to_text());
    let part = dir.join(format!("{}.part", id.to_text()));
    let mut f = std::fs::File::create(&part).map_err(folder)?;
    f.write_all(contents).map_err(folder)?;
    f.sync_all().map_err(folder)?;
    drop(f);
    std::fs::rename(&part, &path).map_err(folder)?;
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(path)
}

/// Writes a sealed file handed over side by side, whole or not at all.
pub(super) fn write_sealed(path: &Path, bytes: &[u8]) -> SyncResult<()> {
    let part = path.with_extension("near-part");
    let written = (|| {
        let mut f = std::fs::File::create(&part).map_err(folder)?;
        f.write_all(bytes).map_err(folder)?;
        f.sync_all().map_err(folder)?;
        std::fs::rename(&part, path).map_err(folder)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

/// Reads a sealed file that arrived side by side: never more than a sealed file may be.
pub(super) fn near_file_limit() -> u64 {
    (MAX_FILE_BYTES as u64)
        .saturating_mul(4)
        .div_ceil(3)
        .saturating_add(64 * 1024)
}

pub(super) fn read_bounded(path: &Path) -> SyncResult<Vec<u8>> {
    let limit = near_file_limit();
    let f = std::fs::File::open(path).map_err(folder)?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(f, limit + 1), &mut bytes)
        .map_err(folder)?;
    if bytes.len() as u64 > limit {
        return Err(SyncError::File(FileProblem::TooLarge {
            limit: MAX_FILE_BYTES,
        }));
    }
    Ok(bytes)
}

/// Reads a held file, checking it is the file named. Never reads more than a file may be.
fn read_held(path: &Path, id: &RowId) -> SyncResult<Option<Vec<u8>>> {
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(folder(e)),
    };
    if meta.len() > MAX_FILE_BYTES as u64 {
        return Err(SyncError::File(FileProblem::Damaged));
    }
    let bytes = std::fs::read(path).map_err(folder)?;
    if RowId::file(&bytes) != *id {
        return Err(SyncError::File(FileProblem::Damaged));
    }
    Ok(Some(bytes))
}

impl Device {
    /// The folder this device keeps files in, beside its database: `household.sqlite` keeps them in
    /// `household.files`.
    pub fn files_dir(&self) -> PathBuf {
        self.path.with_extension("files")
    }

    /// Lets go of the files held here whose row is marked gone (the photo of something deleted): they go from the
    /// phone. A file whose row hasn't arrived yet is kept.
    pub fn forget_gone_files(&self) -> SyncResult<usize> {
        let gone = self
            .store
            .query_rows(r#"SELECT "id" FROM "file" WHERE "gone" = 1"#, &[])?;
        let mut n = 0;
        for id in gone
            .iter()
            .filter_map(|r| r.first().and_then(crate::home::row_id_of))
        {
            if let Some(p) = self.file_path(&id) {
                if std::fs::remove_file(p).is_ok() {
                    n += 1;
                }
            }
        }
        Ok(n)
    }

    /// Where a file is on this device, if it's held.
    pub fn file_path(&self, id: &RowId) -> Option<PathBuf> {
        let p = self.files_dir().join(id.to_text());
        p.is_file().then_some(p)
    }

    fn check_new_file<'a>(contents: &'a [u8], kind: &str) -> SyncResult<NewFile<'a>> {
        if contents.is_empty() {
            return Err(SyncError::File(FileProblem::Empty));
        }
        if contents.len() > MAX_FILE_BYTES {
            return Err(SyncError::File(FileProblem::TooLarge {
                limit: MAX_FILE_BYTES,
            }));
        }
        let kind = kind.trim();
        if kind.is_empty() || kind.len() > 64 {
            return Err(SyncError::File(FileProblem::BadKind));
        }
        Ok(NewFile {
            id: RowId::file(contents),
            kind: Value::text(kind),
            contents,
        })
    }

    /// Keeps a file that arrived from another device, checked to be the file named.
    pub(super) fn keep_file(&self, id: &RowId, contents: &[u8]) -> SyncResult<()> {
        if RowId::file(contents) != *id || contents.len() > MAX_FILE_BYTES {
            return Err(SyncError::File(FileProblem::Damaged));
        }
        self.keep(id, contents)
    }

    /// Keeps the file in the folder (unless the same file is there already).
    fn keep(&self, id: &RowId, contents: &[u8]) -> SyncResult<()> {
        let path = self.files_dir().join(id.to_text());
        match read_held(&path, id) {
            Ok(Some(_)) => Ok(()),
            // Missing, or damaged on disk: written again.
            Ok(None) | Err(SyncError::File(FileProblem::Damaged)) => {
                write_whole(&self.files_dir(), id, contents).map(|_| ())
            }
            Err(e) => Err(e),
        }
    }

    /// Adds a file (a photo): kept in the folder, its `file` row saved through the door, and remembered to send
    /// in the same transaction. The same photo added twice is one file and one row. Call `send_files` (after
    /// `sync`) to store it at the mailbox. Only the save token of `opts` is used.
    pub fn add_file(
        &mut self,
        by: &RowId,
        contents: &[u8],
        kind: &str,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        let file = Self::check_new_file(contents, kind)?;
        if let Some(saved) = self.store.repeated(opts)? {
            return Ok(Done::from_saved(file.id, &saved));
        }
        self.save_file(by, file, Vec::new(), None, opts)
    }

    /// Adds a photo and makes it an entity's picture, in one entry, so one undo takes both back.
    pub fn set_photo(
        &mut self,
        by: &RowId,
        entity: &RowId,
        contents: &[u8],
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        self.set_photo_if(by, entity, contents, None, opts)
    }

    /// Replacing an existing portrait from an editor requires the revision
    /// it showed. Initial setup and older commands omit that comparison.
    pub fn set_photo_if(
        &mut self,
        by: &RowId,
        entity: &RowId,
        contents: &[u8],
        revision: Option<&str>,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        let file = Self::check_new_file(contents, "photo")?;
        if let Some(saved) = self.store.repeated(opts)? {
            return Ok(Done::from_saved(entity.clone(), &saved));
        }
        self.store.need_entity(entity, None)?;
        let picture = Write::set(
            "entity",
            entity.clone(),
            [("picture", Value::from(&file.id))],
        );
        let reviewed = revision.map(|expected| (entity, expected));
        let mut done = self.save_file(by, file, vec![picture], reviewed, opts)?;
        done.id = entity.clone();
        Ok(done)
    }

    /// Picks a photo into a collection from its proof's bytes (a downscaled copy, at most
    /// [`crate::photos::PHOTO_PICK_MAX_BYTES`]): the proof kept as a household file, its `file` row and the pick
    /// saved in one entry, and the file remembered to send. The pick's reference is `file:<id>` unless `new` names
    /// one kept elsewhere (`immich:<asset>`), whose proof this then is. The same photo picked on two phones is one
    /// file and one pick. Everything is checked (who may pick, the collection, the size, how many it holds) before
    /// the proof is written to the folder. Only the save token of `opts` is used.
    pub fn add_photo_pick_file(
        &mut self,
        by: &RowId,
        collection: &RowId,
        contents: &[u8],
        new: &crate::photos::NewPhotoPick,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        let file = Self::check_new_file(contents, "photo")?;
        let key = match new.ref_key.as_deref().filter(|k| !k.trim().is_empty()) {
            Some(k) => crate::photos::ref_key(k),
            None => Some(crate::photos::file_ref_key(&file.id)),
        };
        if let Some(saved) = self.store.repeated(opts)? {
            let id = key.map_or(file.id, |k| crate::photos::pick_id(collection, &k));
            return Ok(Done::from_saved(id, &saved));
        }
        let (id, pick) =
            self.store
                .plan_photo_pick(collection, new, Some((&file.id, contents.len())))?;
        let mut done = self.save_file(by, file, pick.into_iter().collect(), None, opts)?;
        done.id = id;
        Ok(done)
    }

    // Callers check their token before keeping bytes or looking up the
    // current picture. The file, any linked change and the upload marker
    // share one delivery even when this is a duplicate on this device.
    fn save_file(
        &mut self,
        by: &RowId,
        file: NewFile<'_>,
        mut writes: Vec<Write>,
        reviewed: Option<(&RowId, &str)>,
        opts: &SaveOptions,
    ) -> SyncResult<Done> {
        let check = |conn: &rusqlite::Connection| {
            if let Some((entity, expected)) = reviewed {
                crate::home::check_revision(conn, entity, expected)?;
            }
            Ok(())
        };
        // Reject a stale editor before keeping the bytes. Recheck inside
        // the transaction in case another device synced during file IO.
        check(&self.store.conn)?;
        let id = &file.id;
        self.keep(id, file.contents)?;
        let (size, kind) = (file.contents.len(), file.kind);
        if !self.store.live("file", id)? {
            let size = Value::number(i64::try_from(size).unwrap_or(i64::MAX))
                .map_err(SyncError::Protocol)?;
            writes.insert(
                0,
                Write::add_with_id("file", id.clone(), [("kind", kind), ("size", size)]),
            );
        }
        let mark = (format!("{TO_SEND}{}", id.to_text()), "1".to_owned());
        let opts = SaveOptions {
            token: opts.token.clone(),
            local: Some(mark),
        };
        if writes.is_empty() {
            return Ok(self.store.unchanged(id.clone(), &opts)?);
        }
        // A repeated token saves nothing: its first save remembered the file to send, unless it was sent since.
        let saved = self
            .store
            .save_add_if(Who::person(by.clone()), writes, &opts, check)?;
        Ok(Done::from_saved(id.clone(), &saved))
    }

    /// The files this device is to send, by id.
    fn to_send(&self) -> SyncResult<Vec<RowId>> {
        let rows = self.store.query_rows(
            r#"SELECT "name" FROM "setting" WHERE "name" >= ?1 AND "name" < ?2 ORDER BY "name""#,
            &[
                Value::text(TO_SEND),
                Value::text(&format!("{}\u{10FFFF}", TO_SEND)),
            ],
        )?;
        Ok(rows
            .iter()
            .filter_map(|r| {
                r.first()
                    .and_then(|v| v.as_text())
                    .and_then(|n| n.strip_prefix(TO_SEND))
                    .and_then(|i| RowId::parse(i).ok())
            })
            .collect())
    }

    /// Stores at the mailbox the files this device added and hasn't sent, sealed with the household's current
    /// key. Stops quietly when there's no answer: what's left is in `waiting`. Sending one twice is harmless:
    /// the mailbox keeps the first.
    pub fn send_files(&mut self) -> SyncResult<FilesSent> {
        self.ready()?;
        let mut report = FilesSent::default();
        let ids = self.to_send()?;
        let mut tried = 0;
        for (n, id) in ids.iter().enumerate() {
            if tried >= MAX_PER_CALL {
                report.waiting.push(id.clone());
                continue;
            }
            // One file missing or damaged in the folder doesn't hold up the others; it's reported, and tried
            // again next time (adding it again puts it back).
            let contents = match read_held(&self.files_dir().join(id.to_text()), id) {
                Ok(Some(c)) => c,
                Ok(None) => {
                    report.failed.push((id.clone(), FileProblem::NotHeld));
                    continue;
                }
                Err(SyncError::File(p)) => {
                    report.failed.push((id.clone(), p));
                    continue;
                }
                Err(e) => return Err(e),
            };
            tried += 1;
            let household = self.household_id()?;
            let mut resealed = false;
            loop {
                let list = self.members()?.ok_or(SyncError::NotSetUp)?;
                let ring = self.ring()?;
                let key = ring
                    .get(list.key_number)
                    .map_err(|_| SyncError::MissingKey(list.key_number))?;
                let request = PutFile {
                    household,
                    address: ring.file_address(id)?,
                    file: SealedFile::seal(&contents, id, key),
                };
                match self.call(&request, |m, a| m.put_file(a)) {
                    Ok(_) => {
                        self.store
                            .local_remove(&format!("{TO_SEND}{}", id.to_text()))?;
                        report.sent.push(id.clone());
                        break;
                    }
                    Err(SyncError::Mailbox(MailboxError::StaleKey { current })) if !resealed => {
                        resealed = true;
                        let mut scratch = super::SyncReport::default();
                        self.collect_into(&mut scratch, false)?;
                        if scratch.stopped.is_some() {
                            report.waiting.extend(ids[n..].iter().cloned());
                            return Ok(report);
                        }
                        let held = self.members()?.map(|l| l.key_number).unwrap_or(0);
                        if held < current || self.ring()?.get(held).is_err() {
                            return Err(SyncError::MissingKey(current));
                        }
                    }
                    Err(
                        SyncError::Mailbox(MailboxError::Transport { .. })
                        | SyncError::WaitUntil(_),
                    ) => {
                        report.waiting.extend(ids[n..].iter().cloned());
                        return Ok(report);
                    }
                    Err(SyncError::Mailbox(MailboxError::TooLarge { .. })) => {
                        report.failed.push((
                            id.clone(),
                            FileProblem::TooLarge {
                                limit: MAX_FILE_BYTES,
                            },
                        ));
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(report)
    }

    /// Fetches a file this device doesn't hold from the mailbox, checks it's the file named, and keeps it.
    /// Returns where it is. A file already held, and whole, isn't fetched again; one damaged in the folder is.
    pub fn fetch_file(&mut self, id: &RowId) -> SyncResult<PathBuf> {
        if let Some(p) = self.file_path(id) {
            match read_held(&p, id) {
                Ok(Some(_)) => return Ok(p),
                Ok(None) | Err(SyncError::File(FileProblem::Damaged)) => {}
                Err(e) => return Err(e),
            }
        }
        self.ready()?;
        let household = self.household_id()?;
        let ring = self.ring()?;
        let request = GetFile {
            household,
            address: ring.file_address(id)?,
        };
        let sealed = match self.call(&request, |m, a| m.get_file(a)) {
            Ok(s) => s,
            // Not at the mailbox (never sent yet, or gone from its queue): ask the household's devices for it.
            // It stays missing, never an error to the person, until one of them stores it again.
            Err(SyncError::Mailbox(MailboxError::NotFound)) => {
                self.want_file(id)?;
                return Err(SyncError::Mailbox(MailboxError::NotFound));
            }
            Err(e) => return Err(e),
        };
        // The row says how big it is; a sealed file can't be bigger than that, nor than any file may be.
        let declared = self
            .store
            .row("file", id)?
            .and_then(|r| match r.get("size") {
                Value::Number(n) => usize::try_from(*n).ok(),
                _ => None,
            });
        let limit = declared
            .unwrap_or(MAX_FILE_BYTES)
            .min(MAX_FILE_BYTES)
            .saturating_add(SEAL_OVERHEAD);
        if sealed.sealed.len() > limit {
            return Err(SyncError::File(FileProblem::TooLarge {
                limit: MAX_FILE_BYTES,
            }));
        }
        let contents = match sealed.open(id, &ring) {
            Ok(c) => c,
            Err(Error::UnknownKey(n)) => return Err(SyncError::File(FileProblem::MissingKey(n))),
            Err(_) => return Err(SyncError::File(FileProblem::Damaged)),
        };
        write_whole(&self.files_dir(), id, &contents)
    }

    /// Fetches the files the household has (rows that are there and not gone) that this device doesn't hold, a
    /// few at a time. Ones not at the mailbox yet, or not reached this time, are `waiting`.
    pub fn fetch_files(&mut self) -> SyncResult<FilesFetched> {
        let mut report = FilesFetched::default();
        let mut wanted: Vec<RowId> = self
            .store
            .rows("file", false)?
            .into_iter()
            .filter_map(|r| RowId::parse(&r.id).ok())
            .filter(|id| self.file_path(id).is_none())
            .collect();
        // Files that failed before go last, so they can't keep the others waiting.
        let failed_before: Vec<bool> = wanted
            .iter()
            .map(|id| self.store.local_get(&format!("{FAILED}{id}")))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|v| v.is_some())
            .collect();
        let mut order: Vec<(bool, RowId)> =
            failed_before.into_iter().zip(wanted.drain(..)).collect();
        order.sort();
        let wanted: Vec<RowId> = order.into_iter().map(|(_, id)| id).collect();
        for (n, id) in wanted.iter().enumerate() {
            if n >= MAX_PER_CALL {
                report.waiting.push(id.clone());
                continue;
            }
            let failed = format!("{FAILED}{id}");
            match self.fetch_file(id) {
                Ok(_) => {
                    self.store.local_remove(&failed)?;
                    report.fetched.push(id.clone());
                }
                Err(SyncError::File(p)) => {
                    self.store.local_set(&failed, "1")?;
                    report.failed.push((id.clone(), p));
                }
                Err(SyncError::Mailbox(MailboxError::NotFound)) => report.waiting.push(id.clone()),
                Err(
                    SyncError::Mailbox(MailboxError::Transport { .. }) | SyncError::WaitUntil(_),
                ) => {
                    report.waiting.extend(wanted[n..].iter().cloned());
                    return Ok(report);
                }
                Err(e) => return Err(e),
            }
        }
        Ok(report)
    }
}

impl Device {
    /// Where a file is kept at the mailbox (`KeyRing::file_address`): what a file asked for is named by.
    pub fn file_address(&self, id: &RowId) -> SyncResult<homefellow_protocol::keys::FileAddress> {
        Ok(self.ring()?.file_address(id)?)
    }

    /// Stores again, at the mailbox, each file another device asked for that this device holds (formats section
    /// 17). A few at a time; one it can't send now is left for the next time it collects.
    pub(super) fn offer_wanted_files(
        &mut self,
        wanted: &[homefellow_protocol::keys::FileAddress],
    ) -> SyncResult<()> {
        let household = self.household_id()?;
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let ring = self.ring()?;
        if ring.get(list.key_number).is_err() {
            return Ok(());
        }
        let held: Vec<RowId> = self
            .store
            .rows("file", false)?
            .into_iter()
            .filter_map(|r| RowId::parse(&r.id).ok())
            .collect();
        let mut sent = 0;
        for id in held {
            if sent >= MAX_PER_CALL {
                break;
            }
            let Ok(address) = ring.file_address(&id) else {
                continue;
            };
            if !wanted.contains(&address) {
                continue;
            }
            let Ok(Some(contents)) = read_held(&self.files_dir().join(id.to_text()), &id) else {
                continue;
            };
            sent += 1;
            let mut resealed = false;
            loop {
                let cur_list = self.members()?.ok_or(SyncError::NotSetUp)?;
                let cur_ring = self.ring()?;
                let Ok(cur_key) = cur_ring.get(cur_list.key_number) else {
                    return Ok(());
                };
                let request = PutFile {
                    household,
                    address,
                    file: SealedFile::seal(&contents, &id, cur_key),
                };
                match self.call(&request, |m, a| m.put_file(a)) {
                    Ok(_)
                    | Err(SyncError::Mailbox(
                        MailboxError::AlreadyExists | MailboxError::TooLarge { .. },
                    )) => break,
                    Err(SyncError::Mailbox(MailboxError::StaleKey { current })) if !resealed => {
                        resealed = true;
                        let mut scratch = super::SyncReport::default();
                        self.collect_into(&mut scratch, false)?;
                        if scratch.stopped.is_some() {
                            return Ok(());
                        }
                        let held = self.members()?.map(|l| l.key_number).unwrap_or(0);
                        if held < current || self.ring()?.get(held).is_err() {
                            return Ok(());
                        }
                    }
                    Err(
                        SyncError::Mailbox(MailboxError::Transport { .. })
                        | SyncError::WaitUntil(_),
                    ) => return Ok(()),
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(())
    }
}
