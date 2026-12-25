//! Wake ids and shards.
//!
//! A wake id is 66 lowercase hex characters: one byte naming its shard (of 256, fixed: a wake id names its
//! shard, so changing the number would strand every address), then 32 random bytes. The shard is the
//! first byte of the hash of the push address it was made for, so a push address and its wake id always live in
//! the same shard, and replacing one registration with another is one transaction in one place. The shard byte
//! says nothing a mailbox could use: it is 8 bits of a hash of a token it never sees.
//!
//! Storage holds only the hash of a wake id, so a copy of the database can't ring anyone.

use homefellow_wake_client::PushAddress;
use sha2::{Digest, Sha256};

/// The length of a wake id, in characters.
pub const ID_LEN: usize = 66;

/// A wake id that reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeId(String);

impl WakeId {
    /// A new id in `shard`, from 32 random bytes.
    pub fn new(shard: u8, random: [u8; 32]) -> WakeId {
        let mut text = hex::encode([shard]);
        text.push_str(&hex::encode(random));
        WakeId(text)
    }

    /// Reads an id: exactly [`ID_LEN`] lowercase hex characters, nothing else.
    pub fn parse(text: &str) -> Option<WakeId> {
        let hex = text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        (text.len() == ID_LEN && hex).then(|| WakeId(text.to_owned()))
    }

    /// The id at the end of a wake address (whatever its origin: the relay may be reached by more than one
    /// name), if it is one.
    pub fn from_address(address: &str) -> Option<WakeId> {
        let (_, id) = address.rsplit_once(homefellow_wake_client::WAKE_PATH_PREFIX)?;
        WakeId::parse(id)
    }

    /// The shard it lives in.
    pub fn shard(&self) -> u8 {
        // Two hex characters always read as a byte: `parse` and `new` checked them.
        u8::from_str_radix(self.0.get(..2).unwrap_or("00"), 16).unwrap_or(0)
    }

    /// The id as text, for the address handed back to the device and nowhere else.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What storage holds in its place.
    pub fn stored(&self) -> String {
        hex::encode(Sha256::digest(self.0.as_bytes()))
    }
}

/// The key a push address is known by in storage: a hash of its platform and token. The environment and topic
/// aren't part of it: a token belongs to one app in one environment.
pub fn push_key(push: &PushAddress) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(push.platform().as_bytes());
    h.update(b"\n");
    h.update(push.token().as_bytes());
    h.finalize().into()
}

/// The shard a push address's registration lives in.
pub fn shard_of(push: &PushAddress) -> u8 {
    push_key(push)[0]
}

/// The name of a shard's object.
pub fn shard_name(namespace: &str, shard: u8) -> String {
    format!("{namespace}shard:{shard:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use homefellow_wake_client::ApnsEnvironment;

    #[test]
    fn ids_read_back_and_name_their_shard() {
        let id = WakeId::new(0xa7, [0x5c; 32]);
        assert_eq!(id.as_str().len(), ID_LEN);
        assert_eq!(WakeId::parse(id.as_str()), Some(id.clone()));
        assert_eq!(id.shard(), 0xa7);
        assert_eq!(
            WakeId::from_address(&format!("https://wake.example/w/{}", id.as_str())),
            Some(id.clone())
        );
        assert_eq!(WakeId::new(0, [0; 32]).shard(), 0);
        assert_eq!(WakeId::new(255, [0; 32]).shard(), 255);
    }

    #[test]
    fn anything_else_is_not_an_id() {
        let good = WakeId::new(0xab, [0xcd; 32]).as_str().to_owned();
        assert!(WakeId::parse(&good[1..]).is_none());
        assert!(WakeId::parse(&format!("{good}0")).is_none());
        assert!(WakeId::parse(&good.to_uppercase()).is_none());
        assert!(WakeId::parse("").is_none());
        assert!(WakeId::parse(&"g".repeat(ID_LEN)).is_none());
        assert!(WakeId::from_address("https://wake.example/x").is_none());
        assert!(WakeId::from_address(&format!("https://wake.example/w/{good}/")).is_none());
    }

    #[test]
    fn a_push_address_is_keyed_by_platform_and_token_only() {
        let a = |environment, topic: &str| PushAddress::Apns {
            token: "ab".repeat(32),
            environment,
            topic: topic.into(),
        };
        assert_eq!(
            push_key(&a(ApnsEnvironment::Production, "x.y")),
            push_key(&a(ApnsEnvironment::Sandbox, "x.z"))
        );
        assert_ne!(
            push_key(&a(ApnsEnvironment::Production, "x.y")),
            push_key(&PushAddress::Fcm {
                token: "ab".repeat(32)
            })
        );
    }

    #[test]
    fn storage_never_holds_the_id_itself() {
        let id = WakeId::new(3, [9; 32]);
        assert!(!id.stored().contains(id.as_str()));
        assert_eq!(id.stored().len(), 64);
    }
}
