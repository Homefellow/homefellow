//! Every way a command can fail, as a code the caller acts on without reading the message. The codes are the
//! JSON contract with Swift, the command-line device and the harness.

use homefellow_core::{CoreError, FileProblem, Refusal, SyncError};
use homefellow_protocol::MailboxError;
use serde_json::{json, Value as Json};

/// The two V1 adapters have distinct offline test switches.
#[cfg(not(target_os = "wasi"))]
pub const OFFLINE_MESSAGE: &str = "offline (set by the test switch)";
#[cfg(target_os = "wasi")]
pub const OFFLINE_MESSAGE: &str = "Offline";

/// Why a command failed. `code` is what callers match on; `message` is for people.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    /// The typed reason.
    pub code: Code,
    /// A sentence for a person reading the log.
    pub message: String,
    /// More, where there is something a caller might act on: the mailbox's own refusal, as it sent it.
    pub detail: Option<Json>,
}

/// The typed reasons a command fails. Each is its own code in the reply's `error` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The command isn't JSON.
    BadJson,
    /// The command is JSON but not an object with a text `do`.
    NotACommand,
    /// No command of that name.
    UnknownCommand,
    /// A field is missing, of the wrong type, or out of range.
    BadArgument,
    /// The command id isn't 1 to 64 letters, digits, `-` or `_`.
    BadCommandId,
    /// The same command id was used for a different command.
    IdReused,
    /// Something inside panicked; nothing more is known.
    Panicked,
    /// The test switch has the device offline.
    Offline,
    /// The device has no mailbox address yet.
    NoMailbox,
    /// A mailbox address that is neither `https://` nor `http://`.
    BadAddress,
    /// The mailbox didn't answer.
    NoAnswer,
    /// The mailbox refused; `detail` holds its refusal.
    Refused,
    /// The mailbox asked this device to wait.
    WaitUntil,
    /// No household on this device.
    NotSetUp,
    /// This device already has a household.
    AlreadySetUp,
    /// Restored without its keys; it must be invited again.
    NeedsInvite,
    /// This device has been removed.
    Removed,
    /// Only an adult's device can do this.
    NotAdult,
    /// The device named isn't one that belongs.
    NotAMember,
    /// The invite text isn't one.
    BadInvite,
    /// The welcome package doesn't match the invite.
    BadWelcome,
    /// The words aren't a recovery code.
    BadRecoveryCode,
    /// A member list that doesn't check out.
    MembershipRejected,
    /// Recovered keys that don't match what adults sealed.
    RecoveryKeysDontMatch,
    /// What the mailbox handed a recovering device doesn't check out with the words.
    RecoveryRefused,
    /// A recovery is in progress: finish it, or `abandon_recovery`, before starting, joining or recovering.
    RecoveryInProgress,
    /// `abandon_recovery` on a device that isn't recovering.
    NotRecovering,
    /// A failure of the core's this build doesn't know by name yet: a newer core added it. Still typed, so a
    /// caller can tell it from the others; the message says which.
    Other,
    /// A household key this device doesn't hold.
    MissingKey,
    /// The mailbox kept refusing.
    TooManyRounds,
    /// Catching up stopped short.
    Stopped,
    /// Secure storage failed.
    Keys,
    /// The local identity was readable but malformed at open.
    DamagedKeys,
    /// SQLite reported corruption while opening one local copy.
    DamagedStore,
    /// The protocol crate refused to build, sign or open something.
    Protocol,
    /// The database failed underneath.
    Storage,
    /// A to-do, or another row, that isn't there.
    RowNotThere,
    /// A value of the wrong type for its column, such as a date that isn't one.
    WrongType,
    /// A timing the schema doesn't allow.
    BadTiming,
    /// A to-do timed from itself.
    TimingLoop,
    /// An id that should name another row and doesn't.
    BadReference,
    /// An entry this device doesn't hold.
    UnknownEntry,
    /// This build knows older rules than the store was last opened with.
    RulesVersionLower,
    /// The store's SQLite schema version is newer than this build understands.
    SchemaTooNew,
    /// An entry said to need rules this build doesn't know.
    NeedsUnknownRules,
    /// The core's door refused a write this layer built; a bug here, not the caller's input.
    DoorRefused,
    /// A calendar reading the core doesn't take; `detail` says why.
    BadReading,
    /// A reading for a calendar another device sends.
    CalendarSentByAnother,
    /// A reading naming a household calendar that isn't there.
    UnknownCalendar,
    /// A change formats section 12 gives to someone else: a calendar's sender, an event's calendar or calendar
    /// line, an `event_source` row.
    NotYoursToSet,
    /// Marking written an event that wasn't to be written.
    NoWriteIntent,
    /// An event with no title, a time without both ends, or one that ends before it starts.
    BadNewEvent,
    /// A name or title that is empty or only spaces.
    Blank,
    /// Text longer than its field allows.
    TooLong,
    /// A row the command needs that isn't there: an entity, a to-do, an event, a tick, a note.
    NotThere,
    /// An entity of another type than the command needs: a to-do's `who` must be a person.
    NotA,
    /// Fields for one type of entity given for an entity of another type.
    FieldsForAnotherType,
    /// A to-do timed from itself, directly or through others.
    TimedFromItself,
    /// Something only a repeating to-do has: skipping, an appointment.
    NotRepeating,
    /// A repeating to-do added with neither a first day nor the last time it was done.
    RepeatsUndated,
    /// A time zone that isn't a zone's name.
    BadTimeZone,
    /// More items than one save takes.
    TooMany,
    /// A guided question that isn't on the list.
    UnknownQuestion,
    /// An answer of the wrong sort for its question.
    AnswerDoesntFit,
    /// A morning hour or minute that isn't one.
    BadTimeOfDay,
    /// "None" for a list with entities in it: "no pets" while Biscuit is in the home.
    ListNotEmpty,
    /// A chain of to-dos timed from each other longer than formats section 13 allows.
    ChainTooLong,
    /// A timing or appointment pointing at an event that's cancelled, gone from its calendar, or removed.
    EventEnded,
    /// An occurrence named on an event that doesn't repeat.
    NotARepeatingEvent,
    /// Who a guided question's provider is for, among entities the question isn't about.
    NotForThisQuestion,
    /// A word that isn't in its list, such as a kind of animal the core doesn't know.
    UnknownWord,
    /// A typed detail that isn't on the core's list.
    UnknownDetail,
    /// A typed detail that doesn't fit the entity's kind.
    DetailsWrongKind,
    /// A typed detail's value its rule doesn't allow: a smoke alarm count of 0, a rough age not among those asked.
    DetailOutOfRange,
    /// Deleting someone with a phone in the household, or oneself.
    PersonCantBeDeleted,
    /// Something a child's phone can't do.
    ChildsDevice,
    /// Something a shared device can't do; it needs a person's.
    NotOnAScreen,
    /// Something a shared device does only with a grown-up's code.
    NeedsCode,
    /// A grown-ups' code that isn't the one set.
    WrongCode,
    /// No grown-ups' code is set for this screen yet.
    NoScreenCode,
    /// Too many wrong codes: `detail.seconds` to wait.
    CodeWait,
    /// A shared device taking back what it did more than a moment ago.
    TooLateToUndo,
    /// A number outside what its field allows.
    OutOfRange,
    /// A detail row for no entity.
    NoEntity,
    /// A detail row for an entity of another type.
    WrongEntityType,
    /// An event saved with no time.
    EmptyEventTime,
    /// An agenda's range that ends before it starts or is longer than 400 days.
    BadAgendaRange,
    /// A key for one of this phone's calendars that is empty or too long.
    BadLocalCalendar,
    /// That calendar of this phone is already linked to another household calendar.
    LocalCalendarTaken,
    /// A household calendar this phone sends itself, so there is nothing to link.
    CalendarSentHere,
    /// A first reading of a calendar that looks like one another phone sends: ask "is this the same calendar?"
    LooksLikeCalendar,
    /// A file with nothing in it.
    FileEmpty,
    /// A file larger than the core takes.
    FileTooLarge,
    /// A file's kind that's blank or too long.
    FileBadKind,
    /// A file whose contents aren't the file named.
    FileDamaged,
    /// A file this device doesn't hold.
    FileNotHeld,
    /// The files folder beside the database failed.
    FileFolder,
    /// A file sealed with a household key this device doesn't hold.
    FileMissingKey,
    /// The file the app named couldn't be opened or read.
    FileUnreadable,
    /// A table and column, or a detail, that has no list of words.
    UnknownList,
    /// This device was removed from the household: the core saves nothing more on it.
    DeviceRemoved,
    /// This device was restored from a backup without its keys: the core saves nothing until it is invited again.
    DeviceNeedsInvite,
    /// A typed change or input with a field it doesn't have (a misspelling is never quietly ignored).
    UnknownField,
    /// A typed change or input that doesn't read as its type.
    Unreadable,
    /// An event's time without both ends, in mixed forms, or ending before it starts.
    BadEventTime,
    /// A repeat pattern the core doesn't work out.
    BadRepeat,
    /// `notifications_scheduled` with ids that aren't those of the plan last given.
    PlanChanged,
    /// The saved Household record changed after this editor opened.
    RecordChanged,
    /// A change on a phone that joined or recovered and hasn't said whose it is yet: `set_device_person`.
    NoPerson,
    /// Forgetting the household on a phone that still belongs, without `asked`.
    StillBelongs,
    /// Saying whose a phone is when it already says someone else, without `change`.
    PersonAlreadySet,
    /// `merge_people` with the same person twice.
    MergeWithItself,
    /// A tick would be copied without proof of the original earning.
    ChoreOriginUnknown,
    /// A copy or backup that isn't one this device takes: damaged, cut short, another household's, made by a
    /// device that doesn't belong, or not opening with what was given.
    BadCopy,
    /// No recovery key to use: the household has none, or this device doesn't keep it and no words were given.
    NoRecoveryCode,
    /// A backup sealed to an earlier recovery key: "This backup is from before the recovery words changed".
    BackupFromEarlierKey,
    /// Side by side: a hello that isn't one, or names a device the list has with other keys, or none was sent.
    BadHello,
    /// Ask has no model chosen, or its file isn't on this device.
    AskNoModel,
    /// Nothing answered at Ask's model's address.
    AskUnreachable,
    /// Something answered at the address, but not as a model that could take the question.
    AskModelFailed,
    /// The model on the device couldn't be loaded or run.
    AskModelBroken,
    /// The model took longer than a call may.
    AskTooSlow,
    /// A question that's blank.
    AskBadQuestion,
    /// A question longer than Ask takes (2000 bytes).
    AskQuestionTooLong,
    /// An address or model name Ask can't use.
    AskBadAddress,
    /// A plain http address that isn't on the home network.
    AskNotHomeNetwork,
    /// No chat with that id on this device.
    AskNoSuchChat,
    /// The chat has no question waiting.
    AskNothingAsked,
    /// No test of a model with that id.
    AskNoSuchTest,
    /// No write proposal with that id on that message.
    AskNoSuchProposal,
    /// That write proposal was already handled.
    AskProposalAlreadyHandled,
    /// This build has no agent.
    AskUnavailable,
}

