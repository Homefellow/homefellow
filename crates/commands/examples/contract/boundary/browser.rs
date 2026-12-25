//! Browser device lifecycle. Requests are the typed client forms before
//! the local adapter stages any selected file. Identifiers and approval
//! still come from the Rust session, including when several copies share a tab.
use super::{json, Contracts, Value};

pub(super) fn declare(c: &mut Contracts) {
    variants! { c;
        WebState ["member", "removed", "needs_invite", "not_set_up"]
        JoiningBy ["mailbox", "nearby"]
        FileDirection ["send", "fetch"]
    }
    define! { c;
        WebStatus {
            state: WebState, role: MembershipRole, device: RowId, person: RowId Nullable, person_needed: Flag,
            access_revision: Revision Nullable, can_browse: Flag, unsent: Natural, files_owed: Natural,
            waiting: Flag, copy_state: CopyState, waiting_since: Moment Nullable, copy_too_large: Flag,
            copies_refused: Natural, gap_before: Moment Nullable, backup_loaded: Flag Optional,
            copy_loaded: Flag Optional, settings_saved: Flag Optional, files_received: Natural Optional,
            via: JoiningBy Optional
        }
        WebDevice { name: Text, tablet: Flag Optional, computer: Flag Optional }
        WebStart: WebDevice { label: Text, household: Text, zone: Text, week: Text, setup_children: Flag Optional }
        WebMember: WebDevice {
            person: RowId Optional, person_later: Flag Optional, shared: Flag Optional,
            adult: Flag Optional, own: Flag Optional
        }
        WebPair: WebMember { hub: Flag Optional, without_copy: Flag Optional }
        WebRecover: WebMember { backup: BackupBytes Optional }
        PersonChoice { person: RowId Optional, name: Text Optional, change: Flag Optional, device_kind: Text Optional }
        PersonChosen: Done { status: WebStatus, existing: Flag }
        WebRemove { device: RowId }
        WebSync { after_edit: Flag Optional }
        WebReminderTime { now: Wall, hour: Hour, minute: Minute }
        ReminderPreview { schedule: [ReminderItem], cancel: [Nonempty] }
        WebReminderPreview { plan: ReminderPreview }
        DeviceProblem {
            index: Natural, failure: Failure Optional, stop: SyncStop Optional,
            files: FileDirection Optional, waiting: Natural Optional, problem: Text Maybe
        }
        WebSyncReport { events: [SyncNotice], stopped: [DeviceProblem] }
        IdentityRef { id: RowId }
        ScannedInvite: IdentityRef { adult: Flag, expires: Natural }
        WebInvite: ScannedInvite { matrix: Matrix }
        WebAdmission: WebDevice { id: RowId }
        WebNearby: IdentityRef { code: Nonempty, matrix: Matrix }
        ScanRequest: IdentityRef { matrix: Matrix Optional, code: Nonempty Optional }
        WebMatch: IdentityRef { name: Text, sender: Nonempty, receiver: Nonempty }
        WebConfirmation: IdentityRef { confirmation: Nonempty, matches: Flag }
        WebConfirmMember: WebMember { id: RowId, confirmation: Nonempty, matches: Flag }

        WebBackup {
            position: Natural Optional, ready: Flag Maybe, at: Moment, current: Flag, maker_belongs: Flag,
            signed: Flag, size: Natural
        }
        WebBackupFile { backup: BackupBytes }
        WebRestored { added: Natural }
        WebCodeReason { removed: Flag, name: Text Nullable }
        WebCodeMade { at: Moment, by: Text Nullable, person: Text Nullable }
        WebRecovery {
            has_code: Flag, backup_wanted: Flag Optional, version: Natural Nullable, kept: Flag, pending: Flag,
            waiting: Flag, changed: Flag, cause: WebCodeReason Nullable, made: WebCodeMade Nullable,
            backup: WebBackup Nullable, daily: WebBackup Nullable
        }
    }
    c.alternatives("PersonChoice", &["person", "name"], false);
    c.alternatives("ScanRequest", &["code", "matrix"], false);
    c.browser("start", "WebStart", "WebStatus");
    c.browser("status", "NoFields", "WebStatus");
    c.browser("set_device_person", "PersonChoice", "PersonChosen");
    c.browser("carry_on_without_copy", "NoFields", "WebStatus");
    c.browser("remove", "WebRemove", "WebStatus");
    c.browser("sync", "WebSync", "WebSyncReport");
    c.browser("notification_plan", "WebReminderTime", "WebReminderPreview");

    operations! { c, "web/lib";
        open [Device Open CheckStatus] {count: Positive} => {} [status];
        pair [Adult Admit CheckStatus] WebPair => WebStatus [status, devices, household, home_lists];
        recover_demo [Setup Recover CheckStatus] WebRecover => WebStatus [status, devices, recovery_info];
        sync_local [Device Sync RetrySync] {} => {events: [SyncNotice], stop: SyncStop Nullable}
            [status, devices, household, home_lists, recovery_info];
    }
    operations! { c, "web/session";
        removed_index [Personal Read ReadAgain] {} => {lists: PersonalLists} [];
        removed_page [Personal Read ReadAgain] EntityPageRequest => {page: PersonalPage} [];
        forget_removed [Device Forget CheckStatus] {confirmed: Yes} => WebStatus [status, devices];
    }
    operations! { c, "web/invitations";
        issue_invite_demo [Adult Invite OneTime] {adult: Flag} => WebInvite [];
        inspect_invite_demo [Setup Read ReadAgain] IdentityRef => ScannedInvite [];
        scan_invite_demo [Setup Read ReadAgain] {matrix: Matrix} => ScannedInvite [];
        accept_invite_demo [Setup Join CheckStatus] WebAdmission => WebStatus [status, devices, household];
    }
    operations! { c, "web/nearby";
        near_start_demo [Adult Prepare Transient] {name: Text} => WebNearby [];
        near_refill_start_demo [Adult Prepare Transient] {device: RowId, name: Text} => WebNearby [];
        near_scan_demo [Setup Read Transient] ScanRequest => WebMatch [];
        near_confirm_demo [Adult Admit CheckStatus] WebConfirmMember => WebStatus [status, devices, household];
        near_refill_confirm_demo [Adult Restore CheckStatus] WebConfirmation => WebStatus [status, devices];
        near_cancel_demo [Device Cancel Transient] IdentityRef => {} [];
    }
    operations! { c, "web/recovery";
        recovery_info [Personal Read ReadAgain] {} => WebRecovery [];
        new_recovery_demo [Adult Recover OneTime] {} => {made: Flag} [status, recovery_info];
        recovery_shown_demo [Adult Acknowledge CheckStatus] {} => {kept: Flag} [recovery_info];
        recovery_change_seen_demo [Personal Acknowledge CheckStatus] {} => {changed: Flag} [recovery_info];
        preview_backup_demo [Personal Inspect ReadAgain] WebBackupFile => WebBackup [];
        load_demo [Personal Restore CheckStatus] {} => WebRestored [status, household, home_lists, recovery_info];
        load_daily_demo [Personal Restore CheckStatus] {} => WebRestored [status, household, home_lists, recovery_info];
        load_file_demo [Personal Restore CheckStatus] WebBackupFile => WebRestored [status, household, home_lists, recovery_info];
    }
}
