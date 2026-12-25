//! Keys and sealing (formats section 8). Every primitive comes from a well-known crate:
//! Ed25519 (ed25519-dalek), XChaCha20-Poly1305 (chacha20poly1305), the X25519 sealed box (crypto_box, the same
//! construction as libsodium's `crypto_box_seal`), HKDF and HMAC with SHA-256, and BIP-39's English word list.
//!
//! Secret types print no secret in `Debug` and are zeroed when dropped.

use std::collections::BTreeMap;
use std::fmt;

use blake2::digest::consts::U24;
use blake2::Blake2b;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use curve25519_dalek::montgomery::MontgomeryPoint;
use ed25519_dalek::Signer;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::ids::RowId;
use crate::value::text_form;
use crate::{b64, Error};

/// Bytes of a household key, a wrap key, and every derived secret.
pub const KEY_BYTES: usize = 32;
/// Bytes of an XChaCha20-Poly1305 nonce.
pub const NONCE_BYTES: usize = 24;

/// HKDF-SHA-256 with no salt: 32 bytes for one label. Each use has its own label so no two values coincide.
pub(crate) fn derive(ikm: &[u8], label: &str) -> Zeroizing<[u8; KEY_BYTES]> {
    let mut out = Zeroizing::new([0u8; KEY_BYTES]);
    Hkdf::<Sha256>::new(None, ikm)
        .expand(label.as_bytes(), out.as_mut())
        .expect("32 bytes is a valid length");
    out
}

/// The labels for every HKDF use. Changing one changes a format.
pub(crate) mod label {
    pub const INVITE_TICKET: &str = "homefellow/v1/invite/ticket";
    pub const INVITE_WRAP: &str = "homefellow/v1/invite/wrap";
    pub const INVITE_COPY: &str = "homefellow/v1/invite/copy";
    pub const RECOVERY_KEY: &str = "homefellow/v1/recovery/key";
    pub const RECOVERY_TICKET: &str = "homefellow/v1/recovery/ticket";
    pub const RECOVERY_SIGN: &str = "homefellow/v1/recovery/sign";
    pub const INVITE_SIGN: &str = "homefellow/v1/invite/sign";
    pub const FILE_ADDRESS: &str = "homefellow/v1/file/address";
}

fn random_array<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    OsRng.fill_bytes(&mut b);
    b
}

/// Seals with XChaCha20-Poly1305: the 24-byte nonce, then the ciphertext and tag. `aad` is bound but not sealed.
pub(crate) fn aead_seal(
    key: &[u8; KEY_BYTES],
    nonce: [u8; NONCE_BYTES],
    aad: &[u8],
    plaintext: &[u8],
) -> Vec<u8> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .expect("sealing can't fail");
    let mut out = Vec::with_capacity(NONCE_BYTES + ct.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    out
}

/// Opens what `aead_seal` made, or fails if the key, the nonce, the ciphertext or `aad` differ.
pub(crate) fn aead_open(
    key: &[u8; KEY_BYTES],
    aad: &[u8],
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, Error> {
    if sealed.len() < NONCE_BYTES {
        return Err(Error::CannotOpen);
    }
    let (nonce, ct) = sealed.split_at(NONCE_BYTES);
    let cipher = XChaCha20Poly1305::new(key.into());
    cipher
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ct, aad })
        .map(Zeroizing::new)
        .map_err(|_| Error::CannotOpen)
}

/// An Ed25519 signature.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signature(#[serde(with = "b64::array")] pub [u8; 64]);

impl fmt::Debug for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Signature({})", b64::encode(&self.0))
    }
}

/// The public half of a device's signing key, as it is on the member list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct VerifyingKey(ed25519_dalek::VerifyingKey);

