//! The household travels by copy (formats sections 14 to 17): saying how far this device has stored, being too
//! far behind and always having a way out (a copy, or carrying on with a recorded gap), copies on request
//! (asking, waiting, answering), the invite's copy, side by side with its photos, files asked for, and backups
//! sealed to the recovery key.

mod backup;
mod near;
mod queue;

use std::path::{Path, PathBuf};

use homefellow_protocol::copy::{CopyKey, CopyOpener, CopySeal};
use homefellow_protocol::{MailboxError, Moment, RowId};
use serde::{Deserialize, Serialize};

use super::gaps::{self, Gaps};
use super::{setting, Device, Event, SyncError, SyncReport, SyncResult};
use crate::copy::{CopyCheck, CopyLoaded, CopyMade, CopyMaker};

pub use backup::{
    BackupCoverage, BackupInfo, BackupLoaded, KeptHousehold, RecoveryMade, WordsChange,
};
pub use near::{NearAdmitted, NearCheck, NearFile, NearFiles, NEAR_INVITE_MS};
pub use queue::{HeldClaim, REFUSALS_TO_TELL};

/// How many hellos acted on, and requests answered, are remembered.
const REMEMBERED: usize = 64;

/// A device's local settings for copies.
pub(crate) mod copy_setting {
    /// The last position this device told the mailbox.
    pub const ACKED: &str = "sync.acked";
    /// Too far behind: `{"held_after", "last", "since"}` until it has a copy or carries on.
    pub const TOO_FAR: &str = "sync.too_far_behind";
    /// Bundles refused (they didn't check out), by number: never acknowledged at or past.
    pub const REFUSED_BUNDLES: &str = "sync.refused_bundles";
    /// An answer to this device's request was refused as past the mailbox's cap.
    pub const TOO_LARGE: &str = "sync.copy_too_large";
    /// This device changed the recovery key or needs to refresh a backup.
    pub const BACKUP_WANTED: &str = "sync.backup_wanted";
    /// The recovery key changed: the words written down are old, until the person has seen it.
    pub const WORDS_CHANGED: &str = "sync.recovery_words_changed";
    /// The devices known to hold the current recovery key's words.
    pub const WORDS_HOLDERS: &str = "sync.recovery_words_holders";
    /// The invite this device joined with, while its copy may still be fetched.
    pub const INVITE_PENDING: &str = "sync.invite_copy_pending";
    /// The devices holding back the queue, as the mailbox last said.
    pub const HOLDING_BACK: &str = "sync.holding_back";
    /// Why the words changed: `{"removed", "device", "number"}`.
    pub const WORDS_CAUSE: &str = "sync.recovery_words_cause";
    /// Who made the current recovery key: `{"key", "device", "at", "number"}`.
    pub const RECOVERY_MADE: &str = "sync.recovery_made";
    /// The recovery key last looked up in the membership changes, found or not.
    pub const RECOVERY_MADE_LOOKED: &str = "sync.recovery_made_looked";
    /// What the app said of the platform's syncing of the kept key: "on" or "off".
    pub const KEY_SYNC: &str = "sync.key_sync";
    /// How to wake this device (formats section 18), kept across starting over.
    pub const WAKE: &str = "sync.wake_address";
    /// What the mailbox holds: `[household|mailbox, address]`.
    pub const WAKE_SENT: &str = "sync.wake_sent";
    /// Every `too_far_behind` accepted: `[{"held_after", "last", "at"}]`, the latest last.
    pub const CLAIMS: &str = "sync.held_claims";
    /// This device's copy request, while it stands: `{"request", "expires", "gaps"}`.
    pub const WANTED: &str = "sync.copy_wanted";
    /// A copy being fetched into the staging file: `{"source", "parts"}`.
    pub const STAGE: &str = "sync.copy_stage";
    /// The recorded gaps (formats section 14): `[[first, last], ...]`.
    pub const GAPS: &str = "sync.gaps";
    /// The stamp of the first item collected after a gap; "pending" until then.
    pub const GAP_BEFORE: &str = "sync.gap_before";
    /// Every membership change's number this device has seen.
    pub const MEMBERSHIP_SEEN: &str = "sync.membership_seen";
    /// Copies refused in a row, and when to ask again.
    pub const REFUSALS: &str = "sync.copy_refusals";
    pub const RETRY_AT: &str = "sync.copy_retry_at";
    /// Requests this device has answered.
    pub const ANSWERED: &str = "sync.copy_answered";
    /// Side by side: the hello this device sent (hex), until a copy for it is loaded.
    pub const HELLO: &str = "sync.near_hello";
    /// Side by side: the hellos this device has acted on (their pairing hashes).
    pub const HELLOS_USED: &str = "sync.near_hellos_used";
    /// Side by side: the invite last made for a hello, to cancel if the transfer fails.
    pub const NEAR_TICKET: &str = "sync.near_ticket";
    /// Side by side: the files still owed after a copy: `[id, ...]`.
    pub const FILES_OWED: &str = "sync.files_owed";
    /// The recovery key is still to be set at the mailbox after starting.
    pub const RECOVERY_AT_START: &str = "sync.recovery_at_start";
}
use copy_setting as cs;