impl Code {
    /// Every code, for the tests and the list in docs/ffi.md.
    pub const ALL: &'static [Code] = &[
        Code::BadJson,
        Code::NotACommand,
        Code::UnknownCommand,
        Code::BadArgument,
        Code::BadCommandId,
        Code::IdReused,
        Code::Panicked,
        Code::Offline,
        Code::NoMailbox,
        Code::BadAddress,
        Code::NoAnswer,
        Code::Refused,
        Code::WaitUntil,
        Code::NotSetUp,
        Code::AlreadySetUp,
        Code::NeedsInvite,
        Code::Removed,
        Code::NotAdult,
        Code::NotAMember,
        Code::BadInvite,
        Code::BadWelcome,
        Code::BadRecoveryCode,
        Code::MembershipRejected,
        Code::RecoveryKeysDontMatch,
        Code::RecoveryRefused,
        Code::RecoveryInProgress,
        Code::NotRecovering,
        Code::Other,
        Code::MissingKey,
        Code::TooManyRounds,
        Code::Stopped,
        Code::Keys,
        Code::DamagedKeys,
        Code::DamagedStore,
        Code::Protocol,
        Code::Storage,
        Code::RowNotThere,
        Code::WrongType,
        Code::BadTiming,
        Code::TimingLoop,
        Code::BadReference,
        Code::UnknownEntry,
        Code::RulesVersionLower,
        Code::SchemaTooNew,
        Code::NeedsUnknownRules,
        Code::DoorRefused,
        Code::BadReading,
        Code::CalendarSentByAnother,
        Code::UnknownCalendar,
        Code::NotYoursToSet,
        Code::NoWriteIntent,
        Code::BadNewEvent,
        Code::Blank,
        Code::TooLong,
        Code::NotThere,
        Code::NotA,
        Code::FieldsForAnotherType,
        Code::TimedFromItself,
        Code::NotRepeating,
        Code::RepeatsUndated,
        Code::BadTimeZone,
        Code::TooMany,
        Code::UnknownQuestion,
        Code::AnswerDoesntFit,
        Code::BadTimeOfDay,
        Code::ListNotEmpty,
        Code::ChainTooLong,
        Code::EventEnded,
        Code::NotARepeatingEvent,
        Code::NotForThisQuestion,
        Code::UnknownWord,
        Code::UnknownDetail,
        Code::DetailsWrongKind,
        Code::DetailOutOfRange,
        Code::PersonCantBeDeleted,
        Code::ChildsDevice,
        Code::NotOnAScreen,
        Code::NeedsCode,
        Code::WrongCode,
        Code::NoScreenCode,
        Code::CodeWait,
        Code::TooLateToUndo,
        Code::OutOfRange,
        Code::NoEntity,
        Code::WrongEntityType,
        Code::EmptyEventTime,
        Code::BadAgendaRange,
        Code::BadLocalCalendar,
        Code::LocalCalendarTaken,
        Code::CalendarSentHere,
        Code::LooksLikeCalendar,
        Code::FileEmpty,
        Code::FileTooLarge,
        Code::FileBadKind,
        Code::FileDamaged,
        Code::FileNotHeld,
        Code::FileFolder,
        Code::FileMissingKey,
        Code::FileUnreadable,
        Code::UnknownList,
        Code::PlanChanged,
        Code::RecordChanged,
        Code::DeviceRemoved,
        Code::DeviceNeedsInvite,
        Code::UnknownField,
        Code::Unreadable,
        Code::BadEventTime,
        Code::BadRepeat,
        Code::NoPerson,
        Code::StillBelongs,
        Code::PersonAlreadySet,
        Code::MergeWithItself,
        Code::ChoreOriginUnknown,
        Code::BadCopy,
        Code::NoRecoveryCode,
        Code::BadHello,
        Code::BackupFromEarlierKey,
        Code::AskNoModel,
        Code::AskUnreachable,
        Code::AskModelFailed,
        Code::AskModelBroken,
        Code::AskTooSlow,
        Code::AskBadQuestion,
        Code::AskQuestionTooLong,
        Code::AskBadAddress,
        Code::AskNotHomeNetwork,
        Code::AskNoSuchChat,
        Code::AskNothingAsked,
        Code::AskNoSuchTest,
        Code::AskNoSuchProposal,
        Code::AskProposalAlreadyHandled,
        Code::AskUnavailable,
    ];

    /// The code as it appears in a reply.
    pub fn as_str(self) -> &'static str {
        use Code::*;
        match self {
            BadJson => "bad_json",
            NotACommand => "not_a_command",
            UnknownCommand => "unknown_command",
            BadArgument => "bad_argument",
            BadCommandId => "bad_command_id",
            IdReused => "id_reused",
            Panicked => "panicked",
            Offline => "offline",
            NoMailbox => "no_mailbox",
            BadAddress => "bad_address",
            NoAnswer => "no_answer",
            Refused => "refused",
            WaitUntil => "wait_until",
            NotSetUp => "not_set_up",
            AlreadySetUp => "already_set_up",
            NeedsInvite => "needs_invite",
            Removed => "removed",
            NotAdult => "not_adult",
            NotAMember => "not_a_member",
            BadInvite => "bad_invite",
            BadWelcome => "bad_welcome",
            BadRecoveryCode => "bad_recovery_code",
            MembershipRejected => "membership_rejected",
            RecoveryKeysDontMatch => "recovery_keys_dont_match",
            RecoveryRefused => "recovery_refused",
            RecoveryInProgress => "recovery_in_progress",
            NotRecovering => "not_recovering",
            Other => "other",
            MissingKey => "missing_key",
            TooManyRounds => "too_many_rounds",
            Stopped => "stopped",
            Keys => "keys",
            DamagedKeys => "damaged_keys",
            DamagedStore => "damaged_store",
            Protocol => "protocol",
            Storage => "storage",
            RowNotThere => "row_not_there",
            WrongType => "wrong_type",
            BadTiming => "bad_timing",
            TimingLoop => "timing_loop",
            BadReference => "bad_reference",
            UnknownEntry => "unknown_entry",
            RulesVersionLower => "rules_version_lower",
            SchemaTooNew => "schema_too_new",
            NeedsUnknownRules => "needs_unknown_rules",
            DoorRefused => "door_refused",
            BadReading => "bad_reading",
            CalendarSentByAnother => "calendar_sent_by_another",
            UnknownCalendar => "unknown_calendar",
            NotYoursToSet => "not_yours_to_set",
            NoWriteIntent => "no_write_intent",
            BadNewEvent => "bad_new_event",
            Blank => "blank",
            TooLong => "too_long",
            NotThere => "not_there",
            NotA => "not_a",
            FieldsForAnotherType => "fields_for_another_type",
            TimedFromItself => "timed_from_itself",
            NotRepeating => "not_repeating",
            RepeatsUndated => "repeats_undated",
            BadTimeZone => "bad_time_zone",
            TooMany => "too_many",
            UnknownQuestion => "unknown_question",
            AnswerDoesntFit => "answer_doesnt_fit",
            BadTimeOfDay => "bad_time_of_day",
            ListNotEmpty => "list_not_empty",
            ChainTooLong => "chain_too_long",
            EventEnded => "event_ended",
            NotARepeatingEvent => "not_a_repeating_event",
            NotForThisQuestion => "not_for_this_question",
            UnknownWord => "unknown_word",
            UnknownDetail => "unknown_detail",
            DetailsWrongKind => "details_wrong_kind",
            DetailOutOfRange => "detail_out_of_range",
            PersonCantBeDeleted => "person_cant_be_deleted",
            ChildsDevice => "childs_device",
            NotOnAScreen => "not_on_a_screen",
            NeedsCode => "needs_code",
            WrongCode => "wrong_code",
            NoScreenCode => "no_screen_code",
            CodeWait => "code_wait",
            TooLateToUndo => "too_late_to_undo",
            OutOfRange => "out_of_range",
            NoEntity => "no_entity",
            WrongEntityType => "wrong_entity_type",
            EmptyEventTime => "empty_event_time",
            BadAgendaRange => "bad_agenda_range",
            BadLocalCalendar => "bad_local_calendar",
            LocalCalendarTaken => "local_calendar_taken",
            CalendarSentHere => "calendar_sent_here",
            LooksLikeCalendar => "looks_like_calendar",
            FileEmpty => "file_empty",
            FileTooLarge => "file_too_large",
            FileBadKind => "file_bad_kind",
            FileDamaged => "file_damaged",
            FileNotHeld => "file_not_held",
            FileFolder => "file_folder",
            FileMissingKey => "file_missing_key",
            FileUnreadable => "file_unreadable",
            UnknownList => "unknown_list",
            PlanChanged => "plan_changed",
            RecordChanged => "record_changed",
            DeviceRemoved => "device_removed",
            DeviceNeedsInvite => "device_needs_invite",
            UnknownField => "unknown_field",
            Unreadable => "unreadable",
            BadEventTime => "bad_event_time",
            BadRepeat => "bad_repeat",
            NoPerson => "no_person",
            StillBelongs => "still_belongs",
            PersonAlreadySet => "person_already_set",
            MergeWithItself => "merge_with_itself",
            ChoreOriginUnknown => "chore_origin_unknown",
            BadCopy => "bad_copy",
            NoRecoveryCode => "no_recovery_code",
            BadHello => "bad_hello",
            BackupFromEarlierKey => "backup_from_earlier_key",
            AskNoModel => "ask_no_model",
            AskUnreachable => "ask_unreachable",
            AskModelFailed => "ask_model_failed",
            AskModelBroken => "ask_model_broken",
            AskTooSlow => "ask_too_slow",
            AskBadQuestion => "ask_bad_question",
            AskQuestionTooLong => "ask_question_too_long",
            AskBadAddress => "ask_bad_address",
            AskNotHomeNetwork => "ask_not_home_network",
            AskNoSuchChat => "ask_no_such_chat",
            AskNothingAsked => "ask_nothing_asked",
            AskNoSuchTest => "ask_no_such_test",
            AskNoSuchProposal => "ask_no_such_proposal",
            AskProposalAlreadyHandled => "ask_proposal_already_handled",
            AskUnavailable => "ask_unavailable",
        }
    }
}

