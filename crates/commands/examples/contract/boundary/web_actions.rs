//! Browser tool turns, scoped hub examples and the selected-file adapters.
//! Reviewable semantic checks such as matching an action to its first
//! saved ID stay at the transport, alongside these structural contracts.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        ToolType ["function"]
        ObjectType ["object"]
        StringType ["string"]
        WebSource ["example", "albums", "unavailable"]
        JpegType ["image/jpeg"]
    }
    aliases! { c;
        ToolFields Dictionary [ToolProperty]
        ValueOrGroup Either [StoredValue, DetailMap]
        ArgumentsMap Dictionary [ValueOrGroup]
        LibraryReply Either [LibraryCatalog, HubPhotoSearchReply, HubPhotoFeed]
        FrameReply Either [FrameAlbums, FrameSlides, PictureBytes]
        EmptyResult Exact [NoFields]
        HubToolReply Either [HubAskJob, PreparedQuestion, LookupText, EmptyResult]
    }
    tagged! { c;
        WebLibrary [read] { "catalog" => Origin, "feed" => WebFeed, "search" => WebSearch }
        WebFrame [read] { "albums" => Origin, "slides" => FrameFeed, "display" => FrameDisplay }
        WebHubTurn [read] {
            "start" => WebHubStart, "poll" => JobTarget, "prepare" => JobTarget,
            "lookup" => JobLookup, "answer" => JobAnswer, "failed" => JobTarget
        }
    }
    define! { c;
        ToolProperty { r#type: StringType, description: Text }
        ToolParameters { r#type: ObjectType, properties: ToolFields, required: [Nonempty] }
        ToolFunction { name: Nonempty, description: Text, parameters: ToolParameters }
        WebTool { r#type: ToolType, function: ToolFunction }
        WebDescription {
            system: Text, tools: [WebTool], max_calls: Positive, max_lookups: Positive, max_per_round: Positive
        }
        ReadChat { chat: RowId }
        WebChat { lines: [ChatLine], active: Flag }
        WebTurn: TurnInput { name: Nonempty, arguments: ArgumentsMap, today: Day }
        ToolResult { text: Text, lookup: LookupEvidence Optional, draft: Yes Optional, applied: Flag Optional }
        WebAnswer: TurnInput { text: Text, failed: Flag Optional }
        StoppedAnswer { line: ChatLine Nullable }
        ReviewCard: CardTarget { today: Day, edit: ReviewedEdits Optional }
        WebPhoto { entity: RowId, jpeg: Jpeg, revision: Revision Legacy }
        WebPhotoPick: NewPhotoPick { collection: RowId, jpeg: Jpeg Optional }
        WebTiming { todo: RowId, timing: Timing }
        WebWhom: SetEventWhomInput { code: Text Optional }
        Origin { device: RowId, mode: WebSource, today: Day }
        WebFeed: Origin { album: Text Optional }
        WebSearch: Origin { filter: HubPhotoSearchQuery }
        LibraryCatalog { albums: [HubPhotoAlbum], filters: HubPhotoPeopleReply }
        WebAsset: Origin { key: Nonempty, size: HubSize, jpeg: Jpeg }
        PictureBytes { r#type: JpegType, jpeg: Jpeg }
        FrameFeed: Origin { album: Nonempty }
        FrameDisplay: Origin { key: Nonempty, jpeg: Jpeg, album: Nonempty Optional, collection: RowId Optional }
        FrameAlbum { id: Nonempty, name: Text }
        FrameAlbums { albums: [FrameAlbum] }
        FrameSlides { slides: [Nonempty] }
        WebHubStart: Origin { question: Nonempty, history: [HubTurn] }
        JobTarget: Origin { job_id: RowId }
        JobLookup: JobTarget { name: Nonempty, arguments: ArgumentsMap }
        JobAnswer: JobTarget { answer: Nonempty }
        PreparedQuestion: WebDescription { question: Text }
        LookupText { text: Text }

        SampleEdit {
            title: Text, starts: EventStart, ends: EventStart, all_day: Flag, time_zone: Nonempty,
            notes: Text Maybe, place: Text Maybe, repeats: Text Maybe
        }
        SampleRow: SampleEdit {
            source_id: Nonempty, link: Text Maybe, partial: Flag Optional, starts_at: Moment, ends_at: Moment
        }
        ExampleSource { calendar: RowId, key: Nonempty, name: Text, row: SampleRow }
        GroupReceipt {
            entry: [EntryId] Optional, id: RowId Optional, todo: RowId Optional, event: RowId Optional,
            collection: RowId Optional, pick: RowId Optional, undoes: EntryId Optional, repeated: Flag Optional
        }
    }
    c.alternatives("FrameDisplay", &["album", "collection"], false);
    c.browser("ask_chat", "ReadChat", "WebChat");
    c.browser("ask_delete_chat", "ReadChat", "NoFields");
    c.browser("ask_stop", "TurnInput", "StoppedAnswer");
    c.browser("ask_confirm_proposal", "ReviewCard", "CardSave");
    c.browser("set_photo", "WebPhoto", "Done");
    c.browser("add_photo_pick", "WebPhotoPick", "AddedPhotoPick");
    // Only the native V1 harness accepts the old untagged form.
    c.browser("set_timing", "WebTiming", "Done");
    c.browser("set_event_whom", "WebWhom", "Done");

    operations! { c, "web/ask";
        ask_policy [Personal Inspect ReadAgain] {} => KeptPolicy [];
        ask_set_policy [Personal Configure CheckStatus] {auto: Flag} => KeptPolicy [ask_policy];
        ask_describe [Personal Inspect ReadAgain] {today: Day, computer: Flag Optional} => WebDescription [];
        ask_begin [Personal BeginTurn CheckTurn] {question: Nonempty, chat: RowId Maybe} =>
            {chat: RowId, turn: RowId, question: Text} [ask_chats, ask_chat];
        ask_tool [Personal AdvanceTurn CheckTurn] WebTurn => ToolResult [ask_chat, history, today];
        ask_answer [Personal FinishTurn CheckTurn] WebAnswer => Answered [ask_chat, ask_chats];
    }
    operations! { c, "web/hub";
        hub_library_demo [Personal Read ReadAgain] WebLibrary => LibraryReply [];
        hub_asset_demo [Personal Fetch ReadAgain] WebAsset => PictureBytes [];
        hub_frame_demo [Visible Read ReadAgain] WebFrame => FrameReply [];
        hub_ask_demo [Personal Ask CheckTurn] WebHubTurn => HubToolReply [];
    }
    operations! { c, "ui/calendarSource";
        example_event [Personal Read ReadAgain] {event: RowId} => {source: ExampleSource Optional} [];
        save_example_event [Personal Edit CheckStatus] {
            event: RowId, before: ExampleSource, remove: Flag Optional, change: SampleEdit Optional
        } => CalendarTaken [example_event, event, events, agenda, today, history];
    }
    operations! { c, "web/edits";
        apply_edits [Personal Edit ActorAndPayload] {actions: BrowserActions} => GroupReceipt
            [home_lists, entity_page, todo, today, event, list, photo_collection, history];
    }
}
