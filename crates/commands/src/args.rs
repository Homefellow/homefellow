//! Reading a command's fields, each checked and bounded, and writing the core's answers as JSON.

use homefellow_core::{Done, Event, Stop};
use homefellow_protocol::{DeviceId, EntryId, FullDate, Moment, RowId, Value};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Map, Value as Json};

use crate::error::Failure;

/// The longest text field taken: a title, a note, a name, an invite, the recovery words.
pub const MAX_TEXT: usize = 4096;
/// The most entities an event is for, given at once (the core's own bound).
pub const MAX_FOR: usize = 50;
/// The longest mailbox address taken.
const MAX_URL: usize = 256;

/// A command's fields.
pub struct Args<'a>(pub &'a Map<String, Json>);

impl Args<'_> {
    /// A text field that must be there and not blank.
    pub fn text(&self, name: &str) -> Result<String, Failure> {
        self.opt_text(name)?
            .ok_or_else(|| Failure::arg(format!("missing text field {name:?}")))
    }

    /// A text field that may be absent; if there, it must not be blank.
    pub fn opt_text(&self, name: &str) -> Result<Option<String>, Failure> {
        match self.0.get(name) {
            None | Some(Json::Null) => Ok(None),
            Some(Json::String(s)) if s.trim().is_empty() => {
                Err(Failure::arg(format!("{name:?} is blank")))
            }
            Some(Json::String(s)) if s.len() > MAX_TEXT => Err(Failure::arg(format!(
                "{name:?} is longer than {MAX_TEXT} bytes"
            ))),
            Some(Json::String(s)) => Ok(Some(s.clone())),
            Some(_) => Err(Failure::arg(format!("{name:?} must be text"))),
        }
    }

    /// A yes or no, with a default when absent.
    pub fn flag(&self, name: &str, default: bool) -> Result<bool, Failure> {
        match self.0.get(name) {
            None | Some(Json::Null) => Ok(default),
            Some(Json::Bool(b)) => Ok(*b),
            Some(_) => Err(Failure::arg(format!("{name:?} must be true or false"))),
        }
    }

    pub(crate) fn default_off(&self, name: &str) -> Result<bool, Failure> {
        self.flag(name, false)
    }

    /// A yes or no that must be given: no default.
    pub fn required_flag(&self, name: &str) -> Result<bool, Failure> {
        match self.0.get(name) {
            Some(Json::Bool(b)) => Ok(*b),
            None | Some(Json::Null) => Err(Failure::arg(format!(
                "missing true-or-false field {name:?}"
            ))),
            Some(_) => Err(Failure::arg(format!("{name:?} must be true or false"))),
        }
    }

    /// Only an absent roster belongs to an older client. An explicit null
    /// must not silently change which apps a new household starts with.
    pub fn household_setup<'s>(
        &self,
        time_zone: &'s str,
        week_starts: &'s str,
    ) -> Result<homefellow_core::HouseholdSetup<'s>, Failure> {
        Ok(homefellow_core::HouseholdSetup {
            time_zone,
            week_starts,
            has_children: self
                .raw("setup_children")
                .map(|_| self.required_flag("setup_children"))
                .transpose()?,
        })
    }

    /// A whole number within `min..=max`.
    pub fn int(&self, name: &str, min: i64, max: i64) -> Result<i64, Failure> {
        let n = self
            .0
            .get(name)
            .and_then(Json::as_i64)
            .ok_or_else(|| Failure::arg(format!("missing whole-number field {name:?}")))?;
        if n < min || n > max {
            return Err(Failure::arg(format!(
                "{name:?} must be from {min} to {max}"
            )));
        }
        Ok(n)
    }

    /// A row id.
    pub fn row(&self, name: &str) -> Result<RowId, Failure> {
        RowId::parse(&self.text(name)?)
            .map_err(|_| Failure::arg(format!("{name:?} isn't a row id")))
    }

    /// A row id that may be absent.
    pub fn opt_row(&self, name: &str) -> Result<Option<RowId>, Failure> {
        self.opt_text(name)?
            .map(|s| RowId::parse(&s).map_err(|_| Failure::arg(format!("{name:?} isn't a row id"))))
            .transpose()
    }

    /// A pre-review V1 client omits this field. A present field must identify a tick.
    pub(crate) fn reviewed_entry(&self, name: &str) -> Result<Option<EntryId>, Failure> {
        self.raw(name).map(|_| self.entry(name)).transpose()
    }

    /// An entry id.
    pub fn entry(&self, name: &str) -> Result<EntryId, Failure> {
        EntryId::parse(&self.text(name)?)
            .map_err(|_| Failure::arg(format!("{name:?} isn't an entry id")))
    }

    /// A device id.
    pub fn device(&self, name: &str) -> Result<DeviceId, Failure> {
        DeviceId::parse(&self.text(name)?)
            .map_err(|_| Failure::arg(format!("{name:?} isn't a device id")))
    }

    /// A mailbox address: `https://` and a host (the hosted mailbox), or `http://` and a host (a test mailbox on
    /// a private network).
    pub fn mailbox(&self) -> Result<String, Failure> {
        let url = self.text("mailbox")?;
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"));
        let ok = url.len() <= MAX_URL
            && rest.is_some_and(|r| {
                !r.is_empty() && !r.contains(|c: char| c.is_whitespace() || c.is_control())
            });
        if !ok {
            return Err(Failure::arg(
                "\"mailbox\" must be an https:// or http:// address",
            ));
        }
        Ok(url)
    }

    /// A field as it came, if there.
    pub fn raw(&self, name: &str) -> Option<&Json> {
        self.0.get(name)
    }

    /// A field read as one of the core's own types, from its JSON form (crates/core's README).
    pub fn json<T: DeserializeOwned>(&self, name: &str) -> Result<T, Failure> {
        self.opt_json(name)?
            .ok_or_else(|| Failure::arg(format!("missing field {name:?}")))
    }

    /// A field read as one of the core's own types, if there.
    pub fn opt_json<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, Failure> {
        match self.0.get(name) {
            None | Some(Json::Null) => Ok(None),
            Some(v) => T::deserialize(v)
                .map(Some)
                .map_err(|e| Failure::arg(format!("{name:?}: {e}"))),
        }
    }

    /// A field read as one of the core's typed changes or inputs, through the core's own reader: a field the
    /// type doesn't have is `unknown_field`, anything else that doesn't read `unreadable`.
    pub fn typed<T: DeserializeOwned>(&self, name: &str) -> Result<T, Failure> {
        match self.0.get(name) {
            None | Some(Json::Null) => Err(Failure::arg(format!("missing field {name:?}"))),
            Some(v) => Ok(homefellow_core::from_json(&v.to_string())?),
        }
    }

    /// V1 optional attachments allow both an absent key and explicit null.
    /// Use the same field and value refusal codes as required typed forms.
    pub(crate) fn optional_typed<T: DeserializeOwned>(
        &self,
        name: &str,
    ) -> Result<Option<T>, Failure> {
        match self.raw(name) {
            None | Some(Json::Null) => Ok(None),
            Some(_) => self.typed(name).map(Some),
        }
    }

    /// Older commands accept a missing comparison key. A present key must be text.
    pub(crate) fn revision(&self, name: &str) -> Result<Option<String>, Failure> {
        self.raw(name).map(|_| self.text(name)).transpose()
    }

    /// An omitted field is an ordinary task action. A damaged alarm must
    /// never fall through to an unconditional completion.
    pub(crate) fn reminder(
        &self,
        name: &str,
    ) -> Result<Option<homefellow_core::notify::Reminder>, Failure> {
        self.raw(name).map(|_| self.json(name)).transpose()
    }

    /// A typed record placed directly in the V1 envelope. Only native
    /// routing keys are removed. Unknown business fields still fail.
    pub(crate) fn payload<T: DeserializeOwned>(&self, _name: &str) -> Result<T, Failure> {
        let mut fields = self.0.clone();
        fields.remove("do");
        fields.remove("id");
        Ok(homefellow_core::from_json(
            &Json::Object(fields).to_string(),
        )?)
    }

    /// A whole date, `YYYY-MM-DD`, that reads back exactly as given.
    pub fn date(&self, name: &str) -> Result<FullDate, Failure> {
        self.opt_date(name)?
            .ok_or_else(|| Failure::arg(format!("missing date field {name:?}")))
    }

    /// A whole date that may be absent.
    pub fn opt_date(&self, name: &str) -> Result<Option<FullDate>, Failure> {
        let Some(s) = self.opt_text(name)? else {
            return Ok(None);
        };
        FullDate::parse(&s)
            .ok()
            .filter(|d| d.to_text() == s)
            .map(Some)
            .ok_or_else(|| Failure::arg(format!("{name:?} isn't a date, YYYY-MM-DD")))
    }

    /// An exact moment, UTC to the millisecond, that reads back exactly as given.
    pub fn moment(&self, name: &str) -> Result<Moment, Failure> {
        let s = self.text(name)?;
        Moment::parse(&s)
            .ok()
            .filter(|m| m.to_text() == s)
            .ok_or_else(|| {
                Failure::arg(format!("{name:?} isn't a moment, YYYY-MM-DDTHH:MM:SS.mmmZ"))
            })
    }

    /// A list of row ids, possibly empty, at most `max`.
    pub fn rows(&self, name: &str, max: usize) -> Result<Vec<RowId>, Failure> {
        let list = match self.0.get(name) {
            None | Some(Json::Null) => return Ok(Vec::new()),
            Some(Json::Array(list)) => list,
            Some(_) => return Err(Failure::arg(format!("{name:?} must be a list of row ids"))),
        };
        if list.len() > max {
            return Err(Failure::arg(format!("{name:?} holds more than {max}")));
        }
        list.iter()
            .map(|v| {
                v.as_str()
                    .and_then(|s| RowId::parse(s).ok())
                    .ok_or_else(|| {
                        Failure::arg(format!("{name:?} holds something that isn't a row id"))
                    })
            })
            .collect()
    }
}