impl Failure {
    /// Only a confirmed integrity failure at open can offer a local reset.
    /// Keep ordinary commands, temporary locks and platform refusals distinct.
    pub fn opening(error: SyncError) -> Self {
        match error {
            SyncError::Keys(homefellow_core::KeyStoreError::Damaged(_)) => {
                Self::new(Code::DamagedKeys, "The local device identity is damaged.")
            }
            SyncError::Core(CoreError::Sql(sql)) => Self::opening_sql(sql),
            other => other.into(),
        }
    }

    /// Applies to one device's household or command journal, never to the mailbox.
    pub fn opening_sql(error: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        match error.sqlite_error_code() {
            Some(DatabaseCorrupt | NotADatabase) => {
                Self::new(Code::DamagedStore, "The local database is damaged.")
            }
            _ => error.into(),
        }
    }

    /// A failure with no detail.
    pub fn new(code: Code, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
            detail: None,
        }
    }

    /// A field that's missing, of the wrong type or out of range.
    pub fn arg(message: impl Into<String>) -> Failure {
        Failure::new(Code::BadArgument, message)
    }

    /// The reply: `{"ok": false, "error": <code>, "message": ..., "detail": ...}`.
    pub fn to_json(&self) -> Json {
        let mut reply = json!({"ok": false, "error": self.code.as_str(), "message": self.message});
        if let Some(d) = &self.detail {
            reply["detail"] = d.clone();
        }
        reply
    }
}

