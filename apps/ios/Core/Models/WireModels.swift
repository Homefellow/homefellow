// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.

enum WireModels {
    static func shape(_ operation: CoreOperation) -> WireShape {
        switch operation {
        case .abandonRecovery: return WireShape(readNoFields, readAfterAbandon)
        case .acknowledgeService: return WireShape(readAcknowledgeService, readServiceAcknowledged)
        case .addChore: return WireShape(readAddChoreInput, readDone)
        case .addContact: return WireShape(readAddContact, readAddedContact)
        case .addEntity: return WireShape(readAddEntity, readDone)
        case .addEvent: return WireShape(readEventCreation, readEventAdded)
        case .addFile: return WireShape(readAddFileInput, readDone)
        case .addList: return WireShape(readAddListInput, readDone)
        case .addListItems: return WireShape(readListAddition, readDone)
        case .addNote: return WireShape(readAddNoteInput, readDone)
        case .addOtherName: return WireShape(readAddOtherNameInput, readDone)
        case .addPerson: return WireShape(readAddPersonInput, readAddPersonOutput)
        case .addPhotoCollection: return WireShape(readAddPhotoCollection, readAddedPhotoCollection)
        case .addPhotoPick: return WireShape(readPhotoPickForm, readAddedPhotoPick)
        case .addReward: return WireShape(readAddRewardInput, readDone)
        case .addTodo: return WireShape(readNewTodo, readAddedTodo)
        case .addUse: return WireShape(readAddUseInput, readDone)
        case .addUses: return WireShape(readAddUses, readDone)
        case .admitNear: return WireShape(readAdmitNearInput, readAdmitNearOutput)
        case .agenda: return WireShape(readAgendaRequest, readAgenda)
        case .answerQuestion: return WireShape(readAnswerQuestion, readDone)
        case .ask: return WireShape(readAskInput, readAskOutput)
        case .askChangesPolicy: return WireShape(readNoFields, readKeptPolicy)
        case .askChat: return WireShape(readAskChatInput, readAskChatOutput)
        case .askChats: return WireShape(readNoFields, readAskChatsOutput)
        case .askConfirmProposal: return WireShape(readConfirmCard, readCardSave)
        case .askDeleteChat: return WireShape(readTurnInput, readAskDeleteChatOutput)
        case .askDismissProposal: return WireShape(readCardTarget, readCardReply)
        case .askLogNote: return WireShape(readAskLogNoteInput, readAskLogNoteOutput)
        case .askModel: return WireShape(readNoFields, readChosenModel)
        case .askPause: return WireShape(readNoFields, readAskPauseOutput)
        case .askReleaseModel: return WireShape(readNoFields, readAskReleaseModelOutput)
        case .askSpeedCheck: return WireShape(readAskSpeedCheckInput, readAskSpeedCheckOutput)
        case .askSpeedCheckState: return WireShape(readNoFields, readAskSpeedCheckStateOutput)
        case .askStep: return WireShape(readAskStepInput, readAskStep)
        case .askStop: return WireShape(readTurnInput, readAnswered)
        case .askUndoProposal: return WireShape(readCardTarget, readCardUndo)
        case .askWarm: return WireShape(readAskWarmInput, readAskWarmOutput)
        case .askWarmStop: return WireShape(readNoFields, readAskWarmStopOutput)
        case .backupInfo: return WireShape(readBackupPath, readBackupInfoOutput)
        case .bringBack: return WireShape(readEntityInput, readDone)
        case .calendarWrites: return WireShape(readNoFields, readCalendarWritesOutput)
        case .calendars: return WireShape(readNoFields, readCalendarsOutput)
        case .cancelNear: return WireShape(readNoFields, readCancelNearOutput)
        case .carryOnWithoutCopy: return WireShape(readNoFields, readAfterCopy)
        case .changeChore: return WireShape(readChangeChoreInput, readDone)
        case .changeContact: return WireShape(readChangeContact, readDone)
        case .changeEntity: return WireShape(readChangeEntityInput, readDone)
        case .changeEvent: return WireShape(readChangeEvent, readDone)
        case .changeList: return WireShape(readChangeListInput, readDone)
        case .changeNote: return WireShape(readChangeNoteInput, readDone)
        case .changeOwnEvent: return WireShape(readEditEvent, readDone)
        case .changePhotoCollection: return WireShape(readChangePhotoCollection, readDone)
        case .changeReward: return WireShape(readChangeRewardInput, readDone)
        case .changeTodo: return WireShape(readChangeTodo, readDone)
        case .checkScreenCode: return WireShape(readCheckScreenCodeInput, readCheckScreenCodeOutput)
        case .choices: return WireShape(readChoicesInput, readChoices)
        case .chores: return WireShape(readChoresInput, readChoresOutput)
        case .clearTicked: return WireShape(readClearTicked, readDone)
        case .colours: return WireShape(readNoFields, readColoursOutput)
        case .contactGet: return WireShape(readContactGet, readContact)
        case .contactsExportCsv: return WireShape(readCsvExport, readCsvExported)
        case .contactsImportCsv: return WireShape(readCsvImport, readCsvImported)
        case .contactsList: return WireShape(readContactsFilter, readContacts)
        case .contactsPreviewCsv: return WireShape(readCsvImport, readCsvPreview)
        case .copyHash: return WireShape(readBackupPath, readCopyHashOutput)
        case .copyLimits: return WireShape(readNoFields, readCopyLimitsOutput)
        case .copyRead: return WireShape(readCopyReadInput, readCopyReadOutput)
        case .copyWrite: return WireShape(readCopyWriteInput, readCopyWriteOutput)
        case .deleteEntity: return WireShape(readEntityInput, readDone)
        case .detailChoices: return WireShape(readDetailChoicesInput, readChoices)
        case .detailsFor: return WireShape(readDetailsFor, readDetailFields)
        case .deviceSettings: return WireShape(readDeviceSettingsInput, readDeviceSettingsOutput)
        case .devices: return WireShape(readNoFields, readDevicesOutput)
        case .due: return WireShape(readDueInput, readDueRows)
        case .editEntity: return WireShape(readEditEntity, readDone)
        case .editListItem: return WireShape(readEditListItem, readDone)
        case .entityPage: return WireShape(readEntityPageRequest, readEntityPage)
        case .event: return WireShape(readOccurrenceInput, readEventOutput)
        case .eventTodos: return WireShape(readEventTasks, readEventTodosOutput)
        case .eventWritten: return WireShape(readEventWrittenInput, readEventWrittenOutput)
        case .events: return WireShape(readNoFields, readEventsOutput)
        case .fetchFile: return WireShape(readFileRequest, readFetchFileOutput)
        case .fetchFiles: return WireShape(readNoFields, readFetchedFiles)
        case .filePath: return WireShape(readFileRequest, readFilePathOutput)
        case .filesOwed: return WireShape(readNoFields, readFilesOwedOutput)
        case .find: return WireShape(readFindInput, readFindOutput)
        case .forgetHousehold: return WireShape(readForgetHouseholdInput, readDeviceStatus)
        case .giveReward: return WireShape(readGiveReward, readDone)
        case .goneReasons: return WireShape(readGoneReasonsInput, readGoneReasonsOutput)
        case .guidedQuestions: return WireShape(readReadQuestions, readGuidedQuestions)
        case .history: return WireShape(readHistoryInput, readHistoryOutput)
        case .homeLists: return WireShape(readNoFields, readHomeListsOutput)
        case .household: return WireShape(readNoFields, readHouseholdViewReply)
        case .hubAskPoll: return WireShape(readHubPoll, readHubAskJob, nil, true)
        case .hubAskStart: return WireShape(readHubQuestion, readHubAskJob, nil, true)
        case .hubPhotoAlbums: return WireShape(readHub, readHubPhotoAlbumsOutput)
        case .hubPhotoAsset: return WireShape(readHubAsset, readHubPhotoAssetOutput)
        case .hubPhotoFeed: return WireShape(readHubAlbum, readHubPhotoFeed)
        case .hubPhotoPeople: return WireShape(readHub, readHubPhotoPeopleReply)
        case .hubPhotoSearch: return WireShape(readHubSearch, readHubPhotoSearchReply)
        case .invite: return WireShape(readInviteInput, readInviteOutput, "invite")
        case .join: return WireShape(readJoinInput, readAfterJoin)
        case .joinNear: return WireShape(readJoinNearInput, readAfterCopy)
        case .keptHouseholds: return WireShape(readNoFields, readKeptHouseholdsOutput)
        case .label: return WireShape(readLabelInput, readLabelOutput)
        case .likelyCalendarMatches: return WireShape(readLikelyCalendarMatchesInput, readLikelyCalendarMatchesOutput)
        case .linkLocalCalendar: return WireShape(readCalendarLink, readCalendarLink)
        case .list: return WireShape(readListInput, readListOutput)
        case .lists: return WireShape(readNoFields, readListsOutput)
        case .loadBackup: return WireShape(readLoadBackupInput, readAfterBackup)
        case .loadNear: return WireShape(readBackupPath, readAfterCopy)
        case .lookup: return WireShape(readLookupInput, readLookupOutput)
        case .lookups: return WireShape(readNoFields, readLookupsOutput)
        case .makeNeeding: return WireShape(readMakeNeedingInput, readUndoReceipt)
        case .markGone: return WireShape(readMarkGoneInput, readDone)
        case .mergePeople: return WireShape(readMergePeople, readPeopleMerged)
        case .missingFiles: return WireShape(readNoFields, readMissingFilesOutput)
        case .nearAmIIn: return WireShape(readNoFields, readNearAmIInOutput)
        case .nearCheck: return WireShape(readNearCheckInput, readNearCheckOutput)
        case .nearConfirmation: return WireShape(readNearConfirmationInput, readNearConfirmationOutput)
        case .nearFiles: return WireShape(readNearFilesInput, readNearFilesOutput)
        case .nearFilesNotHeld: return WireShape(readNearFilesNotHeldInput, readNearFilesNotHeldOutput)
        case .nearHello: return WireShape(readNearHelloInput, readNearHelloOutput)
        case .nearJoined: return WireShape(readNearJoinedInput, readNearJoinedOutput)
        case .notNeeded: return WireShape(readTodoInput, readDone)
        case .notes: return WireShape(readEntityInput, readNotesOutput)
        case .notificationPlan: return WireShape(readNotificationPlanInput, readNotificationPlanOutput)
        case .notificationsScheduled: return WireShape(readNotificationsScheduledInput, readNotificationsScheduledOutput)
        case .otherNames: return WireShape(readEntityInput, readOtherNamesOutput)
        case .photoCollection: return WireShape(readReadPhotoCollection, readPhotoCollectionPage)
        case .photoCollections: return WireShape(readPhotoCollectionsFilter, readPhotoCollections)
        case .ping: return WireShape(readNoFields, readPingOutput)
        case .planAppliance: return WireShape(readPlanAppliance, readAppliancePlan)
        case .planRegistration: return WireShape(readPlanRegistration, readRegistrationPlan)
        case .recover: return WireShape(readRecoveryInput, readAfterJoin)
        case .recoveryChangeSeen: return WireShape(readNoFields, readRecoveryChangeSeenOutput)
        case .recoveryMade: return WireShape(readNoFields, readRecoveryMadeOutput)
        case .recoveryShown: return WireShape(readNoFields, readRecoveryShownOutput)
        case .recoveryWords: return WireShape(readNoFields, readRecoveryWordsOutput)
        case .remove: return WireShape(readRemoveInput, readAfterRemoval)
        case .removeChore: return WireShape(readRemoveChoreInput, readDone)
        case .removeContact: return WireShape(readRemoveContact, readDone)
        case .removeDetail: return WireShape(readRemoveDetailInput, readDone)
        case .removeEvent: return WireShape(readEventRef, readDone)
        case .removeEventFor: return WireShape(readEventWithPerson, readDone)
        case .removeList: return WireShape(readRemoveList, readDone)
        case .removeListItem: return WireShape(readRemoveListItem, readDone)
        case .removeNote: return WireShape(readRemoveNoteInput, readDone)
        case .removeOtherName: return WireShape(readRowInput, readDone)
        case .removeOwnEvent: return WireShape(readEventRef, readDone)
        case .removePhotoCollection: return WireShape(readRemovePhotoCollection, readDone)
        case .removePhotoPick: return WireShape(readRemovePhotoPick, readDone)
        case .removeReward: return WireShape(readRemoveRewardInput, readDone)
        case .removeService: return WireShape(readRemoveService, readServiceReceipt)
        case .removeTodo: return WireShape(readRemoveTodo, readDone)
        case .removeUse: return WireShape(readRowInput, readDone)
        case .reopen: return WireShape(readTodoInput, readDone)
        case .restockSupply: return WireShape(readRestockSupply, readDone)
        case .saveList: return WireShape(readSaveList, readDone)
        case .saveService: return WireShape(readSaveService, readServiceReceipt)
        case .sendFiles: return WireShape(readNoFields, readSentFiles)
        case .serviceDelivery: return WireShape(readReviewService, readServiceDelivery)
        case .setAskChangesPolicy: return WireShape(readSetAskChangesPolicyInput, readKeptPolicy)
        case .setAskModel: return WireShape(readSetAskModelInput, readChosenModel)
        case .setCalendarWhose: return WireShape(readSetCalendarWhoseInput, readUndoReceipt)
        case .setCardYear: return WireShape(readCardYearForm, readDone)
        case .setClockOffset: return WireShape(readSetClockOffsetInput, readSetClockOffsetOutput)
        case .setColour: return WireShape(readSetColourInput, readDone)
        case .setContactTags: return WireShape(readSetContactTags, readDone)
        case .setDetail: return WireShape(readSetDetailInput, readDone)
        case .setDevicePerson: return WireShape(readSetDevicePersonInput, readSetDevicePersonOutput)
        case .setDeviceSettings: return WireShape(readSetDeviceSettingsInput, readDone)
        case .setDeviceType: return WireShape(readSetDeviceTypeInput, readSetDeviceTypeOutput)
        case .setEventFor: return WireShape(readEventWithPerson, readEventFor)
        case .setEventKind: return WireShape(readSetEventKindInput, readDone)
        case .setEventNote: return WireShape(readSetEventNoteInput, readDone)
        case .setEventWhom: return WireShape(readSetEventWhomInput, readDone)
        case .setFreeDetail: return WireShape(readSetFreeDetailInput, readDone)
        case .setHousehold: return WireShape(readSetHousehold, readDone)
        case .setHouseholdApp: return WireShape(readSetHouseholdAppInput, readDone)
        case .setKeySync: return WireShape(readSetKeySyncInput, readSetKeySyncOutput)
        case .setNewEventsCalendar: return WireShape(readSetNewEventsCalendarInput, readUndoReceipt)
        case .setNodeSettings: return WireShape(readSetNodeSettingsInput, readDone)
        case .setNote: return WireShape(readSetNoteInput, readUndoReceipt)
        case .setOffline: return WireShape(readSetOfflineInput, readSetOfflineOutput)
        case .setPhoto: return WireShape(readSetPhotoInput, readDone)
        case .setPrivate: return WireShape(readSetPrivateInput, readDone)
        case .setRecovery: return WireShape(readSetRecoveryInput, readSetRecoveryOutput, "words")
        case .setRulesVersion: return WireShape(readSetRulesVersionInput, readSetRulesVersionOutput)
        case .setScreenCalendar: return WireShape(readSetScreenCalendarInput, readDone)
        case .setScreenCode: return WireShape(readSetScreenCodeInput, readDone)
        case .setShownAs: return WireShape(readSetShownAsInput, readUndoReceipt)
        case .setTiming: return WireShape(readSetTimingInput, readTimingSaved)
        case .setTitle: return WireShape(readSetTitleInput, readUndoReceipt)
        case .setTodayBoard: return WireShape(readSetTodayBoardInput, readDone)
        case .setTodoAbout: return WireShape(readSetTodoAboutInput, readDone)
        case .setVoiceSettings: return WireShape(readSetVoiceSettingsInput, readSelectedVoice)
        case .setWake: return WireShape(readSetWakeInput, readAfterWake)
        case .shownAs: return WireShape(readShownAsInput, readShownAsOutput)
        case .skip: return WireShape(readSkipTodo, readCompletedTodo)
        case .snapshot: return WireShape(readSnapshotInput, readSnapshotOutput)
        case .start: return WireShape(readStartInput, readAfterStart)
        case .status: return WireShape(readNoFields, readDeviceStatus)
        case .sync: return WireShape(readSyncInput, readSyncOutput)
        case .takeBackStar: return WireShape(readTakeBackStar, readDone)
        case .takeBackTick: return WireShape(readTakeBackTickInput, readDone)
        case .takeCalendarReading: return WireShape(readTakeCalendarReadingInput, readCalendarTaken)
        case .takeNearFile: return WireShape(readBackupPath, readTakeNearFileOutput)
        case .takeOverCalendar: return WireShape(readTakeOverCalendarInput, readUndoReceipt)
        case .testAskModel: return WireShape(readTestAskModelInput, readTestAskModelOutput)
        case .testAskModelResult: return WireShape(readTestAskModelResultInput, readModelTest)
        case .tick: return WireShape(readTickTodo, readCompletedTodo)
        case .tickChore: return WireShape(readTickChore, readDone)
        case .tickListItem: return WireShape(readTickListItem, readDone)
        case .tieAppointment: return WireShape(readTieAppointmentInput, readDone)
        case .today: return WireShape(readTodayInput, readDueRows)
        case .todayBoard: return WireShape(readTodayBoardInput, readTodayBoardOutput)
        case .todo: return WireShape(readReadTask, readTodoOutput)
        case .todos: return WireShape(readNoFields, readTodosOutput)
        case .togglePhotoVote: return WireShape(readTogglePhotoVote, readPhotoVoted)
        case .tryOpenBundle: return WireShape(readTryOpenBundleInput, readTryOpenBundleOutput)
        case .undo: return WireShape(readUndo, readUndone)
        case .undoOnScreen: return WireShape(readUndoOnScreen, readDone)
        case .unlinkLocalCalendar: return WireShape(readCalendarRef, readCalendarRef)
        case .voiceCatalog: return WireShape(readVoiceCatalogInput, readVoiceCatalogOutput)
        case .voiceKeyterms: return WireShape(readNoFields, readVoiceKeytermsOutput)
        case .voicePrepareSpoken: return WireShape(readVoicePrepareSpokenInput, readVoicePrepareSpokenOutput)
        case .voiceSettings: return WireShape(readNoFields, readSelectedVoice)
        case .watchAuth: return WireShape(readNoFields, readWatchAuthOutput)
        case .weekAround: return WireShape(readWeekAroundInput, readWeekAroundOutput)
        case .whoSet: return WireShape(readWhoSetInput, readWhoSetOutput)
        case .writeBackup: return WireShape(readBackupPath, readBackupReceipt)
        }
    }

