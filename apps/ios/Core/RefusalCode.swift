// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
enum RefusalCode: Hashable, Sendable {
    case badJson, notACommand, unknownCommand, badArgument, badCommandId
    case idReused, panicked, offline, noMailbox, badAddress
    case noAnswer, refused, waitUntil, notSetUp, alreadySetUp
    case needsInvite, removed, notAdult, notAMember, badInvite
    case badWelcome, badRecoveryCode, membershipRejected, recoveryKeysDontMatch, recoveryRefused
    case recoveryInProgress, notRecovering, other, missingKey, tooManyRounds
    case stopped, keys, damagedKeys, damagedStore, `protocol`
    case storage, rowNotThere, wrongType, badTiming, timingLoop
    case badReference, unknownEntry, rulesVersionLower, schemaTooNew, needsUnknownRules
    case doorRefused, badReading, calendarSentByAnother, unknownCalendar, notYoursToSet
    case noWriteIntent, badNewEvent, blank, tooLong, notThere
    case notA, fieldsForAnotherType, timedFromItself, notRepeating, repeatsUndated
    case badTimeZone, tooMany, unknownQuestion, answerDoesntFit, badTimeOfDay
    case listNotEmpty, chainTooLong, eventEnded, notARepeatingEvent, notForThisQuestion
    case unknownWord, unknownDetail, detailsWrongKind, detailOutOfRange, personCantBeDeleted
    case childsDevice, notOnAScreen, needsCode, wrongCode, noScreenCode
    case codeWait, tooLateToUndo, outOfRange, noEntity, wrongEntityType
    case emptyEventTime, badAgendaRange, badLocalCalendar, localCalendarTaken, calendarSentHere
    case looksLikeCalendar, fileEmpty, fileTooLarge, fileBadKind, fileDamaged
    case fileNotHeld, fileFolder, fileMissingKey, fileUnreadable, unknownList
    case planChanged, recordChanged, deviceRemoved, deviceNeedsInvite, unknownField
    case unreadable, badEventTime, badRepeat, noPerson, stillBelongs
    case personAlreadySet, mergeWithItself, choreOriginUnknown, badCopy, noRecoveryCode
    case badHello, backupFromEarlierKey, askNoModel, askUnreachable, askModelFailed
    case askModelBroken, askTooSlow, askBadQuestion, askQuestionTooLong, askBadAddress
    case askNotHomeNetwork, askNoSuchChat, askNothingAsked, askNoSuchTest, askNoSuchProposal
    case askProposalAlreadyHandled, askUnavailable
    case unknown(String)