impl From<MailboxError> for Failure {
    fn from(e: MailboxError) -> Failure {
        match &e {
            MailboxError::Transport { message } if message == OFFLINE_MESSAGE => {
                Failure::new(Code::Offline, message.clone())
            }
            MailboxError::Transport { message } => Failure::new(
                Code::NoAnswer,
                format!("the mailbox didn't answer: {message}"),
            ),
            MailboxError::TooManyTries { .. } => Failure {
                code: Code::WaitUntil,
                message: e.to_string(),
                detail: serde_json::to_value(&e).ok(),
            },
            _ => Failure {
                code: Code::Refused,
                message: format!("the mailbox refused: {e}"),
                detail: serde_json::to_value(&e).ok(),
            },
        }
    }
}

impl From<SyncError> for Failure {
    fn from(e: SyncError) -> Failure {
        let message = e.to_string();
        let code = match e {
            SyncError::Core(c) => return c.into(),
            SyncError::Mailbox(m) => return m.into(),
            SyncError::Keys(_) => Code::Keys,
            SyncError::Protocol(_) => Code::Protocol,
            SyncError::WaitUntil(t) => {
                return Failure {
                    code: Code::WaitUntil,
                    message,
                    detail: Some(json!({"until": t.to_text()})),
                };
            }
            SyncError::NotSetUp => Code::NotSetUp,
            SyncError::AlreadySetUp => Code::AlreadySetUp,
            SyncError::NeedsInvite => Code::NeedsInvite,
            SyncError::Removed => Code::Removed,
            SyncError::NotAdult => Code::NotAdult,
            SyncError::NotAMember(_) => Code::NotAMember,
            SyncError::BadInvite => Code::BadInvite,
            SyncError::BadWelcome => Code::BadWelcome,
            SyncError::BadRecoveryCode => Code::BadRecoveryCode,
            SyncError::Membership(_) => Code::MembershipRejected,
            SyncError::RecoveryKeysDontMatch => Code::RecoveryKeysDontMatch,
            SyncError::MissingKey(_) => Code::MissingKey,
            SyncError::TooManyRounds => Code::TooManyRounds,
            SyncError::Stopped(_) => Code::Stopped,
            SyncError::RecoveryInProgress => Code::RecoveryInProgress,
            SyncError::NotRecovering => Code::NotRecovering,
            SyncError::BadAddress => Code::BadAddress,
            SyncError::NoMailbox => Code::NoMailbox,
            SyncError::File(p) => file_problem_code(&p),
            SyncError::StillBelongs => Code::StillBelongs,
            SyncError::NoRecoveryCode => Code::NoRecoveryCode,
            SyncError::BadHello => Code::BadHello,
            SyncError::BackupFromEarlierKey => Code::BackupFromEarlierKey,
            // A hub let in by a grown-up's invite: the invite wasn't one a hub can use.
            SyncError::GrownUpsDevice => Code::BadInvite,
            SyncError::Hub(p) => return hub_failure(p, message),
            // A variant added to the core later still gets a code, never a build break or a panic.
            #[allow(unreachable_patterns)]
            _ => Code::Other,
        };
        Failure::new(code, message)
    }
}