/// Too far behind, until it has a copy or carries on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TooFar {
    pub(super) held_after: u64,
    pub(super) last: u64,
    /// When it first found itself too far behind.
    pub(super) since: Moment,
}

/// Where a device stands with its copies (formats section 14), for the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopyState {
    /// Nothing missing.
    Filled,
    /// Too far behind and asking: "Waiting for another device in your home".
    Waiting {
        /// Since when.
        since: Moment,
    },
    /// Carried on with a gap: "Some changes from before `before` may be missing".
    Gap {
        /// The stamp of the first item collected after the gap, once there is one.
        before: Option<Moment>,
        /// The numbers missing.
        gaps: Vec<[u64; 2]>,
    },
}

/// The largest copy and file a device takes (formats sections 15 and 17), for a carrier to refuse a bigger
/// offer before anything is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyLimits {
    /// A copy (or backup), as a file: its whole length.
    pub copy_bytes: u64,
    /// One file handed over side by side, sealed: its whole length.
    pub file_bytes: u64,
}

impl CopyLimits {
    /// The contract's caps.
    pub fn get() -> CopyLimits {
        CopyLimits {
            copy_bytes: homefellow_protocol::copy::MAX_COPY_BYTES,
            file_bytes: super::files::near_file_limit(),
        }
    }
}

pub(super) fn io(e: std::io::Error) -> SyncError {
    SyncError::Core(crate::CoreError::BadCopy(
        homefellow_protocol::Error::Format(format!("the copy file: {e}")),
    ))
}

pub(super) fn json<T: Serialize>(v: &T) -> SyncResult<String> {
    Ok(serde_json::to_string(v).map_err(homefellow_protocol::Error::from)?)
}

/// The extensions of a device's temporary copy files, beside its database.
const TEMP: [&str; 4] = ["part", "answer", "invite", "near"];

impl Device {
    /// Where a copy being fetched is kept, beside the database.
    pub(crate) fn stage_path(&self) -> PathBuf {
        self.path.with_extension("copy")
    }

    /// Deletes sealed temporary copy files a stop left behind: every one, and the staging file unless a fetch is
    /// under way. Run on opening.
    pub(in crate::device) fn sweep_copy_files(&mut self) -> SyncResult<()> {
        for ext in TEMP {
            let _ = std::fs::remove_file(self.path.with_extension(ext));
        }
        if self.local(cs::STAGE)?.is_none() {
            let _ = std::fs::remove_file(self.stage_path());
        }
        Ok(())
    }

    pub(super) fn unknown(e: &SyncError) -> bool {
        matches!(e, SyncError::Mailbox(MailboxError::UnknownRequest { .. }))
    }

    /// A refusal of a queue request that isn't "not now": said in the report, and the round goes on.
    pub(super) fn refused(
        &mut self,
        request: &'static str,
        e: SyncError,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        match e {
            SyncError::Mailbox(
                error @ (MailboxError::BadRequest { .. }
                | MailboxError::NotFound
                | MailboxError::TooLarge { .. }
                | MailboxError::Full),
            ) => {
                report.events.push(Event::QueueRefused { request, error });
                Ok(())
            }
            other => self.soft(other, report),
        }
    }

    // ----- state -----

