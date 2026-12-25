//! The half of the core that talks to a mailbox: a [`Device`] owns the record (a [`Store`]), the device's
//! secure storage (a [`KeyStore`]) and a [`Mailbox`], and keeps the record in step with the household.
//!
//! Everything the device must remember between calls is kept in the store's local settings (never sent) or,
//! for secrets, in the key store. Every step that takes something from the mailbox can be done twice with the
//! same result, so stopping anywhere and starting again loses nothing and applies nothing twice.

mod collect;
mod copies;
mod files;
mod forget;
mod gaps;
mod hub;
mod members;
mod recovery;
mod send;
mod start;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use homefellow_protocol::mailbox::{Authed, Request, WatchAuth, WATCH_PATH};
use homefellow_protocol::{
    ClockOffset, DeviceId, EntryId, HouseholdId, KeyRing, Mailbox, MailboxError, MemberList,
    MembershipError, Moment, RowId,
};

use crate::calendar::{CalendarReading, EventAdded, EventToWrite, NewEvent, ReadingTaken};
use crate::error::CoreError;
use crate::keys::{self, Identity, KeyStore, KeyStoreError};
use crate::save::{SaveOptions, Who};
use crate::store::{Store, StoreOptions};

pub use copies::{
    BackupCoverage, BackupInfo, BackupLoaded, CopyLimits, CopyState, HeldClaim, KeptHousehold,
    NearAdmitted, NearCheck, NearFile, NearFiles, RecoveryMade, WordsChange,
};
pub use copies::{NEAR_INVITE_MS, REFUSALS_TO_TELL};
pub use files::{FileProblem, FilesFetched, FilesSent, MAX_FILE_BYTES};
pub use hub::{
    hub_photo_year, HubAskJob, HubAskStatus, HubPhoto, HubPhotoAlbum, HubPhotoAsset, HubPhotoFeed,
    HubPhotoPeopleReply, HubPhotoPerson, HubPhotoSearchQuery, HubPhotoSearchReply, HubPhotoSize,
    HubProblem, SharedHubLink, DEFAULT_HUB_PHOTO_SEARCH_LIMIT, MAX_HUB_ASK_HISTORY,
    MAX_HUB_ASK_TURN_CHARS, MAX_HUB_PHOTO_SEARCH_LIMIT, MAX_HUB_PHOTO_SEARCH_PAGE,
    MAX_HUB_PHOTO_SEARCH_PEOPLE, MAX_HUB_PHOTO_SEARCH_QUERY,
};
pub use members::Invite;
pub use members::PersonSet;
pub use recovery::Abandoned;
pub use start::HouseholdSetup;

/// Interval used by the apps when a complete personal copy can make an
/// automatic backup. A change of recovery key can require an earlier one.
pub const AUTOMATIC_BACKUP_HOURS: u32 = 20;

/// What the device keeps about keeping in step, by name in the store's local settings.
pub(crate) mod setting {
    pub const HOUSEHOLD: &str = "sync.household";
    pub const MEMBERS: &str = "sync.members";
    pub const COLLECTED_TO: &str = "sync.collected_to";
    pub const OFFSET_MS: &str = "sync.clock_offset_ms";
    pub const PENDING: &str = "sync.pending";
    pub const WAIT_UNTIL: &str = "sync.wait_until";
    pub const REMOVED: &str = "sync.removed";
    /// Set while the device has a household but no keys (restored from a backup): the door refuses saves.
    pub const NEEDS_INVITE: &str = "sync.needs_invite";
    pub const DISPLACED_REPORTED: &str = "sync.displaced_reported";
    pub const OWN_ROW: &str = "sync.own_row";
    /// The device's name while it's one the core gave it (the name it joined or recovered with, then "Jo's
    /// iPhone"): `set_device_person` renames only a device whose name is still this.
    pub const AUTO_NAME: &str = "sync.device_auto_name";
    pub const ADDED: &str = "sync.added";
    pub const STARTING: &str = "sync.starting";
    pub const MAILBOX: &str = "sync.mailbox";
    pub const RECOVERING: &str = "sync.recovering";
    pub const RECOVERY_PAGES: &str = "sync.recovery_pages";
    pub const RECOVERY_PAGE: &str = "sync.recovery_page.";
    pub const RESCAN_AT: &str = "sync.rescan_at";
    pub const RESCAN_TO: &str = "sync.rescan_to";
    pub const RESCAN_WANTED: &str = "sync.rescan_wanted";
    pub const RESCAN_SEEN: &str = "sync.rescan_seen";
    pub const CARRIED: &str = "sync.carried";
    pub const RECOVERY_PENDING: &str = "sync.recovery_pending";
}

/// How many rounds of collecting and sending one `sync` makes at most, so a mailbox that always has more can't
/// keep it going for ever.
const MAX_SYNC_ROUNDS: usize = 16;
/// How many times a request is signed again after the mailbox says this device's clock is off.
const STALE_REQUEST_RETRIES: usize = 2;
/// The longest a "too many tries" answer can keep this device from knocking: an hour, so a mailbox (or a
/// clock gone wrong) can't silence it for longer.
pub(crate) const MAX_WAIT_MS: i64 = 60 * 60 * 1000;

