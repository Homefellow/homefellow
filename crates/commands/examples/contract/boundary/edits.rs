//! Household, reference people, service supplies and task changes.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        CareHistory ["this_month", "one_to_three", "three_to_six", "this_year", "last_year", "longer", "never", "unknown"]
        ApplianceTask ["air_filter", "water_filter", "batteries", "alarm_test", "flush"]
        CareState ["planned", "off", "unanswered", "no_filter", "sealed", "no_tank", "unsupported"]
        CareReason ["estimate", "unknown", "due_soon", "monthly_test"]
        HouseholdKey ["household"]
        TaskStop ["event_cancelled", "event_gone", "occurrence_skipped", "todo_ended"]
        EntityType ["person", "animal", "vehicle", "appliance", "provider"]
    }
    aliases! { c;
        RowOrHome Either [RowId, HouseholdKey]
        Subject Either [RowId, NullValue]
        StoredValue Either [Text, Integer, Flag, NullValue]
        DetailMap Dictionary [StoredValue]
        EventStart Either [Day, Wall]
        CompatibleTiming TaggedOrLegacy [Timing, RawTiming]
    }
    tagged! { c;
        KindFields [r#type] {
            "person" => PersonFields, "animal" => AnimalFields, "vehicle" => VehicleFields,
            "appliance" => ApplianceFields, "provider" => ProviderFields
        }
        GuidedAnswer [answer] {
            "none" => NoFields, "complete_list" => NoFields, "skip" => NoFields,
            "names" => SuppliedNames, "provider" => SuppliedProvider
        }
        Timing [way] {
            "none" => NoFields, "on" => OnDay, "before_event" => BeforeEvent,
            "before_todo" => BeforeTodo, "repeats" => Repeating
        }
    }
    define! { c;
        UndoReceipt { entry: EntryId Nullable, repeated: Flag Optional }
        Done: UndoReceipt { id: RowOrHome }
        PeopleMerged: Done { merged_access: Revision Optional }
        PersonFields {
            birthday: PartialDate Maybe, role: Text Maybe, lives_here: Flag Maybe,
            phone: Text Maybe, email: Text Maybe
        }
        AnimalFields { kind: Text Maybe, breed: Text Maybe, born: PartialDate Maybe }
        ProductFields { kind: Text Maybe, make: Text Maybe, model: Text Maybe }
        VehicleFields: ProductFields {
            year: Integer Maybe, plate: Text Maybe, vin: Text Maybe, registration_expires: PartialDate Maybe
        }
        ApplianceFields: ProductFields {
            serial: Text Maybe, location: Text Maybe, installed: PartialDate Maybe, warranty_until: Day Maybe
        }
        ProviderFields {
            does: Text Maybe, phone: Text Maybe, email: Text Maybe, website: Text Maybe,
            address: Text Maybe, account: Text Maybe
        }
        NewEntity { name: Text, picture: Text Maybe, fields: KindFields }
        NewUse { entity: RowId Maybe, job: Text }
        PlanRegistration { today: Day, expires: PartialDate Maybe }
        RegistrationMonth { month: Uint, first_year: Uint }
        RegistrationPlan { due: Day Nullable, years: [Uint], months: [RegistrationMonth] }
        ApplianceChoices { today: Day, last: CareHistory Maybe, filter_months: Uint Maybe, monthly_tests: Flag Default }
        ApplianceReview { choices: ApplianceChoices, revision: Revision }
        PlannedReminder { task: ApplianceTask, first_due: Day, every: Length, reason: CareReason }
        AppliancePlan { revision: Revision, state: CareState, tasks: [PlannedReminder] }
        PlanAppliance { entity: NewEntity, with: AddedWith Maybe, choices: ApplianceChoices }
        AddedWith {
            appliance: ApplianceReview Maybe,
            id: RowId Maybe, details: DetailMap Default, looks_after: [NewUse] Default, todos: [NewTodo] Default
        }
        EntityChange { name: Text Maybe, picture: Text Maybe, fields: KindFields Maybe }
        CustomEdit { name: Text, previous_name: Text Maybe, value: Text Maybe }
        PageEdit {
            revision: Revision, change: EntityChange Default, details: DetailMap Default,
            colour: Text Maybe, add_names: [Text] Default, remove_names: [RowId] Default, custom: CustomEdit Maybe
        }
        HouseholdChange {
            name: Text Maybe, time_zone: Text Maybe, address: Text Maybe, people_list: Text Maybe,
            animals_list: Text Maybe, vehicles_list: Text Maybe, new_events_calendar: RowId Maybe,
            week_starts: WeekStart Maybe, weather_place: Text Maybe, weather_lat: Text Maybe,
            weather_lon: Text Maybe, weather_unit: Text Maybe
        }
        SuppliedNames { names: [Text] }
        SuppliedProvider { existing: RowId Maybe, name: Text Maybe, for_whom: [RowId] Default }
        SetHousehold { change: HouseholdChange }
        AddEntity { entity: NewEntity, with: AddedWith Maybe }
        EditEntity { entity: RowId, edit: PageEdit }
        MergePeople { from: RowId, into: RowId }
        AddUses { provider: RowId, job: Text, entities: [Subject] }
        AnswerQuestion { question: Nonempty, answer: GuidedAnswer, place: Text Maybe, revision: Revision Maybe }
        RestockSupply { entity: RowId, list: RowId, detail: Nonempty, item: Text }
        EntityInput { entity: RowId }
        RowInput { row: RowId }
        TodoInput { todo: RowId }
        TimingOffset { days_before: Uint Default }
        OnDay { due: Day }
        BeforeEvent: TimingOffset { event: RowId, occurrence: EventStart Maybe }
        BeforeTodo: TimingOffset { todo: RowId }
        Repeating { every: Length, first_due: Day Maybe }
        // Legacy CLI uses the stored group members without a 'way' tag.
        RawTiming {
            due: Day Maybe, before_event: RowId Maybe, before_occurrence: EventStart Maybe,
            before_todo: RowId Maybe, days_before: Integer Maybe, repeats_every: Length Maybe,
            first_due: Day Maybe, appointment: RowId Maybe
        }
        NewTodo {
            title: Text, who: RowId Maybe, note: Text Maybe, about: [RowId] Default, timing: Timing Default,
            shows_before: Length Maybe, last_done: Day Maybe, private: Flag Default
        }
        TodoChange {
            title: Text Maybe, who: RowId Maybe, note: Text Maybe, shows_before: Length Maybe,
            timing: Timing Optional, about: [RowId] Optional, private: Flag Optional, revision: Revision Maybe,
            done_by: RowId Maybe, keep_done: Flag Default, last_done: Day Optional
        }
        Reminder { revision: Revision, due: Day, time_zone: Nonempty }
        ChangeTodo: TodoInput { change: TodoChange }
        RemoveTodo: TodoInput { revision: Revision Legacy }
        SkipTodo: TodoInput { on: Day, reminder: Reminder Optional }
        TickTodo: TodoInput { on: Day Maybe, done_by: RowId Maybe, reminder: Reminder Optional }
        DueTodo {
            id: RowId, title: Text, who: RowId Nullable, due: Day Nullable, target: Flag,
            week_of: Day Nullable, shows_from: Day Nullable, showing: Flag, overdue: Flag, done: Flag,
            repeats: Flag, last_done: Day Nullable, repeats_every: Length Nullable, open: Flag,
            stopped: TaskStop Nullable, about: [RowId], about_gone: Flag, private: Flag
        }
        AddedTodo: Done { todo: RowId }
        CompletedTodo: Done { next: DueTodo, tick: RowId Optional }
        TimingSaved: UndoReceipt { id: RowId Legacy }
    }
    operations! { c, "commands/home";
        set_household [PersonalLimited Configure ActorAndPayload] SetHousehold => Done
            [household, today, notification_plan, history];
        set_household_app [Adult Configure ActorAndPayload] {app: Nonempty, enabled: Flag} => Done
            [household, home_lists, today, history];
        plan_registration [Personal Inspect ReadAgain] PlanRegistration => RegistrationPlan [];
        plan_appliance [Personal Inspect ReadAgain] PlanAppliance => AppliancePlan [];
        add_entity [PersonalLimited Add ActorAndPayload] AddEntity => Done [home_lists, entity_page, history];
        change_entity [PersonalLimited Edit ActorAndPayload] {entity: RowId, change: EntityChange} => Done
            [home_lists, entity_page, history];
        edit_entity [PersonalLimited Edit ActorAndPayload] EditEntity => Done [home_lists, entity_page, history];
        mark_gone [PersonalLimited Retire ActorAndPayload] {entity: RowId, on: PartialDate Maybe, why: Text Maybe} =>
            Done [home_lists, entity_page, due, history, notification_plan];
        bring_back [PersonalLimited Restore ActorAndPayload] EntityInput =>
            Done [home_lists, entity_page, due, history, notification_plan];
        delete_entity [PersonalLimited Remove ActorAndPayload] EntityInput =>
            Done [home_lists, entity_page, due, history, notification_plan];
        merge_people [Adult Merge ActorAndPayload] MergePeople => PeopleMerged
            [status, devices, home_lists, entity_page, chores, history, notification_plan];
        set_detail [Personal Edit ActorAndPayload] {entity: RowId, key: Nonempty, value: StoredValue Replace} =>
            Done [entity_page, history];
        remove_detail [Personal Remove ActorAndPayload] {entity: RowId, key: Nonempty} => Done [entity_page, history];
        set_free_detail [Personal Edit ActorAndPayload] {
            entity: RowId, name: Text, value: Text, previous_name: Text Maybe
        } => Done [entity_page, history];
        add_other_name [Personal Add ActorAndPayload] {entity: RowId, name: Text} =>
            Done [entity_page, other_names, history];
        remove_other_name [Personal Remove ActorAndPayload] RowInput => Done [entity_page, other_names, history];
        add_use [Personal Add ActorAndPayload] {entity: RowId Maybe, provider: RowId, job: Text} =>
            Done [entity_page, guided_questions, history];
        add_uses [Personal Add ActorAndPayload] AddUses => Done [entity_page, guided_questions, history];
        add_note [Personal Add ActorAndPayload] {entity: RowId, on: Day, text: Text, private: Flag Default} =>
            Done [entity_page, notes, history];
        change_note [Personal Edit ActorAndPayload] {
            note: RowId, on: Day Maybe, text: Text Maybe, revision: Revision Maybe, private: Flag Maybe
        } => Done [entity_page, notes, history];
        remove_note [Personal Remove ActorAndPayload] {note: RowId, revision: Revision Maybe} =>
            Done [entity_page, notes, history];
        remove_use [Personal Remove ActorAndPayload] RowInput => Done [entity_page, guided_questions, history];
        restock_supply [Personal Restock ActorAndPayload] RestockSupply => Done [entity_page, lists, list, history];
        answer_question [PersonalLimited Answer ActorAndPayload] AnswerQuestion => Done
            [guided_questions, home_lists, entity_page, history];
    }
    operations! { c, "commands/todos";
        add_todo [Personal Add ActorAndPayload] NewTodo => AddedTodo [todo, due, today, notification_plan, history];
        change_todo [Personal Edit ActorAndPayload] ChangeTodo => Done [todo, due, today, notification_plan, history];
        remove_todo [Personal Remove ActorAndPayload] RemoveTodo => Done [todo, due, today, notification_plan, history];
        set_todo_about [Personal Edit ActorAndPayload] {todo: RowId, about: [RowId]} =>
            Done [todo, due, today, notification_plan, entity_page, history];
        set_timing [Personal Schedule ActorAndPayload] {todo: RowId, timing: CompatibleTiming Replace} =>
            TimingSaved [todo, due, today, notification_plan, history];
        tie_appointment [Personal Schedule ActorAndPayload] {
            todo: RowId, event: RowId Replace, revision: Revision Legacy, starts: EventStart Legacy
        } =>
            Done [todo, events, due, today, notification_plan, history];
        tick [ScreenAction Complete ActorAndPayload] TickTodo => CompletedTodo
            [todo, due, today, notification_plan, history];
        skip [Personal Skip ActorAndPayload] SkipTodo => CompletedTodo [todo, due, today, notification_plan, history];
        take_back_tick [Personal Undo ActorAndPayload] {tick: RowId} => Done [todo, due, today, notification_plan, history];
        not_needed [Personal Retire ActorAndPayload] TodoInput => Done [todo, due, today, notification_plan, history];
        reopen [Personal Restore ActorAndPayload] TodoInput => Done [todo, due, today, notification_plan, history];
    }
}