impl VerifyingKey {
    /// From its 32 bytes; refused if they aren't a valid Ed25519 point.
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, Error> {
        let key = ed25519_dalek::VerifyingKey::from_bytes(bytes)
            .map_err(|_| Error::format("bad Ed25519 public key"))?;
        // A small-order key would let one signature verify for many messages.
        if key.is_weak() {
            return Err(Error::WeakKey);
        }
        Ok(VerifyingKey(key))
    }
    /// Its 32 bytes.
    pub fn to_bytes(&self) -> [u8; 32] {
        self.0.to_bytes()
    }
    /// Checks `signature` over `context` then `message`. Strict: refuses weak keys and malleable signatures.
    pub(crate) fn verify(
        &self,
        context: &str,
        message: &[u8],
        signature: &Signature,
    ) -> Result<(), Error> {
        let sig = ed25519_dalek::Signature::from_bytes(&signature.0);
        if self.0.is_weak() {
            return Err(Error::BadSignature);
        }
        self.0
            .verify_strict(&with_context(context, message), &sig)
            .map_err(|_| Error::BadSignature)?;
        Ok(())
    }
}

impl fmt::Debug for VerifyingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VerifyingKey({})", b64::encode(&self.to_bytes()))
    }
}

impl Serialize for VerifyingKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        b64::array::serialize(&self.to_bytes(), s)
    }
}

impl<'de> Deserialize<'de> for VerifyingKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let bytes: [u8; 32] = b64::array::deserialize(d)?;
        VerifyingKey::from_bytes(&bytes).map_err(serde::de::Error::custom)
    }
}

/// Every signature covers a context naming what is signed, so a signature over one kind of message can never
/// be passed off as another.
fn with_context(context: &str, message: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(context.len() + 1 + message.len());
    m.extend_from_slice(context.as_bytes());
    m.push(b'\n');
    m.extend_from_slice(message);
    m
}

/// A device's signing key (Ed25519). Kept in the device's secure storage and never backed up.
pub struct DeviceSigningKey(ed25519_dalek::SigningKey);

impl DeviceSigningKey {
    /// A new random key.
    pub fn generate() -> Self {
        DeviceSigningKey(ed25519_dalek::SigningKey::generate(&mut OsRng))
    }
    /// The key from its 32 secret bytes, as read from secure storage.
    pub fn from_secret_bytes(bytes: &[u8; 32]) -> Self {
        DeviceSigningKey(ed25519_dalek::SigningKey::from_bytes(bytes))
    }
    /// Its 32 secret bytes, for secure storage only.
    pub fn to_secret_bytes(&self) -> Zeroizing<[u8; 32]> {
        Zeroizing::new(self.0.to_bytes())
    }
    /// The public half.
    pub fn verifying_key(&self) -> VerifyingKey {
        VerifyingKey(self.0.verifying_key())
    }
    pub(crate) fn sign(&self, context: &str, message: &[u8]) -> Signature {
        Signature(self.0.sign(&with_context(context, message)).to_bytes())
    }
}

impl fmt::Debug for DeviceSigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceSigningKey(public {:?})", self.verifying_key())
    }
}

/// The public half of an X25519 sealing key: a device's, or the recovery key's.
#[derive(Clone, PartialEq, Eq)]
pub struct SealingPublicKey(crypto_box::PublicKey);

/// Whether X25519 with this public point gives a shared secret anyone could work out. A clamped scalar is a
/// multiple of 8 and smaller than 8 times the group order, so it sends exactly the small-order points (on the
/// curve or its twist) to zero: one multiplication by any clamped scalar tells them apart.
fn is_non_contributory(public: &[u8; 32]) -> bool {
    MontgomeryPoint(*public).mul_clamped([0x5a; 32]).to_bytes() == [0u8; 32]
}