/// Where the device stands with a household.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// No household yet: start one, join one with an invite, or recover one.
    NotSetUp,
    /// It belongs to the household.
    Member {
        /// The household.
        household: HouseholdId,
        /// Whether it's an adult's device, as far as this device has checked; `None` until it has collected
        /// its own admission.
        adult: Option<bool>,
    },
    /// The database is here but the keys aren't: a phone restored from a backup. It mustn't carry on as the
    /// old device; it needs to be invited again, and joins as a new device.
    NeedsInvite,
    /// An adult removed this device. It keeps what it had and can send and collect nothing more.
    Removed {
        /// The household it belonged to.
        household: HouseholdId,
    },
}

/// Why a bundle from the mailbox was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleProblem {
    /// Its device didn't belong when the mailbox numbered it (before joining, after removal, or never).
    NotAMember,
    /// Its signature doesn't verify against its device's key.
    BadSignature,
    /// It is sealed with a household key this device doesn't hold.
    UnknownKey(u32),
    /// It doesn't open with the key it names, or its entries don't match what it says it holds.
    CannotOpen,
    /// It doesn't follow the format.
    Format,
    /// It arrived before this device had a member list to check it against.
    NoMemberList,
    /// It is sealed with a household key older than the one in force at its number: an honest mailbox never
    /// stores one, since nothing new may be sealed with a key a removed device holds.
    StaleKey,
    /// Its entries start at or before ones already taken from its device: a bundle replayed under a new
    /// number, or two of one device's bundles handed over in the wrong order.
    OutOfOrder,
}

impl From<&homefellow_protocol::Error> for BundleProblem {
    fn from(e: &homefellow_protocol::Error) -> Self {
        use homefellow_protocol::Error as E;
        match e {
            E::NotAMember => BundleProblem::NotAMember,
            E::BadSignature => BundleProblem::BadSignature,
            E::UnknownKey(n) => BundleProblem::UnknownKey(*n),
            E::CannotOpen => BundleProblem::CannotOpen,
            _ => BundleProblem::Format,
        }
    }
}

/// Something that happened while keeping in step, for the app to show or act on. Faults say the mailbox (or
/// another device) did something that doesn't check out; nothing from it was applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A device joined, checked by this device.
    Joined {
        device: DeviceId,
        adult: bool,
        number: u64,
    },
    /// A device was removed, checked by this device; the household has a new key.
    Removed { device: DeviceId, number: u64 },
    /// An adult set or changed the recovery code.
    RecoveryChanged { number: u64 },
    /// An adult removed this device.
    ThisDeviceRemoved { number: u64 },
    /// Fault: a membership change that doesn't check out. It was not applied, and nothing from a device that
    /// joined that way is accepted.
    MembershipRejected { number: u64, error: MembershipError },
    /// Fault: a bundle that doesn't check out. None of its entries were applied.
    BundleRejected {
        number: u64,
        device: DeviceId,
        problem: BundleProblem,
    },
    /// Fault: the mailbox skipped a number in the household's count. Collecting stopped there, to try again.
    Gap { expected: u64, got: u64 },
    /// Fault: another device's entries have a hole that asking again didn't fill.
    Missing {
        device: DeviceId,
        in_order: u64,
        highest: u64,
    },
    /// Fault: a removal named this device's new key but it doesn't open with this device's key.
    KeyUnreadable { number: u64 },
    /// Fault: the mailbox's member list isn't the one this device worked out for itself.
    ListMismatch,
    /// Fault: the mailbox holds a different bundle under numbers this device sent. Sending stopped for now;
    /// collecting settles which entries count.
    DifferentBundle { first: u64, last: u64 },
    /// Fault: recovering from the words found no household history they can vouch for. Nothing from it was taken
    /// and nothing was sealed.
    RecoveryRefused {
        error: homefellow_protocol::membership::RecoveryError,
    },
    /// The mailbox says this device isn't a member. Not yet confirmed by a removal this device has checked.
    RefusedAsNotAMember,
    /// An entry was received but none of its changes can win: its clock didn't rise above its device's previous
    /// entry, or another entry from an earlier bundle has its number.
    EntryIgnored { entry: EntryId, device: DeviceId },
    /// An entry needs newer rules than this build knows: kept whole, applied after an update.
    EntryHeld { entry: EntryId },
    /// One of this device's own entries lost its number to another entry from the mailbox (formats section 5).
    /// Its change wasn't kept; the app can tell the person, who may make it again.
    OwnEntryDisplaced { entry: EntryId },
    /// The mailbox no longer holds everything after this device's position: it holds everything after
    /// `held_after`. The device needs a copy (formats section 14).
    TooFarBehind { held_after: u64 },
    /// A copy of the household was loaded: the device holds everything to `position`, made by `made_by`.
    CopyLoaded { position: u64, made_by: DeviceId },
    /// A copy didn't load (it didn't check out, didn't open, or the database refused it). Nothing from it was
    /// taken; the device asks again after a pause. `count` in a row so far.
    CopyRefused { count: u32, why: String },
    /// Too far behind, the device carried on from `held_after` keeping everything, with `missing` numbers recorded
    /// as a gap (0: nothing was missing).
    CarriedOn { held_after: u64, missing: u64 },
    /// Fault: the mailbox said the device is too far behind with a claim that can't be (past its own last
    /// number, or not past the device's position). Not taken.
    BadHeldClaim { held_after: u64, last: u64 },
    /// The mailbox refused a queue request other than as an older mailbox would (formats section 11).
    QueueRefused {
        request: &'static str,
        error: MailboxError,
    },
    /// Fault: a collect came back empty at `position`, below the `last` the mailbox had said (formats section 14).
    ShortCollect { position: u64, last: u64 },
    /// The household's copy is past the mailbox's cap: get it side by side or from a backup (0: an answer this
    /// device tried to leave).
    CopyTooLarge { limit: u64 },
    /// The recovery key changed: the words written down are old ("The recovery words have changed").
    RecoveryWordsChanged,
    /// This device changed the recovery key: the app writes a new backup now.
    BackupWanted,
    /// The mailbox refused the wake address (not at a relay it rings): not sent again until it changes.
    WakeRefused,
    /// This device left a copy for another device that asked for one.
    CopyAnswered { device: DeviceId },
}

