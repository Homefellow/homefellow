//! Side-by-side transfer (`near_*`): pairing hello, confirmation digits, admitting and joining/refilling over
//! a direct channel, and moving owed photos alongside.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use homefellow_protocol::copy::{CopyKey, CopyOpener, CopySeal, NearHello};
use homefellow_protocol::mailbox::{CancelInvite, SealedFile};
use homefellow_protocol::{DeviceId, MailboxError, RowId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::copy_setting as cs;
use super::{io, json};
use crate::copy::CopyMade;
use crate::device::{
    Device, Event, FileProblem, Invite, Person, Status, SyncError, SyncReport, SyncResult,
};

/// How long an invite handed over side by side lasts.
pub const NEAR_INVITE_MS: i64 = 10 * 60 * 1000;
/// How far a hello's time may be from this device's clock.
const NEAR_HELLO_FRESH_MS: i64 = 10 * 60 * 1000;

/// Side by side, on the member device: who the hello is from, to show before admitting it ("Add this iPhone to
/// the Riveras?").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearCheck {
    /// The device.
    pub device: DeviceId,
    /// What the person called it.
    pub name: String,
    /// It already belongs to the household (a refill): no admission, only a copy.
    pub belongs: bool,
    /// The nonce to send the new device now, after its hello came (formats section 16): it shows its digits only
    /// once it has it.
    pub nonce: [u8; homefellow_protocol::copy::NEAR_NONCE_BYTES],
    /// The six digits both screens show ("481 205"): the question includes them.
    pub confirmation: String,
}

/// What a member device hands a new device side by side, over the channel: the invite sealed to the new device
/// (none for a refill), and the copy, written to the file the app gave, sealed to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearAdmitted {
    /// The invite's text in a sealed box to the new device's sealing key. None when refilling a device that
    /// already belongs.
    pub invite_sealed: Option<Vec<u8>>,
    /// The copy: its length and SHA-256 for the carrier, and what it holds.
    pub copy: CopyMade,
}

/// One file handed over side by side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearFile {
    /// The file.
    pub file: RowId,
    /// Where its sealed form was written.
    pub path: PathBuf,
    /// Its length and SHA-256, for the carrier.
    pub bytes: u64,
    pub sha256: String,
}

/// What a member device hands over of the files a new one is owed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NearFiles {
    /// Each file it holds, sealed, as a file to send.
    pub files: Vec<NearFile>,
    /// Those it doesn't hold.
    pub not_held: Vec<RowId>,
}

/// A file handed over side by side: its id and its sealed form, as at the mailbox.
#[derive(Serialize, Deserialize)]
struct NearFileWire {
    file: RowId,
    sealed: SealedFile,
}

impl Device {
    /// On a new device (or one of the household's own to refill): the hello it sends first inside the channel the
    /// two phones open with the one-time `secret` its code showed: its id, its keys, `name` and the secret's hash,
    /// signed by itself. Its keys are made now and kept, so the join uses them.
    pub fn near_hello(&mut self, name: &str, secret: &[u8]) -> SyncResult<Vec<u8>> {
        if !matches!(self.status()?, Status::NotSetUp | Status::Member { .. }) {
            return Err(SyncError::AlreadySetUp);
        }
        self.ensure_identity()?;
        let id = self.identity()?;
        let keys = homefellow_protocol::membership::DeviceKeys {
            device: id.device,
            signing_key: id.signing.verifying_key(),
            sealing_key: id.sealing.public_key(),
        };
        let name: String = name
            .trim()
            .chars()
            .take(homefellow_protocol::copy::MAX_NEAR_NAME)
            .collect();
        let hello = NearHello {
            version: 1,
            keys,
            name,
            secret_hash: hex::encode(Sha256::digest(secret)),
            made_at: self.now(),
        };
        let signed = homefellow_protocol::membership::Signed::sign_self(hello, &id.signing)?;
        let bytes = NearHello::to_bytes(&signed)?;
        NearHello::parse(&bytes).map_err(|_| SyncError::BadHello)?;
        self.set_local(cs::HELLO, &hex::encode(&bytes))?;
        Ok(bytes)
    }

    /// The six digits the new device's screen shows for its hello and secret (formats section 16).
    pub fn near_confirmation(
        hello: &[u8],
        secret: &[u8],
        nonce: &[u8; homefellow_protocol::copy::NEAR_NONCE_BYTES],
    ) -> String {
        NearHello::confirmation(hello, secret, nonce)
    }