/// One of the core's answers as JSON.
pub fn to_json<T: Serialize>(v: &T) -> Result<Json, Failure> {
    serde_json::to_value(v).map_err(|e| {
        Failure::new(
            crate::error::Code::Storage,
            format!("couldn't write the answer: {e}"),
        )
    })
}

/// What a typed change did: `id` (the row added or changed), `entry` (to undo it by; null when nothing
/// changed) and `repeated` when the command id was used before and nothing more was saved.
pub fn done(d: &Done) -> Json {
    let mut out = json!({"id": d.id.to_text(), "entry": d.entry.as_ref().map(EntryId::to_text)});
    if d.repeated {
        out["repeated"] = json!(true);
    }
    out
}

/// A command field's value as a record value: text (normalised), a whole number, or empty.
pub fn value(name: &str, v: &Json) -> Result<Value, Failure> {
    match v {
        Json::Null => Ok(Value::Null),
        Json::String(s) if s.len() <= MAX_TEXT => Ok(Value::text(s)),
        Json::Number(n) => n
            .as_i64()
            .and_then(|i| Value::number(i).ok())
            .ok_or_else(|| {
                Failure::arg(format!(
                    "{name:?} must be a whole number a JSON reader holds exactly"
                ))
            }),
        _ => Err(Failure::arg(format!(
            "{name:?} must be text, a whole number or null"
        ))),
    }
}