    private static let byWord: [String: RefusalCode] = [
        "bad_json": .badJson,
        "not_a_command": .notACommand,
        "unknown_command": .unknownCommand,
        "bad_argument": .badArgument,
        "bad_command_id": .badCommandId,
        "id_reused": .idReused,
        "panicked": .panicked,
        "offline": .offline,
        "no_mailbox": .noMailbox,
        "bad_address": .badAddress,
        "no_answer": .noAnswer,
        "refused": .refused,
        "wait_until": .waitUntil,
        "not_set_up": .notSetUp,
        "already_set_up": .alreadySetUp,
        "needs_invite": .needsInvite,
        "removed": .removed,
        "not_adult": .notAdult,
        "not_a_member": .notAMember,
        "bad_invite": .badInvite,
        "bad_welcome": .badWelcome,
        "bad_recovery_code": .badRecoveryCode,
        "membership_rejected": .membershipRejected,
        "recovery_keys_dont_match": .recoveryKeysDontMatch,
        "recovery_refused": .recoveryRefused,
        "recovery_in_progress": .recoveryInProgress,
        "not_recovering": .notRecovering,
        "other": .other,
        "missing_key": .missingKey,
        "too_many_rounds": .tooManyRounds,
        "stopped": .stopped,
        "keys": .keys,
        "damaged_keys": .damagedKeys,
        "damaged_store": .damagedStore,
        "protocol": .protocol,
        "storage": .storage,
        "row_not_there": .rowNotThere,
        "wrong_type": .wrongType,
        "bad_timing": .badTiming,
        "timing_loop": .timingLoop,
        "bad_reference": .badReference,
        "unknown_entry": .unknownEntry,
        "rules_version_lower": .rulesVersionLower,
        "schema_too_new": .schemaTooNew,
        "needs_unknown_rules": .needsUnknownRules,
        "door_refused": .doorRefused,
        "bad_reading": .badReading,
        "calendar_sent_by_another": .calendarSentByAnother,
        "unknown_calendar": .unknownCalendar,
        "not_yours_to_set": .notYoursToSet,
        "no_write_intent": .noWriteIntent,
        "bad_new_event": .badNewEvent,
        "blank": .blank,
        "too_long": .tooLong,
        "not_there": .notThere,
        "not_a": .notA,
        "fields_for_another_type": .fieldsForAnotherType,
        "timed_from_itself": .timedFromItself,
        "not_repeating": .notRepeating,
        "repeats_undated": .repeatsUndated,
        "bad_time_zone": .badTimeZone,
        "too_many": .tooMany,
        "unknown_question": .unknownQuestion,
        "answer_doesnt_fit": .answerDoesntFit,
        "bad_time_of_day": .badTimeOfDay,
        "list_not_empty": .listNotEmpty,
        "chain_too_long": .chainTooLong,
        "event_ended": .eventEnded,
        "not_a_repeating_event": .notARepeatingEvent,
        "not_for_this_question": .notForThisQuestion,
        "unknown_word": .unknownWord,
        "unknown_detail": .unknownDetail,
        "details_wrong_kind": .detailsWrongKind,
        "detail_out_of_range": .detailOutOfRange,
        "person_cant_be_deleted": .personCantBeDeleted,
        "childs_device": .childsDevice,
        "not_on_a_screen": .notOnAScreen,
        "needs_code": .needsCode,
        "wrong_code": .wrongCode,
        "no_screen_code": .noScreenCode,
        "code_wait": .codeWait,
        "too_late_to_undo": .tooLateToUndo,
        "out_of_range": .outOfRange,
        "no_entity": .noEntity,
        "wrong_entity_type": .wrongEntityType,
        "empty_event_time": .emptyEventTime,
        "bad_agenda_range": .badAgendaRange,
        "bad_local_calendar": .badLocalCalendar,
        "local_calendar_taken": .localCalendarTaken,
        "calendar_sent_here": .calendarSentHere,
        "looks_like_calendar": .looksLikeCalendar,
        "file_empty": .fileEmpty,
        "file_too_large": .fileTooLarge,
        "file_bad_kind": .fileBadKind,
        "file_damaged": .fileDamaged,
        "file_not_held": .fileNotHeld,
        "file_folder": .fileFolder,
        "file_missing_key": .fileMissingKey,
        "file_unreadable": .fileUnreadable,
        "unknown_list": .unknownList,
        "plan_changed": .planChanged,
        "record_changed": .recordChanged,
        "device_removed": .deviceRemoved,
        "device_needs_invite": .deviceNeedsInvite,
        "unknown_field": .unknownField,
        "unreadable": .unreadable,
        "bad_event_time": .badEventTime,
        "bad_repeat": .badRepeat,
        "no_person": .noPerson,
        "still_belongs": .stillBelongs,
        "person_already_set": .personAlreadySet,
        "merge_with_itself": .mergeWithItself,
        "chore_origin_unknown": .choreOriginUnknown,
        "bad_copy": .badCopy,
        "no_recovery_code": .noRecoveryCode,
        "bad_hello": .badHello,
        "backup_from_earlier_key": .backupFromEarlierKey,
        "ask_no_model": .askNoModel,
        "ask_unreachable": .askUnreachable,
        "ask_model_failed": .askModelFailed,
        "ask_model_broken": .askModelBroken,
        "ask_too_slow": .askTooSlow,
        "ask_bad_question": .askBadQuestion,
        "ask_question_too_long": .askQuestionTooLong,
        "ask_bad_address": .askBadAddress,
        "ask_not_home_network": .askNotHomeNetwork,
        "ask_no_such_chat": .askNoSuchChat,
        "ask_nothing_asked": .askNothingAsked,
        "ask_no_such_test": .askNoSuchTest,
        "ask_no_such_proposal": .askNoSuchProposal,
        "ask_proposal_already_handled": .askProposalAlreadyHandled,
        "ask_unavailable": .askUnavailable,
    ]

    init(word: String) { self = Self.byWord[word] ?? .unknown(word) }
}
