//! The household, personal device and shared screen use the same command set.
//! A person named by a tap on the screen is credit, never a grant of access.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        PrivateTable ["todo","note","list"]
        WidgetSize ["6x2","12x1","8x1","6x1","4x1","3x1"]
        ScreenEditing ["off","code","anyone"]
    }
    aliases! { c;
        ColourMap Dictionary [AssignedColour]
    }
    tagged! { c;
        ListForm [action] { "create" => CreateList, "change" => UpdateList }
    }
    define! { c;
        CreateList { name: Text, icon: Text Maybe, private: Flag }
        UpdateList { list: RowId, name: Text Maybe, icon: Text Maybe, private: Flag Maybe }
        ListAdder { person: RowId Nullable, screen: Text Nullable, at: Moment }
        ListItem { id: RowId, text: Text, ticked: Flag, added: ListAdder Nullable }
        ListInfo { id: RowId, name: Text, icon: Text Nullable, groceries: Flag, made: Flag, private: Flag }
        ListDetails: ListInfo { to_get: [ListItem], ticked: [ListItem], chips: [Text], suggestions: [Text] }
        ListSummary: ListInfo { to_get: Natural, added_by: [RowId] }
        SaveList { form: ListForm }
        RemoveList { list: RowId, by: RowId Maybe }
        ListAddition { list: RowId Maybe, text: Text Maybe, texts: [Text] Maybe, by: RowId Maybe }
        TickListItem { item: RowId, ticked: Flag Default, by: RowId Maybe }
        RemoveListItem { item: RowId, by: RowId Maybe }
        EditListItem { item: RowId, text: Text, by: RowId Maybe }
        ClearTicked { list: RowId, by: RowId Maybe }

        NewChore { title: Text, icon: Text Maybe, days: Integer, stars: Integer, for_whom: [RowId] }
        ChoreChange {
            title: Text Maybe, icon: Text Maybe, days: Integer Maybe, stars: Integer Maybe, for_whom: [RowId] Maybe
        }
        NewReward { title: Text, icon: Text Maybe, stars: Integer, child: RowId Maybe }
        TickChore { chore: RowId, child: RowId, on: Day, revision: Revision Legacy, by: RowId Maybe }
        TakeBackStar { tick: RowId, entry: EntryId Legacy, code: Text Maybe, by: RowId Maybe }
        GiveReward { reward: RowId, on: Day, revision: Revision Legacy, code: Text Maybe, by: RowId Maybe }
        ChoreTick {
            id: RowId, entry: EntryId, at: Moment, by: RowId Nullable, screen: Text Nullable,
            device: Text Nullable, stars: Integer
        }
        RewardGoal {
            edit_revision: Revision, reward: RowId, title: Text, icon: Text Nullable,
            stars: Integer, have: Integer, reached: Flag, child: RowId Nullable
        }
        ChoreDetail { edit_revision: Revision, title: Text, icon: Text, days: Integer, stars: Integer }
        Chore: ChoreDetail { id: RowId, for_whom: [RowId] }
        ChoreToday: ChoreDetail { chore: RowId, done: ChoreTick Nullable }
        ChildChores {
            child: RowId, name: Text, picture: Text Nullable, colour: Text Nullable, stars: Integer,
            chores: [ChoreToday], left: Natural, goal: RewardGoal Nullable
        }
        ChoresDay { on: Day, children: [ChildChores], family: RewardGoal Nullable, chores: [Chore] }

        NodeWrites { lists: Flag, calendars: Flag, todos: Flag, home: Flag }
        NodeSettingsChange {
            node: Flag Maybe, write_lists: Flag Maybe, write_calendars: Flag Maybe,
            write_todos: Flag Maybe, write_home: Flag Maybe
        }
        ScreenCalendar {
            calendar: RowId, name: Text Nullable, colour: Text Nullable, shared_as: Text,
            chosen: Text Nullable, shown_as: Text
        }
        DeviceSettings {
            device: RowId, shared: Flag, name: Text, family_screen: Flag, chores: Flag,
            lists: Flag, todos: Flag, rests_after: Integer, night_from: Integer, night_to: Integer,
            code_set: Flag, events_edit: ScreenEditing, node: Flag, node_writes: NodeWrites,
            calendars: [ScreenCalendar], device_type: DeviceType Optional,
            hub_device: RowId Optional, hub_devices: [RowId] Optional
        }
        DeviceSettingsChange {
            shared: Flag Maybe, name: Text Maybe, family_screen: Flag Maybe, chores: Flag Maybe,
            lists: Flag Maybe, todos: Flag Maybe, rests_after: Integer Maybe, night_from: Integer Maybe,
            night_to: Integer Maybe, events_edit: ScreenEditing Maybe
        }
        AssignedColour { colour: Text, picked: Flag }
        Undo { entry: EntryId }
        Undone { entry: EntryId, undoes: EntryId, repeated: Flag Optional }
        UndoOnScreen { entry: EntryId }

        WidgetPlacement { id: Text, on: Flag, variant: Text, size: WidgetSize }
        TodayBoard { preset: Text Maybe, widgets: [WidgetPlacement] }
        VariantOption { id: Text, label: Text }
        SizeOption { size: WidgetSize, label: Text }
        WidgetSpec { id: Text, name: Text, app: Text Nullable, variants: [VariantOption], sizes: [SizeOption] }
        PresetSpec: VariantOption { description: Text }
        ResolvedTodayBoard {
            device: RowId, customized: Flag, preset: Text Nullable, widgets: [WidgetPlacement],
            presets: [PresetSpec], catalog: [WidgetSpec]
        }
    }
    c.alternatives("ListAddition", &["text", "texts"], false);
    c.alternatives("SetTodayBoardInput", &["board", "preset"], true);
    operations! { c, "commands/family";
        lists [Visible Read ReadAgain] {} => {lists: [ListSummary]} [];
        list [Visible Read ReadAgain] {list: RowId Maybe} => {list: ListDetails} [];
        save_list [Adult Edit ActorAndPayload] SaveList => Done [lists, list, history];
        add_list [Adult Add ActorAndPayload] {name: Text, icon: Text Maybe, by: RowId Maybe} =>
            Done [lists, list, history];
        change_list [Adult Edit ActorAndPayload] {list: RowId, name: Text Maybe, icon: Text Maybe, by: RowId Maybe} =>
            Done [lists, list, history];
        remove_list [Adult Remove ActorAndPayload] RemoveList => Done [lists, list, history];
        add_list_items [ScreenAction Add ActorAndPayload] ListAddition => Done [lists, list, history];
        tick_list_item [ScreenAction Complete ActorAndPayload] TickListItem => Done [lists, list, history];
        remove_list_item [Adult Remove ActorAndPayload] RemoveListItem => Done [lists, list, history];
        edit_list_item [Adult Edit ActorAndPayload] EditListItem => Done [lists, list, history];
        clear_ticked [Adult Clear ActorAndPayload] ClearTicked => Done [lists, list, history];
        chores [Visible Read ReadAgain] {on: Day} => {chores: ChoresDay} [];
        add_chore [Adult Add ActorAndPayload] {chore: NewChore, by: RowId Maybe} => Done [chores, history];
        change_chore [Adult Edit ActorAndPayload] {
            chore: RowId, change: ChoreChange, revision: Revision Legacy, by: RowId Maybe
        } => Done [chores, history];
        remove_chore [Adult Remove ActorAndPayload] {chore: RowId, revision: Revision Legacy, by: RowId Maybe} =>
            Done [chores, history];
        tick_chore [ScreenAction Complete ActorAndPayload] TickChore => Done [chores, history];
        take_back_star [AdultOrCode Undo ActorAndPayload] TakeBackStar => Done [chores, history];
        add_reward [Adult Add ActorAndPayload] {reward: NewReward, previous: Revision Maybe, by: RowId Maybe} =>
            Done [chores, history];
        change_reward [Adult Edit ActorAndPayload] {
            reward: RowId, revision: Revision Legacy, title: Text Maybe, icon: Text Maybe,
            stars: Integer Maybe, by: RowId Maybe
        } => Done [chores, history];
        remove_reward [Adult Remove ActorAndPayload] {reward: RowId, revision: Revision Legacy, by: RowId Maybe} =>
            Done [chores, history];
        give_reward [AdultOrCode Complete ActorAndPayload] GiveReward => Done [chores, history];
        device_settings [Visible Read ReadAgain] {device: RowId Maybe} => {settings: DeviceSettings} [];
        set_device_settings [DeviceOwnerOrAdult Configure ActorAndPayload] {
            device: RowId, change: DeviceSettingsChange, by: RowId Maybe
        } => Done [status, devices, device_settings, today_board, history];
        set_node_settings [Adult Configure ActorAndPayload] {
            device: RowId, change: NodeSettingsChange, by: RowId Maybe
        } => Done [status, devices, device_settings, history];
        set_screen_calendar [DeviceOwnerOrAdult Configure ActorAndPayload] {
            device: RowId, calendar: RowId, shown_as: Text Replace, by: RowId Maybe
        } => Done [device_settings, events, today, history];
        set_screen_code [Adult Configure ActorAndPayload] {device: RowId, code: Text Replace, by: RowId Maybe} =>
            Done [device_settings, history];
        check_screen_code [ScreenAction Verify Transient] {code: Text} => {right: Yes} [];
        undo [SamePerson Undo ActorAndPayload] Undo => Undone [history, today, notification_plan];
        undo_on_screen [SameScreen Undo ActorAndPayload] UndoOnScreen => Done [lists, list, chores, today, history];
        colours [Visible Read ReadAgain] {} => {colours: ColourMap, choices: [Text]} [];
        set_colour [Personal Edit ActorAndPayload] {entity: RowId, colour: Text Replace, by: RowId Maybe} =>
            Done [colours, today, history];
        set_private [Personal Visibility ActorAndPayload] {table: PrivateTable, row: RowId, private: Flag, by: RowId Maybe} =>
            Done [todo, list, lists, home_lists, today, history];
    }
    operations! { c, "commands/today";
        today_board [Visible Read ReadAgain] {device: RowId Maybe} => {board: ResolvedTodayBoard} [];
        set_today_board [DeviceOwnerAdultOrCode Configure ActorAndPayload] {
            device: RowId Maybe, board: TodayBoard Maybe, preset: Text Maybe, code: Text Maybe, by: RowId Maybe
        } => Done [today_board, today, history];
    }
}