impl SealingPublicKey {
    /// From its 32 bytes. Refused if it is a low-order point, whose shared secret anyone could work out.
    pub fn from_bytes(bytes: [u8; 32]) -> Result<Self, Error> {
        if is_non_contributory(&bytes) {
            return Err(Error::WeakKey);
        }
        Ok(SealingPublicKey(crypto_box::PublicKey::from_bytes(bytes)))
    }
    /// Its 32 bytes.
    pub fn to_bytes(&self) -> [u8; 32] {
        self.0.to_bytes()
    }
    /// A sealed box to this key, the construction of libsodium's `crypto_box_seal`: an ephemeral X25519 key,
    /// the nonce BLAKE2b-24(ephemeral public, recipient public), XSalsa20-Poly1305. Composed here only so the
    /// shared secret can be refused if it is all zeros, a second line behind `from_bytes`.
    pub(crate) fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, Error> {
        let ephemeral = crypto_box::SecretKey::generate(&mut OsRng);
        let shared = Zeroizing::new(
            MontgomeryPoint(self.to_bytes())
                .mul_clamped(ephemeral.to_bytes())
                .to_bytes(),
        );
        if *shared == [0u8; 32] {
            return Err(Error::WeakKey);
        }
        let ephemeral_public = ephemeral.public_key();
        let mut h = Blake2b::<U24>::new();
        h.update(ephemeral_public.as_bytes());
        h.update(self.0.as_bytes());
        let nonce = h.finalize();
        let ct = crypto_box::SalsaBox::new(&self.0, &ephemeral)
            .encrypt(&nonce, plaintext)
            .map_err(|_| Error::CannotOpen)?;
        let mut out = Vec::with_capacity(32 + ct.len());
        out.extend_from_slice(ephemeral_public.as_bytes());
        out.extend_from_slice(&ct);
        Ok(out)
    }
}

impl fmt::Debug for SealingPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SealingPublicKey({})", b64::encode(&self.to_bytes()))
    }
}

impl Serialize for SealingPublicKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        b64::array::serialize(&self.to_bytes(), s)
    }
}

impl<'de> Deserialize<'de> for SealingPublicKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        SealingPublicKey::from_bytes(b64::array::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

/// An X25519 sealing key's secret half: a device's (to receive new household keys), or the recovery key's.
pub struct SealingSecretKey(crypto_box::SecretKey);

impl SealingSecretKey {
    /// A new random key.
    pub fn generate() -> Self {
        SealingSecretKey(crypto_box::SecretKey::generate(&mut OsRng))
    }
    /// The key from its 32 secret bytes, as read from secure storage.
    pub fn from_secret_bytes(bytes: &[u8; 32]) -> Self {
        SealingSecretKey(crypto_box::SecretKey::from_bytes(*bytes))
    }
    /// Its 32 secret bytes, for secure storage only.
    pub fn to_secret_bytes(&self) -> Zeroizing<[u8; 32]> {
        Zeroizing::new(self.0.to_bytes())
    }
    /// The public half.
    pub fn public_key(&self) -> SealingPublicKey {
        SealingPublicKey(self.0.public_key())
    }
    pub(crate) fn open(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        self.0
            .unseal(sealed)
            .map(Zeroizing::new)
            .map_err(|_| Error::CannotOpen)
    }
}

impl fmt::Debug for SealingSecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SealingSecretKey(public {:?})", self.public_key())
    }
}

/// A household key: 32 random bytes and its number, from 1. Bundles and files are sealed under it.
#[derive(Clone)]
pub struct HouseholdKey {
    number: u32,
    key: Zeroizing<[u8; KEY_BYTES]>,
}

impl HouseholdKey {
    /// A new random key with this number.
    pub fn generate(number: u32) -> Self {
        HouseholdKey {
            number,
            key: Zeroizing::new(random_array()),
        }
    }
    /// The key from its number and bytes.
    pub fn from_bytes(number: u32, bytes: &[u8; KEY_BYTES]) -> Self {
        HouseholdKey {
            number,
            key: Zeroizing::new(*bytes),
        }
    }
    /// Its number.
    pub fn number(&self) -> u32 {
        self.number
    }
    /// Its secret bytes, for secure storage only.
    pub fn secret_bytes(&self) -> &[u8; KEY_BYTES] {
        &self.key
    }
    pub(crate) fn seal(&self, aad: &[u8], plaintext: &[u8]) -> Vec<u8> {
        aead_seal(&self.key, random_array(), aad, plaintext)
    }
    pub(crate) fn open(&self, aad: &[u8], sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        aead_open(&self.key, aad, sealed)
    }
    pub(crate) fn key(&self) -> &[u8; KEY_BYTES] {
        &self.key
    }