/// Why `sync` stopped before there was nothing left to do. Run it again later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// The mailbox didn't answer.
    Offline,
    /// The mailbox asked this device to wait until then.
    WaitUntil(Moment),
    /// This device has been removed.
    Removed,
    /// The mailbox refused this device as not a member.
    NotAMember,
    /// The mailbox skipped a number; see the `Gap` event.
    Gap,
    /// The round limit was reached with more still to do.
    MoreToDo,
    /// Recovering stopped: what the mailbox handed over doesn't check out with the words (see the
    /// `RecoveryRefused` event). Nothing was sealed.
    RecoveryRefused,
    /// The mailbox kept saying this device's requests were stale, even signed with its time.
    StaleRequests,
    /// This device is too far behind and has asked the household's other devices for a copy: "Waiting for
    /// another device in your home". `sync` again later picks it up; a household with no other device loads a
    /// backup instead (`load_backup`).
    WaitingForCopy,
    /// The mailbox or a numbered item requires a newer build of Homefellow (`426`, an unknown `DeliveryItem`
    /// type, or a bundle format newer than this build understands). Collection halted before that item.
    UpgradeRequired,
    /// The mailbox is temporarily paused for maintenance (`503` with `maintenance` tag or `Retry-After`).
    Maintenance { retry_after_secs: Option<u64> },
    /// The mailbox reports this household is gone (`410 household_gone`). Strictly advisory: local data is
    /// untouched.
    HouseholdGone,
    /// The mailbox returned HTTP 2xx with a body this build could not parse as the expected JSON. Kept distinct
    /// from `Offline` so format errors don't look like a missing network connection forever.
    UnreadableResponse,
}

/// What one `sync` (or catch-up) did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// This device's entries the mailbox confirmed, in number order.
    pub sent: Vec<EntryId>,
    /// Entries from the mailbox that were new here (applied, waiting or held).
    pub received: Vec<EntryId>,
    /// What happened, faults included, in order.
    pub events: Vec<Event>,
    /// Why it stopped early, if it did.
    pub stopped: Option<Stop>,
}

/// Why a device operation failed. Every refusal is its own variant.
#[derive(Debug)]
pub enum SyncError {
    /// The record failed.
    Core(CoreError),
    /// Secure storage failed.
    Keys(KeyStoreError),
    /// The protocol crate refused to build, sign or open something.
    Protocol(homefellow_protocol::Error),
    /// The mailbox refused, or couldn't be reached (`MailboxError::Transport`), in a way this operation can't
    /// handle itself.
    Mailbox(MailboxError),
    /// The mailbox asked this device to wait until then.
    WaitUntil(Moment),
    /// This device has no household yet.
    NotSetUp,
    /// This device already has a household.
    AlreadySetUp,
    /// This device was restored without its keys; it must be invited again.
    NeedsInvite,
    /// This device has been removed.
    Removed,
    /// Only an adult's device can do this.
    NotAdult,
    /// The device to remove isn't one that belongs.
    NotAMember(DeviceId),
    /// The invite text isn't one.
    BadInvite,
    /// The welcome package doesn't open with the invite, or is for another household.
    BadWelcome,
    /// The recovery code's words aren't a recovery code.
    BadRecoveryCode,
    /// The member list a joining or recovering device worked out doesn't check out.
    Membership(MembershipError),
    /// The household keys the mailbox handed a recovering device aren't the ones adults sealed to the
    /// recovery key.
    RecoveryKeysDontMatch,
    /// A household key this device needs and doesn't hold.
    MissingKey(u32),
    /// A request kept being refused for a reason that should have been settled by now.
    TooManyRounds,
    /// Catching up first stopped short, for this reason, so the list couldn't be known to be current.
    Stopped(Stop),
    /// This device is in the middle of recovering: finish it with `sync`, or give it up with
    /// `abandon_recovery` before starting, joining or recovering again.
    RecoveryInProgress,
    /// `abandon_recovery` on a device that isn't recovering.
    NotRecovering,
    /// A mailbox address that isn't one (or that the connector can't use).
    BadAddress,
    /// The device has no mailbox yet: it has no household.
    NoMailbox,
    /// A file couldn't be added, sent or fetched (`FileProblem`).
    File(FileProblem),
    /// Forgetting the household on a device that still belongs to it, without the person having asked.
    StillBelongs,
    /// A backup sealed to an earlier recovery key: "This backup is from before the recovery words changed".
    BackupFromEarlierKey,
    /// A hello handed over side by side that isn't one, or names a device the list has with other keys (or
    /// removed), or this device sent none.
    BadHello,
    /// There's no recovery key to use: the household has none, or this device doesn't keep it and no words were
    /// given.
    NoRecoveryCode,
    /// This is a grown-up's device, which is never the household's home hub: a hub let in by a grown-up's invite
    /// or admission has deleted its keys and its copy of the household.
    GrownUpsDevice,
    /// A household's home hub couldn't be asked, or its answer didn't check out (`HubProblem`).
    Hub(HubProblem),
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SyncError::Core(e) => write!(f, "{e}"),
            SyncError::Keys(e) => write!(f, "{e}"),
            SyncError::Protocol(e) => write!(f, "{e}"),
            SyncError::Mailbox(e) => write!(f, "mailbox: {e}"),
            SyncError::WaitUntil(t) => write!(f, "the mailbox asks to wait until {t}"),
            SyncError::NotSetUp => f.write_str("no household on this device yet"),
            SyncError::AlreadySetUp => f.write_str("this device already has a household"),
            SyncError::NeedsInvite => {
                f.write_str("this device was restored without its keys and needs a new invite")
            }
            SyncError::Removed => f.write_str("this device has been removed"),
            SyncError::NotAdult => f.write_str("only an adult's device can do this"),
            SyncError::NotAMember(d) => write!(f, "{d} doesn't belong to the household"),
            SyncError::BadInvite => f.write_str("not an invite"),
            SyncError::BadWelcome => f.write_str("the welcome package doesn't match the invite"),
            SyncError::BadRecoveryCode => f.write_str("not a recovery code"),
            SyncError::Membership(e) => write!(f, "member list: {e}"),
            SyncError::RecoveryKeysDontMatch => {
                f.write_str("the recovered household keys don't match what adults sealed")
            }
            SyncError::MissingKey(n) => write!(f, "household key {n} isn't held"),
            SyncError::TooManyRounds => f.write_str("the mailbox kept refusing"),
            SyncError::Stopped(s) => write!(f, "catching up stopped: {s:?}"),
            SyncError::RecoveryInProgress => {
                f.write_str("a recovery is in progress; finish or abandon it first")
            }
            SyncError::NotRecovering => f.write_str("this device isn't recovering"),
            SyncError::BadAddress => f.write_str("not a mailbox address"),
            SyncError::NoMailbox => f.write_str("no mailbox yet"),
            SyncError::File(p) => write!(f, "file: {p}"),
            SyncError::StillBelongs => f.write_str(
                "this device still belongs to the household; forgetting it needs the person to ask",
            ),
            SyncError::NoRecoveryCode => f.write_str("no recovery key to use"),
            SyncError::BadHello => {
                f.write_str("not a hello from a device this one can admit or refill")
            }
            SyncError::BackupFromEarlierKey => {
                f.write_str("this backup is from before the recovery words changed")
            }
            SyncError::GrownUpsDevice => f.write_str(
                "a home hub is never a grown-up's device; join it with an invite for a device that isn't a \
                 grown-up's",
            ),
            SyncError::Hub(p) => write!(f, "home hub: {p}"),
        }
    }
}