    /// On the member device: checks a hello against the `secret` it scanned and says who it's from, to show the
    /// person before admitting it. Refused: not a hello, another secret's, more than 10 minutes from this device's
    /// clock, one already acted on, or one naming a device the list has otherwise.
    pub fn near_check(&self, hello: &[u8], secret: &[u8]) -> SyncResult<NearCheck> {
        let signed = NearHello::parse(hello).map_err(|_| SyncError::BadHello)?;
        if signed.body.secret_hash != hex::encode(Sha256::digest(secret)) {
            return Err(SyncError::BadHello);
        }
        if (signed.body.made_at.as_millis() - self.now().as_millis()).abs() > NEAR_HELLO_FRESH_MS {
            return Err(SyncError::BadHello);
        }
        if self
            .remembered(cs::HELLOS_USED)?
            .contains(&NearHello::pairing(hello))
        {
            return Err(SyncError::BadHello);
        }
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let device = signed.body.keys.device;
        let belongs = match list.current_member(&device) {
            // A refill is for a device as the list has it: the same keys.
            Ok(m)
                if m.signing_key == signed.body.keys.signing_key
                    && m.sealing_key == signed.body.keys.sealing_key =>
            {
                true
            }
            Ok(_) => return Err(SyncError::BadHello),
            Err(_) if list.get(&device).is_some() => return Err(SyncError::BadHello),
            Err(_) => false,
        };
        let nonce = homefellow_protocol::copy::near_nonce();
        Ok(NearCheck {
            device,
            name: signed.body.name.clone(),
            belongs,
            confirmation: NearHello::confirmation(hello, secret, &nonce),
            nonce,
        })
    }

    /// On the member device, once the person said yes: admits the device the hello is from (as an invite does: an
    /// adult's device only, one invite lasting 10 minutes for this one device, sealed to it) and writes a copy for
    /// it to `out`, sealed to it and naming the hello. A device that already belongs (a refill) gets only the copy,
    /// from any member device. The app sends both over the channel, deletes the file, and calls `cancel_near` if
    /// the transfer fails.
    pub fn admit_near(
        &mut self,
        hello: &[u8],
        secret: &[u8],
        adult: bool,
        out: &Path,
    ) -> SyncResult<NearAdmitted> {
        let check = self.near_check(hello, secret)?;
        let signed = NearHello::parse(hello).map_err(|_| SyncError::BadHello)?;
        let sealing = signed.body.keys.sealing_key.clone();
        self.remember(cs::HELLOS_USED, NearHello::pairing(hello))?;
        let invite_sealed = if check.belongs {
            self.ready()?;
            None
        } else {
            let invite = self.invite_only(adult, Some(NEAR_INVITE_MS))?;
            self.set_local(cs::NEAR_TICKET, &json(&invite.code.ticket().hash())?)?;
            let text = invite.to_text();
            Some(homefellow_protocol::copy::seal_bytes_to(
                &sealing,
                text.as_bytes(),
            )?)
        };
        let key = CopyKey::generate();
        let seal = CopySeal::Device {
            device: check.device,
            key: key.seal_to(&sealing)?,
            pairing: Some(NearHello::pairing(hello)),
        };
        let copy = match self.make_copy_file(out, seal, key) {
            Ok(c) => c,
            Err(e) => {
                let _ = self.cancel_near();
                return Err(e);
            }
        };
        Ok(NearAdmitted {
            invite_sealed,
            copy,
        })
    }

    /// On the member device, after a transfer failed or was cut: did that device join? From the member list, after
    /// catching up, so the app never says it wasn't added when it was.
    pub fn near_joined(&mut self, device: DeviceId) -> SyncResult<bool> {
        let report = self.catch_up()?;
        if let Some(stop) = report.stopped {
            return Err(SyncError::Stopped(stop));
        }
        Ok(self
            .members()?
            .is_some_and(|l| l.current_member(&device).is_ok()))
    }

    /// On the new device, after a transfer failed: is it in? True once it belongs. If it isn't, joining again with
    /// the same invite (it lasts 10 minutes) is safe: the mailbox hands a device that already joined its package
    /// again.
    pub fn near_am_i_in(&self) -> SyncResult<bool> {
        Ok(matches!(self.status()?, Status::Member { .. }) && self.local(cs::HELLO)?.is_none())
    }

    /// A copy file's length and SHA-256, read in pieces: for a carrier to check what arrived without hashing it
    /// itself.
    pub fn copy_hash(path: &Path) -> SyncResult<(u64, String)> {
        let mut f = std::fs::File::open(path).map_err(io)?;
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        let mut len = 0u64;
        loop {
            let n = f.read(&mut buf).map_err(io)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            len += n as u64;
        }
        Ok((len, hex::encode(h.finalize())))
    }

    /// On the member device: the side-by-side transfer failed, so the invite made for it is cancelled.
    pub fn cancel_near(&mut self) -> SyncResult<()> {
        let Some(ticket) = self.local(cs::NEAR_TICKET)? else {
            return Ok(());
        };
        let ticket_hash =
            serde_json::from_str(&ticket).map_err(homefellow_protocol::Error::from)?;
        let household = self.household_id()?;
        match self.call(
            &CancelInvite {
                household,
                ticket_hash,
            },
            |m, r| m.cancel_invite(r),
        ) {
            Ok(_) | Err(SyncError::Mailbox(MailboxError::NotFound)) => {}
            Err(e) if Self::unknown(&e) => {}
            Err(e) => return Err(e),
        }
        Ok(self.store.local_remove(cs::NEAR_TICKET)?)
    }

