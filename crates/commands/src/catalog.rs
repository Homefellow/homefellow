//! V1 command names and routing. A typed entry also specifies each checked
//! Args reader, the Rust value it must produce, the reply and retry policy.
//! Client adapters use these names, fields and reply types.
use crate::args::{done, to_json, Args};
use crate::calendar::{write_json, EventCreation};
use crate::contacts::CardYearForm;
use crate::delivery::{ServiceAcknowledged, ServiceDelivery};
use crate::error::Failure;
use crate::family::ListAddition;
use crate::photos::PhotoPickForm;
use crate::{Access, AppGate, CommandKind, Commands, Effect, Policy};
use homefellow_core::{
    family_lists::ListForm,
    home::{
        AddedWith, ApplianceChoices, AppliancePlan, DetailField, EntityPage, PageEdit, ServiceDraft,
    },
    notify::Reminder,
    questions::{GuidedAnswer, ToAsk},
    registration::RegistrationPlan,
    Agenda, Contact, ContactChange, ContactsFilter, CsvExport, CsvExported, CsvImport, CsvImported,
    CsvPreview, Done, DueTodo, EntityType, EventAdded, HouseholdChange, NewContact, NewEntity,
    NewPhotoCollection, NewTodo, PhotoCollection, PhotoCollectionChange, PhotoCollectionPage,
    PhotoCollectionsFilter, PhotoVoted, TodoChange,
};
use homefellow_protocol::{Date, EntryId, FullDate, Moment, RowId};
use serde_json::{json, Value as Json};

/// Older clients can remove without a revision. Current clients require it
/// and pass the value from the reviewed record unchanged.
type LegacyRevision = Option<String>;
// V1 accepts an omitted day for a direct tick. Clients always send the household day.
type LegacyTickDay = Option<FullDate>;
// Omitted means tick for older V1 callers. New native controls send their actual intent.
type LegacyTickFlag = bool;
// Native actions express every choice. Omission or null keeps V1's false default.
type DefaultOff = bool;
// The original vote action toggles when the desired state is absent.
type VoteState = Option<bool>;

trait Reply {
    fn encode(self) -> Result<Json, Failure>;
}

pub(crate) struct Undone {
    pub(crate) entry: EntryId,
    pub(crate) undoes: EntryId,
}

impl Reply for Undone {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"entry": self.entry.to_text(), "undoes": self.undoes.to_text()}))
    }
}

pub(crate) struct PeopleMerged {
    pub(crate) saved: Done,
    pub(crate) merged_access: Option<String>,
}

impl Reply for PeopleMerged {
    fn encode(self) -> Result<Json, Failure> {
        let mut receipt = done(&self.saved);
        if let Some(access) = self.merged_access {
            receipt["merged_access"] = Json::String(access);
        }
        Ok(receipt)
    }
}

pub(crate) struct ServiceReceipt {
    pub saved: Done,
    pub edit_revision: Option<String>,
}

impl Reply for RegistrationPlan {
    fn encode(self) -> Result<Json, Failure> {
        to_json(&self)
    }
}

impl Reply for AppliancePlan {
    fn encode(self) -> Result<Json, Failure> {
        to_json(&self)
    }
}

impl Reply for ServiceDelivery {
    fn encode(self) -> Result<Json, Failure> {
        to_json(&self)
    }
}
impl Reply for ServiceAcknowledged {
    fn encode(self) -> Result<Json, Failure> {
        to_json(&self)
    }
}

impl Reply for ServiceReceipt {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = done(&self.saved);
        if let Some(revision) = self.edit_revision {
            out["edit_revision"] = Json::String(revision);
        }
        Ok(out)
    }
}

impl Reply for Done {
    fn encode(self) -> Result<Json, Failure> {
        Ok(done(&self))
    }
}

pub(crate) struct QuestionLimit(pub(crate) usize);
pub(crate) struct GuidedQuestions(pub(crate) Vec<ToAsk>);

impl Reply for GuidedQuestions {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"questions": to_json(&self.0)?}))
    }
}

pub(crate) struct PhotoCollections(pub(crate) Vec<PhotoCollection>);

