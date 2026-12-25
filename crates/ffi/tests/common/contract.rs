//! Conformance at the real V1 envelope, including replay and failures. Never
//! put request or reply contents (which can contain secrets) into errors.
use homefellow_protocol::{Date, FullDate, Length, Moment, WallDateTime};
use serde_json::Value;
use std::sync::OnceLock;

fn manifest() -> &'static Value {
    static DOC: OnceLock<Value> = OnceLock::new();
    DOC.get_or_init(|| {
        serde_json::from_str(include_str!("../../../commands/contract.json")).unwrap()
    })
}

pub fn check(input: &Value, reply: &Value) {
    let name = input["do"].as_str().unwrap_or("unknown");
    if let Err(field) = validate(name, input, reply) {
        panic!("wire mismatch for {name} at {field}");
    }
}

/// Our writers must never silently drop an optional field by sending it under
/// an obsolete name. Keep the V1 reader permissive for other callers.
pub fn validate_sender(name: &str, input: &Value) -> Result<(), String> {
    let request = manifest()["operations"][name]["boundary"]["request"]
        .as_str()
        .ok_or("missing native operation contract")?;
    record(request, input, &[], true)
}

pub fn validate(name: &str, input: &Value, reply: &Value) -> Result<(), String> {
    let doc = manifest();
    let model = &doc["operations"][name]["boundary"];
    match reply["ok"].as_bool() {
        Some(false) => {
            record("Failure", reply, &["repeated"], true)?;
            if !doc["refusals"]
                .as_array()
                .unwrap()
                .contains(&reply["error"])
            {
                return Err("Failure.error".into());
            }
        }
        Some(true) if !model.is_null() => {
            // The V1 dispatch probes also supply unrelated arguments. They
            // may be ignored. Check our own writers with validate_sender.
            let request = model["request"].as_str().unwrap();
            let success = model["success"].as_str().unwrap();
            // Native commands are flat. In particular lookup.args is a
            // member of the request alongside name and today.
            record(request, input, &[], false)?;
            record(success, reply, &["ok", "repeated"], true)?;
            if let Some(key) = model["secret"].as_str() {
                let withheld = reply["secret_withheld"] == true;
                if reply[key].is_string() == withheld || (withheld && reply["repeated"] != true) {
                    return Err("invalid secret replay".into());
                }
            }
        }
        Some(true) => return Err("missing native operation contract".into()),
        None => return Err("envelope.ok".into()),
    }
    if reply
        .get("repeated")
        .is_some_and(|value| !value.is_boolean())
    {
        return Err("envelope.repeated".into());
    }
    Ok(())
}

fn record(name: &str, value: &Value, extra: &[&str], strict: bool) -> Result<(), String> {
    let doc = manifest();
    let data = value.as_object().ok_or_else(|| name.to_owned())?;
    if let Some(tag) = doc["choices"][name]["tag"].as_str() {
        let word = value[tag].as_str().unwrap_or_default();
        let case = doc["choices"][name]["cases"][word]
            .as_str()
            .ok_or_else(|| format!("{name}.{tag}"))?;
        let mut keys = extra.to_vec();
        keys.push(tag);
        return record(case, value, &keys, strict);
    }
    let fields = doc["records"][name].as_object().unwrap();
    if strict
        && name != "ProposalData"
        && data
            .keys()
            .any(|key| !fields.contains_key(key) && !extra.contains(&key.as_str()))
    {
        return Err(format!("{name}.<undeclared>"));
    }
    if let Some(keys) = doc["alternatives"][name]["keys"].as_array() {
        let selected = keys
            .iter()
            .filter(|key| !value[key.as_str().unwrap()].is_null())
            .count();
        if selected > 1 || selected == 0 && doc["alternatives"][name]["reset"] != true {
            return Err(format!("{name}.<alternative>"));
        }
    }
    for (key, field) in fields {
        let presence = field["presence"].as_str().unwrap();
        let bad = || format!("{name}.{key}");
        let Some(v) = data.get(key) else {
            if matches!(presence, "Required" | "Nullable") {
                return Err(bad());
            }
            continue;
        };
        if v.is_null() && matches!(presence, "Nullable" | "Maybe" | "Replace") {
            continue;
        }
        let kind = field["type"].as_str().unwrap();
        let verify = |v: &Value| item(kind, v, strict).map_err(|why| format!("{} {why}", bad()));
        if field["list"] == true {
            for v in v.as_array().ok_or_else(bad)? {
                verify(v)?;
            }
        } else {
            verify(v)?;
        }
    }
    Ok(())
}