    /// This key sealed to one device's sealing key, or to the recovery key. The number is sealed with it.
    pub fn seal_to(&self, recipient: &SealingPublicKey) -> Result<SealedHouseholdKey, Error> {
        let mut plain = Zeroizing::new(Vec::with_capacity(4 + KEY_BYTES));
        plain.extend_from_slice(&self.number.to_be_bytes());
        plain.extend_from_slice(self.key.as_ref());
        Ok(SealedHouseholdKey {
            key_number: self.number,
            sealed: recipient.seal(&plain)?,
        })
    }

    // HMAC-SHA-256 of the file's id under a key derived from this key, first 16 bytes. Only `KeyRing` calls it,
    // and only with key 1.
    fn file_address(&self, file: &RowId) -> FileAddress {
        let mac_key = derive(self.key.as_ref(), label::FILE_ADDRESS);
        let mut mac =
            <Hmac<Sha256> as Mac>::new_from_slice(mac_key.as_ref()).expect("any key length");
        mac.update(file.to_text().as_bytes());
        let tag = mac.finalize().into_bytes();
        let mut out = [0u8; 16];
        out.copy_from_slice(&tag[..16]);
        FileAddress(out)
    }
}

impl fmt::Debug for HouseholdKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HouseholdKey({})", self.number)
    }
}

/// The length of a sealed household key: the ephemeral public key (32), the tag (16), and the key number and
/// key sealed inside (4 + 32).
pub const SEALED_KEY_BYTES: usize = 32 + 16 + 4 + KEY_BYTES;

/// A household key sealed to one X25519 public key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SealedKeyWire")]
pub struct SealedHouseholdKey {
    /// Which key it is, readable so the device knows what it is collecting.
    pub key_number: u32,
    /// The sealed box.
    #[serde(with = "b64")]
    pub sealed: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SealedKeyWire {
    key_number: u32,
    #[serde(with = "b64")]
    sealed: Vec<u8>,
}

impl TryFrom<SealedKeyWire> for SealedHouseholdKey {
    type Error = Error;
    fn try_from(w: SealedKeyWire) -> Result<Self, Error> {
        let k = SealedHouseholdKey {
            key_number: w.key_number,
            sealed: w.sealed,
        };
        k.check_shape()?;
        Ok(k)
    }
}

impl SealedHouseholdKey {
    /// What can be checked without the secret key: the box is exactly as long as this construction makes it,
    /// and its ephemeral public key isn't a low-order point. It can't show the contents are right; the
    /// recipient finds that out on opening.
    pub fn check_shape(&self) -> Result<(), Error> {
        if self.key_number == 0 || self.sealed.len() != SEALED_KEY_BYTES {
            return Err(Error::MalformedSealedKey);
        }
        let mut ephemeral = [0u8; 32];
        ephemeral.copy_from_slice(&self.sealed[..32]);
        SealingPublicKey::from_bytes(ephemeral).map_err(|_| Error::MalformedSealedKey)?;
        Ok(())
    }