impl Reply for PhotoCollections {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"collections": to_json(&self.0)?}))
    }
}

impl Reply for PhotoCollectionPage {
    fn encode(self) -> Result<Json, Failure> {
        to_json(&self)
    }
}

pub(crate) struct AddedPhotoCollection(pub(crate) Done);

impl Reply for AddedPhotoCollection {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = done(&self.0);
        out["collection"] = json!(self.0.id.to_text());
        Ok(out)
    }
}

pub(crate) struct AddedPhotoPick(pub(crate) Done);

impl Reply for AddedPhotoPick {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = done(&self.0);
        out["pick"] = json!(self.0.id.to_text());
        Ok(out)
    }
}

impl Reply for PhotoVoted {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = done(&self.done);
        out["voted"] = json!(self.voted);
        Ok(out)
    }
}

pub(crate) struct Contacts(pub(crate) Vec<Contact>);

impl Reply for Contacts {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"contacts": to_json(&self.0)?}))
    }
}

impl Reply for CsvPreview {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"preview": to_json(&self)?}))
    }
}

impl Reply for CsvImported {
    fn encode(self) -> Result<Json, Failure> {
        to_json(&self)
    }
}

impl Reply for CsvExported {
    fn encode(self) -> Result<Json, Failure> {
        to_json(&self)
    }
}

impl Reply for Contact {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"contact": to_json(&self)?}))
    }
}

pub(crate) struct AddedContact(pub(crate) Done);

impl Reply for AddedContact {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = done(&self.0);
        out["contact"] = json!(self.0.id.to_text());
        Ok(out)
    }
}

/// The V1 reply names the same row twice, as `id` and as `todo`.
pub(crate) struct AddedTodo(pub(crate) Done);

impl Reply for AddedTodo {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = done(&self.0);
        out["todo"] = json!(self.0.id.to_text());
        Ok(out)
    }
}

impl Reply for EventAdded {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = json!({
            "event": self.event.to_text(),
            "entry": self.saved.entry.as_ref().map(|e| e.id.to_text()),
            "write": self.write.as_ref().map(write_json),
        });
        if self.saved.repeated {
            out["repeated"] = json!(true);
        }
        Ok(out)
    }
}

pub(crate) struct CompletedTodo {
    pub(crate) saved: Done,
    pub(crate) next: Option<DueTodo>,
    pub(crate) skipped: bool,
}

impl Reply for CompletedTodo {
    fn encode(self) -> Result<Json, Failure> {
        let mut out = done(&self.saved);
        if !self.skipped {
            out["tick"] = json!(self.saved.id.to_text());
        }
        out["next"] = to_json(&self.next)?;
        Ok(out)
    }
}

pub(crate) struct DetailFields(pub(crate) Vec<DetailField>);

impl Reply for DetailFields {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"details": to_json(&self.0)?}))
    }
}

impl Reply for Agenda {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({"agenda":to_json(&self)?}))
    }
}

impl Reply for EntityPage {
    fn encode(self) -> Result<Json, Failure> {
        Ok(json!({ "page": to_json(&self)? }))
    }
}