fn item(kind: &str, v: &Value, strict: bool) -> Result<(), String> {
    let doc = manifest();
    if !doc["records"][kind].is_null() || !doc["choices"][kind].is_null() {
        return record(kind, v, &[], strict);
    }
    if let Some(form) = doc["aliases"][kind]["form"].as_str() {
        let members = doc["aliases"][kind]["members"].as_array().unwrap();
        let inner = members[0].as_str().unwrap();
        let walk = |value| item(inner, value, strict);
        return match form {
            "Projection" => record(inner, v, &[], false),
            "Exact" => record(inner, v, &[], true),
            "TaggedOrLegacy" => {
                let tag = doc["choices"][inner]["tag"].as_str().unwrap();
                let model = if v.get(tag).is_some() {
                    inner
                } else {
                    members[1].as_str().unwrap()
                };
                record(model, v, &[], strict)
            }
            "Dictionary" => v
                .as_object()
                .ok_or_else(|| kind.to_owned())?
                .values()
                .try_for_each(walk),
            "Array" => v
                .as_array()
                .ok_or_else(|| kind.to_owned())?
                .iter()
                .try_for_each(walk),
            _ => members
                .iter()
                .any(|n| item(n.as_str().unwrap(), v, strict).is_ok())
                .then_some(())
                .ok_or_else(|| kind.to_owned()),
        };
    }
    let text = v.as_str().unwrap_or_default();
    let hex = |n| {
        text.len() == n
            && text
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    };
    let valid = match kind {
        "Text" => v.is_string(),
        "Flag" => v.is_boolean(),
        "Yes" => v == true,
        "No" => v == false,
        "Number" => v.is_number(),
        "NullValue" => v.is_null(),
        "EmptyList" => v.as_array().is_some_and(Vec::is_empty),
        "LookupResult" => v.is_object() || v.is_array(),
        "Natural" => v.is_u64(),
        "Positive" => v.as_u64().is_some_and(|n| n > 0),
        "Uint" => v.as_u64().is_some_and(|n| u32::try_from(n).is_ok()),
        "Integer" => v.is_i64(),
        "Hour" => v.as_u64().is_some_and(|n| n < 24),
        "Minute" => v.as_u64().is_some_and(|n| n < 60),
        "RowId" | "EntryId" => hex(32),
        "Digest" | "Revision" => hex(64),
        "Day" => FullDate::parse(text).is_ok(),
        "PartialDate" => Date::parse(text).is_ok(),
        "Moment" => Moment::parse(text).is_ok(),
        "Wall" => WallDateTime::parse(text).is_ok(),
        "Length" => Length::parse(text).is_ok(),
        "Nonempty" => !text.is_empty(),
        "DistanceUnit" => matches!(text, "km" | "mi"),
        "DeliveryId" => {
            (1..=64).contains(&text.len())
                && text
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        }
        "Gap" => v
            .as_array()
            .is_some_and(|a| a.len() == 2 && a.iter().all(Value::is_u64)),
        // Optional error details are diagnostics. Only error and message
        // participate in success, retry and permission decisions.
        "Diagnostic" => !v.is_null(),
        _ => doc["variants"][kind]
            .as_array()
            .is_some_and(|words| words.contains(v)),
    };
    valid.then_some(()).ok_or_else(|| kind.to_owned())
}
