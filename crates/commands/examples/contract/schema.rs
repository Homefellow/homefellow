//! The typed operation macro owns scheduling, access, retry, input readers
//! and output models. Supplement it here with wire presence and identities.
use homefellow_commands::{
    browser_only, error::Code, native_policy, BROWSER_ONLY, COMMAND_META, SIGNATURES,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[path = "boundary/mod.rs"]
mod boundary;

#[derive(Debug)]
enum Presence {
    Required, // present, not null
    Nullable, // present, null or value
    Optional, // absent or value
    Maybe,    // absent, null or value
    Replace,  // absent or null clears the prior value
    Default,  // omitted selects the documented V1 default
    Legacy,   // omitted for a supported older client
}

macro_rules! records {
    ($($name:ident { $($field:ident : $mode:ident $kind:ident $([$many:ident])?,)* })*) => {
        #[derive(Clone, Copy, Debug)]
        enum Kind {
            Text, Flag, RowId, EntryId, Revision, Natural, PartialDate, Day, Length, DistanceUnit, PendingVisit,
            $($name,)*
        }
        fn records() -> BTreeMap<&'static str, Value> {
            BTreeMap::from([
                $((stringify!($name), json!({
                    $(stringify!($field): {
                        "type": format!("{:?}", Kind::$kind),
                        "presence": format!("{:?}", Presence::$mode),
                        "list": records!(@list $($many)?),
                    },)*
                })),)*
            ])
        }
    };
    (@list) => { false };
    (@list many) => { true };
}

records! {
    BackupPath {
        path: Required Text,
    }
    NoFields {}
    ServiceReminder {
        id: Required RowId,
        title: Required Text,
        every: Required Length,
        due: Maybe Day,
        earliest: Maybe Day,
    }
    ServiceDraft {
        id: Optional RowId,
        work: Required Text [many],
        on: Replace PartialDate,
        odometer: Replace Natural,
        unit: Replace DistanceUnit,
        note: Replace Text,
        complete: Default ServiceReminder [many],
    }
    SaveService {
        entity: Required RowId,
        service: Required ServiceDraft,
        revision: Legacy Revision,
        track_delivery: Optional Flag,
    }
    RemoveService {
        service: Required RowId,
        revision: Legacy Revision,
    }
    ReviewService {
        entity: Required RowId,
    }
    AcknowledgeService {
        entity: Required RowId,
        delivery: Required Text,
    }
    ServiceDelivery {
        pending: Nullable PendingVisit,
    }
    ServiceAcknowledged {
        acknowledged: Required Flag,
    }
    ServiceReceipt {
        id: Required RowId,
        entry: Nullable EntryId,
        repeated: Optional Flag,
        edit_revision: Optional Revision,
    }
}

fn wire_records() -> BTreeMap<&'static str, Value> {
    use homefellow_commands::backup::{BackupReceipt, PreparedBackup};
    let mut types = records();
    let mut coverage = json!({});
    for &(key, rust, rule) in homefellow_core::BackupCoverage::FIELDS {
        let kind = match rust.replace(' ', "").as_str() {
            "bool" => "Flag",
            "u64" => "Natural",
            "u32" => "Uint",
            "Vec<[u64;2]>" => "Gap",
            _ => panic!("Unknown coverage type {rust}"),
        };
        coverage[key] =
            json!({"type":kind, "list": kind == "Gap", "presence":"Required", "automatic":rule});
    }
    types.insert("BackupCoverage", coverage);
    for (name, fields) in [
        ("BackupReceipt", BackupReceipt::FIELDS),
        ("PreparedBackup", PreparedBackup::FIELDS),
    ] {
        let mut record = json!({});
        for &(key, presence, kind) in fields {
            record[key] = json!({"type":kind, "list":false, "presence":presence});
        }
        types.insert(name, record);
    }
    // The browser adapter attaches the selected encrypted file in memory.
    let mut exported = types["PreparedBackup"].clone();
    exported["backup"] = json!({"type":"BackupBytes", "list":false, "presence":"Required"});
    types.insert("ExportedBackup", exported);
    types
}

