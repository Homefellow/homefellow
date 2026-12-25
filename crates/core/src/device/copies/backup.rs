//! Kept recovery keys, offline backups (`write_backup`, `load_backup`, `backup_info`, `kept_households`),
//! recovery words sharing, and wake-address registration.

use std::io::Read as _;
use std::path::Path;

use homefellow_protocol::copy::{CopyKey, CopyOpener, CopyReader, CopySeal};
use homefellow_protocol::{DeviceId, HouseholdId, MailboxError, Moment, RecoveryCode, RowId};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::copy_setting as cs;
use super::{io, json, CopyState};
use crate::copy::CopyMade;
use crate::device::{Device, Event, Person, Status, SyncError, SyncReport, SyncResult};
use crate::keys::KeyItem;

mod coverage;
pub use coverage::BackupCoverage;

/// The most pages of membership changes read to find who made the recovery code.
const LOOK_UP_PAGES: usize = 1_000;

/// How a wake address the mailbox refused is noted, so it isn't sent again until it changes.
const REFUSED_WAKE: &str = "refused:";

/// Why the recovery words changed (formats section 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordsChange {
    /// True: a phone was removed (`device`, with its name). False: someone chose new words (`device` is theirs).
    pub removed: bool,
    /// The removed phone, or the one that chose.
    pub device: DeviceId,
    /// That device's name, as the household has it.
    pub name: Option<String>,
}

/// Who made the household's current recovery code, and when: read from the signed change that set it, so a device
/// that joined later knows too ("Sam made it on November 23.").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryMade {
    /// The device that made it.
    pub device: DeviceId,
    /// That device's name, as the household has it.
    pub device_name: Option<String>,
    /// The person whose device it is, once its row says.
    pub by: Option<crate::agenda::Whom>,
    /// When the mailbox received the change that set it.
    pub at: Moment,
    /// That day in the household's zone.
    pub on: Option<homefellow_protocol::FullDate>,
}

/// The note kept of who made a recovery key: only ever told for the key the member list has now.
#[derive(Serialize, Deserialize)]
struct RecoveryMadeKept {
    key: homefellow_protocol::membership::RecoveryPublic,
    device: DeviceId,
    at: Moment,
    number: u64,
}

#[derive(Serialize, Deserialize)]
struct WordsCauseKept {
    removed: bool,
    device: DeviceId,
    number: u64,
}

/// Schema version of the iCloud-synced `recovery_key` JSON envelope (`KeptKeys`).
const KEPT_KEYS_VERSION: u32 = 1;

fn kept_keys_version() -> u32 {
    KEPT_KEYS_VERSION
}

/// One household's recovery key as kept in secure storage (formats section 9).
#[derive(Serialize, Deserialize)]
pub(crate) struct KeptKey {
    pub household: HouseholdId,
    /// The household's name, so the app can ask "Bring back the Riveras?" (the person's own data, in their own
    /// keychain).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The mailbox URL where this household lives, so synced keychain recovery preserves custom/self-hosted
    /// mailboxes as well as the hosted default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mailbox: Option<String>,
    /// The number of the change that set it; 0 while not yet seen.
    pub number: u64,
    pub words: String,
    /// When the key was set: when the mailbox received the change that set it (while not yet seen, when it was
    /// made here).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_at: Option<Moment>,
    /// The device that set it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_by_device: Option<DeviceId>,
    /// That device's name, once known: "set up November 24 on Sam's iPhone".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_by: Option<String>,
    /// Unknown fields added by newer versions, preserved verbatim across read-modify-write so an older build
    /// never strips future metadata on a synced keychain item.
    #[serde(flatten, default)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

/// The item `recovery_key`: one key per household (a person may be in more than one).
#[derive(Serialize, Deserialize)]
struct KeptKeys {
    #[serde(default = "kept_keys_version")]
    version: u32,
    keys: Vec<KeptKey>,
    /// Unknown top-level fields added by newer versions, preserved verbatim across read-modify-write.
    #[serde(flatten, default)]
    extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl Default for KeptKeys {
    fn default() -> Self {
        KeptKeys {
            version: KEPT_KEYS_VERSION,
            keys: Vec::new(),
            extra: std::collections::BTreeMap::new(),
        }
    }
}

/// A household whose recovery key is kept here: what the app may offer to bring back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptHousehold {
    /// The household.
    pub household: HouseholdId,
    /// Its name, as last known.
    pub name: Option<String>,
    /// Its mailbox URL, if recorded.
    pub mailbox: Option<String>,
    /// When its key was set, if known (a key kept by an earlier build doesn't say).
    pub set_at: Option<Moment>,
    /// The name of the device that set it, if known.
    pub set_by: Option<String>,
}

impl Drop for KeptKey {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.words);
    }
}

/// What loading a backup did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupLoaded {
    /// The backup's position.
    pub position: u64,
    /// How many of its entries this device didn't hold.
    pub added: u64,
    /// Where the device stands with its copies after it.
    pub state: CopyState,
}

