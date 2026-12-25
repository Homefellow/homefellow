//! Personal conversations, reviewed proposals, voice and model runtime.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    aliases! { c;
        EntryOrEmpty Either [EntryId, EmptyText]
        MetricMap Dictionary [Measurement]
        Measurement Either [Number, Text, Flag, NullValue]
        ModeMap Dictionary [ChangeMode]
        ProposalData Projection [EditableValues]
    }
    variants! { c;
        EmptyText [""]
        Thinking ["off", "short", "full"]
        ChangeMode ["confirm_all", "auto_add"]
        ProposalDomain ["calendar", "todo", "list", "home", "contact"]
        Speaker ["person", "homefellow"]
        Ending ["answered", "stopped", "gave_up", "cut_off", "timed_out"]
        VoicePlatform ["ios", "macos", "android"]
        VoiceRole ["vad", "kws", "stt", "tts"]
        SpeechStrategy ["on_device", "system_tts", "home_node"]
        ReadAloud ["always", "voice_turns", "off"]
        SingleLine ["text"]
        MultipleLines ["multiline"]
        CardTime ["event_time"]
        CardDay ["day"]
        CardItems ["items"]
        CardPhone ["phone"]
        CardEmail ["email"]
    }
    tagged! { c;
        ModelSetting [kind] { "on_device" => ModelFile, "address" => ModelAddress }
        ModelTest [state] { "working" => NoFields, "done" => Tested }
        AskStage [doing] {
            "loading" => NoFields, "reading" => ReadingStage,
            "thinking" => CountingStage, "writing" => CountingStage
        }
        AskStep [state] { "working" => AskWorking, "done" => Answered }
        ProposalStatus [state] {
            "pending" => NoFields, "applied" => Applied, "dismissed" => NoFields, "undone" => NoFields
        }
        CardInput [key] {
            "title" => EditTitle, "notes" => EditNotes, "starts" => EditTime, "ends" => EditEnd,
            "place" => EditTitle, "due" => EditDay, "items" => EditItems, "name" => EditTitle,
            "text" => EditNotes, "label" => EditTitle, "street1" => EditTitle,
            "phone" => EditPhone, "email" => EditEmail
        }
    }
    define! { c;
        ModelFile { file: Nonempty, thinking: Thinking Maybe }
        ModelAddress { url: Nonempty, model: Nonempty }
        ChosenModel { model: ModelSetting Nullable }
        Tested { seconds: Number }
        ReadingStage { done: Uint, total: Uint }
        CountingStage { tokens: Uint }
        ChangePolicy { mode: ChangeMode Default, domain_overrides: ModeMap Default }
        KeptPolicy { policy: ChangePolicy }
        LookupEvidence {
            lookup: Text, found: Flag, asked: Text Optional, matched: Text Optional, name: Text Optional,
            entity: Text Optional, from: Text Optional, to: Text Optional, args: Text Optional,
            ms: Natural Optional, rows: Uint Optional
        }
        AskWorking { looked_up: [LookupEvidence], partial: Text, stage: AskStage Nullable, running: [LookupEvidence] }
        Answered { line: ChatLine }
        ChatLine {
            id: RowId, speaker: Speaker, text: Text, at: Moment, looked_up: [LookupEvidence],
            proposals: [ActionProposal] Optional, ending: Ending Nullable, timings: Text Optional
        }
        ChatSummary {
            id: RowId, title: Text, started_at: Moment, last_at: Moment, about: [ChatAbout],
            days: Flag, questions: [Text]
        }
        ChatAbout { entity: Text, name: Text }
        Applied { entry_id: EntryOrEmpty, auto: Flag Default }
        ProposalField { label: Text, value: Text }
        CardLabel { label: Nonempty }
        EditTitle: CardLabel { kind: SingleLine }
        EditNotes: CardLabel { kind: MultipleLines }
        EditTime: CardLabel { kind: CardTime }
        EditEnd: CardLabel { kind: CardTime, last_day: Day Optional }
        EditDay: CardLabel { kind: CardDay }
        EditItems: CardLabel { kind: CardItems }
        EditPhone: CardLabel { kind: CardPhone }
        EditEmail: CardLabel { kind: CardEmail }
        ActionProposal {
            id: Nonempty, domain: ProposalDomain, op: Nonempty, is_additive: Flag, confirm_label: Text,
            title: Text, details: [ProposalField] Legacy, status: ProposalStatus, edit_fields: [CardInput] Legacy,
            payload: ProposalData
        }
        // A display reads the typed editable values only. The original
        // selection in the stored payload stays with Rust at confirmation.
        EditableValues {
            title: Text Maybe, notes: Text Maybe, starts: Text Maybe, ends: Text Maybe, place: Text Maybe,
            due: Text Maybe, items: [Text] Maybe, name: Text Maybe, text: Text Maybe, label: Text Maybe,
            street1: Text Maybe, phone: Text Maybe, email: Text Maybe
        }
        ReviewedEdits {
            title: Nonempty Optional, notes: Nonempty Optional, starts: Nonempty Optional, ends: Nonempty Optional,
            last_day: Day Optional,
            place: Nonempty Optional, due: Nonempty Optional, items: [Nonempty] Optional, name: Nonempty Optional,
            text: Nonempty Optional, label: Nonempty Optional, street1: Nonempty Optional, phone: Nonempty Optional,
            email: Nonempty Optional, new_title: Nonempty Legacy
        }
        CardTarget { chat: RowId, message: RowId, proposal: Nonempty }
        ConfirmCard: CardTarget { today: Day, payload: ReviewedEdits Maybe }
        CardReply { proposal: ActionProposal }
        CardSave: CardReply { done: SavedChange }
        CardUndo: CardReply { undoes: EntryId }
        SavedChange { id: RowId, entry: EntryId Nullable, repeated: Flag }
        TurnInput { chat: RowId, turn: RowId Legacy }
        AskStepInput: TurnInput { today: Day, models_folder: Nonempty Maybe }
        VoicePreset { id: Nonempty, name: Text, line: Text }
        VoiceModel {
            id: Nonempty, role: VoiceRole, name: Text, file: Nonempty, bytes: Natural, sha256: Digest,
            size_words: Text, line: Text, notice: Text, memory_needed: Natural, languages: [Text],
            recommended: Flag, platforms: [VoicePlatform] Optional, url: Text Optional, voices: [VoicePreset] Optional
        }
        VoicePlan {
            vad_id: Text Nullable, kws_id: Text Nullable, stt_id: Text Nullable, tts_id: Text Nullable,
            tts_strategy: SpeechStrategy, sequential_unload: Flag, total_download_bytes: Natural
        }
        VoiceOptions {
            read_aloud: ReadAloud Default, voice_id: Text Default, speech_rate: Number Default,
            wake_word_enabled: Flag Default, wake_phrase: Text Default, auto_send_on_pause: Flag Default,
            follow_up_window_secs: Uint Default
        }
        VoiceSettings {
            read_aloud: ReadAloud, voice_id: Text, speech_rate: Number,
            wake_word_enabled: Flag, wake_phrase: Text, auto_send_on_pause: Flag, follow_up_window_secs: Uint
        }
        SelectedVoice { settings: VoiceSettings }
    }
    operations! { c, "ffi/ask";
        ask [Personal BeginTurn CheckTurn] {question: Text, chat: RowId Maybe} =>
            {chat: RowId, turn: RowId} [ask_chats, ask_chat];
        ask_step [Personal AdvanceTurn CheckTurn] AskStepInput => AskStep [ask_chat, ask_chats, history, today];
        ask_stop [Personal StopTurn CheckTurn] TurnInput => Answered [ask_chat, ask_chats];
        ask_chats [Personal Inspect ReadAgain] {} => {chats: [ChatSummary]} [];
        ask_chat [Personal Inspect ReadAgain] {chat: RowId} =>
            {lines: [ChatLine], waiting: Flag, working: Flag} [];
        ask_delete_chat [Personal Delete CheckTurn] TurnInput => {deleted: RowId} [ask_chats, ask_chat];
        ask_changes_policy [Personal Inspect ReadAgain] {} => KeptPolicy [];
        set_ask_changes_policy [Personal Configure CheckStatus] {
            mode: ChangeMode Maybe, policy: ChangePolicy Maybe, domain_overrides: ModeMap Maybe
        } => KeptPolicy [ask_changes_policy];
        ask_model [Personal Inspect ReadAgain] {} => ChosenModel [];
        set_ask_model [Personal Configure CheckStatus] {model: ModelSetting Replace, if_model: ModelSetting Maybe} =>
            ChosenModel [ask_model];
        test_ask_model [Personal Test Transient] {model: ModelSetting Maybe, models_folder: Nonempty Maybe} =>
            {test: RowId} [test_ask_model_result];
        test_ask_model_result [Personal Poll Transient] {test: Nonempty} => ModelTest [];
        ask_pause [Device Suspend Transient] {} => {paused: Natural} [ask_chat];
        ask_release_model [Device Release Transient] {} => {released: Yes} [];
        ask_log_note [Personal Append Transient] {models_folder: Nonempty, note: MetricMap} => {kept: Flag} [];
        ask_warm [Personal Prepare Transient] {today: Day, models_folder: Nonempty Maybe} => {warming: Flag} [];
        ask_warm_stop [Device Stop Transient] {} => {stopped: Yes} [];
        ask_speed_check [Personal Test Transient] {models_folder: Nonempty, files: [Text] Maybe, today: Day} =>
            {started: Yes} [ask_speed_check_state];
        ask_speed_check_state [Personal Inspect ReadAgain] {} => {running: Flag, done: Natural, total: Natural} [];
    }
    operations! { c, "commands/ask";
        ask_confirm_proposal [Personal Confirm ActorAndPayload] ConfirmCard =>
            CardSave [ask_chat, today, history, notification_plan];
        ask_dismiss_proposal [Personal Dismiss CheckTurn] CardTarget => CardReply [ask_chat];
        ask_undo_proposal [Personal Undo ActorAndPayload] CardTarget =>
            CardUndo [ask_chat, today, history, notification_plan];
    }
    operations! { c, "ffi/voice";
        voice_catalog [Device Inspect ReadAgain] {
            platform: VoicePlatform Maybe, memory_bytes: Positive Maybe, is_32bit_arm: Flag Default,
            has_home_node: Flag Default
        } => {models: [VoiceModel], voices: [VoicePreset], plan: VoicePlan Nullable} [];
        voice_settings [Device Inspect ReadAgain] {} => SelectedVoice [];
        set_voice_settings [Personal Configure CheckStatus] {settings: VoiceOptions Replace} =>
            SelectedVoice [voice_settings];
        voice_keyterms [Personal Inspect ReadAgain] {} => {keyterms: [Text]} [];
        voice_prepare_spoken [Device Prepare ReadAgain] {text: Text, finish: Flag Default, previous: Text Maybe} =>
            {cleaned: Text, chunks: [Text]} [];
    }
}
