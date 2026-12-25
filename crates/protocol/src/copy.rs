//! A copy of the household (formats section 15): the record as one device holds it, up to a mailbox position,
//! sealed in chunks under a key of its own and signed by the device that made it, so another device can start
//! from it instead of from the first bundle. Written and read as a stream, so a large one never has to be held
//! whole.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::canonical;
use crate::entry::Received;
use crate::ids::{DeviceId, HouseholdId};
use crate::keys::{
    aead_open, aead_seal, SealingPublicKey, SealingSecretKey, Signature, TicketHash, VerifyingKey,
    KEY_BYTES, NONCE_BYTES,
};
use crate::membership::{InviteCode, MemberList, RecoveryPublic, Signable, Signed};
use crate::value::Moment;
use crate::{b64, DeviceSigningKey, Error};

/// The first eight bytes of every copy.
pub const COPY_MAGIC: &[u8; 8] = b"HFCOPY1\n";
/// The copy format this crate writes and reads.
pub const COPY_FORMAT: u32 = 1;
/// The records' bytes in one chunk: every chunk but the last holds exactly this many.
pub const COPY_CHUNK: usize = 64 * 1024;
/// The longest header, in bytes.
pub const MAX_COPY_HEADER: usize = 16 * 1024;
/// The longest record line, in bytes, newline included.
pub const MAX_COPY_RECORD: usize = 512 * 1024;
/// The most a copy may be, in bytes, as written.
pub const MAX_COPY_BYTES: u64 = 1 << 30;
/// The most chunks a copy may have: what `MAX_COPY_BYTES` allows.
pub const MAX_COPY_CHUNKS: u64 = MAX_COPY_BYTES / COPY_CHUNK as u64 + 1;

const SEAL_TAG: usize = 16;
const CHUNK_AAD: &str = "homefellow/v1/copy/chunk";
/// Signature context for a backup header authenticated by the household's recovery signing key.
pub const RECOVERY_CONTEXT: &str = "homefellow/v1/copy/recovery";

/// How the copy key is given, so the right device (or invite, or recovery key) can open it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "to", rename_all = "snake_case", deny_unknown_fields)]
pub enum CopySeal {
    /// To one device: the copy key in a sealed box to its sealing key.
    Device {
        /// The device.
        device: DeviceId,
        /// The sealed copy key.
        #[serde(with = "b64")]
        key: Vec<u8>,
        /// Side by side: the SHA-256, in hex, of the hello the device sent (`NearHello::pairing`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pairing: Option<String>,
    },
    /// With an invite: the copy key is worked out from the invite's code.
    Invite {
        /// The invite it goes with.
        ticket_hash: TicketHash,
    },
    /// A backup: the copy key in a sealed box to the recovery key's public half.
    Recovery {
        /// The recovery key's public half, as in the member list.
        recovery_key: SealingPublicKey,
        /// The sealed copy key.
        #[serde(with = "b64")]
        key: Vec<u8>,
    },
}

/// A copy's header, signed by the device that made it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopyHeader {
    /// 1.
    pub version: u32,
    /// The household.
    pub household: HouseholdId,
    /// The device that made it; the same as the signer.
    pub made_by: DeviceId,
    /// When, by its clock.
    pub made_at: Moment,
    /// The last mailbox number in it.
    #[serde(deserialize_with = "canonical::count")]
    pub position: u64,
    /// The member list's version as the making device had checked it.
    #[serde(deserialize_with = "canonical::count")]
    pub list_version: u64,
    /// The household key in force when it was made.
    pub key_number: u32,
    /// How many records follow.
    #[serde(deserialize_with = "canonical::count")]
    pub records: u64,
    /// How many bytes of records follow, before sealing.
    #[serde(deserialize_with = "canonical::count")]
    pub bytes: u64,
    /// How many chunks follow.
    #[serde(deserialize_with = "canonical::count")]
    pub chunks: u64,
    /// SHA-256 of the records' bytes, in hex.
    pub body_hash: String,
    /// The making device's recorded gaps at or below its position (formats section 14), `[first, last]` pairs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<[u64; 2]>,
    /// How the copy key is given.
    pub seal: CopySeal,
    /// Optional signature over this header (with `recovery_signature` omitted) by the household's recovery
    /// signing key. Attached by adult devices writing a backup so the backup remains cryptographically
    /// authentic both offline (with only the 24 recovery words) and if the making device is later removed
    /// while the same recovery key remains in force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_signature: Option<Signature>,
}

