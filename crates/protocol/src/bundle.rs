//! Bundles (formats section 10): one device's entries, in order, sealed together and signed.

use serde::{Deserialize, Serialize};

use crate::canonical;
use crate::clock::{clocks_not_rising, Clock};
use crate::entry::{Entry, Received};
use crate::ids::{DeviceId, HouseholdId};
use crate::keys::{aead_seal, DeviceSigningKey, HouseholdKey, KeyRing, Signature, NONCE_BYTES};
use crate::membership::MemberList;
use crate::value::Moment;
use crate::{b64, Error};

/// The bundle format this crate writes and reads.
pub const BUNDLE_FORMAT: u32 = 1;
/// A bundle's largest size: 256 KB of its JSON wire form, as `Bundle::to_bytes` writes it.
pub const MAX_BUNDLE_BYTES: usize = 256 * 1024;

const CONTEXT: &str = "homefellow/v1/bundle";

/// The same size accounting for streaming a queue and sealing a slice.
/// Each entry starts in the current bundle unless it would overflow it.
/// A single large entry still goes through the exact size check at sealing.
#[derive(Default)]
pub struct BundleSize {
    used: usize,
}

impl BundleSize {
    /// Count this entry. Returns true if it begins the next bundle.
    pub fn starts_next(&mut self, entry: &Entry) -> Result<bool, Error> {
        // Leave space for metadata and signature, base64 expansion and the JSON array.
        const BUDGET: usize = (MAX_BUNDLE_BYTES - 2048) / 4 * 3 - NONCE_BYTES - 16 - 2;
        let len = entry.to_canonical_json()?.len() + 1;
        let next = self.used > 0 && self.used + len > BUDGET;
        self.used = if next { len } else { self.used + len };
        Ok(next)
    }
}

/// A sealed, signed bundle. Everything but `sealed` is readable by the mailbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    /// The format version: 1.
    pub version: u32,
    /// The household.
    pub household: HouseholdId,
    /// Which household key sealed it.
    pub key_number: u32,
    /// The device whose entries it holds.
    pub device: DeviceId,
    /// The first entry's `number`.
    #[serde(deserialize_with = "canonical::count")]
    pub first: u64,
    /// The last entry's `number`.
    #[serde(deserialize_with = "canonical::count")]
    pub last: u64,
    /// The 24-byte nonce, then the entries as a canonical JSON array, sealed with XChaCha20-Poly1305.
    #[serde(with = "b64")]
    pub sealed: Vec<u8>,
    /// By the device's signing key, over everything above.
    pub signature: Signature,
}

/// The plain part. It is also the sealing's associated data, so the sealed part can't be moved under another.
#[derive(Serialize)]
struct Plain<'a> {
    version: u32,
    household: &'a HouseholdId,
    key_number: u32,
    device: &'a DeviceId,
    first: u64,
    last: u64,
}

#[derive(Serialize)]
struct SignedPart<'a> {
    #[serde(flatten)]
    plain: Plain<'a>,
    #[serde(with = "b64")]
    sealed: &'a [u8],
}

fn check_run<'a>(
    device: DeviceId,
    numbers: impl Iterator<Item = (DeviceId, u64)> + 'a,
) -> Result<(u64, u64), Error> {
    let mut range: Option<(u64, u64)> = None;
    for (d, n) in numbers {
        if d != device {
            return Err(Error::format("a bundle holds one device's entries"));
        }
        range = match range {
            None => Some((n, n)),
            Some((f, l)) if l.checked_add(1) == Some(n) => Some((f, n)),
            Some(_) => {
                return Err(Error::format(
                    "a bundle's entries are numbered in order with no gaps",
                ))
            }
        };
    }
    range.ok_or_else(|| Error::format("a bundle holds at least one entry"))
}

