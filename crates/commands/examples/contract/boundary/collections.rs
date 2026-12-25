//! Contact forms, reviewed CSV previews, shared photos and their file transport.
//! A patch can leave a field alone, explicitly clear it, or set a value.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        RowStatus ["new", "update", "unchanged", "previously_removed", "invalid"]
        ExportFormat ["generic", "shutterfly", "minted", "avery"]
    }
    aliases! { c;
        HeaderChoice Either [Text, NullValue]
        CsvMapping Dictionary [HeaderChoice]
    }
    define! { c;
        NewContact {
            label: Text, greeting: Text Maybe, members: Text Maybe, person: RowId Maybe,
            street1: Text Maybe, street2: Text Maybe, city: Text Maybe, region: Text Maybe,
            postal_code: Text Maybe, country: Text Maybe, phone: Text Maybe, email: Text Maybe,
            notes: Text Maybe, verified_on: Day Maybe, tags: [Text] Default
        }
        ContactReview { id: RowId, before: NewContact, tags: [Text] }
        ContactChange {
            label: Text Maybe, greeting: Text Maybe, members: Text Maybe, person: RowId Maybe,
            street1: Text Maybe, street2: Text Maybe, city: Text Maybe, region: Text Maybe,
            postal_code: Text Maybe, country: Text Maybe, phone: Text Maybe, email: Text Maybe,
            notes: Text Maybe, verified_on: Day Maybe, review: ContactReview Optional
        }
        CardYearChange { include: Flag Maybe, sent_on: Day Maybe, received_on: Day Maybe }
        ContactsFilter {
            query: Text Maybe, tag: Text Maybe, year: Text Maybe, missing_address_only: Flag Optional,
            include_card_year: Text Maybe
        }
        CardYear { year: Text, include: Flag, sent_on: Day Nullable, received_on: Day Nullable }
        ContactDetails {
            id: RowId, label: Text, greeting: Text Nullable, members: Text Nullable,
            person: RowId Nullable, street1: Text Nullable, street2: Text Nullable, city: Text Nullable,
            region: Text Nullable, postal_code: Text Nullable, country: Text Nullable,
            phone: Text Nullable, email: Text Nullable, notes: Text Nullable, verified_on: Day Nullable,
            tags: [Text], missing_address: [Text], card_year: CardYear Nullable, card_years: [CardYear]
        }
        CsvImport {
            csv: Text, mapping: CsvMapping Maybe, mapping_override: CsvMapping Maybe,
            default_tag: Text Maybe, year: Text Maybe,
            restore_removed: Flag Default, revision: Revision Optional
        }
        CsvColumn { column: Natural, header: Text, field: Text Nullable }
        CsvRow {
            row: Natural, status: RowStatus, id: RowId Nullable, label: Text Nullable, fields: TextMap,
            tags: [Text], changes: [Text], missing_address: [Text], problems: [Text]
        }
        CsvCounts {
            new: Natural, update: Natural, unchanged: Natural, previously_removed: Natural,
            invalid: Natural, missing_address: Natural
        }
        PreviewDetails {
            revision: Revision, headers: [Text], columns: [CsvColumn], has_label: Flag, counts: CsvCounts,
            rows: [CsvRow]
        }
        CsvImported {
            entries: [EntryId], added: Natural, updated: Natural, unchanged: Natural, restored: Natural,
            previously_removed: Natural, invalid: Natural, repeated: Flag
        }
        CsvExport {
            format: ExportFormat Default, tag: Text Maybe, year: Text Maybe, only_complete: Flag Optional
        }
        CsvExported {
            csv: Text, format: ExportFormat, rows: Natural, left_out: Natural, missing_address: Natural
        }
        NewPhotoCollection {
            title: Text, kind: Text Maybe, year: Text Maybe, note: Text Maybe, external_source: Text Maybe
        }
        PhotoReview { id: RowId, before: NewPhotoCollection, revision: Revision }
        PhotoCollectionChange {
            title: Text Maybe, kind: Text Maybe, year: Text Maybe, note: Text Maybe,
            external_source: Text Maybe, review: PhotoReview Optional
        }
        PhotoCollectionsFilter { kind: Text Maybe, year: Text Maybe }
        NewPhotoPick {
            ref_key: Text Maybe, file: RowId Maybe, caption: Text Maybe, taken_on: PartialDate Maybe,
            destination: Revision Optional
        }
        PhotoCollection {
            id: RowId, title: Text, kind: Text, year: Text Nullable, note: Text Nullable,
            external_source: Text Nullable, pick_count: Natural, vote_count: Natural,
            cover: RowId Nullable, destination: Revision, revision: Revision
        }
        PhotoPick {
            id: RowId, ref_key: Text, source: Text, file: RowId Nullable, caption: Text Nullable,
            taken_on: PartialDate Nullable, votes: Natural, voters: [RowId], added_by: RowId Nullable,
            added_at: Text Nullable
        }
        PhotoCollectionPage { collection: PhotoCollection, picks: [PhotoPick] }
        Contacts { contacts: [ContactDetails] }
        ContactGet { contact: RowId }
        Contact { contact: ContactDetails }
        AddContact { contact: NewContact }
        AddedContact: Done { contact: RowId }
        ChangeContact { contact: RowId, change: ContactChange }
        RemoveContact { contact: RowId }
        SetContactTags { contact: RowId, tags: [Text] }
        CardYearForm: CardYearChange { contact: RowId, year: Text }
        CsvPreview { preview: PreviewDetails }

        PhotoCollections { collections: [PhotoCollection] }
        ReadPhotoCollection { collection: RowId }
        AddPhotoCollection { collection: NewPhotoCollection }
        AddedPhotoCollection: Done { collection: RowId }
        ChangePhotoCollection { collection: RowId, change: PhotoCollectionChange }
        RemovePhotoCollection { collection: RowId, revision: Revision Legacy }
        PhotoPickForm: NewPhotoPick { collection: RowId, path: Text Maybe }
        AddedPhotoPick: Done { pick: RowId }
        RemovePhotoPick { pick: RowId }
        TogglePhotoVote { pick: RowId, on: Flag Maybe }
        PhotoVoted: Done { voted: Flag }

        FileIssue { file: RowId, error: Nonempty, message: Text }
        FileProgress { waiting: [RowId], failed: [FileIssue] }
        SentFiles: FileProgress { sent: [RowId] }
        FetchedFiles: FileProgress { fetched: [RowId] }
        FileRequest { file: RowId }
    }
    // V1 also spells the CSV mapping "mapping_override".
    c.alternatives("CsvImport", &["mapping", "mapping_override"], true);
    operations! { c, "commands/contacts";
        contacts_list [Personal Read ReadAgain] ContactsFilter => Contacts [];
        contact_get [Personal Read ReadAgain] ContactGet => Contact [];
        add_contact [Adult Add ActorAndPayload] AddContact => AddedContact [contacts_list, contact_get, history];
        change_contact [Adult Edit ActorAndPayload] ChangeContact => Done [contacts_list, contact_get, history];
        remove_contact [Adult Remove ActorAndPayload] RemoveContact => Done [contacts_list, contact_get, history];
        set_contact_tags [Adult Edit ActorAndPayload] SetContactTags => Done [contacts_list, contact_get, history];
        set_card_year [Adult Edit ActorAndPayload] CardYearForm => Done [contacts_list, contact_get, history];
        contacts_preview_csv [Adult Preview ReadAgain] CsvImport => CsvPreview [];
        contacts_import_csv [Adult Import ActorAndPayload] CsvImport => CsvImported [contacts_list, contact_get, history];
        contacts_export_csv [Personal Export ReadAgain] CsvExport => CsvExported [];
    }
    operations! { c, "commands/photos";
        photo_collections [Visible Read ReadAgain] PhotoCollectionsFilter => PhotoCollections [];
        photo_collection [Visible Read ReadAgain] ReadPhotoCollection => PhotoCollectionPage [];
        add_photo_collection [Adult Add ActorAndPayload] AddPhotoCollection => AddedPhotoCollection
            [photo_collections, photo_collection, history];
        change_photo_collection [Adult Edit ActorAndPayload] ChangePhotoCollection => Done
            [photo_collections, photo_collection, history];
        remove_photo_collection [Adult Remove ActorAndPayload] RemovePhotoCollection => Done
            [photo_collections, photo_collection, file_path, history];
        add_photo_pick [Personal Add ActorAndPayload] PhotoPickForm => AddedPhotoPick
            [photo_collections, photo_collection, file_path, history];
        remove_photo_pick [Adult Remove ActorAndPayload] RemovePhotoPick => Done
            [photo_collections, photo_collection, file_path, history];
        toggle_photo_vote [Personal Vote ActorAndPayload] TogglePhotoVote => PhotoVoted
            [photo_collections, photo_collection, history];
    }
    operations! { c, "commands/files";
        add_file [Personal Add ActorAndPayload] {path: Text, kind: Text Maybe} => Done [file_path, history];
        set_photo [Personal Edit ActorAndPayload] {entity: RowId, path: Text, revision: Revision Legacy} => Done [entity_page, file_path, history];
        send_files [Device Send RetrySync] {} => SentFiles [status];
        fetch_files [Device Fetch RetrySync] {} => FetchedFiles [file_path, status];
        fetch_file [Visible Fetch RetrySync] FileRequest => {file: RowId, path: Text} [file_path];
        file_path [Visible Read ReadAgain] FileRequest => {file: RowId, path: Text Nullable} [];
    }
}
