// Generated from crates/commands/contract.json by scripts/contracts/clients.py --write.
package org.homefellow.app.core

import org.json.JSONObject

internal object WireModels {
    fun shape(operation: CoreOperation): WireShape = when (operation) {
        CoreOperation.AbandonRecovery -> WireShape(::readNoFields, ::readAfterAbandon)
        CoreOperation.AcknowledgeService -> WireShape(::readAcknowledgeService, ::readServiceAcknowledged)
        CoreOperation.AddChore -> WireShape(::readAddChoreInput, ::readDone)
        CoreOperation.AddContact -> WireShape(::readAddContact, ::readAddedContact)
        CoreOperation.AddEntity -> WireShape(::readAddEntity, ::readDone)
        CoreOperation.AddEvent -> WireShape(::readEventCreation, ::readEventAdded)
        CoreOperation.AddFile -> WireShape(::readAddFileInput, ::readDone)
        CoreOperation.AddList -> WireShape(::readAddListInput, ::readDone)
        CoreOperation.AddListItems -> WireShape(::readListAddition, ::readDone)
        CoreOperation.AddNote -> WireShape(::readAddNoteInput, ::readDone)
        CoreOperation.AddOtherName -> WireShape(::readAddOtherNameInput, ::readDone)
        CoreOperation.AddPerson -> WireShape(::readAddPersonInput, ::readAddPersonOutput)
        CoreOperation.AddPhotoCollection -> WireShape(::readAddPhotoCollection, ::readAddedPhotoCollection)
        CoreOperation.AddPhotoPick -> WireShape(::readPhotoPickForm, ::readAddedPhotoPick)
        CoreOperation.AddReward -> WireShape(::readAddRewardInput, ::readDone)
        CoreOperation.AddTodo -> WireShape(::readNewTodo, ::readAddedTodo)
        CoreOperation.AddUse -> WireShape(::readAddUseInput, ::readDone)
        CoreOperation.AddUses -> WireShape(::readAddUses, ::readDone)
        CoreOperation.AdmitNear -> WireShape(::readAdmitNearInput, ::readAdmitNearOutput)
        CoreOperation.Agenda -> WireShape(::readAgendaRequest, ::readAgenda)
        CoreOperation.AnswerQuestion -> WireShape(::readAnswerQuestion, ::readDone)
        CoreOperation.Ask -> WireShape(::readAskInput, ::readAskOutput)
        CoreOperation.AskChangesPolicy -> WireShape(::readNoFields, ::readKeptPolicy)
        CoreOperation.AskChat -> WireShape(::readAskChatInput, ::readAskChatOutput)
        CoreOperation.AskChats -> WireShape(::readNoFields, ::readAskChatsOutput)
        CoreOperation.AskConfirmProposal -> WireShape(::readConfirmCard, ::readCardSave)
        CoreOperation.AskDeleteChat -> WireShape(::readTurnInput, ::readAskDeleteChatOutput)
        CoreOperation.AskDismissProposal -> WireShape(::readCardTarget, ::readCardReply)
        CoreOperation.AskLogNote -> WireShape(::readAskLogNoteInput, ::readAskLogNoteOutput)
        CoreOperation.AskModel -> WireShape(::readNoFields, ::readChosenModel)
        CoreOperation.AskPause -> WireShape(::readNoFields, ::readAskPauseOutput)
        CoreOperation.AskReleaseModel -> WireShape(::readNoFields, ::readAskReleaseModelOutput)
        CoreOperation.AskSpeedCheck -> WireShape(::readAskSpeedCheckInput, ::readAskSpeedCheckOutput)
        CoreOperation.AskSpeedCheckState -> WireShape(::readNoFields, ::readAskSpeedCheckStateOutput)
        CoreOperation.AskStep -> WireShape(::readAskStepInput, ::readAskStep)
        CoreOperation.AskStop -> WireShape(::readTurnInput, ::readAnswered)
        CoreOperation.AskUndoProposal -> WireShape(::readCardTarget, ::readCardUndo)
        CoreOperation.AskWarm -> WireShape(::readAskWarmInput, ::readAskWarmOutput)
        CoreOperation.AskWarmStop -> WireShape(::readNoFields, ::readAskWarmStopOutput)
        CoreOperation.BackupInfo -> WireShape(::readBackupPath, ::readBackupInfoOutput)
        CoreOperation.BringBack -> WireShape(::readEntityInput, ::readDone)
        CoreOperation.CalendarWrites -> WireShape(::readNoFields, ::readCalendarWritesOutput)
        CoreOperation.Calendars -> WireShape(::readNoFields, ::readCalendarsOutput)
        CoreOperation.CancelNear -> WireShape(::readNoFields, ::readCancelNearOutput)
        CoreOperation.CarryOnWithoutCopy -> WireShape(::readNoFields, ::readAfterCopy)
        CoreOperation.ChangeChore -> WireShape(::readChangeChoreInput, ::readDone)
        CoreOperation.ChangeContact -> WireShape(::readChangeContact, ::readDone)
        CoreOperation.ChangeEntity -> WireShape(::readChangeEntityInput, ::readDone)
        CoreOperation.ChangeEvent -> WireShape(::readChangeEvent, ::readDone)
        CoreOperation.ChangeList -> WireShape(::readChangeListInput, ::readDone)
        CoreOperation.ChangeNote -> WireShape(::readChangeNoteInput, ::readDone)
        CoreOperation.ChangeOwnEvent -> WireShape(::readEditEvent, ::readDone)
        CoreOperation.ChangePhotoCollection -> WireShape(::readChangePhotoCollection, ::readDone)
        CoreOperation.ChangeReward -> WireShape(::readChangeRewardInput, ::readDone)
        CoreOperation.ChangeTodo -> WireShape(::readChangeTodo, ::readDone)
        CoreOperation.CheckScreenCode -> WireShape(::readCheckScreenCodeInput, ::readCheckScreenCodeOutput)
        CoreOperation.Choices -> WireShape(::readChoicesInput, ::readChoices)
        CoreOperation.Chores -> WireShape(::readChoresInput, ::readChoresOutput)
        CoreOperation.ClearTicked -> WireShape(::readClearTicked, ::readDone)
        CoreOperation.Colours -> WireShape(::readNoFields, ::readColoursOutput)
        CoreOperation.ContactGet -> WireShape(::readContactGet, ::readContact)
        CoreOperation.ContactsExportCsv -> WireShape(::readCsvExport, ::readCsvExported)
        CoreOperation.ContactsImportCsv -> WireShape(::readCsvImport, ::readCsvImported)
        CoreOperation.ContactsList -> WireShape(::readContactsFilter, ::readContacts)
        CoreOperation.ContactsPreviewCsv -> WireShape(::readCsvImport, ::readCsvPreview)
        CoreOperation.CopyHash -> WireShape(::readBackupPath, ::readCopyHashOutput)
        CoreOperation.CopyLimits -> WireShape(::readNoFields, ::readCopyLimitsOutput)
        CoreOperation.CopyRead -> WireShape(::readCopyReadInput, ::readCopyReadOutput)
        CoreOperation.CopyWrite -> WireShape(::readCopyWriteInput, ::readCopyWriteOutput)
        CoreOperation.DeleteEntity -> WireShape(::readEntityInput, ::readDone)
        CoreOperation.DetailChoices -> WireShape(::readDetailChoicesInput, ::readChoices)
        CoreOperation.DetailsFor -> WireShape(::readDetailsFor, ::readDetailFields)
        CoreOperation.DeviceSettings -> WireShape(::readDeviceSettingsInput, ::readDeviceSettingsOutput)
        CoreOperation.Devices -> WireShape(::readNoFields, ::readDevicesOutput)
        CoreOperation.Due -> WireShape(::readDueInput, ::readDueRows)
        CoreOperation.EditEntity -> WireShape(::readEditEntity, ::readDone)
        CoreOperation.EditListItem -> WireShape(::readEditListItem, ::readDone)
        CoreOperation.EntityPage -> WireShape(::readEntityPageRequest, ::readEntityPage)
        CoreOperation.Event -> WireShape(::readOccurrenceInput, ::readEventOutput)
        CoreOperation.EventTodos -> WireShape(::readEventTasks, ::readEventTodosOutput)
        CoreOperation.EventWritten -> WireShape(::readEventWrittenInput, ::readEventWrittenOutput)
        CoreOperation.Events -> WireShape(::readNoFields, ::readEventsOutput)
        CoreOperation.FetchFile -> WireShape(::readFileRequest, ::readFetchFileOutput)
        CoreOperation.FetchFiles -> WireShape(::readNoFields, ::readFetchedFiles)
        CoreOperation.FilePath -> WireShape(::readFileRequest, ::readFilePathOutput)
        CoreOperation.FilesOwed -> WireShape(::readNoFields, ::readFilesOwedOutput)
        CoreOperation.Find -> WireShape(::readFindInput, ::readFindOutput)
        CoreOperation.ForgetHousehold -> WireShape(::readForgetHouseholdInput, ::readDeviceStatus)
        CoreOperation.GiveReward -> WireShape(::readGiveReward, ::readDone)
        CoreOperation.GoneReasons -> WireShape(::readGoneReasonsInput, ::readGoneReasonsOutput)
        CoreOperation.GuidedQuestions -> WireShape(::readReadQuestions, ::readGuidedQuestions)
        CoreOperation.History -> WireShape(::readHistoryInput, ::readHistoryOutput)
        CoreOperation.HomeLists -> WireShape(::readNoFields, ::readHomeListsOutput)
        CoreOperation.Household -> WireShape(::readNoFields, ::readHouseholdViewReply)
        CoreOperation.HubAskPoll -> WireShape(::readHubPoll, ::readHubAskJob, null, true)
        CoreOperation.HubAskStart -> WireShape(::readHubQuestion, ::readHubAskJob, null, true)
        CoreOperation.HubPhotoAlbums -> WireShape(::readHub, ::readHubPhotoAlbumsOutput)
        CoreOperation.HubPhotoAsset -> WireShape(::readHubAsset, ::readHubPhotoAssetOutput)
        CoreOperation.HubPhotoFeed -> WireShape(::readHubAlbum, ::readHubPhotoFeed)
        CoreOperation.HubPhotoPeople -> WireShape(::readHub, ::readHubPhotoPeopleReply)
        CoreOperation.HubPhotoSearch -> WireShape(::readHubSearch, ::readHubPhotoSearchReply)
        CoreOperation.Invite -> WireShape(::readInviteInput, ::readInviteOutput, "invite")
        CoreOperation.Join -> WireShape(::readJoinInput, ::readAfterJoin)
        CoreOperation.JoinNear -> WireShape(::readJoinNearInput, ::readAfterCopy)
        CoreOperation.KeptHouseholds -> WireShape(::readNoFields, ::readKeptHouseholdsOutput)
        CoreOperation.Label -> WireShape(::readLabelInput, ::readLabelOutput)
        CoreOperation.LikelyCalendarMatches -> WireShape(::readLikelyCalendarMatchesInput, ::readLikelyCalendarMatchesOutput)
        CoreOperation.LinkLocalCalendar -> WireShape(::readCalendarLink, ::readCalendarLink)
        CoreOperation.List -> WireShape(::readListInput, ::readListOutput)
        CoreOperation.Lists -> WireShape(::readNoFields, ::readListsOutput)
        CoreOperation.LoadBackup -> WireShape(::readLoadBackupInput, ::readAfterBackup)
        CoreOperation.LoadNear -> WireShape(::readBackupPath, ::readAfterCopy)
        CoreOperation.Lookup -> WireShape(::readLookupInput, ::readLookupOutput)
        CoreOperation.Lookups -> WireShape(::readNoFields, ::readLookupsOutput)
        CoreOperation.MakeNeeding -> WireShape(::readMakeNeedingInput, ::readUndoReceipt)
        CoreOperation.MarkGone -> WireShape(::readMarkGoneInput, ::readDone)
        CoreOperation.MergePeople -> WireShape(::readMergePeople, ::readPeopleMerged)
        CoreOperation.MissingFiles -> WireShape(::readNoFields, ::readMissingFilesOutput)
        CoreOperation.NearAmIIn -> WireShape(::readNoFields, ::readNearAmIInOutput)
        CoreOperation.NearCheck -> WireShape(::readNearCheckInput, ::readNearCheckOutput)
        CoreOperation.NearConfirmation -> WireShape(::readNearConfirmationInput, ::readNearConfirmationOutput)
        CoreOperation.NearFiles -> WireShape(::readNearFilesInput, ::readNearFilesOutput)
        CoreOperation.NearFilesNotHeld -> WireShape(::readNearFilesNotHeldInput, ::readNearFilesNotHeldOutput)
        CoreOperation.NearHello -> WireShape(::readNearHelloInput, ::readNearHelloOutput)
        CoreOperation.NearJoined -> WireShape(::readNearJoinedInput, ::readNearJoinedOutput)
        CoreOperation.NotNeeded -> WireShape(::readTodoInput, ::readDone)
        CoreOperation.Notes -> WireShape(::readEntityInput, ::readNotesOutput)
        CoreOperation.NotificationPlan -> WireShape(::readNotificationPlanInput, ::readNotificationPlanOutput)
        CoreOperation.NotificationsScheduled -> WireShape(::readNotificationsScheduledInput, ::readNotificationsScheduledOutput)
        CoreOperation.OtherNames -> WireShape(::readEntityInput, ::readOtherNamesOutput)
        CoreOperation.PhotoCollection -> WireShape(::readReadPhotoCollection, ::readPhotoCollectionPage)
        CoreOperation.PhotoCollections -> WireShape(::readPhotoCollectionsFilter, ::readPhotoCollections)
        CoreOperation.Ping -> WireShape(::readNoFields, ::readPingOutput)
        CoreOperation.PlanAppliance -> WireShape(::readPlanAppliance, ::readAppliancePlan)
        CoreOperation.PlanRegistration -> WireShape(::readPlanRegistration, ::readRegistrationPlan)
        CoreOperation.Recover -> WireShape(::readRecoveryInput, ::readAfterJoin)
        CoreOperation.RecoveryChangeSeen -> WireShape(::readNoFields, ::readRecoveryChangeSeenOutput)
        CoreOperation.RecoveryMade -> WireShape(::readNoFields, ::readRecoveryMadeOutput)
        CoreOperation.RecoveryShown -> WireShape(::readNoFields, ::readRecoveryShownOutput)
        CoreOperation.RecoveryWords -> WireShape(::readNoFields, ::readRecoveryWordsOutput)
        CoreOperation.Remove -> WireShape(::readRemoveInput, ::readAfterRemoval)
        CoreOperation.RemoveChore -> WireShape(::readRemoveChoreInput, ::readDone)
        CoreOperation.RemoveContact -> WireShape(::readRemoveContact, ::readDone)
        CoreOperation.RemoveDetail -> WireShape(::readRemoveDetailInput, ::readDone)
        CoreOperation.RemoveEvent -> WireShape(::readEventRef, ::readDone)
        CoreOperation.RemoveEventFor -> WireShape(::readEventWithPerson, ::readDone)
        CoreOperation.RemoveList -> WireShape(::readRemoveList, ::readDone)
        CoreOperation.RemoveListItem -> WireShape(::readRemoveListItem, ::readDone)
        CoreOperation.RemoveNote -> WireShape(::readRemoveNoteInput, ::readDone)
        CoreOperation.RemoveOtherName -> WireShape(::readRowInput, ::readDone)
        CoreOperation.RemoveOwnEvent -> WireShape(::readEventRef, ::readDone)
        CoreOperation.RemovePhotoCollection -> WireShape(::readRemovePhotoCollection, ::readDone)
        CoreOperation.RemovePhotoPick -> WireShape(::readRemovePhotoPick, ::readDone)
        CoreOperation.RemoveReward -> WireShape(::readRemoveRewardInput, ::readDone)
        CoreOperation.RemoveService -> WireShape(::readRemoveService, ::readServiceReceipt)
        CoreOperation.RemoveTodo -> WireShape(::readRemoveTodo, ::readDone)
        CoreOperation.RemoveUse -> WireShape(::readRowInput, ::readDone)
        CoreOperation.Reopen -> WireShape(::readTodoInput, ::readDone)
        CoreOperation.RestockSupply -> WireShape(::readRestockSupply, ::readDone)
        CoreOperation.SaveList -> WireShape(::readSaveList, ::readDone)
        CoreOperation.SaveService -> WireShape(::readSaveService, ::readServiceReceipt)
        CoreOperation.SendFiles -> WireShape(::readNoFields, ::readSentFiles)
        CoreOperation.ServiceDelivery -> WireShape(::readReviewService, ::readServiceDelivery)
        CoreOperation.SetAskChangesPolicy -> WireShape(::readSetAskChangesPolicyInput, ::readKeptPolicy)
        CoreOperation.SetAskModel -> WireShape(::readSetAskModelInput, ::readChosenModel)
        CoreOperation.SetCalendarWhose -> WireShape(::readSetCalendarWhoseInput, ::readUndoReceipt)
        CoreOperation.SetCardYear -> WireShape(::readCardYearForm, ::readDone)
        CoreOperation.SetClockOffset -> WireShape(::readSetClockOffsetInput, ::readSetClockOffsetOutput)
        CoreOperation.SetColour -> WireShape(::readSetColourInput, ::readDone)
        CoreOperation.SetContactTags -> WireShape(::readSetContactTags, ::readDone)
        CoreOperation.SetDetail -> WireShape(::readSetDetailInput, ::readDone)
        CoreOperation.SetDevicePerson -> WireShape(::readSetDevicePersonInput, ::readSetDevicePersonOutput)
        CoreOperation.SetDeviceSettings -> WireShape(::readSetDeviceSettingsInput, ::readDone)
        CoreOperation.SetDeviceType -> WireShape(::readSetDeviceTypeInput, ::readSetDeviceTypeOutput)
        CoreOperation.SetEventFor -> WireShape(::readEventWithPerson, ::readEventFor)
        CoreOperation.SetEventKind -> WireShape(::readSetEventKindInput, ::readDone)
        CoreOperation.SetEventNote -> WireShape(::readSetEventNoteInput, ::readDone)
        CoreOperation.SetEventWhom -> WireShape(::readSetEventWhomInput, ::readDone)
        CoreOperation.SetFreeDetail -> WireShape(::readSetFreeDetailInput, ::readDone)
        CoreOperation.SetHousehold -> WireShape(::readSetHousehold, ::readDone)
        CoreOperation.SetHouseholdApp -> WireShape(::readSetHouseholdAppInput, ::readDone)
        CoreOperation.SetKeySync -> WireShape(::readSetKeySyncInput, ::readSetKeySyncOutput)
        CoreOperation.SetNewEventsCalendar -> WireShape(::readSetNewEventsCalendarInput, ::readUndoReceipt)
        CoreOperation.SetNodeSettings -> WireShape(::readSetNodeSettingsInput, ::readDone)
        CoreOperation.SetNote -> WireShape(::readSetNoteInput, ::readUndoReceipt)
        CoreOperation.SetOffline -> WireShape(::readSetOfflineInput, ::readSetOfflineOutput)
        CoreOperation.SetPhoto -> WireShape(::readSetPhotoInput, ::readDone)
        CoreOperation.SetPrivate -> WireShape(::readSetPrivateInput, ::readDone)
        CoreOperation.SetRecovery -> WireShape(::readSetRecoveryInput, ::readSetRecoveryOutput, "words")
        CoreOperation.SetRulesVersion -> WireShape(::readSetRulesVersionInput, ::readSetRulesVersionOutput)
        CoreOperation.SetScreenCalendar -> WireShape(::readSetScreenCalendarInput, ::readDone)
        CoreOperation.SetScreenCode -> WireShape(::readSetScreenCodeInput, ::readDone)
        CoreOperation.SetShownAs -> WireShape(::readSetShownAsInput, ::readUndoReceipt)
        CoreOperation.SetTiming -> WireShape(::readSetTimingInput, ::readTimingSaved)
        CoreOperation.SetTitle -> WireShape(::readSetTitleInput, ::readUndoReceipt)
        CoreOperation.SetTodayBoard -> WireShape(::readSetTodayBoardInput, ::readDone)
        CoreOperation.SetTodoAbout -> WireShape(::readSetTodoAboutInput, ::readDone)
        CoreOperation.SetVoiceSettings -> WireShape(::readSetVoiceSettingsInput, ::readSelectedVoice)
        CoreOperation.SetWake -> WireShape(::readSetWakeInput, ::readAfterWake)
        CoreOperation.ShownAs -> WireShape(::readShownAsInput, ::readShownAsOutput)
        CoreOperation.Skip -> WireShape(::readSkipTodo, ::readCompletedTodo)
        CoreOperation.Snapshot -> WireShape(::readSnapshotInput, ::readSnapshotOutput)
        CoreOperation.Start -> WireShape(::readStartInput, ::readAfterStart)
        CoreOperation.Status -> WireShape(::readNoFields, ::readDeviceStatus)
        CoreOperation.Sync -> WireShape(::readSyncInput, ::readSyncOutput)
        CoreOperation.TakeBackStar -> WireShape(::readTakeBackStar, ::readDone)
        CoreOperation.TakeBackTick -> WireShape(::readTakeBackTickInput, ::readDone)
        CoreOperation.TakeCalendarReading -> WireShape(::readTakeCalendarReadingInput, ::readCalendarTaken)
        CoreOperation.TakeNearFile -> WireShape(::readBackupPath, ::readTakeNearFileOutput)
        CoreOperation.TakeOverCalendar -> WireShape(::readTakeOverCalendarInput, ::readUndoReceipt)
        CoreOperation.TestAskModel -> WireShape(::readTestAskModelInput, ::readTestAskModelOutput)
        CoreOperation.TestAskModelResult -> WireShape(::readTestAskModelResultInput, ::readModelTest)
        CoreOperation.Tick -> WireShape(::readTickTodo, ::readCompletedTodo)
        CoreOperation.TickChore -> WireShape(::readTickChore, ::readDone)
        CoreOperation.TickListItem -> WireShape(::readTickListItem, ::readDone)
        CoreOperation.TieAppointment -> WireShape(::readTieAppointmentInput, ::readDone)
        CoreOperation.Today -> WireShape(::readTodayInput, ::readDueRows)
        CoreOperation.TodayBoard -> WireShape(::readTodayBoardInput, ::readTodayBoardOutput)
        CoreOperation.Todo -> WireShape(::readReadTask, ::readTodoOutput)
        CoreOperation.Todos -> WireShape(::readNoFields, ::readTodosOutput)
        CoreOperation.TogglePhotoVote -> WireShape(::readTogglePhotoVote, ::readPhotoVoted)
        CoreOperation.TryOpenBundle -> WireShape(::readTryOpenBundleInput, ::readTryOpenBundleOutput)
        CoreOperation.Undo -> WireShape(::readUndo, ::readUndone)
        CoreOperation.UndoOnScreen -> WireShape(::readUndoOnScreen, ::readDone)
        CoreOperation.UnlinkLocalCalendar -> WireShape(::readCalendarRef, ::readCalendarRef)
        CoreOperation.VoiceCatalog -> WireShape(::readVoiceCatalogInput, ::readVoiceCatalogOutput)
        CoreOperation.VoiceKeyterms -> WireShape(::readNoFields, ::readVoiceKeytermsOutput)
        CoreOperation.VoicePrepareSpoken -> WireShape(::readVoicePrepareSpokenInput, ::readVoicePrepareSpokenOutput)
        CoreOperation.VoiceSettings -> WireShape(::readNoFields, ::readSelectedVoice)
        CoreOperation.WatchAuth -> WireShape(::readNoFields, ::readWatchAuthOutput)
        CoreOperation.WeekAround -> WireShape(::readWeekAroundInput, ::readWeekAroundOutput)
        CoreOperation.WhoSet -> WireShape(::readWhoSetInput, ::readWhoSetOutput)
        CoreOperation.WriteBackup -> WireShape(::readBackupPath, ::readBackupReceipt)
    }

