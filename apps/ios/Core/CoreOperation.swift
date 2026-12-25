// Generated from crates/commands/src/catalog.rs by scripts/contracts/clients.py --write.

enum CoreOperation: String, Sendable {
    case ping
    case status
    case snapshot
    case start
    case invite
    case join
    case recover
    case abandonRecovery = "abandon_recovery"
    case remove
    case setRecovery = "set_recovery"
    case recoveryWords = "recovery_words"
    case recoveryShown = "recovery_shown"
    case devices
    case setDeviceType = "set_device_type"
    case setTitle = "set_title"
    case setNote = "set_note"
    case makeNeeding = "make_needing"
    case undo
    case todos
    case takeCalendarReading = "take_calendar_reading"
    case addEvent = "add_event"
    case eventWritten = "event_written"
    case calendarWrites = "calendar_writes"
    case events
    case setEventFor = "set_event_for"
    case addPerson = "add_person"
    case setNewEventsCalendar = "set_new_events_calendar"
    case history
    case sync
    case watchAuth = "watch_auth"
    case setOffline = "set_offline"
    case setClockOffset = "set_clock_offset"
    case setRulesVersion = "set_rules_version"
    case tryOpenBundle = "try_open_bundle"
    case household
    case setHousehold = "set_household"
    case setHouseholdApp = "set_household_app"
    case planRegistration = "plan_registration"
    case planAppliance = "plan_appliance"
    case addEntity = "add_entity"
    case changeEntity = "change_entity"
    case editEntity = "edit_entity"
    case markGone = "mark_gone"
    case deleteEntity = "delete_entity"
    case mergePeople = "merge_people"
    case bringBack = "bring_back"
    case setDetail = "set_detail"
    case setFreeDetail = "set_free_detail"
    case removeDetail = "remove_detail"
    case addOtherName = "add_other_name"
    case removeOtherName = "remove_other_name"
    case otherNames = "other_names"
    case addUse = "add_use"
    case addUses = "add_uses"
    case removeUse = "remove_use"
    case serviceDelivery = "service_delivery"
    case acknowledgeService = "acknowledge_service"
    case saveService = "save_service"
    case restockSupply = "restock_supply"
    case removeService = "remove_service"
    case addNote = "add_note"
    case changeNote = "change_note"
    case removeNote = "remove_note"
    case notes
    case entityPage = "entity_page"
    case homeLists = "home_lists"
    case find
    case choices
    case detailChoices = "detail_choices"
    case detailsFor = "details_for"
    case label
    case guidedQuestions = "guided_questions"
    case answerQuestion = "answer_question"
    case lookups
    case lookup
    case addTodo = "add_todo"
    case changeTodo = "change_todo"
    case setTodoAbout = "set_todo_about"
    case setTiming = "set_timing"
    case tieAppointment = "tie_appointment"
    case tick
    case skip
    case takeBackTick = "take_back_tick"
    case notNeeded = "not_needed"
    case reopen
    case removeTodo = "remove_todo"
    case todo
    case due
    case today
    case todayBoard = "today_board"
    case setTodayBoard = "set_today_board"
    case agenda
    case weekAround = "week_around"
    case notificationPlan = "notification_plan"
    case notificationsScheduled = "notifications_scheduled"
    case calendars
    case likelyCalendarMatches = "likely_calendar_matches"
    case linkLocalCalendar = "link_local_calendar"
    case unlinkLocalCalendar = "unlink_local_calendar"
    case takeOverCalendar = "take_over_calendar"
    case setCalendarWhose = "set_calendar_whose"
    case setShownAs = "set_shown_as"
    case shownAs = "shown_as"
    case removeEventFor = "remove_event_for"
    case setEventWhom = "set_event_whom"
    case setEventKind = "set_event_kind"
    case setEventNote = "set_event_note"
    case changeEvent = "change_event"
    case changeOwnEvent = "change_own_event"
    case removeEvent = "remove_event"
    case removeOwnEvent = "remove_own_event"
    case addFile = "add_file"
    case setPhoto = "set_photo"
    case sendFiles = "send_files"
    case fetchFiles = "fetch_files"
    case fetchFile = "fetch_file"
    case filePath = "file_path"
    case nearHello = "near_hello"
    case nearCheck = "near_check"
    case nearConfirmation = "near_confirmation"
    case missingFiles = "missing_files"
    case copyLimits = "copy_limits"
    case copyHash = "copy_hash"
    case nearJoined = "near_joined"
    case nearAmIIn = "near_am_i_in"
    case setKeySync = "set_key_sync"
    case admitNear = "admit_near"
    case cancelNear = "cancel_near"
    case nearFiles = "near_files"
    case filesOwed = "files_owed"
    case takeNearFile = "take_near_file"
    case nearFilesNotHeld = "near_files_not_held"
    case backupInfo = "backup_info"
    case carryOnWithoutCopy = "carry_on_without_copy"
    case setWake = "set_wake"
    case recoveryChangeSeen = "recovery_change_seen"
    case keptHouseholds = "kept_households"
    case recoveryMade = "recovery_made"
    case joinNear = "join_near"
    case loadNear = "load_near"
    case writeBackup = "write_backup"
    case loadBackup = "load_backup"
    case copyRead = "copy_read"
    case copyWrite = "copy_write"
    case event
    case eventTodos = "event_todos"
    case goneReasons = "gone_reasons"
    case whoSet = "who_set"
    case setDevicePerson = "set_device_person"
    case forgetHousehold = "forget_household"
    case lists
    case list
    case saveList = "save_list"
    case addList = "add_list"
    case changeList = "change_list"
    case removeList = "remove_list"
    case addListItems = "add_list_items"
    case tickListItem = "tick_list_item"
    case removeListItem = "remove_list_item"
    case editListItem = "edit_list_item"
    case clearTicked = "clear_ticked"
    case chores
    case addChore = "add_chore"
    case changeChore = "change_chore"
    case removeChore = "remove_chore"
    case tickChore = "tick_chore"
    case takeBackStar = "take_back_star"
    case addReward = "add_reward"
    case changeReward = "change_reward"
    case removeReward = "remove_reward"
    case giveReward = "give_reward"
    case deviceSettings = "device_settings"
    case setDeviceSettings = "set_device_settings"
    case setNodeSettings = "set_node_settings"
    case setScreenCalendar = "set_screen_calendar"
    case setScreenCode = "set_screen_code"
    case checkScreenCode = "check_screen_code"
    case undoOnScreen = "undo_on_screen"
    case colours
    case setColour = "set_colour"
    case setPrivate = "set_private"
    case ask
    case askStep = "ask_step"
    case askStop = "ask_stop"
    case askChats = "ask_chats"
    case askChat = "ask_chat"
    case askDeleteChat = "ask_delete_chat"
    case askModel = "ask_model"
    case setAskModel = "set_ask_model"
    case testAskModel = "test_ask_model"
    case testAskModelResult = "test_ask_model_result"
    case askWarm = "ask_warm"
    case askWarmStop = "ask_warm_stop"
    case askReleaseModel = "ask_release_model"
    case askPause = "ask_pause"
    case askLogNote = "ask_log_note"
    case askSpeedCheck = "ask_speed_check"
    case askSpeedCheckState = "ask_speed_check_state"
    case askConfirmProposal = "ask_confirm_proposal"
    case askDismissProposal = "ask_dismiss_proposal"
    case askUndoProposal = "ask_undo_proposal"
    case askChangesPolicy = "ask_changes_policy"
    case setAskChangesPolicy = "set_ask_changes_policy"
    case voiceCatalog = "voice_catalog"
    case voiceSettings = "voice_settings"
    case setVoiceSettings = "set_voice_settings"
    case voiceKeyterms = "voice_keyterms"
    case voicePrepareSpoken = "voice_prepare_spoken"
    case contactsList = "contacts_list"
    case contactGet = "contact_get"
    case addContact = "add_contact"
    case changeContact = "change_contact"
    case removeContact = "remove_contact"
    case setContactTags = "set_contact_tags"
    case setCardYear = "set_card_year"
    case contactsPreviewCsv = "contacts_preview_csv"
    case contactsImportCsv = "contacts_import_csv"
    case contactsExportCsv = "contacts_export_csv"
    case photoCollections = "photo_collections"
    case photoCollection = "photo_collection"
    case addPhotoCollection = "add_photo_collection"
    case changePhotoCollection = "change_photo_collection"
    case removePhotoCollection = "remove_photo_collection"
    case addPhotoPick = "add_photo_pick"
    case removePhotoPick = "remove_photo_pick"
    case togglePhotoVote = "toggle_photo_vote"
    case hubPhotoAlbums = "hub_photo_albums"
    case hubPhotoFeed = "hub_photo_feed"
    case hubPhotoAsset = "hub_photo_asset"
    case hubPhotoPeople = "hub_photo_people"
    case hubPhotoSearch = "hub_photo_search"
    case hubAskStart = "hub_ask_start"
    case hubAskPoll = "hub_ask_poll"
}