impl CopyHeader {
    /// Canonical JSON bytes signed by the household's recovery signing key (this header with
    /// `recovery_signature` cleared).
    pub fn recovery_signed_bytes(&self) -> Result<Vec<u8>, Error> {
        let mut unsigned = self.clone();
        unsigned.recovery_signature = None;
        canonical::to_vec(&unsigned)
    }

    /// Authenticates this backup header with the household's recovery signing key (`RecoveryCode::signing_key`).
    pub fn sign_recovery(&mut self, key: &DeviceSigningKey) -> Result<(), Error> {
        let bytes = self.recovery_signed_bytes()?;
        self.recovery_signature = Some(key.sign(RECOVERY_CONTEXT, &bytes));
        Ok(())
    }

    /// Checks `recovery_signature` against the household's recovery signing public key.
    pub fn verify_recovery(&self, key: &VerifyingKey) -> Result<(), Error> {
        let Some(sig) = &self.recovery_signature else {
            return Err(Error::BadSignature);
        };
        let bytes = self.recovery_signed_bytes()?;
        key.verify(RECOVERY_CONTEXT, &bytes, sig)
    }
}

impl Signable for CopyHeader {
    const CONTEXT: &'static str = "homefellow/v1/copy";
}

/// How many chunks hold this many bytes of records: at least one.
pub fn chunks_for(bytes: u64) -> u64 {
    bytes.div_ceil(COPY_CHUNK as u64).max(1)
}

/// The key a copy's chunks are sealed with: 32 random bytes for each copy.
pub struct CopyKey(Zeroizing<[u8; KEY_BYTES]>);

impl std::fmt::Debug for CopyKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CopyKey(…)")
    }
}

impl CopyKey {
    /// A new random key.
    pub fn generate() -> Self {
        let mut k = Zeroizing::new([0u8; KEY_BYTES]);
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, k.as_mut());
        CopyKey(k)
    }
    /// The key of a copy left with an invite, worked out from its code.
    pub fn for_invite(code: &InviteCode) -> Self {
        CopyKey(code.copy_key_bytes())
    }
    /// The key in a sealed box to a device's sealing key, or the recovery key's public half.
    pub fn seal_to(&self, recipient: &SealingPublicKey) -> Result<Vec<u8>, Error> {
        recipient.seal(self.0.as_ref())
    }
    /// The key from a sealed box.
    pub fn open_sealed(secret: &SealingSecretKey, sealed: &[u8]) -> Result<Self, Error> {
        let plain = secret.open(sealed)?;
        let bytes: [u8; KEY_BYTES] = plain.as_slice().try_into().map_err(|_| Error::CannotOpen)?;
        Ok(CopyKey(Zeroizing::new(bytes)))
    }
}

/// A few bytes in a sealed box to a device's sealing key: what a member device hands a new one side by side with
/// its copy (the invite's text), so nothing but that device can read it on the way.
pub fn seal_bytes_to(recipient: &SealingPublicKey, bytes: &[u8]) -> Result<Vec<u8>, Error> {
    recipient.seal(bytes)
}