    private static func readAcknowledgeService(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("delivery", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readActionProposal(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("domain", readProposalDomain, .Required) else { return false }
        guard row.check("op", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("is_additive", WireAtom.readFlag, .Required) else { return false }
        guard row.check("confirm_label", WireAtom.readText, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("details", readProposalField, .Legacy, true) else { return false }
        guard row.check("status", readProposalStatus, .Required) else { return false }
        guard row.check("edit_fields", readCardInput, .Legacy, true) else { return false }
        guard row.check("payload", readProposalData, .Required) else { return false }
        return true
    }

    private static func readAddChoreInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chore", readNewChore, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readAddContact(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", readNewContact, .Required) else { return false }
        return true
    }

    private static func readAddEntity(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", readNewEntity, .Required) else { return false }
        guard row.check("with", readAddedWith, .Maybe) else { return false }
        return true
    }

    private static func readAddFileInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readText, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readAddListInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readAddNoteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Required) else { return false }
        guard row.check("text", WireAtom.readText, .Required) else { return false }
        guard row.check("private", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readAddOtherNameInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readAddPersonInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readAddPersonOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("person", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Nullable) else { return false }
        return true
    }

    private static func readAddPhotoCollection(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("collection", readNewPhotoCollection, .Required) else { return false }
        return true
    }

    private static func readAddRewardInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("reward", readNewReward, .Required) else { return false }
        guard row.check("previous", WireAtom.readRevision, .Maybe) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readAddUseInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("provider", WireAtom.readRowId, .Required) else { return false }
        guard row.check("job", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readAddUses(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("provider", WireAtom.readRowId, .Required) else { return false }
        guard row.check("job", WireAtom.readText, .Required) else { return false }
        guard row.check("entities", readSubject, .Required, true) else { return false }
        return true
    }

    private static func readAddedContact(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAddedPhotoCollection(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("collection", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAddedPhotoPick(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("pick", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAddedTodo(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAddedWith(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("appliance", readApplianceReview, .Maybe) else { return false }
        guard row.check("id", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("details", readDetailMap, .Default) else { return false }
        guard row.check("looks_after", readNewUse, .Default, true) else { return false }
        guard row.check("todos", readNewTodo, .Default, true) else { return false }
        return true
    }

    private static func readAdmission(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("person", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("device_name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("device_type", readDeviceType, .Maybe) else { return false }
        guard row.check("person_later", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readAdmitNearInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("hello", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("secret", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("adult", WireAtom.readFlag, .Required) else { return false }
        guard row.check("path", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readAdmitNearOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("length", WireAtom.readPositive, .Required) else { return false }
        guard row.check("sha256", WireAtom.readDigest, .Required) else { return false }
        guard row.check("position", WireAtom.readNatural, .Required) else { return false }
        guard row.check("records", WireAtom.readNatural, .Required) else { return false }
        guard row.check("invite_sealed", WireAtom.readNonempty, .Nullable) else { return false }
        return true
    }

    private static func readAfterAbandon(_ value: Any) -> Bool {
        guard readDeviceStatus(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("abandoned_household", WireAtom.readRowId, .Required) else { return false }
        guard row.check("still_listed", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAfterBackup(_ value: Any) -> Bool {
        guard readDeviceStatus(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("position", WireAtom.readNatural, .Required) else { return false }
        guard row.check("added", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readAfterCopy(_ value: Any) -> Bool {
        guard readDeviceStatus(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("sync_stopped", readSyncStop, .Nullable) else { return false }
        guard row.check("events", readSyncNotice, .Required, true) else { return false }
        return true
    }

    private static func readAfterJoin(_ value: Any) -> Bool {
        guard readDeviceStatus(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("sync_stopped", readSetupStop, .Maybe) else { return false }
        guard row.check("events", readSyncNotice, .Optional, true) else { return false }
        return true
    }

    private static func readAfterRemoval(_ value: Any) -> Bool {
        guard readDeviceStatus(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("removed", WireAtom.readRowId, .Required) else { return false }
        guard row.check("events", readSyncNotice, .Required, true) else { return false }
        return true
    }

    private static func readAfterStart(_ value: Any) -> Bool {
        guard readDeviceStatus(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("sync_stopped", readSetupStop, .Nullable) else { return false }
        return true
    }

    private static func readAfterWake(_ value: Any) -> Bool {
        guard readDeviceStatus(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("events", readSyncNotice, .Required, true) else { return false }
        return true
    }

    private static func readAgenda(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("agenda", readAgendaDetails, .Required) else { return false }
        return true
    }

    private static func readAgendaCalendar(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        guard row.check("whose", readWhom, .Nullable) else { return false }
        guard row.check("busy_owner", readWhom, .Nullable) else { return false }
        guard row.check("busy_only", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readAgendaDetails(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("zone", WireAtom.readText, .Required) else { return false }
        guard row.check("zone_known", WireAtom.readFlag, .Required) else { return false }
        guard row.check("items", readAgendaItem, .Required, true) else { return false }
        guard row.check("cut_short", WireAtom.readFlag, .Required) else { return false }
        guard row.check("cut_short_because", readCutShort, .Required, true) else { return false }
        guard row.check("not_worked_out", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("week_starts", readWeekStart, .Required) else { return false }
        return true
    }

    private static func readAgendaItem(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("occurrence", readEventStart, .Nullable) else { return false }
        guard row.check("starts_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("ends_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("starts", readEventStart, .Required) else { return false }
        guard row.check("ends", readEventStart, .Required) else { return false }
        guard row.check("all_day", WireAtom.readFlag, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Nullable) else { return false }
        guard row.check("place", WireAtom.readText, .Nullable) else { return false }
        guard row.check("calendar", readAgendaCalendar, .Nullable) else { return false }
        guard row.check("for_whom", readWhom, .Required, true) else { return false }
        guard row.check("for_whom_from_calendar", WireAtom.readFlag, .Required) else { return false }
        guard row.check("note", WireAtom.readText, .Nullable) else { return false }
        guard row.check("kind", WireAtom.readText, .Nullable) else { return false }
        guard row.check("status", WireAtom.readText, .Nullable) else { return false }
        guard row.check("gone", WireAtom.readFlag, .Required) else { return false }
        guard row.check("made_by", WireAtom.readText, .Nullable) else { return false }
        guard row.check("repeats", WireAtom.readFlag, .Required) else { return false }
        guard row.check("moved", WireAtom.readFlag, .Required) else { return false }
        guard row.check("repeat_problem", readRepeatProblem, .Nullable) else { return false }
        guard row.check("zone_not_known", WireAtom.readText, .Nullable) else { return false }
        guard row.check("repeat_rule", readRepeatRule, .Nullable) else { return false }
        guard row.check("calendar_notes", WireAtom.readText, .Nullable) else { return false }
        guard row.check("calendar_notes_cut", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readAgendaRequest(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("from", WireAtom.readMoment, .Required) else { return false }
        guard row.check("to", WireAtom.readMoment, .Required) else { return false }
        guard row.check("include_cancelled", WireAtom.readFlag, .Default) else { return false }
        guard row.check("include_gone", WireAtom.readFlag, .Default) else { return false }
        guard row.check("for_display", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readAnimalFields(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        guard row.check("breed", WireAtom.readText, .Maybe) else { return false }
        guard row.check("born", WireAtom.readPartialDate, .Maybe) else { return false }
        return true
    }

    private static func readAnswerQuestion(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("question", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("answer", readGuidedAnswer, .Required) else { return false }
        guard row.check("place", WireAtom.readText, .Maybe) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Maybe) else { return false }
        return true
    }

    private static func readAnswered(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("line", readChatLine, .Required) else { return false }
        return true
    }

    private static func readAppSurfaces(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readSurface)
    }

    private static func readAppSwitches(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, WireAtom.readFlag)
    }

    private static func readApplianceChoices(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("last", readCareHistory, .Maybe) else { return false }
        guard row.check("filter_months", WireAtom.readUint, .Maybe) else { return false }
        guard row.check("monthly_tests", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readApplianceFields(_ value: Any) -> Bool {
        guard readProductFields(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("serial", WireAtom.readText, .Maybe) else { return false }
        guard row.check("location", WireAtom.readText, .Maybe) else { return false }
        guard row.check("installed", WireAtom.readPartialDate, .Maybe) else { return false }
        guard row.check("warranty_until", WireAtom.readDay, .Maybe) else { return false }
        return true
    }

    private static func readAppliancePlan(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("state", readCareState, .Required) else { return false }
        guard row.check("tasks", readPlannedReminder, .Required, true) else { return false }
        return true
    }

    private static func readApplianceReview(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("choices", readApplianceChoices, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        return true
    }

    private static func readApplianceTask(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "air_filter", "water_filter", "batteries", "alarm_test", "flush": return true
        default: return false
        }
    }

    private static func readApplied(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry_id", readEntryOrEmpty, .Required) else { return false }
        guard row.check("auto", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readAreaGuide(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("areas", readPanelMap, .Required) else { return false }
        guard row.check("filter_units", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("bookmark_areas", readBookmarks, .Required) else { return false }
        return true
    }

    private static func readAreaPanel(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("visible", WireAtom.readFlag, .Required) else { return false }
        guard row.check("rows", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("suggestions", readSuggestion, .Required, true) else { return false }
        return true
    }

    private static func readAskChatInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chat", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAskChatOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("lines", readChatLine, .Required, true) else { return false }
        guard row.check("waiting", WireAtom.readFlag, .Required) else { return false }
        guard row.check("working", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readAskChatsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chats", readChatSummary, .Required, true) else { return false }
        return true
    }

    private static func readAskDeleteChatOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("deleted", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAskInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("question", WireAtom.readText, .Required) else { return false }
        guard row.check("chat", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readAskLogNoteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("models_folder", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("note", readMetricMap, .Required) else { return false }
        return true
    }

    private static func readAskLogNoteOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("kept", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readAskOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chat", WireAtom.readRowId, .Required) else { return false }
        guard row.check("turn", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readAskPauseOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("paused", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readAskReleaseModelOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("released", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readAskSpeedCheckInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("models_folder", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("files", WireAtom.readText, .Maybe, true) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        return true
    }

    private static func readAskSpeedCheckOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("started", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readAskSpeedCheckStateOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("running", WireAtom.readFlag, .Required) else { return false }
        guard row.check("done", WireAtom.readNatural, .Required) else { return false }
        guard row.check("total", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readAskStage(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["doing"] as? String {
        case "loading": return readNoFields(value)
        case "reading": return readReadingStage(value)
        case "thinking": return readCountingStage(value)
        case "writing": return readCountingStage(value)
        default: return false
        }
    }

    private static func readAskStep(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["state"] as? String {
        case "working": return readAskWorking(value)
        case "done": return readAnswered(value)
        default: return false
        }
    }

    private static func readAskStepInput(_ value: Any) -> Bool {
        guard readTurnInput(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("models_folder", WireAtom.readNonempty, .Maybe) else { return false }
        return true
    }

    private static func readAskWarmInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("models_folder", WireAtom.readNonempty, .Maybe) else { return false }
        return true
    }

    private static func readAskWarmOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("warming", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readAskWarmStopOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("stopped", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readAskWorking(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("looked_up", readLookupEvidence, .Required, true) else { return false }
        guard row.check("partial", WireAtom.readText, .Required) else { return false }
        guard row.check("stage", readAskStage, .Nullable) else { return false }
        guard row.check("running", readLookupEvidence, .Required, true) else { return false }
        return true
    }

    private static func readAssignedColour(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("colour", WireAtom.readText, .Required) else { return false }
        guard row.check("picked", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readBackupCoverage(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("complete", WireAtom.readFlag, .Required) else { return false }
        guard row.check("unconfirmed", WireAtom.readNatural, .Required) else { return false }
        guard row.check("omitted", WireAtom.readNatural, .Required) else { return false }
        guard row.check("gaps", WireAtom.readGap, .Required, true) else { return false }
        guard row.check("waiting_for_copy", WireAtom.readFlag, .Required) else { return false }
        guard row.check("list_version", WireAtom.readNatural, .Required) else { return false }
        guard row.check("key_number", WireAtom.readUint, .Required) else { return false }
        guard row.check("recovery_signed", WireAtom.readFlag, .Required) else { return false }
        guard row.check("current_key", WireAtom.readFlag, .Required) else { return false }
        guard row.check("maker_belongs", WireAtom.readFlag, .Required) else { return false }
        guard row.check("refresh", WireAtom.readFlag, .Required) else { return false }
        guard row.check("photos", WireAtom.readFlag, .Required) else { return false }
        guard row.check("device_data", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readBackupInfoOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("made_by", WireAtom.readRowId, .Required) else { return false }
        guard row.check("made_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("position", WireAtom.readNatural, .Required) else { return false }
        guard row.check("maker_belongs", WireAtom.readFlag, .Required) else { return false }
        guard row.check("this_household", WireAtom.readFlag, .Required) else { return false }
        guard row.check("current_key", WireAtom.readFlag, .Legacy) else { return false }
        guard row.check("recovery_signed", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readBackupPath(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readBackupReceipt(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readText, .Required) else { return false }
        guard row.check("length", WireAtom.readPositive, .Required) else { return false }
        guard row.check("sha256", WireAtom.readDigest, .Legacy) else { return false }
        guard row.check("position", WireAtom.readNatural, .Legacy) else { return false }
        guard row.check("records", WireAtom.readNatural, .Legacy) else { return false }
        guard row.check("coverage", readBackupCoverage, .Legacy) else { return false }
        return true
    }

    private static func readBeforeEvent(_ value: Any) -> Bool {
        guard readTimingOffset(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("occurrence", readEventStart, .Maybe) else { return false }
        return true
    }

    private static func readBeforeTodo(_ value: Any) -> Bool {
        guard readTimingOffset(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readBooking(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        return true
    }

    private static func readBookmarks(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, WireAtom.readNonempty)
    }

    private static func readCalendarInfo(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        guard row.check("whose", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("account", WireAtom.readText, .Nullable) else { return false }
        guard row.check("sent_by", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("sent_here", WireAtom.readFlag, .Required) else { return false }
        guard row.check("sender_removed", WireAtom.readFlag, .Required) else { return false }
        guard row.check("shown_as", readShownAs, .Nullable) else { return false }
        guard row.check("read_from", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("read_to", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("read_at", WireAtom.readMoment, .Nullable) else { return false }
        guard row.check("key", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readCalendarLink(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("key", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readCalendarMatch(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("key", WireAtom.readText, .Required) else { return false }
        guard row.check("restore_from", WireAtom.readRowId, .Optional) else { return false }
        return true
    }

    private static func readCalendarReading(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", readReadCalendar, .Required) else { return false }
        guard row.check("from", WireAtom.readDay, .Required) else { return false }
        guard row.check("to", WireAtom.readDay, .Required) else { return false }
        guard row.check("permission", WireAtom.readFlag, .Required) else { return false }
        guard row.check("finished", WireAtom.readFlag, .Required) else { return false }
        guard row.check("from_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("to_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("part", readReadPart, .Maybe) else { return false }
        guard row.check("events", readReadEvent, .Optional, true) else { return false }
        return true
    }

    private static func readCalendarRef(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readCalendarRow(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        guard row.check("whose", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("account", WireAtom.readText, .Nullable) else { return false }
        guard row.check("sent_by", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("shown_as", readShownAs, .Nullable) else { return false }
        guard row.check("read_from", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("read_to", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("read_at", WireAtom.readMoment, .Nullable) else { return false }
        guard row.check("gone", WireAtom.readFlag, .Required) else { return false }
        guard row.check("key", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readCalendarTaken(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("new_calendar", WireAtom.readFlag, .Required) else { return false }
        guard row.check("taken", WireAtom.readFlag, .Required) else { return false }
        guard row.check("judged", WireAtom.readFlag, .Required) else { return false }
        guard row.check("entries", WireAtom.readEntryId, .Required, true) else { return false }
        guard row.check("events", readEventMatch, .Required, true) else { return false }
        guard row.check("gone", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("repeated", WireAtom.readFlag, .Required) else { return false }
        guard row.check("skips_not_judged", readSkipsNotJudged, .Required, true) else { return false }
        return true
    }

    private static func readCalendarWrite(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("calendar_key", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("link", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Nullable) else { return false }
        guard row.check("starts", readEventStart, .Nullable) else { return false }
        guard row.check("ends", readEventStart, .Nullable) else { return false }
        guard row.check("all_day", WireAtom.readFlag, .Nullable) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Nullable) else { return false }
        guard row.check("repeats", WireAtom.readText, .Nullable) else { return false }
        guard row.check("place", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readCalendarWritesOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("writes", readCalendarWrite, .Required, true) else { return false }
        return true
    }

    private static func readCalendarsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendars", readCalendarInfo, .Required, true) else { return false }
        return true
    }

    private static func readCancelNearOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("cancelled", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readCardDay(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "day": return true
        default: return false
        }
    }

    private static func readCardEmail(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "email": return true
        default: return false
        }
    }

    private static func readCardInput(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["key"] as? String {
        case "title": return readEditTitle(value)
        case "notes": return readEditNotes(value)
        case "starts": return readEditTime(value)
        case "ends": return readEditEnd(value)
        case "place": return readEditTitle(value)
        case "due": return readEditDay(value)
        case "items": return readEditItems(value)
        case "name": return readEditTitle(value)
        case "text": return readEditNotes(value)
        case "label": return readEditTitle(value)
        case "street1": return readEditTitle(value)
        case "phone": return readEditPhone(value)
        case "email": return readEditEmail(value)
        default: return false
        }
    }

    private static func readCardItems(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "items": return true
        default: return false
        }
    }

    private static func readCardLabel(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("label", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readCardPhone(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "phone": return true
        default: return false
        }
    }

    private static func readCardReply(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("proposal", readActionProposal, .Required) else { return false }
        return true
    }

    private static func readCardSave(_ value: Any) -> Bool {
        guard readCardReply(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("done", readSavedChange, .Required) else { return false }
        return true
    }

    private static func readCardTarget(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chat", WireAtom.readRowId, .Required) else { return false }
        guard row.check("message", WireAtom.readRowId, .Required) else { return false }
        guard row.check("proposal", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readCardTime(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "event_time": return true
        default: return false
        }
    }

    private static func readCardUndo(_ value: Any) -> Bool {
        guard readCardReply(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("undoes", WireAtom.readEntryId, .Required) else { return false }
        return true
    }

    private static func readCardYear(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("year", WireAtom.readText, .Required) else { return false }
        guard row.check("include", WireAtom.readFlag, .Required) else { return false }
        guard row.check("sent_on", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("received_on", WireAtom.readDay, .Nullable) else { return false }
        return true
    }

    private static func readCardYearChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("include", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("sent_on", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("received_on", WireAtom.readDay, .Maybe) else { return false }
        return true
    }

    private static func readCardYearForm(_ value: Any) -> Bool {
        guard readCardYearChange(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", WireAtom.readRowId, .Required) else { return false }
        guard row.check("year", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readCareHistory(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "this_month", "one_to_three", "three_to_six", "this_year", "last_year", "longer", "never", "unknown": return true
        default: return false
        }
    }

    private static func readCareReason(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "estimate", "unknown", "due_soon", "monthly_test": return true
        default: return false
        }
    }

    private static func readCareState(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "planned", "off", "unanswered", "no_filter", "sealed", "no_tank", "unsupported": return true
        default: return false
        }
    }

    private static func readChangeChoreInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chore", WireAtom.readRowId, .Required) else { return false }
        guard row.check("change", readChoreChange, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readChangeContact(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", WireAtom.readRowId, .Required) else { return false }
        guard row.check("change", readContactChange, .Required) else { return false }
        return true
    }

    private static func readChangeEntityInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("change", readEntityChange, .Required) else { return false }
        return true
    }

    private static func readChangeEvent(_ value: Any) -> Bool {
        guard readEventFields(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readChangeListInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("list", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readChangeMode(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "confirm_all", "auto_add": return true
        default: return false
        }
    }

    private static func readChangeNoteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("note", WireAtom.readRowId, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("text", WireAtom.readText, .Maybe) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Maybe) else { return false }
        guard row.check("private", WireAtom.readFlag, .Maybe) else { return false }
        return true
    }

    private static func readChangePhotoCollection(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("collection", WireAtom.readRowId, .Required) else { return false }
        guard row.check("change", readPhotoCollectionChange, .Required) else { return false }
        return true
    }

    private static func readChangePolicy(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("mode", readChangeMode, .Default) else { return false }
        guard row.check("domain_overrides", readModeMap, .Default) else { return false }
        return true
    }

    private static func readChangeRewardInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("reward", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readChangeTodo(_ value: Any) -> Bool {
        guard readTodoInput(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("change", readTodoChange, .Required) else { return false }
        return true
    }

    private static func readChatAbout(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readText, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readChatLine(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("speaker", readSpeaker, .Required) else { return false }
        guard row.check("text", WireAtom.readText, .Required) else { return false }
        guard row.check("at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("looked_up", readLookupEvidence, .Required, true) else { return false }
        guard row.check("proposals", readActionProposal, .Optional, true) else { return false }
        guard row.check("ending", readEnding, .Nullable) else { return false }
        guard row.check("timings", WireAtom.readText, .Optional) else { return false }
        return true
    }

    private static func readChatSummary(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("started_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("last_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("about", readChatAbout, .Required, true) else { return false }
        guard row.check("days", WireAtom.readFlag, .Required) else { return false }
        guard row.check("questions", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readCheckScreenCodeInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("code", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readCheckScreenCodeOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("right", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readChildChores(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("child", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("picture", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Required) else { return false }
        guard row.check("chores", readChoreToday, .Required, true) else { return false }
        guard row.check("left", WireAtom.readNatural, .Required) else { return false }
        guard row.check("goal", readRewardGoal, .Nullable) else { return false }
        return true
    }

    private static func readChoice(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readChoices(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("choices", readChoice, .Required, true) else { return false }
        return true
    }

    private static func readChoicesInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("table", WireAtom.readText, .Required) else { return false }
        guard row.check("column", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readChore(_ value: Any) -> Bool {
        guard readChoreDetail(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("for_whom", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readChoreChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("days", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("for_whom", WireAtom.readRowId, .Maybe, true) else { return false }
        return true
    }

    private static func readChoreDetail(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("icon", WireAtom.readText, .Required) else { return false }
        guard row.check("days", WireAtom.readInteger, .Required) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Required) else { return false }
        return true
    }

    private static func readChoreTick(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        guard row.check("at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("screen", WireAtom.readText, .Nullable) else { return false }
        guard row.check("device", WireAtom.readText, .Nullable) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Required) else { return false }
        return true
    }

    private static func readChoreToday(_ value: Any) -> Bool {
        guard readChoreDetail(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("chore", WireAtom.readRowId, .Required) else { return false }
        guard row.check("done", readChoreTick, .Nullable) else { return false }
        return true
    }

    private static func readChoresDay(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("on", WireAtom.readDay, .Required) else { return false }
        guard row.check("children", readChildChores, .Required, true) else { return false }
        guard row.check("family", readRewardGoal, .Nullable) else { return false }
        guard row.check("chores", readChore, .Required, true) else { return false }
        return true
    }

    private static func readChoresInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("on", WireAtom.readDay, .Required) else { return false }
        return true
    }

    private static func readChoresOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chores", readChoresDay, .Required) else { return false }
        return true
    }

    private static func readChosenModel(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("model", readModelSetting, .Nullable) else { return false }
        return true
    }

    private static func readClearTicked(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("list", WireAtom.readRowId, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readColourMap(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readAssignedColour)
    }

    private static func readColoursOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("colours", readColourMap, .Required) else { return false }
        guard row.check("choices", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readCompatibleTiming(_ value: Any) -> Bool {
        return (value as? [String: Any])?["way"] != nil ? readTiming(value) : readRawTiming(value)
    }

    private static func readCompletedTodo(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("next", readDueTodo, .Required) else { return false }
        guard row.check("tick", WireAtom.readRowId, .Optional) else { return false }
        return true
    }

    private static func readConfirmCard(_ value: Any) -> Bool {
        guard readCardTarget(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("payload", readReviewedEdits, .Maybe) else { return false }
        return true
    }

    private static func readConsoleTask(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("note", WireAtom.readText, .Nullable) else { return false }
        guard row.check("status", WireAtom.readText, .Nullable) else { return false }
        guard row.check("private", WireAtom.readFlag, .Required) else { return false }
        guard row.check("done", WireAtom.readFlag, .Required) else { return false }
        guard row.check("timing", readRawTiming, .Required) else { return false }
        guard row.check("ticks", readTodoTick, .Required, true) else { return false }
        return true
    }

    private static func readContact(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", readContactDetails, .Required) else { return false }
        return true
    }

    private static func readContactChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("label", WireAtom.readText, .Maybe) else { return false }
        guard row.check("greeting", WireAtom.readText, .Maybe) else { return false }
        guard row.check("members", WireAtom.readText, .Maybe) else { return false }
        guard row.check("person", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("street1", WireAtom.readText, .Maybe) else { return false }
        guard row.check("street2", WireAtom.readText, .Maybe) else { return false }
        guard row.check("city", WireAtom.readText, .Maybe) else { return false }
        guard row.check("region", WireAtom.readText, .Maybe) else { return false }
        guard row.check("postal_code", WireAtom.readText, .Maybe) else { return false }
        guard row.check("country", WireAtom.readText, .Maybe) else { return false }
        guard row.check("phone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("email", WireAtom.readText, .Maybe) else { return false }
        guard row.check("notes", WireAtom.readText, .Maybe) else { return false }
        guard row.check("verified_on", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("review", readContactReview, .Optional) else { return false }
        return true
    }

    private static func readContactDetails(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        guard row.check("greeting", WireAtom.readText, .Nullable) else { return false }
        guard row.check("members", WireAtom.readText, .Nullable) else { return false }
        guard row.check("person", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("street1", WireAtom.readText, .Nullable) else { return false }
        guard row.check("street2", WireAtom.readText, .Nullable) else { return false }
        guard row.check("city", WireAtom.readText, .Nullable) else { return false }
        guard row.check("region", WireAtom.readText, .Nullable) else { return false }
        guard row.check("postal_code", WireAtom.readText, .Nullable) else { return false }
        guard row.check("country", WireAtom.readText, .Nullable) else { return false }
        guard row.check("phone", WireAtom.readText, .Nullable) else { return false }
        guard row.check("email", WireAtom.readText, .Nullable) else { return false }
        guard row.check("notes", WireAtom.readText, .Nullable) else { return false }
        guard row.check("verified_on", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("tags", WireAtom.readText, .Required, true) else { return false }
        guard row.check("missing_address", WireAtom.readText, .Required, true) else { return false }
        guard row.check("card_year", readCardYear, .Nullable) else { return false }
        guard row.check("card_years", readCardYear, .Required, true) else { return false }
        return true
    }

    private static func readContactGet(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readContactReview(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("before", readNewContact, .Required) else { return false }
        guard row.check("tags", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readContacts(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("contacts", readContactDetails, .Required, true) else { return false }
        return true
    }

    private static func readContactsFilter(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("query", WireAtom.readText, .Maybe) else { return false }
        guard row.check("tag", WireAtom.readText, .Maybe) else { return false }
        guard row.check("year", WireAtom.readText, .Maybe) else { return false }
        guard row.check("missing_address_only", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("include_card_year", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readCopyHashOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("length", WireAtom.readNatural, .Required) else { return false }
        guard row.check("sha256", WireAtom.readDigest, .Required) else { return false }
        return true
    }

    private static func readCopyLimitsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("copy_bytes", WireAtom.readNatural, .Required) else { return false }
        guard row.check("file_bytes", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readCopyReadInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("offset", WireAtom.readNatural, .Required) else { return false }
        guard row.check("max", WireAtom.readPositive, .Default) else { return false }
        return true
    }

    private static func readCopyReadOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("bytes", WireAtom.readText, .Required) else { return false }
        guard row.check("next", WireAtom.readNatural, .Required) else { return false }
        guard row.check("size", WireAtom.readNatural, .Required) else { return false }
        guard row.check("done", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readCopyState(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "gap", "waiting", "filled": return true
        default: return false
        }
    }

    private static func readCopyWriteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("offset", WireAtom.readNatural, .Required) else { return false }
        guard row.check("bytes", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readCopyWriteOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("size", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readCountingStage(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("tokens", WireAtom.readUint, .Required) else { return false }
        return true
    }

    private static func readCreateList(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("private", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readCsvColumn(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("column", WireAtom.readNatural, .Required) else { return false }
        guard row.check("header", WireAtom.readText, .Required) else { return false }
        guard row.check("field", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readCsvCounts(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("new", WireAtom.readNatural, .Required) else { return false }
        guard row.check("update", WireAtom.readNatural, .Required) else { return false }
        guard row.check("unchanged", WireAtom.readNatural, .Required) else { return false }
        guard row.check("previously_removed", WireAtom.readNatural, .Required) else { return false }
        guard row.check("invalid", WireAtom.readNatural, .Required) else { return false }
        guard row.check("missing_address", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readCsvExport(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("format", readExportFormat, .Default) else { return false }
        guard row.check("tag", WireAtom.readText, .Maybe) else { return false }
        guard row.check("year", WireAtom.readText, .Maybe) else { return false }
        guard row.check("only_complete", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readCsvExported(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("csv", WireAtom.readText, .Required) else { return false }
        guard row.check("format", readExportFormat, .Required) else { return false }
        guard row.check("rows", WireAtom.readNatural, .Required) else { return false }
        guard row.check("left_out", WireAtom.readNatural, .Required) else { return false }
        guard row.check("missing_address", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readCsvImport(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.alternatives(["mapping", "mapping_override"], reset: true) else { return false }
        guard row.check("csv", WireAtom.readText, .Required) else { return false }
        guard row.check("mapping", readCsvMapping, .Maybe) else { return false }
        guard row.check("mapping_override", readCsvMapping, .Maybe) else { return false }
        guard row.check("default_tag", WireAtom.readText, .Maybe) else { return false }
        guard row.check("year", WireAtom.readText, .Maybe) else { return false }
        guard row.check("restore_removed", WireAtom.readFlag, .Default) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Optional) else { return false }
        return true
    }

    private static func readCsvImported(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entries", WireAtom.readEntryId, .Required, true) else { return false }
        guard row.check("added", WireAtom.readNatural, .Required) else { return false }
        guard row.check("updated", WireAtom.readNatural, .Required) else { return false }
        guard row.check("unchanged", WireAtom.readNatural, .Required) else { return false }
        guard row.check("restored", WireAtom.readNatural, .Required) else { return false }
        guard row.check("previously_removed", WireAtom.readNatural, .Required) else { return false }
        guard row.check("invalid", WireAtom.readNatural, .Required) else { return false }
        guard row.check("repeated", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readCsvMapping(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readHeaderChoice)
    }

    private static func readCsvPreview(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("preview", readPreviewDetails, .Required) else { return false }
        return true
    }

    private static func readCsvRow(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("row", WireAtom.readNatural, .Required) else { return false }
        guard row.check("status", readRowStatus, .Required) else { return false }
        guard row.check("id", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("label", WireAtom.readText, .Nullable) else { return false }
        guard row.check("fields", readTextMap, .Required) else { return false }
        guard row.check("tags", WireAtom.readText, .Required, true) else { return false }
        guard row.check("changes", WireAtom.readText, .Required, true) else { return false }
        guard row.check("missing_address", WireAtom.readText, .Required, true) else { return false }
        guard row.check("problems", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readCustomEdit(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("previous_name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("value", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readCutShort(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "too_many_items", "too_much_work": return true
        default: return false
        }
    }

    private static func readDetailChoicesInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readDetailField(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        guard row.check("value_type", WireAtom.readText, .Required) else { return false }
        guard row.check("choices", readChoice, .Required, true) else { return false }
        guard row.check("value_kind", readValueKind, .Required) else { return false }
        return true
    }

    private static func readDetailFields(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("details", readDetailField, .Required, true) else { return false }
        return true
    }

    private static func readDetailMap(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readStoredValue)
    }

    private static func readDetailsFor(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("type", readEntityType, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readDeviceRow(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("this_device", WireAtom.readFlag, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("person", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("adult", WireAtom.readFlag, .Required) else { return false }
        guard row.check("device_type", readDeviceType, .Required) else { return false }
        guard row.check("shared", WireAtom.readFlag, .Required) else { return false }
        guard row.check("family_screen", WireAtom.readFlag, .Required) else { return false }
        guard row.check("node", WireAtom.readFlag, .Required) else { return false }
        guard row.check("node_writes", readNodeWrites, .Required) else { return false }
        guard row.check("joined_at", WireAtom.readNatural, .Required) else { return false }
        guard row.check("removed_at", WireAtom.readNatural, .Nullable) else { return false }
        guard row.check("last_entry_at", WireAtom.readMoment, .Nullable) else { return false }
        return true
    }

    private static func readDeviceSettings(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("shared", WireAtom.readFlag, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("family_screen", WireAtom.readFlag, .Required) else { return false }
        guard row.check("chores", WireAtom.readFlag, .Required) else { return false }
        guard row.check("lists", WireAtom.readFlag, .Required) else { return false }
        guard row.check("todos", WireAtom.readFlag, .Required) else { return false }
        guard row.check("rests_after", WireAtom.readInteger, .Required) else { return false }
        guard row.check("night_from", WireAtom.readInteger, .Required) else { return false }
        guard row.check("night_to", WireAtom.readInteger, .Required) else { return false }
        guard row.check("code_set", WireAtom.readFlag, .Required) else { return false }
        guard row.check("events_edit", readScreenEditing, .Required) else { return false }
        guard row.check("node", WireAtom.readFlag, .Required) else { return false }
        guard row.check("node_writes", readNodeWrites, .Required) else { return false }
        guard row.check("calendars", readScreenCalendar, .Required, true) else { return false }
        guard row.check("device_type", readDeviceType, .Optional) else { return false }
        guard row.check("hub_device", WireAtom.readRowId, .Optional) else { return false }
        guard row.check("hub_devices", WireAtom.readRowId, .Optional, true) else { return false }
        return true
    }

    private static func readDeviceSettingsChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("shared", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("family_screen", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("chores", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("lists", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("todos", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("rests_after", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("night_from", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("night_to", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("events_edit", readScreenEditing, .Maybe) else { return false }
        return true
    }

    private static func readDeviceSettingsInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readDeviceSettingsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("settings", readDeviceSettings, .Required) else { return false }
        return true
    }

    private static func readDeviceStatus(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("state", readMembershipState, .Required) else { return false }
        guard row.check("role", readMembershipRole, .Required) else { return false }
        guard row.check("access_revision", WireAtom.readRevision, .Nullable) else { return false }
        guard row.check("household", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("person", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("adult", WireAtom.readFlag, .Nullable) else { return false }
        guard row.check("belongs", WireAtom.readFlag, .Required) else { return false }
        guard row.check("family_screen", WireAtom.readFlag, .Required) else { return false }
        guard row.check("person_needed", WireAtom.readFlag, .Required) else { return false }
        guard row.check("recovering", WireAtom.readFlag, .Required) else { return false }
        guard row.check("process", WireAtom.readNatural, .Required) else { return false }
        guard row.check("has_recovery_code", WireAtom.readFlag, .Required) else { return false }
        guard row.check("recovery_waiting", WireAtom.readFlag, .Required) else { return false }
        guard row.check("recovery_key_follows", WireAtom.readFlag, .Nullable) else { return false }
        guard row.check("recovery_words_changed", WireAtom.readFlag, .Required) else { return false }
        guard row.check("recovery_words_change", readRecoveryChange, .Nullable) else { return false }
        guard row.check("recovery_key_pending", WireAtom.readFlag, .Required) else { return false }
        guard row.check("waiting_for_copy", WireAtom.readFlag, .Required) else { return false }
        guard row.check("copy_state", readCopyState, .Required) else { return false }
        guard row.check("waiting_since", WireAtom.readMoment, .Nullable) else { return false }
        guard row.check("gap_before", WireAtom.readMoment, .Nullable) else { return false }
        guard row.check("copies_refused", WireAtom.readNatural, .Required) else { return false }
        guard row.check("files_owed", WireAtom.readNatural, .Required) else { return false }
        guard row.check("copy_too_large", WireAtom.readFlag, .Required) else { return false }
        guard row.check("backup_wanted", WireAtom.readFlag, .Required) else { return false }
        guard row.check("holding_back", readMissingReceipt, .Required, true) else { return false }
        guard row.check("wake_address", WireAtom.readText, .Nullable) else { return false }
        guard row.check("wake_held", WireAtom.readText, .Nullable) else { return false }
        guard row.check("list_version", WireAtom.readNatural, .Nullable) else { return false }
        guard row.check("key_number", WireAtom.readUint, .Nullable) else { return false }
        guard row.check("keys_held", WireAtom.readUint, .Required, true) else { return false }
        guard row.check("unsent", WireAtom.readNatural, .Required) else { return false }
        guard row.check("held", WireAtom.readNatural, .Required) else { return false }
        guard row.check("mailbox", WireAtom.readText, .Nullable) else { return false }
        guard row.check("offline", WireAtom.readFlag, .Required) else { return false }
        guard row.check("clock_offset_seconds", WireAtom.readInteger, .Required) else { return false }
        guard row.check("rules_version", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readDeviceType(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "phone", "tablet", "computer", "frame", "unknown": return true
        default: return false
        }
    }

    private static func readDevicesOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("devices", readDeviceRow, .Required, true) else { return false }
        return true
    }

    private static func readDone(_ value: Any) -> Bool {
        guard readUndoReceipt(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("id", readRowOrHome, .Required) else { return false }
        return true
    }

    private static func readDueInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        return true
    }

    private static func readDueRows(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todos", readDueTodo, .Required, true) else { return false }
        return true
    }

    private static func readDueTodo(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("who", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("due", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("target", WireAtom.readFlag, .Required) else { return false }
        guard row.check("week_of", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("shows_from", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("showing", WireAtom.readFlag, .Required) else { return false }
        guard row.check("overdue", WireAtom.readFlag, .Required) else { return false }
        guard row.check("done", WireAtom.readFlag, .Required) else { return false }
        guard row.check("repeats", WireAtom.readFlag, .Required) else { return false }
        guard row.check("last_done", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("repeats_every", WireAtom.readLength, .Nullable) else { return false }
        guard row.check("open", WireAtom.readFlag, .Required) else { return false }
        guard row.check("stopped", readTaskStop, .Nullable) else { return false }
        guard row.check("about", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("about_gone", WireAtom.readFlag, .Required) else { return false }
        guard row.check("private", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readDumpRows(_ value: Any) -> Bool {
        return WireAtom.readArray(value, WireAtom.readText)
    }

    private static func readEditDay(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readCardDay, .Required) else { return false }
        return true
    }

    private static func readEditEmail(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readCardEmail, .Required) else { return false }
        return true
    }

    private static func readEditEnd(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readCardTime, .Required) else { return false }
        guard row.check("last_day", WireAtom.readDay, .Optional) else { return false }
        return true
    }

    private static func readEditEntity(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("edit", readPageEdit, .Required) else { return false }
        return true
    }

    private static func readEditEvent(_ value: Any) -> Bool {
        guard readEventRef(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("change", readOwnEventChange, .Required) else { return false }
        guard row.check("for", WireAtom.readRowId, .Maybe, true) else { return false }
        return true
    }

    private static func readEditItems(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readCardItems, .Required) else { return false }
        return true
    }

    private static func readEditListItem(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("item", WireAtom.readRowId, .Required) else { return false }
        guard row.check("text", WireAtom.readText, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readEditNotes(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readMultipleLines, .Required) else { return false }
        return true
    }

    private static func readEditPhone(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readCardPhone, .Required) else { return false }
        return true
    }

    private static func readEditTime(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readCardTime, .Required) else { return false }
        return true
    }

    private static func readEditTitle(_ value: Any) -> Bool {
        guard readCardLabel(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", readSingleLine, .Required) else { return false }
        return true
    }

    private static func readEditableValues(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("notes", WireAtom.readText, .Maybe) else { return false }
        guard row.check("starts", WireAtom.readText, .Maybe) else { return false }
        guard row.check("ends", WireAtom.readText, .Maybe) else { return false }
        guard row.check("place", WireAtom.readText, .Maybe) else { return false }
        guard row.check("due", WireAtom.readText, .Maybe) else { return false }
        guard row.check("items", WireAtom.readText, .Maybe, true) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("text", WireAtom.readText, .Maybe) else { return false }
        guard row.check("label", WireAtom.readText, .Maybe) else { return false }
        guard row.check("street1", WireAtom.readText, .Maybe) else { return false }
        guard row.check("phone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("email", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readEmptyText(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "": return true
        default: return false
        }
    }

    private static func readEnding(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "answered", "stopped", "gave_up", "cut_off", "timed_out": return true
        default: return false
        }
    }

    private static func readEntityChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("picture", WireAtom.readText, .Maybe) else { return false }
        guard row.check("fields", readKindFields, .Maybe) else { return false }
        return true
    }

    private static func readEntityInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readEntityPage(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("page", readPageView, .Required) else { return false }
        return true
    }

    private static func readEntityPageRequest(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        return true
    }

    private static func readEntitySummary(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("picture", WireAtom.readText, .Nullable) else { return false }
        guard row.check("kind", WireAtom.readText, .Nullable) else { return false }
        guard row.check("kind_label", WireAtom.readText, .Nullable) else { return false }
        guard row.check("entity_type", readEntityType, .Required) else { return false }
        guard row.check("lives_here", WireAtom.readFlag, .Nullable) else { return false }
        guard row.check("breed", WireAtom.readText, .Nullable) else { return false }
        guard row.check("year", WireAtom.readInteger, .Nullable) else { return false }
        guard row.check("make", WireAtom.readText, .Nullable) else { return false }
        guard row.check("model", WireAtom.readText, .Nullable) else { return false }
        guard row.check("location", WireAtom.readText, .Nullable) else { return false }
        guard row.check("jobs", readJob, .Required, true) else { return false }
        guard row.check("provider_focus", readChoice, .Optional) else { return false }
        guard row.check("left", readLeft, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readEntityType(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "person", "animal", "vehicle", "appliance", "provider": return true
        default: return false
        }
    }

    private static func readEntryOrEmpty(_ value: Any) -> Bool {
        return WireAtom.readEntryId(value) || readEmptyText(value)
    }

    private static func readEventAdded(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        guard row.check("repeated", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("write", readCalendarWrite, .Nullable) else { return false }
        return true
    }

    private static func readEventChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("original_start", readEventStart, .Required) else { return false }
        guard row.check("what", readEventChangeKind, .Nullable) else { return false }
        guard row.check("starts", readEventStart, .Nullable) else { return false }
        guard row.check("ends", readEventStart, .Nullable) else { return false }
        guard row.check("title", WireAtom.readText, .Nullable) else { return false }
        guard row.check("place", WireAtom.readText, .Nullable) else { return false }
        guard row.check("calendar_notes", WireAtom.readText, .Nullable) else { return false }
        guard row.check("calendar_notes_cut", WireAtom.readFlag, .Nullable) else { return false }
        guard row.check("gone", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readEventChangeKind(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "skipped", "moved", "changed": return true
        default: return false
        }
    }

    private static func readEventCreation(_ value: Any) -> Bool {
        guard readEventFields(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("for", WireAtom.readRowId, .Maybe, true) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        guard row.check("note", WireAtom.readText, .Maybe) else { return false }
        guard row.check("booking", readBooking, .Optional) else { return false }
        return true
    }

    private static func readEventFields(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("starts", readEventStart, .Required) else { return false }
        guard row.check("ends", readEventStart, .Required) else { return false }
        guard row.check("all_day", WireAtom.readFlag, .Default) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("repeats", WireAtom.readText, .Maybe) else { return false }
        guard row.check("place", WireAtom.readText, .Maybe) else { return false }
        guard row.check("code", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readEventFor(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("event_for", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readEventMatch(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("source_id", WireAtom.readText, .Required) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("by", readMatchedBy, .Required) else { return false }
        guard row.check("unknown_link", WireAtom.readFlag, .Required) else { return false }
        guard row.check("foreign_link", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readEventOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", readEventView, .Nullable) else { return false }
        return true
    }

    private static func readEventRef(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("code", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readEventRow(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Nullable) else { return false }
        guard row.check("kind", WireAtom.readText, .Nullable) else { return false }
        guard row.check("starts", readEventStart, .Nullable) else { return false }
        guard row.check("ends", readEventStart, .Nullable) else { return false }
        guard row.check("all_day", WireAtom.readFlag, .Nullable) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Nullable) else { return false }
        guard row.check("repeats", WireAtom.readText, .Nullable) else { return false }
        guard row.check("place", WireAtom.readText, .Nullable) else { return false }
        guard row.check("note", WireAtom.readText, .Nullable) else { return false }
        guard row.check("calendar_notes", WireAtom.readText, .Nullable) else { return false }
        guard row.check("calendar_notes_cut", WireAtom.readFlag, .Nullable) else { return false }
        guard row.check("status", WireAtom.readText, .Nullable) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("made_by", WireAtom.readText, .Nullable) else { return false }
        guard row.check("changed_at", WireAtom.readMoment, .Nullable) else { return false }
        guard row.check("gone", WireAtom.readFlag, .Required) else { return false }
        guard row.check("for", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("changes", readEventChange, .Required, true) else { return false }
        guard row.check("sources", readEventSource, .Required, true) else { return false }
        guard row.check("write", readWriteIntent, .Optional) else { return false }
        return true
    }

    private static func readEventSource(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("source_id", WireAtom.readText, .Required) else { return false }
        guard row.check("gone", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readEventStart(_ value: Any) -> Bool {
        return WireAtom.readDay(value) || WireAtom.readWall(value)
    }

    private static func readEventTasks(_ value: Any) -> Bool {
        guard readOccurrenceInput(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        return true
    }

    private static func readEventTime(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("starts", readEventStart, .Required) else { return false }
        guard row.check("ends", readEventStart, .Required) else { return false }
        guard row.check("all_day", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("repeats", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readEventTodo(_ value: Any) -> Bool {
        guard readDueTodo(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("tie", readTie, .Required) else { return false }
        guard row.check("days_before", WireAtom.readInteger, .Nullable) else { return false }
        guard row.check("occurrence", readEventStart, .Nullable) else { return false }
        return true
    }

    private static func readEventTodosOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todos", readEventTodo, .Required, true) else { return false }
        return true
    }

    private static func readEventView(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("own_repeat", WireAtom.readText, .Nullable) else { return false }
        guard row.check("item", readAgendaItem, .Required) else { return false }
        guard row.check("skipped", WireAtom.readFlag, .Required) else { return false }
        guard row.check("own", WireAtom.readFlag, .Required) else { return false }
        guard row.check("can_change", WireAtom.readFlag, .Required) else { return false }
        guard row.check("added_by", readWhom, .Nullable) else { return false }
        guard row.check("added_at", WireAtom.readMoment, .Nullable) else { return false }
        guard row.check("calendar_key", WireAtom.readText, .Nullable) else { return false }
        guard row.check("source_id", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readEventWithPerson(_ value: Any) -> Bool {
        guard readEventRef(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readEventWrittenInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("source_id", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readEventWrittenOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("source_id", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("state", readWritten, .Required) else { return false }
        return true
    }

    private static func readEventsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("events", readEventRow, .Required, true) else { return false }
        guard row.check("calendars", readCalendarRow, .Required, true) else { return false }
        return true
    }

    private static func readExportFormat(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "generic", "shutterfly", "minted", "avery": return true
        default: return false
        }
    }

    private static func readFace(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("picture", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        guard row.check("entity_type", readVisibleType, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Nullable) else { return false }
        guard row.check("kind_label", WireAtom.readText, .Nullable) else { return false }
        guard row.check("lives_here", WireAtom.readFlag, .Nullable) else { return false }
        return true
    }

    private static func readFaceLists(_ value: Any) -> Bool {
        guard readGroups(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("people", readPersonOrAnimal, .Required, true) else { return false }
        guard row.check("animals", readPersonOrAnimal, .Required, true) else { return false }
        guard row.check("vehicles", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("appliances", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("providers", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("gone", WireAtom.readEmptyList, .Required) else { return false }
        return true
    }

    private static func readFacePage(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entity_type", readVisibleType, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("picture", WireAtom.readText, .Nullable) else { return false }
        guard row.check("left", WireAtom.readNullValue, .Nullable) else { return false }
        guard row.check("columns", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("typed", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("typed_unfilled", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("free", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("other_names", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("providers", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("looks_after", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("notes", readScreenNote, .Required, true) else { return false }
        guard row.check("supplies", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("todos", WireAtom.readEmptyList, .Required) else { return false }
        guard row.check("events", WireAtom.readEmptyList, .Required) else { return false }
        return true
    }

    private static func readFetchFileOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("file", WireAtom.readRowId, .Required) else { return false }
        guard row.check("path", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readFetchedFiles(_ value: Any) -> Bool {
        guard readFileProgress(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("fetched", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readFileIssue(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("file", WireAtom.readRowId, .Required) else { return false }
        guard row.check("error", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("message", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readFilePathOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("file", WireAtom.readRowId, .Required) else { return false }
        guard row.check("path", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readFileProgress(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("waiting", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("failed", readFileIssue, .Required, true) else { return false }
        return true
    }

    private static func readFileRequest(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("file", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readFilesOwedOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("files", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readFindInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("query", WireAtom.readText, .Required) else { return false }
        guard row.check("limit", WireAtom.readPositive, .Default) else { return false }
        return true
    }

    private static func readFindOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("found", readFound, .Required, true) else { return false }
        return true
    }

    private static func readForgetHouseholdInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("asked", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readFound(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("matched", WireAtom.readText, .Required) else { return false }
        guard row.check("entity_type", readEntityType, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Nullable) else { return false }
        guard row.check("gone", WireAtom.readFlag, .Required) else { return false }
        guard row.check("score", WireAtom.readUint, .Required) else { return false }
        return true
    }

    private static func readFreeDetail(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        guard row.check("requires_unlock", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("value", readStoredValue, .Nullable) else { return false }
        return true
    }

    private static func readFrequency(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "daily", "weekly", "monthly", "yearly": return true
        default: return false
        }
    }

    private static func readGiveReward(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("reward", WireAtom.readRowId, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("code", WireAtom.readText, .Maybe) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readGoneReasonsInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("type", readEntityType, .Required) else { return false }
        return true
    }

    private static func readGoneReasonsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("choices", readVariantOption, .Required, true) else { return false }
        return true
    }

    private static func readGroupView(_ value: Any) -> Bool {
        return readPersonalLists(value) || readScreenLists(value)
    }

    private static func readGroups(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("people_list", readListState, .Required) else { return false }
        guard row.check("animals_list", readListState, .Required) else { return false }
        guard row.check("vehicles_list", readListState, .Required) else { return false }
        return true
    }

    private static func readGuidedAnswer(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["answer"] as? String {
        case "none": return readNoFields(value)
        case "complete_list": return readNoFields(value)
        case "skip": return readNoFields(value)
        case "names": return readSuppliedNames(value)
        case "provider": return readSuppliedProvider(value)
        default: return false
        }
    }

    private static func readGuidedNo(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "none", "complete_list", "dismiss": return true
        default: return false
        }
    }

    private static func readGuidedQuestions(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("questions", readToAsk, .Required, true) else { return false }
        return true
    }

    private static func readHeaderChoice(_ value: Any) -> Bool {
        return WireAtom.readText(value) || WireAtom.readNullValue(value)
    }

    private static func readHistoryInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("table", WireAtom.readText, .Maybe) else { return false }
        guard row.check("row", readRowOrHome, .Required) else { return false }
        guard row.check("column", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readHistoryOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("history", readHistoryRow, .Required, true) else { return false }
        return true
    }

    private static func readHistoryRow(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("value", readStoredValue, .Nullable) else { return false }
        guard row.check("standing", readStanding, .Required) else { return false }
        return true
    }

    private static func readHomeListsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("lists", readGroupView, .Required) else { return false }
        return true
    }

    private static func readHouseholdChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("address", WireAtom.readText, .Maybe) else { return false }
        guard row.check("people_list", WireAtom.readText, .Maybe) else { return false }
        guard row.check("animals_list", WireAtom.readText, .Maybe) else { return false }
        guard row.check("vehicles_list", WireAtom.readText, .Maybe) else { return false }
        guard row.check("new_events_calendar", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("week_starts", readWeekStart, .Maybe) else { return false }
        guard row.check("weather_place", WireAtom.readText, .Maybe) else { return false }
        guard row.check("weather_lat", WireAtom.readText, .Maybe) else { return false }
        guard row.check("weather_lon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("weather_unit", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readHouseholdKey(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "household": return true
        default: return false
        }
    }

    private static func readHouseholdSupply(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("detail", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        guard row.check("location_detail", WireAtom.readText, .Nullable) else { return false }
        guard row.check("work", WireAtom.readText, .Nullable) else { return false }
        guard row.check("item", WireAtom.readNonempty, .Nullable) else { return false }
        return true
    }

    private static func readHouseholdView(_ value: Any) -> Bool {
        return readPersonalHousehold(value) || readTabletInfo(value) || readScreenInfo(value)
    }

    private static func readHouseholdViewReply(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("household", readHouseholdView, .Nullable) else { return false }
        guard row.check("apps", readAppSwitches, .Optional) else { return false }
        guard row.check("app_access", readAppSurfaces, .Optional) else { return false }
        guard row.check("can_manage_apps", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readHowSet(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "person", "calendar", "rule", "other": return true
        default: return false
        }
    }

    private static func readHub(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("hub_url", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("hub_device_id", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readHubAlbum(_ value: Any) -> Bool {
        guard readHub(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("album_id", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readHubAskJob(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("job_id", WireAtom.readText, .Required) else { return false }
        guard row.check("status", readHubAskStatus, .Required) else { return false }
        guard row.check("answer", WireAtom.readText, .Maybe) else { return false }
        guard row.check("tools_used", WireAtom.readText, .Optional, true) else { return false }
        guard row.check("error_code", WireAtom.readText, .Maybe) else { return false }
        guard row.check("error", WireAtom.readText, .Maybe) else { return false }
        guard row.check("created_at", WireAtom.readText, .Maybe) else { return false }
        guard row.check("finished_at", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readHubAskStatus(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "running", "done", "failed": return true
        default: return false
        }
    }

    private static func readHubAsset(_ value: Any) -> Bool {
        guard readHub(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("asset_id", WireAtom.readText, .Required) else { return false }
        guard row.check("size", readHubSize, .Maybe) else { return false }
        guard row.check("path", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readHubPhoto(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("asset_id", WireAtom.readText, .Required) else { return false }
        guard row.check("source_ref", WireAtom.readText, .Required) else { return false }
        guard row.check("taken_at", WireAtom.readText, .Maybe) else { return false }
        guard row.check("width", WireAtom.readUint, .Maybe) else { return false }
        guard row.check("height", WireAtom.readUint, .Maybe) else { return false }
        guard row.check("entity_ids", WireAtom.readText, .Optional, true) else { return false }
        guard row.check("album_ids", WireAtom.readText, .Optional, true) else { return false }
        guard row.check("is_favorite", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("thumb_url", WireAtom.readText, .Required) else { return false }
        guard row.check("display_url", WireAtom.readText, .Required) else { return false }
        guard row.check("original_url", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readHubPhotoAlbum(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("asset_count", WireAtom.readNatural, .Required) else { return false }
        guard row.check("feed_url", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readHubPhotoAlbumsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("albums", readHubPhotoAlbum, .Required, true) else { return false }
        return true
    }

    private static func readHubPhotoAssetOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readText, .Required) else { return false }
        guard row.check("content_type", WireAtom.readText, .Required) else { return false }
        guard row.check("bytes", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readHubPhotoFeed(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("album", WireAtom.readText, .Maybe) else { return false }
        guard row.check("assets", readHubPhoto, .Required, true) else { return false }
        return true
    }

    private static func readHubPhotoPeopleReply(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("people", readHubPhotoPerson, .Required, true) else { return false }
        guard row.check("library_search_enabled", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readHubPhotoPerson(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("entity_id", WireAtom.readText, .Maybe) else { return false }
        guard row.check("is_favorite", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readHubPhotoSearchReply(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("assets", readHubPhoto, .Required, true) else { return false }
        guard row.check("page", WireAtom.readUint, .Required) else { return false }
        guard row.check("has_more", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("library_search_enabled", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readHubPoll(_ value: Any) -> Bool {
        guard readHub(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("job_id", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readHubQuestion(_ value: Any) -> Bool {
        guard readHub(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("question", WireAtom.readText, .Required) else { return false }
        guard row.check("today", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("history", readHubTurn, .Maybe, true) else { return false }
        return true
    }

    private static func readHubSearch(_ value: Any) -> Bool {
        guard readHub(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("people", WireAtom.readText, .Maybe, true) else { return false }
        guard row.check("year", readSearchYear, .Maybe) else { return false }
        guard row.check("favorites", WireAtom.readFlag, .Default) else { return false }
        guard row.check("query", WireAtom.readText, .Maybe) else { return false }
        guard row.check("album_id", WireAtom.readText, .Maybe) else { return false }
        guard row.check("page", WireAtom.readUint, .Maybe) else { return false }
        guard row.check("limit", WireAtom.readUint, .Maybe) else { return false }
        return true
    }

    private static func readHubSize(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "thumb", "display", "original": return true
        default: return false
        }
    }

    private static func readHubTurn(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("question", WireAtom.readText, .Required) else { return false }
        guard row.check("answer", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readInviteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("adult", WireAtom.readFlag, .Required) else { return false }
        guard row.check("copy", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readInviteOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("household", WireAtom.readRowId, .Required) else { return false }
        guard row.check("copy_left", WireAtom.readFlag, .Required) else { return false }
        guard row.check("invite", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("secret_withheld", WireAtom.readYes, .Optional) else { return false }
        return true
    }

    private static func readItemSuggestion(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readJob(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("other", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("other_name", WireAtom.readText, .Required) else { return false }
        guard row.check("job", WireAtom.readText, .Nullable) else { return false }
        guard row.check("job_label", WireAtom.readText, .Nullable) else { return false }
        guard row.check("phone", WireAtom.readText, .Optional) else { return false }
        return true
    }

    private static func readJoinInput(_ value: Any) -> Bool {
        guard readAdmission(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("invite", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("shared", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readJoinNearInput(_ value: Any) -> Bool {
        guard readAdmission(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("invite_sealed", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("path", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("shared", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readKeptHousehold(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("household", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("mailbox", WireAtom.readText, .Nullable) else { return false }
        guard row.check("set_at", WireAtom.readMoment, .Nullable) else { return false }
        guard row.check("set_by", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readKeptHouseholdsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("households", readKeptHousehold, .Required, true) else { return false }
        return true
    }

    private static func readKeptPolicy(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("policy", readChangePolicy, .Required) else { return false }
        return true
    }

    private static func readKindFields(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["type"] as? String {
        case "person": return readPersonFields(value)
        case "animal": return readAnimalFields(value)
        case "vehicle": return readVehicleFields(value)
        case "appliance": return readApplianceFields(value)
        case "provider": return readProviderFields(value)
        default: return false
        }
    }

    private static func readLabelInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readLabelOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readLeft(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("on", WireAtom.readText, .Nullable) else { return false }
        guard row.check("why", WireAtom.readText, .Nullable) else { return false }
        guard row.check("why_label", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readLikelyCalendarMatchesInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("local", readLocalCalendar, .Required, true) else { return false }
        return true
    }

    private static func readLikelyCalendarMatchesOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("matches", readCalendarMatch, .Required, true) else { return false }
        return true
    }

    private static func readListAdder(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("person", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("screen", WireAtom.readText, .Nullable) else { return false }
        guard row.check("at", WireAtom.readMoment, .Required) else { return false }
        return true
    }

    private static func readListAddition(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.alternatives(["text", "texts"], reset: false) else { return false }
        guard row.check("list", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("text", WireAtom.readText, .Maybe) else { return false }
        guard row.check("texts", WireAtom.readText, .Maybe, true) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readListDetails(_ value: Any) -> Bool {
        guard readListInfo(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("to_get", readListItem, .Required, true) else { return false }
        guard row.check("ticked", readListItem, .Required, true) else { return false }
        guard row.check("chips", WireAtom.readText, .Required, true) else { return false }
        guard row.check("suggestions", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readListForm(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["action"] as? String {
        case "create": return readCreateList(value)
        case "change": return readUpdateList(value)
        default: return false
        }
    }

    private static func readListInfo(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("icon", WireAtom.readText, .Nullable) else { return false }
        guard row.check("groceries", WireAtom.readFlag, .Required) else { return false }
        guard row.check("made", WireAtom.readFlag, .Required) else { return false }
        guard row.check("private", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readListInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("list", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readListItem(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("text", WireAtom.readText, .Required) else { return false }
        guard row.check("ticked", WireAtom.readFlag, .Required) else { return false }
        guard row.check("added", readListAdder, .Nullable) else { return false }
        return true
    }

    private static func readListOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("list", readListDetails, .Required) else { return false }
        return true
    }

    private static func readListState(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "unknown", "none", "complete": return true
        default: return false
        }
    }

    private static func readListSummary(_ value: Any) -> Bool {
        guard readListInfo(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("to_get", WireAtom.readNatural, .Required) else { return false }
        guard row.check("added_by", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readListsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("lists", readListSummary, .Required, true) else { return false }
        return true
    }

    private static func readLoadBackupInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("path", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("words", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readLocalCalendar(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("key", WireAtom.readText, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("account", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readLookupAnswer(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("matched", WireAtom.readText, .Nullable) else { return false }
        guard row.check("result", WireAtom.readLookupResult, .Required) else { return false }
        guard row.check("truncated", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readLookupArgument(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("description", WireAtom.readText, .Required) else { return false }
        guard row.check("required", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readLookupArguments(_ value: Any) -> Bool {
        return readDetailMap(value) || WireAtom.readText(value)
    }

    private static func readLookupDescription(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("description", WireAtom.readText, .Required) else { return false }
        guard row.check("args", readLookupArgument, .Required, true) else { return false }
        return true
    }

    private static func readLookupEvidence(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("lookup", WireAtom.readText, .Required) else { return false }
        guard row.check("found", WireAtom.readFlag, .Required) else { return false }
        guard row.check("asked", WireAtom.readText, .Optional) else { return false }
        guard row.check("matched", WireAtom.readText, .Optional) else { return false }
        guard row.check("name", WireAtom.readText, .Optional) else { return false }
        guard row.check("entity", WireAtom.readText, .Optional) else { return false }
        guard row.check("from", WireAtom.readText, .Optional) else { return false }
        guard row.check("to", WireAtom.readText, .Optional) else { return false }
        guard row.check("args", WireAtom.readText, .Optional) else { return false }
        guard row.check("ms", WireAtom.readNatural, .Optional) else { return false }
        guard row.check("rows", WireAtom.readUint, .Optional) else { return false }
        return true
    }

    private static func readLookupInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("args", readLookupArguments, .Maybe) else { return false }
        return true
    }

    private static func readLookupOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("answer", readLookupAnswer, .Required) else { return false }
        guard row.check("text", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readLookupsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("lookups", readLookupDescription, .Required, true) else { return false }
        return true
    }

    private static func readMailboxFailure(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("error", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("message", WireAtom.readText, .Optional) else { return false }
        guard row.check("mailbox_time", WireAtom.readMoment, .Optional) else { return false }
        guard row.check("current", WireAtom.readNatural, .Optional) else { return false }
        guard row.check("limit", WireAtom.readNatural, .Optional) else { return false }
        guard row.check("last_stored", WireAtom.readNatural, .Optional) else { return false }
        guard row.check("retry_after", WireAtom.readMoment, .Optional) else { return false }
        guard row.check("held_after", WireAtom.readNatural, .Optional) else { return false }
        guard row.check("last", WireAtom.readNatural, .Optional) else { return false }
        guard row.check("path", WireAtom.readText, .Optional) else { return false }
        guard row.check("min_version", WireAtom.readText, .Optional) else { return false }
        guard row.check("retry_after_secs", WireAtom.readNatural, .Optional) else { return false }
        return true
    }

    private static func readMaintenanceWait(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("retry_after_secs", WireAtom.readNatural, .Nullable) else { return false }
        return true
    }

    private static func readMakeNeedingInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("note", WireAtom.readText, .Required) else { return false }
        guard row.check("needs", WireAtom.readPositive, .Required) else { return false }
        return true
    }

    private static func readMarkGoneInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("on", WireAtom.readPartialDate, .Maybe) else { return false }
        guard row.check("why", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readMatchedBy(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "link", "source", "title_and_start", "new": return true
        default: return false
        }
    }

    private static func readMeasurement(_ value: Any) -> Bool {
        return WireAtom.readNumber(value) || WireAtom.readText(value) || WireAtom.readFlag(value) || WireAtom.readNullValue(value)
    }

    private static func readMembershipRole(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "grown_up", "child", "shared", "node": return true
        default: return false
        }
    }

    private static func readMembershipState(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "not_set_up", "needs_invite", "recovering", "member", "removed": return true
        default: return false
        }
    }

    private static func readMergePeople(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("from", WireAtom.readRowId, .Required) else { return false }
        guard row.check("into", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readMetricMap(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readMeasurement)
    }

    private static func readMissingFilesOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("files", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readMissingReceipt(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("since", WireAtom.readMoment, .Required) else { return false }
        return true
    }

    private static func readModeMap(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readChangeMode)
    }

    private static func readModelAddress(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("url", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("model", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readModelFile(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("file", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("thinking", readThinking, .Maybe) else { return false }
        return true
    }

    private static func readModelSetting(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["kind"] as? String {
        case "on_device": return readModelFile(value)
        case "address": return readModelAddress(value)
        default: return false
        }
    }

    private static func readModelTest(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["state"] as? String {
        case "working": return readNoFields(value)
        case "done": return readTested(value)
        default: return false
        }
    }

    private static func readMultipleLines(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "multiline": return true
        default: return false
        }
    }

    private static func readNamedPerson(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readNativePlan(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("version", WireAtom.readRevision, .Required) else { return false }
        guard row.check("schedule", readReminderItem, .Required, true) else { return false }
        guard row.check("cancel", WireAtom.readNonempty, .Required, true) else { return false }
        return true
    }

    private static func readNearAmIInOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("joined", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readNearCheckInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("hello", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("secret", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readNearCheckOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("belongs", WireAtom.readFlag, .Required) else { return false }
        guard row.check("confirmation", WireAtom.readText, .Required) else { return false }
        guard row.check("nonce", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readNearConfirmationInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("hello", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("secret", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("nonce", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readNearConfirmationOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("confirmation", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readNearFile(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("file", WireAtom.readRowId, .Required) else { return false }
        guard row.check("path", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("length", WireAtom.readNatural, .Required) else { return false }
        guard row.check("sha256", WireAtom.readDigest, .Required) else { return false }
        return true
    }

    private static func readNearFilesInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("files", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("dir", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readNearFilesNotHeldInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("files", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readNearFilesNotHeldOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("files_owed", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readNearFilesOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("files", readNearFile, .Required, true) else { return false }
        guard row.check("not_held", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readNearHelloInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("secret", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readNearHelloOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("hello", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readNearJoinedInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readNearJoinedOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("joined", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readNewChore(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("days", WireAtom.readInteger, .Required) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Required) else { return false }
        guard row.check("for_whom", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readNewContact(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        guard row.check("greeting", WireAtom.readText, .Maybe) else { return false }
        guard row.check("members", WireAtom.readText, .Maybe) else { return false }
        guard row.check("person", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("street1", WireAtom.readText, .Maybe) else { return false }
        guard row.check("street2", WireAtom.readText, .Maybe) else { return false }
        guard row.check("city", WireAtom.readText, .Maybe) else { return false }
        guard row.check("region", WireAtom.readText, .Maybe) else { return false }
        guard row.check("postal_code", WireAtom.readText, .Maybe) else { return false }
        guard row.check("country", WireAtom.readText, .Maybe) else { return false }
        guard row.check("phone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("email", WireAtom.readText, .Maybe) else { return false }
        guard row.check("notes", WireAtom.readText, .Maybe) else { return false }
        guard row.check("verified_on", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("tags", WireAtom.readText, .Default, true) else { return false }
        return true
    }

    private static func readNewEntity(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("picture", WireAtom.readText, .Maybe) else { return false }
        guard row.check("fields", readKindFields, .Required) else { return false }
        return true
    }

    private static func readNewPhotoCollection(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        guard row.check("year", WireAtom.readText, .Maybe) else { return false }
        guard row.check("note", WireAtom.readText, .Maybe) else { return false }
        guard row.check("external_source", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readNewPhotoPick(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("ref_key", WireAtom.readText, .Maybe) else { return false }
        guard row.check("file", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("caption", WireAtom.readText, .Maybe) else { return false }
        guard row.check("taken_on", WireAtom.readPartialDate, .Maybe) else { return false }
        guard row.check("destination", WireAtom.readRevision, .Optional) else { return false }
        return true
    }

    private static func readNewReward(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Required) else { return false }
        guard row.check("child", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readNewTodo(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("who", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("note", WireAtom.readText, .Maybe) else { return false }
        guard row.check("about", WireAtom.readRowId, .Default, true) else { return false }
        guard row.check("timing", readTiming, .Default) else { return false }
        guard row.check("shows_before", WireAtom.readLength, .Maybe) else { return false }
        guard row.check("last_done", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("private", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readNewUse(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("job", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readNextBirthday(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("day", WireAtom.readDay, .Required) else { return false }
        guard row.check("turns", WireAtom.readPositive, .Nullable) else { return false }
        return true
    }

    private static func readNoFields(_ value: Any) -> Bool {
        return value is [String: Any]
    }

    private static func readNodeSettingsChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("node", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("write_lists", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("write_calendars", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("write_todos", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("write_home", WireAtom.readFlag, .Maybe) else { return false }
        return true
    }

    private static func readNodeWrites(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("lists", WireAtom.readFlag, .Required) else { return false }
        guard row.check("calendars", WireAtom.readFlag, .Required) else { return false }
        guard row.check("todos", WireAtom.readFlag, .Required) else { return false }
        guard row.check("home", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readNoteContent(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("text", WireAtom.readText, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Nullable) else { return false }
        return true
    }

    private static func readNoteView(_ value: Any) -> Bool {
        guard readNoteContent(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("private", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readNotesOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("notes", readNoteView, .Required, true) else { return false }
        return true
    }

    private static func readNotificationPlanInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("now", WireAtom.readWall, .Required) else { return false }
        guard row.check("hour", WireAtom.readHour, .Required) else { return false }
        guard row.check("minute", WireAtom.readMinute, .Required) else { return false }
        guard row.check("versioned", WireAtom.readFlag, .Legacy) else { return false }
        return true
    }

    private static func readNotificationPlanOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("plan", readNativePlan, .Required) else { return false }
        return true
    }

    private static func readNotificationsScheduledInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("ids", WireAtom.readNonempty, .Required, true) else { return false }
        guard row.check("plan_version", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readNotificationsScheduledOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("recorded", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readOccurrence(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Nullable) else { return false }
        guard row.check("day", WireAtom.readDay, .Required) else { return false }
        guard row.check("starts", readEventStart, .Required) else { return false }
        guard row.check("ends", readEventStart, .Nullable) else { return false }
        guard row.check("all_day", WireAtom.readFlag, .Required) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Nullable) else { return false }
        guard row.check("place", WireAtom.readText, .Nullable) else { return false }
        guard row.check("original_start", readEventStart, .Nullable) else { return false }
        guard row.check("calendar_notes", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        guard row.check("made_by", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readOccurrenceInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("occurrence", readEventStart, .Maybe) else { return false }
        return true
    }

    private static func readOnDay(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("due", WireAtom.readDay, .Required) else { return false }
        return true
    }

    private static func readOtherName(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readOtherNamesOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("names", readOtherName, .Required, true) else { return false }
        return true
    }

    private static func readOwnEventChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("time", readEventTime, .Maybe) else { return false }
        guard row.check("place", WireAtom.readText, .Maybe) else { return false }
        guard row.check("repeats", WireAtom.readText, .Maybe) else { return false }
        guard row.check("note", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readPageEdit(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("change", readEntityChange, .Default) else { return false }
        guard row.check("details", readDetailMap, .Default) else { return false }
        guard row.check("colour", WireAtom.readText, .Maybe) else { return false }
        guard row.check("add_names", WireAtom.readText, .Default, true) else { return false }
        guard row.check("remove_names", WireAtom.readRowId, .Default, true) else { return false }
        guard row.check("custom", readCustomEdit, .Maybe) else { return false }
        return true
    }

    private static func readPageView(_ value: Any) -> Bool {
        return readPersonalPage(value) || readScreenPage(value)
    }

    private static func readPanelMap(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readAreaPanel)
    }

    private static func readPatternProblem(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["problem"] as? String {
        case "unreadable": return readNoFields(value)
        case "no_frequency": return readNoFields(value)
        case "not_supported": return readRulePart(value)
        case "bad_value": return readRulePart(value)
        case "count_and_until": return readNoFields(value)
        default: return false
        }
    }

    private static func readPendingVisit(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["state"] as? String {
        case "committed": return readRecordedVisit(value)
        case "refused": return readRefusedVisit(value)
        case "uncertain": return readSubmittedVisit(value)
        default: return false
        }
    }

    private static func readPeopleMerged(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("merged_access", WireAtom.readRevision, .Optional) else { return false }
        return true
    }

    private static func readPersonFields(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("birthday", WireAtom.readPartialDate, .Maybe) else { return false }
        guard row.check("role", WireAtom.readText, .Maybe) else { return false }
        guard row.check("lives_here", WireAtom.readFlag, .Maybe) else { return false }
        guard row.check("phone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("email", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readPersonOrAnimal(_ value: Any) -> Bool {
        return readFace(value) && WireAtom.only(value, ["id", "name", "picture", "colour", "entity_type", "kind", "kind_label", "lives_here"])
    }

    private static func readPersonalHousehold(_ value: Any) -> Bool {
        guard readTabletHousehold(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("address", WireAtom.readText, .Nullable) else { return false }
        guard row.check("new_events_calendar", WireAtom.readRowId, .Nullable) else { return false }
        return true
    }

    private static func readPersonalLists(_ value: Any) -> Bool {
        guard readGroups(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("people", readEntitySummary, .Required, true) else { return false }
        guard row.check("animals", readEntitySummary, .Required, true) else { return false }
        guard row.check("vehicles", readEntitySummary, .Required, true) else { return false }
        guard row.check("appliances", readEntitySummary, .Required, true) else { return false }
        guard row.check("providers", readEntitySummary, .Required, true) else { return false }
        guard row.check("gone", readEntitySummary, .Required, true) else { return false }
        guard row.check("guide", readAreaGuide, .Legacy) else { return false }
        return true
    }

    private static func readPersonalPage(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entity_type", readEntityType, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("picture", WireAtom.readText, .Nullable) else { return false }
        guard row.check("left", readLeft, .Nullable) else { return false }
        guard row.check("columns", readShown, .Required, true) else { return false }
        guard row.check("typed", readShown, .Required, true) else { return false }
        guard row.check("typed_unfilled", readShown, .Required, true) else { return false }
        guard row.check("free", readFreeDetail, .Required, true) else { return false }
        guard row.check("other_names", readOtherName, .Required, true) else { return false }
        guard row.check("providers", readJob, .Required, true) else { return false }
        guard row.check("looks_after", readJob, .Required, true) else { return false }
        guard row.check("notes", readNoteView, .Required, true) else { return false }
        guard row.check("service", readServiceHistory, .Optional) else { return false }
        guard row.check("supplies", readHouseholdSupply, .Required, true) else { return false }
        guard row.check("next_birthday", readNextBirthday, .Optional) else { return false }
        guard row.check("todos", readDueTodo, .Required, true) else { return false }
        guard row.check("events", readOccurrence, .Required, true) else { return false }
        return true
    }

    private static func readPhotoCollection(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Required) else { return false }
        guard row.check("year", WireAtom.readText, .Nullable) else { return false }
        guard row.check("note", WireAtom.readText, .Nullable) else { return false }
        guard row.check("external_source", WireAtom.readText, .Nullable) else { return false }
        guard row.check("pick_count", WireAtom.readNatural, .Required) else { return false }
        guard row.check("vote_count", WireAtom.readNatural, .Required) else { return false }
        guard row.check("cover", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("destination", WireAtom.readRevision, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        return true
    }

    private static func readPhotoCollectionChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        guard row.check("year", WireAtom.readText, .Maybe) else { return false }
        guard row.check("note", WireAtom.readText, .Maybe) else { return false }
        guard row.check("external_source", WireAtom.readText, .Maybe) else { return false }
        guard row.check("review", readPhotoReview, .Optional) else { return false }
        return true
    }

    private static func readPhotoCollectionPage(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("collection", readPhotoCollection, .Required) else { return false }
        guard row.check("picks", readPhotoPick, .Required, true) else { return false }
        return true
    }

    private static func readPhotoCollections(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("collections", readPhotoCollection, .Required, true) else { return false }
        return true
    }

    private static func readPhotoCollectionsFilter(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        guard row.check("year", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readPhotoPick(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("ref_key", WireAtom.readText, .Required) else { return false }
        guard row.check("source", WireAtom.readText, .Required) else { return false }
        guard row.check("file", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("caption", WireAtom.readText, .Nullable) else { return false }
        guard row.check("taken_on", WireAtom.readPartialDate, .Nullable) else { return false }
        guard row.check("votes", WireAtom.readNatural, .Required) else { return false }
        guard row.check("voters", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("added_by", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("added_at", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readPhotoPickForm(_ value: Any) -> Bool {
        guard readNewPhotoPick(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("collection", WireAtom.readRowId, .Required) else { return false }
        guard row.check("path", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readPhotoReview(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("before", readNewPhotoCollection, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        return true
    }

    private static func readPhotoVoted(_ value: Any) -> Bool {
        guard readDone(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("voted", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readPingOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("pong", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readPlanAppliance(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", readNewEntity, .Required) else { return false }
        guard row.check("with", readAddedWith, .Maybe) else { return false }
        guard row.check("choices", readApplianceChoices, .Required) else { return false }
        return true
    }

    private static func readPlanRegistration(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("expires", WireAtom.readPartialDate, .Maybe) else { return false }
        return true
    }

    private static func readPlannedReminder(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("task", readApplianceTask, .Required) else { return false }
        guard row.check("first_due", WireAtom.readDay, .Required) else { return false }
        guard row.check("every", WireAtom.readLength, .Required) else { return false }
        guard row.check("reason", readCareReason, .Required) else { return false }
        return true
    }

    private static func readPresetSpec(_ value: Any) -> Bool {
        guard readVariantOption(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("description", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readPreviewDetails(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("headers", WireAtom.readText, .Required, true) else { return false }
        guard row.check("columns", readCsvColumn, .Required, true) else { return false }
        guard row.check("has_label", WireAtom.readFlag, .Required) else { return false }
        guard row.check("counts", readCsvCounts, .Required) else { return false }
        guard row.check("rows", readCsvRow, .Required, true) else { return false }
        return true
    }

    private static func readPrivateTable(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "todo", "note", "list": return true
        default: return false
        }
    }

    private static func readProductFields(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("kind", WireAtom.readText, .Maybe) else { return false }
        guard row.check("make", WireAtom.readText, .Maybe) else { return false }
        guard row.check("model", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readProposalData(_ value: Any) -> Bool {
        return readEditableValues(value)
    }

    private static func readProposalDomain(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "calendar", "todo", "list", "home", "contact": return true
        default: return false
        }
    }

    private static func readProposalField(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        guard row.check("value", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readProposalStatus(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["state"] as? String {
        case "pending": return readNoFields(value)
        case "applied": return readApplied(value)
        case "dismissed": return readNoFields(value)
        case "undone": return readNoFields(value)
        default: return false
        }
    }

    private static func readProviderFields(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("does", WireAtom.readText, .Maybe) else { return false }
        guard row.check("phone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("email", WireAtom.readText, .Maybe) else { return false }
        guard row.check("website", WireAtom.readText, .Maybe) else { return false }
        guard row.check("address", WireAtom.readText, .Maybe) else { return false }
        guard row.check("account", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readProviderSuggestion(_ value: Any) -> Bool {
        guard readItemSuggestion(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("subject", WireAtom.readRowId, .Nullable) else { return false }
        return true
    }

    private static func readPublicNote(_ value: Any) -> Bool {
        guard readNoteContent(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("private", WireAtom.readNo, .Required) else { return false }
        return true
    }

    private static func readRawTiming(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("due", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("before_event", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("before_occurrence", readEventStart, .Maybe) else { return false }
        guard row.check("before_todo", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("days_before", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("repeats_every", WireAtom.readLength, .Maybe) else { return false }
        guard row.check("first_due", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("appointment", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readReadAloud(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "always", "voice_turns", "off": return true
        default: return false
        }
    }

    private static func readReadCalendar(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("key", WireAtom.readText, .Required) else { return false }
        guard row.check("id", WireAtom.readText, .Maybe) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("colour", WireAtom.readText, .Maybe) else { return false }
        guard row.check("account", WireAtom.readText, .Maybe) else { return false }
        guard row.check("confirmed_new", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readReadEvent(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("source_id", WireAtom.readText, .Required) else { return false }
        guard row.check("link", WireAtom.readText, .Maybe) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("starts", readEventStart, .Required) else { return false }
        guard row.check("ends", readEventStart, .Required) else { return false }
        guard row.check("starts_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("ends_at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("all_day", WireAtom.readFlag, .Required) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Maybe) else { return false }
        guard row.check("repeats", WireAtom.readText, .Maybe) else { return false }
        guard row.check("place", WireAtom.readText, .Maybe) else { return false }
        guard row.check("notes", WireAtom.readText, .Maybe) else { return false }
        guard row.check("cancelled", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("changed_at", WireAtom.readMoment, .Maybe) else { return false }
        guard row.check("occurrences", readReadOccurrence, .Optional, true) else { return false }
        guard row.check("occurrence_starts", WireAtom.readMoment, .Maybe, true) else { return false }
        return true
    }

    private static func readReadOccurrence(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("original_start", readEventStart, .Required) else { return false }
        guard row.check("skipped", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("starts", readEventStart, .Maybe) else { return false }
        guard row.check("ends", readEventStart, .Maybe) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("place", WireAtom.readText, .Maybe) else { return false }
        guard row.check("notes", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readReadPart(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("pass", WireAtom.readText, .Required) else { return false }
        guard row.check("last", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readReadPhotoCollection(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("collection", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readReadQuestions(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("limit", WireAtom.readPositive, .Default) else { return false }
        return true
    }

    private static func readReadTask(_ value: Any) -> Bool {
        guard readTodoInput(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("reminder", readReminder, .Optional) else { return false }
        return true
    }

    private static func readReadingStage(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("done", WireAtom.readUint, .Required) else { return false }
        guard row.check("total", WireAtom.readUint, .Required) else { return false }
        return true
    }

    private static func readRecordedVisit(_ value: Any) -> Bool {
        guard readVisitIdentity(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("service", readServiceDraft, .Required) else { return false }
        guard row.check("receipt", readSavedVisit, .Required) else { return false }
        return true
    }

    private static func readRecoveryChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("removed", WireAtom.readFlag, .Required) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readRecoveryChangeSeenOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("seen", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readRecoveryInput(_ value: Any) -> Bool {
        guard readAdmission(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("mailbox", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("words", WireAtom.readText, .Maybe) else { return false }
        guard row.check("household", WireAtom.readRowId, .Optional) else { return false }
        guard row.check("adults_device", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readRecoveryMadeOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("made", readRecoveryMaker, .Nullable) else { return false }
        return true
    }

    private static func readRecoveryMaker(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("device_name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("by", readNamedPerson, .Nullable) else { return false }
        guard row.check("at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Nullable) else { return false }
        return true
    }

    private static func readRecoveryShownOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("shown", WireAtom.readYes, .Required) else { return false }
        return true
    }

    private static func readRecoveryWordsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("words", WireAtom.readNonempty, .Nullable) else { return false }
        return true
    }

    private static func readRefusedVisit(_ value: Any) -> Bool {
        guard readSubmittedVisit(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("reason", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readRegistrationMonth(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("month", WireAtom.readUint, .Required) else { return false }
        guard row.check("first_year", WireAtom.readUint, .Required) else { return false }
        return true
    }

    private static func readRegistrationPlan(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("due", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("years", WireAtom.readUint, .Required, true) else { return false }
        guard row.check("months", readRegistrationMonth, .Required, true) else { return false }
        return true
    }

    private static func readReminder(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("due", WireAtom.readDay, .Required) else { return false }
        guard row.check("time_zone", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readReminderItem(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("repeats", WireAtom.readFlag, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("why", readReminderReason, .Required) else { return false }
        guard row.check("due", WireAtom.readDay, .Required) else { return false }
        guard row.check("at", WireAtom.readWall, .Required) else { return false }
        guard row.check("time_zone", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readReminderReason(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "starts_showing", "due": return true
        default: return false
        }
    }

    private static func readRemoveChoreInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chore", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readRemoveContact(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readRemoveDetailInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("key", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readRemoveInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readRemoveList(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("list", WireAtom.readRowId, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readRemoveListItem(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("item", WireAtom.readRowId, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readRemoveNoteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("note", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Maybe) else { return false }
        return true
    }

    private static func readRemovePhotoCollection(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("collection", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readRemovePhotoPick(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("pick", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readRemoveRewardInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("reward", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readRemoveService(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("service", WireAtom.readRowId, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readRemoveTodo(_ value: Any) -> Bool {
        guard readTodoInput(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readRepeatProblem(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["why"] as? String {
        case "pattern_not_understood": return readUnreadablePattern(value)
        case "too_much_work": return readNoFields(value)
        case "too_many": return readNoFields(value)
        default: return false
        }
    }

    private static func readRepeatRule(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("frequency", readFrequency, .Nullable) else { return false }
        guard row.check("interval", WireAtom.readUint, .Required) else { return false }
        guard row.check("weekdays", readWeekday, .Required, true) else { return false }
        guard row.check("position", WireAtom.readInteger, .Nullable) else { return false }
        guard row.check("days_of_month", WireAtom.readInteger, .Required, true) else { return false }
        guard row.check("months", WireAtom.readUint, .Required, true) else { return false }
        guard row.check("until", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("count", WireAtom.readUint, .Nullable) else { return false }
        guard row.check("complicated", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readRepeating(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("every", WireAtom.readLength, .Required) else { return false }
        guard row.check("first_due", WireAtom.readDay, .Maybe) else { return false }
        return true
    }

    private static func readResolvedTodayBoard(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("customized", WireAtom.readFlag, .Required) else { return false }
        guard row.check("preset", WireAtom.readText, .Nullable) else { return false }
        guard row.check("widgets", readWidgetPlacement, .Required, true) else { return false }
        guard row.check("presets", readPresetSpec, .Required, true) else { return false }
        guard row.check("catalog", readWidgetSpec, .Required, true) else { return false }
        return true
    }

    private static func readRestockSupply(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("list", WireAtom.readRowId, .Required) else { return false }
        guard row.check("detail", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("item", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readReviewService(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readReviewedEdits(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("notes", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("starts", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("ends", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("last_day", WireAtom.readDay, .Optional) else { return false }
        guard row.check("place", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("due", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("items", WireAtom.readNonempty, .Optional, true) else { return false }
        guard row.check("name", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("text", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("label", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("street1", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("phone", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("email", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("new_title", WireAtom.readNonempty, .Legacy) else { return false }
        return true
    }

    private static func readRewardGoal(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("reward", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("icon", WireAtom.readText, .Nullable) else { return false }
        guard row.check("stars", WireAtom.readInteger, .Required) else { return false }
        guard row.check("have", WireAtom.readInteger, .Required) else { return false }
        guard row.check("reached", WireAtom.readFlag, .Required) else { return false }
        guard row.check("child", WireAtom.readRowId, .Nullable) else { return false }
        return true
    }

    private static func readRowInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("row", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readRowOrHome(_ value: Any) -> Bool {
        return WireAtom.readRowId(value) || readHouseholdKey(value)
    }

    private static func readRowStatus(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "new", "update", "unchanged", "previously_removed", "invalid": return true
        default: return false
        }
    }

    private static func readRulePart(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("part", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readSaveList(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("form", readListForm, .Required) else { return false }
        return true
    }

    private static func readSaveService(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("service", readServiceDraft, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("track_delivery", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readSavedChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Nullable) else { return false }
        guard row.check("repeated", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readSavedVisit(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        return true
    }

    private static func readScreenCalendar(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        guard row.check("shared_as", WireAtom.readText, .Required) else { return false }
        guard row.check("chosen", WireAtom.readText, .Nullable) else { return false }
        guard row.check("shown_as", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readScreenEditing(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "off", "code", "anyone": return true
        default: return false
        }
    }

    private static func readScreenHousehold(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("time_zone", WireAtom.readText, .Nullable) else { return false }
        guard row.check("week_starts", readWeekStart, .Nullable) else { return false }
        guard row.check("weather_place", WireAtom.readText, .Nullable) else { return false }
        guard row.check("weather_unit", WireAtom.readText, .Nullable) else { return false }
        guard row.check("apps", readAppSwitches, .Required) else { return false }
        guard row.check("app_access", readAppSurfaces, .Required) else { return false }
        guard row.check("can_manage_apps", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readScreenInfo(_ value: Any) -> Bool {
        return readScreenHousehold(value) && WireAtom.only(value, ["name", "time_zone", "week_starts", "weather_place", "weather_unit", "apps", "app_access", "can_manage_apps"])
    }

    private static func readScreenLists(_ value: Any) -> Bool {
        return readFaceLists(value) && WireAtom.only(value, ["people_list", "animals_list", "vehicles_list", "people", "animals", "vehicles", "appliances", "providers", "gone"])
    }

    private static func readScreenNote(_ value: Any) -> Bool {
        return readPublicNote(value) && WireAtom.only(value, ["id", "edit_revision", "on", "text", "by", "private"])
    }

    private static func readScreenPage(_ value: Any) -> Bool {
        return readFacePage(value) && WireAtom.only(value, ["id", "entity_type", "name", "picture", "left", "columns", "typed", "typed_unfilled", "free", "other_names", "providers", "looks_after", "notes", "supplies", "todos", "events"])
    }

    private static func readSearchYear(_ value: Any) -> Bool {
        return WireAtom.readText(value) || WireAtom.readNumber(value)
    }

    private static func readSelectedVoice(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("settings", readVoiceSettings, .Required) else { return false }
        return true
    }

    private static func readSentFiles(_ value: Any) -> Bool {
        guard readFileProgress(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("sent", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readServiceAcknowledged(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("acknowledged", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readServiceDelivery(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("pending", readPendingVisit, .Nullable) else { return false }
        return true
    }

    private static func readServiceDraft(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Optional) else { return false }
        guard row.check("work", WireAtom.readText, .Required, true) else { return false }
        guard row.check("on", WireAtom.readPartialDate, .Replace) else { return false }
        guard row.check("odometer", WireAtom.readNatural, .Replace) else { return false }
        guard row.check("unit", WireAtom.readDistanceUnit, .Replace) else { return false }
        guard row.check("note", WireAtom.readText, .Replace) else { return false }
        guard row.check("complete", readServiceReminder, .Default, true) else { return false }
        return true
    }

    private static func readServiceHistory(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("options", readChoice, .Required, true) else { return false }
        guard row.check("records", readServiceRecord, .Required, true) else { return false }
        guard row.check("reminders", readServiceReminder, .Required, true) else { return false }
        return true
    }

    private static func readServiceReceipt(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Nullable) else { return false }
        guard row.check("repeated", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Optional) else { return false }
        return true
    }

    private static func readServiceRecord(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("work", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("work_label", WireAtom.readText, .Required) else { return false }
        guard row.check("on", WireAtom.readPartialDate, .Nullable) else { return false }
        guard row.check("odometer", WireAtom.readUint, .Nullable) else { return false }
        guard row.check("unit", WireAtom.readDistanceUnit, .Nullable) else { return false }
        guard row.check("note", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readServiceReminder(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("every", WireAtom.readLength, .Required) else { return false }
        guard row.check("due", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("earliest", WireAtom.readDay, .Maybe) else { return false }
        return true
    }

    private static func readSetAskChangesPolicyInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("mode", readChangeMode, .Maybe) else { return false }
        guard row.check("policy", readChangePolicy, .Maybe) else { return false }
        guard row.check("domain_overrides", readModeMap, .Maybe) else { return false }
        return true
    }

    private static func readSetAskModelInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("model", readModelSetting, .Replace) else { return false }
        guard row.check("if_model", readModelSetting, .Maybe) else { return false }
        return true
    }

    private static func readSetBy(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("by", readWhom, .Nullable) else { return false }
        guard row.check("how", readHowSet, .Required) else { return false }
        guard row.check("actor", WireAtom.readText, .Nullable) else { return false }
        guard row.check("at", WireAtom.readMoment, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Nullable) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        return true
    }

    private static func readSetCalendarWhoseInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("whose", WireAtom.readRowId, .Replace) else { return false }
        return true
    }

    private static func readSetClockOffsetInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("seconds", WireAtom.readInteger, .Required) else { return false }
        return true
    }

    private static func readSetClockOffsetOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("clock_offset_seconds", WireAtom.readInteger, .Required) else { return false }
        return true
    }

    private static func readSetColourInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("colour", WireAtom.readText, .Replace) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readSetContactTags(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("contact", WireAtom.readRowId, .Required) else { return false }
        guard row.check("tags", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readSetDetailInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("key", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("value", readStoredValue, .Replace) else { return false }
        return true
    }

    private static func readSetDevicePersonInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("person", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("change", WireAtom.readFlag, .Default) else { return false }
        guard row.check("device_kind", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readSetDevicePersonOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Nullable) else { return false }
        guard row.check("existing", WireAtom.readFlag, .Required) else { return false }
        guard row.check("status", readDeviceStatus, .Required) else { return false }
        return true
    }

    private static func readSetDeviceSettingsInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("change", readDeviceSettingsChange, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readSetDeviceTypeInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device_type", readDeviceType, .Required) else { return false }
        return true
    }

    private static func readSetDeviceTypeOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device_type", readDeviceType, .Required) else { return false }
        return true
    }

    private static func readSetEventKindInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("kind", WireAtom.readText, .Replace) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readSetEventNoteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("note", WireAtom.readText, .Replace) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readSetEventWhomInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("for", WireAtom.readRowId, .Replace, true) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readSetFreeDetailInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("value", WireAtom.readText, .Required) else { return false }
        guard row.check("previous_name", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readSetHousehold(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("change", readHouseholdChange, .Required) else { return false }
        return true
    }

    private static func readSetHouseholdAppInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("app", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("enabled", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readSetKeySyncInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("on", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readSetKeySyncOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("on", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readSetNewEventsCalendarInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Replace) else { return false }
        return true
    }

    private static func readSetNodeSettingsInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("change", readNodeSettingsChange, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readSetNoteInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("note", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readSetOfflineInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("offline", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readSetOfflineOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("offline", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readSetPhotoInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("path", WireAtom.readText, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        return true
    }

    private static func readSetPrivateInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("table", readPrivateTable, .Required) else { return false }
        guard row.check("row", WireAtom.readRowId, .Required) else { return false }
        guard row.check("private", WireAtom.readFlag, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readSetRecoveryInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("keep", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readSetRecoveryOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("words", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("secret_withheld", WireAtom.readYes, .Optional) else { return false }
        return true
    }

    private static func readSetRulesVersionInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("version", WireAtom.readPositive, .Required) else { return false }
        return true
    }

    private static func readSetRulesVersionOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("rules_version", WireAtom.readPositive, .Required) else { return false }
        guard row.check("held", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSetScreenCalendarInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("shown_as", WireAtom.readText, .Replace) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readSetScreenCodeInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("code", WireAtom.readText, .Replace) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readSetShownAsInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("key", WireAtom.readText, .Required) else { return false }
        guard row.check("shown_as", readShownAs, .Required) else { return false }
        return true
    }

    private static func readSetTimingInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("timing", readCompatibleTiming, .Replace) else { return false }
        return true
    }

    private static func readSetTitleInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readSetTodayBoardInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.alternatives(["board", "preset"], reset: true) else { return false }
        guard row.check("device", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("board", readTodayBoard, .Maybe) else { return false }
        guard row.check("preset", WireAtom.readText, .Maybe) else { return false }
        guard row.check("code", WireAtom.readText, .Maybe) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readSetTodoAboutInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("about", WireAtom.readRowId, .Required, true) else { return false }
        return true
    }

    private static func readSetVoiceSettingsInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("settings", readVoiceOptions, .Replace) else { return false }
        return true
    }

    private static func readSetWakeInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("address", WireAtom.readText, .Replace) else { return false }
        return true
    }

    private static func readSetupStop(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("reason", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("until", WireAtom.readMoment, .Optional) else { return false }
        guard row.check("retry_after_secs", WireAtom.readNatural, .Maybe) else { return false }
        guard row.check("what", WireAtom.readText, .Optional) else { return false }
        guard row.check("ok", WireAtom.readNo, .Optional) else { return false }
        guard row.check("error", WireAtom.readNonempty, .Optional) else { return false }
        guard row.check("message", WireAtom.readText, .Optional) else { return false }
        guard row.check("detail", WireAtom.readDiagnostic, .Maybe) else { return false }
        return true
    }

    private static func readShown(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        guard row.check("value", readStoredValue, .Nullable) else { return false }
        guard row.check("value_label", WireAtom.readText, .Nullable) else { return false }
        guard row.check("value_kind", readValueKind, .Required) else { return false }
        guard row.check("choices", readChoice, .Required, true) else { return false }
        return true
    }

    private static func readShownAs(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "everything", "busy_only", "off": return true
        default: return false
        }
    }

    private static func readShownAsInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("key", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readShownAsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("shown_as", readShownAs, .Required) else { return false }
        return true
    }

    private static func readSingleLine(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "text": return true
        default: return false
        }
    }

    private static func readSizeOption(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("size", readWidgetSize, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readSkipTodo(_ value: Any) -> Bool {
        guard readTodoInput(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("on", WireAtom.readDay, .Required) else { return false }
        guard row.check("reminder", readReminder, .Optional) else { return false }
        return true
    }

    private static func readSkipsNotJudged(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("event", WireAtom.readRowId, .Required) else { return false }
        guard row.check("why", readSkipsWhy, .Required) else { return false }
        return true
    }

    private static func readSkipsWhy(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "empty_list", "start_not_in_pattern", "pattern_not_understood", "too_much_work": return true
        default: return false
        }
    }

    private static func readSnapshotInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("tables", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readSnapshotMember(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("adult", WireAtom.readFlag, .Required) else { return false }
        guard row.check("joined_at", WireAtom.readNatural, .Required) else { return false }
        guard row.check("removed_at", WireAtom.readNatural, .Nullable) else { return false }
        return true
    }

    private static func readSnapshotMembership(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("devices", readSnapshotMember, .Required, true) else { return false }
        guard row.check("version", WireAtom.readNatural, .Required) else { return false }
        guard row.check("key_number", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSnapshotOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("hash", WireAtom.readDigest, .Required) else { return false }
        guard row.check("tables", readSnapshotTables, .Optional) else { return false }
        guard row.check("members", readSnapshotMembership, .Maybe) else { return false }
        return true
    }

    private static func readSnapshotTables(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, readDumpRows)
    }

    private static func readSpeaker(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "person", "homefellow": return true
        default: return false
        }
    }

    private static func readSpeechStrategy(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "on_device", "system_tts", "home_node": return true
        default: return false
        }
    }

    private static func readStanding(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "winning", "lost", "taken_back", "ignored", "waiting": return true
        default: return false
        }
    }

    private static func readStartInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("mailbox", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("household", WireAtom.readText, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("device_name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("device_type", readDeviceType, .Maybe) else { return false }
        guard row.check("time_zone", WireAtom.readNonempty, .Maybe) else { return false }
        guard row.check("week_starts", readWeekStart, .Maybe) else { return false }
        guard row.check("setup_children", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readStoredValue(_ value: Any) -> Bool {
        return WireAtom.readText(value) || WireAtom.readInteger(value) || WireAtom.readFlag(value) || WireAtom.readNullValue(value)
    }

    private static func readSubject(_ value: Any) -> Bool {
        return WireAtom.readRowId(value) || WireAtom.readNullValue(value)
    }

    private static func readSubmittedService(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("work", WireAtom.readText, .Required, true) else { return false }
        guard row.check("on", WireAtom.readPartialDate, .Optional) else { return false }
        guard row.check("odometer", WireAtom.readUint, .Optional) else { return false }
        guard row.check("unit", WireAtom.readText, .Optional) else { return false }
        guard row.check("note", WireAtom.readText, .Optional) else { return false }
        guard row.check("complete", readServiceReminder, .Required, true) else { return false }
        return true
    }

    private static func readSubmittedVisit(_ value: Any) -> Bool {
        guard readVisitIdentity(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("service", readSubmittedService, .Required) else { return false }
        return true
    }

    private static func readSuggestion(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["action"] as? String {
        case "vehicle": return readItemSuggestion(value)
        case "appliance": return readItemSuggestion(value)
        case "coverage": return readItemSuggestion(value)
        case "provider": return readProviderSuggestion(value)
        default: return false
        }
    }

    private static func readSuppliedNames(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("names", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readSuppliedProvider(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("existing", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("for_whom", WireAtom.readRowId, .Default, true) else { return false }
        return true
    }

    private static func readSurface(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "personal", "board", "frame", "hidden": return true
        default: return false
        }
    }

    private static func readSyncAnswer(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readSyncBehind(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("held_after", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncCarriedOn(_ value: Any) -> Bool {
        guard readSyncBehind(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("missing", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncClaim(_ value: Any) -> Bool {
        guard readSyncBehind(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("last", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncConflict(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("first", WireAtom.readNatural, .Required) else { return false }
        guard row.check("last", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncCopyRefused(_ value: Any) -> Bool {
        guard readSyncWhy(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("count", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncEntry(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        return true
    }

    private static func readSyncGap(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("expected", WireAtom.readNatural, .Required) else { return false }
        guard row.check("got", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncIgnored(_ value: Any) -> Bool {
        guard readSyncEntry(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readSyncInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("include_hash", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readSyncJoining(_ value: Any) -> Bool {
        guard readSyncMember(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("adult", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readSyncLimit(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("limit", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncLoaded(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("position", WireAtom.readNatural, .Required) else { return false }
        guard row.check("made_by", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readSyncMember(_ value: Any) -> Bool {
        guard readSyncNumber(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readSyncMissing(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("in_order", WireAtom.readNatural, .Required) else { return false }
        guard row.check("highest", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncNotice(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["type"] as? String {
        case "joined": return readSyncJoining(value)
        case "removed": return readSyncMember(value)
        case "recovery_changed": return readSyncNumber(value)
        case "this_device_removed": return readSyncNumber(value)
        case "membership_rejected": return readSyncRejected(value)
        case "bundle_rejected": return readSyncRejectedBundle(value)
        case "gap": return readSyncGap(value)
        case "missing": return readSyncMissing(value)
        case "key_unreadable": return readSyncNumber(value)
        case "list_mismatch": return readNoFields(value)
        case "different_bundle": return readSyncConflict(value)
        case "recovery_refused": return readSyncWhy(value)
        case "refused_as_not_a_member": return readNoFields(value)
        case "entry_ignored": return readSyncIgnored(value)
        case "entry_held": return readSyncEntry(value)
        case "own_entry_displaced": return readSyncEntry(value)
        case "too_far_behind": return readSyncBehind(value)
        case "copy_loaded": return readSyncLoaded(value)
        case "short_collect": return readSyncShort(value)
        case "copy_too_large": return readSyncLimit(value)
        case "recovery_words_changed": return readNoFields(value)
        case "backup_wanted": return readNoFields(value)
        case "wake_refused": return readNoFields(value)
        case "copy_refused": return readSyncCopyRefused(value)
        case "carried_on": return readSyncCarriedOn(value)
        case "bad_held_claim": return readSyncClaim(value)
        case "queue_refused": return readSyncQueue(value)
        case "copy_answered": return readSyncAnswer(value)
        case "other": return readSyncOther(value)
        default: return false
        }
    }

    private static func readSyncNumber(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("number", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncOther(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("what", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readSyncOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("offline", WireAtom.readFlag, .Required) else { return false }
        guard row.check("sent", WireAtom.readEntryId, .Required, true) else { return false }
        guard row.check("received", WireAtom.readEntryId, .Required, true) else { return false }
        guard row.check("events", readSyncNotice, .Required, true) else { return false }
        guard row.check("stopped", readSyncStop, .Nullable) else { return false }
        guard row.check("hash", WireAtom.readDigest, .Optional) else { return false }
        return true
    }

    private static func readSyncQueue(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("request", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("error", readMailboxFailure, .Required) else { return false }
        return true
    }

    private static func readSyncRejected(_ value: Any) -> Bool {
        guard readSyncNumber(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("why", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readSyncRejectedBundle(_ value: Any) -> Bool {
        guard readSyncMember(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("why", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readSyncShort(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("position", WireAtom.readNatural, .Required) else { return false }
        guard row.check("last", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readSyncStop(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["reason"] as? String {
        case "offline": return readNoFields(value)
        case "no_answer": return readNoFields(value)
        case "wait_until": return readWaitUntil(value)
        case "removed": return readNoFields(value)
        case "not_a_member": return readNoFields(value)
        case "gap": return readNoFields(value)
        case "more_to_do": return readNoFields(value)
        case "recovery_refused": return readNoFields(value)
        case "stale_requests": return readNoFields(value)
        case "waiting_for_copy": return readNoFields(value)
        case "upgrade_required": return readNoFields(value)
        case "maintenance": return readMaintenanceWait(value)
        case "household_gone": return readNoFields(value)
        case "unreadable_response": return readNoFields(value)
        case "other": return readSyncOther(value)
        default: return false
        }
    }

    private static func readSyncWhy(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("why", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readTabletHousehold(_ value: Any) -> Bool {
        guard readScreenHousehold(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("people_list", readListState, .Required) else { return false }
        guard row.check("animals_list", readListState, .Required) else { return false }
        guard row.check("vehicles_list", readListState, .Required) else { return false }
        guard row.check("weather_lat", WireAtom.readText, .Nullable) else { return false }
        guard row.check("weather_lon", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readTabletInfo(_ value: Any) -> Bool {
        return readTabletHousehold(value) && WireAtom.only(value, ["name", "time_zone", "week_starts", "weather_place", "weather_unit", "apps", "app_access", "can_manage_apps", "people_list", "animals_list", "vehicles_list", "weather_lat", "weather_lon"])
    }

    private static func readTakeBackStar(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("tick", WireAtom.readRowId, .Required) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Legacy) else { return false }
        guard row.check("code", WireAtom.readText, .Maybe) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readTakeBackTickInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("tick", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readTakeCalendarReadingInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("reading", readCalendarReading, .Required) else { return false }
        return true
    }

    private static func readTakeNearFileOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("file", WireAtom.readRowId, .Required) else { return false }
        guard row.check("files_owed", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readTakeOverCalendarInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("calendar", WireAtom.readRowId, .Required) else { return false }
        guard row.check("key", WireAtom.readText, .Required) else { return false }
        guard row.check("restore_from", WireAtom.readRowId, .Optional) else { return false }
        return true
    }

    private static func readTaskDetail(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("edit_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("title", WireAtom.readText, .Required) else { return false }
        guard row.check("note", WireAtom.readText, .Nullable) else { return false }
        guard row.check("who", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("status", WireAtom.readText, .Nullable) else { return false }
        guard row.check("shows_before", WireAtom.readLength, .Nullable) else { return false }
        guard row.check("private", WireAtom.readFlag, .Required) else { return false }
        guard row.check("gone", WireAtom.readFlag, .Required) else { return false }
        guard row.check("timing", readTiming, .Required) else { return false }
        guard row.check("appointment", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("about", WireAtom.readRowId, .Required, true) else { return false }
        guard row.check("added_by", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("ticks", readTodoTick, .Required, true) else { return false }
        guard row.check("due", readDueTodo, .Nullable) else { return false }
        return true
    }

    private static func readTaskStop(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "event_cancelled", "event_gone", "occurrence_skipped", "todo_ended": return true
        default: return false
        }
    }

    private static func readTestAskModelInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("model", readModelSetting, .Maybe) else { return false }
        guard row.check("models_folder", WireAtom.readNonempty, .Maybe) else { return false }
        return true
    }

    private static func readTestAskModelOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("test", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readTestAskModelResultInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("test", WireAtom.readNonempty, .Required) else { return false }
        return true
    }

    private static func readTestBundle(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Required) else { return false }
        guard row.check("first", WireAtom.readNatural, .Required) else { return false }
        guard row.check("household", WireAtom.readRowId, .Required) else { return false }
        guard row.check("key_number", WireAtom.readNatural, .Required) else { return false }
        guard row.check("last", WireAtom.readNatural, .Required) else { return false }
        guard row.check("sealed", WireAtom.readText, .Required) else { return false }
        guard row.check("signature", WireAtom.readText, .Required) else { return false }
        guard row.check("version", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readTested(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("seconds", WireAtom.readNumber, .Required) else { return false }
        return true
    }

    private static func readTextMap(_ value: Any) -> Bool {
        return WireAtom.readDictionary(value, WireAtom.readText)
    }

    private static func readThinking(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "off", "short", "full": return true
        default: return false
        }
    }

    private static func readTickChore(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chore", WireAtom.readRowId, .Required) else { return false }
        guard row.check("child", WireAtom.readRowId, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readTickListItem(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("item", WireAtom.readRowId, .Required) else { return false }
        guard row.check("ticked", WireAtom.readFlag, .Default) else { return false }
        guard row.check("by", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readTickTodo(_ value: Any) -> Bool {
        guard readTodoInput(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("on", WireAtom.readDay, .Maybe) else { return false }
        guard row.check("done_by", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("reminder", readReminder, .Optional) else { return false }
        return true
    }

    private static func readTie(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "before", "appointment": return true
        default: return false
        }
    }

    private static func readTieAppointmentInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        guard row.check("event", WireAtom.readRowId, .Replace) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Legacy) else { return false }
        guard row.check("starts", readEventStart, .Legacy) else { return false }
        return true
    }

    private static func readTiming(_ value: Any) -> Bool {
        switch (value as? [String: Any])?["way"] as? String {
        case "none": return readNoFields(value)
        case "on": return readOnDay(value)
        case "before_event": return readBeforeEvent(value)
        case "before_todo": return readBeforeTodo(value)
        case "repeats": return readRepeating(value)
        default: return false
        }
    }

    private static func readTimingOffset(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("days_before", WireAtom.readUint, .Default) else { return false }
        return true
    }

    private static func readTimingSaved(_ value: Any) -> Bool {
        guard readUndoReceipt(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Legacy) else { return false }
        return true
    }

    private static func readToAsk(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("ask", WireAtom.readText, .Required) else { return false }
        guard row.check("answer", WireAtom.readText, .Required) else { return false }
        guard row.check("no", WireAtom.readText, .Nullable) else { return false }
        guard row.check("hint", WireAtom.readText, .Nullable) else { return false }
        guard row.check("choices", readWhomChoice, .Required, true) else { return false }
        guard row.check("job", WireAtom.readText, .Nullable) else { return false }
        guard row.check("subjects", readWhomChoice, .Required, true) else { return false }
        guard row.check("no_action", readGuidedNo, .Required) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Required) else { return false }
        return true
    }

    private static func readTodayBoard(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("preset", WireAtom.readText, .Maybe) else { return false }
        guard row.check("widgets", readWidgetPlacement, .Required, true) else { return false }
        return true
    }

    private static func readTodayBoardInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("device", WireAtom.readRowId, .Maybe) else { return false }
        return true
    }

    private static func readTodayBoardOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("board", readResolvedTodayBoard, .Required) else { return false }
        return true
    }

    private static func readTodayInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("today", WireAtom.readDay, .Required) else { return false }
        guard row.check("everyone", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readTodoChange(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("title", WireAtom.readText, .Maybe) else { return false }
        guard row.check("who", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("note", WireAtom.readText, .Maybe) else { return false }
        guard row.check("shows_before", WireAtom.readLength, .Maybe) else { return false }
        guard row.check("timing", readTiming, .Optional) else { return false }
        guard row.check("about", WireAtom.readRowId, .Optional, true) else { return false }
        guard row.check("private", WireAtom.readFlag, .Optional) else { return false }
        guard row.check("revision", WireAtom.readRevision, .Maybe) else { return false }
        guard row.check("done_by", WireAtom.readRowId, .Maybe) else { return false }
        guard row.check("keep_done", WireAtom.readFlag, .Default) else { return false }
        guard row.check("last_done", WireAtom.readDay, .Optional) else { return false }
        return true
    }

    private static func readTodoInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", WireAtom.readRowId, .Required) else { return false }
        return true
    }

    private static func readTodoOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todo", readTaskDetail, .Required) else { return false }
        return true
    }

    private static func readTodoTick(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("on", WireAtom.readDay, .Required) else { return false }
        guard row.check("by", WireAtom.readRowId, .Nullable) else { return false }
        guard row.check("skipped", WireAtom.readFlag, .Required) else { return false }
        return true
    }

    private static func readTodosOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("todos", readConsoleTask, .Required, true) else { return false }
        return true
    }

    private static func readTogglePhotoVote(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("pick", WireAtom.readRowId, .Required) else { return false }
        guard row.check("on", WireAtom.readFlag, .Maybe) else { return false }
        return true
    }

    private static func readTryOpenBundleInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("bundle", readTestBundle, .Required) else { return false }
        return true
    }

    private static func readTryOpenBundleOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("opened", WireAtom.readFlag, .Required) else { return false }
        guard row.check("key_number", WireAtom.readNatural, .Required) else { return false }
        guard row.check("why", WireAtom.readText, .Optional) else { return false }
        return true
    }

    private static func readTurnInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("chat", WireAtom.readRowId, .Required) else { return false }
        guard row.check("turn", WireAtom.readRowId, .Legacy) else { return false }
        return true
    }

    private static func readUndo(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        return true
    }

    private static func readUndoOnScreen(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        return true
    }

    private static func readUndoReceipt(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Nullable) else { return false }
        guard row.check("repeated", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readUndone(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entry", WireAtom.readEntryId, .Required) else { return false }
        guard row.check("undoes", WireAtom.readEntryId, .Required) else { return false }
        guard row.check("repeated", WireAtom.readFlag, .Optional) else { return false }
        return true
    }

    private static func readUnreadablePattern(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("problem", readPatternProblem, .Required) else { return false }
        return true
    }

    private static func readUpdateList(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("list", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Maybe) else { return false }
        guard row.check("icon", WireAtom.readText, .Maybe) else { return false }
        guard row.check("private", WireAtom.readFlag, .Maybe) else { return false }
        return true
    }

    private static func readValueKind(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "text", "number", "yes_no", "day", "day_year_optional", "day_optional", "any_date", "moment", "length", "choice", "row": return true
        default: return false
        }
    }

    private static func readVariantOption(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("label", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readVehicleFields(_ value: Any) -> Bool {
        guard readProductFields(value) else { return false }
        guard let row = WireFields(value) else { return false }
        guard row.check("year", WireAtom.readInteger, .Maybe) else { return false }
        guard row.check("plate", WireAtom.readText, .Maybe) else { return false }
        guard row.check("vin", WireAtom.readText, .Maybe) else { return false }
        guard row.check("registration_expires", WireAtom.readPartialDate, .Maybe) else { return false }
        return true
    }

    private static func readVisibleType(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "person", "animal": return true
        default: return false
        }
    }

    private static func readVisitIdentity(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("access_revision", WireAtom.readRevision, .Required) else { return false }
        guard row.check("delivery", WireAtom.readDeliveryId, .Required) else { return false }
        return true
    }

    private static func readVoiceCatalogInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("platform", readVoicePlatform, .Maybe) else { return false }
        guard row.check("memory_bytes", WireAtom.readPositive, .Maybe) else { return false }
        guard row.check("is_32bit_arm", WireAtom.readFlag, .Default) else { return false }
        guard row.check("has_home_node", WireAtom.readFlag, .Default) else { return false }
        return true
    }

    private static func readVoiceCatalogOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("models", readVoiceModel, .Required, true) else { return false }
        guard row.check("voices", readVoicePreset, .Required, true) else { return false }
        guard row.check("plan", readVoicePlan, .Nullable) else { return false }
        return true
    }

    private static func readVoiceKeytermsOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("keyterms", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readVoiceModel(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("role", readVoiceRole, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("file", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("bytes", WireAtom.readNatural, .Required) else { return false }
        guard row.check("sha256", WireAtom.readDigest, .Required) else { return false }
        guard row.check("size_words", WireAtom.readText, .Required) else { return false }
        guard row.check("line", WireAtom.readText, .Required) else { return false }
        guard row.check("notice", WireAtom.readText, .Required) else { return false }
        guard row.check("memory_needed", WireAtom.readNatural, .Required) else { return false }
        guard row.check("languages", WireAtom.readText, .Required, true) else { return false }
        guard row.check("recommended", WireAtom.readFlag, .Required) else { return false }
        guard row.check("platforms", readVoicePlatform, .Optional, true) else { return false }
        guard row.check("url", WireAtom.readText, .Optional) else { return false }
        guard row.check("voices", readVoicePreset, .Optional, true) else { return false }
        return true
    }

    private static func readVoiceOptions(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("read_aloud", readReadAloud, .Default) else { return false }
        guard row.check("voice_id", WireAtom.readText, .Default) else { return false }
        guard row.check("speech_rate", WireAtom.readNumber, .Default) else { return false }
        guard row.check("wake_word_enabled", WireAtom.readFlag, .Default) else { return false }
        guard row.check("wake_phrase", WireAtom.readText, .Default) else { return false }
        guard row.check("auto_send_on_pause", WireAtom.readFlag, .Default) else { return false }
        guard row.check("follow_up_window_secs", WireAtom.readUint, .Default) else { return false }
        return true
    }

    private static func readVoicePlan(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("vad_id", WireAtom.readText, .Nullable) else { return false }
        guard row.check("kws_id", WireAtom.readText, .Nullable) else { return false }
        guard row.check("stt_id", WireAtom.readText, .Nullable) else { return false }
        guard row.check("tts_id", WireAtom.readText, .Nullable) else { return false }
        guard row.check("tts_strategy", readSpeechStrategy, .Required) else { return false }
        guard row.check("sequential_unload", WireAtom.readFlag, .Required) else { return false }
        guard row.check("total_download_bytes", WireAtom.readNatural, .Required) else { return false }
        return true
    }

    private static func readVoicePlatform(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "ios", "macos", "android": return true
        default: return false
        }
    }

    private static func readVoicePrepareSpokenInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("text", WireAtom.readText, .Required) else { return false }
        guard row.check("finish", WireAtom.readFlag, .Default) else { return false }
        guard row.check("previous", WireAtom.readText, .Maybe) else { return false }
        return true
    }

    private static func readVoicePrepareSpokenOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("cleaned", WireAtom.readText, .Required) else { return false }
        guard row.check("chunks", WireAtom.readText, .Required, true) else { return false }
        return true
    }

    private static func readVoicePreset(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("line", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readVoiceRole(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "vad", "kws", "stt", "tts": return true
        default: return false
        }
    }

    private static func readVoiceSettings(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("read_aloud", readReadAloud, .Required) else { return false }
        guard row.check("voice_id", WireAtom.readText, .Required) else { return false }
        guard row.check("speech_rate", WireAtom.readNumber, .Required) else { return false }
        guard row.check("wake_word_enabled", WireAtom.readFlag, .Required) else { return false }
        guard row.check("wake_phrase", WireAtom.readText, .Required) else { return false }
        guard row.check("auto_send_on_pause", WireAtom.readFlag, .Required) else { return false }
        guard row.check("follow_up_window_secs", WireAtom.readUint, .Required) else { return false }
        return true
    }

    private static func readWaitUntil(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("until", WireAtom.readMoment, .Required) else { return false }
        return true
    }

    private static func readWatchAuthOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("url", WireAtom.readNonempty, .Required) else { return false }
        guard row.check("headers", readTextMap, .Required) else { return false }
        return true
    }

    private static func readWeekAroundInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("day", WireAtom.readDay, .Required) else { return false }
        return true
    }

    private static func readWeekAroundOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("from", WireAtom.readMoment, .Required) else { return false }
        guard row.check("to", WireAtom.readMoment, .Required) else { return false }
        return true
    }

    private static func readWeekStart(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "monday", "sunday": return true
        default: return false
        }
    }

    private static func readWeekday(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday": return true
        default: return false
        }
    }

    private static func readWhoSetInput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("table", WireAtom.readText, .Required) else { return false }
        guard row.check("row", readRowOrHome, .Required) else { return false }
        guard row.check("column", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readWhoSetOutput(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("set_by", readSetBy, .Nullable) else { return false }
        return true
    }

    private static func readWhom(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("entity", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Nullable) else { return false }
        guard row.check("colour", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readWhomChoice(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readRowId, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        return true
    }

    private static func readWidgetPlacement(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("on", WireAtom.readFlag, .Required) else { return false }
        guard row.check("variant", WireAtom.readText, .Required) else { return false }
        guard row.check("size", readWidgetSize, .Required) else { return false }
        return true
    }

    private static func readWidgetSize(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "6x2", "12x1", "8x1", "6x1", "4x1", "3x1": return true
        default: return false
        }
    }

    private static func readWidgetSpec(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("id", WireAtom.readText, .Required) else { return false }
        guard row.check("name", WireAtom.readText, .Required) else { return false }
        guard row.check("app", WireAtom.readText, .Nullable) else { return false }
        guard row.check("variants", readVariantOption, .Required, true) else { return false }
        guard row.check("sizes", readSizeOption, .Required, true) else { return false }
        return true
    }

    private static func readWriteIntent(_ value: Any) -> Bool {
        guard let row = WireFields(value) else { return false }
        guard row.check("state", readWriteState, .Required) else { return false }
        guard row.check("source_id", WireAtom.readText, .Nullable) else { return false }
        return true
    }

    private static func readWriteState(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "to_write", "written": return true
        default: return false
        }
    }

    private static func readWritten(_ value: Any) -> Bool {
        guard let word = value as? String else { return false }
        switch word {
        case "written": return true
        default: return false
        }
    }
}
