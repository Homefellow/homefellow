use std::fmt;

/// Why something could not be parsed, built, verified or opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Text or JSON that doesn't follow the format. The message says which rule it broke.
    Format(String),
    /// A signature that doesn't verify.
    BadSignature,
    /// Sealed bytes that don't open with the key given: the wrong key, or bytes changed on the way.
    CannotOpen,
    /// A key number the key ring doesn't hold.
    UnknownKey(u32),
    /// A device that isn't on the member list, or was removed before this bundle.
    NotAMember,
    /// Something larger than its format allows.
    TooLarge { size: usize, limit: usize },
    /// A sealed household key whose box is the wrong length or carries a low-order ephemeral key.
    MalformedSealedKey,
    /// A public key that would make a signature or a shared secret anyone could forge or work out.
    WeakKey,
    /// The clock can't move on: its time and counter are both at their largest.
    ClockExhausted,
    /// A request signed too far from the mailbox's clock; it says what its clock read.
    StaleRequest { mailbox_time: crate::Moment },
    /// A bundle whose format version is newer than this build understands.
    UnsupportedBundleVersion(u32),
}

impl Error {
    pub(crate) fn format(msg: impl Into<String>) -> Self {
        Error::Format(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Format(m) => write!(f, "bad format: {m}"),
            Error::BadSignature => f.write_str("signature does not verify"),
            Error::CannotOpen => f.write_str("cannot open: wrong key or changed bytes"),
            Error::UnknownKey(n) => write!(f, "household key {n} is not held"),
            Error::NotAMember => f.write_str("device is not a member"),
            Error::TooLarge { size, limit } => {
                write!(f, "{size} bytes is over the limit of {limit}")
            }
            Error::WeakKey => f.write_str("a weak or low-order public key"),
            Error::MalformedSealedKey => f.write_str("a sealed household key of the wrong shape"),
            Error::ClockExhausted => f.write_str("the clock is at its largest value"),
            Error::StaleRequest { mailbox_time } => write!(
                f,
                "request time is off; the mailbox's clock reads {mailbox_time}"
            ),
            Error::UnsupportedBundleVersion(v) => {
                write!(f, "bundle format {v} is not known; update Homefellow")
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Format(e.to_string())
    }
}