/// A household's home hub that couldn't be asked, or whose answer didn't check out. A refusal is `refused`, as a
/// mailbox's is, with the hub's status and words in `detail` (`{"from": "hub", "status", "error"}`).
fn hub_failure(p: homefellow_core::HubProblem, message: String) -> Failure {
    use homefellow_core::HubProblem as P;
    let code = match &p {
        P::NoLink | P::NoAnswer(_) => Code::NoAnswer,
        P::BadAddress => Code::BadAddress,
        P::BadId | P::BadQuestion | P::BadSearch => Code::BadArgument,
        P::BadAnswer(_) => Code::Protocol,
        P::Refused {
            status,
            message: said,
        } => {
            return Failure {
                code: Code::Refused,
                message,
                detail: Some(json!({"from": "hub", "status": status, "error": said})),
            }
        }
        P::Stale => {
            return Failure {
                code: Code::Refused,
                message,
                detail: Some(json!({"from": "hub", "status": 401, "error": "stale"})),
            }
        }
        // A problem a newer core added still gets a code, never a build break or a panic.
        #[allow(unreachable_patterns)]
        _ => Code::Other,
    };
    Failure::new(code, message)
}

/// The code for a file that couldn't be added, sent or fetched.
pub fn file_problem_code(p: &FileProblem) -> Code {
    match p {
        FileProblem::Empty => Code::FileEmpty,
        FileProblem::TooLarge { .. } => Code::FileTooLarge,
        FileProblem::BadKind => Code::FileBadKind,
        FileProblem::Damaged => Code::FileDamaged,
        FileProblem::NotHeld => Code::FileNotHeld,
        FileProblem::Folder(_) => Code::FileFolder,
        FileProblem::MissingKey(_) => Code::FileMissingKey,
        // A problem a newer core added still gets a code, never a build break or a panic.
        #[allow(unreachable_patterns)]
        _ => Code::Other,
    }
}

