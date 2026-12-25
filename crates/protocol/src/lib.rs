// The README is the crate's documentation, so its example is compiled and run as a test.
#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod b64;
pub mod bundle;
pub mod canonical;
pub mod clock;
pub mod copy;
pub mod entry;
mod error;
pub mod hub;
pub mod hub_auth;
pub mod ids;
pub mod keys;
pub mod line;
pub mod mailbox;
pub mod membership;
pub mod value;
pub mod winner;

pub use bundle::{Bundle, OpenedBundle, StampedBundle, MAX_BUNDLE_BYTES};
pub use clock::{clocks_not_rising, Clock, EffectiveClock, Hlc, CLOCK_AHEAD_LIMIT_MS};
pub use entry::{Audience, Change, Entry, EntryRef, HeldEntry, Kind, NewEntry, Received};
pub use error::Error;
pub use ids::{plain_name, DeviceId, EntryId, HouseholdId, RowId};
pub use keys::{
    DeviceSigningKey, HouseholdKey, KeyRing, RecoveryCode, SealingPublicKey, SealingSecretKey,
    Signature, VerifyingKey,
};
pub use line::{
    Column, DetailsKey, EntityLeft, EventChangeTime, EventTime, GroupKind, Line, TodoTiming,
};
pub use mailbox::{ClockOffset, Mailbox, MailboxError};
pub use membership::{
    recover_from_changes, verify_join, verify_removal, verify_set_recovery, Admission, Member,
    MemberList, MembershipError, Recovered, RecoveryError,
};
pub use value::{
    Date, DateParts, EventStart, FullDate, Length, LengthUnit, ListWord, Moment, Value,
    WallDateTime,
};
pub use winner::{undo_counts, winner, Candidate};

/// First reader that can follow a moved chore to its earning (ADR 010).
/// Older CLI builds can advertise every value through 1000.
pub const MERGE_EARNINGS_RULES: u32 = 1001;
/// Rules advertised by an updated device. Ordinary entries still need only 1.
pub const RULES_VERSION: u32 = 1001;

/// 2 through 1000 were simulator settings, never released formats. Even
/// a future test device must keep such entries held. Tests can explicitly
/// run the historical simulator below 1001 or model the next upgrade.
pub const fn rules_cover(version: u32, needs: u32) -> bool {
    needs > 0
        && needs <= version
        && (needs == 1 || needs >= MERGE_EARNINGS_RULES || version < MERGE_EARNINGS_RULES)
}