impl std::error::Error for SyncError {}

impl From<CoreError> for SyncError {
    fn from(e: CoreError) -> Self {
        SyncError::Core(e)
    }
}
impl From<KeyStoreError> for SyncError {
    fn from(e: KeyStoreError) -> Self {
        SyncError::Keys(e)
    }
}
impl From<homefellow_protocol::Error> for SyncError {
    fn from(e: homefellow_protocol::Error) -> Self {
        SyncError::Protocol(e)
    }
}
impl From<rusqlite::Error> for SyncError {
    fn from(e: rusqlite::Error) -> Self {
        SyncError::Core(CoreError::Sql(e))
    }
}

/// The device's result.
pub type SyncResult<T> = std::result::Result<T, SyncError>;

/// The mailbox a device talks to: in process for tests, over HTTP in the app.
pub type SharedMailbox = Arc<dyn Mailbox + Send + Sync>;

/// Where a mailbox is: what an invite carries and what a device keeps, such as `http://192.0.2.10:8080`. 1 to
/// 256 bytes of visible ASCII with no spaces; its meaning is the `Connect`'s.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MailboxAddress(String);

impl MailboxAddress {
    /// Checks and wraps an address.
    pub fn parse(text: &str) -> SyncResult<MailboxAddress> {
        if text.is_empty() || text.len() > 256 || !text.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(SyncError::BadAddress);
        }
        Ok(MailboxAddress(text.to_owned()))
    }
    /// The address as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MailboxAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Turns a mailbox's address into a `Mailbox`: `HttpMailbox::new` in the app, an in-process mailbox in tests.
pub trait Connect: Send + Sync {
    /// The mailbox at `address`. Fails (typically `SyncError::BadAddress`) for one it can't reach in principle.
    fn connect(&self, address: &MailboxAddress) -> SyncResult<SharedMailbox>;
}

impl<F: Fn(&MailboxAddress) -> SyncResult<SharedMailbox> + Send + Sync> Connect for F {
    fn connect(&self, address: &MailboxAddress) -> SyncResult<SharedMailbox> {
        self(address)
    }
}

/// How a device reaches mailboxes.
pub type Connector = Arc<dyn Connect>;

type ReceiveCheckpoint = dyn Fn(&Store) -> crate::Result<()> + Send + Sync;

/// A connector that hands back the same mailbox whatever the address: for tests with one in-process mailbox.
pub fn fixed_mailbox(mailbox: SharedMailbox) -> Connector {
    Arc::new(move |_: &MailboxAddress| Ok(mailbox.clone()))
}

