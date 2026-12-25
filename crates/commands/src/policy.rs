//! What a command can do is independent of its execution queue. These are
//! upper bounds. Screen target checks and Store permissions remain mandatory.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppGate {
    Global,
    Lists,
    Chores,
    Contacts,
    Photos,
    Lookup,
    Privacy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    Projection,
    Runtime,
    Local,
    File,
    Network,
    Household,
    Membership,
    // Ask can save a local transcript, tools and a reviewed or permitted change.
    Turn,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    Personal,
    // Evaluate the per-device, per-target checks in family_screen.rs.
    Screen,
    // Native screen may expose an extra filtered projection.
    Tablet,
    // Essential native device services on a screen.
    Device,
    // Device services available only to the file key test driver.
    TestDevice,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    pub app: AppGate,
    pub effect: Effect,
    pub access: Access,
}

macro_rules! browser_operations {
    ($($name:ident: [$app:ident $effect:ident $access:ident];)*) => {
        pub const BROWSER_ONLY: &[&str] = &[$(stringify!($name),)*];

        pub fn browser_only(name: &str) -> Option<Policy> {
            match name {
                $(stringify!($name) => Some(Policy {
                    app: AppGate::$app, effect: Effect::$effect, access: Access::$access
                }),)*
                _ => None,
            }
        }
    }
}

// WASI has its own device admission, local mailbox and sample file adapters.
// This list never adds a native route. The browser validates input and output
// in ui/contracts. The actual role checks run in the session and each adapter.
browser_operations! {
    open: [Global Local Device];
    sync_local: [Global Membership Device];
    pair: [Global Membership Personal];
    issue_invite_demo: [Global Membership Personal];
    inspect_invite_demo: [Global Projection Personal];
    scan_invite_demo: [Global Projection Personal];
    accept_invite_demo: [Global Membership Personal];
    near_start_demo: [Global Runtime Personal];
    near_scan_demo: [Global Runtime Personal];
    near_confirm_demo: [Global Membership Personal];
    near_cancel_demo: [Global Runtime Personal];
    near_refill_start_demo: [Global Runtime Personal];
    near_refill_confirm_demo: [Global Membership Personal];
    recover_demo: [Global Membership Personal];
    removed_index: [Global Projection Personal];
    removed_page: [Global Projection Personal];
    forget_removed: [Global Membership Device];
    recovery_info: [Global Projection Personal];
    backup_demo: [Global File Personal];
    backup_daily_demo: [Global File Personal];
    export_backup_demo: [Global File Personal];
    preview_backup_demo: [Global Projection Personal];
    load_demo: [Global Membership Personal];
    load_daily_demo: [Global Membership Personal];
    load_file_demo: [Global Membership Personal];
    new_recovery_demo: [Global Membership Personal];
    recovery_shown_demo: [Global Local Personal];
    recovery_change_seen_demo: [Global Local Personal];
    ask_policy: [Global Projection Personal];
    ask_set_policy: [Global Local Personal];
    ask_describe: [Global Projection Personal];
    ask_begin: [Global Turn Personal];
    ask_tool: [Global Turn Personal];
    ask_answer: [Global Turn Personal];
    hub_ask_demo: [Global Projection Personal];
    hub_library_demo: [Photos Projection Personal];
    hub_asset_demo: [Photos Projection Personal];
    hub_frame_demo: [Photos Projection Screen];
    example_event: [Global Projection Personal];
    save_example_event: [Global Household Personal];
    apply_edits: [Global Household Personal];
}
