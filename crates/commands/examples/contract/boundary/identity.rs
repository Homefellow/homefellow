//! Membership and device-local boundary. Secret replies can be withheld on
//! a replay. A replay never supplies fresh invitation or recovery material.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    aliases! { c;
        TextMap Dictionary [Text]
    }
    variants! { c;
        MembershipState ["not_set_up", "needs_invite", "recovering", "member", "removed"]
        MembershipRole ["grown_up", "child", "shared", "node"]
        CopyState ["gap", "waiting", "filled"]
        DeviceType ["phone", "tablet", "computer", "frame", "unknown"]
        WeekStart ["monday", "sunday"]
        ReminderReason ["starts_showing", "due"]
    }
    tagged! { c;
        PendingVisit [state] {
            "committed" => RecordedVisit, "refused" => RefusedVisit, "uncertain" => SubmittedVisit
        }
        SyncNotice [r#type] {
            "joined" => SyncJoining, "removed" => SyncMember, "recovery_changed" => SyncNumber,
            "this_device_removed" => SyncNumber, "membership_rejected" => SyncRejected,
            "bundle_rejected" => SyncRejectedBundle, "gap" => SyncGap, "missing" => SyncMissing,
            "key_unreadable" => SyncNumber, "list_mismatch" => NoFields, "different_bundle" => SyncConflict,
            "recovery_refused" => SyncWhy, "refused_as_not_a_member" => NoFields,
            "entry_ignored" => SyncIgnored, "entry_held" => SyncEntry, "own_entry_displaced" => SyncEntry,
            "too_far_behind" => SyncBehind, "copy_loaded" => SyncLoaded, "short_collect" => SyncShort,
            "copy_too_large" => SyncLimit, "recovery_words_changed" => NoFields, "backup_wanted" => NoFields,
            "wake_refused" => NoFields, "copy_refused" => SyncCopyRefused, "carried_on" => SyncCarriedOn,
            "bad_held_claim" => SyncClaim, "queue_refused" => SyncQueue, "copy_answered" => SyncAnswer,
            "other" => SyncOther
        }
        SyncStop [reason] {
            "offline" => NoFields, "no_answer" => NoFields, "wait_until" => WaitUntil, "removed" => NoFields,
            "not_a_member" => NoFields, "gap" => NoFields, "more_to_do" => NoFields,
            "recovery_refused" => NoFields, "stale_requests" => NoFields, "waiting_for_copy" => NoFields,
            "upgrade_required" => NoFields, "maintenance" => MaintenanceWait,
            "household_gone" => NoFields, "unreadable_response" => NoFields, "other" => SyncOther
        }
    }
    define! { c;
        // A refused draft is evidence of the exact submission, including an
        // unsupported unit. Only accepted drafts have the closed distance unit.
        SubmittedService {
            work: [Text], on: PartialDate Optional, odometer: Uint Optional, unit: Text Optional,
            note: Text Optional, complete: [ServiceReminder]
        }
        VisitIdentity { entity: RowId, access_revision: Revision, delivery: DeliveryId }
        SubmittedVisit: VisitIdentity { service: SubmittedService }
        RefusedVisit: SubmittedVisit { reason: Nonempty }
        RecordedVisit: VisitIdentity { service: ServiceDraft, receipt: SavedVisit }
        SavedVisit { id: RowId, entry: EntryId }
        RecoveryChange { removed: Flag, device: RowId, name: Text Nullable }
        MissingReceipt { device: RowId, since: Moment }
        DeviceStatus {
            state: MembershipState, role: MembershipRole, access_revision: Revision Nullable,
            household: RowId Nullable, device: RowId, person: RowId Nullable, adult: Flag Nullable,
            belongs: Flag, family_screen: Flag, person_needed: Flag, recovering: Flag, process: Natural,
            has_recovery_code: Flag, recovery_waiting: Flag, recovery_key_follows: Flag Nullable,
            recovery_words_changed: Flag, recovery_words_change: RecoveryChange Nullable,
            recovery_key_pending: Flag, waiting_for_copy: Flag, copy_state: CopyState,
            waiting_since: Moment Nullable, gap_before: Moment Nullable, copies_refused: Natural,
            files_owed: Natural, copy_too_large: Flag, backup_wanted: Flag, holding_back: [MissingReceipt],
            wake_address: Text Nullable, wake_held: Text Nullable, list_version: Natural Nullable,
            key_number: Uint Nullable, keys_held: [Uint], unsent: Natural, held: Natural, mailbox: Text Nullable,
            offline: Flag, clock_offset_seconds: Integer, rules_version: Natural
        }
        SyncNumber { number: Natural }
        SyncMember: SyncNumber { device: RowId }
        SyncJoining: SyncMember { adult: Flag }
        SyncRejected: SyncNumber { why: Text }
        SyncRejectedBundle: SyncMember { why: Text }
        SyncGap { expected: Natural, got: Natural }
        SyncMissing { device: RowId, in_order: Natural, highest: Natural }
        SyncConflict { first: Natural, last: Natural }
        SyncWhy { why: Text }
        SyncEntry { entry: EntryId }
        SyncIgnored: SyncEntry { device: RowId }
        SyncBehind { held_after: Natural }
        SyncLoaded { position: Natural, made_by: RowId }
        SyncShort { position: Natural, last: Natural }
        SyncLimit { limit: Natural }
        SyncCopyRefused: SyncWhy { count: Natural }
        SyncCarriedOn: SyncBehind { missing: Natural }
        SyncClaim: SyncBehind { last: Natural }
        SyncQueue { request: Nonempty, error: MailboxFailure }
        SyncAnswer { device: RowId }
        SyncOther { what: Text }
        WaitUntil { until: Moment }
        MaintenanceWait { retry_after_secs: Natural Nullable }
        MailboxFailure {
            error: Nonempty, message: Text Optional, mailbox_time: Moment Optional, current: Natural Optional,
            limit: Natural Optional, last_stored: Natural Optional, retry_after: Moment Optional,
            held_after: Natural Optional, last: Natural Optional, path: Text Optional, min_version: Text Optional,
            retry_after_secs: Natural Optional
        }
        Failure { ok: No, error: Nonempty, message: Text, detail: Diagnostic Maybe }
        SetupStop {
            reason: Nonempty Optional, until: Moment Optional, retry_after_secs: Natural Maybe, what: Text Optional,
            ok: No Optional, error: Nonempty Optional, message: Text Optional, detail: Diagnostic Maybe
        }
        AfterStart: DeviceStatus { sync_stopped: SetupStop Nullable }
        AfterJoin: DeviceStatus { sync_stopped: SetupStop Maybe, events: [SyncNotice] Optional }
        AfterCopy: DeviceStatus { sync_stopped: SyncStop Nullable, events: [SyncNotice] }
        AfterAbandon: DeviceStatus { abandoned_household: RowId, still_listed: RowId }
        AfterRemoval: DeviceStatus { removed: RowId, events: [SyncNotice] }
        AfterWake: DeviceStatus { events: [SyncNotice] }
        AfterBackup: DeviceStatus { position: Natural, added: Natural }
        Admission {
            person: RowId Maybe, name: Text Maybe, device_name: Text Maybe, device_type: DeviceType Maybe,
            person_later: Flag Default
        }
        JoinInput: Admission { invite: Nonempty, shared: Flag Default }
        RecoveryInput: Admission {
            mailbox: Nonempty, words: Text Maybe, household: RowId Optional, adults_device: Flag Optional
        }
        JoinNearInput: Admission { invite_sealed: Nonempty, path: Nonempty, shared: Flag Default }
        NearFile { file: RowId, path: Nonempty, length: Natural, sha256: Digest }
        KeptHousehold {
            household: RowId, name: Text Nullable, mailbox: Text Nullable, set_at: Moment Nullable,
            set_by: Text Nullable
        }
        NamedPerson { entity: RowId, name: Text, colour: Text Nullable }
        RecoveryMaker {
            device: RowId, device_name: Text Nullable, by: NamedPerson Nullable, at: Moment, on: Day Nullable
        }
        ReminderItem {
            id: Nonempty, todo: RowId, revision: Revision, repeats: Flag, title: Text, why: ReminderReason,
            due: Day, at: Wall, time_zone: Nonempty
        }
        NativePlan { version: Revision, schedule: [ReminderItem], cancel: [Nonempty] }
    }
    operations! { c, "ffi/commands";
        status [Device Inspect ReadAgain] {} => DeviceStatus [];
        start [Setup Start CheckStatus] {
            mailbox: Nonempty, household: Text, name: Text, device_name: Text Maybe, device_type: DeviceType Maybe,
            time_zone: Nonempty Maybe, week_starts: WeekStart Maybe, setup_children: Flag Optional
        } => AfterStart [status, devices, household];
        invite [Adult Admit OneTime] {adult: Flag, copy: Flag Default} =>
            {household: RowId, copy_left: Flag, invite: Nonempty Optional, secret_withheld: Yes Optional} [devices];
        join [Setup Join CheckStatus] JoinInput => AfterJoin [status, devices, household];
        recover [Setup Recover CheckStatus] RecoveryInput => AfterJoin [status, devices, household];
        abandon_recovery [Setup Abandon CheckStatus] {} => AfterAbandon [status, devices];
        remove [Adult Revoke CheckStatus] {device: RowId} => AfterRemoval [status, devices, recovery_made];
        forget_household [Device Forget CheckStatus] {asked: Flag Default} => DeviceStatus [status, devices];
        set_device_type [Device Configure CheckStatus] {device_type: DeviceType} =>
            {device_type: DeviceType} [status, device_settings, devices];
        set_device_person [Member Assign CheckStatus] {
            name: Text Maybe, person: RowId Maybe, change: Flag Default, device_kind: Text Maybe
        } => {id: RowId, entry: EntryId Nullable, existing: Flag, status: DeviceStatus} [status, devices, notification_plan];
        set_recovery [Adult Rotate OneTime] {keep: Flag Default} =>
            {words: Nonempty Optional, secret_withheld: Yes Optional} [status, recovery_made, kept_households];
        recovery_words [Adult Inspect OneTime] {} => {words: Nonempty Nullable} [];
        recovery_shown [Adult Acknowledge CheckStatus] {} => {shown: Yes} [status, recovery_words];
        sync [Device Synchronize RetrySync] {include_hash: Flag Default} => {
            offline: Flag, sent: [EntryId], received: [EntryId], events: [SyncNotice],
            stopped: SyncStop Nullable, hash: Digest Optional
        } [status, devices, today, household, notification_plan];
        watch_auth [Device Authorize OneTime] {} => {url: Nonempty, headers: TextMap} [];
    }
    operations! { c, "ffi/copies";
        backup_info [Personal Inspect ReadAgain] BackupPath => {
            made_by: RowId, made_at: Moment, position: Natural, maker_belongs: Flag, this_household: Flag,
            current_key: Flag Legacy, recovery_signed: Flag
        } [];
        load_backup [Personal Restore CheckStatus] {path: Nonempty, words: Text Maybe} =>
            AfterBackup [status, household, devices, notification_plan];
        recovery_change_seen [Personal Acknowledge CheckStatus] {} => {seen: Yes} [status];
        recovery_made [Personal Inspect ReadAgain] {} => {made: RecoveryMaker Nullable} [];
        kept_households [Setup Inspect ReadAgain] {} => {households: [KeptHousehold]} [];
        set_key_sync [Personal Configure CheckStatus] {on: Flag} => {on: Flag} [status, kept_households];
        set_wake [Device Configure CheckStatus] {address: Text Replace} => AfterWake [status];
        carry_on_without_copy [Member AcceptGap CheckStatus] {} => AfterCopy [status, household, today];
        near_hello [Setup Introduce Transient] {name: Text, secret: Nonempty} =>
            {hello: Nonempty, device: RowId} [];
        near_check [Adult Review Transient] {hello: Nonempty, secret: Nonempty} => {
            device: RowId, name: Text, belongs: Flag, confirmation: Text, nonce: Nonempty
        } [];
        near_confirmation [Setup Verify Transient] {hello: Nonempty, secret: Nonempty, nonce: Nonempty} =>
            {confirmation: Text} [];
        near_joined [Member Synchronize RetrySync] {device: RowId} => {joined: Flag} [status, devices];
        near_am_i_in [Device Inspect ReadAgain] {} => {joined: Flag} [];
        admit_near [Adult Admit CheckStatus] {hello: Nonempty, secret: Nonempty, adult: Flag, path: Nonempty} => {
            path: Nonempty, length: Positive, sha256: Digest, position: Natural, records: Natural,
            invite_sealed: Nonempty Nullable
        } [status, devices];
        join_near [Setup Join CheckStatus] JoinNearInput => AfterCopy [status, devices, household, files_owed];
        load_near [Device Restore CheckStatus] BackupPath => AfterCopy [status, household, files_owed];
        cancel_near [Device Cancel CheckStatus] {} => {cancelled: Yes} [status];
        files_owed [Device Inspect ReadAgain] {} => {files: [RowId]} [];
        missing_files [Device Inspect ReadAgain] {} => {files: [RowId]} [];
        near_files [Member Prepare Resume] {files: [RowId], dir: Nonempty} =>
            {files: [NearFile], not_held: [RowId]} [];
        take_near_file [Device Receive Resume] BackupPath =>
            {file: RowId, files_owed: Natural} [status, files_owed, file_path];
        near_files_not_held [Device Acknowledge CheckStatus] {files: [RowId]} =>
            {files_owed: Natural} [status, files_owed];
        copy_hash [Device Verify ReadAgain] BackupPath => {length: Natural, sha256: Digest} [];
        copy_limits [Device Inspect ReadAgain] {} => {copy_bytes: Natural, file_bytes: Natural} [];
        copy_read [Device Read Resume] {path: Nonempty, offset: Natural, max: Positive Default} =>
            {bytes: Text, next: Natural, size: Natural, done: Flag} [];
        copy_write [Device Write Resume] {path: Nonempty, offset: Natural, bytes: Text} =>
            {size: Natural} [];
    }
    operations! { c, "commands/today";
        notification_plan [Personal Plan FreshPlan] {
            now: Wall, hour: Hour, minute: Minute, versioned: Flag Legacy
        } => {plan: NativePlan} [];
        notifications_scheduled [Personal Acknowledge FreshPlan] {
            ids: [Nonempty], plan_version: Revision Legacy
        } => {recorded: Natural} [notification_plan];
    }
}
