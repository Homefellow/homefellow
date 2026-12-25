//! Calendar forms keep both V1 edits and the complete reviewed event. An
//! interrupted pass can report success without judging absences.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        ShownAs ["everything", "busy_only", "off"]
        MatchedBy ["link", "source", "title_and_start", "new"]
        SkipsWhy ["empty_list", "start_not_in_pattern", "pattern_not_understood", "too_much_work"]
        Frequency ["daily", "weekly", "monthly", "yearly"]
        Weekday ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
        CutShort ["too_many_items", "too_much_work"]
        Tie ["before", "appointment"]
        HowSet ["person", "calendar", "rule", "other"]
        Written ["written"]
        WriteState ["to_write", "written"]
        EventChangeKind ["skipped", "moved", "changed"]
    }
    tagged! { c;
        PatternProblem [problem] {
            "unreadable" => NoFields, "no_frequency" => NoFields,
            "not_supported" => RulePart, "bad_value" => RulePart, "count_and_until" => NoFields
        }
        RepeatProblem [why] {
            "pattern_not_understood" => UnreadablePattern,
            "too_much_work" => NoFields, "too_many" => NoFields
        }
    }
    define! { c;
        RulePart { part: Text }
        UnreadablePattern { problem: PatternProblem }
        EventTime {
            starts: EventStart, ends: EventStart, all_day: Flag Maybe,
            time_zone: Text Maybe, repeats: Text Maybe
        }
        RepeatRule {
            frequency: Frequency Nullable, interval: Uint, weekdays: [Weekday], position: Integer Nullable,
            days_of_month: [Integer], months: [Uint], until: Day Nullable, count: Uint Nullable,
            complicated: Flag
        }
        Whom { entity: RowId, name: Text Nullable, colour: Text Nullable }
        AgendaCalendar {
            id: RowId, name: Text Nullable, colour: Text Nullable, whose: Whom Nullable,
            busy_owner: Whom Nullable, busy_only: Flag
        }
        AgendaItem {
            event: RowId, occurrence: EventStart Nullable, starts_at: Moment, ends_at: Moment,
            starts: EventStart, ends: EventStart, all_day: Flag, title: Text Nullable,
            place: Text Nullable, calendar: AgendaCalendar Nullable, for_whom: [Whom],
            for_whom_from_calendar: Flag, note: Text Nullable, kind: Text Nullable, status: Text Nullable,
            gone: Flag, made_by: Text Nullable, repeats: Flag, moved: Flag,
            repeat_problem: RepeatProblem Nullable, zone_not_known: Text Nullable,
            repeat_rule: RepeatRule Nullable, calendar_notes: Text Nullable, calendar_notes_cut: Flag
        }
        AgendaDetails {
            zone: Text, zone_known: Flag, items: [AgendaItem], cut_short: Flag,
            cut_short_because: [CutShort], not_worked_out: [RowId], week_starts: WeekStart
        }
        EventView {
            edit_revision: Revision, own_repeat: Text Nullable, item: AgendaItem, skipped: Flag, own: Flag,
            can_change: Flag, added_by: Whom Nullable, added_at: Moment Nullable,
            calendar_key: Text Nullable, source_id: Text Nullable
        }
        LocalCalendar { key: Text, name: Text, account: Text Maybe }
        CalendarMatch { calendar: RowId, key: Text, restore_from: RowId Optional }
        CalendarInfo {
            id: RowId, name: Text Nullable, colour: Text Nullable, whose: RowId Nullable,
            account: Text Nullable, sent_by: RowId Nullable, sent_here: Flag, sender_removed: Flag,
            shown_as: ShownAs Nullable, read_from: Day Nullable, read_to: Day Nullable,
            read_at: Moment Nullable, key: Text Nullable
        }
        EventMatch { source_id: Text, event: RowId, by: MatchedBy, unknown_link: Flag, foreign_link: Flag }
        SkipsNotJudged { event: RowId, why: SkipsWhy }
        ReadCalendar {
            key: Text, id: Text Maybe, name: Text, colour: Text Maybe, account: Text Maybe,
            confirmed_new: Flag Optional
        }
        ReadOccurrence {
            original_start: EventStart, skipped: Flag Optional, starts: EventStart Maybe,
            ends: EventStart Maybe, title: Text Maybe, place: Text Maybe, notes: Text Maybe
        }
        ReadEvent {
            source_id: Text, link: Text Maybe, title: Text Maybe, starts: EventStart, ends: EventStart,
            starts_at: Moment, ends_at: Moment, all_day: Flag, time_zone: Text Maybe, repeats: Text Maybe,
            place: Text Maybe, notes: Text Maybe, cancelled: Flag Optional, changed_at: Moment Maybe,
            occurrences: [ReadOccurrence] Optional, occurrence_starts: [Moment] Maybe
        }
        ReadPart { pass: Text, last: Flag }
        CalendarReading {
            calendar: ReadCalendar, from: Day, to: Day, permission: Flag, finished: Flag, from_at: Moment,
            to_at: Moment, part: ReadPart Maybe, events: [ReadEvent] Optional
        }
        OwnEventChange {
            title: Text Maybe, time: EventTime Maybe, place: Text Maybe, repeats: Text Maybe,
            note: Text Maybe
        }
        SetBy { by: Whom Nullable, how: HowSet, actor: Text Nullable, at: Moment, on: Day Nullable, entry: EntryId }
        EventTodo: DueTodo { tie: Tie, days_before: Integer Nullable, occurrence: EventStart Nullable }
        OccurrenceInput { event: RowId, occurrence: EventStart Maybe }
        EventTasks: OccurrenceInput { today: Day }
        AgendaRequest {
            from: Moment, to: Moment, include_cancelled: Flag Default,
            include_gone: Flag Default, for_display: Flag Default
        }
        Agenda { agenda: AgendaDetails }
        DueRows { todos: [DueTodo] }
        CalendarLink { calendar: RowId, key: Nonempty }
        CalendarRef { calendar: RowId }
        CalendarTaken {
            calendar: RowId Nullable, new_calendar: Flag, taken: Flag, judged: Flag, entries: [EntryId],
            events: [EventMatch], gone: [RowId], repeated: Flag, skips_not_judged: [SkipsNotJudged]
        }
        Booking { todo: RowId, revision: Revision }
        EventFields {
            title: Text, starts: EventStart, ends: EventStart, all_day: Flag Default,
            time_zone: Text Maybe, repeats: Text Maybe, place: Text Maybe, code: Text Maybe
        }
        EventCreation: EventFields { r#for: [RowId] Maybe, kind: Text Maybe, note: Text Maybe, booking: Booking Optional }
        CalendarWrite {
            event: RowId, calendar: RowId, calendar_key: Nonempty, link: Nonempty, title: Text Nullable,
            starts: EventStart Nullable, ends: EventStart Nullable, all_day: Flag Nullable,
            time_zone: Text Nullable, repeats: Text Nullable, place: Text Nullable
        }
        EventAdded { event: RowId, entry: EntryId, repeated: Flag Optional, write: CalendarWrite Nullable }
        EventRef { event: RowId, revision: Revision Legacy, code: Text Maybe }
        EventWithPerson: EventRef { entity: RowId }
        EventFor: Done { event_for: RowId }
        ChangeEvent: EventFields { event: RowId, revision: Revision Legacy }
        EditEvent: EventRef { change: OwnEventChange, r#for: [RowId] Maybe }
        EventSource { id: RowId, calendar: RowId, event: RowId, source_id: Text, gone: Flag }
        EventChange {
            id: RowId, event: RowId, original_start: EventStart, what: EventChangeKind Nullable,
            starts: EventStart Nullable, ends: EventStart Nullable, title: Text Nullable,
            place: Text Nullable, calendar_notes: Text Nullable, calendar_notes_cut: Flag Nullable, gone: Flag
        }
        WriteIntent { state: WriteState, source_id: Text Nullable }
        EventRow {
            id: RowId, title: Text Nullable, kind: Text Nullable, starts: EventStart Nullable,
            ends: EventStart Nullable, all_day: Flag Nullable, time_zone: Text Nullable, repeats: Text Nullable,
            place: Text Nullable, note: Text Nullable, calendar_notes: Text Nullable, calendar_notes_cut: Flag Nullable,
            status: Text Nullable, calendar: RowId Nullable, made_by: Text Nullable, changed_at: Moment Nullable,
            gone: Flag, r#for: [RowId], changes: [EventChange], sources: [EventSource], write: WriteIntent Optional
        }
        CalendarRow {
            id: RowId, name: Text Nullable, colour: Text Nullable, whose: RowId Nullable, account: Text Nullable,
            sent_by: RowId Nullable, shown_as: ShownAs Nullable, read_from: Day Nullable, read_to: Day Nullable,
            read_at: Moment Nullable, gone: Flag, key: Text Nullable
        }
    }
    operations! { c, "commands/calendar";
        calendars [Personal Read ReadAgain] {} => {calendars: [CalendarInfo]} [];
        likely_calendar_matches [Personal Read ReadAgain] {local: [LocalCalendar]} => {matches: [CalendarMatch]} [];
        link_local_calendar [Personal Link CheckStatus] CalendarLink => CalendarLink [calendars, calendar_writes];
        unlink_local_calendar [Personal Unlink CheckStatus] CalendarRef => CalendarRef [calendars, calendar_writes];
        take_over_calendar [Personal Send ActorAndPayload] {calendar: RowId, key: Text, restore_from: RowId Optional} =>
            UndoReceipt [calendars, calendar_writes, events, history];
        set_calendar_whose [Personal Edit ActorAndPayload] {calendar: RowId, whose: RowId Replace} =>
            UndoReceipt [calendars, events, agenda, history];
        set_new_events_calendar [Personal Configure ActorAndPayload] {calendar: RowId Replace} =>
            UndoReceipt [calendars, household, history];
        shown_as [Personal Read ReadAgain] {key: Text} => {shown_as: ShownAs} [];
        set_shown_as [Personal Visibility ActorAndPayload] {key: Text, shown_as: ShownAs} =>
            UndoReceipt [calendars, shown_as, events, agenda, history];
        take_calendar_reading [Personal Import ActorAndPayload] {reading: CalendarReading} =>
            CalendarTaken [calendars, events, agenda, today, notification_plan, history];
        event_written [Personal Confirm CheckStatus] {event: RowId, source_id: Nonempty} =>
            {event: RowId, source_id: Nonempty, state: Written} [calendar_writes, events, history];
        calendar_writes [Personal Read ReadAgain] {} => {writes: [CalendarWrite]} [];
        events [Visible Read ReadAgain] {} => {events: [EventRow], calendars: [CalendarRow]} [];
        add_event [ScreenAction Add ActorAndPayload] EventCreation =>
            EventAdded [events, event, agenda, calendar_writes, today, notification_plan, history];
        change_event [ScreenAction Edit ActorAndPayload] ChangeEvent =>
            Done [events, event, agenda, today, notification_plan, history];
        change_own_event [ScreenAction Edit ActorAndPayload] EditEvent =>
            Done [events, event, agenda, today, notification_plan, history];
        remove_event [Personal Remove ActorAndPayload] EventRef =>
            Done [events, event, agenda, today, notification_plan, history];
        remove_own_event [ScreenAction Remove ActorAndPayload] EventRef =>
            Done [events, event, agenda, today, notification_plan, history];
        set_event_for [ScreenAction Edit ActorAndPayload] EventWithPerson => EventFor [events, event, agenda, history];
        remove_event_for [Personal Edit ActorAndPayload] EventWithPerson => Done [events, event, agenda, history];
        set_event_whom [Personal Edit ActorAndPayload] {
            event: RowId, r#for: [RowId] Replace, revision: Revision Legacy
        } => Done [events, event, agenda, history];
        set_event_kind [Personal Edit ActorAndPayload] {event: RowId, kind: Text Replace, revision: Revision Legacy} =>
            Done [events, event, agenda, history];
        set_event_note [Personal Edit ActorAndPayload] {event: RowId, note: Text Replace, revision: Revision Legacy} =>
            Done [events, event, agenda, history];
    }
    operations! { c, "commands/today";
        due [Visible Read ReadAgain] {today: Day} => DueRows [];
        today [Visible Read ReadAgain] {today: Day, everyone: Flag Default} => DueRows [];
        agenda [Visible Read ReadAgain] AgendaRequest => Agenda [];
        week_around [Visible Read ReadAgain] {day: Day} => {from: Moment, to: Moment} [];
    }
    operations! { c, "commands/screens";
        event [Visible Read ReadAgain] OccurrenceInput => {event: EventView Nullable} [];
        event_todos [Visible Read ReadAgain] EventTasks => {todos: [EventTodo]} [];
        gone_reasons [Personal Read ReadAgain] {r#type: EntityType} => {choices: [VariantOption]} [];
        who_set [Personal Read ReadAgain] {table: Text, row: RowOrHome, column: Text} => {set_by: SetBy Nullable} [];
    }
}