fn backup(name: &str) -> Option<Value> {
    let (request, success, role, intent, refresh) = match name {
        "write_backup" => (
            Kind::BackupPath,
            "BackupReceipt",
            "Personal",
            "Seal",
            &["status"][..],
        ),
        "backup_demo" | "backup_daily_demo" => (
            Kind::NoFields,
            "PreparedBackup",
            "PersonalAdult",
            "Keep",
            &["recovery_info"][..],
        ),
        "export_backup_demo" => (
            Kind::NoFields,
            "ExportedBackup",
            "PersonalAdult",
            "Download",
            &["recovery_info"][..],
        ),
        _ => return None,
    };
    let expected = [
        Code::NoRecoveryCode,
        Code::Keys,
        Code::BadArgument,
        Code::NotOnAScreen,
        Code::Storage,
        Code::RecordChanged,
    ]
    .map(Code::as_str);
    Some(json!({
        "owner": if name == "write_backup" {"ffi/copies"} else {"web/recovery"},
        "request": format!("{request:?}"), "success": success, "role": role, "intent": intent, "invalidate": refresh,
        "condition": "DeviceAccess", "retry": "NewCandidate", "cancellation":"VerifyDestination",
        "refusal":"Failure", "expected": expected,
    }))
}

fn contract(name: &str) -> Option<Value> {
    let (request, reply, role, intent, refresh) = match name {
        "save_service" => (
            Kind::SaveService,
            Kind::ServiceReceipt,
            "PersonalAdultForCompletion",
            "AddOrReplace",
            &["entity_page", "due", "notification_plan", "history"][..],
        ),
        "remove_service" => (
            Kind::RemoveService,
            Kind::ServiceReceipt,
            "Personal",
            "Remove",
            &["entity_page", "history"][..],
        ),
        "service_delivery" => (
            Kind::ReviewService,
            Kind::ServiceDelivery,
            "Personal",
            "Inspect",
            &[][..],
        ),
        "acknowledge_service" => (
            Kind::AcknowledgeService,
            Kind::ServiceAcknowledged,
            "Personal",
            "Acknowledge",
            &["service_delivery"][..],
        ),
        _ => return backup(name),
    };
    let expected = [
        Code::BadArgument,
        Code::ChildsDevice,
        Code::NotOnAScreen,
        Code::RecordChanged,
        Code::IdReused,
        Code::OutOfRange,
        Code::Storage,
    ]
    .map(Code::as_str);
    let (retry, cancellation) = match name {
        "service_delivery" => ("ReadAgain", "Drop"),
        "acknowledge_service" => ("CheckCurrentDelivery", "Reconcile"),
        _ => ("ActorAndPayload", "Reconcile"),
    };
    Some(json!({
        "owner": "commands/home",
        "request": format!("{request:?}"), "success": format!("{reply:?}"),
        "role": role, "intent": intent, "invalidate": refresh,
        "condition": "DeviceAccess", "retry": retry,
        "cancellation": cancellation, "refusal": "Failure",
        "expected": expected,
    }))
}

fn inputs() -> String {
    let mut sha = Sha256::new();
    for bytes in [
        include_bytes!("../../src/catalog.rs").as_slice(),
        include_bytes!("../../src/policy.rs"),
        include_bytes!("../../src/error.rs"),
        include_bytes!("schema.rs"),
        include_bytes!("../../src/backup.rs"),
        include_bytes!("../../../core/src/device/copies/backup/coverage.rs"),
        include_bytes!("boundary/mod.rs"),
        include_bytes!("boundary/identity.rs"),
        include_bytes!("boundary/ask.rs"),
        include_bytes!("boundary/edits.rs"),
        include_bytes!("boundary/family.rs"),
        include_bytes!("boundary/collections.rs"),
        include_bytes!("boundary/calendar.rs"),
        include_bytes!("boundary/views.rs"),
        include_bytes!("boundary/auxiliary.rs"),
        include_bytes!("boundary/browser.rs"),
        include_bytes!("boundary/web_actions.rs"),
    ] {
        sha.update(bytes);
        sha.update([0]);
    }
    format!("{:x}", sha.finalize())
}