impl Bundle {
    /// Seals this device's entries under `key` and signs the bundle. The entries must be this device's, in
    /// order with no gaps, and the bundle must fit in 256 KB.
    pub fn seal(
        household: HouseholdId,
        entries: &[Entry],
        key: &HouseholdKey,
        device: DeviceId,
        signing: &DeviceSigningKey,
    ) -> Result<Bundle, Error> {
        let mut nonce = [0u8; NONCE_BYTES];
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut nonce);
        Self::seal_with_nonce(household, entries, key, device, signing, nonce)
    }

    pub(crate) fn seal_with_nonce(
        household: HouseholdId,
        entries: &[Entry],
        key: &HouseholdKey,
        device: DeviceId,
        signing: &DeviceSigningKey,
        nonce: [u8; NONCE_BYTES],
    ) -> Result<Bundle, Error> {
        // Each entry is checked before any of its numbers is used.
        for e in entries {
            e.check()?;
        }
        let (first, last) = check_run(device, entries.iter().map(|e| (e.device, e.number)))?;
        if !clocks_not_rising(None, entries.iter().map(|e| e.clock)).is_empty() {
            return Err(Error::format(
                "a device's entries have rising clocks in the order of their numbers",
            ));
        }
        let plain = Plain {
            version: BUNDLE_FORMAT,
            household: &household,
            key_number: key.number(),
            device: &device,
            first,
            last,
        };
        let aad = aad(&plain)?;
        let sealed = aead_seal(key.key(), nonce, &aad, &canonical::to_vec(entries)?);
        let signature = signing.sign(
            CONTEXT,
            &canonical::to_vec(&SignedPart {
                plain,
                sealed: &sealed,
            })?,
        );
        let b = Bundle {
            version: BUNDLE_FORMAT,
            household,
            key_number: key.number(),
            device,
            first,
            last,
            sealed,
            signature,
        };
        let size = b.to_bytes()?.len();
        if size > MAX_BUNDLE_BYTES {
            return Err(Error::TooLarge {
                size,
                limit: MAX_BUNDLE_BYTES,
            });
        }
        Ok(b)
    }

    /// Seals as many bundles as it takes, in order, each within 256 KB. Fails only if one entry alone is too big.
    pub fn seal_all(
        household: HouseholdId,
        entries: &[Entry],
        key: &HouseholdKey,
        device: DeviceId,
        signing: &DeviceSigningKey,
    ) -> Result<Vec<Bundle>, Error> {
        for e in entries {
            e.check()?;
        }
        check_run(device, entries.iter().map(|e| (e.device, e.number)))?;
        if !clocks_not_rising(None, entries.iter().map(|e| e.clock)).is_empty() {
            return Err(Error::format(
                "a device's entries have rising clocks in the order of their numbers",
            ));
        }
        let mut out = Vec::new();
        let mut start = 0;
        let mut size = BundleSize::default();
        for (i, e) in entries.iter().enumerate() {
            if size.starts_next(e)? {
                out.push(Bundle::seal(
                    household,
                    &entries[start..i],
                    key,
                    device,
                    signing,
                )?);
                start = i;
            }
        }
        if start < entries.len() {
            out.push(Bundle::seal(
                household,
                &entries[start..],
                key,
                device,
                signing,
            )?);
        }
        Ok(out)
    }

    fn plain(&self) -> Plain<'_> {
        Plain {
            version: self.version,
            household: &self.household,
            key_number: self.key_number,
            device: &self.device,
            first: self.first,
            last: self.last,
        }
    }

    /// Checks what anyone can check without the household key: the format, the household, that the sender is
    /// on the list and wasn't removed before `number` (the mailbox's number, or `None` before it has one), and
    /// the signature.
    pub fn verify(&self, list: &MemberList, number: Option<u64>) -> Result<(), Error> {
        if self.version > BUNDLE_FORMAT {
            return Err(Error::UnsupportedBundleVersion(self.version));
        }
        if self.version != BUNDLE_FORMAT {
            return Err(Error::format(format!(
                "bundle format {} is not known",
                self.version
            )));
        }
        if self.household != list.household {
            return Err(Error::format("bundle is for another household"));
        }
        if self.first == 0 || self.first > self.last {
            return Err(Error::format("bundle's entry numbers are wrong"));
        }
        let member = list.sender_at(&self.device, number)?;
        let signed = canonical::to_vec(&SignedPart {
            plain: self.plain(),
            sealed: &self.sealed,
        })?;
        member.signing_key.verify(CONTEXT, &signed, &self.signature)
    }

    /// Opens the entries with the key ring. Call `verify` first. Each entry must be the bundle's device's,
    /// numbered `first` to `last` in order. Entries needing newer rules come back held. Entries whose clocks
    /// don't rise are reported, not dropped; across bundles, call `OpenedBundle::not_rising_after`.
    pub fn open(&self, keys: &KeyRing) -> Result<OpenedBundle, Error> {
        let key = keys.get(self.key_number)?;
        let plain = key.open(&aad(&self.plain())?, &self.sealed)?;
        let list: Vec<serde_json::Value> = serde_json::from_slice(&plain)?;
        let entries = list
            .into_iter()
            .map(Received::from_json_value)
            .collect::<Result<Vec<_>, _>>()?;
        let (first, last) = check_run(
            self.device,
            entries.iter().map(|e| (e.device(), e.number())),
        )?;
        if (first, last) != (self.first, self.last) {
            return Err(Error::format("bundle's entries don't match its numbers"));
        }
        Ok(OpenedBundle { entries })
    }

    /// The bundle's JSON wire form, as sent to the mailbox (canonical, so its size is the same everywhere).
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        canonical::to_vec(self)
    }

    /// SHA-256 of the whole wire form (`to_bytes`: the plain part, the sealed part with its nonce, and the
    /// signature). Two bundles under the same device and numbers are the same bundle exactly when their
    /// fingerprints are equal. Sealing the same entries again picks a new nonce and so makes a different bundle:
    /// a device keeps the bytes it sent until the mailbox confirms them, and resends those.
    pub fn fingerprint(&self) -> Result<[u8; 32], Error> {
        use sha2::Digest;
        Ok(sha2::Sha256::digest(self.to_bytes()?).into())
    }

    /// Whether `other` is this same bundle, by `fingerprint`.
    pub fn is_same_bundle(&self, other: &Bundle) -> Result<bool, Error> {
        Ok(self.fingerprint()? == other.fingerprint()?)
    }

    /// Reads the wire form, refusing anything over 256 KB before parsing it.
    pub fn from_bytes(bytes: &[u8]) -> Result<Bundle, Error> {
        if bytes.len() > MAX_BUNDLE_BYTES {
            return Err(Error::TooLarge {
                size: bytes.len(),
                limit: MAX_BUNDLE_BYTES,
            });
        }
        Ok(serde_json::from_slice(bytes)?)
    }
}