/// A backup's header, read without opening it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    /// The device that made it.
    pub made_by: DeviceId,
    /// When, by its clock.
    pub made_at: Moment,
    /// Its position.
    pub position: u64,
    /// Whether its maker still belongs, by this device's list: a backup is loaded only while it does.
    pub maker_belongs: bool,
    /// Whether it's this device's household's.
    pub this_household: bool,
    /// Whether it's sealed to the household's current recovery key: one sealed to an earlier key is refused
    /// (`BackupFromEarlierKey`: "This backup is from before the recovery words changed").
    pub current_key: bool,
    /// Whether the header carries a valid signature from the household's current recovery signing key.
    pub recovery_signed: bool,
}

impl Device {
    // ----- the recovery key and backups -----

    /// The recovery key kept here, if it's this household's (or `household`'s).
    pub(in crate::device) fn kept_key_for(
        &self,
        household: Option<HouseholdId>,
    ) -> SyncResult<Option<(RecoveryCode, u64)>> {
        let want = match household {
            Some(h) => h,
            None => match self.household_opt()? {
                Some(h) => h,
                None => return Ok(None),
            },
        };
        Ok(self
            .kept_keys()?
            .keys
            .iter()
            .find(|k| k.household == want)
            .and_then(|k| RecoveryCode::parse(&k.words).ok().map(|c| (c, k.number))))
    }

    /// Every key kept here, one per household. Fails closed on unparseable items or newer schema versions so an
    /// older build never treats a synced keychain item from a newer build as empty and overwrites it.
    fn kept_keys(&self) -> SyncResult<KeptKeys> {
        let Some(bytes) = self.keys.get(KeyItem::RecoveryKey)? else {
            return Ok(KeptKeys::default());
        };
        let all: KeptKeys =
            serde_json::from_slice(&bytes).map_err(homefellow_protocol::Error::from)?;
        if all.version > KEPT_KEYS_VERSION {
            return Err(SyncError::Protocol(homefellow_protocol::Error::Format(
                format!(
                    "recovery_key format version {} is newer than this build supports ({})",
                    all.version, KEPT_KEYS_VERSION
                ),
            )));
        }
        Ok(all)
    }

    /// Whether this device may write or delete the kept `recovery_key` item: only a current adult's device of its
    /// household. A child's device that sees the item through a shared keychain, or a removed one, never touches it
    /// (formats section 9).
    fn may_touch_kept_key(&self) -> SyncResult<bool> {
        let Some(list) = self.members()? else {
            return Ok(false);
        };
        let me = self.device_id()?;
        Ok(!self.removed()? && list.current_member(&me).is_ok_and(|m| m.adult))
    }

    fn put_kept_keys(&mut self, all: &KeptKeys) -> SyncResult<()> {
        if !self.may_touch_kept_key()? {
            return Ok(());
        }
        if all.keys.is_empty() && all.extra.is_empty() {
            return Ok(self.keys.delete(KeyItem::RecoveryKey)?);
        }
        let bytes =
            Zeroizing::new(serde_json::to_vec(all).map_err(homefellow_protocol::Error::from)?);
        Ok(self.keys.put_following(KeyItem::RecoveryKey, &bytes)?)
    }

    /// The households whose recovery keys are kept here, newest first, each with its name and when and on which
    /// device its key was set, so several of the same name can be told apart: "The Riveras, set up November 24
    /// on Sam's iPhone". Keys from an earlier build, which don't say when, come last.
    pub fn kept_households(&self) -> SyncResult<Vec<KeptHousehold>> {
        let mut list: Vec<KeptHousehold> = self
            .kept_keys()?
            .keys
            .iter()
            .map(|k| KeptHousehold {
                household: k.household,
                name: k.name.clone(),
                mailbox: k.mailbox.clone(),
                set_at: k.set_at,
                set_by: k.set_by.clone(),
            })
            .collect();
        list.sort_by_key(|k| std::cmp::Reverse(k.set_at));
        Ok(list)
    }

    /// Keeps the recovery key for `household`, replacing that household's (only), with its name as known here,
    /// and when (`at`) and by which device (`by`) it was set. The same words kept again (a number now seen, or
    /// the code set again to share it) keep when and by whom they were first set.
    pub(in crate::device) fn keep_recovery_key(
        &mut self,
        household: HouseholdId,
        number: u64,
        code: &RecoveryCode,
        at: Moment,
        by: DeviceId,
    ) -> SyncResult<()> {
        let mut all = self.kept_keys()?;
        let is_this = self.household_opt()? == Some(household);
        let name = if is_this {
            self.store.household()?.and_then(|h| h.name)
        } else {
            None
        };
        let mailbox = if is_this {
            self.local(super::super::setting::MAILBOX)?
        } else {
            None
        };
        let before = all.keys.iter().find(|k| k.household == household);
        let name = name.or_else(|| before.and_then(|k| k.name.clone()));
        let mailbox = mailbox.or_else(|| before.and_then(|k| k.mailbox.clone()));
        let extra = before.map(|k| k.extra.clone()).unwrap_or_default();
        let same = before.filter(|k| *k.words == *code.words() && k.set_at.is_some());
        let (set_at, set_by_device) = match same {
            Some(k) => (k.set_at, k.set_by_device.or(Some(by))),
            None => (Some(at), Some(by)),
        };
        let set_by = same
            .and_then(|k| k.set_by.clone())
            .or_else(|| set_by_device.and_then(|d| self.device_name(d)));
        all.keys.retain(|k| k.household != household);
        all.keys.push(KeptKey {
            household,
            name,
            mailbox,
            number,
            words: code.words().to_string(),
            set_at,
            set_by_device,
            set_by,
            extra,
        });
        self.put_kept_keys(&all)
    }