/// The person a device belongs to, recorded with its membership in one entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Person {
    /// Not said.
    #[default]
    Nobody,
    /// A person already in the household, by their entity id.
    Existing(RowId),
    /// A person to add with this device: their entity id (made by the caller, so asking again adds the same
    /// person) and name.
    New { id: RowId, name: String },
    /// Said after joining or recovering, with `Device::set_device_person`, once the household's people are here
    /// to pick from. Until then the core saves nothing on this device but that (`Refused(NoPerson)`); it reads
    /// and keeps in step.
    Later,
}

impl From<Option<RowId>> for Person {
    fn from(p: Option<RowId>) -> Person {
        p.map_or(Person::Nobody, Person::Existing)
    }
}

impl Person {
    /// The person's entity id, if there is one.
    pub fn id(&self) -> Option<&RowId> {
        match self {
            Person::Nobody | Person::Later => None,
            Person::Existing(id) | Person::New { id, .. } => Some(id),
        }
    }
}

/// One device of a household: its record, its keys and its mailbox.
pub struct Device {
    store: Store,
    receive_checkpoint: Option<Box<ReceiveCheckpoint>>,
    keys: Box<dyn KeyStore>,
    connector: Connector,
    /// The mailbox in use: the one at the kept address, or the one a start, join or recovery is trying.
    mailbox: Option<SharedMailbox>,
    /// The address a start, join or recovery is trying, kept only once its household is recorded.
    trying: Option<MailboxAddress>,
    options: StoreOptions,
    path: PathBuf,
    identity: Option<Identity>,
    /// What a second look found still missing, for each device: the last entry taken and the last one seen.
    missing: Vec<(DeviceId, u64, u64)>,
    /// The size of the parts a copy is left at the mailbox in: `MAX_COPY_PART`, smaller only in tests.
    copy_part: usize,
    /// A join under way is the household's, shared: it has no person.
    as_shared: bool,
    /// A join under way is the household's always-on home hub: it has no person, and is never a grown-up's.
    as_node: bool,
    /// What kind of device this is, as the app said (`say_device_type`): recorded on its own `device` row when it
    /// starts, joins or recovers, and afterwards when it differs.
    own_type: crate::DeviceType,
    /// How this device reaches a household's home hub (`hub_photo_albums` and the rest), when it can.
    hub_link: Option<SharedHubLink>,
}

impl fmt::Debug for Device {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Device")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Device {
    /// Opens the device: its store at `path` (made the first time), its secure storage, and how it reaches
    /// mailboxes. Its mailbox is the one at the address it keeps (from starting, joining or recovering). The
    /// store's options carry the clock ("now") and the rules version this build knows.
    pub fn open(
        path: impl AsRef<Path>,
        options: StoreOptions,
        keys: Box<dyn KeyStore>,
        connector: Connector,
    ) -> SyncResult<Device> {
        let path = path.as_ref().to_path_buf();
        let store = Store::open(&path, options.clone())?;
        let mut d = Device {
            store,
            keys,
            connector,
            mailbox: None,
            trying: None,
            options,
            path,
            identity: None,
            missing: Vec::new(),
            copy_part: homefellow_protocol::mailbox::MAX_COPY_PART,
            as_shared: false,
            as_node: false,
            own_type: crate::DeviceType::Unknown,
            hub_link: None,
            receive_checkpoint: None,
        };
        let me = d.store.device_id()?;
        match keys::read_identity(&*d.keys)? {
            Some(id) if id.device == me => d.identity = Some(id),
            // Keys for another device id: secure storage outlived its database (an app reinstalled while the
            // Keychain kept its items). With no household here, they are of no use; forget them.
            Some(_) if d.local(setting::HOUSEHOLD)?.is_none() => keys::forget_all(&mut *d.keys)?,
            _ => {}
        }
        // A household without its keys can never send what it saves: the door refuses saves until it's invited
        // again (and starts over as a new device).
        d.clear_leftovers()?;
        d.sweep_copy_files()?;
        let stranded = d.identity.is_none() && d.local(setting::HOUSEHOLD)?.is_some();
        match (stranded, d.local(setting::NEEDS_INVITE)?.is_some()) {
            (true, false) => d.set_local(setting::NEEDS_INVITE, "1")?,
            (false, true) => d.store.local_remove(setting::NEEDS_INVITE)?,
            _ => {}
        }
        Ok(d)
    }

    /// Where the device stands.
    pub fn status(&self) -> SyncResult<Status> {
        let Some(household) = self.household_opt()? else {
            return Ok(Status::NotSetUp);
        };
        if self.identity.is_none() {
            return Ok(Status::NeedsInvite);
        }
        if self.local(setting::REMOVED)?.is_some() {
            return Ok(Status::Removed { household });
        }
        let me = self.store.device_id()?;
        let adult = self.members()?.and_then(|l| l.get(&me).map(|m| m.adult));
        Ok(Status::Member { household, adult })
    }

    /// The address of this device's mailbox, once it has a household.
    pub fn mailbox_address(&self) -> SyncResult<Option<MailboxAddress>> {
        self.local(setting::MAILBOX)?
            .map(|a| MailboxAddress::parse(&a))
            .transpose()
    }

