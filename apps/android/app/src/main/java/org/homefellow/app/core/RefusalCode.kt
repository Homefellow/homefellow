// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
package org.homefellow.app.core

sealed class RefusalCode(val wire: String) {
    data object BadJson : RefusalCode("bad_json")
    data object NotACommand : RefusalCode("not_a_command")
    data object UnknownCommand : RefusalCode("unknown_command")
    data object BadArgument : RefusalCode("bad_argument")
    data object BadCommandId : RefusalCode("bad_command_id")
    data object IdReused : RefusalCode("id_reused")
    data object Panicked : RefusalCode("panicked")
    data object Offline : RefusalCode("offline")
    data object NoMailbox : RefusalCode("no_mailbox")
    data object BadAddress : RefusalCode("bad_address")
    data object NoAnswer : RefusalCode("no_answer")
    data object Refused : RefusalCode("refused")
    data object WaitUntil : RefusalCode("wait_until")
    data object NotSetUp : RefusalCode("not_set_up")
    data object AlreadySetUp : RefusalCode("already_set_up")
    data object NeedsInvite : RefusalCode("needs_invite")
    data object Removed : RefusalCode("removed")
    data object NotAdult : RefusalCode("not_adult")
    data object NotAMember : RefusalCode("not_a_member")
    data object BadInvite : RefusalCode("bad_invite")
    data object BadWelcome : RefusalCode("bad_welcome")
    data object BadRecoveryCode : RefusalCode("bad_recovery_code")
    data object MembershipRejected : RefusalCode("membership_rejected")
    data object RecoveryKeysDontMatch : RefusalCode("recovery_keys_dont_match")
    data object RecoveryRefused : RefusalCode("recovery_refused")
    data object RecoveryInProgress : RefusalCode("recovery_in_progress")
    data object NotRecovering : RefusalCode("not_recovering")
    data object Other : RefusalCode("other")
    data object MissingKey : RefusalCode("missing_key")
    data object TooManyRounds : RefusalCode("too_many_rounds")
    data object Stopped : RefusalCode("stopped")
    data object Keys : RefusalCode("keys")
    data object DamagedKeys : RefusalCode("damaged_keys")
    data object DamagedStore : RefusalCode("damaged_store")
    data object Protocol : RefusalCode("protocol")
    data object Storage : RefusalCode("storage")
    data object RowNotThere : RefusalCode("row_not_there")
    data object WrongType : RefusalCode("wrong_type")
    data object BadTiming : RefusalCode("bad_timing")
    data object TimingLoop : RefusalCode("timing_loop")
    data object BadReference : RefusalCode("bad_reference")
    data object UnknownEntry : RefusalCode("unknown_entry")
    data object RulesVersionLower : RefusalCode("rules_version_lower")
    data object SchemaTooNew : RefusalCode("schema_too_new")
    data object NeedsUnknownRules : RefusalCode("needs_unknown_rules")
    data object DoorRefused : RefusalCode("door_refused")
    data object BadReading : RefusalCode("bad_reading")
    data object CalendarSentByAnother : RefusalCode("calendar_sent_by_another")
    data object UnknownCalendar : RefusalCode("unknown_calendar")
    data object NotYoursToSet : RefusalCode("not_yours_to_set")
    data object NoWriteIntent : RefusalCode("no_write_intent")
    data object BadNewEvent : RefusalCode("bad_new_event")
    data object Blank : RefusalCode("blank")
    data object TooLong : RefusalCode("too_long")
    data object NotThere : RefusalCode("not_there")
    data object NotA : RefusalCode("not_a")
    data object FieldsForAnotherType : RefusalCode("fields_for_another_type")
    data object TimedFromItself : RefusalCode("timed_from_itself")
    data object NotRepeating : RefusalCode("not_repeating")
    data object RepeatsUndated : RefusalCode("repeats_undated")
    data object BadTimeZone : RefusalCode("bad_time_zone")
    data object TooMany : RefusalCode("too_many")
    data object UnknownQuestion : RefusalCode("unknown_question")
    data object AnswerDoesntFit : RefusalCode("answer_doesnt_fit")
    data object BadTimeOfDay : RefusalCode("bad_time_of_day")
    data object ListNotEmpty : RefusalCode("list_not_empty")
    data object ChainTooLong : RefusalCode("chain_too_long")
    data object EventEnded : RefusalCode("event_ended")
    data object NotARepeatingEvent : RefusalCode("not_a_repeating_event")
    data object NotForThisQuestion : RefusalCode("not_for_this_question")
    data object UnknownWord : RefusalCode("unknown_word")
    data object UnknownDetail : RefusalCode("unknown_detail")
    data object DetailsWrongKind : RefusalCode("details_wrong_kind")
    data object DetailOutOfRange : RefusalCode("detail_out_of_range")
    data object PersonCantBeDeleted : RefusalCode("person_cant_be_deleted")
    data object ChildsDevice : RefusalCode("childs_device")
    data object NotOnAScreen : RefusalCode("not_on_a_screen")
    data object NeedsCode : RefusalCode("needs_code")
    data object WrongCode : RefusalCode("wrong_code")
    data object NoScreenCode : RefusalCode("no_screen_code")
    data object CodeWait : RefusalCode("code_wait")
    data object TooLateToUndo : RefusalCode("too_late_to_undo")
    data object OutOfRange : RefusalCode("out_of_range")
    data object NoEntity : RefusalCode("no_entity")
    data object WrongEntityType : RefusalCode("wrong_entity_type")
    data object EmptyEventTime : RefusalCode("empty_event_time")
    data object BadAgendaRange : RefusalCode("bad_agenda_range")
    data object BadLocalCalendar : RefusalCode("bad_local_calendar")
    data object LocalCalendarTaken : RefusalCode("local_calendar_taken")
    data object CalendarSentHere : RefusalCode("calendar_sent_here")
    data object LooksLikeCalendar : RefusalCode("looks_like_calendar")
    data object FileEmpty : RefusalCode("file_empty")
    data object FileTooLarge : RefusalCode("file_too_large")
    data object FileBadKind : RefusalCode("file_bad_kind")
    data object FileDamaged : RefusalCode("file_damaged")
    data object FileNotHeld : RefusalCode("file_not_held")
    data object FileFolder : RefusalCode("file_folder")
    data object FileMissingKey : RefusalCode("file_missing_key")
    data object FileUnreadable : RefusalCode("file_unreadable")
    data object UnknownList : RefusalCode("unknown_list")
    data object PlanChanged : RefusalCode("plan_changed")
    data object RecordChanged : RefusalCode("record_changed")
    data object DeviceRemoved : RefusalCode("device_removed")
    data object DeviceNeedsInvite : RefusalCode("device_needs_invite")
    data object UnknownField : RefusalCode("unknown_field")
    data object Unreadable : RefusalCode("unreadable")
    data object BadEventTime : RefusalCode("bad_event_time")
    data object BadRepeat : RefusalCode("bad_repeat")
    data object NoPerson : RefusalCode("no_person")
    data object StillBelongs : RefusalCode("still_belongs")
    data object PersonAlreadySet : RefusalCode("person_already_set")
    data object MergeWithItself : RefusalCode("merge_with_itself")
    data object ChoreOriginUnknown : RefusalCode("chore_origin_unknown")
    data object BadCopy : RefusalCode("bad_copy")
    data object NoRecoveryCode : RefusalCode("no_recovery_code")
    data object BadHello : RefusalCode("bad_hello")
    data object BackupFromEarlierKey : RefusalCode("backup_from_earlier_key")
    data object AskNoModel : RefusalCode("ask_no_model")
    data object AskUnreachable : RefusalCode("ask_unreachable")
    data object AskModelFailed : RefusalCode("ask_model_failed")
    data object AskModelBroken : RefusalCode("ask_model_broken")
    data object AskTooSlow : RefusalCode("ask_too_slow")
    data object AskBadQuestion : RefusalCode("ask_bad_question")
    data object AskQuestionTooLong : RefusalCode("ask_question_too_long")
    data object AskBadAddress : RefusalCode("ask_bad_address")
    data object AskNotHomeNetwork : RefusalCode("ask_not_home_network")
    data object AskNoSuchChat : RefusalCode("ask_no_such_chat")
    data object AskNothingAsked : RefusalCode("ask_nothing_asked")
    data object AskNoSuchTest : RefusalCode("ask_no_such_test")
    data object AskNoSuchProposal : RefusalCode("ask_no_such_proposal")
    data object AskProposalAlreadyHandled : RefusalCode("ask_proposal_already_handled")
    data object AskUnavailable : RefusalCode("ask_unavailable")
    data class Unknown(val raw: String) : RefusalCode(raw)
    val isNoConnection: Boolean get() = this == Offline || this == NoAnswer || this == WaitUntil

