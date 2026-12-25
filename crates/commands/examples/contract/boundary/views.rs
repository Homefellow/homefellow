//! Personal, tablet and screen projections. A smaller projection is a
//! separate allow-list so a stray editable field cannot pass as a safe face.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        ListState ["unknown", "none", "complete"]
        Surface ["personal","board","frame","hidden"]
        VisibleType ["person","animal"]
        ValueKind ["text","number","yes_no","day","day_year_optional","day_optional",
            "any_date","moment","length","choice","row"]
        GuidedNo ["none","complete_list","dismiss"]
        Standing ["winning","lost","taken_back","ignored","waiting"]
    }
    aliases! { c;
        PanelMap Dictionary [AreaPanel]
        Bookmarks Dictionary [Nonempty]
        ScreenPage Exact [FacePage]
        ScreenNote Exact [PublicNote]
        PageView Either [PersonalPage, ScreenPage]
        ScreenLists Exact [FaceLists]
        GroupView Either [PersonalLists, ScreenLists]
        PersonOrAnimal Exact [Face]
        AppSwitches Dictionary [Flag]
        AppSurfaces Dictionary [Surface]
        ScreenInfo Exact [ScreenHousehold]
        TabletInfo Exact [TabletHousehold]
        HouseholdView Either [PersonalHousehold, TabletInfo, ScreenInfo]
        LookupArguments Either [DetailMap, Text]
    }
    tagged! { c;
        Suggestion [action] {
            "vehicle" => ItemSuggestion, "appliance" => ItemSuggestion,
            "coverage" => ItemSuggestion, "provider" => ProviderSuggestion
        }
    }
    define! { c;
        DeviceRow {
            device: RowId, this_device: Flag, name: Text Nullable, person: RowId Nullable, adult: Flag,
            device_type: DeviceType, shared: Flag, family_screen: Flag, node: Flag, node_writes: NodeWrites,
            joined_at: Natural, removed_at: Natural Nullable, last_entry_at: Moment Nullable
        }
        HistoryRow {
            entry: EntryId, kind: Text, by: RowId Nullable, device: RowId, at: Moment,
            value: StoredValue Nullable, standing: Standing
        }
        ScreenHousehold {
            name: Text Nullable, time_zone: Text Nullable, week_starts: WeekStart Nullable,
            weather_place: Text Nullable, weather_unit: Text Nullable, apps: AppSwitches,
            app_access: AppSurfaces, can_manage_apps: Flag
        }
        TabletHousehold: ScreenHousehold {
            people_list: ListState, animals_list: ListState, vehicles_list: ListState,
            weather_lat: Text Nullable, weather_lon: Text Nullable
        }
        PersonalHousehold: TabletHousehold { address: Text Nullable, new_events_calendar: RowId Nullable }
        HouseholdViewReply {
            household: HouseholdView Nullable, apps: AppSwitches Optional,
            app_access: AppSurfaces Optional, can_manage_apps: Flag Optional
        }
        Face {
            id: RowId, name: Text, picture: Text Nullable, colour: Text Nullable, entity_type: VisibleType,
            kind: Text Nullable, kind_label: Text Nullable, lives_here: Flag Nullable
        }
        Groups { people_list: ListState, animals_list: ListState, vehicles_list: ListState }
        FaceLists: Groups {
            people: [PersonOrAnimal], animals: [PersonOrAnimal],
            vehicles: EmptyList, appliances: EmptyList, providers: EmptyList, gone: EmptyList
        }
        PersonalLists: Groups {
            people: [EntitySummary], animals: [EntitySummary], vehicles: [EntitySummary],
            appliances: [EntitySummary], providers: [EntitySummary], gone: [EntitySummary], guide: AreaGuide Legacy
        }
        ItemSuggestion { kind: Nonempty }
        ProviderSuggestion: ItemSuggestion { subject: RowId Nullable }
        AreaPanel { visible: Flag, rows: [RowId], suggestions: [Suggestion] }
        AreaGuide { areas: PanelMap, filter_units: [RowId], bookmark_areas: Bookmarks }
        FacePage {
            id: RowId, entity_type: VisibleType, name: Text, picture: Text Nullable, left: NullValue Nullable,
            columns: EmptyList, typed: EmptyList, typed_unfilled: EmptyList, free: EmptyList, other_names: EmptyList,
            providers: EmptyList, looks_after: EmptyList, notes: [ScreenNote], supplies: EmptyList,
            todos: EmptyList, events: EmptyList
        }
        ServiceRecord {
            id: RowId, edit_revision: Revision, work: Nonempty, work_label: Text, on: PartialDate Nullable,
            odometer: Uint Nullable, unit: DistanceUnit Nullable, note: Text Nullable
        }
        NextBirthday { event: RowId, day: Day, turns: Positive Nullable }
        Choice { id: Nonempty, label: Text }
        Shown {
            id: Text, label: Text, value: StoredValue Nullable, value_label: Text Nullable,
            value_kind: ValueKind, choices: [Choice]
        }
        PersonalPage {
            edit_revision: Revision, id: RowId, entity_type: EntityType, name: Text,
            picture: Text Nullable, left: Left Nullable, columns: [Shown], typed: [Shown],
            typed_unfilled: [Shown], free: [FreeDetail], other_names: [OtherName], providers: [Job],
            looks_after: [Job], notes: [NoteView], service: ServiceHistory Optional, supplies: [HouseholdSupply],
            next_birthday: NextBirthday Optional, todos: [DueTodo], events: [Occurrence]
        }
        Occurrence {
            event: RowId, title: Text Nullable, day: Day, starts: EventStart, ends: EventStart Nullable,
            all_day: Flag, time_zone: Text Nullable, place: Text Nullable,
            original_start: EventStart Nullable, calendar_notes: Text Nullable, colour: Text Nullable,
            made_by: Text Nullable
        }
        Found {
            id: RowId, name: Text, matched: Text, entity_type: EntityType, kind: Text Nullable, gone: Flag,
            score: Uint
        }
        WhomChoice { id: RowId, name: Text }
        ToAsk {
            id: Text, ask: Text, answer: Text, no: Text Nullable, hint: Text Nullable,
            choices: [WhomChoice], job: Text Nullable, subjects: [WhomChoice], no_action: GuidedNo,
            revision: Revision
        }
        ServiceHistory { options: [Choice], records: [ServiceRecord], reminders: [ServiceReminder] }
        HouseholdSupply {
            detail: Nonempty, label: Text, location_detail: Text Nullable, work: Text Nullable,
            item: Nonempty Nullable
        }
        FreeDetail { name: Text, label: Text, requires_unlock: Flag Optional, value: StoredValue Nullable }
        OtherName { id: RowId, name: Text }
        Job {
            id: RowId, other: RowId Nullable, other_name: Text, job: Text Nullable,
            job_label: Text Nullable, phone: Text Optional
        }
        NoteContent { id: RowId, edit_revision: Revision, on: Day Nullable, text: Text, by: RowId Nullable }
        NoteView: NoteContent { private: Flag }
        PublicNote: NoteContent { private: No }
        Left { on: Text Nullable, why: Text Nullable, why_label: Text Nullable }
        EntitySummary {
            id: RowId, name: Text, picture: Text Nullable, kind: Text Nullable, kind_label: Text Nullable,
            entity_type: EntityType, lives_here: Flag Nullable, breed: Text Nullable,
            year: Integer Nullable, make: Text Nullable, model: Text Nullable, location: Text Nullable,
            jobs: [Job], provider_focus: Choice Optional, left: Left Nullable, colour: Text Nullable
        }
        DetailField { id: Text, label: Text, value_type: Text, choices: [Choice], value_kind: ValueKind }
        EntityPageRequest { entity: RowId, today: Day }
        EntityPage { page: PageView }
        DetailsFor { r#type: EntityType, kind: Text Maybe }
        DetailFields { details: [DetailField] }
        Choices { choices: [Choice] }
        ReadQuestions { limit: Positive Default }
        GuidedQuestions { questions: [ToAsk] }
        LookupArgument { name: Text, description: Text, required: Flag }
        LookupDescription { name: Text, description: Text, args: [LookupArgument] }
        // An Ask tool returns its own open document. The legacy client uses
        // the matched name and the text rendition, never execution fields.
        LookupAnswer { matched: Text Nullable, result: LookupResult, truncated: Flag }
        TodoTick { id: RowId, on: Day, by: RowId Nullable, skipped: Flag }
        ReadTask: TodoInput { today: Day, reminder: Reminder Optional }
        TaskDetail {
            edit_revision: Revision, id: RowId, title: Text, note: Text Nullable, who: RowId Nullable,
            status: Text Nullable, shows_before: Length Nullable, private: Flag, gone: Flag, timing: Timing,
            appointment: RowId Nullable, about: [RowId], added_by: RowId Nullable, ticks: [TodoTick], due: DueTodo Nullable
        }
    }
    operations! { c, "commands/session";
        devices [Personal Read ReadAgain] {} => {devices: [DeviceRow]} [];
        history [Personal Read ReadAgain] {table: Text Maybe, row: RowOrHome, column: Text} => {history: [HistoryRow]} [];
    }
    operations! { c, "commands/home";
        household [Visible Read ReadAgain] {} => HouseholdViewReply [];
        home_lists [Visible Read ReadAgain] {} => {lists: GroupView} [];
        find [Personal Read ReadAgain] {query: Text, limit: Positive Default} => {found: [Found]} [];
        choices [Personal Read ReadAgain] {table: Text, column: Text} => Choices [];
        detail_choices [Personal Read ReadAgain] {entry: Text} => Choices [];
        details_for [Personal Read ReadAgain] DetailsFor => DetailFields [];
        label [Personal Read ReadAgain] {id: Text} => {label: Text} [];
        guided_questions [Personal Read ReadAgain] ReadQuestions => GuidedQuestions [];
        lookups [Personal Read ReadAgain] {} => {lookups: [LookupDescription]} [];
        lookup [Visible Read ReadAgain] {name: Text, today: Day, args: LookupArguments Maybe} =>
            {answer: LookupAnswer, text: Text} [];
        notes [Visible Read ReadAgain] EntityInput => {notes: [NoteView]} [];
        entity_page [Visible Read ReadAgain] EntityPageRequest => EntityPage [];
        other_names [Personal Read ReadAgain] EntityInput => {names: [OtherName]} [];
    }
    operations! { c, "commands/todos";
        todo [Visible Read ReadAgain] ReadTask => {todo: TaskDetail} [];
    }
}