    /// Builds the WebSocket URL and freshly signed headers for `GET /v1/watch`.
    /// Generates a fresh single-use nonce on every call; call again before each connect attempt.
    pub fn watch_auth(&self, https_only: bool) -> SyncResult<(String, Vec<(String, String)>)> {
        self.ready()?;
        if self.removed()? {
            return Err(SyncError::Removed);
        }
        let household = self.household_id()?;
        let address = self.mailbox_address()?.ok_or(SyncError::NoMailbox)?;
        let base = address.as_str().trim_end_matches('/');
        let url = if let Some(rest) = base.strip_prefix("https://") {
            format!("wss://{rest}{WATCH_PATH}")
        } else if !https_only {
            if let Some(rest) = base.strip_prefix("http://") {
                format!("ws://{rest}{WATCH_PATH}")
            } else {
                return Err(SyncError::BadAddress);
            }
        } else {
            return Err(SyncError::BadAddress);
        };
        let id = self.identity()?;
        let at = self.offset()?.now(self.now())?;
        let watch = WatchAuth::sign(household, id.device, &id.signing, at);
        let headers = watch
            .to_headers()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        Ok((url, headers))
    }

    /// Moves to a newer version of the rules on the open device, after the app is updated: whatever was held
    /// for want of them is applied now. The one call the app needs; it should then open the store with the new
    /// version from the next launch on (an older one is refused).
    pub fn upgrade(&mut self, rules_version: u32) -> SyncResult<()> {
        self.store.upgrade(rules_version)?;
        self.options.rules_version = rules_version;
        Ok(())
    }

    /// The mailbox in use, connecting to the kept address the first time.
    fn mailbox(&mut self) -> SyncResult<SharedMailbox> {
        if let Some(m) = &self.mailbox {
            return Ok(m.clone());
        }
        let address = self.mailbox_address()?.ok_or(SyncError::NoMailbox)?;
        let m = self.connector.connect(&address)?;
        self.mailbox = Some(m.clone());
        Ok(m)
    }

    /// Runs a start, join or recovery against the mailbox at `address`. The address is kept (with the
    /// household, `record_household`) only if it gets that far; otherwise the device goes back to the mailbox it
    /// had, if any.
    fn trying_mailbox<T>(
        &mut self,
        address: &MailboxAddress,
        f: impl FnOnce(&mut Self) -> SyncResult<T>,
    ) -> SyncResult<T> {
        let m = self.connector.connect(address)?;
        self.mailbox = Some(m);
        self.trying = Some(address.clone());
        let r = f(self);
        self.trying = None;
        if self.mailbox_address()?.as_ref() != Some(address) {
            self.mailbox = None;
        }
        r
    }

    /// Records the household, with the address being tried as the device's mailbox, address first.
    fn record_household(&mut self, household: HouseholdId) -> SyncResult<()> {
        if let Some(a) = self.trying.clone() {
            self.set_local(setting::MAILBOX, a.as_str())?;
        }
        self.set_local(setting::HOUSEHOLD, &household.to_text())
    }