    /// A device's name, from its row.
    fn device_name(&self, device: DeviceId) -> Option<String> {
        self.store
            .row("device", &RowId::from_bytes(*device.as_bytes()))
            .ok()
            .flatten()
            .and_then(|r| r.get("name").as_text().map(str::to_owned))
    }

    /// Forgets the key kept for `household` (only).
    pub(in crate::device) fn drop_kept_key(&mut self, household: HouseholdId) -> SyncResult<()> {
        let mut all = self.kept_keys()?;
        let before = all.keys.len();
        all.keys.retain(|k| k.household != household);
        if all.keys.len() != before {
            self.put_kept_keys(&all)?;
        }
        Ok(())
    }

    /// Tends the kept keys each sync: this household's name beside its key kept up to date when the name changes,
    /// the setting device's name filled in once its row arrives, and a key this device knows is stale dropped.
    pub(in crate::device) fn keep_kept_name(&mut self) -> SyncResult<()> {
        if self.drop_stale_kept_key()? {
            return Ok(());
        }
        if !self.may_touch_kept_key()? {
            return Ok(());
        }
        let Some(household) = self.household_opt()? else {
            return Ok(());
        };
        let name = self.store.household()?.and_then(|h| h.name);
        let mut all = self.kept_keys()?;
        let Some(i) = all.keys.iter().position(|k| k.household == household) else {
            return Ok(());
        };
        let setter = all.keys[i]
            .set_by_device
            .filter(|_| all.keys[i].set_by.is_none())
            .and_then(|d| self.device_name(d));
        let k = &mut all.keys[i];
        let mut changed = false;
        if name.is_some() && k.name != name {
            k.name = name;
            changed = true;
        }
        if setter.is_some() {
            k.set_by = setter;
            changed = true;
        }
        if changed {
            self.put_kept_keys(&all)?;
        }
        Ok(())
    }

    /// Drops this household's kept key if this device knows it's stale: the member list as collected here names
    /// another recovery key, set at or after the kept one (a key from a later change, which this device hasn't
    /// collected yet, is newer and stays). Only that one entry goes, so a newer key the person's other devices
    /// put in the item is never touched. Done by an adult's device even once it's removed (its household's key
    /// was replaced as it was removed), never by a child's. Says whether it dropped one.
    pub(in crate::device) fn drop_stale_kept_key(&mut self) -> SyncResult<bool> {
        let Some(list) = self.members()? else {
            return Ok(false);
        };
        let Some(current) = list.recovery.as_ref() else {
            return Ok(false);
        };
        let me = self.device_id()?;
        if !list.members.iter().any(|m| m.device == me && m.adult) {
            return Ok(false);
        }
        let mut all = self.kept_keys()?;
        let stale = |k: &KeptKey| {
            k.household == list.household
                && k.number <= list.as_of
                && RecoveryCode::parse(&k.words).map_or(true, |c| c.public() != *current)
        };
        if !all.keys.iter().any(stale) {
            return Ok(false);
        }
        all.keys.retain(|k| !stale(k));
        if all.keys.is_empty() && all.extra.is_empty() {
            self.keys.delete(KeyItem::RecoveryKey)?;
        } else {
            let bytes =
                Zeroizing::new(serde_json::to_vec(&all).map_err(homefellow_protocol::Error::from)?);
            self.keys.put_following(KeyItem::RecoveryKey, &bytes)?;
        }
        Ok(true)
    }

    // ----- waking (formats section 18) -----

    /// Sets how to wake this device (an empty address clears it): kept, and sent to the mailbox now and again
    /// whenever the device's household or mailbox changes.
    pub fn set_wake(&mut self, address: &str) -> SyncResult<SyncReport> {
        if !homefellow_protocol::mailbox::wake_address_ok(address) {
            return Err(SyncError::BadAddress);
        }
        if address.is_empty() {
            self.store.local_remove(cs::WAKE)?;
        } else {
            self.set_local(cs::WAKE, address)?;
        }
        let mut report = SyncReport::default();
        if self.household_opt()?.is_some() && matches!(self.status()?, Status::Member { .. }) {
            self.send_wake(&mut report)?;
        }
        Ok(report)
    }

    /// The wake address this device was given, if any.
    pub fn wake_address(&self) -> SyncResult<Option<String>> {
        self.local(cs::WAKE)
    }