// A newly discovered client of a dormant command requires a scope
// decision here. Compare this with the independently crawled client index.
fn scope(name: &str, route: &str) -> &'static str {
    match name {
        "make_needing" | "set_clock_offset" | "set_offline" | "set_rules_version"
        | "try_open_bundle" => "file-keys",
        "add_file" | "add_person" | "change_event" | "ping" | "remove_event"
        | "remove_event_for" | "set_event_for" | "set_note" | "set_title" | "snapshot"
        | "todos" => "legacy-cli",
        _ if route == "Browser" => "browser",
        _ => "shipping",
    }
}

fn operations(typed: &mut boundary::Contracts) -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    for (name, route) in COMMAND_META
        .iter()
        .map(|(n, k)| (*n, format!("{k:?}")))
        .chain(BROWSER_ONLY.iter().map(|n| (*n, "Browser".to_owned())))
    {
        let p = native_policy(name).or_else(|| browser_only(name)).unwrap();
        let mut op = json!({
            "app": format!("{:?}",p.app), "access": format!("{:?}",p.access),
            "effect":format!("{:?}",p.effect), "route": route, "scope": scope(name, &route),
        });
        if let Some(sig) = SIGNATURES.iter().find(|s| s.name == name) {
            let fields: BTreeMap<_, _> = sig
                .fields
                .iter()
                .map(|(k, t, r)| (k.trim_start_matches("r#"), json!([t.replace(' ', ""), r])))
                .collect();
            // Object keys are sorted for reproducible diffs. Native call sites
            // also need the argument order supplied by the compiled macro.
            let order: Vec<_> = sig
                .fields
                .iter()
                .map(|(key, _, _)| key.trim_start_matches("r#"))
                .collect();
            op["signature"] = json!({
                "fields": fields, "order": order, "input": sig.input,
                "reply": sig.reply, "delivery": sig.delivery
            });
        }
        if let Some(adapter) = typed.browser.remove(name) {
            assert_ne!(route, "Browser", "browser-only operation has one shape");
            op["browser"] = adapter;
        }
        if let Some(details) = contract(name) {
            assert!(!typed.commands.contains_key(name));
            op["boundary"] = details;
        } else if let Some(details) = typed.commands.remove(name) {
            op["boundary"] = details;
        }
        assert!(
            result.insert(name.to_owned(), op).is_none(),
            "duplicate contract {name}"
        );
    }
    result
}

pub fn render() -> String {
    use std::fmt::Write;
    let mut out = format!("{{\n  \"version\": 1,\n  \"inputs\": \"{}\",\n", inputs());
    let native: Vec<_> = COMMAND_META.iter().map(|(name, _)| name).collect();
    writeln!(out, "  \"native_order\": {},", json!(native)).unwrap();
    let errors = Code::ALL.iter().map(|c| c.as_str()).collect::<Vec<_>>();
    writeln!(out, "  \"refusals\": {},", json!(errors)).unwrap();
    let mut typed = boundary::contracts();
    for (name, shape) in wire_records() {
        assert!(
            typed.types.insert(name.into(), shape).is_none(),
            "duplicate {name}"
        );
    }
    let all = operations(&mut typed);
    assert!(typed.browser.is_empty(), "unknown browser overrides");
    assert!(
        typed.commands.is_empty(),
        "undeclared operations {:?}",
        typed.commands.keys()
    );
    for (name, data) in [
        ("variants", typed.variants),
        ("choices", typed.choices),
        ("alternatives", typed.alternatives),
        ("bases", typed.bases),
        ("aliases", typed.aliases),
        ("records", typed.types),
        ("operations", all),
    ] {
        writeln!(out, "  \"{name}\": {{").unwrap();
        for (i, (key, value)) in data.iter().enumerate() {
            let comma = if i + 1 == data.len() { "" } else { "," };
            writeln!(out, "    \"{key}\": {value}{comma}").unwrap();
        }
        out.push_str(if name != "operations" {
            "  },\n"
        } else {
            "  }\n"
        });
    }
    out.push_str("}\n");
    out
}