    /// The hello this device sent, and what a copy for it names.
    fn sent_hello(&self) -> SyncResult<(Vec<u8>, String)> {
        let hello = self
            .local(cs::HELLO)?
            .and_then(|h| hex::decode(h).ok())
            .ok_or(SyncError::BadHello)?;
        let pairing = NearHello::pairing(&hello);
        Ok((hello, pairing))
    }

    /// On the new device: joins with the invite handed over side by side and loads the copy in the file `copy`
    /// before collecting, then collects from its position. The file is deleted whatever happens. Afterwards it is
    /// owed the files it lacks (`files_owed`).
    pub fn join_near(
        &mut self,
        invite_sealed: &[u8],
        copy: &Path,
        device_name: &str,
        person: Person,
    ) -> SyncResult<SyncReport> {
        // Not said: joined first, "Which one are you?" after.
        let person = if person == Person::Nobody {
            Person::Later
        } else {
            person
        };
        let result = self.join_near_inner(invite_sealed, copy, device_name, person);
        let _ = std::fs::remove_file(copy);
        if result.is_ok() {
            self.note_files_owed()?;
        }
        result
    }

    /// Joins side by side as the household's, shared: a grown-up's phone scanned this device's code, was told it's
    /// the household's, admitted it as a device that isn't a grown-up's, and handed this the sealed invite and the
    /// copy. No person.
    pub fn join_near_shared(
        &mut self,
        invite_sealed: &[u8],
        copy: &Path,
        device_name: &str,
    ) -> SyncResult<SyncReport> {
        self.as_shared = true;
        let result = self.join_near_inner(invite_sealed, copy, device_name, Person::Nobody);
        self.as_shared = false;
        let _ = std::fs::remove_file(copy);
        if result.is_ok() {
            self.note_files_owed()?;
        }
        result
    }

    /// Joins side by side as the household's always-on home hub: a grown-up's phone scanned this device's code,
    /// admitted it as a device that isn't a grown-up's, and handed this the sealed invite and the copy. No person.
    /// The file is deleted whatever happens. If it was admitted as a grown-up's, it deletes its keys and its copy
    /// at once and says so (`GrownUpsDevice`).
    pub fn join_near_node(
        &mut self,
        invite_sealed: &[u8],
        copy: &Path,
        device_name: &str,
    ) -> SyncResult<SyncReport> {
        self.as_node = true;
        let result = self.join_near_inner(invite_sealed, copy, device_name, Person::Nobody);
        self.as_node = false;
        let _ = std::fs::remove_file(copy);
        self.refuse_grown_ups_hub()?;
        if result.is_ok() {
            self.note_files_owed()?;
        }
        result
    }

    fn join_near_inner(
        &mut self,
        invite_sealed: &[u8],
        copy: &Path,
        device_name: &str,
        person: Person,
    ) -> SyncResult<SyncReport> {
        let (_, pairing) = self.sent_hello()?;
        let text = {
            let id = self.identity()?;
            let sealing = homefellow_protocol::SealingSecretKey::from_secret_bytes(
                &id.sealing.to_secret_bytes(),
            );
            let opened = homefellow_protocol::copy::open_sealed_bytes(&sealing, invite_sealed)
                .map_err(|_| SyncError::BadInvite)?;
            Zeroizing::new(String::from_utf8(opened.to_vec()).map_err(|_| SyncError::BadInvite)?)
        };
        let invite = Invite::parse(&text)?;
        let address = invite.mailbox.clone();
        let copy = copy.to_path_buf();
        let report = self.trying_mailbox(&address, |d| {
            d.join_at_with(invite, device_name, &person, &mut |d, _invite, report| {
                let id = d.identity()?;
                let sealing = homefellow_protocol::SealingSecretKey::from_secret_bytes(
                    &id.sealing.to_secret_bytes(),
                );
                match d.load_copy_path(&copy, CopyOpener::Device(&sealing), Some(&pairing)) {
                    Ok(l) => report.events.push(Event::CopyLoaded {
                        position: l.position,
                        made_by: l.made_by,
                    }),
                    // Joined all the same: it collects, or asks for a copy.
                    Err(e) => d.copy_refused(&e, report)?,
                }
                Ok(())
            })
        })?;
        self.store.local_remove(cs::HELLO)?;
        Ok(report)
    }