/// Opens bytes sealed with [`seal_bytes_to`].
pub fn open_sealed_bytes(
    secret: &SealingSecretKey,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, Error> {
    Ok(Zeroizing::new(secret.open(sealed)?.to_vec()))
}

/// What can open a copy: this device's sealing key, an invite's code, or the recovery key.
pub enum CopyOpener<'a> {
    /// A device's sealing key, for a copy sealed to it.
    Device(&'a SealingSecretKey),
    /// The invite's code, for a copy left with it.
    Invite(&'a InviteCode),
    /// The recovery key, for a backup.
    Recovery(&'a SealingSecretKey),
}

/// One record: an entry exactly as a bundle carried it, with the number and stamp of the bundle that brought it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRecord {
    /// The entry as JSON, as it came: an entry needing newer rules travels unread.
    pub entry: Json,
    /// The mailbox number of the bundle that brought it.
    pub mailbox: u64,
    /// When the mailbox received that bundle.
    pub stamp: Moment,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordWire {
    entry: Json,
    #[serde(deserialize_with = "canonical::count")]
    mailbox: u64,
    stamp: Moment,
}

impl CopyRecord {
    /// A record for an entry this crate reads, from its canonical JSON.
    pub fn known(entry: &crate::Entry, mailbox: u64, stamp: Moment) -> Result<Self, Error> {
        Ok(CopyRecord {
            entry: serde_json::from_slice(&entry.to_canonical_json()?)?,
            mailbox,
            stamp,
        })
    }
    /// A record for an entry held unread, from the JSON it came as.
    pub fn held(json: &str, mailbox: u64, stamp: Moment) -> Result<Self, Error> {
        Ok(CopyRecord {
            entry: serde_json::from_str(json)?,
            mailbox,
            stamp,
        })
    }
    /// Its line: `{"entry":…,"mailbox":…,"stamp":"…"}` and a newline, the entry written as it came.
    pub fn line(&self) -> Result<Vec<u8>, Error> {
        if !canonical::is_safe_count(self.mailbox) || self.mailbox == 0 {
            return Err(Error::format("a record's mailbox number is out of range"));
        }
        let mut out = b"{\"entry\":".to_vec();
        out.extend_from_slice(serde_json::to_string(&self.entry)?.as_bytes());
        out.extend_from_slice(
            format!(
                ",\"mailbox\":{},\"stamp\":\"{}\"}}\n",
                self.mailbox,
                self.stamp.to_text()
            )
            .as_bytes(),
        );
        if out.len() > MAX_COPY_RECORD {
            return Err(Error::TooLarge {
                size: out.len(),
                limit: MAX_COPY_RECORD,
            });
        }
        Ok(out)
    }
    /// The entry, read as a bundle's entry is read: one to apply, or one to hold.
    pub fn received(&self) -> Result<Received, Error> {
        Received::from_json_value(self.entry.clone())
    }
    fn parse(line: &[u8]) -> Result<Self, Error> {
        let w: RecordWire = serde_json::from_slice(line)?;
        if w.mailbox == 0 {
            return Err(Error::format("a record's mailbox number is from 1"));
        }
        Ok(CopyRecord {
            entry: w.entry,
            mailbox: w.mailbox,
            stamp: w.stamp,
        })
    }
}

/// The records' count, length and hash, worked out in a first pass so the header can say them.
#[derive(Default)]
pub struct BodyPlan {
    records: u64,
    bytes: u64,
    hash: Sha256,
}

impl BodyPlan {
    /// An empty plan.
    pub fn new() -> Self {
        Self::default()
    }
    /// Counts one record's line.
    pub fn add(&mut self, line: &[u8]) {
        self.records += 1;
        self.bytes += line.len() as u64;
        self.hash.update(line);
    }
    /// The header for these records, unsigned.
    #[allow(clippy::too_many_arguments)]
    pub fn header(
        self,
        household: HouseholdId,
        made_by: DeviceId,
        made_at: Moment,
        position: u64,
        list_version: u64,
        key_number: u32,
        seal: CopySeal,
    ) -> CopyHeader {
        CopyHeader {
            version: COPY_FORMAT,
            household,
            made_by,
            made_at,
            position,
            list_version,
            key_number,
            records: self.records,
            bytes: self.bytes,
            chunks: chunks_for(self.bytes),
            body_hash: hex::encode(self.hash.finalize()),
            gaps: Vec::new(),
            seal,
            recovery_signature: None,
        }
    }
}

fn chunk_aad(header_digest: &str, index: u64, last: bool) -> Vec<u8> {
    format!(
        "{CHUNK_AAD}\n{header_digest}\n{index}\n{}",
        if last { "last" } else { "more" }
    )
    .into_bytes()
}

fn random_nonce() -> [u8; NONCE_BYTES] {
    let mut n = [0u8; NONCE_BYTES];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut n);
    n
}

/// Writes a copy as a stream: `start` gives the header's bytes; `push` takes each record's line, in order, and
/// gives the chunks ready so far; `finish` gives the last.
pub struct CopyWriter {
    key: CopyKey,
    header_bytes: Vec<u8>,
    digest: String,
    chunks: u64,
    index: u64,
    buf: Vec<u8>,
    written: u64,
    expected: u64,
}

impl CopyWriter {
    /// Signs `header` as `device` and gets ready to seal the records it describes under `key`.
    pub fn new(
        header: CopyHeader,
        device: DeviceId,
        signing: &DeviceSigningKey,
        key: CopyKey,
    ) -> Result<Self, Error> {
        if header.made_by != device {
            return Err(Error::format("a copy is signed by the device that made it"));
        }
        if header.chunks > MAX_COPY_CHUNKS {
            return Err(Error::TooLarge {
                size: header.bytes as usize,
                limit: MAX_COPY_BYTES as usize,
            });
        }
        let (chunks, expected) = (header.chunks, header.bytes);
        let signed = Signed::sign(header, device, signing)?;
        let header_bytes = canonical::to_vec(&signed)?;
        if header_bytes.len() > MAX_COPY_HEADER {
            return Err(Error::TooLarge {
                size: header_bytes.len(),
                limit: MAX_COPY_HEADER,
            });
        }
        let digest = hex::encode(Sha256::digest(&header_bytes));
        Ok(CopyWriter {
            key,
            header_bytes,
            digest,
            chunks,
            index: 0,
            buf: Vec::with_capacity(COPY_CHUNK),
            written: 0,
            expected,
        })
    }
    /// The magic, the header's length and the header.
    pub fn start(&self) -> Vec<u8> {
        let mut out = COPY_MAGIC.to_vec();
        out.extend_from_slice(&(self.header_bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.header_bytes);
        out
    }
    fn seal_chunk(&mut self, plain: &[u8], last: bool) -> Vec<u8> {
        let sealed = aead_seal(
            &self.key.0,
            random_nonce(),
            &chunk_aad(&self.digest, self.index, last),
            plain,
        );
        self.index += 1;
        let mut out = (sealed.len() as u32).to_be_bytes().to_vec();
        out.extend_from_slice(&sealed);
        out
    }
    /// Takes one record's line; gives the whole chunks it completes (nothing until one is full). The chunk that
    /// would be the last is kept back until `finish`, so only it is sealed as last.
    pub fn push(&mut self, line: &[u8]) -> Result<Vec<u8>, Error> {
        self.written += line.len() as u64;
        if self.written > self.expected {
            return Err(Error::format("more records than the header says"));
        }
        self.buf.extend_from_slice(line);
        let mut out = Vec::new();
        // A full chunk is sealed once more bytes are known to follow, so the last one is always `finish`'s.
        while self.buf.len() > COPY_CHUNK {
            let rest = self.buf.split_off(COPY_CHUNK);
            let full = std::mem::replace(&mut self.buf, rest);
            out.extend(self.seal_chunk(&full, false));
        }
        Ok(out)
    }
    /// The last chunk. Refused unless every byte the header promised was pushed.
    pub fn finish(mut self) -> Result<Vec<u8>, Error> {
        if self.written != self.expected {
            return Err(Error::format("fewer records than the header says"));
        }
        let last = std::mem::take(&mut self.buf);
        let out = self.seal_chunk(&last, true);
        if self.index != self.chunks {
            return Err(Error::format("the chunks don't match the header"));
        }
        Ok(out)
    }
}

/// Reads a copy as a stream: `feed` it bytes as they come; once `header` is there, check it with `check_header`
/// and `unlock` it; then `feed` gives records as their chunks open; `finish` says the copy was whole.
#[derive(Default)]
pub struct CopyReader {
    buf: Vec<u8>,
    header: Option<(Signed<CopyHeader>, String)>,
    key: Option<CopyKey>,
    index: u64,
    ended: bool,
    line: Vec<u8>,
    records: u64,
    bytes: u64,
    hash: Sha256,
}

impl CopyReader {
    /// A reader waiting for the first bytes.
    pub fn new() -> Self {
        Self::default()
    }
    /// The signed header, once its bytes have come.
    pub fn header(&self) -> Option<&Signed<CopyHeader>> {
        self.header.as_ref().map(|(h, _)| h)
    }
    /// Opens the copy key with `opener`, once the header is there and checked.
    pub fn unlock(&mut self, opener: CopyOpener<'_>) -> Result<(), Error> {
        let Some((h, _)) = &self.header else {
            return Err(Error::format("no header yet"));
        };
        let key = match (&h.body.seal, opener) {
            (CopySeal::Device { key, .. }, CopyOpener::Device(secret)) => {
                CopyKey::open_sealed(secret, key)?
            }
            (CopySeal::Recovery { key, recovery_key }, CopyOpener::Recovery(secret)) => {
                if secret.public_key().to_bytes() != recovery_key.to_bytes() {
                    return Err(Error::CannotOpen);
                }
                CopyKey::open_sealed(secret, key)?
            }
            (CopySeal::Invite { ticket_hash }, CopyOpener::Invite(code)) => {
                if code.ticket().hash() != *ticket_hash {
                    return Err(Error::CannotOpen);
                }
                CopyKey::for_invite(code)
            }
            _ => return Err(Error::CannotOpen),
        };
        self.key = Some(key);
        Ok(())
    }
    /// Takes the next bytes of the copy; gives the records whose chunks have opened.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<CopyRecord>, Error> {
        if self.ended && !bytes.is_empty() {
            return Err(Error::format("bytes after the copy's last chunk"));
        }
        self.buf.extend_from_slice(bytes);
        if self.header.is_none() {
            self.read_header()?;
        }
        let mut out = Vec::new();
        if self.key.is_none() {
            // Held until the caller has checked the header and unlocked it; what it feeds before is its own to bound.
            return Ok(out);
        }
        while let Some(chunk) = self.next_chunk()? {
            self.take_bytes(&chunk, &mut out)?;
        }
        Ok(out)
    }
    fn read_header(&mut self) -> Result<(), Error> {
        if self.buf.len() < COPY_MAGIC.len() + 4 {
            return Ok(());
        }
        if &self.buf[..COPY_MAGIC.len()] != COPY_MAGIC {
            return Err(Error::format("not a copy"));
        }
        let len_bytes: [u8; 4] = self.buf[8..12]
            .try_into()
            .map_err(|_| Error::format("header length"))?;
        let len = u32::from_be_bytes(len_bytes) as usize;
        if len > MAX_COPY_HEADER {
            return Err(Error::TooLarge {
                size: len,
                limit: MAX_COPY_HEADER,
            });
        }
        if self.buf.len() < 12 + len {
            return Ok(());
        }
        let header_bytes = self.buf[12..12 + len].to_vec();
        let signed: Signed<CopyHeader> = serde_json::from_slice(&header_bytes)?;
        if canonical::to_vec(&signed)? != header_bytes {
            return Err(Error::format("a copy's header is canonical JSON"));
        }
        let h = &signed.body;
        if h.version != COPY_FORMAT {
            return Err(Error::format(format!(
                "copy format {} isn't one this build reads",
                h.version
            )));
        }
        if h.made_by != signed.signer
            || h.chunks != chunks_for(h.bytes)
            || h.chunks > MAX_COPY_CHUNKS
            || h.body_hash.len() != 64
        {
            return Err(Error::format("a copy's header doesn't add up"));
        }
        self.buf.drain(..12 + len);
        self.header = Some((signed, hex::encode(Sha256::digest(&header_bytes))));
        Ok(())
    }
    fn next_chunk(&mut self) -> Result<Option<Zeroizing<Vec<u8>>>, Error> {
        if self.ended || self.buf.len() < 4 {
            return Ok(None);
        }
        let len = u32::from_be_bytes(
            self.buf[..4]
                .try_into()
                .map_err(|_| Error::format("chunk length"))?,
        ) as usize;
        if !(NONCE_BYTES + SEAL_TAG..=COPY_CHUNK + NONCE_BYTES + SEAL_TAG).contains(&len) {
            return Err(Error::format("a chunk of the wrong size"));
        }
        if self.buf.len() < 4 + len {
            return Ok(None);
        }
        let (Some((h, digest)), Some(key)) = (&self.header, &self.key) else {
            return Ok(None);
        };
        let last = self.index + 1 == h.body.chunks;
        let sealed: Vec<u8> = self.buf.drain(..4 + len).skip(4).collect();
        let plain = aead_open(&key.0, &chunk_aad(digest, self.index, last), &sealed)?;
        if !last && plain.len() != COPY_CHUNK {
            return Err(Error::format("a chunk that isn't full before the last"));
        }
        self.index += 1;
        self.ended = last;
        Ok(Some(plain))
    }
    fn take_bytes(&mut self, plain: &[u8], out: &mut Vec<CopyRecord>) -> Result<(), Error> {
        self.bytes += plain.len() as u64;
        self.hash.update(plain);
        for b in plain {
            self.line.push(*b);
            if *b == b'\n' {
                out.push(CopyRecord::parse(&self.line)?);
                self.records += 1;
                self.line.clear();
            } else if self.line.len() >= MAX_COPY_RECORD {
                return Err(Error::TooLarge {
                    size: self.line.len(),
                    limit: MAX_COPY_RECORD,
                });
            }
        }
        Ok(())
    }
    /// Says the copy was whole: its last chunk came, and the records' count, length and hash are the header's.
    pub fn finish(self) -> Result<(), Error> {
        let Some((h, _)) = &self.header else {
            return Err(Error::format("no header"));
        };
        if !self.ended || !self.buf.is_empty() || !self.line.is_empty() {
            return Err(Error::format(
                "the copy ends before its last chunk, or after it",
            ));
        }
        let h = &h.body;
        if self.records != h.records
            || self.bytes != h.bytes
            || hex::encode(self.hash.finalize()) != h.body_hash
        {
            return Err(Error::format(
                "the copy's records aren't the ones its header names",
            ));
        }
        Ok(())
    }
}

/// Checks a copy's header against what the loading device knows: its household, its list has reached the copy's,
/// and authenticity—either the maker belongs now and signed it, or (for a backup sealed to the household's
/// current recovery key) the header carries a valid signature from the current recovery signing key.
pub fn check_header(
    signed: &Signed<CopyHeader>,
    household: &HouseholdId,
    list: &MemberList,
) -> Result<(), Error> {
    let h = &signed.body;
    if h.household != *household {
        return Err(Error::format("a copy of another household"));
    }
    if list.version < h.list_version {
        return Err(Error::format(
            "the copy names a member list this device hasn't reached",
        ));
    }
    if signed.verify_member(list).is_ok() {
        return Ok(());
    }
    if let CopySeal::Recovery { recovery_key, .. } = &h.seal {
        if let Some(recovery) = &list.recovery {
            if recovery.sealing_key == *recovery_key
                && h.verify_recovery(&recovery.signing_key).is_ok()
            {
                return Ok(());
            }
        }
    }
    signed.verify_member(list).map(|_| ())
}

/// Checks a backup's header offline using only the recovery key's public halves (derived from the 24 recovery
/// words): verifies the backup is sealed to `recovery.sealing_key` and signed by `recovery.signing_key`.
pub fn verify_backup_offline(
    signed: &Signed<CopyHeader>,
    recovery: &RecoveryPublic,
) -> Result<(), Error> {
    let h = &signed.body;
    match &h.seal {
        CopySeal::Recovery { recovery_key, .. } if *recovery_key == recovery.sealing_key => {
            h.verify_recovery(&recovery.signing_key)
        }
        _ => Err(Error::BadSignature),
    }
}

impl InviteCode {
    pub(crate) fn copy_key_bytes(&self) -> Zeroizing<[u8; KEY_BYTES]> {
        crate::keys::derive(self.secret_bytes(), crate::keys::label::INVITE_COPY)
    }
}

#[cfg(test)]
mod tests;

/// The bytes of the nonce a member device sends after it receives a hello (formats section 16).
pub const NEAR_NONCE_BYTES: usize = 16;

/// A fresh nonce for a hello just received.
pub fn near_nonce() -> [u8; NEAR_NONCE_BYTES] {
    let mut n = [0u8; NEAR_NONCE_BYTES];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut n);
    n
}

/// The most bytes a near hello may be.
pub const MAX_NEAR_HELLO: usize = 4096;
/// The longest device name a near hello may carry, in characters.
pub const MAX_NEAR_NAME: usize = 64;

/// Side by side (formats section 16): the first message a new device sends inside the channel the two phones
/// open with the one-time secret its code showed. Its id, its two public keys and its name, signed by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NearHello {
    /// 1.
    pub version: u32,
    /// The device, with its keys, as a join carries them.
    pub keys: crate::membership::DeviceKeys,
    /// What the person called the device ("Nora's iPad"), to show before admitting it.
    pub name: String,
    /// The SHA-256, in hex, of the one-time secret its code showed: the member device checks it against the
    /// secret it scanned.
    pub secret_hash: String,
    /// When, by its clock.
    pub made_at: Moment,
}