    /// The wake address the mailbox holds for this device, as far as it said so; None when none.
    pub fn wake_held(&self) -> SyncResult<Option<String>> {
        let Some(sent) = self.local(cs::WAKE_SENT)? else {
            return Ok(None);
        };
        let Ok((key, address)) = serde_json::from_str::<(String, String)>(&sent) else {
            return Ok(None);
        };
        Ok(
            (key == self.wake_key()? && !address.is_empty() && !address.starts_with(REFUSED_WAKE))
                .then_some(address),
        )
    }

    fn wake_key(&self) -> SyncResult<String> {
        Ok(format!(
            "{}|{}",
            self.household_opt()?
                .map(|h| h.to_text())
                .unwrap_or_default(),
            self.mailbox_address()?
                .map(|a| a.as_str().to_owned())
                .unwrap_or_default()
        ))
    }

    /// Sends the wake address if the mailbox doesn't hold it yet: once, and again after the household or the
    /// mailbox changes.
    pub(in crate::device) fn send_wake(&mut self, report: &mut SyncReport) -> SyncResult<()> {
        let address = self.local(cs::WAKE)?.unwrap_or_default();
        let key = self.wake_key()?;
        let sent: Option<(String, String)> = self
            .local(cs::WAKE_SENT)?
            .and_then(|s| serde_json::from_str(&s).ok());
        let refused = format!("{REFUSED_WAKE}{address}");
        if sent
            .as_ref()
            .is_some_and(|(k, a)| *k == key && (*a == address || *a == refused))
            || (sent.is_none() && address.is_empty())
        {
            return Ok(());
        }
        let household = self.household_id()?;
        let device = self.device_id()?;
        match self.call(
            &homefellow_protocol::mailbox::SetWake {
                household,
                device,
                address: address.clone(),
            },
            |m, r| m.set_wake(r),
        ) {
            Ok(_) => self.set_local(cs::WAKE_SENT, &json(&(key, address))?),
            Err(e) if Self::unknown(&e) => Ok(()),
            Err(SyncError::Mailbox(
                MailboxError::BadRequest { .. } | MailboxError::TooLarge { .. },
            )) => {
                // Not one this mailbox rings: said once, not sent again until it changes.
                report.events.push(Event::WakeRefused);
                self.set_local(cs::WAKE_SENT, &json(&(key, refused))?)
            }
            Err(e) => self.soft(e, report),
        }
    }

    /// A household just started has a new recovery key made and set (formats section 9) once its first device has
    /// collected its own start: kept in secure storage with its household, marked to follow the person, and every
    /// household key sealed to it. Nobody is asked to write the words down. Tried again at each `sync` until set.
    pub(in crate::device) fn recovery_key_at_start(
        &mut self,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        if self.local(cs::RECOVERY_AT_START)?.is_none() {
            return Ok(());
        }
        let Some(list) = self.members()? else {
            return Ok(());
        };
        let me = self.device_id()?;
        let adult = list.current_member(&me).is_ok_and(|m| m.adult);
        if list.recovery.is_some() || !adult {
            return Ok(self.store.local_remove(cs::RECOVERY_AT_START)?);
        }
        let household = self.household_id()?;
        // The key made for this start (number 0: not yet set), never one kept from before.
        let code = match self.kept_key_for(Some(household))? {
            Some((c, 0)) => c,
            _ => {
                let c = RecoveryCode::generate();
                let (now, me) = (self.now(), self.device_id()?);
                self.keep_recovery_key(household, 0, &c, now, me)?;
                c
            }
        };
        let set = self.recovery_set(&list, &code, None)?;
        match self.call(&set, |m, r| m.set_recovery(r)) {
            Ok(_) => {
                // Collected straight away, so the list this device holds names it.
                self.collect_into(report, false)?;
                if self.members()?.is_some_and(|l| l.recovery.is_some()) {
                    self.store.local_remove(cs::RECOVERY_AT_START)?;
                }
                Ok(())
            }
            // The list moved on: the next sync tries again with it.
            Err(SyncError::Mailbox(MailboxError::StaleList { .. })) => Ok(()),
            Err(e) => self.soft(e, report),
        }
    }

    /// A signed change of recovery key for `code`, its words sealed to every current adult's device but this one
    /// and `except`.
    pub(in crate::device) fn recovery_set(
        &self,
        list: &homefellow_protocol::MemberList,
        code: &RecoveryCode,
        except: Option<DeviceId>,
    ) -> SyncResult<homefellow_protocol::mailbox::SetRecoveryRequest> {
        let id = self.identity()?;
        let body = homefellow_protocol::membership::SetRecovery::build(list, code, &self.ring()?)?;
        // The words for each adult's device travel beside the signed change, not in it (formats section 9).
        let mut words_for = Vec::new();
        for m in list.members.iter().filter(|m| {
            m.removed_at.is_none() && m.adult && m.device != id.device && Some(m.device) != except
        }) {
            words_for.push(homefellow_protocol::membership::SealedWords::seal(
                code,
                m.device,
                &m.sealing_key,
            )?);
        }
        let set = homefellow_protocol::membership::Signed::sign(body, id.device, &id.signing)?;
        Ok(homefellow_protocol::mailbox::SetRecoveryRequest { set, words_for })
    }