/// The code for a typed function's refusal.
pub fn refusal_code(r: &Refusal) -> Code {
    match r {
        Refusal::Blank { .. } => Code::Blank,
        Refusal::TooLong { .. } => Code::TooLong,
        Refusal::NotThere { .. } => Code::NotThere,
        Refusal::RecordChanged => Code::RecordChanged,
        Refusal::NotA { .. } => Code::NotA,
        Refusal::FieldsForAnotherType { .. } => Code::FieldsForAnotherType,
        Refusal::TimedFromItself => Code::TimedFromItself,
        Refusal::NotRepeating => Code::NotRepeating,
        Refusal::RepeatsUndated => Code::RepeatsUndated,
        Refusal::BadTimeZone => Code::BadTimeZone,
        Refusal::TooMany { .. } => Code::TooMany,
        Refusal::UnknownQuestion(_) => Code::UnknownQuestion,
        Refusal::AnswerDoesntFit { .. } => Code::AnswerDoesntFit,
        Refusal::BadTimeOfDay => Code::BadTimeOfDay,
        Refusal::ListNotEmpty { .. } => Code::ListNotEmpty,
        Refusal::ChainTooLong { .. } => Code::ChainTooLong,
        Refusal::EventEnded => Code::EventEnded,
        Refusal::NotARepeatingEvent => Code::NotARepeatingEvent,
        Refusal::NotForThisQuestion => Code::NotForThisQuestion,
        Refusal::UnknownField { .. } => Code::UnknownField,
        Refusal::Unreadable { .. } => Code::Unreadable,
        Refusal::BadEventTime => Code::BadEventTime,
        Refusal::BadRepeat => Code::BadRepeat,
        Refusal::NoPerson => Code::NoPerson,
        Refusal::PersonAlreadySet => Code::PersonAlreadySet,
        Refusal::MergeWithItself => Code::MergeWithItself,
        Refusal::ChoreOriginUnknown => Code::ChoreOriginUnknown,
        Refusal::PersonCantBeDeleted => Code::PersonCantBeDeleted,
        Refusal::ChildsDevice => Code::ChildsDevice,
        Refusal::NotOnAScreen => Code::NotOnAScreen,
        Refusal::NeedsCode => Code::NeedsCode,
        Refusal::WrongCode => Code::WrongCode,
        Refusal::NoScreenCode => Code::NoScreenCode,
        Refusal::CodeWait { .. } => Code::CodeWait,
        Refusal::TooLateToUndo => Code::TooLateToUndo,
        Refusal::OutOfRange { .. } => Code::OutOfRange,
        #[allow(unreachable_patterns)]
        _ => Code::Other,
    }
}