    /// Opens it with the matching secret key, checking the number sealed inside against the one outside.
    pub fn open(&self, secret: &SealingSecretKey) -> Result<HouseholdKey, Error> {
        let plain = secret.open(&self.sealed)?;
        if plain.len() != 4 + KEY_BYTES {
            return Err(Error::CannotOpen);
        }
        let number = u32::from_be_bytes(plain[..4].try_into().expect("4 bytes"));
        if number != self.key_number {
            return Err(Error::CannotOpen);
        }
        let mut key = [0u8; KEY_BYTES];
        key.copy_from_slice(&plain[4..]);
        let hk = HouseholdKey::from_bytes(number, &key);
        key.zeroize();
        Ok(hk)
    }
}

/// Where a file is kept at the mailbox: 16 bytes, written as 32 lower-case hex characters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FileAddress([u8; 16]);

impl FileAddress {
    /// Parses 32 lower-case hex characters.
    pub fn parse(s: &str) -> Result<Self, Error> {
        crate::ids::DeviceId::parse(s).map(|d| FileAddress(*d.as_bytes()))
    }
    /// Writes 32 lower-case hex characters.
    pub fn to_text(&self) -> String {
        hex::encode(self.0)
    }
}
text_form!(FileAddress);

/// Every household key a device holds, by number.
#[derive(Clone, Default, Debug)]
pub struct KeyRing(BTreeMap<u32, HouseholdKey>);

impl KeyRing {
    /// An empty ring.
    pub fn new() -> Self {
        KeyRing::default()
    }
    /// Adds a key, replacing any with the same number.
    pub fn insert(&mut self, key: HouseholdKey) {
        self.0.insert(key.number, key);
    }
    /// The key with this number.
    pub fn get(&self, number: u32) -> Result<&HouseholdKey, Error> {
        self.0.get(&number).ok_or(Error::UnknownKey(number))
    }
    /// The address a file is stored and fetched by at the mailbox. Always made with the household's first key
    /// (number 1), whatever keys came later, so one file's address never changes: HMAC-SHA-256 of the file's id
    /// under a key derived from key 1, first 16 bytes. The mailbox can't tell whether it holds a photo it has
    /// seen elsewhere.
    pub fn file_address(&self, file: &RowId) -> Result<FileAddress, Error> {
        Ok(self.get(1)?.file_address(file))
    }
    /// The highest-numbered key, which new bundles are sealed with.
    pub fn current(&self) -> Option<&HouseholdKey> {
        self.0.values().next_back()
    }
    /// Every key, lowest number first.
    pub fn iter(&self) -> impl Iterator<Item = &HouseholdKey> {
        self.0.values()
    }
}

impl FromIterator<HouseholdKey> for KeyRing {
    fn from_iter<I: IntoIterator<Item = HouseholdKey>>(iter: I) -> Self {
        let mut r = KeyRing::new();
        for k in iter {
            r.insert(k);
        }
        r
    }
}

/// A bearer secret shown to the mailbox once, to join or to recover. The mailbox keeps only its hash.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket(#[serde(with = "b64::array")] pub(crate) [u8; KEY_BYTES]);

impl Ticket {
    /// Its SHA-256, which is what the mailbox stores and checks against.
    pub fn hash(&self) -> TicketHash {
        TicketHash(Sha256::digest(self.0).into())
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl fmt::Debug for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ticket(hash {:?})", self.hash())
    }
}

/// The SHA-256 of a ticket.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TicketHash(#[serde(with = "b64::array")] pub [u8; 32]);

impl fmt::Debug for TicketHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TicketHash({})", hex::encode(self.0))
    }
}

/// The recovery code: 24 words from BIP-39's English list (256 bits and a checksum). The recovery key's secret
/// half exists only as this code.
pub struct RecoveryCode(pub(crate) Zeroizing<[u8; 32]>);