fn aad(plain: &Plain<'_>) -> Result<Vec<u8>, Error> {
    let mut a = CONTEXT.as_bytes().to_vec();
    a.push(b'\n');
    a.extend_from_slice(&canonical::to_vec(plain)?);
    Ok(a)
}

/// A bundle's entries, opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedBundle {
    /// The entries, in the order of their numbers.
    pub entries: Vec<Received>,
}

impl OpenedBundle {
    /// The positions of entries to ignore because their clock isn't later than the last kept one before them,
    /// within this bundle alone.
    pub fn not_rising(&self) -> Vec<usize> {
        self.not_rising_after(None)
    }
    /// The same, given the clock of the last kept entry already held from this device.
    pub fn not_rising_after(&self, previous: Option<Clock>) -> Vec<usize> {
        clocks_not_rising(previous, self.entries.iter().map(Received::clock))
    }
}

/// A bundle with the two things the mailbox adds: its number in the household's count, and when it arrived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StampedBundle {
    /// Its number in this household, from 1, shared with membership changes.
    #[serde(deserialize_with = "canonical::count")]
    pub number: u64,
    /// When the mailbox received it. Every device sees the same stamp; it caps a clock set ahead.
    pub received: Moment,
    /// The bundle.
    pub bundle: Bundle,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::tests::{plate_entry, sams_phone};
    use crate::membership::tests::Phone;
    use crate::membership::Member;

    fn sam_key() -> DeviceSigningKey {
        DeviceSigningKey::from_secret_bytes(&[0x5a; 32])
    }
    fn household() -> HouseholdId {
        HouseholdId::parse("48000000000000000000000000000001").unwrap()
    }
    fn list() -> MemberList {
        let sealing = crate::keys::SealingSecretKey::from_secret_bytes(&[0x5b; 32]).public_key();
        MemberList {
            household: household(),
            version: 1,
            key_number: 1,
            key_changed_at: 1,
            as_of: 1,
            members: vec![Member {
                device: sams_phone(),
                signing_key: sam_key().verifying_key(),
                sealing_key: sealing,
                adult: true,
                joined_at: 1,
                removed_at: None,
            }],
            recovery: None,
            used_invites: Default::default(),
        }
    }
    fn hk() -> HouseholdKey {
        HouseholdKey::from_bytes(1, &[0x11; 32])
    }
    fn ring() -> KeyRing {
        [hk()].into_iter().collect()
    }

    #[test]
    fn sealed_then_opened_known_answer() {
        let entries = vec![plate_entry(41), plate_entry(42)];
        let b = Bundle::seal_with_nonce(
            household(),
            &entries,
            &hk(),
            sams_phone(),
            &sam_key(),
            [0x24; 24],
        )
        .unwrap();
        assert_eq!(
            b2s(&b.sealed[..24]),
            "242424242424242424242424242424242424242424242424"
        );
        // Pins the sealed bytes and the signature: any change to the plaintext, the associated data, the
        // cipher or the signed bytes changes these.
        assert_eq!(
            hex_sha(&b.sealed),
            "189d81bbc2d71c659ef948d343624ea0a01dc04b7655ff25245005dd25895e6d"
        );
        assert_eq!(
            b2s(&b.signature.0),
            "04e452e02f3c988fb738ad909d1a72b02f293b6f157450c6454ff8331562aa294661078fca146f5cf4eee92e6e36dbfc19ab4fe857d8cb1a489dccfd9ccb290a"
        );
        assert_eq!(
            hex_sha(&b.to_bytes().unwrap()),
            "5def16568218a8e123909fba1a7902563445c09e24707d0846d7f32846fa519e"
        );
        b.verify(&list(), None).unwrap();
        let opened = b.open(&ring()).unwrap();
        assert_eq!(
            opened.entries,
            entries.into_iter().map(Received::Known).collect::<Vec<_>>()
        );
        assert!(opened.not_rising().is_empty());
        assert_eq!(Bundle::from_bytes(&b.to_bytes().unwrap()).unwrap(), b);
    }

    fn b2s(b: &[u8]) -> String {
        hex::encode(b)
    }
    fn hex_sha(b: &[u8]) -> String {
        use sha2::Digest;
        hex::encode(sha2::Sha256::digest(b))
    }

    #[test]
    fn the_wrong_key_fails() {
        let b = Bundle::seal(
            household(),
            &[plate_entry(1)],
            &hk(),
            sams_phone(),
            &sam_key(),
        )
        .unwrap();
        let wrong: KeyRing = [HouseholdKey::from_bytes(1, &[0x12; 32])]
            .into_iter()
            .collect();
        assert_eq!(b.open(&wrong), Err(Error::CannotOpen));
        let other_number: KeyRing = [HouseholdKey::from_bytes(2, &[0x11; 32])]
            .into_iter()
            .collect();
        assert_eq!(b.open(&other_number), Err(Error::UnknownKey(1)));
    }

    #[test]
    fn one_changed_byte_anywhere_fails() {
        let b = Bundle::seal(
            household(),
            &[plate_entry(1), plate_entry(2)],
            &hk(),
            sams_phone(),
            &sam_key(),
        )
        .unwrap();
        // Every byte of the nonce, a spread through the ciphertext, and every byte of the tag. All of them is slow
        // in an unoptimised build, and each one fails for the same reason.
        let n = b.sealed.len();
        for i in (0..24).chain((24..n - 16).step_by(23)).chain(n - 16..n) {
            let mut t = b.clone();
            t.sealed[i] ^= 0x01;
            assert!(t.verify(&list(), None).is_err(), "sealed byte {i}");
            assert!(t.open(&ring()).is_err(), "sealed byte {i}");
        }
        for i in 0..64 {
            let mut t = b.clone();
            t.signature.0[i] ^= 0x01;
            assert!(t.verify(&list(), None).is_err(), "signature byte {i}");
        }
        let mut t = b.clone();
        t.last = 3;
        assert!(t.verify(&list(), None).is_err());
        assert!(t.open(&ring()).is_err());
        let mut t = b.clone();
        t.key_number = 2;
        assert!(t.verify(&list(), None).is_err());
        let mut t = b;
        t.first = 2;
        assert!(t.verify(&list(), None).is_err());
    }

    #[test]
    fn a_device_not_on_the_list_or_removed_is_refused() {
        let stranger = Phone::new();
        let mut e = plate_entry(1);
        e.device = stranger.id;
        e.clock = crate::Clock::new(1, 0, stranger.id).unwrap();
        let b = Bundle::seal(household(), &[e], &hk(), stranger.id, &stranger.sign).unwrap();
        assert_eq!(b.verify(&list(), None), Err(Error::NotAMember));
        // Sam's own bundle, but signed by the stranger's key.
        let forged = Bundle::seal(
            household(),
            &[plate_entry(1)],
            &hk(),
            sams_phone(),
            &stranger.sign,
        )
        .unwrap();
        assert_eq!(forged.verify(&list(), None), Err(Error::BadSignature));
        // Joined at 2, removed at 10: bundles numbered 3 to 9 count, and none at or beyond either edge.
        let mut l = list();
        l.members[0].joined_at = 2;
        l.members[0].removed_at = Some(10);
        let ok = Bundle::seal(
            household(),
            &[plate_entry(1)],
            &hk(),
            sams_phone(),
            &sam_key(),
        )
        .unwrap();
        for n in [1, 2, 10, 11] {
            assert_eq!(ok.verify(&l, Some(n)), Err(Error::NotAMember), "{n}");
        }
        for n in [3, 9] {
            assert!(ok.verify(&l, Some(n)).is_ok(), "{n}");
        }
        assert_eq!(ok.verify(&l, None), Err(Error::NotAMember));
        let mut other_home = list();
        other_home.household = HouseholdId::random();
        assert!(ok.verify(&other_home, None).is_err());
    }

    #[test]
    fn a_bundle_from_before_its_sender_joined_is_refused() {
        // The review's probe: a device that joined at 10 had bundles numbered 2 and 10 accepted.
        let mut l = list();
        l.members[0].joined_at = 10;
        let b = Bundle::seal(
            household(),
            &[plate_entry(1)],
            &hk(),
            sams_phone(),
            &sam_key(),
        )
        .unwrap();
        assert_eq!(b.verify(&l, Some(2)), Err(Error::NotAMember));
        assert_eq!(b.verify(&l, Some(10)), Err(Error::NotAMember));
        assert!(b.verify(&l, Some(11)).is_ok());
    }

    #[test]
    fn a_devices_clocks_must_rise_in_number_order() {
        // The review's probe: two entries with one clock were sealed, opened, and won in either order.
        let mut second = plate_entry(2);
        second.clock = plate_entry(1).clock;
        let s = |es: &[Entry]| Bundle::seal(household(), es, &hk(), sams_phone(), &sam_key());
        assert!(s(&[plate_entry(1), second.clone()]).is_err());
        assert!(Bundle::seal_all(
            household(),
            &[plate_entry(1), second.clone()],
            &hk(),
            sams_phone(),
            &sam_key()
        )
        .is_err());
        let mut earlier = plate_entry(2);
        earlier.clock = crate::Clock::new(1, 0, sams_phone()).unwrap();
        assert!(s(&[plate_entry(1), earlier]).is_err());

        // A bundle another version built anyway is opened, and the entry is reported.
        let plain = Plain {
            version: 1,
            household: &household(),
            key_number: 1,
            device: &sams_phone(),
            first: 1,
            last: 2,
        };
        let a = aad(&plain).unwrap();
        let entries = vec![plate_entry(1), second];
        let sealed = aead_seal(
            hk().key(),
            [0; 24],
            &a,
            &canonical::to_vec(&entries).unwrap(),
        );
        let signature = sam_key().sign(
            CONTEXT,
            &canonical::to_vec(&SignedPart {
                plain,
                sealed: &sealed,
            })
            .unwrap(),
        );
        let b = Bundle {
            version: 1,
            household: household(),
            key_number: 1,
            device: sams_phone(),
            first: 1,
            last: 2,
            sealed,
            signature,
        };
        b.verify(&list(), None).unwrap();
        let opened = b.open(&ring()).unwrap();
        assert_eq!(opened.not_rising(), vec![1]);
        // Across bundles: an entry no later than the last one already held is ignored.
        assert_eq!(
            opened.not_rising_after(Some(plate_entry(1).clock)),
            vec![0, 1]
        );
        assert_eq!(
            opened.not_rising_after(Some(crate::Clock::new(0, 0, sams_phone()).unwrap())),
            vec![1]
        );
    }

    #[test]
    fn entries_must_be_one_devices_in_order() {
        let s = |es: &[Entry]| Bundle::seal(household(), es, &hk(), sams_phone(), &sam_key());
        assert!(s(&[]).is_err());
        assert!(s(&[plate_entry(1), plate_entry(3)]).is_err());
        assert!(s(&[plate_entry(2), plate_entry(1)]).is_err());
        let mut other = plate_entry(2);
        other.device = DeviceId::random();
        assert!(s(&[plate_entry(1), other]).is_err());
    }

    #[test]
    fn the_256_kb_limit() {
        let mut big = plate_entry(1);
        big.changes[0].value = crate::Value::text(&"x".repeat(MAX_BUNDLE_BYTES));
        assert!(matches!(
            Bundle::seal(household(), &[big.clone()], &hk(), sams_phone(), &sam_key()),
            Err(Error::TooLarge { .. })
        ));
        assert!(Bundle::seal_all(household(), &[big], &hk(), sams_phone(), &sam_key()).is_err());
        assert!(matches!(
            Bundle::from_bytes(&vec![b' '; MAX_BUNDLE_BYTES + 1]),
            Err(Error::TooLarge { .. })
        ));

        // Many middling entries split into bundles that each fit and together hold them all, in order.
        let entries: Vec<Entry> = (1..=40)
            .map(|n| {
                let mut e = plate_entry(n);
                e.changes[0].value = crate::Value::text(&"y".repeat(20_000));
                e
            })
            .collect();
        let bundles =
            Bundle::seal_all(household(), &entries, &hk(), sams_phone(), &sam_key()).unwrap();
        // Pin the pre-streaming split for a fixed queue, independently
        // of the size counter the store and the sealer share.
        assert_eq!(
            bundles
                .iter()
                .map(|b| (b.first, b.last))
                .collect::<Vec<_>>(),
            [(1, 9), (10, 18), (19, 27), (28, 36), (37, 40)]
        );
        let mut opened = Vec::new();
        for b in &bundles {
            assert!(b.to_bytes().unwrap().len() <= MAX_BUNDLE_BYTES);
            b.verify(&list(), None).unwrap();
            opened.extend(b.open(&ring()).unwrap().entries);
        }
        assert_eq!(
            opened,
            entries.into_iter().map(Received::Known).collect::<Vec<_>>()
        );
    }

    #[test]
    fn held_entries_come_back_held() {
        // Build a bundle the way a newer version would: an entry needing rules version 2, with a field this
        // version doesn't know.
        let mut json = serde_json::to_value(plate_entry(1)).unwrap();
        json["needs"] = 2.into();
        json["standing"] = "suggested".into();
        let plain = Plain {
            version: 1,
            household: &household(),
            key_number: 1,
            device: &sams_phone(),
            first: 1,
            last: 1,
        };
        let a = aad(&plain).unwrap();
        let sealed = aead_seal(
            hk().key(),
            [0; 24],
            &a,
            &canonical::to_vec(&vec![json]).unwrap(),
        );
        let signature = sam_key().sign(
            CONTEXT,
            &canonical::to_vec(&SignedPart {
                plain,
                sealed: &sealed,
            })
            .unwrap(),
        );
        let b = Bundle {
            version: 1,
            household: household(),
            key_number: 1,
            device: sams_phone(),
            first: 1,
            last: 1,
            sealed,
            signature,
        };
        b.verify(&list(), None).unwrap();
        let got = b.open(&ring()).unwrap();
        assert!(
            matches!(&got.entries[0], Received::Held(h) if h.needs == 2 && h.json.contains("standing"))
        );
    }

    #[test]
    fn stamped_bundles_round_trip() {
        let b = Bundle::seal(
            household(),
            &[plate_entry(1)],
            &hk(),
            sams_phone(),
            &sam_key(),
        )
        .unwrap();
        let s = StampedBundle {
            number: 7,
            received: Moment::parse("2026-12-02T19:10:45.000Z").unwrap(),
            bundle: b,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<StampedBundle>(&json).unwrap(), s);
    }

    #[test]
    fn the_same_bundle_is_known_by_its_fingerprint() {
        let entries = [plate_entry(1)];
        let a = Bundle::seal_with_nonce(
            household(),
            &entries,
            &hk(),
            sams_phone(),
            &sam_key(),
            [1; 24],
        )
        .unwrap();
        let again = Bundle::from_bytes(&a.to_bytes().unwrap()).unwrap();
        assert!(a.is_same_bundle(&again).unwrap());
        // The same entries sealed again (a new nonce), or other entries under the same numbers, differ.
        let resealed = Bundle::seal_with_nonce(
            household(),
            &entries,
            &hk(),
            sams_phone(),
            &sam_key(),
            [2; 24],
        )
        .unwrap();
        assert!(!a.is_same_bundle(&resealed).unwrap());
        let mut other = plate_entry(1);
        other.changes[0].value = crate::Value::text("XYZ 999");
        let forked = Bundle::seal_with_nonce(
            household(),
            &[other],
            &hk(),
            sams_phone(),
            &sam_key(),
            [1; 24],
        )
        .unwrap();
        assert_eq!((forked.first, forked.last), (a.first, a.last));
        assert!(!a.is_same_bundle(&forked).unwrap());
        assert_eq!(a.fingerprint().unwrap().len(), 32);
    }
}