    private fun readAcknowledgeService(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("delivery", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readActionProposal(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("domain", ::readProposalDomain, Presence.Required)) return false
        if (!row.check("op", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("is_additive", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("confirm_label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("details", ::readProposalField, Presence.Legacy, true)) return false
        if (!row.check("status", ::readProposalStatus, Presence.Required)) return false
        if (!row.check("edit_fields", ::readCardInput, Presence.Legacy, true)) return false
        if (!row.check("payload", ::readProposalData, Presence.Required)) return false
        return true
    }

    private fun readAddChoreInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chore", ::readNewChore, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readAddContact(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", ::readNewContact, Presence.Required)) return false
        return true
    }

    private fun readAddEntity(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", ::readNewEntity, Presence.Required)) return false
        if (!row.check("with", ::readAddedWith, Presence.Maybe)) return false
        return true
    }

    private fun readAddFileInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readText, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readAddListInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readAddNoteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("text", WireAtom::readText, Presence.Required)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readAddOtherNameInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readAddPersonInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readAddPersonOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("person", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Nullable)) return false
        return true
    }

    private fun readAddPhotoCollection(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collection", ::readNewPhotoCollection, Presence.Required)) return false
        return true
    }

    private fun readAddRewardInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("reward", ::readNewReward, Presence.Required)) return false
        if (!row.check("previous", WireAtom::readRevision, Presence.Maybe)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readAddUseInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("provider", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("job", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readAddUses(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("provider", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("job", WireAtom::readText, Presence.Required)) return false
        if (!row.check("entities", ::readSubject, Presence.Required, true)) return false
        return true
    }

    private fun readAddedContact(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAddedPhotoCollection(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collection", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAddedPhotoPick(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("pick", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAddedTodo(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAddedWith(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("appliance", ::readApplianceReview, Presence.Maybe)) return false
        if (!row.check("id", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("details", ::readDetailMap, Presence.Default)) return false
        if (!row.check("looks_after", ::readNewUse, Presence.Default, true)) return false
        if (!row.check("todos", ::readNewTodo, Presence.Default, true)) return false
        return true
    }

    private fun readAdmission(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("person", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("device_name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("device_type", ::readDeviceType, Presence.Maybe)) return false
        if (!row.check("person_later", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readAdmitNearInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("hello", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("secret", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("adult", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("path", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readAdmitNearOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("length", WireAtom::readPositive, Presence.Required)) return false
        if (!row.check("sha256", WireAtom::readDigest, Presence.Required)) return false
        if (!row.check("position", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("records", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("invite_sealed", WireAtom::readNonempty, Presence.Nullable)) return false
        return true
    }

    private fun readAfterAbandon(value: Any): Boolean {
        if (!readDeviceStatus(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("abandoned_household", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("still_listed", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAfterBackup(value: Any): Boolean {
        if (!readDeviceStatus(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("position", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("added", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readAfterCopy(value: Any): Boolean {
        if (!readDeviceStatus(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("sync_stopped", ::readSyncStop, Presence.Nullable)) return false
        if (!row.check("events", ::readSyncNotice, Presence.Required, true)) return false
        return true
    }

    private fun readAfterJoin(value: Any): Boolean {
        if (!readDeviceStatus(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("sync_stopped", ::readSetupStop, Presence.Maybe)) return false
        if (!row.check("events", ::readSyncNotice, Presence.Optional, true)) return false
        return true
    }

    private fun readAfterRemoval(value: Any): Boolean {
        if (!readDeviceStatus(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("removed", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("events", ::readSyncNotice, Presence.Required, true)) return false
        return true
    }

    private fun readAfterStart(value: Any): Boolean {
        if (!readDeviceStatus(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("sync_stopped", ::readSetupStop, Presence.Nullable)) return false
        return true
    }

    private fun readAfterWake(value: Any): Boolean {
        if (!readDeviceStatus(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("events", ::readSyncNotice, Presence.Required, true)) return false
        return true
    }

    private fun readAgenda(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("agenda", ::readAgendaDetails, Presence.Required)) return false
        return true
    }

    private fun readAgendaCalendar(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("whose", ::readWhom, Presence.Nullable)) return false
        if (!row.check("busy_owner", ::readWhom, Presence.Nullable)) return false
        if (!row.check("busy_only", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readAgendaDetails(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("zone", WireAtom::readText, Presence.Required)) return false
        if (!row.check("zone_known", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("items", ::readAgendaItem, Presence.Required, true)) return false
        if (!row.check("cut_short", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("cut_short_because", ::readCutShort, Presence.Required, true)) return false
        if (!row.check("not_worked_out", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("week_starts", ::readWeekStart, Presence.Required)) return false
        return true
    }

    private fun readAgendaItem(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("occurrence", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("starts_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("ends_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("starts", ::readEventStart, Presence.Required)) return false
        if (!row.check("ends", ::readEventStart, Presence.Required)) return false
        if (!row.check("all_day", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("place", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("calendar", ::readAgendaCalendar, Presence.Nullable)) return false
        if (!row.check("for_whom", ::readWhom, Presence.Required, true)) return false
        if (!row.check("for_whom_from_calendar", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("note", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("status", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("gone", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("made_by", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("repeats", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("moved", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("repeat_problem", ::readRepeatProblem, Presence.Nullable)) return false
        if (!row.check("zone_not_known", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("repeat_rule", ::readRepeatRule, Presence.Nullable)) return false
        if (!row.check("calendar_notes", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("calendar_notes_cut", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readAgendaRequest(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("from", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("to", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("include_cancelled", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("include_gone", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("for_display", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readAnimalFields(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("breed", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("born", WireAtom::readPartialDate, Presence.Maybe)) return false
        return true
    }

    private fun readAnswerQuestion(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("question", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("answer", ::readGuidedAnswer, Presence.Required)) return false
        if (!row.check("place", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Maybe)) return false
        return true
    }

    private fun readAnswered(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("line", ::readChatLine, Presence.Required)) return false
        return true
    }

    private fun readAppSurfaces(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readSurface)
    }

    private fun readAppSwitches(value: Any): Boolean {
        return WireAtom.readDictionary(value, WireAtom::readFlag)
    }

    private fun readApplianceChoices(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("last", ::readCareHistory, Presence.Maybe)) return false
        if (!row.check("filter_months", WireAtom::readUint, Presence.Maybe)) return false
        if (!row.check("monthly_tests", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readApplianceFields(value: Any): Boolean {
        if (!readProductFields(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("serial", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("location", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("installed", WireAtom::readPartialDate, Presence.Maybe)) return false
        if (!row.check("warranty_until", WireAtom::readDay, Presence.Maybe)) return false
        return true
    }

    private fun readAppliancePlan(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("state", ::readCareState, Presence.Required)) return false
        if (!row.check("tasks", ::readPlannedReminder, Presence.Required, true)) return false
        return true
    }

    private fun readApplianceReview(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("choices", ::readApplianceChoices, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        return true
    }

    private fun readApplianceTask(value: Any): Boolean {
        return when (value) {
            "air_filter", "water_filter", "batteries", "alarm_test", "flush" -> true
            else -> false
        }
    }

    private fun readApplied(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry_id", ::readEntryOrEmpty, Presence.Required)) return false
        if (!row.check("auto", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readAreaGuide(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("areas", ::readPanelMap, Presence.Required)) return false
        if (!row.check("filter_units", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("bookmark_areas", ::readBookmarks, Presence.Required)) return false
        return true
    }

    private fun readAreaPanel(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("visible", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("rows", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("suggestions", ::readSuggestion, Presence.Required, true)) return false
        return true
    }

    private fun readAskChatInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chat", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAskChatOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("lines", ::readChatLine, Presence.Required, true)) return false
        if (!row.check("waiting", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("working", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readAskChatsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chats", ::readChatSummary, Presence.Required, true)) return false
        return true
    }

    private fun readAskDeleteChatOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("deleted", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAskInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("question", WireAtom::readText, Presence.Required)) return false
        if (!row.check("chat", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readAskLogNoteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("models_folder", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("note", ::readMetricMap, Presence.Required)) return false
        return true
    }

    private fun readAskLogNoteOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kept", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readAskOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chat", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("turn", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readAskPauseOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("paused", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readAskReleaseModelOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("released", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readAskSpeedCheckInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("models_folder", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("files", WireAtom::readText, Presence.Maybe, true)) return false
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        return true
    }

    private fun readAskSpeedCheckOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("started", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readAskSpeedCheckStateOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("running", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("done", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("total", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readAskStage(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("doing")) {
            "loading" -> readNoFields(value)
            "reading" -> readReadingStage(value)
            "thinking" -> readCountingStage(value)
            "writing" -> readCountingStage(value)
            else -> false
        }
    }

    private fun readAskStep(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("state")) {
            "working" -> readAskWorking(value)
            "done" -> readAnswered(value)
            else -> false
        }
    }

    private fun readAskStepInput(value: Any): Boolean {
        if (!readTurnInput(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("models_folder", WireAtom::readNonempty, Presence.Maybe)) return false
        return true
    }

    private fun readAskWarmInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("models_folder", WireAtom::readNonempty, Presence.Maybe)) return false
        return true
    }

    private fun readAskWarmOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("warming", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readAskWarmStopOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("stopped", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readAskWorking(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("looked_up", ::readLookupEvidence, Presence.Required, true)) return false
        if (!row.check("partial", WireAtom::readText, Presence.Required)) return false
        if (!row.check("stage", ::readAskStage, Presence.Nullable)) return false
        if (!row.check("running", ::readLookupEvidence, Presence.Required, true)) return false
        return true
    }

    private fun readAssignedColour(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("colour", WireAtom::readText, Presence.Required)) return false
        if (!row.check("picked", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readBackupCoverage(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("complete", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("unconfirmed", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("omitted", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("gaps", WireAtom::readGap, Presence.Required, true)) return false
        if (!row.check("waiting_for_copy", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("list_version", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("key_number", WireAtom::readUint, Presence.Required)) return false
        if (!row.check("recovery_signed", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("current_key", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("maker_belongs", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("refresh", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("photos", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("device_data", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readBackupInfoOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("made_by", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("made_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("position", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("maker_belongs", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("this_household", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("current_key", WireAtom::readFlag, Presence.Legacy)) return false
        if (!row.check("recovery_signed", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readBackupPath(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readBackupReceipt(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readText, Presence.Required)) return false
        if (!row.check("length", WireAtom::readPositive, Presence.Required)) return false
        if (!row.check("sha256", WireAtom::readDigest, Presence.Legacy)) return false
        if (!row.check("position", WireAtom::readNatural, Presence.Legacy)) return false
        if (!row.check("records", WireAtom::readNatural, Presence.Legacy)) return false
        if (!row.check("coverage", ::readBackupCoverage, Presence.Legacy)) return false
        return true
    }

    private fun readBeforeEvent(value: Any): Boolean {
        if (!readTimingOffset(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("occurrence", ::readEventStart, Presence.Maybe)) return false
        return true
    }

    private fun readBeforeTodo(value: Any): Boolean {
        if (!readTimingOffset(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readBooking(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        return true
    }

    private fun readBookmarks(value: Any): Boolean {
        return WireAtom.readDictionary(value, WireAtom::readNonempty)
    }

    private fun readCalendarInfo(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("whose", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("account", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("sent_by", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("sent_here", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("sender_removed", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("shown_as", ::readShownAs, Presence.Nullable)) return false
        if (!row.check("read_from", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("read_to", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("read_at", WireAtom::readMoment, Presence.Nullable)) return false
        if (!row.check("key", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readCalendarLink(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("key", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readCalendarMatch(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("key", WireAtom::readText, Presence.Required)) return false
        if (!row.check("restore_from", WireAtom::readRowId, Presence.Optional)) return false
        return true
    }

    private fun readCalendarReading(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", ::readReadCalendar, Presence.Required)) return false
        if (!row.check("from", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("to", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("permission", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("finished", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("from_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("to_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("part", ::readReadPart, Presence.Maybe)) return false
        if (!row.check("events", ::readReadEvent, Presence.Optional, true)) return false
        return true
    }

    private fun readCalendarRef(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readCalendarRow(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("whose", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("account", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("sent_by", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("shown_as", ::readShownAs, Presence.Nullable)) return false
        if (!row.check("read_from", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("read_to", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("read_at", WireAtom::readMoment, Presence.Nullable)) return false
        if (!row.check("gone", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("key", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readCalendarTaken(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("new_calendar", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("taken", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("judged", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("entries", WireAtom::readEntryId, Presence.Required, true)) return false
        if (!row.check("events", ::readEventMatch, Presence.Required, true)) return false
        if (!row.check("gone", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("repeated", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("skips_not_judged", ::readSkipsNotJudged, Presence.Required, true)) return false
        return true
    }

    private fun readCalendarWrite(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("calendar_key", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("link", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("starts", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("ends", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("all_day", WireAtom::readFlag, Presence.Nullable)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("repeats", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("place", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readCalendarWritesOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("writes", ::readCalendarWrite, Presence.Required, true)) return false
        return true
    }

    private fun readCalendarsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendars", ::readCalendarInfo, Presence.Required, true)) return false
        return true
    }

    private fun readCancelNearOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("cancelled", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readCardDay(value: Any): Boolean {
        return when (value) {
            "day" -> true
            else -> false
        }
    }

    private fun readCardEmail(value: Any): Boolean {
        return when (value) {
            "email" -> true
            else -> false
        }
    }

    private fun readCardInput(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("key")) {
            "title" -> readEditTitle(value)
            "notes" -> readEditNotes(value)
            "starts" -> readEditTime(value)
            "ends" -> readEditEnd(value)
            "place" -> readEditTitle(value)
            "due" -> readEditDay(value)
            "items" -> readEditItems(value)
            "name" -> readEditTitle(value)
            "text" -> readEditNotes(value)
            "label" -> readEditTitle(value)
            "street1" -> readEditTitle(value)
            "phone" -> readEditPhone(value)
            "email" -> readEditEmail(value)
            else -> false
        }
    }

    private fun readCardItems(value: Any): Boolean {
        return when (value) {
            "items" -> true
            else -> false
        }
    }

    private fun readCardLabel(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("label", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readCardPhone(value: Any): Boolean {
        return when (value) {
            "phone" -> true
            else -> false
        }
    }

    private fun readCardReply(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("proposal", ::readActionProposal, Presence.Required)) return false
        return true
    }

    private fun readCardSave(value: Any): Boolean {
        if (!readCardReply(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("done", ::readSavedChange, Presence.Required)) return false
        return true
    }

    private fun readCardTarget(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chat", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("message", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("proposal", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readCardTime(value: Any): Boolean {
        return when (value) {
            "event_time" -> true
            else -> false
        }
    }

    private fun readCardUndo(value: Any): Boolean {
        if (!readCardReply(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("undoes", WireAtom::readEntryId, Presence.Required)) return false
        return true
    }

    private fun readCardYear(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("year", WireAtom::readText, Presence.Required)) return false
        if (!row.check("include", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("sent_on", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("received_on", WireAtom::readDay, Presence.Nullable)) return false
        return true
    }

    private fun readCardYearChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("include", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("sent_on", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("received_on", WireAtom::readDay, Presence.Maybe)) return false
        return true
    }

    private fun readCardYearForm(value: Any): Boolean {
        if (!readCardYearChange(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("year", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readCareHistory(value: Any): Boolean {
        return when (value) {
            "this_month", "one_to_three", "three_to_six", "this_year", "last_year", "longer", "never", "unknown" -> true
            else -> false
        }
    }

    private fun readCareReason(value: Any): Boolean {
        return when (value) {
            "estimate", "unknown", "due_soon", "monthly_test" -> true
            else -> false
        }
    }

    private fun readCareState(value: Any): Boolean {
        return when (value) {
            "planned", "off", "unanswered", "no_filter", "sealed", "no_tank", "unsupported" -> true
            else -> false
        }
    }

    private fun readChangeChoreInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chore", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("change", ::readChoreChange, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readChangeContact(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("change", ::readContactChange, Presence.Required)) return false
        return true
    }

    private fun readChangeEntityInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("change", ::readEntityChange, Presence.Required)) return false
        return true
    }

    private fun readChangeEvent(value: Any): Boolean {
        if (!readEventFields(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readChangeListInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("list", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readChangeMode(value: Any): Boolean {
        return when (value) {
            "confirm_all", "auto_add" -> true
            else -> false
        }
    }

    private fun readChangeNoteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("note", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("text", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Maybe)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Maybe)) return false
        return true
    }

    private fun readChangePhotoCollection(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collection", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("change", ::readPhotoCollectionChange, Presence.Required)) return false
        return true
    }

    private fun readChangePolicy(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("mode", ::readChangeMode, Presence.Default)) return false
        if (!row.check("domain_overrides", ::readModeMap, Presence.Default)) return false
        return true
    }

    private fun readChangeRewardInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("reward", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readChangeTodo(value: Any): Boolean {
        if (!readTodoInput(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("change", ::readTodoChange, Presence.Required)) return false
        return true
    }

    private fun readChatAbout(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readText, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readChatLine(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("speaker", ::readSpeaker, Presence.Required)) return false
        if (!row.check("text", WireAtom::readText, Presence.Required)) return false
        if (!row.check("at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("looked_up", ::readLookupEvidence, Presence.Required, true)) return false
        if (!row.check("proposals", ::readActionProposal, Presence.Optional, true)) return false
        if (!row.check("ending", ::readEnding, Presence.Nullable)) return false
        if (!row.check("timings", WireAtom::readText, Presence.Optional)) return false
        return true
    }

    private fun readChatSummary(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("started_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("last_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("about", ::readChatAbout, Presence.Required, true)) return false
        if (!row.check("days", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("questions", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readCheckScreenCodeInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("code", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readCheckScreenCodeOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("right", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readChildChores(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("child", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("picture", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("chores", ::readChoreToday, Presence.Required, true)) return false
        if (!row.check("left", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("goal", ::readRewardGoal, Presence.Nullable)) return false
        return true
    }

    private fun readChoice(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readChoices(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("choices", ::readChoice, Presence.Required, true)) return false
        return true
    }

    private fun readChoicesInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("table", WireAtom::readText, Presence.Required)) return false
        if (!row.check("column", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readChore(value: Any): Boolean {
        if (!readChoreDetail(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("for_whom", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readChoreChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("days", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("for_whom", WireAtom::readRowId, Presence.Maybe, true)) return false
        return true
    }

    private fun readChoreDetail(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Required)) return false
        if (!row.check("days", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Required)) return false
        return true
    }

    private fun readChoreTick(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        if (!row.check("at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("screen", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("device", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Required)) return false
        return true
    }

    private fun readChoreToday(value: Any): Boolean {
        if (!readChoreDetail(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chore", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("done", ::readChoreTick, Presence.Nullable)) return false
        return true
    }

    private fun readChoresDay(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("on", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("children", ::readChildChores, Presence.Required, true)) return false
        if (!row.check("family", ::readRewardGoal, Presence.Nullable)) return false
        if (!row.check("chores", ::readChore, Presence.Required, true)) return false
        return true
    }

    private fun readChoresInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("on", WireAtom::readDay, Presence.Required)) return false
        return true
    }

    private fun readChoresOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chores", ::readChoresDay, Presence.Required)) return false
        return true
    }

    private fun readChosenModel(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("model", ::readModelSetting, Presence.Nullable)) return false
        return true
    }

    private fun readClearTicked(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("list", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readColourMap(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readAssignedColour)
    }

    private fun readColoursOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("colours", ::readColourMap, Presence.Required)) return false
        if (!row.check("choices", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readCompatibleTiming(value: Any): Boolean {
        return if ((value as? JSONObject)?.has("way") == true) readTiming(value) else readRawTiming(value)
    }

    private fun readCompletedTodo(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("next", ::readDueTodo, Presence.Required)) return false
        if (!row.check("tick", WireAtom::readRowId, Presence.Optional)) return false
        return true
    }

    private fun readConfirmCard(value: Any): Boolean {
        if (!readCardTarget(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("payload", ::readReviewedEdits, Presence.Maybe)) return false
        return true
    }

    private fun readConsoleTask(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("note", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("status", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("done", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("timing", ::readRawTiming, Presence.Required)) return false
        if (!row.check("ticks", ::readTodoTick, Presence.Required, true)) return false
        return true
    }

    private fun readContact(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", ::readContactDetails, Presence.Required)) return false
        return true
    }

    private fun readContactChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("label", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("greeting", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("members", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("person", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("street1", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("street2", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("city", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("region", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("postal_code", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("country", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("phone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("email", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("notes", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("verified_on", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("review", ::readContactReview, Presence.Optional)) return false
        return true
    }

    private fun readContactDetails(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("greeting", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("members", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("person", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("street1", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("street2", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("city", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("region", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("postal_code", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("country", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("phone", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("email", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("notes", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("verified_on", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("tags", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("missing_address", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("card_year", ::readCardYear, Presence.Nullable)) return false
        if (!row.check("card_years", ::readCardYear, Presence.Required, true)) return false
        return true
    }

    private fun readContactGet(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readContactReview(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("before", ::readNewContact, Presence.Required)) return false
        if (!row.check("tags", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readContacts(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contacts", ::readContactDetails, Presence.Required, true)) return false
        return true
    }

    private fun readContactsFilter(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("query", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("tag", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("year", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("missing_address_only", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("include_card_year", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readCopyHashOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("length", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("sha256", WireAtom::readDigest, Presence.Required)) return false
        return true
    }

    private fun readCopyLimitsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("copy_bytes", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("file_bytes", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readCopyReadInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("offset", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("max", WireAtom::readPositive, Presence.Default)) return false
        return true
    }

    private fun readCopyReadOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("bytes", WireAtom::readText, Presence.Required)) return false
        if (!row.check("next", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("size", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("done", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readCopyState(value: Any): Boolean {
        return when (value) {
            "gap", "waiting", "filled" -> true
            else -> false
        }
    }

    private fun readCopyWriteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("offset", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("bytes", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readCopyWriteOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("size", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readCountingStage(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("tokens", WireAtom::readUint, Presence.Required)) return false
        return true
    }

    private fun readCreateList(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readCsvColumn(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("column", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("header", WireAtom::readText, Presence.Required)) return false
        if (!row.check("field", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readCsvCounts(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("new", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("update", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("unchanged", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("previously_removed", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("invalid", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("missing_address", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readCsvExport(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("format", ::readExportFormat, Presence.Default)) return false
        if (!row.check("tag", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("year", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("only_complete", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readCsvExported(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("csv", WireAtom::readText, Presence.Required)) return false
        if (!row.check("format", ::readExportFormat, Presence.Required)) return false
        if (!row.check("rows", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("left_out", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("missing_address", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readCsvImport(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.alternatives(listOf("mapping", "mapping_override"), reset = true)) return false
        if (!row.check("csv", WireAtom::readText, Presence.Required)) return false
        if (!row.check("mapping", ::readCsvMapping, Presence.Maybe)) return false
        if (!row.check("mapping_override", ::readCsvMapping, Presence.Maybe)) return false
        if (!row.check("default_tag", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("year", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("restore_removed", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Optional)) return false
        return true
    }

    private fun readCsvImported(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entries", WireAtom::readEntryId, Presence.Required, true)) return false
        if (!row.check("added", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("updated", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("unchanged", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("restored", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("previously_removed", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("invalid", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("repeated", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readCsvMapping(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readHeaderChoice)
    }

    private fun readCsvPreview(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("preview", ::readPreviewDetails, Presence.Required)) return false
        return true
    }

    private fun readCsvRow(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("row", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("status", ::readRowStatus, Presence.Required)) return false
        if (!row.check("id", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("label", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("fields", ::readTextMap, Presence.Required)) return false
        if (!row.check("tags", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("changes", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("missing_address", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("problems", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readCustomEdit(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("previous_name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("value", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readCutShort(value: Any): Boolean {
        return when (value) {
            "too_many_items", "too_much_work" -> true
            else -> false
        }
    }

    private fun readDetailChoicesInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readDetailField(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("value_type", WireAtom::readText, Presence.Required)) return false
        if (!row.check("choices", ::readChoice, Presence.Required, true)) return false
        if (!row.check("value_kind", ::readValueKind, Presence.Required)) return false
        return true
    }

    private fun readDetailFields(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("details", ::readDetailField, Presence.Required, true)) return false
        return true
    }

    private fun readDetailMap(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readStoredValue)
    }

    private fun readDetailsFor(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("type", ::readEntityType, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readDeviceRow(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("this_device", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("person", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("adult", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("device_type", ::readDeviceType, Presence.Required)) return false
        if (!row.check("shared", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("family_screen", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("node", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("node_writes", ::readNodeWrites, Presence.Required)) return false
        if (!row.check("joined_at", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("removed_at", WireAtom::readNatural, Presence.Nullable)) return false
        if (!row.check("last_entry_at", WireAtom::readMoment, Presence.Nullable)) return false
        return true
    }

    private fun readDeviceSettings(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("shared", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("family_screen", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("chores", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("lists", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("todos", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("rests_after", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("night_from", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("night_to", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("code_set", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("events_edit", ::readScreenEditing, Presence.Required)) return false
        if (!row.check("node", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("node_writes", ::readNodeWrites, Presence.Required)) return false
        if (!row.check("calendars", ::readScreenCalendar, Presence.Required, true)) return false
        if (!row.check("device_type", ::readDeviceType, Presence.Optional)) return false
        if (!row.check("hub_device", WireAtom::readRowId, Presence.Optional)) return false
        if (!row.check("hub_devices", WireAtom::readRowId, Presence.Optional, true)) return false
        return true
    }

    private fun readDeviceSettingsChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("shared", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("family_screen", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("chores", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("lists", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("todos", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("rests_after", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("night_from", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("night_to", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("events_edit", ::readScreenEditing, Presence.Maybe)) return false
        return true
    }

    private fun readDeviceSettingsInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readDeviceSettingsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("settings", ::readDeviceSettings, Presence.Required)) return false
        return true
    }

    private fun readDeviceStatus(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("state", ::readMembershipState, Presence.Required)) return false
        if (!row.check("role", ::readMembershipRole, Presence.Required)) return false
        if (!row.check("access_revision", WireAtom::readRevision, Presence.Nullable)) return false
        if (!row.check("household", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("person", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("adult", WireAtom::readFlag, Presence.Nullable)) return false
        if (!row.check("belongs", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("family_screen", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("person_needed", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("recovering", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("process", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("has_recovery_code", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("recovery_waiting", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("recovery_key_follows", WireAtom::readFlag, Presence.Nullable)) return false
        if (!row.check("recovery_words_changed", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("recovery_words_change", ::readRecoveryChange, Presence.Nullable)) return false
        if (!row.check("recovery_key_pending", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("waiting_for_copy", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("copy_state", ::readCopyState, Presence.Required)) return false
        if (!row.check("waiting_since", WireAtom::readMoment, Presence.Nullable)) return false
        if (!row.check("gap_before", WireAtom::readMoment, Presence.Nullable)) return false
        if (!row.check("copies_refused", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("files_owed", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("copy_too_large", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("backup_wanted", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("holding_back", ::readMissingReceipt, Presence.Required, true)) return false
        if (!row.check("wake_address", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("wake_held", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("list_version", WireAtom::readNatural, Presence.Nullable)) return false
        if (!row.check("key_number", WireAtom::readUint, Presence.Nullable)) return false
        if (!row.check("keys_held", WireAtom::readUint, Presence.Required, true)) return false
        if (!row.check("unsent", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("held", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("mailbox", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("offline", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("clock_offset_seconds", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("rules_version", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readDeviceType(value: Any): Boolean {
        return when (value) {
            "phone", "tablet", "computer", "frame", "unknown" -> true
            else -> false
        }
    }

    private fun readDevicesOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("devices", ::readDeviceRow, Presence.Required, true)) return false
        return true
    }

    private fun readDone(value: Any): Boolean {
        if (!readUndoReceipt(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", ::readRowOrHome, Presence.Required)) return false
        return true
    }

    private fun readDueInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        return true
    }

    private fun readDueRows(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todos", ::readDueTodo, Presence.Required, true)) return false
        return true
    }

    private fun readDueTodo(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("who", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("due", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("target", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("week_of", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("shows_from", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("showing", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("overdue", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("done", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("repeats", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("last_done", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("repeats_every", WireAtom::readLength, Presence.Nullable)) return false
        if (!row.check("open", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("stopped", ::readTaskStop, Presence.Nullable)) return false
        if (!row.check("about", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("about_gone", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readDumpRows(value: Any): Boolean {
        return WireAtom.readArray(value, WireAtom::readText)
    }

    private fun readEditDay(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readCardDay, Presence.Required)) return false
        return true
    }

    private fun readEditEmail(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readCardEmail, Presence.Required)) return false
        return true
    }

    private fun readEditEnd(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readCardTime, Presence.Required)) return false
        if (!row.check("last_day", WireAtom::readDay, Presence.Optional)) return false
        return true
    }

    private fun readEditEntity(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("edit", ::readPageEdit, Presence.Required)) return false
        return true
    }

    private fun readEditEvent(value: Any): Boolean {
        if (!readEventRef(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("change", ::readOwnEventChange, Presence.Required)) return false
        if (!row.check("for", WireAtom::readRowId, Presence.Maybe, true)) return false
        return true
    }

    private fun readEditItems(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readCardItems, Presence.Required)) return false
        return true
    }

    private fun readEditListItem(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("item", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("text", WireAtom::readText, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readEditNotes(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readMultipleLines, Presence.Required)) return false
        return true
    }

    private fun readEditPhone(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readCardPhone, Presence.Required)) return false
        return true
    }

    private fun readEditTime(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readCardTime, Presence.Required)) return false
        return true
    }

    private fun readEditTitle(value: Any): Boolean {
        if (!readCardLabel(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", ::readSingleLine, Presence.Required)) return false
        return true
    }

    private fun readEditableValues(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("notes", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("starts", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("ends", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("place", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("due", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("items", WireAtom::readText, Presence.Maybe, true)) return false
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("text", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("label", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("street1", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("phone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("email", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readEmptyText(value: Any): Boolean {
        return when (value) {
            "" -> true
            else -> false
        }
    }

    private fun readEnding(value: Any): Boolean {
        return when (value) {
            "answered", "stopped", "gave_up", "cut_off", "timed_out" -> true
            else -> false
        }
    }

    private fun readEntityChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("picture", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("fields", ::readKindFields, Presence.Maybe)) return false
        return true
    }

    private fun readEntityInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readEntityPage(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("page", ::readPageView, Presence.Required)) return false
        return true
    }

    private fun readEntityPageRequest(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        return true
    }

    private fun readEntitySummary(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("picture", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("kind_label", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("entity_type", ::readEntityType, Presence.Required)) return false
        if (!row.check("lives_here", WireAtom::readFlag, Presence.Nullable)) return false
        if (!row.check("breed", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("year", WireAtom::readInteger, Presence.Nullable)) return false
        if (!row.check("make", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("model", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("location", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("jobs", ::readJob, Presence.Required, true)) return false
        if (!row.check("provider_focus", ::readChoice, Presence.Optional)) return false
        if (!row.check("left", ::readLeft, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readEntityType(value: Any): Boolean {
        return when (value) {
            "person", "animal", "vehicle", "appliance", "provider" -> true
            else -> false
        }
    }

    private fun readEntryOrEmpty(value: Any): Boolean {
        return WireAtom.readEntryId(value) || readEmptyText(value)
    }

    private fun readEventAdded(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        if (!row.check("repeated", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("write", ::readCalendarWrite, Presence.Nullable)) return false
        return true
    }

    private fun readEventChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("original_start", ::readEventStart, Presence.Required)) return false
        if (!row.check("what", ::readEventChangeKind, Presence.Nullable)) return false
        if (!row.check("starts", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("ends", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("title", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("place", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("calendar_notes", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("calendar_notes_cut", WireAtom::readFlag, Presence.Nullable)) return false
        if (!row.check("gone", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readEventChangeKind(value: Any): Boolean {
        return when (value) {
            "skipped", "moved", "changed" -> true
            else -> false
        }
    }

    private fun readEventCreation(value: Any): Boolean {
        if (!readEventFields(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("for", WireAtom::readRowId, Presence.Maybe, true)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("note", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("booking", ::readBooking, Presence.Optional)) return false
        return true
    }

    private fun readEventFields(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("starts", ::readEventStart, Presence.Required)) return false
        if (!row.check("ends", ::readEventStart, Presence.Required)) return false
        if (!row.check("all_day", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("repeats", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("place", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("code", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readEventFor(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event_for", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readEventMatch(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("source_id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("by", ::readMatchedBy, Presence.Required)) return false
        if (!row.check("unknown_link", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("foreign_link", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readEventOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", ::readEventView, Presence.Nullable)) return false
        return true
    }

    private fun readEventRef(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("code", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readEventRow(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("starts", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("ends", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("all_day", WireAtom::readFlag, Presence.Nullable)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("repeats", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("place", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("note", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("calendar_notes", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("calendar_notes_cut", WireAtom::readFlag, Presence.Nullable)) return false
        if (!row.check("status", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("calendar", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("made_by", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("changed_at", WireAtom::readMoment, Presence.Nullable)) return false
        if (!row.check("gone", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("for", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("changes", ::readEventChange, Presence.Required, true)) return false
        if (!row.check("sources", ::readEventSource, Presence.Required, true)) return false
        if (!row.check("write", ::readWriteIntent, Presence.Optional)) return false
        return true
    }

    private fun readEventSource(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("source_id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("gone", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readEventStart(value: Any): Boolean {
        return WireAtom.readDay(value) || WireAtom.readWall(value)
    }

    private fun readEventTasks(value: Any): Boolean {
        if (!readOccurrenceInput(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        return true
    }

    private fun readEventTime(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("starts", ::readEventStart, Presence.Required)) return false
        if (!row.check("ends", ::readEventStart, Presence.Required)) return false
        if (!row.check("all_day", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("repeats", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readEventTodo(value: Any): Boolean {
        if (!readDueTodo(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("tie", ::readTie, Presence.Required)) return false
        if (!row.check("days_before", WireAtom::readInteger, Presence.Nullable)) return false
        if (!row.check("occurrence", ::readEventStart, Presence.Nullable)) return false
        return true
    }

    private fun readEventTodosOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todos", ::readEventTodo, Presence.Required, true)) return false
        return true
    }

    private fun readEventView(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("own_repeat", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("item", ::readAgendaItem, Presence.Required)) return false
        if (!row.check("skipped", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("own", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("can_change", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("added_by", ::readWhom, Presence.Nullable)) return false
        if (!row.check("added_at", WireAtom::readMoment, Presence.Nullable)) return false
        if (!row.check("calendar_key", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("source_id", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readEventWithPerson(value: Any): Boolean {
        if (!readEventRef(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readEventWrittenInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("source_id", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readEventWrittenOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("source_id", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("state", ::readWritten, Presence.Required)) return false
        return true
    }

    private fun readEventsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("events", ::readEventRow, Presence.Required, true)) return false
        if (!row.check("calendars", ::readCalendarRow, Presence.Required, true)) return false
        return true
    }

    private fun readExportFormat(value: Any): Boolean {
        return when (value) {
            "generic", "shutterfly", "minted", "avery" -> true
            else -> false
        }
    }

    private fun readFace(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("picture", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("entity_type", ::readVisibleType, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("kind_label", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("lives_here", WireAtom::readFlag, Presence.Nullable)) return false
        return true
    }

    private fun readFaceLists(value: Any): Boolean {
        if (!readGroups(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("people", ::readPersonOrAnimal, Presence.Required, true)) return false
        if (!row.check("animals", ::readPersonOrAnimal, Presence.Required, true)) return false
        if (!row.check("vehicles", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("appliances", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("providers", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("gone", WireAtom::readEmptyList, Presence.Required)) return false
        return true
    }

    private fun readFacePage(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entity_type", ::readVisibleType, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("picture", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("left", WireAtom::readNullValue, Presence.Nullable)) return false
        if (!row.check("columns", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("typed", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("typed_unfilled", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("free", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("other_names", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("providers", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("looks_after", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("notes", ::readScreenNote, Presence.Required, true)) return false
        if (!row.check("supplies", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("todos", WireAtom::readEmptyList, Presence.Required)) return false
        if (!row.check("events", WireAtom::readEmptyList, Presence.Required)) return false
        return true
    }

    private fun readFetchFileOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("file", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("path", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readFetchedFiles(value: Any): Boolean {
        if (!readFileProgress(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("fetched", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readFileIssue(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("file", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("error", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("message", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readFilePathOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("file", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("path", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readFileProgress(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("waiting", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("failed", ::readFileIssue, Presence.Required, true)) return false
        return true
    }

    private fun readFileRequest(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("file", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readFilesOwedOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("files", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readFindInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("query", WireAtom::readText, Presence.Required)) return false
        if (!row.check("limit", WireAtom::readPositive, Presence.Default)) return false
        return true
    }

    private fun readFindOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("found", ::readFound, Presence.Required, true)) return false
        return true
    }

    private fun readForgetHouseholdInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("asked", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readFound(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("matched", WireAtom::readText, Presence.Required)) return false
        if (!row.check("entity_type", ::readEntityType, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("gone", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("score", WireAtom::readUint, Presence.Required)) return false
        return true
    }

    private fun readFreeDetail(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("requires_unlock", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("value", ::readStoredValue, Presence.Nullable)) return false
        return true
    }

    private fun readFrequency(value: Any): Boolean {
        return when (value) {
            "daily", "weekly", "monthly", "yearly" -> true
            else -> false
        }
    }

    private fun readGiveReward(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("reward", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("code", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readGoneReasonsInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("type", ::readEntityType, Presence.Required)) return false
        return true
    }

    private fun readGoneReasonsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("choices", ::readVariantOption, Presence.Required, true)) return false
        return true
    }

    private fun readGroupView(value: Any): Boolean {
        return readPersonalLists(value) || readScreenLists(value)
    }

    private fun readGroups(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("people_list", ::readListState, Presence.Required)) return false
        if (!row.check("animals_list", ::readListState, Presence.Required)) return false
        if (!row.check("vehicles_list", ::readListState, Presence.Required)) return false
        return true
    }

    private fun readGuidedAnswer(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("answer")) {
            "none" -> readNoFields(value)
            "complete_list" -> readNoFields(value)
            "skip" -> readNoFields(value)
            "names" -> readSuppliedNames(value)
            "provider" -> readSuppliedProvider(value)
            else -> false
        }
    }

    private fun readGuidedNo(value: Any): Boolean {
        return when (value) {
            "none", "complete_list", "dismiss" -> true
            else -> false
        }
    }

    private fun readGuidedQuestions(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("questions", ::readToAsk, Presence.Required, true)) return false
        return true
    }

    private fun readHeaderChoice(value: Any): Boolean {
        return WireAtom.readText(value) || WireAtom.readNullValue(value)
    }

    private fun readHistoryInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("table", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("row", ::readRowOrHome, Presence.Required)) return false
        if (!row.check("column", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readHistoryOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("history", ::readHistoryRow, Presence.Required, true)) return false
        return true
    }

    private fun readHistoryRow(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("value", ::readStoredValue, Presence.Nullable)) return false
        if (!row.check("standing", ::readStanding, Presence.Required)) return false
        return true
    }

    private fun readHomeListsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("lists", ::readGroupView, Presence.Required)) return false
        return true
    }

    private fun readHouseholdChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("address", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("people_list", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("animals_list", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("vehicles_list", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("new_events_calendar", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("week_starts", ::readWeekStart, Presence.Maybe)) return false
        if (!row.check("weather_place", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("weather_lat", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("weather_lon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("weather_unit", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readHouseholdKey(value: Any): Boolean {
        return when (value) {
            "household" -> true
            else -> false
        }
    }

    private fun readHouseholdSupply(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("detail", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("location_detail", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("work", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("item", WireAtom::readNonempty, Presence.Nullable)) return false
        return true
    }

    private fun readHouseholdView(value: Any): Boolean {
        return readPersonalHousehold(value) || readTabletInfo(value) || readScreenInfo(value)
    }

    private fun readHouseholdViewReply(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("household", ::readHouseholdView, Presence.Nullable)) return false
        if (!row.check("apps", ::readAppSwitches, Presence.Optional)) return false
        if (!row.check("app_access", ::readAppSurfaces, Presence.Optional)) return false
        if (!row.check("can_manage_apps", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readHowSet(value: Any): Boolean {
        return when (value) {
            "person", "calendar", "rule", "other" -> true
            else -> false
        }
    }

    private fun readHub(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("hub_url", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("hub_device_id", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readHubAlbum(value: Any): Boolean {
        if (!readHub(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("album_id", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readHubAskJob(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("job_id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("status", ::readHubAskStatus, Presence.Required)) return false
        if (!row.check("answer", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("tools_used", WireAtom::readText, Presence.Optional, true)) return false
        if (!row.check("error_code", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("error", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("created_at", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("finished_at", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readHubAskStatus(value: Any): Boolean {
        return when (value) {
            "running", "done", "failed" -> true
            else -> false
        }
    }

    private fun readHubAsset(value: Any): Boolean {
        if (!readHub(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("asset_id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("size", ::readHubSize, Presence.Maybe)) return false
        if (!row.check("path", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readHubPhoto(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("asset_id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("source_ref", WireAtom::readText, Presence.Required)) return false
        if (!row.check("taken_at", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("width", WireAtom::readUint, Presence.Maybe)) return false
        if (!row.check("height", WireAtom::readUint, Presence.Maybe)) return false
        if (!row.check("entity_ids", WireAtom::readText, Presence.Optional, true)) return false
        if (!row.check("album_ids", WireAtom::readText, Presence.Optional, true)) return false
        if (!row.check("is_favorite", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("thumb_url", WireAtom::readText, Presence.Required)) return false
        if (!row.check("display_url", WireAtom::readText, Presence.Required)) return false
        if (!row.check("original_url", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readHubPhotoAlbum(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("asset_count", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("feed_url", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readHubPhotoAlbumsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("albums", ::readHubPhotoAlbum, Presence.Required, true)) return false
        return true
    }

    private fun readHubPhotoAssetOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readText, Presence.Required)) return false
        if (!row.check("content_type", WireAtom::readText, Presence.Required)) return false
        if (!row.check("bytes", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readHubPhotoFeed(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("album", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("assets", ::readHubPhoto, Presence.Required, true)) return false
        return true
    }

    private fun readHubPhotoPeopleReply(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("people", ::readHubPhotoPerson, Presence.Required, true)) return false
        if (!row.check("library_search_enabled", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readHubPhotoPerson(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("entity_id", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("is_favorite", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readHubPhotoSearchReply(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("assets", ::readHubPhoto, Presence.Required, true)) return false
        if (!row.check("page", WireAtom::readUint, Presence.Required)) return false
        if (!row.check("has_more", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("library_search_enabled", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readHubPoll(value: Any): Boolean {
        if (!readHub(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("job_id", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readHubQuestion(value: Any): Boolean {
        if (!readHub(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("question", WireAtom::readText, Presence.Required)) return false
        if (!row.check("today", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("history", ::readHubTurn, Presence.Maybe, true)) return false
        return true
    }

    private fun readHubSearch(value: Any): Boolean {
        if (!readHub(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("people", WireAtom::readText, Presence.Maybe, true)) return false
        if (!row.check("year", ::readSearchYear, Presence.Maybe)) return false
        if (!row.check("favorites", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("query", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("album_id", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("page", WireAtom::readUint, Presence.Maybe)) return false
        if (!row.check("limit", WireAtom::readUint, Presence.Maybe)) return false
        return true
    }

    private fun readHubSize(value: Any): Boolean {
        return when (value) {
            "thumb", "display", "original" -> true
            else -> false
        }
    }

    private fun readHubTurn(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("question", WireAtom::readText, Presence.Required)) return false
        if (!row.check("answer", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readInviteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("adult", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("copy", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readInviteOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("household", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("copy_left", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("invite", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("secret_withheld", WireAtom::readYes, Presence.Optional)) return false
        return true
    }

    private fun readItemSuggestion(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readJob(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("other", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("other_name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("job", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("job_label", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("phone", WireAtom::readText, Presence.Optional)) return false
        return true
    }

    private fun readJoinInput(value: Any): Boolean {
        if (!readAdmission(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("invite", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("shared", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readJoinNearInput(value: Any): Boolean {
        if (!readAdmission(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("invite_sealed", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("path", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("shared", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readKeptHousehold(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("household", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("mailbox", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("set_at", WireAtom::readMoment, Presence.Nullable)) return false
        if (!row.check("set_by", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readKeptHouseholdsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("households", ::readKeptHousehold, Presence.Required, true)) return false
        return true
    }

    private fun readKeptPolicy(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("policy", ::readChangePolicy, Presence.Required)) return false
        return true
    }

    private fun readKindFields(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("type")) {
            "person" -> readPersonFields(value)
            "animal" -> readAnimalFields(value)
            "vehicle" -> readVehicleFields(value)
            "appliance" -> readApplianceFields(value)
            "provider" -> readProviderFields(value)
            else -> false
        }
    }

    private fun readLabelInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readLabelOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readLeft(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("on", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("why", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("why_label", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readLikelyCalendarMatchesInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("local", ::readLocalCalendar, Presence.Required, true)) return false
        return true
    }

    private fun readLikelyCalendarMatchesOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("matches", ::readCalendarMatch, Presence.Required, true)) return false
        return true
    }

    private fun readListAdder(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("person", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("screen", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("at", WireAtom::readMoment, Presence.Required)) return false
        return true
    }

    private fun readListAddition(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.alternatives(listOf("text", "texts"), reset = false)) return false
        if (!row.check("list", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("text", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("texts", WireAtom::readText, Presence.Maybe, true)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readListDetails(value: Any): Boolean {
        if (!readListInfo(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("to_get", ::readListItem, Presence.Required, true)) return false
        if (!row.check("ticked", ::readListItem, Presence.Required, true)) return false
        if (!row.check("chips", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("suggestions", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readListForm(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("action")) {
            "create" -> readCreateList(value)
            "change" -> readUpdateList(value)
            else -> false
        }
    }

    private fun readListInfo(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("groceries", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("made", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readListInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("list", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readListItem(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("text", WireAtom::readText, Presence.Required)) return false
        if (!row.check("ticked", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("added", ::readListAdder, Presence.Nullable)) return false
        return true
    }

    private fun readListOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("list", ::readListDetails, Presence.Required)) return false
        return true
    }

    private fun readListState(value: Any): Boolean {
        return when (value) {
            "unknown", "none", "complete" -> true
            else -> false
        }
    }

    private fun readListSummary(value: Any): Boolean {
        if (!readListInfo(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("to_get", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("added_by", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readListsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("lists", ::readListSummary, Presence.Required, true)) return false
        return true
    }

    private fun readLoadBackupInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("path", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("words", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readLocalCalendar(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("key", WireAtom::readText, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("account", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readLookupAnswer(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("matched", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("result", WireAtom::readLookupResult, Presence.Required)) return false
        if (!row.check("truncated", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readLookupArgument(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("description", WireAtom::readText, Presence.Required)) return false
        if (!row.check("required", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readLookupArguments(value: Any): Boolean {
        return readDetailMap(value) || WireAtom.readText(value)
    }

    private fun readLookupDescription(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("description", WireAtom::readText, Presence.Required)) return false
        if (!row.check("args", ::readLookupArgument, Presence.Required, true)) return false
        return true
    }

    private fun readLookupEvidence(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("lookup", WireAtom::readText, Presence.Required)) return false
        if (!row.check("found", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("asked", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("matched", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("name", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("entity", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("from", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("to", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("args", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("ms", WireAtom::readNatural, Presence.Optional)) return false
        if (!row.check("rows", WireAtom::readUint, Presence.Optional)) return false
        return true
    }

    private fun readLookupInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("args", ::readLookupArguments, Presence.Maybe)) return false
        return true
    }

    private fun readLookupOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("answer", ::readLookupAnswer, Presence.Required)) return false
        if (!row.check("text", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readLookupsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("lookups", ::readLookupDescription, Presence.Required, true)) return false
        return true
    }

    private fun readMailboxFailure(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("error", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("message", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("mailbox_time", WireAtom::readMoment, Presence.Optional)) return false
        if (!row.check("current", WireAtom::readNatural, Presence.Optional)) return false
        if (!row.check("limit", WireAtom::readNatural, Presence.Optional)) return false
        if (!row.check("last_stored", WireAtom::readNatural, Presence.Optional)) return false
        if (!row.check("retry_after", WireAtom::readMoment, Presence.Optional)) return false
        if (!row.check("held_after", WireAtom::readNatural, Presence.Optional)) return false
        if (!row.check("last", WireAtom::readNatural, Presence.Optional)) return false
        if (!row.check("path", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("min_version", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("retry_after_secs", WireAtom::readNatural, Presence.Optional)) return false
        return true
    }

    private fun readMaintenanceWait(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("retry_after_secs", WireAtom::readNatural, Presence.Nullable)) return false
        return true
    }

    private fun readMakeNeedingInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("note", WireAtom::readText, Presence.Required)) return false
        if (!row.check("needs", WireAtom::readPositive, Presence.Required)) return false
        return true
    }

    private fun readMarkGoneInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("on", WireAtom::readPartialDate, Presence.Maybe)) return false
        if (!row.check("why", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readMatchedBy(value: Any): Boolean {
        return when (value) {
            "link", "source", "title_and_start", "new" -> true
            else -> false
        }
    }

    private fun readMeasurement(value: Any): Boolean {
        return WireAtom.readNumber(value) || WireAtom.readText(value) || WireAtom.readFlag(value) || WireAtom.readNullValue(value)
    }

    private fun readMembershipRole(value: Any): Boolean {
        return when (value) {
            "grown_up", "child", "shared", "node" -> true
            else -> false
        }
    }

    private fun readMembershipState(value: Any): Boolean {
        return when (value) {
            "not_set_up", "needs_invite", "recovering", "member", "removed" -> true
            else -> false
        }
    }

    private fun readMergePeople(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("from", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("into", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readMetricMap(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readMeasurement)
    }

    private fun readMissingFilesOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("files", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readMissingReceipt(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("since", WireAtom::readMoment, Presence.Required)) return false
        return true
    }

    private fun readModeMap(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readChangeMode)
    }

    private fun readModelAddress(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("url", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("model", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readModelFile(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("file", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("thinking", ::readThinking, Presence.Maybe)) return false
        return true
    }

    private fun readModelSetting(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("kind")) {
            "on_device" -> readModelFile(value)
            "address" -> readModelAddress(value)
            else -> false
        }
    }

    private fun readModelTest(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("state")) {
            "working" -> readNoFields(value)
            "done" -> readTested(value)
            else -> false
        }
    }

    private fun readMultipleLines(value: Any): Boolean {
        return when (value) {
            "multiline" -> true
            else -> false
        }
    }

    private fun readNamedPerson(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readNativePlan(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("version", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("schedule", ::readReminderItem, Presence.Required, true)) return false
        if (!row.check("cancel", WireAtom::readNonempty, Presence.Required, true)) return false
        return true
    }

    private fun readNearAmIInOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("joined", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readNearCheckInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("hello", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("secret", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readNearCheckOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("belongs", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("confirmation", WireAtom::readText, Presence.Required)) return false
        if (!row.check("nonce", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readNearConfirmationInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("hello", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("secret", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("nonce", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readNearConfirmationOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("confirmation", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readNearFile(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("file", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("path", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("length", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("sha256", WireAtom::readDigest, Presence.Required)) return false
        return true
    }

    private fun readNearFilesInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("files", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("dir", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readNearFilesNotHeldInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("files", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readNearFilesNotHeldOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("files_owed", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readNearFilesOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("files", ::readNearFile, Presence.Required, true)) return false
        if (!row.check("not_held", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readNearHelloInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("secret", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readNearHelloOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("hello", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readNearJoinedInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readNearJoinedOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("joined", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readNewChore(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("days", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("for_whom", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readNewContact(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("greeting", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("members", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("person", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("street1", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("street2", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("city", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("region", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("postal_code", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("country", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("phone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("email", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("notes", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("verified_on", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("tags", WireAtom::readText, Presence.Default, true)) return false
        return true
    }

    private fun readNewEntity(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("picture", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("fields", ::readKindFields, Presence.Required)) return false
        return true
    }

    private fun readNewPhotoCollection(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("year", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("note", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("external_source", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readNewPhotoPick(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("ref_key", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("file", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("caption", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("taken_on", WireAtom::readPartialDate, Presence.Maybe)) return false
        if (!row.check("destination", WireAtom::readRevision, Presence.Optional)) return false
        return true
    }

    private fun readNewReward(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("child", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readNewTodo(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("who", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("note", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("about", WireAtom::readRowId, Presence.Default, true)) return false
        if (!row.check("timing", ::readTiming, Presence.Default)) return false
        if (!row.check("shows_before", WireAtom::readLength, Presence.Maybe)) return false
        if (!row.check("last_done", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readNewUse(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("job", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readNextBirthday(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("day", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("turns", WireAtom::readPositive, Presence.Nullable)) return false
        return true
    }

    private fun readNoFields(value: Any): Boolean {
        return value is JSONObject
    }

    private fun readNodeSettingsChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("node", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("write_lists", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("write_calendars", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("write_todos", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("write_home", WireAtom::readFlag, Presence.Maybe)) return false
        return true
    }

    private fun readNodeWrites(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("lists", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("calendars", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("todos", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("home", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readNoteContent(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("text", WireAtom::readText, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Nullable)) return false
        return true
    }

    private fun readNoteView(value: Any): Boolean {
        if (!readNoteContent(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("private", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readNotesOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("notes", ::readNoteView, Presence.Required, true)) return false
        return true
    }

    private fun readNotificationPlanInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("now", WireAtom::readWall, Presence.Required)) return false
        if (!row.check("hour", WireAtom::readHour, Presence.Required)) return false
        if (!row.check("minute", WireAtom::readMinute, Presence.Required)) return false
        if (!row.check("versioned", WireAtom::readFlag, Presence.Legacy)) return false
        return true
    }

    private fun readNotificationPlanOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("plan", ::readNativePlan, Presence.Required)) return false
        return true
    }

    private fun readNotificationsScheduledInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("ids", WireAtom::readNonempty, Presence.Required, true)) return false
        if (!row.check("plan_version", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readNotificationsScheduledOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("recorded", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readOccurrence(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("day", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("starts", ::readEventStart, Presence.Required)) return false
        if (!row.check("ends", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("all_day", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("place", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("original_start", ::readEventStart, Presence.Nullable)) return false
        if (!row.check("calendar_notes", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("made_by", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readOccurrenceInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("occurrence", ::readEventStart, Presence.Maybe)) return false
        return true
    }

    private fun readOnDay(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("due", WireAtom::readDay, Presence.Required)) return false
        return true
    }

    private fun readOtherName(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readOtherNamesOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("names", ::readOtherName, Presence.Required, true)) return false
        return true
    }

    private fun readOwnEventChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("time", ::readEventTime, Presence.Maybe)) return false
        if (!row.check("place", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("repeats", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("note", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readPageEdit(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("change", ::readEntityChange, Presence.Default)) return false
        if (!row.check("details", ::readDetailMap, Presence.Default)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("add_names", WireAtom::readText, Presence.Default, true)) return false
        if (!row.check("remove_names", WireAtom::readRowId, Presence.Default, true)) return false
        if (!row.check("custom", ::readCustomEdit, Presence.Maybe)) return false
        return true
    }

    private fun readPageView(value: Any): Boolean {
        return readPersonalPage(value) || readScreenPage(value)
    }

    private fun readPanelMap(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readAreaPanel)
    }

    private fun readPatternProblem(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("problem")) {
            "unreadable" -> readNoFields(value)
            "no_frequency" -> readNoFields(value)
            "not_supported" -> readRulePart(value)
            "bad_value" -> readRulePart(value)
            "count_and_until" -> readNoFields(value)
            else -> false
        }
    }

    private fun readPendingVisit(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("state")) {
            "committed" -> readRecordedVisit(value)
            "refused" -> readRefusedVisit(value)
            "uncertain" -> readSubmittedVisit(value)
            else -> false
        }
    }

    private fun readPeopleMerged(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("merged_access", WireAtom::readRevision, Presence.Optional)) return false
        return true
    }

    private fun readPersonFields(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("birthday", WireAtom::readPartialDate, Presence.Maybe)) return false
        if (!row.check("role", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("lives_here", WireAtom::readFlag, Presence.Maybe)) return false
        if (!row.check("phone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("email", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readPersonOrAnimal(value: Any): Boolean {
        return readFace(value) && WireAtom.only(value, setOf("id", "name", "picture", "colour", "entity_type", "kind", "kind_label", "lives_here"))
    }

    private fun readPersonalHousehold(value: Any): Boolean {
        if (!readTabletHousehold(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("address", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("new_events_calendar", WireAtom::readRowId, Presence.Nullable)) return false
        return true
    }

    private fun readPersonalLists(value: Any): Boolean {
        if (!readGroups(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("people", ::readEntitySummary, Presence.Required, true)) return false
        if (!row.check("animals", ::readEntitySummary, Presence.Required, true)) return false
        if (!row.check("vehicles", ::readEntitySummary, Presence.Required, true)) return false
        if (!row.check("appliances", ::readEntitySummary, Presence.Required, true)) return false
        if (!row.check("providers", ::readEntitySummary, Presence.Required, true)) return false
        if (!row.check("gone", ::readEntitySummary, Presence.Required, true)) return false
        if (!row.check("guide", ::readAreaGuide, Presence.Legacy)) return false
        return true
    }

    private fun readPersonalPage(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entity_type", ::readEntityType, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("picture", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("left", ::readLeft, Presence.Nullable)) return false
        if (!row.check("columns", ::readShown, Presence.Required, true)) return false
        if (!row.check("typed", ::readShown, Presence.Required, true)) return false
        if (!row.check("typed_unfilled", ::readShown, Presence.Required, true)) return false
        if (!row.check("free", ::readFreeDetail, Presence.Required, true)) return false
        if (!row.check("other_names", ::readOtherName, Presence.Required, true)) return false
        if (!row.check("providers", ::readJob, Presence.Required, true)) return false
        if (!row.check("looks_after", ::readJob, Presence.Required, true)) return false
        if (!row.check("notes", ::readNoteView, Presence.Required, true)) return false
        if (!row.check("service", ::readServiceHistory, Presence.Optional)) return false
        if (!row.check("supplies", ::readHouseholdSupply, Presence.Required, true)) return false
        if (!row.check("next_birthday", ::readNextBirthday, Presence.Optional)) return false
        if (!row.check("todos", ::readDueTodo, Presence.Required, true)) return false
        if (!row.check("events", ::readOccurrence, Presence.Required, true)) return false
        return true
    }

    private fun readPhotoCollection(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Required)) return false
        if (!row.check("year", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("note", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("external_source", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("pick_count", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("vote_count", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("cover", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("destination", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        return true
    }

    private fun readPhotoCollectionChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("year", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("note", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("external_source", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("review", ::readPhotoReview, Presence.Optional)) return false
        return true
    }

    private fun readPhotoCollectionPage(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collection", ::readPhotoCollection, Presence.Required)) return false
        if (!row.check("picks", ::readPhotoPick, Presence.Required, true)) return false
        return true
    }

    private fun readPhotoCollections(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collections", ::readPhotoCollection, Presence.Required, true)) return false
        return true
    }

    private fun readPhotoCollectionsFilter(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("year", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readPhotoPick(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("ref_key", WireAtom::readText, Presence.Required)) return false
        if (!row.check("source", WireAtom::readText, Presence.Required)) return false
        if (!row.check("file", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("caption", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("taken_on", WireAtom::readPartialDate, Presence.Nullable)) return false
        if (!row.check("votes", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("voters", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("added_by", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("added_at", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readPhotoPickForm(value: Any): Boolean {
        if (!readNewPhotoPick(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collection", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("path", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readPhotoReview(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("before", ::readNewPhotoCollection, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        return true
    }

    private fun readPhotoVoted(value: Any): Boolean {
        if (!readDone(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("voted", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readPingOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("pong", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readPlanAppliance(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", ::readNewEntity, Presence.Required)) return false
        if (!row.check("with", ::readAddedWith, Presence.Maybe)) return false
        if (!row.check("choices", ::readApplianceChoices, Presence.Required)) return false
        return true
    }

    private fun readPlanRegistration(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("expires", WireAtom::readPartialDate, Presence.Maybe)) return false
        return true
    }

    private fun readPlannedReminder(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("task", ::readApplianceTask, Presence.Required)) return false
        if (!row.check("first_due", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("every", WireAtom::readLength, Presence.Required)) return false
        if (!row.check("reason", ::readCareReason, Presence.Required)) return false
        return true
    }

    private fun readPresetSpec(value: Any): Boolean {
        if (!readVariantOption(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("description", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readPreviewDetails(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("headers", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("columns", ::readCsvColumn, Presence.Required, true)) return false
        if (!row.check("has_label", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("counts", ::readCsvCounts, Presence.Required)) return false
        if (!row.check("rows", ::readCsvRow, Presence.Required, true)) return false
        return true
    }

    private fun readPrivateTable(value: Any): Boolean {
        return when (value) {
            "todo", "note", "list" -> true
            else -> false
        }
    }

    private fun readProductFields(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("kind", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("make", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("model", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readProposalData(value: Any): Boolean {
        return readEditableValues(value)
    }

    private fun readProposalDomain(value: Any): Boolean {
        return when (value) {
            "calendar", "todo", "list", "home", "contact" -> true
            else -> false
        }
    }

    private fun readProposalField(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("value", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readProposalStatus(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("state")) {
            "pending" -> readNoFields(value)
            "applied" -> readApplied(value)
            "dismissed" -> readNoFields(value)
            "undone" -> readNoFields(value)
            else -> false
        }
    }

    private fun readProviderFields(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("does", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("phone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("email", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("website", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("address", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("account", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readProviderSuggestion(value: Any): Boolean {
        if (!readItemSuggestion(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("subject", WireAtom::readRowId, Presence.Nullable)) return false
        return true
    }

    private fun readPublicNote(value: Any): Boolean {
        if (!readNoteContent(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("private", WireAtom::readNo, Presence.Required)) return false
        return true
    }

    private fun readRawTiming(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("due", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("before_event", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("before_occurrence", ::readEventStart, Presence.Maybe)) return false
        if (!row.check("before_todo", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("days_before", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("repeats_every", WireAtom::readLength, Presence.Maybe)) return false
        if (!row.check("first_due", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("appointment", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readReadAloud(value: Any): Boolean {
        return when (value) {
            "always", "voice_turns", "off" -> true
            else -> false
        }
    }

    private fun readReadCalendar(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("key", WireAtom::readText, Presence.Required)) return false
        if (!row.check("id", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("account", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("confirmed_new", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readReadEvent(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("source_id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("link", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("starts", ::readEventStart, Presence.Required)) return false
        if (!row.check("ends", ::readEventStart, Presence.Required)) return false
        if (!row.check("starts_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("ends_at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("all_day", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("repeats", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("place", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("notes", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("cancelled", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("changed_at", WireAtom::readMoment, Presence.Maybe)) return false
        if (!row.check("occurrences", ::readReadOccurrence, Presence.Optional, true)) return false
        if (!row.check("occurrence_starts", WireAtom::readMoment, Presence.Maybe, true)) return false
        return true
    }

    private fun readReadOccurrence(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("original_start", ::readEventStart, Presence.Required)) return false
        if (!row.check("skipped", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("starts", ::readEventStart, Presence.Maybe)) return false
        if (!row.check("ends", ::readEventStart, Presence.Maybe)) return false
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("place", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("notes", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readReadPart(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("pass", WireAtom::readText, Presence.Required)) return false
        if (!row.check("last", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readReadPhotoCollection(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collection", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readReadQuestions(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("limit", WireAtom::readPositive, Presence.Default)) return false
        return true
    }

    private fun readReadTask(value: Any): Boolean {
        if (!readTodoInput(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("reminder", ::readReminder, Presence.Optional)) return false
        return true
    }

    private fun readReadingStage(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("done", WireAtom::readUint, Presence.Required)) return false
        if (!row.check("total", WireAtom::readUint, Presence.Required)) return false
        return true
    }

    private fun readRecordedVisit(value: Any): Boolean {
        if (!readVisitIdentity(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("service", ::readServiceDraft, Presence.Required)) return false
        if (!row.check("receipt", ::readSavedVisit, Presence.Required)) return false
        return true
    }

    private fun readRecoveryChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("removed", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readRecoveryChangeSeenOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("seen", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readRecoveryInput(value: Any): Boolean {
        if (!readAdmission(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("mailbox", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("words", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("household", WireAtom::readRowId, Presence.Optional)) return false
        if (!row.check("adults_device", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readRecoveryMadeOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("made", ::readRecoveryMaker, Presence.Nullable)) return false
        return true
    }

    private fun readRecoveryMaker(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("device_name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("by", ::readNamedPerson, Presence.Nullable)) return false
        if (!row.check("at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Nullable)) return false
        return true
    }

    private fun readRecoveryShownOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("shown", WireAtom::readYes, Presence.Required)) return false
        return true
    }

    private fun readRecoveryWordsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("words", WireAtom::readNonempty, Presence.Nullable)) return false
        return true
    }

    private fun readRefusedVisit(value: Any): Boolean {
        if (!readSubmittedVisit(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("reason", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readRegistrationMonth(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("month", WireAtom::readUint, Presence.Required)) return false
        if (!row.check("first_year", WireAtom::readUint, Presence.Required)) return false
        return true
    }

    private fun readRegistrationPlan(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("due", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("years", WireAtom::readUint, Presence.Required, true)) return false
        if (!row.check("months", ::readRegistrationMonth, Presence.Required, true)) return false
        return true
    }

    private fun readReminder(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("due", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("time_zone", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readReminderItem(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("repeats", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("why", ::readReminderReason, Presence.Required)) return false
        if (!row.check("due", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("at", WireAtom::readWall, Presence.Required)) return false
        if (!row.check("time_zone", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readReminderReason(value: Any): Boolean {
        return when (value) {
            "starts_showing", "due" -> true
            else -> false
        }
    }

    private fun readRemoveChoreInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chore", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readRemoveContact(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readRemoveDetailInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("key", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readRemoveInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readRemoveList(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("list", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readRemoveListItem(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("item", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readRemoveNoteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("note", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Maybe)) return false
        return true
    }

    private fun readRemovePhotoCollection(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("collection", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readRemovePhotoPick(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("pick", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readRemoveRewardInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("reward", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readRemoveService(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("service", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readRemoveTodo(value: Any): Boolean {
        if (!readTodoInput(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readRepeatProblem(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("why")) {
            "pattern_not_understood" -> readUnreadablePattern(value)
            "too_much_work" -> readNoFields(value)
            "too_many" -> readNoFields(value)
            else -> false
        }
    }

    private fun readRepeatRule(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("frequency", ::readFrequency, Presence.Nullable)) return false
        if (!row.check("interval", WireAtom::readUint, Presence.Required)) return false
        if (!row.check("weekdays", ::readWeekday, Presence.Required, true)) return false
        if (!row.check("position", WireAtom::readInteger, Presence.Nullable)) return false
        if (!row.check("days_of_month", WireAtom::readInteger, Presence.Required, true)) return false
        if (!row.check("months", WireAtom::readUint, Presence.Required, true)) return false
        if (!row.check("until", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("count", WireAtom::readUint, Presence.Nullable)) return false
        if (!row.check("complicated", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readRepeating(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("every", WireAtom::readLength, Presence.Required)) return false
        if (!row.check("first_due", WireAtom::readDay, Presence.Maybe)) return false
        return true
    }

    private fun readResolvedTodayBoard(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("customized", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("preset", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("widgets", ::readWidgetPlacement, Presence.Required, true)) return false
        if (!row.check("presets", ::readPresetSpec, Presence.Required, true)) return false
        if (!row.check("catalog", ::readWidgetSpec, Presence.Required, true)) return false
        return true
    }

    private fun readRestockSupply(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("list", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("detail", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("item", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readReviewService(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readReviewedEdits(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("notes", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("starts", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("ends", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("last_day", WireAtom::readDay, Presence.Optional)) return false
        if (!row.check("place", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("due", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("items", WireAtom::readNonempty, Presence.Optional, true)) return false
        if (!row.check("name", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("text", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("label", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("street1", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("phone", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("email", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("new_title", WireAtom::readNonempty, Presence.Legacy)) return false
        return true
    }

    private fun readRewardGoal(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("reward", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("stars", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("have", WireAtom::readInteger, Presence.Required)) return false
        if (!row.check("reached", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("child", WireAtom::readRowId, Presence.Nullable)) return false
        return true
    }

    private fun readRowInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("row", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readRowOrHome(value: Any): Boolean {
        return WireAtom.readRowId(value) || readHouseholdKey(value)
    }

    private fun readRowStatus(value: Any): Boolean {
        return when (value) {
            "new", "update", "unchanged", "previously_removed", "invalid" -> true
            else -> false
        }
    }

    private fun readRulePart(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("part", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readSaveList(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("form", ::readListForm, Presence.Required)) return false
        return true
    }

    private fun readSaveService(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("service", ::readServiceDraft, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("track_delivery", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readSavedChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Nullable)) return false
        if (!row.check("repeated", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readSavedVisit(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        return true
    }

    private fun readScreenCalendar(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("shared_as", WireAtom::readText, Presence.Required)) return false
        if (!row.check("chosen", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("shown_as", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readScreenEditing(value: Any): Boolean {
        return when (value) {
            "off", "code", "anyone" -> true
            else -> false
        }
    }

    private fun readScreenHousehold(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("time_zone", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("week_starts", ::readWeekStart, Presence.Nullable)) return false
        if (!row.check("weather_place", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("weather_unit", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("apps", ::readAppSwitches, Presence.Required)) return false
        if (!row.check("app_access", ::readAppSurfaces, Presence.Required)) return false
        if (!row.check("can_manage_apps", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readScreenInfo(value: Any): Boolean {
        return readScreenHousehold(value) && WireAtom.only(value, setOf("name", "time_zone", "week_starts", "weather_place", "weather_unit", "apps", "app_access", "can_manage_apps"))
    }

    private fun readScreenLists(value: Any): Boolean {
        return readFaceLists(value) && WireAtom.only(value, setOf("people_list", "animals_list", "vehicles_list", "people", "animals", "vehicles", "appliances", "providers", "gone"))
    }

    private fun readScreenNote(value: Any): Boolean {
        return readPublicNote(value) && WireAtom.only(value, setOf("id", "edit_revision", "on", "text", "by", "private"))
    }

    private fun readScreenPage(value: Any): Boolean {
        return readFacePage(value) && WireAtom.only(value, setOf("id", "entity_type", "name", "picture", "left", "columns", "typed", "typed_unfilled", "free", "other_names", "providers", "looks_after", "notes", "supplies", "todos", "events"))
    }

    private fun readSearchYear(value: Any): Boolean {
        return WireAtom.readText(value) || WireAtom.readNumber(value)
    }

    private fun readSelectedVoice(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("settings", ::readVoiceSettings, Presence.Required)) return false
        return true
    }

    private fun readSentFiles(value: Any): Boolean {
        if (!readFileProgress(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("sent", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readServiceAcknowledged(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("acknowledged", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readServiceDelivery(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("pending", ::readPendingVisit, Presence.Nullable)) return false
        return true
    }

    private fun readServiceDraft(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Optional)) return false
        if (!row.check("work", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("on", WireAtom::readPartialDate, Presence.Replace)) return false
        if (!row.check("odometer", WireAtom::readNatural, Presence.Replace)) return false
        if (!row.check("unit", WireAtom::readDistanceUnit, Presence.Replace)) return false
        if (!row.check("note", WireAtom::readText, Presence.Replace)) return false
        if (!row.check("complete", ::readServiceReminder, Presence.Default, true)) return false
        return true
    }

    private fun readServiceHistory(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("options", ::readChoice, Presence.Required, true)) return false
        if (!row.check("records", ::readServiceRecord, Presence.Required, true)) return false
        if (!row.check("reminders", ::readServiceReminder, Presence.Required, true)) return false
        return true
    }

    private fun readServiceReceipt(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Nullable)) return false
        if (!row.check("repeated", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Optional)) return false
        return true
    }

    private fun readServiceRecord(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("work", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("work_label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("on", WireAtom::readPartialDate, Presence.Nullable)) return false
        if (!row.check("odometer", WireAtom::readUint, Presence.Nullable)) return false
        if (!row.check("unit", WireAtom::readDistanceUnit, Presence.Nullable)) return false
        if (!row.check("note", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readServiceReminder(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("every", WireAtom::readLength, Presence.Required)) return false
        if (!row.check("due", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("earliest", WireAtom::readDay, Presence.Maybe)) return false
        return true
    }

    private fun readSetAskChangesPolicyInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("mode", ::readChangeMode, Presence.Maybe)) return false
        if (!row.check("policy", ::readChangePolicy, Presence.Maybe)) return false
        if (!row.check("domain_overrides", ::readModeMap, Presence.Maybe)) return false
        return true
    }

    private fun readSetAskModelInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("model", ::readModelSetting, Presence.Replace)) return false
        if (!row.check("if_model", ::readModelSetting, Presence.Maybe)) return false
        return true
    }

    private fun readSetBy(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("by", ::readWhom, Presence.Nullable)) return false
        if (!row.check("how", ::readHowSet, Presence.Required)) return false
        if (!row.check("actor", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("at", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Nullable)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        return true
    }

    private fun readSetCalendarWhoseInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("whose", WireAtom::readRowId, Presence.Replace)) return false
        return true
    }

    private fun readSetClockOffsetInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("seconds", WireAtom::readInteger, Presence.Required)) return false
        return true
    }

    private fun readSetClockOffsetOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("clock_offset_seconds", WireAtom::readInteger, Presence.Required)) return false
        return true
    }

    private fun readSetColourInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Replace)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readSetContactTags(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("contact", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("tags", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readSetDetailInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("key", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("value", ::readStoredValue, Presence.Replace)) return false
        return true
    }

    private fun readSetDevicePersonInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("person", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("change", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("device_kind", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readSetDevicePersonOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Nullable)) return false
        if (!row.check("existing", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("status", ::readDeviceStatus, Presence.Required)) return false
        return true
    }

    private fun readSetDeviceSettingsInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("change", ::readDeviceSettingsChange, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readSetDeviceTypeInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device_type", ::readDeviceType, Presence.Required)) return false
        return true
    }

    private fun readSetDeviceTypeOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device_type", ::readDeviceType, Presence.Required)) return false
        return true
    }

    private fun readSetEventKindInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("kind", WireAtom::readText, Presence.Replace)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readSetEventNoteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("note", WireAtom::readText, Presence.Replace)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readSetEventWhomInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("for", WireAtom::readRowId, Presence.Replace, true)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readSetFreeDetailInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("value", WireAtom::readText, Presence.Required)) return false
        if (!row.check("previous_name", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readSetHousehold(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("change", ::readHouseholdChange, Presence.Required)) return false
        return true
    }

    private fun readSetHouseholdAppInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("app", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("enabled", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readSetKeySyncInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("on", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readSetKeySyncOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("on", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readSetNewEventsCalendarInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Replace)) return false
        return true
    }

    private fun readSetNodeSettingsInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("change", ::readNodeSettingsChange, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readSetNoteInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("note", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readSetOfflineInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("offline", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readSetOfflineOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("offline", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readSetPhotoInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("path", WireAtom::readText, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        return true
    }

    private fun readSetPrivateInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("table", ::readPrivateTable, Presence.Required)) return false
        if (!row.check("row", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readSetRecoveryInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("keep", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readSetRecoveryOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("words", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("secret_withheld", WireAtom::readYes, Presence.Optional)) return false
        return true
    }

    private fun readSetRulesVersionInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("version", WireAtom::readPositive, Presence.Required)) return false
        return true
    }

    private fun readSetRulesVersionOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("rules_version", WireAtom::readPositive, Presence.Required)) return false
        if (!row.check("held", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSetScreenCalendarInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("shown_as", WireAtom::readText, Presence.Replace)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readSetScreenCodeInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("code", WireAtom::readText, Presence.Replace)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readSetShownAsInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("key", WireAtom::readText, Presence.Required)) return false
        if (!row.check("shown_as", ::readShownAs, Presence.Required)) return false
        return true
    }

    private fun readSetTimingInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("timing", ::readCompatibleTiming, Presence.Replace)) return false
        return true
    }

    private fun readSetTitleInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readSetTodayBoardInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.alternatives(listOf("board", "preset"), reset = true)) return false
        if (!row.check("device", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("board", ::readTodayBoard, Presence.Maybe)) return false
        if (!row.check("preset", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("code", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readSetTodoAboutInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("about", WireAtom::readRowId, Presence.Required, true)) return false
        return true
    }

    private fun readSetVoiceSettingsInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("settings", ::readVoiceOptions, Presence.Replace)) return false
        return true
    }

    private fun readSetWakeInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("address", WireAtom::readText, Presence.Replace)) return false
        return true
    }

    private fun readSetupStop(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("reason", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("until", WireAtom::readMoment, Presence.Optional)) return false
        if (!row.check("retry_after_secs", WireAtom::readNatural, Presence.Maybe)) return false
        if (!row.check("what", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("ok", WireAtom::readNo, Presence.Optional)) return false
        if (!row.check("error", WireAtom::readNonempty, Presence.Optional)) return false
        if (!row.check("message", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("detail", WireAtom::readDiagnostic, Presence.Maybe)) return false
        return true
    }

    private fun readShown(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        if (!row.check("value", ::readStoredValue, Presence.Nullable)) return false
        if (!row.check("value_label", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("value_kind", ::readValueKind, Presence.Required)) return false
        if (!row.check("choices", ::readChoice, Presence.Required, true)) return false
        return true
    }

    private fun readShownAs(value: Any): Boolean {
        return when (value) {
            "everything", "busy_only", "off" -> true
            else -> false
        }
    }

    private fun readShownAsInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("key", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readShownAsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("shown_as", ::readShownAs, Presence.Required)) return false
        return true
    }

    private fun readSingleLine(value: Any): Boolean {
        return when (value) {
            "text" -> true
            else -> false
        }
    }

    private fun readSizeOption(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("size", ::readWidgetSize, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readSkipTodo(value: Any): Boolean {
        if (!readTodoInput(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("on", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("reminder", ::readReminder, Presence.Optional)) return false
        return true
    }

    private fun readSkipsNotJudged(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("event", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("why", ::readSkipsWhy, Presence.Required)) return false
        return true
    }

    private fun readSkipsWhy(value: Any): Boolean {
        return when (value) {
            "empty_list", "start_not_in_pattern", "pattern_not_understood", "too_much_work" -> true
            else -> false
        }
    }

    private fun readSnapshotInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("tables", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readSnapshotMember(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("adult", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("joined_at", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("removed_at", WireAtom::readNatural, Presence.Nullable)) return false
        return true
    }

    private fun readSnapshotMembership(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("devices", ::readSnapshotMember, Presence.Required, true)) return false
        if (!row.check("version", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("key_number", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSnapshotOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("hash", WireAtom::readDigest, Presence.Required)) return false
        if (!row.check("tables", ::readSnapshotTables, Presence.Optional)) return false
        if (!row.check("members", ::readSnapshotMembership, Presence.Maybe)) return false
        return true
    }

    private fun readSnapshotTables(value: Any): Boolean {
        return WireAtom.readDictionary(value, ::readDumpRows)
    }

    private fun readSpeaker(value: Any): Boolean {
        return when (value) {
            "person", "homefellow" -> true
            else -> false
        }
    }

    private fun readSpeechStrategy(value: Any): Boolean {
        return when (value) {
            "on_device", "system_tts", "home_node" -> true
            else -> false
        }
    }

    private fun readStanding(value: Any): Boolean {
        return when (value) {
            "winning", "lost", "taken_back", "ignored", "waiting" -> true
            else -> false
        }
    }

    private fun readStartInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("mailbox", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("household", WireAtom::readText, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("device_name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("device_type", ::readDeviceType, Presence.Maybe)) return false
        if (!row.check("time_zone", WireAtom::readNonempty, Presence.Maybe)) return false
        if (!row.check("week_starts", ::readWeekStart, Presence.Maybe)) return false
        if (!row.check("setup_children", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readStoredValue(value: Any): Boolean {
        return WireAtom.readText(value) || WireAtom.readInteger(value) || WireAtom.readFlag(value) || WireAtom.readNullValue(value)
    }

    private fun readSubject(value: Any): Boolean {
        return WireAtom.readRowId(value) || WireAtom.readNullValue(value)
    }

    private fun readSubmittedService(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("work", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("on", WireAtom::readPartialDate, Presence.Optional)) return false
        if (!row.check("odometer", WireAtom::readUint, Presence.Optional)) return false
        if (!row.check("unit", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("note", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("complete", ::readServiceReminder, Presence.Required, true)) return false
        return true
    }

    private fun readSubmittedVisit(value: Any): Boolean {
        if (!readVisitIdentity(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("service", ::readSubmittedService, Presence.Required)) return false
        return true
    }

    private fun readSuggestion(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("action")) {
            "vehicle" -> readItemSuggestion(value)
            "appliance" -> readItemSuggestion(value)
            "coverage" -> readItemSuggestion(value)
            "provider" -> readProviderSuggestion(value)
            else -> false
        }
    }

    private fun readSuppliedNames(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("names", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readSuppliedProvider(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("existing", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("for_whom", WireAtom::readRowId, Presence.Default, true)) return false
        return true
    }

    private fun readSurface(value: Any): Boolean {
        return when (value) {
            "personal", "board", "frame", "hidden" -> true
            else -> false
        }
    }

    private fun readSyncAnswer(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readSyncBehind(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("held_after", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncCarriedOn(value: Any): Boolean {
        if (!readSyncBehind(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("missing", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncClaim(value: Any): Boolean {
        if (!readSyncBehind(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("last", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncConflict(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("first", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("last", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncCopyRefused(value: Any): Boolean {
        if (!readSyncWhy(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("count", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncEntry(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        return true
    }

    private fun readSyncGap(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("expected", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("got", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncIgnored(value: Any): Boolean {
        if (!readSyncEntry(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readSyncInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("include_hash", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readSyncJoining(value: Any): Boolean {
        if (!readSyncMember(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("adult", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readSyncLimit(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("limit", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncLoaded(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("position", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("made_by", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readSyncMember(value: Any): Boolean {
        if (!readSyncNumber(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readSyncMissing(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("in_order", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("highest", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncNotice(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("type")) {
            "joined" -> readSyncJoining(value)
            "removed" -> readSyncMember(value)
            "recovery_changed" -> readSyncNumber(value)
            "this_device_removed" -> readSyncNumber(value)
            "membership_rejected" -> readSyncRejected(value)
            "bundle_rejected" -> readSyncRejectedBundle(value)
            "gap" -> readSyncGap(value)
            "missing" -> readSyncMissing(value)
            "key_unreadable" -> readSyncNumber(value)
            "list_mismatch" -> readNoFields(value)
            "different_bundle" -> readSyncConflict(value)
            "recovery_refused" -> readSyncWhy(value)
            "refused_as_not_a_member" -> readNoFields(value)
            "entry_ignored" -> readSyncIgnored(value)
            "entry_held" -> readSyncEntry(value)
            "own_entry_displaced" -> readSyncEntry(value)
            "too_far_behind" -> readSyncBehind(value)
            "copy_loaded" -> readSyncLoaded(value)
            "short_collect" -> readSyncShort(value)
            "copy_too_large" -> readSyncLimit(value)
            "recovery_words_changed" -> readNoFields(value)
            "backup_wanted" -> readNoFields(value)
            "wake_refused" -> readNoFields(value)
            "copy_refused" -> readSyncCopyRefused(value)
            "carried_on" -> readSyncCarriedOn(value)
            "bad_held_claim" -> readSyncClaim(value)
            "queue_refused" -> readSyncQueue(value)
            "copy_answered" -> readSyncAnswer(value)
            "other" -> readSyncOther(value)
            else -> false
        }
    }

    private fun readSyncNumber(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("number", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncOther(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("what", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readSyncOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("offline", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("sent", WireAtom::readEntryId, Presence.Required, true)) return false
        if (!row.check("received", WireAtom::readEntryId, Presence.Required, true)) return false
        if (!row.check("events", ::readSyncNotice, Presence.Required, true)) return false
        if (!row.check("stopped", ::readSyncStop, Presence.Nullable)) return false
        if (!row.check("hash", WireAtom::readDigest, Presence.Optional)) return false
        return true
    }

    private fun readSyncQueue(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("request", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("error", ::readMailboxFailure, Presence.Required)) return false
        return true
    }

    private fun readSyncRejected(value: Any): Boolean {
        if (!readSyncNumber(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("why", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readSyncRejectedBundle(value: Any): Boolean {
        if (!readSyncMember(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("why", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readSyncShort(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("position", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("last", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readSyncStop(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("reason")) {
            "offline" -> readNoFields(value)
            "no_answer" -> readNoFields(value)
            "wait_until" -> readWaitUntil(value)
            "removed" -> readNoFields(value)
            "not_a_member" -> readNoFields(value)
            "gap" -> readNoFields(value)
            "more_to_do" -> readNoFields(value)
            "recovery_refused" -> readNoFields(value)
            "stale_requests" -> readNoFields(value)
            "waiting_for_copy" -> readNoFields(value)
            "upgrade_required" -> readNoFields(value)
            "maintenance" -> readMaintenanceWait(value)
            "household_gone" -> readNoFields(value)
            "unreadable_response" -> readNoFields(value)
            "other" -> readSyncOther(value)
            else -> false
        }
    }

    private fun readSyncWhy(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("why", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readTabletHousehold(value: Any): Boolean {
        if (!readScreenHousehold(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("people_list", ::readListState, Presence.Required)) return false
        if (!row.check("animals_list", ::readListState, Presence.Required)) return false
        if (!row.check("vehicles_list", ::readListState, Presence.Required)) return false
        if (!row.check("weather_lat", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("weather_lon", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readTabletInfo(value: Any): Boolean {
        return readTabletHousehold(value) && WireAtom.only(value, setOf("name", "time_zone", "week_starts", "weather_place", "weather_unit", "apps", "app_access", "can_manage_apps", "people_list", "animals_list", "vehicles_list", "weather_lat", "weather_lon"))
    }

    private fun readTakeBackStar(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("tick", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("entry", WireAtom::readEntryId, Presence.Legacy)) return false
        if (!row.check("code", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readTakeBackTickInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("tick", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readTakeCalendarReadingInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("reading", ::readCalendarReading, Presence.Required)) return false
        return true
    }

    private fun readTakeNearFileOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("file", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("files_owed", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readTakeOverCalendarInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("calendar", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("key", WireAtom::readText, Presence.Required)) return false
        if (!row.check("restore_from", WireAtom::readRowId, Presence.Optional)) return false
        return true
    }

    private fun readTaskDetail(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("edit_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("title", WireAtom::readText, Presence.Required)) return false
        if (!row.check("note", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("who", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("status", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("shows_before", WireAtom::readLength, Presence.Nullable)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("gone", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("timing", ::readTiming, Presence.Required)) return false
        if (!row.check("appointment", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("about", WireAtom::readRowId, Presence.Required, true)) return false
        if (!row.check("added_by", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("ticks", ::readTodoTick, Presence.Required, true)) return false
        if (!row.check("due", ::readDueTodo, Presence.Nullable)) return false
        return true
    }

    private fun readTaskStop(value: Any): Boolean {
        return when (value) {
            "event_cancelled", "event_gone", "occurrence_skipped", "todo_ended" -> true
            else -> false
        }
    }

    private fun readTestAskModelInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("model", ::readModelSetting, Presence.Maybe)) return false
        if (!row.check("models_folder", WireAtom::readNonempty, Presence.Maybe)) return false
        return true
    }

    private fun readTestAskModelOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("test", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readTestAskModelResultInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("test", WireAtom::readNonempty, Presence.Required)) return false
        return true
    }

    private fun readTestBundle(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("first", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("household", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("key_number", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("last", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("sealed", WireAtom::readText, Presence.Required)) return false
        if (!row.check("signature", WireAtom::readText, Presence.Required)) return false
        if (!row.check("version", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readTested(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("seconds", WireAtom::readNumber, Presence.Required)) return false
        return true
    }

    private fun readTextMap(value: Any): Boolean {
        return WireAtom.readDictionary(value, WireAtom::readText)
    }

    private fun readThinking(value: Any): Boolean {
        return when (value) {
            "off", "short", "full" -> true
            else -> false
        }
    }

    private fun readTickChore(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chore", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("child", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readTickListItem(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("item", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("ticked", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readTickTodo(value: Any): Boolean {
        if (!readTodoInput(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("on", WireAtom::readDay, Presence.Maybe)) return false
        if (!row.check("done_by", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("reminder", ::readReminder, Presence.Optional)) return false
        return true
    }

    private fun readTie(value: Any): Boolean {
        return when (value) {
            "before", "appointment" -> true
            else -> false
        }
    }

    private fun readTieAppointmentInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("event", WireAtom::readRowId, Presence.Replace)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Legacy)) return false
        if (!row.check("starts", ::readEventStart, Presence.Legacy)) return false
        return true
    }

    private fun readTiming(value: Any): Boolean {
        return when ((value as? JSONObject)?.opt("way")) {
            "none" -> readNoFields(value)
            "on" -> readOnDay(value)
            "before_event" -> readBeforeEvent(value)
            "before_todo" -> readBeforeTodo(value)
            "repeats" -> readRepeating(value)
            else -> false
        }
    }

    private fun readTimingOffset(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("days_before", WireAtom::readUint, Presence.Default)) return false
        return true
    }

    private fun readTimingSaved(value: Any): Boolean {
        if (!readUndoReceipt(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Legacy)) return false
        return true
    }

    private fun readToAsk(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("ask", WireAtom::readText, Presence.Required)) return false
        if (!row.check("answer", WireAtom::readText, Presence.Required)) return false
        if (!row.check("no", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("hint", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("choices", ::readWhomChoice, Presence.Required, true)) return false
        if (!row.check("job", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("subjects", ::readWhomChoice, Presence.Required, true)) return false
        if (!row.check("no_action", ::readGuidedNo, Presence.Required)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Required)) return false
        return true
    }

    private fun readTodayBoard(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("preset", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("widgets", ::readWidgetPlacement, Presence.Required, true)) return false
        return true
    }

    private fun readTodayBoardInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("device", WireAtom::readRowId, Presence.Maybe)) return false
        return true
    }

    private fun readTodayBoardOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("board", ::readResolvedTodayBoard, Presence.Required)) return false
        return true
    }

    private fun readTodayInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("today", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("everyone", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readTodoChange(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("title", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("who", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("note", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("shows_before", WireAtom::readLength, Presence.Maybe)) return false
        if (!row.check("timing", ::readTiming, Presence.Optional)) return false
        if (!row.check("about", WireAtom::readRowId, Presence.Optional, true)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Optional)) return false
        if (!row.check("revision", WireAtom::readRevision, Presence.Maybe)) return false
        if (!row.check("done_by", WireAtom::readRowId, Presence.Maybe)) return false
        if (!row.check("keep_done", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("last_done", WireAtom::readDay, Presence.Optional)) return false
        return true
    }

    private fun readTodoInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", WireAtom::readRowId, Presence.Required)) return false
        return true
    }

    private fun readTodoOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todo", ::readTaskDetail, Presence.Required)) return false
        return true
    }

    private fun readTodoTick(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("on", WireAtom::readDay, Presence.Required)) return false
        if (!row.check("by", WireAtom::readRowId, Presence.Nullable)) return false
        if (!row.check("skipped", WireAtom::readFlag, Presence.Required)) return false
        return true
    }

    private fun readTodosOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("todos", ::readConsoleTask, Presence.Required, true)) return false
        return true
    }

    private fun readTogglePhotoVote(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("pick", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("on", WireAtom::readFlag, Presence.Maybe)) return false
        return true
    }

    private fun readTryOpenBundleInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("bundle", ::readTestBundle, Presence.Required)) return false
        return true
    }

    private fun readTryOpenBundleOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("opened", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("key_number", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("why", WireAtom::readText, Presence.Optional)) return false
        return true
    }

    private fun readTurnInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("chat", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("turn", WireAtom::readRowId, Presence.Legacy)) return false
        return true
    }

    private fun readUndo(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        return true
    }

    private fun readUndoOnScreen(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        return true
    }

    private fun readUndoReceipt(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry", WireAtom::readEntryId, Presence.Nullable)) return false
        if (!row.check("repeated", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readUndone(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entry", WireAtom::readEntryId, Presence.Required)) return false
        if (!row.check("undoes", WireAtom::readEntryId, Presence.Required)) return false
        if (!row.check("repeated", WireAtom::readFlag, Presence.Optional)) return false
        return true
    }

    private fun readUnreadablePattern(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("problem", ::readPatternProblem, Presence.Required)) return false
        return true
    }

    private fun readUpdateList(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("list", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("icon", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("private", WireAtom::readFlag, Presence.Maybe)) return false
        return true
    }

    private fun readValueKind(value: Any): Boolean {
        return when (value) {
            "text", "number", "yes_no", "day", "day_year_optional", "day_optional", "any_date", "moment", "length", "choice", "row" -> true
            else -> false
        }
    }

    private fun readVariantOption(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("label", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readVehicleFields(value: Any): Boolean {
        if (!readProductFields(value)) return false
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("year", WireAtom::readInteger, Presence.Maybe)) return false
        if (!row.check("plate", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("vin", WireAtom::readText, Presence.Maybe)) return false
        if (!row.check("registration_expires", WireAtom::readPartialDate, Presence.Maybe)) return false
        return true
    }

    private fun readVisibleType(value: Any): Boolean {
        return when (value) {
            "person", "animal" -> true
            else -> false
        }
    }

    private fun readVisitIdentity(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("access_revision", WireAtom::readRevision, Presence.Required)) return false
        if (!row.check("delivery", WireAtom::readDeliveryId, Presence.Required)) return false
        return true
    }

    private fun readVoiceCatalogInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("platform", ::readVoicePlatform, Presence.Maybe)) return false
        if (!row.check("memory_bytes", WireAtom::readPositive, Presence.Maybe)) return false
        if (!row.check("is_32bit_arm", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("has_home_node", WireAtom::readFlag, Presence.Default)) return false
        return true
    }

    private fun readVoiceCatalogOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("models", ::readVoiceModel, Presence.Required, true)) return false
        if (!row.check("voices", ::readVoicePreset, Presence.Required, true)) return false
        if (!row.check("plan", ::readVoicePlan, Presence.Nullable)) return false
        return true
    }

    private fun readVoiceKeytermsOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("keyterms", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readVoiceModel(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("role", ::readVoiceRole, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("file", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("bytes", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("sha256", WireAtom::readDigest, Presence.Required)) return false
        if (!row.check("size_words", WireAtom::readText, Presence.Required)) return false
        if (!row.check("line", WireAtom::readText, Presence.Required)) return false
        if (!row.check("notice", WireAtom::readText, Presence.Required)) return false
        if (!row.check("memory_needed", WireAtom::readNatural, Presence.Required)) return false
        if (!row.check("languages", WireAtom::readText, Presence.Required, true)) return false
        if (!row.check("recommended", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("platforms", ::readVoicePlatform, Presence.Optional, true)) return false
        if (!row.check("url", WireAtom::readText, Presence.Optional)) return false
        if (!row.check("voices", ::readVoicePreset, Presence.Optional, true)) return false
        return true
    }

    private fun readVoiceOptions(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("read_aloud", ::readReadAloud, Presence.Default)) return false
        if (!row.check("voice_id", WireAtom::readText, Presence.Default)) return false
        if (!row.check("speech_rate", WireAtom::readNumber, Presence.Default)) return false
        if (!row.check("wake_word_enabled", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("wake_phrase", WireAtom::readText, Presence.Default)) return false
        if (!row.check("auto_send_on_pause", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("follow_up_window_secs", WireAtom::readUint, Presence.Default)) return false
        return true
    }

    private fun readVoicePlan(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("vad_id", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("kws_id", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("stt_id", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("tts_id", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("tts_strategy", ::readSpeechStrategy, Presence.Required)) return false
        if (!row.check("sequential_unload", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("total_download_bytes", WireAtom::readNatural, Presence.Required)) return false
        return true
    }

    private fun readVoicePlatform(value: Any): Boolean {
        return when (value) {
            "ios", "macos", "android" -> true
            else -> false
        }
    }

    private fun readVoicePrepareSpokenInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("text", WireAtom::readText, Presence.Required)) return false
        if (!row.check("finish", WireAtom::readFlag, Presence.Default)) return false
        if (!row.check("previous", WireAtom::readText, Presence.Maybe)) return false
        return true
    }

    private fun readVoicePrepareSpokenOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("cleaned", WireAtom::readText, Presence.Required)) return false
        if (!row.check("chunks", WireAtom::readText, Presence.Required, true)) return false
        return true
    }

    private fun readVoicePreset(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("line", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readVoiceRole(value: Any): Boolean {
        return when (value) {
            "vad", "kws", "stt", "tts" -> true
            else -> false
        }
    }

    private fun readVoiceSettings(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("read_aloud", ::readReadAloud, Presence.Required)) return false
        if (!row.check("voice_id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("speech_rate", WireAtom::readNumber, Presence.Required)) return false
        if (!row.check("wake_word_enabled", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("wake_phrase", WireAtom::readText, Presence.Required)) return false
        if (!row.check("auto_send_on_pause", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("follow_up_window_secs", WireAtom::readUint, Presence.Required)) return false
        return true
    }

    private fun readWaitUntil(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("until", WireAtom::readMoment, Presence.Required)) return false
        return true
    }

    private fun readWatchAuthOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("url", WireAtom::readNonempty, Presence.Required)) return false
        if (!row.check("headers", ::readTextMap, Presence.Required)) return false
        return true
    }

    private fun readWeekAroundInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("day", WireAtom::readDay, Presence.Required)) return false
        return true
    }

    private fun readWeekAroundOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("from", WireAtom::readMoment, Presence.Required)) return false
        if (!row.check("to", WireAtom::readMoment, Presence.Required)) return false
        return true
    }

    private fun readWeekStart(value: Any): Boolean {
        return when (value) {
            "monday", "sunday" -> true
            else -> false
        }
    }

    private fun readWeekday(value: Any): Boolean {
        return when (value) {
            "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday" -> true
            else -> false
        }
    }

    private fun readWhoSetInput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("table", WireAtom::readText, Presence.Required)) return false
        if (!row.check("row", ::readRowOrHome, Presence.Required)) return false
        if (!row.check("column", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readWhoSetOutput(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("set_by", ::readSetBy, Presence.Nullable)) return false
        return true
    }

    private fun readWhom(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("entity", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("colour", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readWhomChoice(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readRowId, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        return true
    }

    private fun readWidgetPlacement(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("on", WireAtom::readFlag, Presence.Required)) return false
        if (!row.check("variant", WireAtom::readText, Presence.Required)) return false
        if (!row.check("size", ::readWidgetSize, Presence.Required)) return false
        return true
    }

    private fun readWidgetSize(value: Any): Boolean {
        return when (value) {
            "6x2", "12x1", "8x1", "6x1", "4x1", "3x1" -> true
            else -> false
        }
    }

    private fun readWidgetSpec(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("id", WireAtom::readText, Presence.Required)) return false
        if (!row.check("name", WireAtom::readText, Presence.Required)) return false
        if (!row.check("app", WireAtom::readText, Presence.Nullable)) return false
        if (!row.check("variants", ::readVariantOption, Presence.Required, true)) return false
        if (!row.check("sizes", ::readSizeOption, Presence.Required, true)) return false
        return true
    }

    private fun readWriteIntent(value: Any): Boolean {
        val row = WireFields(value as? JSONObject ?: return false)
        if (!row.check("state", ::readWriteState, Presence.Required)) return false
        if (!row.check("source_id", WireAtom::readText, Presence.Nullable)) return false
        return true
    }

    private fun readWriteState(value: Any): Boolean {
        return when (value) {
            "to_write", "written" -> true
            else -> false
        }
    }

    private fun readWritten(value: Any): Boolean {
        return when (value) {
            "written" -> true
            else -> false
        }
    }
}
