//! JSON written out for signing and hashing: RFC 8785 (JSON Canonicalization Scheme).
//!
//! Keys are sorted by their UTF-16 code units, there is no white space, and strings are escaped as ECMAScript's
//! `JSON.stringify` does. Every number in these formats is a whole number no larger than 2^53 - 1, which is
//! written as plain decimal; anything else is refused rather than guessed at.

use serde::Serialize;
use serde_json::Value as Json;

use crate::Error;

/// The largest whole number an IEEE double holds exactly, and so the largest RFC 8785 can write as itself.
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;
/// The smallest such number.
pub const MIN_SAFE_INTEGER: i64 = -9_007_199_254_740_991;

/// Whether a whole number is within ±9,007,199,254,740,991, both ends included.
pub fn is_safe_integer(n: i64) -> bool {
    (MIN_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&n)
}

/// The same for an unsigned count.
pub fn is_safe_count(n: u64) -> bool {
    n <= MAX_SAFE_INTEGER as u64
}

/// Writes any serialisable value as canonical JSON bytes.
pub fn to_vec<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, Error> {
    let json = serde_json::to_value(value)?;
    let mut out = String::new();
    write(&json, &mut out)?;
    Ok(out.into_bytes())
}

/// Writes an already-parsed JSON value as canonical JSON text.
pub fn to_string(json: &Json) -> Result<String, Error> {
    let mut out = String::new();
    write(json, &mut out)?;
    Ok(out)
}

/// The same value with every object's keys in sorted order, for JSON that is stored or hashed but isn't in
/// canonical form (it may hold numbers canonical JSON refuses). serde_json's map keeps keys in the order they
/// were put in when its `preserve_order` feature is on, which any crate in a build can switch on for all of
/// them, so nothing that must come out the same on every device may lean on the map's own order.
pub fn sorted(json: &Json) -> Json {
    match json {
        Json::Array(items) => Json::Array(items.iter().map(sorted).collect()),
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = serde_json::Map::new();
            for key in keys {
                out.insert(key.clone(), sorted(&map[key]));
            }
            Json::Object(out)
        }
        other => other.clone(),
    }
}

/// `#[serde(deserialize_with = "canonical::count")]`: a count from untrusted JSON, refused beyond 2^53 - 1 so it
/// can always be written back and moved on by one.
pub(crate) fn count<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let n = <u64 as serde::Deserialize>::deserialize(d)?;
    if is_safe_count(n) {
        Ok(n)
    } else {
        Err(serde::de::Error::custom(format!(
            "{n} is beyond 9,007,199,254,740,991"
        )))
    }
}

/// The same for an optional count.
pub(crate) fn opt_count<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    match <Option<u64> as serde::Deserialize>::deserialize(d)? {
        Some(n) if !is_safe_count(n) => Err(serde::de::Error::custom(format!(
            "{n} is beyond 9,007,199,254,740,991"
        ))),
        other => Ok(other),
    }
}

fn write(json: &Json, out: &mut String) -> Result<(), Error> {
    match json {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Number(n) => {
            let i = n.as_i64().filter(|i| is_safe_integer(*i)).ok_or_else(|| {
                Error::format(format!("number {n} is not a whole number within 2^53"))
            })?;
            out.push_str(&i.to_string());
        }
        Json::String(s) => write_string(s, out),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out)?;
            }
            out.push(']');
        }
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write(&map[key], out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sorts_keys_by_utf16_and_escapes_like_ecmascript() {
        // U+E000 sorts after U+1F600 by UTF-8 bytes but before it by UTF-16 code units.
        let v = json!({"b": 1, "a": [true, null, "x\n\u{1}\"\\"], "\u{1F600}": 0, "\u{E000}": 2, "é": "é"});
        assert_eq!(to_string(&v).unwrap(), "{\"a\":[true,null,\"x\\n\\u0001\\\"\\\\\"],\"b\":1,\"é\":\"é\",\"\u{1F600}\":0,\"\u{E000}\":2}");
    }

    #[test]
    fn refuses_fractions_and_huge_numbers() {
        assert!(to_string(&json!(1.5)).is_err());
        assert!(to_string(&json!(1u64 << 60)).is_err());
        assert_eq!(
            to_string(&json!(-MAX_SAFE_INTEGER)).unwrap(),
            "-9007199254740991"
        );
    }
}