    /// Whether the recovery key kept here follows the person to their other devices: only what the app reported
    /// (`set_key_sync`, whether the platform's syncing is really on), nothing else; None when it hasn't said, or
    /// this device keeps no key.
    pub fn recovery_key_follows(&self) -> SyncResult<Option<bool>> {
        if self.kept_key_for(None)?.is_none() {
            return Ok(None);
        }
        Ok(self.local(cs::KEY_SYNC)?.map(|v| v == "on"))
    }

    /// The app says whether the platform's syncing of the kept key is really on (iCloud Keychain, for one).
    pub fn set_key_sync(&mut self, on: bool) -> SyncResult<()> {
        self.set_local(cs::KEY_SYNC, if on { "on" } else { "off" })
    }

    /// Writes a backup to `path`: a copy sealed to the household's recovery key, as the member list has it, with
    /// no photos. Any device that belongs can write one; only the recovery key opens it.
    pub fn write_backup(&mut self, path: &Path) -> SyncResult<CopyMade> {
        self.write_backup_with_coverage(path).map(|(file, _)| file)
    }

    /// Export and report exactly what passed the record selection. A successful
    /// local write says nothing about delivery to a second location.
    pub fn write_backup_with_coverage(
        &mut self,
        path: &Path,
    ) -> SyncResult<(CopyMade, BackupCoverage)> {
        // The read transaction pins membership, the key, gaps, position and
        // both passes over the log without taking a writer lock in WAL mode.
        let snapshot = self.store.household_snapshot()?;
        let before = self
            .store
            .conn
            .query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))?;
        self.ready()?;
        let household = self.household_id()?;
        let author = self.device_id()?;
        let waiting_for_copy = self.waiting_for_copy()?;
        let gaps = self.gaps()?;
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let recovery = list.recovery.as_ref().ok_or(SyncError::NoRecoveryCode)?;
        let key = CopyKey::generate();
        let seal = CopySeal::Recovery {
            recovery_key: recovery.sealing_key.clone(),
            key: key.seal_to(&recovery.sealing_key)?,
        };
        // Adult devices holding the current recovery words also sign the header with the recovery signing key
        // so the backup stays cryptographically verifiable offline and across non-rotating member changes.
        let recovery_signing = self
            .kept_key_for(None)?
            .map(|(code, _)| code)
            .filter(|code| code.public() == *recovery)
            .map(|code| code.signing_key());
        let made = self.make_copy_file_signed(path, seal, key, recovery_signing.as_ref())?;
        drop(snapshot);

        // Only the short recheck and local flag update need to exclude
        // concurrent writers. A lost reply may leave a redundant refresh.
        let tx = rusqlite::Transaction::new_unchecked(
            &self.store.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let unchanged = tx.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))? == before;
        let same = self.household_opt()? == Some(household) && self.device_id()? == author;
        let current = self.members()?;
        let current_key =
            same && current.as_ref().and_then(|m| m.recovery.as_ref()) == Some(recovery);
        let maker_belongs = same && current.is_some_and(|m| m.current_member(&author).is_ok());
        let complete = made.omitted == 0 && gaps.is_empty() && !waiting_for_copy;
        let refresh = !complete || !unchanged || !current_key || !maker_belongs;
        if same {
            if refresh {
                tx.execute(
                    r#"INSERT INTO "setting" ("name", "value") VALUES (?1, '1')
                    ON CONFLICT ("name") DO UPDATE SET "value" = '1'"#,
                    [cs::BACKUP_WANTED],
                )?;
            } else {
                tx.execute(
                    r#"DELETE FROM "setting" WHERE "name" = ?1"#,
                    [cs::BACKUP_WANTED],
                )?;
            }
        }
        tx.commit()?;
        let coverage = BackupCoverage {
            complete,
            unconfirmed: made.unconfirmed,
            omitted: made.omitted,
            gaps,
            waiting_for_copy,
            list_version: list.version,
            key_number: list.key_number,
            recovery_signed: recovery_signing.is_some(),
            current_key,
            maker_belongs,
            refresh,
            photos: false,
            device_data: false,
        };
        Ok((made, coverage))
    }

    /// Whether a key change or incomplete export calls for a fresh backup.
    pub fn backup_wanted(&self) -> SyncResult<bool> {
        Ok(self.local(cs::BACKUP_WANTED)?.is_some())
    }

    /// Whether the recovery words written down are no longer the household's, until the person has seen it.
    pub fn recovery_words_changed(&self) -> SyncResult<bool> {
        Ok(self.local(cs::WORDS_CHANGED)?.is_some())
    }

    /// The person has seen that the recovery words changed (and written down the new ones).
    pub fn recovery_change_seen(&mut self) -> SyncResult<()> {
        self.store.local_remove(cs::WORDS_CAUSE)?;
        Ok(self.store.local_remove(cs::WORDS_CHANGED)?)
    }

    /// Why the recovery words changed, while the notice stands: a phone was removed (which), or someone chose new
    /// words (who), so the app's sentence is right in both cases.
    pub fn recovery_words_change(&self) -> SyncResult<Option<WordsChange>> {
        if self.local(cs::WORDS_CHANGED)?.is_none() {
            return Ok(None);
        }
        let Some(c) = self
            .local(cs::WORDS_CAUSE)?
            .and_then(|s| serde_json::from_str::<WordsCauseKept>(&s).ok())
        else {
            return Ok(None);
        };
        let name = self
            .store
            .row("device", &RowId::from_bytes(*c.device.as_bytes()))?
            .and_then(|r| r.get("name").as_text().map(str::to_owned));
        Ok(Some(WordsChange {
            removed: c.removed,
            device: c.device,
            name,
        }))
    }

    /// Who made the household's current recovery code, and when; None when there is none, or the change that made
    /// it isn't one this device has read (a device that started from a copy past it).
    pub fn recovery_made(&self) -> SyncResult<Option<RecoveryMade>> {
        let Some(current) = self.members()?.and_then(|l| l.recovery) else {
            return Ok(None);
        };
        let Some(kept) = self
            .local(cs::RECOVERY_MADE)?
            .and_then(|s| serde_json::from_str::<RecoveryMadeKept>(&s).ok())
            .filter(|k| k.key == current)
        else {
            return Ok(None);
        };
        let row = self
            .store
            .row("device", &RowId::from_bytes(*kept.device.as_bytes()))?;
        let device_name = row
            .as_ref()
            .and_then(|r| r.get("name").as_text().map(str::to_owned));
        let person = row
            .as_ref()
            .and_then(|r| r.get("person").as_text().map(str::to_owned));
        let conn = &self.store.conn;
        let by = match person {
            Some(p) => crate::agenda::whom_of(&crate::agenda::entity_names(conn)?, &p),
            None => None,
        };
        let (_, zone, _) = crate::agenda::household_zone(conn)?;
        let on = crate::repeats::wall_text(&zone, kept.at.as_millis()).and_then(|w| {
            w.get(..10)
                .and_then(|d| homefellow_protocol::FullDate::parse(d).ok())
        });
        Ok(Some(RecoveryMade {
            device: kept.device,
            device_name,
            by,
            at: kept.at,
            on,
        }))
    }

    /// A change of recovery key, checked, numbered `number` and received `at`: notes who made it. A code set again
    /// only to share its words (the list it was made against already had the key) made nothing, so it's passed by.
    pub(in crate::device) fn note_recovery_made(
        &mut self,
        set: &homefellow_protocol::membership::Signed<homefellow_protocol::membership::SetRecovery>,
        number: u64,
        at: Moment,
    ) -> SyncResult<()> {
        let key = &set.body.recovery_key;
        if set.body.list.recovery.as_ref() == Some(key) {
            return Ok(());
        }
        self.set_local(
            cs::RECOVERY_MADE,
            &json(&RecoveryMadeKept {
                key: key.clone(),
                device: set.signer,
                at,
                number,
            })?,
        )
    }

    /// A change of recovery key from before the list this device started from (a device that joined or recovered
    /// later): noted only if it set the key that list has, its anchor checks with that key (only a holder of the
    /// words could make it), and its signer, as that list has it, signed it.
    pub(in crate::device) fn note_earlier_recovery_made(
        &mut self,
        list: &homefellow_protocol::MemberList,
        set: &homefellow_protocol::membership::Signed<homefellow_protocol::membership::SetRecovery>,
        number: u64,
        at: Moment,
    ) -> SyncResult<()> {
        if list.recovery.as_ref() != Some(&set.body.recovery_key)
            || set.body.household != list.household
            || set.body.check_anchor().is_err()
        {
            return Ok(());
        }
        let Some(signer) = list.members.iter().find(|m| m.device == set.signer) else {
            return Ok(());
        };
        if set.verify(&signer.signing_key).is_err() {
            return Ok(());
        }
        self.note_recovery_made(set, number, at)
    }

    /// The household has a recovery code this device didn't see made (it joined after, or an earlier build was
    /// running): reads the membership changes the mailbox keeps for good, once for each code, to find the change
    /// that made it. Not found, or a mailbox too old to say, it isn't asked again for that code.
    pub(in crate::device) fn look_up_recovery_made(
        &mut self,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        use homefellow_protocol::mailbox::{DeliveryItem, ReadMembership};
        let Some(list) = self.members()? else {
            return Ok(());
        };
        let Some(current) = list.recovery.clone() else {
            return Ok(());
        };
        if self.removed()? {
            return Ok(());
        }
        let known = |s: Option<String>| {
            s.and_then(|s| serde_json::from_str::<RecoveryMadeKept>(&s).ok())
                .is_some_and(|k| k.key == current)
        };
        if known(self.local(cs::RECOVERY_MADE)?) {
            return Ok(());
        }
        let looked = json(&current)?;
        if self.local(cs::RECOVERY_MADE_LOOKED)?.as_deref() == Some(looked.as_str()) {
            return Ok(());
        }
        let household = self.household_id()?;
        let mut after = 0;
        let mut found = None;
        for _ in 0..LOOK_UP_PAGES {
            let page = match self.call(&ReadMembership { household, after }, |m, r| {
                m.read_membership(r)
            }) {
                Ok(p) => p,
                Err(SyncError::Mailbox(MailboxError::UnknownRequest { .. })) => break,
                Err(e) => return self.soft(e, report),
            };
            for d in &page.items {
                if let DeliveryItem::RecoverySet { set, .. } = &d.item {
                    if set.body.recovery_key == current
                        && set.body.list.recovery.as_ref() != Some(&current)
                    {
                        found = Some((set.clone(), d.number, d.received));
                    }
                }
            }
            match page.items.last() {
                Some(last) if page.more => after = last.number,
                _ => break,
            }
        }
        if let Some((set, number, at)) = found {
            self.note_earlier_recovery_made(&list, &set, number, at)?;
        }
        self.set_local(cs::RECOVERY_MADE_LOOKED, &looked)
    }

    /// Notes why the words changed: chosen by `by` at `number`, unless a removal at the next number says otherwise.
    pub(in crate::device) fn words_chosen(&mut self, by: DeviceId, number: u64) -> SyncResult<()> {
        if self.local(cs::WORDS_CHANGED)?.is_some() {
            self.set_local(
                cs::WORDS_CAUSE,
                &json(&WordsCauseKept {
                    removed: false,
                    device: by,
                    number,
                })?,
            )?;
        }
        Ok(())
    }

    /// A removal right after a change of words by the same device: the words changed because that phone was removed.
    pub(in crate::device) fn words_changed_by_removal(
        &mut self,
        by: DeviceId,
        removed: DeviceId,
        number: u64,
    ) -> SyncResult<()> {
        let Some(c) = self
            .local(cs::WORDS_CAUSE)?
            .and_then(|s| serde_json::from_str::<WordsCauseKept>(&s).ok())
        else {
            return Ok(());
        };
        if !c.removed && c.device == by && c.number.checked_add(1) == Some(number) {
            self.set_local(
                cs::WORDS_CAUSE,
                &json(&WordsCauseKept {
                    removed: true,
                    device: removed,
                    number,
                })?,
            )?;
        }
        Ok(())
    }

    /// An adult's device waiting for the recovery key to arrive from another (formats section 9): "The recovery key
    /// will arrive from another phone".
    pub fn recovery_key_pending(&self) -> SyncResult<bool> {
        let Some(list) = self.members()? else {
            return Ok(false);
        };
        let me = self.device_id()?;
        if self.removed()? || !list.current_member(&me).is_ok_and(|m| m.adult) {
            return Ok(false);
        }
        let Some(current) = list.recovery.as_ref() else {
            return Ok(false);
        };
        Ok(self
            .kept_key_for(None)?
            .is_none_or(|(c, _)| c.public() != *current))
    }

    /// The devices known to hold the current recovery key's words.
    fn words_holders(&self) -> SyncResult<std::collections::BTreeSet<String>> {
        Ok(self
            .local(cs::WORDS_HOLDERS)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// A change of recovery key was collected: who now holds its words, and what the app is told.
    pub(in crate::device) fn recovery_set_seen(
        &mut self,
        signer: DeviceId,
        words_for: &[homefellow_protocol::membership::SealedWords],
        changed: bool,
        by_me: bool,
    ) -> SyncResult<()> {
        // A new key (or none known yet): only its setter and those given boxes hold it.
        let new_key = self.local(cs::WORDS_HOLDERS)?.is_none() || changed;
        let mut holders = if new_key {
            Default::default()
        } else {
            self.words_holders()?
        };
        holders.insert(signer.to_text());
        holders.extend(words_for.iter().map(|w| w.device.to_text()));
        self.set_local(cs::WORDS_HOLDERS, &json(&holders)?)?;
        if changed {
            let me = self.device_id()?;
            let adult = self
                .members()?
                .is_some_and(|l| l.current_member(&me).is_ok_and(|m| m.adult));
            if adult {
                self.set_local(cs::WORDS_CHANGED, "1")?;
            }
            if by_me {
                self.set_local(cs::BACKUP_WANTED, "1")?;
            }
        }
        Ok(())
    }

    /// A device admitted by recovery holds the words.
    pub(in crate::device) fn words_holder_joined(&mut self, device: DeviceId) -> SyncResult<()> {
        let mut holders = self.words_holders()?;
        if holders.insert(device.to_text()) {
            self.set_local(cs::WORDS_HOLDERS, &json(&holders)?)?;
        }
        Ok(())
    }

    /// An adult's device holding the words shares them with every adult's device that lacks them, by setting the
    /// same code again with a box for each (formats section 9): not a change of key.
    pub(in crate::device) fn share_recovery_words(
        &mut self,
        report: &mut SyncReport,
    ) -> SyncResult<()> {
        let Some(list) = self.members()? else {
            return Ok(());
        };
        let me = self.device_id()?;
        if self.removed()? || !list.current_member(&me).is_ok_and(|m| m.adult) {
            return Ok(());
        }
        let Some(current) = list.recovery.clone() else {
            return Ok(());
        };
        let Some((code, _)) = self.kept_key_for(None)? else {
            return Ok(());
        };
        if code.public() != current {
            return Ok(());
        }
        let holders = self.words_holders()?;
        let lacking = list.members.iter().any(|m| {
            m.removed_at.is_none()
                && m.adult
                && m.device != me
                && !holders.contains(&m.device.to_text())
        });
        if !lacking {
            return Ok(());
        }
        let set = self.recovery_set(&list, &code, None)?;
        match self.call(&set, |m, r| m.set_recovery(r)) {
            Ok(_) => Ok(()),
            // The list moved on, or another adult shared them first: looked at again next time.
            Err(SyncError::Mailbox(MailboxError::StaleList { .. })) => Ok(()),
            Err(e) => self.soft(e, report),
        }
    }

    /// A backup's header, without opening it: who made it, when, its position, and whether its maker still
    /// belongs (it is loaded only while it does, so a person replacing a lost phone loads it before removing the
    /// old one).
    pub fn backup_info(&self, path: &Path) -> SyncResult<BackupInfo> {
        let mut f = std::fs::File::open(path).map_err(io)?;
        let mut reader = CopyReader::new();
        let mut buf = vec![0u8; 16 * 1024];
        for _ in 0..4 {
            let n = f.read(&mut buf).map_err(io)?;
            reader.feed(&buf[..n]).map_err(crate::CoreError::BadCopy)?;
            if reader.header().is_some() || n == 0 {
                break;
            }
        }
        let h = reader
            .header()
            .ok_or_else(|| io(std::io::Error::other("no header")))?
            .clone();
        let list = self.members()?;
        let this_household = self.household_opt()? == Some(h.body.household);
        let maker_belongs = this_household
            && list
                .as_ref()
                .is_some_and(|l| l.current_member(&h.body.made_by).is_ok());
        let current_key = match &h.body.seal {
            CopySeal::Recovery { recovery_key, .. } => list
                .as_ref()
                .and_then(|l| l.recovery.as_ref())
                .is_some_and(|r| r.sealing_key == *recovery_key),
            _ => false,
        };
        let recovery_signed = this_household
            && current_key
            && list
                .as_ref()
                .and_then(|l| l.recovery.as_ref())
                .is_some_and(|r| h.body.verify_recovery(&r.signing_key).is_ok());
        Ok(BackupInfo {
            made_by: h.body.made_by,
            made_at: h.body.made_at,
            position: h.body.position,
            maker_belongs,
            this_household,
            current_key,
            recovery_signed,
        })
    }

    /// Loads a backup, opened with the recovery key (the words given, else the one kept for this household), as a
    /// union: an older backup onto a fuller device changes nothing. If the mailbox no longer holds everything after
    /// it, the device carries on with a gap, which a device that still holds it fills.
    pub fn load_backup(&mut self, path: &Path, words: Option<&str>) -> SyncResult<BackupLoaded> {
        self.ready()?;
        let code = match words {
            Some(w) => RecoveryCode::parse(w).map_err(|_| SyncError::BadRecoveryCode)?,
            None => self.kept_key_for(None)?.ok_or(SyncError::NoRecoveryCode)?.0,
        };
        let info = self.backup_info(path)?;
        if info.this_household && !info.current_key {
            return Err(SyncError::BackupFromEarlierKey);
        }
        let key = code.recovery_key();
        let loaded = self.load_copy_path(path, CopyOpener::Recovery(&key), None)?;
        let mut report = SyncReport::default();
        self.acknowledge(&mut report)?;
        Ok(BackupLoaded {
            position: loaded.position,
            added: loaded.added,
            state: self.copy_state()?,
        })
    }

    /// Recovers `household` with the recovery key kept in this device's secure storage (it followed the person),
    /// with no words typed. Only after the person chooses it, and the app has asked which household and who they
    /// are (formats section 9): never on its own.
    /// `adults_device` must be the person's own answer to "Is this phone a grown-up's?": a kept key never makes an
    /// adult's device without it (a child's iPad can see a parent's keychain).
    pub fn recover_with_kept_key(
        &mut self,
        mailbox: &str,
        household: HouseholdId,
        device_name: &str,
        person: Person,
        adults_device: bool,
    ) -> SyncResult<SyncReport> {
        if !adults_device {
            return Err(SyncError::NotAdult);
        }
        // Not said: recovered first, "Which one are you?" after.
        let person = if person == Person::Nobody {
            Person::Later
        } else {
            person
        };
        let (code, _) = self
            .kept_key_for(Some(household))?
            .ok_or(SyncError::NoRecoveryCode)?;
        let words = code.words();
        self.recover(mailbox, &words, device_name, person)
    }
}