    companion object {
        // Deferred so a subclass may finish its own initialization first.
        val ALL: List<RefusalCode> by lazy { listOf(
            BadJson, NotACommand, UnknownCommand, BadArgument, BadCommandId,
            IdReused, Panicked, Offline, NoMailbox, BadAddress,
            NoAnswer, Refused, WaitUntil, NotSetUp, AlreadySetUp,
            NeedsInvite, Removed, NotAdult, NotAMember, BadInvite,
            BadWelcome, BadRecoveryCode, MembershipRejected, RecoveryKeysDontMatch, RecoveryRefused,
            RecoveryInProgress, NotRecovering, Other, MissingKey, TooManyRounds,
            Stopped, Keys, DamagedKeys, DamagedStore, Protocol,
            Storage, RowNotThere, WrongType, BadTiming, TimingLoop,
            BadReference, UnknownEntry, RulesVersionLower, SchemaTooNew, NeedsUnknownRules,
            DoorRefused, BadReading, CalendarSentByAnother, UnknownCalendar, NotYoursToSet,
            NoWriteIntent, BadNewEvent, Blank, TooLong, NotThere,
            NotA, FieldsForAnotherType, TimedFromItself, NotRepeating, RepeatsUndated,
            BadTimeZone, TooMany, UnknownQuestion, AnswerDoesntFit, BadTimeOfDay,
            ListNotEmpty, ChainTooLong, EventEnded, NotARepeatingEvent, NotForThisQuestion,
            UnknownWord, UnknownDetail, DetailsWrongKind, DetailOutOfRange, PersonCantBeDeleted,
            ChildsDevice, NotOnAScreen, NeedsCode, WrongCode, NoScreenCode,
            CodeWait, TooLateToUndo, OutOfRange, NoEntity, WrongEntityType,
            EmptyEventTime, BadAgendaRange, BadLocalCalendar, LocalCalendarTaken, CalendarSentHere,
            LooksLikeCalendar, FileEmpty, FileTooLarge, FileBadKind, FileDamaged,
            FileNotHeld, FileFolder, FileMissingKey, FileUnreadable, UnknownList,
            PlanChanged, RecordChanged, DeviceRemoved, DeviceNeedsInvite, UnknownField,
            Unreadable, BadEventTime, BadRepeat, NoPerson, StillBelongs,
            PersonAlreadySet, MergeWithItself, ChoreOriginUnknown, BadCopy, NoRecoveryCode,
            BadHello, BackupFromEarlierKey, AskNoModel, AskUnreachable, AskModelFailed,
            AskModelBroken, AskTooSlow, AskBadQuestion, AskQuestionTooLong, AskBadAddress,
            AskNotHomeNetwork, AskNoSuchChat, AskNothingAsked, AskNoSuchTest, AskNoSuchProposal,
            AskProposalAlreadyHandled, AskUnavailable,
        ) }

        private val byWire by lazy { ALL.associateBy { it.wire } }
        fun fromWire(word: String): RefusalCode = byWire[word] ?: Unknown(word)
    }
}