/// What one keeping-in-step event says, as JSON with its `type`.
pub fn event(e: &Event) -> Json {
    match e {
        Event::Joined {
            device,
            adult,
            number,
        } => {
            json!({"type": "joined", "device": device.to_text(), "adult": adult, "number": number})
        }
        Event::Removed { device, number } => {
            json!({"type": "removed", "device": device.to_text(), "number": number})
        }
        Event::RecoveryChanged { number } => json!({"type": "recovery_changed", "number": number}),
        Event::ThisDeviceRemoved { number } => {
            json!({"type": "this_device_removed", "number": number})
        }
        Event::MembershipRejected { number, error } => {
            json!({"type": "membership_rejected", "number": number, "why": error.to_string()})
        }
        Event::BundleRejected {
            number,
            device,
            problem,
        } => {
            json!({"type": "bundle_rejected", "number": number, "device": device.to_text(), "why": format!("{problem:?}")})
        }
        Event::Gap { expected, got } => json!({"type": "gap", "expected": expected, "got": got}),
        Event::Missing {
            device,
            in_order,
            highest,
        } => {
            json!({"type": "missing", "device": device.to_text(), "in_order": in_order, "highest": highest})
        }
        Event::KeyUnreadable { number } => json!({"type": "key_unreadable", "number": number}),
        Event::ListMismatch => json!({"type": "list_mismatch"}),
        Event::DifferentBundle { first, last } => {
            json!({"type": "different_bundle", "first": first, "last": last})
        }
        Event::RecoveryRefused { error } => {
            json!({"type": "recovery_refused", "why": error.to_string()})
        }
        Event::RefusedAsNotAMember => json!({"type": "refused_as_not_a_member"}),
        Event::EntryIgnored { entry, device } => {
            json!({"type": "entry_ignored", "entry": entry.to_text(), "device": device.to_text()})
        }
        Event::EntryHeld { entry } => json!({"type": "entry_held", "entry": entry.to_text()}),
        Event::OwnEntryDisplaced { entry } => {
            json!({"type": "own_entry_displaced", "entry": entry.to_text()})
        }
        Event::TooFarBehind { held_after } => {
            json!({"type": "too_far_behind", "held_after": held_after})
        }
        Event::CopyLoaded { position, made_by } => {
            json!({"type": "copy_loaded", "position": position, "made_by": made_by.to_text()})
        }
        Event::ShortCollect { position, last } => {
            json!({"type": "short_collect", "position": position, "last": last})
        }
        Event::CopyTooLarge { limit } => json!({"type": "copy_too_large", "limit": limit}),
        Event::RecoveryWordsChanged => json!({"type": "recovery_words_changed"}),
        Event::BackupWanted => json!({"type": "backup_wanted"}),
        Event::WakeRefused => json!({"type": "wake_refused"}),
        Event::CopyRefused { count, why } => {
            json!({"type": "copy_refused", "count": count, "why": why})
        }
        Event::CarriedOn {
            held_after,
            missing,
        } => json!({"type": "carried_on", "held_after": held_after, "missing": missing}),
        Event::BadHeldClaim { held_after, last } => {
            json!({"type": "bad_held_claim", "held_after": held_after, "last": last})
        }
        Event::QueueRefused { request, error } => {
            json!({"type": "queue_refused", "request": request, "error": serde_json::to_value(error).unwrap_or(Json::Null)})
        }
        Event::CopyAnswered { device } => {
            json!({"type": "copy_answered", "device": device.to_text()})
        }
        // An event a newer core added: still reported, typed as one this build doesn't know.
        #[allow(unreachable_patterns)]
        other => json!({"type": "other", "what": format!("{other:?}")}),
    }
}

/// Why a sync stopped, as JSON.
pub fn stop(s: &Stop) -> Json {
    match s {
        Stop::Offline => json!({"reason": "no_answer"}),
        Stop::WaitUntil(t) => json!({"reason": "wait_until", "until": t.to_text()}),
        Stop::Removed => json!({"reason": "removed"}),
        Stop::NotAMember => json!({"reason": "not_a_member"}),
        Stop::Gap => json!({"reason": "gap"}),
        Stop::MoreToDo => json!({"reason": "more_to_do"}),
        Stop::RecoveryRefused => json!({"reason": "recovery_refused"}),
        Stop::StaleRequests => json!({"reason": "stale_requests"}),
        Stop::WaitingForCopy => json!({"reason": "waiting_for_copy"}),
        Stop::UpgradeRequired => json!({"reason": "upgrade_required"}),
        Stop::Maintenance { retry_after_secs } => {
            json!({"reason": "maintenance", "retry_after_secs": retry_after_secs})
        }
        Stop::HouseholdGone => json!({"reason": "household_gone"}),
        Stop::UnreadableResponse => json!({"reason": "unreadable_response"}),
        #[allow(unreachable_patterns)]
        other => json!({"reason": "other", "what": format!("{other:?}")}),
    }
}