macro_rules! operations {
    ($($name:ident : $kind:ident [$app:ident $effect:ident $access:ident] $($delivery:ident $request:ident {
        $($field:ident : $ty:ty = $read:ident,)*
    } -> $reply:ty)?;)*) => {
        /// Each name known to the native handle and its read/write routing.
        pub const COMMAND_META: &[(&str, CommandKind)] = &[
            $((stringify!($name), CommandKind::$kind),)*
        ];

        /// Compiler view of the same readers and return types that handle()
        /// actually invokes. The offline generator compares every member.
        pub const SIGNATURES: &[crate::Signature] = &[
            $($(crate::Signature {
                name: $request::NAME,
                input: stringify!($request),
                fields: &[$((stringify!($field), stringify!($ty), stringify!($read)),)*],
                reply: stringify!($reply),
                delivery: stringify!($delivery),
            },)?)*
        ];

        pub fn native_policy(name: &str) -> Option<Policy> {
            match name {
                $(stringify!($name) => Some(Policy {
                    app: AppGate::$app, effect: Effect::$effect, access: Access::$access
                }),)*
                _ => None,
            }
        }

        /// Native sessions accept optional journal IDs. WASI admits them
        /// only on the explicitly retryable shared operations and its own
        /// grouped form command.
        pub fn browser_retry(name: &str) -> bool {
            match name {
                $($( $request::NAME => operations!(@retry $delivery), )?)*
                _ => false,
            }
        }

        $($(
            pub(crate) struct $request {
                $(pub(crate) $field: $ty,)*
            }
            impl $request {
                pub(crate) const NAME: &'static str = stringify!($name);

                pub(crate) fn handle(session: &mut Commands, args: &Args) -> Result<Json, Failure> {
                    let input = Self {
                        $($field: args.$read(stringify!($field).trim_start_matches("r#"))?,)*
                    };
                    let reply: $reply = input.execute(session)?;
                    reply.encode()
                }
            }
        )?)*
    };
    (@retry direct) => { false };
    // Web photo proofs and personal lists of changes to undo can use a
    // grouped delivery. Single screen Undo consumes its short-lived offer.
    (@retry native_retry) => { false };
    (@retry retry) => { true };
}

