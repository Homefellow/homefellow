// The README is the crate's documentation.
#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod access;
pub mod agenda;
mod apply;
pub mod apps;
pub mod ask;
pub mod birthdays;
pub mod calendar;
pub mod chores;
pub mod colours;
pub mod contacts;
pub mod contacts_csv;
pub mod copy;
pub mod deleting;
mod device;
pub mod due;
pub mod edits;
mod error;
pub mod event_view;
pub mod events;
pub mod family_lists;
pub mod family_screen;
pub mod home;
pub mod keys;
pub mod labels;
pub mod limits;
pub mod lists;
pub mod lookups;
pub mod merge;
pub mod notify;
pub mod occurrences;
pub mod photos;
pub mod questions;
mod rebuild;
pub mod registration;
pub mod repeats;
mod rights;
pub mod rounds;
mod save;
pub mod schema;
pub mod search;
pub mod sending;
mod sql;
mod store;
mod sync;
pub mod today_board;
pub mod todos;
pub mod who_set;

pub use access::{with_device_access, DeviceAccess};
pub use agenda::{Agenda, AgendaCalendar, AgendaItem, AgendaOptions, CutShort, Whom};
pub use calendar::ReadPart;
pub use calendar::{
    CalendarReading, EventAdded, EventMatch, EventToWrite, MatchedBy, NewEvent, ReadCalendar,
    ReadEvent, ReadOccurrence, ReadingProblem, ReadingTaken,
};
pub use calendar::{SkipsNotJudged, SkipsWhy};
pub use contacts::{CardYear, CardYearChange, Contact, ContactChange, ContactsFilter, NewContact};
pub use contacts_csv::{CsvExport, CsvExported, CsvImport, CsvImported, CsvPreview, ExportFormat};
pub use device::{
    fixed_mailbox, Abandoned, BackupCoverage, BackupInfo, BackupLoaded, BundleProblem, Connect,
    Connector, CopyLimits, CopyState, Device, Event, HeldClaim, HouseholdSetup, Invite,
    KeptHousehold, MailboxAddress, NearAdmitted, NearCheck, NearFile, NearFiles, Person,
    RecoveryMade, SharedMailbox, Status, Stop, SyncError, SyncReport, SyncResult, WordsChange,
    AUTOMATIC_BACKUP_HOURS, NEAR_INVITE_MS, REFUSALS_TO_TELL,
};
pub use device::{
    hub_photo_year, HubAskJob, HubAskStatus, HubPhoto, HubPhotoAlbum, HubPhotoAsset, HubPhotoFeed,
    HubPhotoPeopleReply, HubPhotoPerson, HubPhotoSearchQuery, HubPhotoSearchReply, HubPhotoSize,
    HubProblem, SharedHubLink, DEFAULT_HUB_PHOTO_SEARCH_LIMIT, MAX_HUB_ASK_HISTORY,
    MAX_HUB_ASK_TURN_CHARS, MAX_HUB_PHOTO_SEARCH_LIMIT, MAX_HUB_PHOTO_SEARCH_PAGE,
    MAX_HUB_PHOTO_SEARCH_PEOPLE, MAX_HUB_PHOTO_SEARCH_QUERY,
};
pub use device::{FileProblem, FilesFetched, FilesSent, PersonSet, MAX_FILE_BYTES};
pub use due::{DueTodo, Occurrence, Occurrences, StoredEvents};
pub use due::{EventState, Stopped, WeekStarts};
pub use edits::{from_json, Done, Field, Refusal};
pub use error::{CoreError, Result, TimingProblem};
pub use event_view::{EventTodo, EventView, Tie};
pub use events::{EventFamily, OwnEventChange};
pub use family_screen::DeviceType;
pub use home::{
    EntityChange, EntityPage, EntityType, HomeLists, Household, HouseholdChange, KindFields,
    NewEntity,
};
#[cfg(feature = "simulator-file-keys")]
pub use keys::FileKeyStore;
pub use keys::{KeyItem, KeyStore, KeyStoreError, MemoryKeyStore};
pub use occurrences::CalendarEvents;
pub use photos::{
    NewPhotoCollection, NewPhotoPick, PhotoCollection, PhotoCollectionChange, PhotoCollectionPage,
    PhotoCollectionsFilter, PhotoPick, PhotoReview, PhotoVoted,
};
pub use rebuild::Snapshot;
pub use save::{edit_group, group, SaveOptions, Saved, Who, Write};
pub use search::Found;
pub use sending::{CalendarInfo, CalendarMatch, LocalCalendar, ShownAs};
pub use store::{
    check_existing_household, configure_local_database, DetailEntry, DeviceProgress, HistoryItem,
    Now, Row, Standing, Store, StoreOptions,
};
pub use sync::{Incoming, Outcome};
pub use today_board::{
    PresetSpec, ResolvedTodayBoard, SizeOption, TodayBoard, VariantOption, WidgetPlacement,
    WidgetSize, WidgetSpec,
};
pub use todos::{NewTodo, Timing, TodoChange};
pub use who_set::{SetBy, SetHow};

#[cfg(test)]
mod tests;