impl Signable for NearHello {
    const CONTEXT: &'static str = "homefellow/v1/near/hello";
}

impl crate::membership::SelfSigned for NearHello {
    fn device(&self) -> DeviceId {
        self.keys.device
    }
    fn signing_key(&self) -> &crate::VerifyingKey {
        &self.keys.signing_key
    }
}

impl NearHello {
    /// The hello's bytes: the signed hello as canonical JSON.
    pub fn to_bytes(signed: &Signed<NearHello>) -> Result<Vec<u8>, Error> {
        canonical::to_vec(signed)
    }
    /// Reads a hello and checks it: within its limits, version 1, a name that is one, and signed by the device it
    /// names with the key it carries.
    pub fn parse(bytes: &[u8]) -> Result<Signed<NearHello>, Error> {
        if bytes.len() > MAX_NEAR_HELLO {
            return Err(Error::TooLarge {
                size: bytes.len(),
                limit: MAX_NEAR_HELLO,
            });
        }
        let signed: Signed<NearHello> = serde_json::from_slice(bytes)?;
        let name = signed.body.name.trim();
        if signed.body.version != 1
            || name.is_empty()
            || signed.body.name.chars().count() > MAX_NEAR_NAME
            || signed.body.name.chars().any(char::is_control)
        {
            return Err(Error::format("a near hello's version or name"));
        }
        signed.verify_self()?;
        Ok(signed)
    }
    /// The confirmation code both screens show (formats section 16): six digits, as "481 205".
    /// From the hello, the secret and the nonce the member device sent after it received the hello: the new device
    /// commits to its hello before it knows the nonce, so a hello ground to match one nonce's digits matches
    /// another's only by chance (one in a million).
    pub fn confirmation(hello: &[u8], secret: &[u8], nonce: &[u8; NEAR_NONCE_BYTES]) -> String {
        let mut h = Sha256::new();
        h.update(b"homefellow/v1/near/confirm\n");
        h.update((hello.len() as u64).to_be_bytes());
        h.update(hello);
        h.update((secret.len() as u64).to_be_bytes());
        h.update(secret);
        h.update(nonce);
        let d = h.finalize();
        let n = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 1_000_000;
        format!("{:03} {:03}", n / 1000, n % 1000)
    }
    /// What a copy made for this hello names in its seal (`pairing`): the hello's SHA-256, in hex.
    pub fn pairing(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }
}

/// Bytes as standard base64, as every part of a copy is written in JSON: for an app moving a copy in pieces.
pub fn piece_to_text(bytes: &[u8]) -> String {
    b64::encode(bytes)
}

/// Reads bytes written by [`piece_to_text`].
pub fn piece_from_text(text: &str) -> Result<Vec<u8>, Error> {
    b64::decode(text)
}