operations! {
    // commands.rs
    ping: Read [Global Projection Device];
    status: Read [Global Projection Screen];
    snapshot: Read [Global Projection Device];
    start: Identity [Global Membership Personal];
    invite: Write [Global Membership Personal];
    join: Identity [Global Membership Personal];
    recover: Identity [Global Membership Personal];
    abandon_recovery: Identity [Global Membership Personal];
    remove: Identity [Global Membership Personal];
    set_recovery: Identity [Global Membership Personal];
    recovery_words: Read [Global Projection Personal];
    recovery_shown: Identity [Global Local Personal];
    devices: Read [Global Projection Personal];
    set_device_type: Write [Global Household Device];
    set_title: Write [Global Household Personal];
    set_note: Write [Global Household Personal];
    make_needing: Write [Global Household Personal];
    undo: Write [Global Household Screen] native_retry Undo {
        entry: EntryId = entry,
    } -> Undone;
    todos: Read [Global Projection Tablet];
    take_calendar_reading: Write [Global Household Personal];
    add_event: Write [Global Household Screen] retry AddEvent {
        draft: EventCreation = event_form,
    } -> EventAdded;
    // The callback settles a device-local intent but can also save an
    // event_source. Run the household checks even on a replay.
    event_written: Write [Global Household Personal];
    calendar_writes: Read [Global Projection Personal];
    events: Read [Global Projection Tablet];
    set_event_for: Write [Global Household Screen];
    add_person: Write [Global Household Personal];
    set_new_events_calendar: Write [Global Household Personal];
    history: Read [Global Projection Personal];
    sync: Identity [Global Membership Device];
    watch_auth: Read [Global Projection Device];
    set_offline: LocalWrite [Global Local TestDevice];
    set_clock_offset: LocalWrite [Global Local TestDevice];
    set_rules_version: Identity [Global Local TestDevice];
    try_open_bundle: LocalWrite [Global Local Personal];
    // home.rs
    household: Read [Global Projection Screen];
    set_household: Write [Global Household Personal] retry SetHousehold {
        change: HouseholdChange = typed,
    } -> Done;
    set_household_app: Write [Global Household Personal];
    plan_registration: Read [Global Projection Personal] direct PlanRegistration {
        today: FullDate = date,
        expires: Option<Date> = optional_typed,
    } -> RegistrationPlan;
    plan_appliance: Read [Global Projection Personal] direct PlanAppliance {
        entity: NewEntity = typed,
        with: Option<AddedWith> = optional_typed,
        choices: ApplianceChoices = typed,
    } -> AppliancePlan;
    add_entity: Write [Global Household Personal] retry AddEntity {
        entity: NewEntity = typed,
        with: Option<AddedWith> = optional_typed,
    } -> Done;
    change_entity: Write [Global Household Personal];
    edit_entity: Write [Global Household Personal] retry EditEntity {
        entity: RowId = row,
        edit: PageEdit = typed,
    } -> Done;
    mark_gone: Write [Global Household Personal];
    delete_entity: Write [Global Household Personal];
    merge_people: Write [Global Household Personal] retry MergePeople {
        from: RowId = row,
        into: RowId = row,
    } -> PeopleMerged;
    bring_back: Write [Global Household Personal];
    set_detail: Write [Global Household Personal];
    set_free_detail: Write [Global Household Personal];
    remove_detail: Write [Global Household Personal];
    add_other_name: Write [Global Household Personal];
    remove_other_name: Write [Global Household Personal];
    other_names: Read [Global Projection Personal];
    add_use: Write [Global Household Personal];
    add_uses: Write [Global Household Personal] retry AddUses {
        provider: RowId = row,
        job: String = text,
        entities: Vec<Option<RowId>> = typed,
    } -> Done;
    remove_use: Write [Global Household Personal];
    service_delivery: Read [Global Projection Personal] direct ReviewService {
        entity: RowId = row,
    } -> ServiceDelivery;
    acknowledge_service: LocalWrite [Global Local Personal] direct AcknowledgeService {
        entity: RowId = row,
        delivery: String = text,
    } -> ServiceAcknowledged;
    save_service: Write [Global Household Personal] retry SaveService {
        entity: RowId = row,
        service: ServiceDraft = typed,
        revision: Option<String> = opt_text,
        track_delivery: Option<bool> = opt_json,
    } -> ServiceReceipt;
    restock_supply: Write [Global Household Personal] retry RestockSupply {
        entity: RowId = row,
        list: RowId = row,
        detail: String = text,
        item: String = text,
    } -> Done;
    remove_service: Write [Global Household Personal] retry RemoveService {
        revision: LegacyRevision = opt_text,
        service: RowId = row,
    } -> ServiceReceipt;
    add_note: Write [Global Household Personal];
    change_note: Write [Global Household Personal];
    remove_note: Write [Global Household Personal];
    notes: Read [Global Projection Tablet];
    entity_page: Read [Global Projection Tablet] direct EntityPageRequest {
        entity: RowId = row,
        today: FullDate = date,
    } -> EntityPage;
    home_lists: Read [Global Projection Screen];
    find: Read [Global Projection Personal];
    choices: Read [Global Projection Personal];
    detail_choices: Read [Global Projection Personal];
    details_for: Read [Global Projection Personal] direct DetailsFor {
        r#type: EntityType = entity_type,
        kind: Option<String> = opt_text,
    } -> DetailFields;
    label: Read [Global Projection Personal];
    guided_questions: Read [Global Projection Personal] direct ReadQuestions {
        limit: QuestionLimit = question_limit,
    } -> GuidedQuestions;
    answer_question: Write [Global Household Personal] retry AnswerQuestion {
        question: String = text,
        answer: GuidedAnswer = typed,
        place: Option<String> = opt_text,
        revision: Option<String> = opt_text,
    } -> Done;
    lookups: Read [Global Projection Personal];
    lookup: Read [Lookup Projection Tablet];
    // todos.rs
    add_todo: Write [Global Household Personal] retry AddTodo {
        draft: NewTodo = payload,
    } -> AddedTodo;
    change_todo: Write [Global Household Personal] retry ChangeTodo {
        todo: RowId = row,
        change: TodoChange = typed,
    } -> Done;
    set_todo_about: Write [Global Household Personal];
    set_timing: Write [Global Household Personal];
    tie_appointment: Write [Global Household Personal];
    tick: Write [Global Household Screen] retry TickTodo {
        todo: RowId = row,
        on: LegacyTickDay = opt_date,
        done_by: Option<RowId> = opt_row,
        reminder: Option<Reminder> = reminder,
    } -> CompletedTodo;
    skip: Write [Global Household Personal] retry SkipTodo {
        todo: RowId = row,
        on: FullDate = date,
        reminder: Option<Reminder> = reminder,
    } -> CompletedTodo;
    take_back_tick: Write [Global Household Personal];
    not_needed: Write [Global Household Personal];
    reopen: Write [Global Household Personal];
    remove_todo: Write [Global Household Personal] retry RemoveTodo {
        todo: RowId = row,
        revision: LegacyRevision = revision,
    } -> Done;
    todo: Read [Global Projection Tablet];
    // today.rs
    due: Read [Global Projection Screen];
    today: Read [Global Projection Screen];
    today_board: Read [Global Projection Screen];
    set_today_board: Write [Global Household Screen];
    agenda: Read [Global Projection Screen] direct AgendaRequest {
        from: Moment = moment,
        to: Moment = moment,
        include_cancelled: DefaultOff = default_off,
        include_gone: DefaultOff = default_off,
        for_display: DefaultOff = default_off,
    } -> Agenda;
    week_around: Read [Global Projection Screen];
    notification_plan: LocalWrite [Global Local Personal];
    notifications_scheduled: LocalWrite [Global Local Personal];
    // calendar.rs
    calendars: Read [Global Projection Personal];
    likely_calendar_matches: Read [Global Projection Personal];
    link_local_calendar: LocalWrite [Global Local Personal];
    unlink_local_calendar: LocalWrite [Global Local Personal];
    take_over_calendar: Write [Global Household Personal];
    set_calendar_whose: Write [Global Household Personal];
    set_shown_as: Write [Global Household Personal];
    shown_as: Read [Global Projection Personal];
    remove_event_for: Write [Global Household Personal];
    set_event_whom: Write [Global Household Personal];
    set_event_kind: Write [Global Household Personal];
    set_event_note: Write [Global Household Personal];
    change_event: Write [Global Household Screen];
    change_own_event: Write [Global Household Screen];
    remove_event: Write [Global Household Personal];
    remove_own_event: Write [Global Household Screen];
    // files.rs
    add_file: Write [Global Household Personal];
    set_photo: Write [Global Household Personal];
    send_files: Write [Global Network Device];
    fetch_files: Write [Global Network Device];
    fetch_file: Write [Global Network Screen];
    file_path: Read [Global Projection Screen];
    // copies.rs
    near_hello: Identity [Global Membership Personal];
    near_check: Read [Global Projection Personal];
    near_confirmation: Read [Global Projection Personal];
    missing_files: Read [Global Projection Device];
    copy_limits: Read [Global Projection Device];
    copy_hash: Read [Global Projection Device];
    near_joined: Write [Global Network Device];
    near_am_i_in: Read [Global Projection Device];
    set_key_sync: LocalWrite [Global Local Personal];
    admit_near: Write [Global Membership Personal];
    cancel_near: Write [Global Membership Personal];
    near_files: LocalWrite [Global File Personal];
    files_owed: Read [Global Projection Device];
    take_near_file: LocalWrite [Global File Device];
    near_files_not_held: LocalWrite [Global Local Device];
    backup_info: Read [Global Projection Personal];
    carry_on_without_copy: Identity [Global Membership Device];
    set_wake: Write [Global Network Device];
    recovery_change_seen: LocalWrite [Global Local Personal];
    kept_households: Read [Global Projection Personal];
    recovery_made: Read [Global Projection Personal];
    join_near: Identity [Global Membership Personal];
    load_near: Identity [Global Membership Personal];
    write_backup: LocalWrite [Global File Personal];
    load_backup: Identity [Global Membership Personal];
    copy_read: Read [Global Projection Personal];
    copy_write: LocalWrite [Global File Personal];
    // screens.rs
    event: Read [Global Projection Screen];
    event_todos: Read [Global Projection Screen];
    gone_reasons: Read [Global Projection Personal];
    who_set: Read [Global Projection Personal];
    set_device_person: Identity [Global Membership Personal];
    forget_household: Identity [Global Membership Device];
    // family.rs
    lists: Read [Lists Projection Screen];
    list: Read [Lists Projection Screen];
    save_list: Write [Lists Household Personal] retry SaveList {
        form: ListForm = typed,
    } -> Done;
    add_list: Write [Lists Household Personal];
    change_list: Write [Lists Household Personal];
    remove_list: Write [Lists Household Personal] retry RemoveList {
        list: RowId = row,
        by: Option<RowId> = opt_row,
    } -> Done;
    add_list_items: Write [Lists Household Screen] retry AddListItems {
        addition: ListAddition = list_addition,
    } -> Done;
    tick_list_item: Write [Lists Household Screen] retry TickListItem {
        item: RowId = row,
        ticked: LegacyTickFlag = ticked,
        by: Option<RowId> = opt_row,
    } -> Done;
    remove_list_item: Write [Lists Household Personal] retry RemoveListItem {
        item: RowId = row,
        by: Option<RowId> = opt_row,
    } -> Done;
    edit_list_item: Write [Lists Household Personal] retry EditListItem {
        item: RowId = row,
        text: String = text,
        by: Option<RowId> = opt_row,
    } -> Done;
    clear_ticked: Write [Lists Household Personal] retry ClearTicked {
        list: RowId = row,
        by: Option<RowId> = opt_row,
    } -> Done;
    chores: Read [Chores Projection Screen];
    add_chore: Write [Chores Household Personal];
    change_chore: Write [Chores Household Personal];
    remove_chore: Write [Chores Household Personal];
    tick_chore: Write [Chores Household Screen] retry TickChore {
        chore: RowId = row,
        child: RowId = row,
        on: FullDate = date,
        revision: Option<String> = revision,
        by: Option<RowId> = opt_row,
    } -> Done;
    take_back_star: Write [Chores Household Screen] retry TakeBackStar {
        tick: RowId = row,
        entry: Option<EntryId> = reviewed_entry,
        code: Option<String> = opt_text,
        by: Option<RowId> = opt_row,
    } -> Done;
    add_reward: Write [Chores Household Personal];
    change_reward: Write [Chores Household Personal];
    remove_reward: Write [Chores Household Personal];
    give_reward: Write [Chores Household Screen] retry GiveReward {
        reward: RowId = row,
        on: FullDate = date,
        revision: Option<String> = revision,
        code: Option<String> = opt_text,
        by: Option<RowId> = opt_row,
    } -> Done;
    device_settings: Read [Global Projection Screen];
    set_device_settings: Write [Global Household Screen];
    set_node_settings: Write [Global Household Personal];
    set_screen_calendar: Write [Global Household Personal];
    set_screen_code: Write [Global Household Personal];
    check_screen_code: LocalWrite [Global Local Screen];
    undo_on_screen: Write [Global Household Screen] native_retry UndoOnScreen {
        entry: EntryId = entry,
    } -> Done;
    colours: Read [Global Projection Screen];
    set_colour: Write [Global Household Personal];
    set_private: Write [Privacy Household Personal];
    // ask.rs. See Effect::Turn for local and household effects.
    ask: LocalWrite [Global Turn Personal];
    ask_step: Write [Global Turn Personal];
    ask_stop: LocalWrite [Global Turn Personal];
    ask_chats: Read [Global Projection Personal];
    ask_chat: Read [Global Projection Personal];
    ask_delete_chat: LocalWrite [Global Local Personal];
    ask_model: Read [Global Projection Personal];
    set_ask_model: LocalWrite [Global Local Personal];
    test_ask_model: Read [Global Runtime Personal];
    test_ask_model_result: Read [Global Runtime Personal];
    ask_warm: Read [Global Runtime Personal];
    ask_warm_stop: Read [Global Runtime Device];
    ask_release_model: Read [Global Runtime Device];
    ask_pause: Read [Global Runtime Device];
    ask_log_note: LocalWrite [Global File Personal];
    ask_speed_check: Read [Global Runtime Personal];
    ask_speed_check_state: Read [Global Runtime Personal];
    ask_confirm_proposal: Write [Global Household Personal];
    ask_dismiss_proposal: LocalWrite [Global Local Personal];
    ask_undo_proposal: Write [Global Household Personal];
    ask_changes_policy: Read [Global Projection Personal];
    set_ask_changes_policy: LocalWrite [Global Local Personal];
    // voice.rs
    voice_catalog: Read [Global Projection Device];
    voice_settings: Read [Global Projection Device];
    set_voice_settings: LocalWrite [Global Local Personal];
    voice_keyterms: Read [Global Projection Personal];
    voice_prepare_spoken: Read [Global Projection Device];
    // Contacts: contacts.rs, the family address book (reads, the CSV preview and export never wait behind a write)
    contacts_list: Read [Contacts Projection Personal] direct ContactsList {
        filter: ContactsFilter = payload,
    } -> Contacts;
    contact_get: Read [Contacts Projection Personal] direct ContactGet {
        contact: RowId = row,
    } -> Contact;
    add_contact: Write [Contacts Household Personal] retry AddContact {
        contact: NewContact = typed,
    } -> AddedContact;
    change_contact: Write [Contacts Household Personal] retry ChangeContact {
        contact: RowId = row,
        change: ContactChange = typed,
    } -> Done;
    remove_contact: Write [Contacts Household Personal] retry RemoveContact {
        contact: RowId = row,
    } -> Done;
    set_contact_tags: Write [Contacts Household Personal] retry SetContactTags {
        contact: RowId = row,
        tags: Vec<String> = contact_tags,
    } -> Done;
    set_card_year: Write [Contacts Household Personal] retry SetCardYear {
        card: CardYearForm = card_form,
    } -> Done;
    contacts_preview_csv: Read [Contacts Projection Personal] direct ContactsPreviewCsv {
        file: CsvImport = payload,
    } -> CsvPreview;
    contacts_import_csv: Write [Contacts Household Personal] retry ContactsImportCsv {
        file: CsvImport = payload,
    } -> CsvImported;
    contacts_export_csv: Read [Contacts Projection Personal] direct ContactsExportCsv {
        options: CsvExport = payload,
    } -> CsvExported;
    // Photos: photos.rs, shared photo picks (a proof is read from its path, never sent as JSON)
    photo_collections: Read [Photos Projection Screen] direct ListPhotoCollections {
        filter: PhotoCollectionsFilter = payload,
    } -> PhotoCollections;
    photo_collection: Read [Photos Projection Screen] direct ReadPhotoCollection {
        collection: RowId = row,
    } -> PhotoCollectionPage;
    add_photo_collection: Write [Photos Household Personal] retry AddPhotoCollection {
        collection: NewPhotoCollection = typed,
    } -> AddedPhotoCollection;
    change_photo_collection: Write [Photos Household Personal] retry ChangePhotoCollection {
        collection: RowId = row,
        change: PhotoCollectionChange = typed,
    } -> Done;
    remove_photo_collection: Write [Photos Household Personal] retry RemovePhotoCollection {
        collection: RowId = row,
        revision: LegacyRevision = revision,
    } -> Done;
    add_photo_pick: Write [Photos Household Personal] native_retry AddPhotoPick {
        photo: PhotoPickForm = photo_form,
    } -> AddedPhotoPick;
    remove_photo_pick: Write [Photos Household Personal] retry RemovePhotoPick {
        pick: RowId = row,
    } -> Done;
    toggle_photo_vote: Write [Photos Household Personal] retry TogglePhotoVote {
        pick: RowId = row,
        on: VoteState = vote_state,
    } -> PhotoVoted;
    // Home hub: hub.rs, the household's always-on home hub's sealed photos (reads: they change nothing in the
    // household, and a photo's bytes go to the file the app names)
    hub_photo_albums: Read [Photos Network Screen];
    hub_photo_feed: Read [Photos Network Screen];
    hub_photo_asset: Read [Photos File Screen];
    // The people the hub's Immich knows and a search of its photos (refused on a family screen by the hub).
    hub_photo_people: Read [Photos Network Personal];
    hub_photo_search: Read [Photos Network Personal];
    // Ask on the home hub: a question left with the hub and its answer picked up later. Reads here: they change
    // nothing in the household (the hub keeps the question, bound to this device, for a while).
    hub_ask_start: Read [Global Network Personal];
    hub_ask_poll: Read [Global Network Personal];
}