    pub(in crate::device) fn gaps(&self) -> SyncResult<Gaps> {
        Ok(self
            .local(cs::GAPS)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    pub(super) fn too_far(&self) -> SyncResult<Option<TooFar>> {
        Ok(self
            .local(cs::TOO_FAR)?
            .and_then(|s| serde_json::from_str(&s).ok()))
    }

    pub(super) fn membership_seen(&self) -> SyncResult<std::collections::BTreeSet<u64>> {
        Ok(self
            .local(cs::MEMBERSHIP_SEEN)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// Notes a membership change's number: never a gap.
    pub(in crate::device) fn note_membership_number(&mut self, number: u64) -> SyncResult<()> {
        let mut seen = self.membership_seen()?;
        if seen.insert(number) {
            self.set_local(cs::MEMBERSHIP_SEEN, &json(&seen)?)?;
        }
        Ok(())
    }

    pub(super) fn remembered(&self, name: &str) -> SyncResult<Vec<String>> {
        Ok(self
            .local(name)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    pub(super) fn remember(&mut self, name: &str, value: String) -> SyncResult<()> {
        let mut list = self.remembered(name)?;
        if !list.contains(&value) {
            list.push(value);
            let from = list.len().saturating_sub(REMEMBERED);
            list.drain(..from);
            self.set_local(name, &json(&list)?)?;
        }
        Ok(())
    }

    /// Where this device stands with its copies.
    pub fn copy_state(&self) -> SyncResult<CopyState> {
        if let Some(t) = self.too_far()? {
            return Ok(CopyState::Waiting { since: t.since });
        }
        let gaps = self.gaps()?;
        if gaps.is_empty() {
            return Ok(CopyState::Filled);
        }
        let before = self
            .local(cs::GAP_BEFORE)?
            .and_then(|s| Moment::parse(&s).ok());
        Ok(CopyState::Gap { before, gaps })
    }

    /// Whether this device is too far behind and hasn't a copy or carried on yet.
    pub fn waiting_for_copy(&self) -> SyncResult<bool> {
        Ok(self.local(cs::TOO_FAR)?.is_some())
    }

    /// Every `too_far_behind` this device accepted, the latest last.
    pub fn held_claims(&self) -> SyncResult<Vec<HeldClaim>> {
        Ok(self
            .local(cs::CLAIMS)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// How many copies were refused in a row (the app says so from `REFUSALS_TO_TELL` on).
    pub fn copy_refusals(&self) -> SyncResult<u32> {
        Ok(self
            .local(cs::REFUSALS)?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0))
    }

    /// The devices that belong and have never said how far they've stored, and since when: they hold back the
    /// queue (an abandoned join or recovery; an adult may remove it like any device).
    pub fn holding_back(&self) -> SyncResult<Vec<homefellow_protocol::mailbox::HoldingBack>> {
        Ok(self
            .local(cs::HOLDING_BACK)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// Whether an answer to this device's request was refused as past the mailbox's cap: get the household side
    /// by side or from a backup.
    pub fn copy_too_large(&self) -> SyncResult<bool> {
        Ok(self.local(cs::TOO_LARGE)?.is_some())
    }

    /// Side by side: the files still owed after a copy (neither arrived nor named as not held).
    /// Owed until the file is held here, by any route (side by side, the mailbox, a file asked for), its row is gone,
    /// or the member device said it doesn't hold it.
    pub fn files_owed(&self) -> SyncResult<Vec<RowId>> {
        let live = self.live_files()?;
        Ok(self
            .remembered(cs::FILES_OWED)?
            .iter()
            .filter_map(|s| RowId::parse(s).ok())
            .filter(|id| live.contains(id) && self.file_path(id).is_none())
            .collect())
    }

    /// Every file whose row is here and whose bytes aren't: what a device that belongs may ask another for side by
    /// side at any time ("the rest").
    pub fn missing_files(&self) -> SyncResult<Vec<RowId>> {
        Ok(self
            .live_files()?
            .into_iter()
            .filter(|id| self.file_path(id).is_none())
            .collect())
    }

    pub(super) fn live_files(&self) -> SyncResult<Vec<RowId>> {
        Ok(self
            .store
            .rows("file", false)?
            .into_iter()
            .filter_map(|r| RowId::parse(&r.id).ok())
            .collect())
    }

    /// Loads a copy from a file as a union (formats section 15): the larger position, the gaps missing from both,
    /// each other device's entries carrying on from the last of theirs held. Any failure is the caller's to count.
    pub(super) fn load_copy_path(
        &mut self,
        path: &Path,
        opener: CopyOpener<'_>,
        pairing: Option<&str>,
    ) -> SyncResult<CopyLoaded> {
        // Past the contract's cap, it's refused before a byte is read (formats section 15).
        let size = std::fs::metadata(path).map_err(io)?.len();
        if size > CopyLimits::get().copy_bytes {
            return Err(SyncError::Core(crate::CoreError::BadCopy(
                homefellow_protocol::Error::TooLarge {
                    size: usize::try_from(size).unwrap_or(usize::MAX),
                    limit: CopyLimits::get().copy_bytes as usize,
                },
            )));
        }
        let household = self.household_id()?;
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let check = CopyCheck {
            household,
            list: &list,
            opener,
            pairing,
        };
        let own_position = self.collected_to()?;
        let own_gaps = self.gaps()?;
        let seen = self.membership_seen()?;
        let settings = |position: u64,
                        maker_gaps: &[[u64; 2]],
                        conn: &rusqlite::Connection|
         -> crate::Result<Vec<(String, String)>> {
            let new_position = own_position.max(position);
            let mine = gaps::union(&own_gaps, &gaps::range(own_position + 1, position));
            let theirs = gaps::union(maker_gaps, &gaps::range(position + 1, new_position));
            let mut held = std::collections::BTreeSet::new();
            for [a, b] in gaps::intersect(&mine, &theirs) {
                held.extend(crate::copy::held_numbers(conn, a, b)?);
            }
            held.extend(seen.iter().copied());
            let left = gaps::minus(&gaps::intersect(&mine, &theirs), &held);
            let carried = crate::copy::carried_from(conn)?;
            Ok(vec![
                (setting::COLLECTED_TO.to_owned(), new_position.to_string()),
                (
                    cs::GAPS.to_owned(),
                    serde_json::to_string(&left).unwrap_or_default(),
                ),
                (
                    setting::CARRIED.to_owned(),
                    serde_json::to_string(&carried).unwrap_or_default(),
                ),
            ])
        };
        let loaded = self.store.load_copy_file(path, check, &settings)?;
        for name in [
            setting::RESCAN_AT,
            setting::RESCAN_TO,
            setting::RESCAN_WANTED,
            cs::REFUSALS,
            cs::RETRY_AT,
        ] {
            self.store.local_remove(name)?;
        }
        if self.gaps()?.is_empty() {
            self.store.local_remove(cs::GAP_BEFORE)?;
        }
        if self
            .too_far()?
            .is_some_and(|t| self.collected_to().is_ok_and(|p| p >= t.held_after))
        {
            self.store.local_remove(cs::TOO_FAR)?;
        }
        Ok(loaded)
    }

    /// What this device writes a copy as: its household, itself, its list, the key in force, its position and its
    /// gaps.
    fn write_copy_to(
        &self,
        seal: CopySeal,
        key: CopyKey,
        recovery_signing: Option<&homefellow_protocol::DeviceSigningKey>,
        out: &mut dyn std::io::Write,
    ) -> SyncResult<CopyMade> {
        let _snapshot = self.store.household_snapshot()?;
        let household = self.household_id()?;
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let position = self.collected_to()?;
        let now = self.now();
        let gaps = gaps::intersect(&self.gaps()?, &gaps::range(1, position));
        let id = self.identity()?;
        let maker = CopyMaker {
            household,
            device: id.device,
            signing: &id.signing,
            list_version: list.version,
            key_number: list.key_number,
            position,
            now,
            gaps,
            recovery_signing,
        };
        Ok(self.store.write_copy(&maker, seal, key, out)?)
    }

    /// Writes a copy to a file, whole: written beside and renamed once whole, so the file at `path` is a whole copy
    /// or none. It is the sealed form: nothing unsealed is ever on disk. What's left of a failed write is deleted.
    pub(super) fn make_copy_file(
        &mut self,
        path: &Path,
        seal: CopySeal,
        key: CopyKey,
    ) -> SyncResult<CopyMade> {
        self.make_copy_file_signed(path, seal, key, None)
    }

    /// Like [`Device::make_copy_file`], additionally signing the header with `recovery_signing` when writing a
    /// backup on a device that holds the household's current recovery words.
    pub(super) fn make_copy_file_signed(
        &self,
        path: &Path,
        seal: CopySeal,
        key: CopyKey,
        recovery_signing: Option<&homefellow_protocol::DeviceSigningKey>,
    ) -> SyncResult<CopyMade> {
        // Two writers must never interleave ciphertext in a shared .part file.
        let part = path.with_extension(format!("{}.part", RowId::random().to_text()));
        let file = std::fs::File::create_new(&part).map_err(io)?;
        let written = (|| {
            let mut f = std::io::BufWriter::new(file);
            let made = self.write_copy_to(seal, key, recovery_signing, &mut f)?;
            let f = f.into_inner().map_err(|e| io(e.into_error()))?;
            f.sync_all().map_err(io)?;
            std::fs::rename(&part, path).map_err(io)?;
            Ok(made)
        })();
        if written.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        written
    }
}