impl From<CoreError> for Failure {
    fn from(e: CoreError) -> Failure {
        use CoreError::*;
        let code = match &e {
            Sql(_) => Code::Storage,
            Protocol(_) => Code::Protocol,
            RowNotThere { .. } => Code::RowNotThere,
            WrongType { .. } => Code::WrongType,
            UnknownWord { .. } => Code::UnknownWord,
            BadTiming(_) => Code::BadTiming,
            TimingLoop { .. } => Code::TimingLoop,
            BadReference { .. } => Code::BadReference,
            UnknownEntry(_) => Code::UnknownEntry,
            RulesVersionLower { .. } => Code::RulesVersionLower,
            SchemaTooNew { .. } => Code::SchemaTooNew,
            NeedsUnknownRules { .. } => Code::NeedsUnknownRules,
            BadReading(p) => {
                return Failure {
                    code: Code::BadReading,
                    message: e.to_string(),
                    detail: Some(json!({"problem": format!("{p:?}")})),
                };
            }
            CalendarSentByAnother { .. } => Code::CalendarSentByAnother,
            UnknownCalendar { .. } => Code::UnknownCalendar,
            NotYoursToSet { .. } => Code::NotYoursToSet,
            NoWriteIntent { .. } => Code::NoWriteIntent,
            BadNewEvent => Code::BadNewEvent,
            BadAgendaRange => Code::BadAgendaRange,
            BadLocalCalendar => Code::BadLocalCalendar,
            LocalCalendarTaken { .. } => Code::LocalCalendarTaken,
            CalendarSentHere { .. } => Code::CalendarSentHere,
            LooksLikeCalendar { calendar } => {
                // The household calendar it looks like, for the app to offer linking to.
                return Failure {
                    code: Code::LooksLikeCalendar,
                    message: e.to_string(),
                    detail: Some(json!({"calendar": calendar})),
                };
            }
            Refused(r) => refusal_code(r),
            UnknownDetailsEntry { .. } => Code::UnknownDetail,
            DetailsWrongKind { .. } => Code::DetailsWrongKind,
            DetailOutOfRange { .. } => Code::DetailOutOfRange,
            NoEntity { .. } => Code::NoEntity,
            WrongEntityType { .. } => Code::WrongEntityType,
            EmptyEventTime => Code::EmptyEventTime,
            DeviceRemoved => Code::DeviceRemoved,
            DeviceNeedsInvite => Code::DeviceNeedsInvite,
            BadCopy(_) => Code::BadCopy,
            // This layer builds these writes itself, so the door refusing one of these is a bug here.
            UnknownTable(_)
            | UnknownColumn { .. }
            | NotWritable { .. }
            | MadeFromPartChanged { .. }
            | MissingPart { .. }
            | WrongMadeFromId { .. }
            | IdRequired { .. }
            | AddSetsGone { .. }
            | NoGone { .. }
            | EmptyWrite
            | AddWithoutAnchor { .. }
            | EmptyActor
            | CalendarByPerson
            | NoWho
            | TwoWritesToOneLine { .. }
            | NoDetails { .. }
            | BadKind(_)
            | NumberTaken { .. }
            | NotReadOnly
            | NotOneStatement
            | BadToken
            | BadLocalWrite => Code::DoorRefused,
            #[allow(unreachable_patterns)]
            _ => Code::Other,
        };
        let mut f = Failure::new(code, e.to_string());
        // How long a screen waits before the next try of its grown-ups' code.
        if let Refused(Refusal::CodeWait { seconds }) = &e {
            f.detail = Some(json!({"seconds": seconds}));
        }
        f
    }
}