    /// The record, to read.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The record, to save through its door. Call `sync` afterwards to send what was saved.
    pub fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }

    /// Allow a foreground writer to use the gap between received entries.
    /// Each entry has its own transaction. An interruption leaves the bundle
    /// unacknowledged and the next collect deduplicates the committed prefix.
    pub fn set_receive_checkpoint(
        &mut self,
        checkpoint: impl Fn(&Store) -> crate::Result<()> + Send + Sync + 'static,
    ) {
        self.receive_checkpoint = Some(Box::new(checkpoint));
    }

    /// Takes what this device read from one of its calendars into the record (`Store::take_calendar_reading`);
    /// `sync()` then sends it.
    pub fn take_calendar_reading(
        &mut self,
        reading: &CalendarReading,
        opts: &SaveOptions,
    ) -> SyncResult<ReadingTaken> {
        Ok(self.store.take_calendar_reading(reading, opts)?)
    }

    /// Adds an event in Homefellow and returns what to write to the phone's calendar (`Store::add_event`).
    pub fn add_event(
        &mut self,
        who: Who,
        new: &NewEvent,
        opts: &SaveOptions,
    ) -> SyncResult<EventAdded> {
        Ok(self.store.add_event(who, new, opts)?)
    }

    /// Records that an event was written to the phone's calendar, with the id the calendar gave it.
    pub fn event_written(&mut self, event: &RowId, source_id: &str) -> SyncResult<()> {
        Ok(self.store.event_written(event, source_id)?)
    }

    /// The events still to be written to the phone's calendar: handed to the app on launch.
    pub fn calendar_writes(&self) -> SyncResult<Vec<EventToWrite>> {
        Ok(self.store.calendar_writes()?)
    }

    /// This device's id.
    pub fn device_id(&self) -> SyncResult<DeviceId> {
        Ok(self.store.device_id()?)
    }

    /// The household, once there is one.
    pub fn household(&self) -> SyncResult<Option<HouseholdId>> {
        self.household_opt()
    }

    /// The member list as this device worked it out, checking every change itself.
    pub fn members(&self) -> SyncResult<Option<MemberList>> {
        match self.local(setting::MEMBERS)? {
            None => Ok(None),
            Some(json) => Ok(Some(
                serde_json::from_str(&json).map_err(homefellow_protocol::Error::from)?,
            )),
        }
    }

    /// The numbers of the household keys this device holds (never the keys).
    pub fn key_numbers(&self) -> SyncResult<Vec<u32>> {
        Ok(keys::read_ring(&*self.keys)?
            .iter()
            .map(|k| k.number())
            .collect())
    }

    /// Sends and collects until there's nothing left, or until it can't go on (offline, asked to wait, removed),
    /// and says what happened. The app calls this when it opens and after a save.
    pub fn sync(&mut self) -> SyncResult<SyncReport> {
        self.ready()?;
        let mut report = SyncReport::default();
        if self.removed()? {
            report.stopped = Some(Stop::Removed);
            return Ok(report);
        }
        if let Some(t) = self.waiting_until()? {
            report.stopped = Some(Stop::WaitUntil(t));
            return Ok(report);
        }
        if !self.recovery_checked(&mut report)? {
            return Ok(report);
        }
        self.advertise_version()?;
        let mut finished = false;
        let mut server_supports_inline = false;
        let mut last_has_wanted = None;
        let mut last_holding_back = None;
        for _ in 0..MAX_SYNC_ROUNDS {
            let outcome = self.collect_into(&mut report, server_supports_inline)?;
            server_supports_inline |= outcome.server_supports_inline;
            if outcome.has_wanted.is_some() {
                last_has_wanted = outcome.has_wanted;
                last_holding_back = outcome.holding_back;
            }
            let got = outcome.taken;
            if report.stopped.is_none() {
                self.record_own_row()?;
            }
            self.calendar_upkeep(report.stopped.as_ref())?;
            if report.stopped.is_some() {
                finished = true;
                break;
            }
            let sent = self.send_into(&mut report)?;
            if report.stopped.is_some() || (got == 0 && sent == 0) {
                finished = true;
                break;
            }
        }
        if !finished {
            report.stopped = Some(Stop::MoreToDo);
        }
        if report.stopped.is_none() {
            // Caught up: say how far, set the recovery key a new household is waiting on, and answer what other
            // devices asked for.
            self.acknowledge(&mut report)?;
            if report.stopped.is_none() {
                self.recovery_key_at_start(&mut report)?;
            }
            if report.stopped.is_none() {
                if last_has_wanted == Some(false) {
                    if let Some(hb) = last_holding_back.as_deref() {
                        self.note_holding_back(hb)?;
                    }
                } else {
                    self.answer_wanted(&mut report)?;
                }
            }
            if report.stopped.is_none() {
                self.keep_asking(&mut report)?;
            }
            if report.stopped.is_none() {
                self.share_recovery_words(&mut report)?;
            }
            if report.stopped.is_none() {
                self.look_up_recovery_made(&mut report)?;
            }
            if report.stopped.is_none() {
                self.retry_invite_copy(&mut report)?;
            }
            if report.stopped.is_none() {
                self.send_wake(&mut report)?;
            }
            self.keep_kept_name()?;
        }
        self.report_displaced(&mut report)?;
        Ok(report)
    }

    /// Collects everything after what this device holds, without sending: what joining, removing and the
    /// other membership steps do first, so they act on the list as it stands.
    pub fn catch_up(&mut self) -> SyncResult<SyncReport> {
        self.ready()?;
        let mut report = SyncReport::default();
        if !self.recovery_checked(&mut report)? {
            return Ok(report);
        }
        self.collect_into(&mut report, false)?;
        self.report_displaced(&mut report)?;
        Ok(report)
    }

    // ----- state kept between calls -----

    fn local(&self, name: &str) -> SyncResult<Option<String>> {
        Ok(self.store.local_get(name)?)
    }

    fn set_local(&mut self, name: &str, value: &str) -> SyncResult<()> {
        Ok(self.store.local_set(name, value)?)
    }

    fn household_opt(&self) -> SyncResult<Option<HouseholdId>> {
        self.local(setting::HOUSEHOLD)?
            .map(|h| HouseholdId::parse(&h).map_err(SyncError::from))
            .transpose()
    }

    fn household_id(&self) -> SyncResult<HouseholdId> {
        self.household_opt()?.ok_or(SyncError::NotSetUp)
    }

    /// The device can talk to its household: it has one, and the keys to go with it.
    fn ready(&self) -> SyncResult<()> {
        match self.status()? {
            Status::NotSetUp => Err(SyncError::NotSetUp),
            Status::NeedsInvite => Err(SyncError::NeedsInvite),
            Status::Member { .. } | Status::Removed { .. } => Ok(()),
        }
    }

    fn identity(&self) -> SyncResult<&Identity> {
        self.identity.as_ref().ok_or(SyncError::NotSetUp)
    }

    fn set_members(&mut self, list: &MemberList) -> SyncResult<()> {
        let json = serde_json::to_string(list).map_err(homefellow_protocol::Error::from)?;
        self.set_local(setting::MEMBERS, &json)
    }

    fn collected_to(&self) -> SyncResult<u64> {
        Ok(self
            .local(setting::COLLECTED_TO)?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0))
    }

    fn set_collected_to(&mut self, n: u64) -> SyncResult<()> {
        self.set_local(setting::COLLECTED_TO, &n.to_string())
    }

    fn ring(&self) -> SyncResult<KeyRing> {
        Ok(keys::read_ring(&*self.keys)?)
    }

    fn add_key(&mut self, key: homefellow_protocol::HouseholdKey) -> SyncResult<()> {
        let mut ring = self.ring()?;
        ring.insert(key);
        Ok(keys::write_ring(&mut *self.keys, &ring)?)
    }

    fn removed(&self) -> SyncResult<bool> {
        Ok(self.local(setting::REMOVED)?.is_some())
    }

    /// The recovery code a recovering device holds until it has checked its keys.
    fn recovery_code_in_use(&self) -> SyncResult<Option<homefellow_protocol::RecoveryCode>> {
        let Some(w) = self.keys.get(keys::KeyItem::RecoveryCodeInUse)? else {
            return Ok(None);
        };
        let words = std::str::from_utf8(&w).map_err(|_| SyncError::BadRecoveryCode)?;
        Ok(Some(
            homefellow_protocol::RecoveryCode::parse(words)
                .map_err(|_| SyncError::BadRecoveryCode)?,
        ))
    }

    fn now(&self) -> Moment {
        (self.options.now)()
    }

    fn waiting_until(&mut self) -> SyncResult<Option<Moment>> {
        let Some(t) = self.local(setting::WAIT_UNTIL)? else {
            return Ok(None);
        };
        let now = self.now();
        match Moment::parse(&t) {
            // Kept capped, and capped again on reading, in case this device's clock went back since.
            Ok(t) if now < t => Ok(Some(t.min(self.wait_cap(now)))),
            _ => {
                self.store.local_remove(setting::WAIT_UNTIL)?;
                Ok(None)
            }
        }
    }

    fn offset(&self) -> SyncResult<ClockOffset> {
        let ms: i64 = self
            .local(setting::OFFSET_MS)?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut offset = ClockOffset::default();
        let base = self.now();
        // ClockOffset keeps only the difference; rebuild it from the one kept here.
        if let Ok(mailbox_time) = base.plus_millis(ms) {
            offset.learn(mailbox_time, base);
        }
        Ok(offset)
    }

    /// The latest a wait asked for now may last.
    pub(crate) fn wait_cap(&self, now: Moment) -> Moment {
        now.plus_millis(MAX_WAIT_MS).unwrap_or(now)
    }

    /// Signs `request` with the mailbox's time as best this device knows it and sends it. A refusal saying the
    /// device's clock is off teaches the difference, kept for next time, and the request is signed again. Being
    /// asked to wait is kept too, so `sync` doesn't knock again before then.
    fn call<R: Request + Clone, T>(
        &mut self,
        request: &R,
        send: impl Fn(&dyn Mailbox, &Authed<R>) -> Result<T, MailboxError>,
    ) -> SyncResult<T> {
        for attempt in 0..=STALE_REQUEST_RETRIES {
            // Another open handle can reassign this copy during the exchange.
            // Take short snapshots on either side, never across the network.
            let access = self.store.device_access()?;
            let mailbox = self.mailbox()?;
            let id = self.identity()?;
            let authed =
                self.offset()?
                    .sign(request.clone(), id.device, &id.signing, self.now())?;
            let result = send(&*mailbox, &authed);
            if self.store.device_access()? != access {
                // An accepted bundle remains pending until the next collect.
                // A late refusal must not change the new person's local state.
                return Err(CoreError::Refused(crate::edits::Refusal::RecordChanged).into());
            }
            match result {
                Ok(t) => return Ok(t),
                Err(MailboxError::StaleRequest { mailbox_time })
                    if attempt < STALE_REQUEST_RETRIES =>
                {
                    let local = self.now();
                    let ms = mailbox_time.as_millis().saturating_sub(local.as_millis());
                    self.set_local(setting::OFFSET_MS, &ms.to_string())?;
                }
                Err(MailboxError::TooManyTries { retry_after }) => {
                    let until = retry_after.min(self.wait_cap(self.now()));
                    self.set_local(setting::WAIT_UNTIL, &until.to_text())?;
                    return Err(SyncError::WaitUntil(until));
                }
                Err(e) => return Err(SyncError::Mailbox(e)),
            }
        }
        Err(SyncError::TooManyRounds)
    }

    /// Turns the errors that only mean "not now" into a reason to stop; others stay errors.
    fn soft(&mut self, e: SyncError, report: &mut SyncReport) -> SyncResult<()> {
        let stop = match e {
            SyncError::Mailbox(MailboxError::Transport { .. }) => Stop::Offline,
            SyncError::Mailbox(MailboxError::UpgradeRequired { .. }) => Stop::UpgradeRequired,
            SyncError::Mailbox(MailboxError::Maintenance {
                retry_after_secs, ..
            }) => Stop::Maintenance { retry_after_secs },
            SyncError::Mailbox(MailboxError::HouseholdGone) => Stop::HouseholdGone,
            SyncError::Mailbox(MailboxError::UnreadableResponse { .. }) => Stop::UnreadableResponse,
            SyncError::WaitUntil(t) => Stop::WaitUntil(t),
            SyncError::Mailbox(MailboxError::StaleRequest { .. }) => Stop::StaleRequests,
            SyncError::Mailbox(MailboxError::NotAMember) => {
                // The mailbox refuses only a device that isn't on its list. A device removed by another adult
                // never collects its own removal (it's refused first), so this is how it learns. It stops, and
                // a new invite starts it over as a new device.
                self.set_local(setting::REMOVED, "refused")?;
                report.events.push(Event::RefusedAsNotAMember);
                Stop::NotAMember
            }
            other => return Err(other),
        };
        report.stopped = Some(stop);
        Ok(())
    }

    /// Reports each of this device's entries that lost its number since last reported, once.
    fn report_displaced(&mut self, report: &mut SyncReport) -> SyncResult<()> {
        let displaced = self.store.displaced_own()?;
        if displaced.is_empty() {
            return Ok(());
        }
        let told: Vec<String> = self
            .local(setting::DISPLACED_REPORTED)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let mut all = told.clone();
        for e in displaced {
            if !told.contains(&e.to_text()) {
                report.events.push(Event::OwnEntryDisplaced { entry: e });
                all.push(e.to_text());
            }
        }
        if all.len() != told.len() {
            let json = serde_json::to_string(&all).map_err(homefellow_protocol::Error::from)?;
            self.set_local(setting::DISPLACED_REPORTED, &json)?;
        }
        Ok(())
    }
}
