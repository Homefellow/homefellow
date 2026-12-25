//! Optional home hub and the V1 console surface. Scope is checked against
//! actual client adapters. Test controls still require the file-keys build.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        HubAskStatus ["running", "done", "failed"]
        HubSize ["thumb", "display", "original"]
    }
    aliases! { c;
        SearchYear Either [Text, Number]
        DumpRows Array [Text]
        SnapshotTables Dictionary [DumpRows]
    }
    define! { c;
        HubPhotoAlbum { id: Text, name: Text, asset_count: Natural, feed_url: Text }
        HubPhoto {
            asset_id: Text, source_ref: Text, taken_at: Text Maybe, width: Uint Maybe, height: Uint Maybe,
            entity_ids: [Text] Optional, album_ids: [Text] Optional, is_favorite: Flag Optional,
            thumb_url: Text, display_url: Text, original_url: Text
        }
        HubPhotoFeed { album: Text Maybe, assets: [HubPhoto] }
        HubPhotoPerson { id: Text, name: Text, entity_id: Text Maybe, is_favorite: Flag Optional }
        HubPhotoPeopleReply { people: [HubPhotoPerson], library_search_enabled: Flag Optional }
        HubPhotoSearchQuery {
            people: [Text] Optional, year: Text Maybe, favorites: Flag Optional, query: Text Maybe,
            album_id: Text Maybe, page: Uint Maybe, limit: Uint Maybe
        }
        HubPhotoSearchReply {
            assets: [HubPhoto], page: Uint, has_more: Flag Optional, library_search_enabled: Flag Optional
        }
        HubAskJob {
            job_id: Text, status: HubAskStatus, answer: Text Maybe, tools_used: [Text] Optional,
            error_code: Text Maybe, error: Text Maybe, created_at: Text Maybe, finished_at: Text Maybe
        }
        Hub { hub_url: Nonempty, hub_device_id: RowId }
        HubAlbum: Hub { album_id: Text Maybe }
        HubAsset: Hub { asset_id: Text, size: HubSize Maybe, path: Text }
        HubSearch: Hub {
            people: [Text] Maybe, year: SearchYear Maybe, favorites: Flag Default, query: Text Maybe,
            album_id: Text Maybe, page: Uint Maybe, limit: Uint Maybe
        }
        HubTurn { question: Text, answer: Text }
        HubQuestion: Hub { question: Text, today: Day Maybe, history: [HubTurn] Maybe }
        HubPoll: Hub { job_id: Text }
        SnapshotMember { device: RowId, adult: Flag, joined_at: Natural, removed_at: Natural Nullable }
        SnapshotMembership { devices: [SnapshotMember], version: Natural, key_number: Natural }
        ConsoleTask {
            id: RowId, title: Text, note: Text Nullable, status: Text Nullable, private: Flag, done: Flag,
            timing: RawTiming, ticks: [TodoTick]
        }
        TestBundle {
            device: RowId, first: Natural, household: RowId, key_number: Natural, last: Natural,
            sealed: Text, signature: Text, version: Natural
        }
    }
    operations! { c, "ffi/hub";
        hub_photo_albums [Visible Read ReadAgain] Hub => {albums: [HubPhotoAlbum]} [];
        hub_photo_feed [Visible Read ReadAgain] HubAlbum => HubPhotoFeed [];
        hub_photo_asset [Visible Fetch NewCandidate] HubAsset => {path: Text, content_type: Text, bytes: Natural} [];
        hub_photo_people [Personal Read ReadAgain] Hub => HubPhotoPeopleReply [];
        hub_photo_search [Personal Read ReadAgain] HubSearch => HubPhotoSearchReply [];
        hub_ask_start [Personal Ask CheckTurn] HubQuestion => HubAskJob [hub_ask_poll];
        hub_ask_poll [Personal Read ReadAgain] HubPoll => HubAskJob [];
    }
    operations! { c, "ffi/commands";
        ping [Device Read ReadAgain] {} => {pong: Yes} [];
        snapshot [Device Read ReadAgain] {tables: Flag Default} =>
            {hash: Digest, tables: SnapshotTables Optional, members: SnapshotMembership Maybe} [];
        add_person [Personal Add ActorAndPayload] {name: Text} =>
            {person: RowId Nullable, entry: EntryId Nullable} [home_lists, history];
        set_title [Personal Edit ActorAndPayload] {todo: RowId, title: Text} => UndoReceipt [todo, todos, today, history];
        set_note [Personal Edit ActorAndPayload] {todo: RowId, note: Text} => UndoReceipt [todo, todos, today, history];
        todos [Visible Read ReadAgain] {} => {todos: [ConsoleTask]} [];

        make_needing [Personal Edit ActorAndPayload] {todo: RowId, note: Text, needs: Positive} =>
            UndoReceipt [todo, todos, history];
        set_clock_offset [Device Configure CheckStatus] {seconds: Integer} => {clock_offset_seconds: Integer} [status];
        set_offline [Device Configure CheckStatus] {offline: Flag Default} => {offline: Flag} [status];
        set_rules_version [Device Configure CheckStatus] {version: Positive} => {rules_version: Positive, held: Natural} [status];
        try_open_bundle [Personal Verify Transient] {bundle: TestBundle} =>
            {opened: Flag, key_number: Natural, why: Text Optional} [];
    }
}