impl From<rusqlite::Error> for Failure {
    fn from(e: rusqlite::Error) -> Failure {
        Failure::new(Code::Storage, e.to_string())
    }
}

impl From<homefellow_core::KeyStoreError> for Failure {
    fn from(e: homefellow_core::KeyStoreError) -> Failure {
        Failure::new(Code::Keys, e.to_string())
    }
}

impl From<homefellow_protocol::Error> for Failure {
    fn from(e: homefellow_protocol::Error) -> Failure {
        Failure::new(Code::Protocol, e.to_string())
    }
}

impl From<homefellow_core::ask::AskError> for Failure {
    fn from(e: homefellow_core::ask::AskError) -> Self {
        use homefellow_core::ask::AskError;
        let code = match e {
            AskError::Core(CoreError::Refused(Refusal::OutOfRange { field: "card edit" })) => {
                return Failure::arg("Edit the visible fields only.")
            }
            AskError::Core(c) => return Failure::from(c),
            AskError::NoModel => Code::AskNoModel,
            AskError::Unreachable => Code::AskUnreachable,
            AskError::ModelFailed => Code::AskModelFailed,
            AskError::ModelBroken => Code::AskModelBroken,
            AskError::TooSlow => Code::AskTooSlow,
            AskError::BadQuestion => Code::AskBadQuestion,
            AskError::QuestionTooLong => Code::AskQuestionTooLong,
            AskError::BadAddress => Code::AskBadAddress,
            AskError::NotHomeNetwork => Code::AskNotHomeNetwork,
            AskError::NoSuchChat => Code::AskNoSuchChat,
            AskError::NothingAsked => Code::AskNothingAsked,
            AskError::NoSuchTest => Code::AskNoSuchTest,
            AskError::NoSuchProposal => Code::AskNoSuchProposal,
            AskError::ProposalAlreadyHandled => Code::AskProposalAlreadyHandled,
            AskError::Unavailable => Code::AskUnavailable,
        };
        let message = if cfg!(target_os = "wasi") {
            e.to_string()
        } else {
            format!("ask refused: {}", code.as_str())
        };
        Failure::new(code, message)
    }
}