    /// On a device that already belongs: loads a copy handed over side by side for its hello (a refill), then
    /// collects. The file is deleted whatever happens. A copy that holds less than the device changes nothing.
    pub fn load_near(&mut self, copy: &Path) -> SyncResult<SyncReport> {
        let result = self.load_near_inner(copy);
        let _ = std::fs::remove_file(copy);
        if result.is_ok() {
            self.note_files_owed()?;
        }
        result
    }

    fn load_near_inner(&mut self, copy: &Path) -> SyncResult<SyncReport> {
        self.ready()?;
        let (_, pairing) = self.sent_hello()?;
        let id = self.identity()?;
        let sealing =
            homefellow_protocol::SealingSecretKey::from_secret_bytes(&id.sealing.to_secret_bytes());
        let l = self.load_copy_path(copy, CopyOpener::Device(&sealing), Some(&pairing))?;
        self.store.local_remove(cs::HELLO)?;
        let mut report = self.sync()?;
        report.events.insert(
            0,
            Event::CopyLoaded {
                position: l.position,
                made_by: l.made_by,
            },
        );
        Ok(report)
    }

    /// After a copy side by side: every file whose row is there and whose bytes aren't is owed.
    fn note_files_owed(&mut self) -> SyncResult<()> {
        let owed: Vec<String> = self.missing_files()?.iter().map(RowId::to_text).collect();
        if owed.is_empty() {
            return Ok(self.store.local_remove(cs::FILES_OWED)?);
        }
        self.set_local(cs::FILES_OWED, &json(&owed)?)
    }

    fn owe_no_more(&mut self, done: &[RowId]) -> SyncResult<()> {
        let left: Vec<String> = self
            .remembered(cs::FILES_OWED)?
            .into_iter()
            .filter(|s| !done.iter().any(|d| &d.to_text() == s))
            .collect();
        if left.is_empty() {
            Ok(self.store.local_remove(cs::FILES_OWED)?)
        } else {
            self.set_local(cs::FILES_OWED, &json(&left)?)
        }
    }

    /// On the member device: each of `files` (the new device's `files_owed`) it holds, sealed as at the mailbox
    /// under the household's current key, written into `dir` to send with its length and hash; and those it
    /// doesn't hold, to name.
    pub fn near_files(&mut self, files: &[RowId], dir: &Path) -> SyncResult<NearFiles> {
        self.ready()?;
        let list = self.members()?.ok_or(SyncError::NotSetUp)?;
        let ring = self.ring()?;
        let key = ring
            .get(list.key_number)
            .map_err(|_| SyncError::MissingKey(list.key_number))?;
        let mut out = NearFiles::default();
        for id in files {
            let Some(held) = self.file_path(id) else {
                out.not_held.push(id.clone());
                continue;
            };
            let Ok(contents) = std::fs::read(&held) else {
                out.not_held.push(id.clone());
                continue;
            };
            if RowId::file(&contents) != *id {
                out.not_held.push(id.clone());
                continue;
            }
            let sealed = serde_json::to_vec(&NearFileWire {
                file: id.clone(),
                sealed: SealedFile::seal(&contents, id, key),
            })
            .map_err(homefellow_protocol::Error::from)?;
            let path = dir.join(format!("{}.near", id.to_text()));
            crate::device::files::write_sealed(&path, &sealed)?;
            out.files.push(NearFile {
                file: id.clone(),
                path,
                bytes: sealed.len() as u64,
                sha256: hex::encode(Sha256::digest(&sealed)),
            });
        }
        Ok(out)
    }

    /// On the new device: takes one file handed over side by side (checked to be the file it names, and one it's
    /// owed), keeps it, and deletes what arrived. Says which file it was.
    pub fn take_near_file(&mut self, path: &Path) -> SyncResult<RowId> {
        let result: SyncResult<RowId> = (|| {
            self.ready()?;
            let bytes = crate::device::files::read_bounded(path)?;
            let wire: NearFileWire = serde_json::from_slice(&bytes)
                .map_err(|_| SyncError::File(FileProblem::Damaged))?;
            // Only a file the record lists: a refill (no admission) asks for "the rest" the same way.
            if !self.live_files()?.contains(&wire.file) {
                return Err(SyncError::File(FileProblem::NotHeld));
            }
            let contents = wire
                .sealed
                .open(&wire.file, &self.ring()?)
                .map_err(|_| SyncError::File(FileProblem::Damaged))?;
            self.keep_file(&wire.file, &contents)?;
            Ok(wire.file)
        })();
        let _ = std::fs::remove_file(path);
        let id = result?;
        self.owe_no_more(std::slice::from_ref(&id))?;
        Ok(id)
    }

    /// On the new device: the member device named these as not held; they're no longer owed (they come from the
    /// mailbox, or show as missing).
    pub fn near_files_not_held(&mut self, files: &[RowId]) -> SyncResult<()> {
        self.owe_no_more(files)
    }
}