impl RecoveryCode {
    /// A new random code.
    pub fn generate() -> Self {
        RecoveryCode(Zeroizing::new(random_array()))
    }
    /// Reads the 24 words, in any case and with any spacing. Refused if a word or the checksum is wrong.
    pub fn parse(words: &str) -> Result<Self, Error> {
        let normal = Zeroizing::new(
            words
                .split_whitespace()
                .map(str::to_lowercase)
                .collect::<Vec<_>>()
                .join(" "),
        );
        let m = bip39::Mnemonic::parse_normalized(&normal)
            .map_err(|e| Error::format(format!("recovery code: {e}")))?;
        let (entropy, len) = m.to_entropy_array();
        let entropy = Zeroizing::new(entropy);
        if len != 32 {
            return Err(Error::format("a recovery code has 24 words"));
        }
        let mut bytes = Zeroizing::new([0u8; 32]);
        bytes.copy_from_slice(&entropy[..32]);
        Ok(RecoveryCode(bytes))
    }
    /// The 24 words, separated by single spaces, to show once.
    pub fn words(&self) -> Zeroizing<String> {
        let m = bip39::Mnemonic::from_entropy(self.0.as_ref()).expect("32 bytes is valid entropy");
        Zeroizing::new(m.words().collect::<Vec<_>>().join(" "))
    }
    /// The recovery key it makes.
    pub fn recovery_key(&self) -> SealingSecretKey {
        SealingSecretKey::from_secret_bytes(&derive(self.0.as_ref(), label::RECOVERY_KEY))
    }
    /// The recovery ticket it makes.
    pub fn ticket(&self) -> Ticket {
        Ticket(*derive(self.0.as_ref(), label::RECOVERY_TICKET))
    }
}

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCode(…)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aead_known_answer_and_tamper() {
        let key = [7u8; 32];
        let sealed = aead_seal(&key, [1u8; 24], b"aad", b"the Honda");
        assert_eq!(
            hex::encode(&sealed),
            "010101010101010101010101010101010101010101010101c51c666d818383fb5c39389f50ce8429c566dd044a59ca761d"
        );
        assert_eq!(&aead_open(&key, b"aad", &sealed).unwrap()[..], b"the Honda");
        assert_eq!(
            aead_open(&[8u8; 32], b"aad", &sealed),
            Err(Error::CannotOpen)
        );
        assert_eq!(aead_open(&key, b"aaD", &sealed), Err(Error::CannotOpen));
        for i in 0..sealed.len() {
            let mut t = sealed.clone();
            t[i] ^= 1;
            assert_eq!(
                aead_open(&key, b"aad", &t),
                Err(Error::CannotOpen),
                "byte {i}"
            );
        }
    }

    #[test]
    fn signatures_bind_context_and_message() {
        let k = DeviceSigningKey::from_secret_bytes(&[3u8; 32]);
        let v = k.verifying_key();
        let s = k.sign("homefellow/v1/test", b"hello");
        assert!(v.verify("homefellow/v1/test", b"hello", &s).is_ok());
        assert!(v.verify("homefellow/v1/other", b"hello", &s).is_err());
        assert!(v.verify("homefellow/v1/test", b"hellO", &s).is_err());
        assert!(DeviceSigningKey::generate()
            .verifying_key()
            .verify("homefellow/v1/test", b"hello", &s)
            .is_err());
        let back = DeviceSigningKey::from_secret_bytes(&k.to_secret_bytes());
        assert_eq!(back.verifying_key(), v);
    }

    #[test]
    fn household_key_sealed_to_a_device_opens_only_with_its_key() {
        let hk = HouseholdKey::generate(3);
        let jo = SealingSecretKey::generate();
        let sealed = hk.seal_to(&jo.public_key()).unwrap();
        let opened = sealed.open(&jo).unwrap();
        assert_eq!(
            (opened.number(), opened.secret_bytes()),
            (3, hk.secret_bytes())
        );
        assert!(sealed.open(&SealingSecretKey::generate()).is_err());
        let mut lied = sealed.clone();
        lied.key_number = 4;
        assert!(lied.open(&jo).is_err());
        let back = SealingSecretKey::from_secret_bytes(&jo.to_secret_bytes());
        assert_eq!(back.public_key(), jo.public_key());
    }

    #[test]
    fn recovery_code_round_trips_and_derives_stable_values() {
        let code = RecoveryCode(Zeroizing::new([0u8; 32]));
        let words = code.words();
        assert_eq!(words.split(' ').count(), 24);
        assert!(words.starts_with("abandon abandon"));
        assert!(words.ends_with(" art"));
        let again = RecoveryCode::parse(&format!("  {}  ", words.to_uppercase())).unwrap();
        assert_eq!(
            again.recovery_key().public_key(),
            code.recovery_key().public_key()
        );
        assert_eq!(again.ticket(), code.ticket());
        assert_eq!(
            hex::encode(code.ticket().0),
            "e280dd53d46fe503493b82af6ac6eb12ebeb30f556ea6d2f693c0ce95495b066"
        );
        assert_ne!(code.ticket().0, *code.recovery_key().to_secret_bytes());
        let other = RecoveryCode::generate();
        assert_ne!(other.ticket(), code.ticket());
        assert!(RecoveryCode::parse(&words.replace(" art", " abandon")).is_err()); // checksum
        assert!(RecoveryCode::parse("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about").is_err());
        // 12 words
    }

    #[test]
    fn file_address_known_answer() {
        let mut ring: KeyRing = [HouseholdKey::from_bytes(1, &[9u8; 32])]
            .into_iter()
            .collect();
        let file = RowId::file(b"photo bytes");
        let a = ring.file_address(&file).unwrap();
        assert_eq!(a.to_text(), "a07e79c59a8ef7a48aa1295de9a163b6");
        assert_eq!(FileAddress::parse(&a.to_text()).unwrap(), a);
        // A later key changes nothing: the address is always key 1's.
        ring.insert(HouseholdKey::from_bytes(2, &[8u8; 32]));
        assert_eq!(ring.file_address(&file).unwrap(), a);
        assert_ne!(
            HouseholdKey::from_bytes(1, &[8u8; 32]).file_address(&file),
            a
        );
        let only_later: KeyRing = [HouseholdKey::from_bytes(2, &[9u8; 32])]
            .into_iter()
            .collect();
        assert_eq!(only_later.file_address(&file), Err(Error::UnknownKey(1)));
    }

    #[test]
    fn secrets_do_not_print() {
        let hk = HouseholdKey::from_bytes(2, &[0xab; 32]);
        let dbg = format!(
            "{hk:?} {:?} {:?} {:?}",
            DeviceSigningKey::from_secret_bytes(&[0xab; 32]),
            SealingSecretKey::from_secret_bytes(&[0xab; 32]),
            RecoveryCode::generate()
        );
        assert!(!dbg.contains("abab") && !dbg.contains("q6ur"), "{dbg}");
    }

    /// The small-order points of Curve25519 as X25519 reads them (the top bit ignored), with the non-canonical
    /// encodings p and p + 1: the seven libsodium refuses.
    fn low_order_points() -> Vec<[u8; 32]> {
        let hexes = [
            "0000000000000000000000000000000000000000000000000000000000000000",
            "0100000000000000000000000000000000000000000000000000000000000000",
            "e0eb7a7c3b41b8ae1656e3faf19fc46ada098deb9c32b1fd866205165f49b800",
            "5f9c95bca3508c24b1d0b1559c83ef5b04445cc4581c8e86d8224eddd09f1157",
            "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
            "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
            "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
        ];
        hexes
            .iter()
            .map(|h| hex::decode(h).unwrap().try_into().unwrap())
            .collect()
    }

    #[test]
    fn low_order_sealing_keys_are_refused() {
        // The review's probe: the zero point let anyone open a household key sealed to it.
        for p in low_order_points() {
            assert_eq!(
                SealingPublicKey::from_bytes(p).unwrap_err(),
                Error::WeakKey,
                "{}",
                hex::encode(p)
            );
            let json = format!("\"{}\"", b64::encode(&p));
            assert!(serde_json::from_str::<SealingPublicKey>(&json).is_err());
        }
        // Real keys, the recovery key's included, are accepted.
        assert!(
            SealingPublicKey::from_bytes(SealingSecretKey::generate().public_key().to_bytes())
                .is_ok()
        );
        let code = RecoveryCode::generate();
        assert!(SealingPublicKey::from_bytes(code.recovery_key().public_key().to_bytes()).is_ok());
    }

    #[test]
    fn sealing_to_a_low_order_key_is_refused_even_if_one_slips_past() {
        // Built around the check, as only code inside this crate could: sealing itself refuses.
        let zero = SealingPublicKey(crypto_box::PublicKey::from_bytes([0; 32]));
        assert_eq!(
            HouseholdKey::from_bytes(2, &[0x42; 32])
                .seal_to(&zero)
                .unwrap_err(),
            Error::WeakKey
        );
    }

    #[test]
    fn the_sealed_box_is_libsodiums() {
        // Sealed here, opened by crypto_box's own `crypto_box_seal_open`.
        let jo = SealingSecretKey::generate();
        let sealed = jo.public_key().seal(b"the household key").unwrap();
        assert_eq!(jo.0.unseal(&sealed).unwrap(), b"the household key");
        assert!(SealingSecretKey::generate().open(&sealed).is_err());
    }

    #[test]
    fn weak_signing_keys_are_refused() {
        // The identity point encodes as 1 followed by zeros: a small-order Ed25519 key.
        let mut identity = [0u8; 32];
        identity[0] = 1;
        assert_eq!(
            VerifyingKey::from_bytes(&identity).unwrap_err(),
            Error::WeakKey
        );
    }
}