extension CoreRequest where Reply == Undone {
    static func undo(entry: EntryID) -> Self {
        let command = Command(.undo, saves: true, [
            "entry": entry,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == EventAdded {
    static func addEvent(draft: EventCreation) -> Self {
        Self(command: Command(.addEvent, saves: true, payload: draft), member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func setHousehold(change: HouseholdChange) -> Self {
        let command = Command(.setHousehold, saves: true, [
            "change": change,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == RegistrationPlan {
    static func planRegistration(today: Day, expires: PartialDate?) -> Self {
        var command = Command(.planRegistration, saves: false, [
            "today": today,
        ])
        if let expires { command.fields["expires"] = expires }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == AppliancePlan {
    static func planAppliance(entity: NewEntity, with: AddedWith?, choices: ApplianceChoices) -> Self {
        var command = Command(.planAppliance, saves: false, [
            "entity": entity,
            "choices": choices,
        ])
        if let with { command.fields["with"] = with }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func addEntity(entity: NewEntity, with: AddedWith?) -> Self {
        var command = Command(.addEntity, saves: true, [
            "entity": entity,
        ])
        if let with { command.fields["with"] = with }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func editEntity(entity: RowID, edit: EntityPageEdit) -> Self {
        let command = Command(.editEntity, saves: true, [
            "entity": entity,
            "edit": edit,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == PeopleMerged {
    static func mergePeople(from: RowID, into: RowID) -> Self {
        let command = Command(.mergePeople, saves: true, [
            "from": from,
            "into": into,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func addUses(provider: RowID, job: String, entities: [RowID?]) -> Self {
        let command = Command(.addUses, saves: true, [
            "provider": provider,
            "job": job,
            "entities": entities,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == ServiceDelivery {
    static func serviceDelivery(entity: RowID) -> Self {
        let command = Command(.serviceDelivery, saves: false, [
            "entity": entity,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == ServiceAcknowledged {
    static func acknowledgeService(entity: RowID, delivery: String) -> Self {
        let command = Command(.acknowledgeService, saves: false, [
            "entity": entity,
            "delivery": delivery,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func saveService(entity: RowID, service: ServicePayload, revision: String?, trackDelivery: Bool?) -> Self {
        let input = WireSaveService(
            entity: entity, service: service, revision: revision, trackDelivery: trackDelivery
        )
        return Self(command: Command(.saveService, saves: true, payload: input), member: nil, decode: { data in
            try CoreJSON.decoder.decode(WireServiceReceipt.self, from: data).saved(for: input.expectedID)
        })
    }
}

struct WireSaveService: Encodable, Sendable {
    let entity: RowID
    let service: ServicePayload
    let revision: String?
    let trackDelivery: Bool?
}

extension CoreRequest where Reply == Done {
    static func restockSupply(entity: RowID, list: RowID, detail: String, item: String) -> Self {
        let command = Command(.restockSupply, saves: true, [
            "entity": entity,
            "list": list,
            "detail": detail,
            "item": item,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func removeService(revision: String, service: RowID) -> Self {
        let input = WireRemoveService(
            revision: revision, service: service
        )
        return Self(command: Command(.removeService, saves: true, payload: input), member: nil, decode: { data in
            try CoreJSON.decoder.decode(WireServiceReceipt.self, from: data).saved(for: input.expectedID)
        })
    }
}

struct WireRemoveService: Encodable, Sendable {
    let revision: String
    let service: RowID
}

extension CoreRequest where Reply == EntityPage {
    static func entityPage(entity: RowID, today: Day) -> Self {
        let command = Command(.entityPage, saves: false, [
            "entity": entity,
            "today": today,
        ])
        return Self(command: command, member: "page")
    }
}

extension CoreRequest where Reply == [DetailField] {
    static func detailsFor(type: EntityType, kind: String?) -> Self {
        var command = Command(.detailsFor, saves: false, [
            "type": type,
        ])
        if let kind { command.fields["kind"] = kind }
        return Self(command: command, member: "details")
    }
}

extension CoreRequest where Reply == [GuidedQuestion] {
    static func guidedQuestions(limit: Int) -> Self {
        let command = Command(.guidedQuestions, saves: false, [
            "limit": limit,
        ])
        return Self(command: command, member: "questions")
    }
}

extension CoreRequest where Reply == Done {
    static func answerQuestion(question: String, answer: GuidedAnswer, place: String?, revision: String?) -> Self {
        var command = Command(.answerQuestion, saves: true, [
            "question": question,
            "answer": answer,
        ])
        if let place { command.fields["place"] = place }
        if let revision { command.fields["revision"] = revision }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == AddedTodo {
    static func addTodo(draft: NewTodo) -> Self {
        Self(command: Command(.addTodo, saves: true, payload: draft), member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func changeTodo(todo: RowID, change: TodoChange) -> Self {
        let command = Command(.changeTodo, saves: true, [
            "todo": todo,
            "change": change,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func tick(todo: RowID, on: Day, doneBy: RowID?, reminder: ReminderReview?) -> Self {
        var command = Command(.tick, saves: true, [
            "todo": todo,
            "on": on,
        ])
        if let doneBy { command.fields["done_by"] = doneBy }
        if let reminder { command.fields["reminder"] = reminder }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func skip(todo: RowID, on: Day, reminder: ReminderReview?) -> Self {
        var command = Command(.skip, saves: true, [
            "todo": todo,
            "on": on,
        ])
        if let reminder { command.fields["reminder"] = reminder }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func removeTodo(todo: RowID, revision: String) -> Self {
        let command = Command(.removeTodo, saves: true, [
            "todo": todo,
            "revision": revision,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Agenda {
    static func agenda(from: Moment, to: Moment, includeCancelled: Bool, includeGone: Bool, forDisplay: Bool) -> Self {
        let command = Command(.agenda, saves: false, [
            "from": from,
            "to": to,
            "include_cancelled": includeCancelled,
            "include_gone": includeGone,
            "for_display": forDisplay,
        ])
        return Self(command: command, member: "agenda")
    }
}

extension CoreRequest where Reply == Done {
    static func saveList(form: FamilyListForm) -> Self {
        let command = Command(.saveList, saves: true, [
            "form": form,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func removeList(list: RowID, by: RowID?) -> Self {
        var command = Command(.removeList, saves: true, [
            "list": list,
        ])
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func addListItems(addition: ListAddition) -> Self {
        Self(command: Command(.addListItems, saves: true, payload: addition), member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func tickListItem(item: RowID, ticked: Bool, by: RowID?) -> Self {
        var command = Command(.tickListItem, saves: true, [
            "item": item,
            "ticked": ticked,
        ])
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func removeListItem(item: RowID, by: RowID?) -> Self {
        var command = Command(.removeListItem, saves: true, [
            "item": item,
        ])
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func editListItem(item: RowID, text: String, by: RowID?) -> Self {
        var command = Command(.editListItem, saves: true, [
            "item": item,
            "text": text,
        ])
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func clearTicked(list: RowID, by: RowID?) -> Self {
        var command = Command(.clearTicked, saves: true, [
            "list": list,
        ])
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func tickChore(chore: RowID, child: RowID, on: Day, revision: String?, by: RowID?) -> Self {
        var command = Command(.tickChore, saves: true, [
            "chore": chore,
            "child": child,
            "on": on,
        ])
        if let revision { command.fields["revision"] = revision }
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func takeBackStar(tick: RowID, entry: EntryID?, code: String?, by: RowID?) -> Self {
        var command = Command(.takeBackStar, saves: true, [
            "tick": tick,
        ])
        if let entry { command.fields["entry"] = entry }
        if let code { command.fields["code"] = code }
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func giveReward(reward: RowID, on: Day, revision: String?, code: String?, by: RowID?) -> Self {
        var command = Command(.giveReward, saves: true, [
            "reward": reward,
            "on": on,
        ])
        if let revision { command.fields["revision"] = revision }
        if let code { command.fields["code"] = code }
        if let by { command.fields["by"] = by }
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func undoOnScreen(entry: EntryID) -> Self {
        let command = Command(.undoOnScreen, saves: true, [
            "entry": entry,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == [Contact] {
    static func contactsList(filter: ContactsFilter) -> Self {
        Self(command: Command(.contactsList, saves: false, payload: filter), member: "contacts")
    }
}

extension CoreRequest where Reply == Contact {
    static func contactGet(contact: RowID) -> Self {
        let command = Command(.contactGet, saves: false, [
            "contact": contact,
        ])
        return Self(command: command, member: "contact")
    }
}

extension CoreRequest where Reply == AddedContact {
    static func addContact(contact: NewContact) -> Self {
        let command = Command(.addContact, saves: true, [
            "contact": contact,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func changeContact(contact: RowID, change: ContactChange) -> Self {
        let command = Command(.changeContact, saves: true, [
            "contact": contact,
            "change": change,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func removeContact(contact: RowID) -> Self {
        let command = Command(.removeContact, saves: true, [
            "contact": contact,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func setContactTags(contact: RowID, tags: [String]) -> Self {
        let command = Command(.setContactTags, saves: true, [
            "contact": contact,
            "tags": tags,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func setCardYear(card: CardYearForm) -> Self {
        Self(command: Command(.setCardYear, saves: true, payload: card), member: nil)
    }
}

extension CoreRequest where Reply == CsvPreview {
    static func contactsPreviewCsv(file: CsvImport) -> Self {
        Self(command: Command(.contactsPreviewCsv, saves: false, payload: file), member: "preview")
    }
}

extension CoreRequest where Reply == CsvImported {
    static func contactsImportCsv(file: CsvImport) -> Self {
        Self(command: Command(.contactsImportCsv, saves: true, payload: file), member: nil)
    }
}

extension CoreRequest where Reply == CsvExported {
    static func contactsExportCsv(options: CsvExport) -> Self {
        Self(command: Command(.contactsExportCsv, saves: false, payload: options), member: nil)
    }
}

extension CoreRequest where Reply == [PhotoCollection] {
    static func photoCollections(filter: PhotoCollectionsFilter) -> Self {
        Self(command: Command(.photoCollections, saves: false, payload: filter), member: "collections")
    }
}

extension CoreRequest where Reply == PhotoCollectionPage {
    static func photoCollection(collection: RowID) -> Self {
        let command = Command(.photoCollection, saves: false, [
            "collection": collection,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == AddedPhotoCollection {
    static func addPhotoCollection(collection: NewPhotoCollection) -> Self {
        let command = Command(.addPhotoCollection, saves: true, [
            "collection": collection,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func changePhotoCollection(collection: RowID, change: PhotoCollectionChange) -> Self {
        let command = Command(.changePhotoCollection, saves: true, [
            "collection": collection,
            "change": change,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func removePhotoCollection(collection: RowID, revision: String) -> Self {
        let command = Command(.removePhotoCollection, saves: true, [
            "collection": collection,
            "revision": revision,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == AddedPhotoPick {
    static func addPhotoPick(photo: PhotoPickForm) -> Self {
        Self(command: Command(.addPhotoPick, saves: true, payload: photo), member: nil)
    }
}

extension CoreRequest where Reply == Done {
    static func removePhotoPick(pick: RowID) -> Self {
        let command = Command(.removePhotoPick, saves: true, [
            "pick": pick,
        ])
        return Self(command: command, member: nil)
    }
}

extension CoreRequest where Reply == PhotoVoted {
    static func togglePhotoVote(pick: RowID, on: Bool?) -> Self {
        var command = Command(.togglePhotoVote, saves: true, [
            "pick": pick,
        ])
        if let on { command.fields["on"] = on }
        return Self(command: command, member: nil)
    }
}
