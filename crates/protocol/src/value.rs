//! Values (formats section 1): what goes in `change.value`, and the typed forms written inside it.

use std::collections::BTreeMap;

use serde::{de::Error as _, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value as Json;
use unicode_normalization::UnicodeNormalization;

use crate::canonical::{self, is_safe_integer};
use crate::Error;

/// Text in Unicode's composed form (NFC), as every text value is stored.
pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// Refuses text that isn't already in NFC.
pub(crate) fn check_nfc(s: &str) -> Result<(), Error> {
    if unicode_normalization::is_nfc(s) {
        Ok(())
    } else {
        Err(Error::format(format!(
            "text is not in composed form (NFC): {s:?}"
        )))
    }
}

/// A value in `change.value`: a JSON string, whole number, yes/no or `null`, or a group's object of those.
///
/// Text is normalised to NFC when it is made or parsed, so two devices never store the same words two ways.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Emptied. A line that was never set has no change at all, which is different.
    Null,
    Bool(bool),
    /// A whole number within ±(2^53 - 1), so it survives every JSON reader unchanged.
    Number(i64),
    /// Text, a date, a time, a length, a list word or another row's id, all written as strings.
    Text(String),
    /// A group (formats section 3): every member present, `Null` for the empty ones. Members are never groups.
    Group(BTreeMap<String, Value>),
}

impl Value {
    /// Text, normalised to NFC.
    pub fn text(s: &str) -> Value {
        Value::Text(nfc(s))
    }

    /// A whole number, refused if JSON readers couldn't hold it exactly.
    pub fn number(n: i64) -> Result<Value, Error> {
        if !is_safe_integer(n) {
            return Err(Error::format(format!("number {n} is outside ±(2^53 - 1)")));
        }
        Ok(Value::Number(n))
    }

    /// Checks what the variants alone can't promise: text in NFC, numbers within ±(2^53 - 1), and no group
    /// inside a group. A value built by hand passes this before it is saved.
    pub fn check(&self) -> Result<(), Error> {
        self.check_at(true)
    }

    fn check_at(&self, top: bool) -> Result<(), Error> {
        match self {
            Value::Null | Value::Bool(_) => Ok(()),
            Value::Number(n) => Value::number(*n).map(|_| ()),
            Value::Text(s) => check_nfc(s),
            Value::Group(_) if !top => Err(Error::format("a group's member cannot be a group")),
            Value::Group(m) => m.iter().try_for_each(|(k, v)| {
                check_nfc(k)?;
                v.check_at(false)
            }),
        }
    }

    /// The value as canonical JSON text, the form stored in `change.value`. Fails only for a value that
    /// `check` refuses.
    pub fn to_json_text(&self) -> Result<String, Error> {
        self.check()?;
        canonical::to_string(&self.to_json())
    }

    /// Parses `change.value` text.
    pub fn parse(text: &str) -> Result<Value, Error> {
        let json: Json = serde_json::from_str(text)?;
        Value::from_json(&json)
    }

    /// The text, if this is text.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    /// Whether this is `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Value::Null => Json::Null,
            Value::Bool(b) => Json::Bool(*b),
            Value::Number(n) => Json::from(*n),
            Value::Text(s) => Json::String(s.clone()),
            Value::Group(m) => {
                Json::Object(m.iter().map(|(k, v)| (k.clone(), v.to_json())).collect())
            }
        }
    }

    pub(crate) fn from_json(json: &Json) -> Result<Value, Error> {
        Self::from_json_at(json, true)
    }

    fn from_json_at(json: &Json, top: bool) -> Result<Value, Error> {
        Ok(match json {
            Json::Null => Value::Null,
            Json::Bool(b) => Value::Bool(*b),
            Json::Number(n) => match n.as_i64() {
                Some(i) => Value::number(i)?,
                None => return Err(Error::format(format!("{n} is not a whole number"))),
            },
            // Text that arrives must already be composed: what was signed is exactly what is kept.
            Json::String(s) => {
                check_nfc(s)?;
                Value::Text(s.clone())
            }
            Json::Object(m) if top => Value::Group(
                m.iter()
                    .map(|(k, v)| {
                        check_nfc(k)?;
                        Ok((k.clone(), Self::from_json_at(v, false)?))
                    })
                    .collect::<Result<_, Error>>()?,
            ),
            Json::Object(_) => return Err(Error::format("a group's member cannot be a group")),
            Json::Array(_) => {
                return Err(Error::format("a value cannot be a list; a list is rows"))
            }
        })
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.to_json().serialize(s)
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let json = Json::deserialize(d)?;
        Value::from_json(&json).map_err(D::Error::custom)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::text(s)
    }
}

/// Implements Display, FromStr, string serde and conversions to and from a text `Value` for a typed text form.
macro_rules! text_form {
    ($t:ty) => {
        impl ::std::fmt::Display for $t {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(&self.to_text())
            }
        }
        impl ::std::str::FromStr for $t {
            type Err = $crate::Error;
            fn from_str(s: &str) -> Result<Self, $crate::Error> {
                <$t>::parse(s)
            }
        }
        impl ::serde::Serialize for $t {
            fn serialize<S: ::serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(&self.to_text())
            }
        }
        impl<'de> ::serde::Deserialize<'de> for $t {
            fn deserialize<D: ::serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let s = <String as ::serde::Deserialize>::deserialize(d)?;
                <$t>::parse(&s).map_err(<D::Error as ::serde::de::Error>::custom)
            }
        }
        impl From<$t> for $crate::Value {
            fn from(v: $t) -> $crate::Value {
                $crate::Value::Text(v.to_text())
            }
        }
        impl From<&$t> for $crate::Value {
            fn from(v: &$t) -> $crate::Value {
                $crate::Value::Text(v.to_text())
            }
        }
        impl TryFrom<&$crate::Value> for $t {
            type Error = $crate::Error;
            fn try_from(v: &$crate::Value) -> Result<Self, $crate::Error> {
                match v {
                    $crate::Value::Text(s) => <$t>::parse(s),
                    other => Err($crate::Error::format(format!(
                        "expected text, got {:?}",
                        other
                    ))),
                }
            }
        }
    };
}
pub(crate) use text_form;

fn digits(s: &str, len: usize, what: &str) -> Result<u32, Error> {
    if s.len() != len || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::format(format!(
            "{what}: expected {len} digits in {s:?}"
        )));
    }
    Ok(s.parse().expect("all digits"))
}

fn is_leap(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: Option<u32>, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        // With the year left out, 29 February is a real birthday.
        _ => match year {
            Some(y) if !is_leap(y) => 28,
            _ => 29,
        },
    }
}

fn check_month(month: u32) -> Result<(), Error> {
    if (1..=12).contains(&month) {
        Ok(())
    } else {
        Err(Error::format(format!("month {month} is not 1 to 12")))
    }
}

fn check_day(year: Option<u32>, month: u32, day: u32) -> Result<(), Error> {
    check_month(month)?;
    if day >= 1 && day <= days_in_month(year, month) {
        Ok(())
    } else {
        Err(Error::format(format!("day {day} is not in month {month}")))
    }
}

/// A whole day: `"2018-05-09"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FullDate {
    year: u16,
    month: u8,
    day: u8,
}

impl FullDate {
    /// A day, checked against the calendar (years 0000 to 9999).
    pub fn new(year: u32, month: u32, day: u32) -> Result<Self, Error> {
        if year > 9999 {
            return Err(Error::format(format!("year {year} is beyond 9999")));
        }
        check_day(Some(year), month, day)?;
        Ok(FullDate {
            year: year as u16,
            month: month as u8,
            day: day as u8,
        })
    }
    /// The year.
    pub fn year(&self) -> u32 {
        self.year as u32
    }
    /// The month, 1 to 12.
    pub fn month(&self) -> u32 {
        self.month as u32
    }
    /// The day of the month, from 1.
    pub fn day(&self) -> u32 {
        self.day as u32
    }
    /// Parses `"YYYY-MM-DD"`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let p: Vec<&str> = s.split('-').collect();
        if p.len() != 3 {
            return Err(Error::format(format!("not a date: {s:?}")));
        }
        FullDate::new(
            digits(p[0], 4, "year")?,
            digits(p[1], 2, "month")?,
            digits(p[2], 2, "day")?,
        )
    }
    /// Writes `"YYYY-MM-DD"`.
    pub fn to_text(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Days since 1970-01-01 (Howard Hinnant's days_from_civil).
    pub(crate) fn days_since_epoch(&self) -> i64 {
        let (y, m, d) = (self.year as i64, self.month as i64, self.day as i64);
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    /// The day `days` after 1970-01-01 (Howard Hinnant's civil_from_days).
    pub(crate) fn from_days_since_epoch(days: i64) -> Result<Self, Error> {
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
        if !(0..=9999).contains(&y) {
            return Err(Error::format("date outside years 0000 to 9999"));
        }
        FullDate::new(y as u32, m as u32, d as u32)
    }
}
text_form!(FullDate);

/// A date, whole or with the year or the day left out (`"2018-05-09"`, `"--03-03"`, `"2022-06"`, `"2022"`).
/// Made only through its checked constructors; `parts` reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Date(DateParts);

/// What a `Date` holds, to read. Building one of these builds no `Date`, so it can't skip the checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DateParts {
    /// A whole day.
    Full(FullDate),
    /// Month and day, the year left out: a birthday whose year nobody has said.
    NoYear { month: u8, day: u8 },
    /// Year and month, the day left out.
    YearMonth { year: u16, month: u8 },
    /// The year alone.
    Year(u16),
}

impl Date {
    /// A whole day.
    pub fn full(d: FullDate) -> Self {
        Date(DateParts::Full(d))
    }
    /// Month and day with no year. 29 February is allowed.
    pub fn no_year(month: u32, day: u32) -> Result<Self, Error> {
        check_day(None, month, day)?;
        Ok(Date(DateParts::NoYear {
            month: month as u8,
            day: day as u8,
        }))
    }
    /// Year and month with no day.
    pub fn year_month(year: u32, month: u32) -> Result<Self, Error> {
        check_month(month)?;
        if year > 9999 {
            return Err(Error::format("year beyond 9999"));
        }
        Ok(Date(DateParts::YearMonth {
            year: year as u16,
            month: month as u8,
        }))
    }
    /// A year alone.
    pub fn year(year: u32) -> Result<Self, Error> {
        if year > 9999 {
            return Err(Error::format("year beyond 9999"));
        }
        Ok(Date(DateParts::Year(year as u16)))
    }
    /// What it holds.
    pub fn parts(&self) -> DateParts {
        self.0
    }
    /// Parses any of the four forms.
    pub fn parse(s: &str) -> Result<Self, Error> {
        if let Some(rest) = s.strip_prefix("--") {
            let p: Vec<&str> = rest.split('-').collect();
            if p.len() != 2 {
                return Err(Error::format(format!("not a date: {s:?}")));
            }
            return Date::no_year(digits(p[0], 2, "month")?, digits(p[1], 2, "day")?);
        }
        let p: Vec<&str> = s.split('-').collect();
        match p.len() {
            1 => Date::year(digits(p[0], 4, "year")?),
            2 => Date::year_month(digits(p[0], 4, "year")?, digits(p[1], 2, "month")?),
            3 => Ok(Date::full(FullDate::parse(s)?)),
            _ => Err(Error::format(format!("not a date: {s:?}"))),
        }
    }
    /// Writes the date in its form.
    pub fn to_text(&self) -> String {
        match self.0 {
            DateParts::Full(d) => d.to_text(),
            DateParts::NoYear { month, day } => format!("--{month:02}-{day:02}"),
            DateParts::YearMonth { year, month } => format!("{year:04}-{month:02}"),
            DateParts::Year(y) => format!("{y:04}"),
        }
    }
}
text_form!(Date);

impl From<FullDate> for Date {
    fn from(d: FullDate) -> Self {
        Date::full(d)
    }
}

/// The time on the wall for an event, with no zone: `"2027-01-14T09:00"`. The zone is the event's `time_zone`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WallDateTime {
    date: FullDate,
    hour: u8,
    minute: u8,
}

impl WallDateTime {
    /// A day and a time of day, 00:00 to 23:59.
    pub fn new(date: FullDate, hour: u32, minute: u32) -> Result<Self, Error> {
        if hour > 23 || minute > 59 {
            return Err(Error::format(format!(
                "{hour:02}:{minute:02} is not a time of day"
            )));
        }
        Ok(WallDateTime {
            date,
            hour: hour as u8,
            minute: minute as u8,
        })
    }
    /// The day.
    pub fn date(&self) -> FullDate {
        self.date
    }
    /// The hour, 0 to 23.
    pub fn hour(&self) -> u32 {
        self.hour as u32
    }
    /// The minute, 0 to 59.
    pub fn minute(&self) -> u32 {
        self.minute as u32
    }
    /// Parses `"YYYY-MM-DDTHH:MM"`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let (d, t) = s
            .split_once('T')
            .ok_or_else(|| Error::format(format!("not a date and time: {s:?}")))?;
        let (h, m) = t
            .split_once(':')
            .ok_or_else(|| Error::format(format!("not a time: {t:?}")))?;
        WallDateTime::new(
            FullDate::parse(d)?,
            digits(h, 2, "hour")?,
            digits(m, 2, "minute")?,
        )
    }
    /// Writes `"YYYY-MM-DDTHH:MM"`.
    pub fn to_text(&self) -> String {
        format!(
            "{}T{:02}:{:02}",
            self.date.to_text(),
            self.hour,
            self.minute
        )
    }
}
text_form!(WallDateTime);

/// When an event or one of its occurrences starts: a date for an all-day event, else the time on the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventStart {
    /// All day: `"2027-01-14"`.
    Day(FullDate),
    /// At a time: `"2027-01-14T09:00"`.
    At(WallDateTime),
}

impl EventStart {
    /// Parses either form.
    pub fn parse(s: &str) -> Result<Self, Error> {
        if s.contains('T') {
            Ok(EventStart::At(WallDateTime::parse(s)?))
        } else {
            Ok(EventStart::Day(FullDate::parse(s)?))
        }
    }
    /// Writes it in its form.
    pub fn to_text(&self) -> String {
        match self {
            EventStart::Day(d) => d.to_text(),
            EventStart::At(t) => t.to_text(),
        }
    }
}
text_form!(EventStart);

/// A moment in UTC to the millisecond: `"2026-11-20T14:02:07.120Z"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment(i64);

const MS_PER_DAY: i64 = 86_400_000;
/// 9999-12-31T23:59:59.999Z.
const MAX_MOMENT_MS: i64 = 253_402_300_799_999;

impl Moment {
    /// The moment `ms` milliseconds after 1970-01-01T00:00:00Z, within years 0000 to 9999.
    pub fn from_millis(ms: i64) -> Result<Self, Error> {
        FullDate::from_days_since_epoch(ms.div_euclid(MS_PER_DAY))?;
        Ok(Moment(ms))
    }
    /// The system clock now. Code that must be testable takes a `Moment` instead of calling this.
    pub fn now() -> Self {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0);
        // Kept inside years 0000-9999 like every other moment, whatever the system clock says.
        Moment(ms.min(MAX_MOMENT_MS))
    }
    /// Milliseconds since 1970-01-01T00:00:00Z.
    pub fn as_millis(&self) -> i64 {
        self.0
    }
    /// Parses `"YYYY-MM-DDTHH:MM:SS.mmmZ"`, exactly that shape.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let bad = || Error::format(format!("not a UTC moment to the millisecond: {s:?}"));
        let body = s.strip_suffix('Z').ok_or_else(bad)?;
        let (d, t) = body.split_once('T').ok_or_else(bad)?;
        let date = FullDate::parse(d)?;
        let (hms, ms) = t.split_once('.').ok_or_else(bad)?;
        let p: Vec<&str> = hms.split(':').collect();
        if p.len() != 3 {
            return Err(bad());
        }
        let (h, m, sec, ms) = (
            digits(p[0], 2, "hour")?,
            digits(p[1], 2, "minute")?,
            digits(p[2], 2, "second")?,
            digits(ms, 3, "ms")?,
        );
        if h > 23 || m > 59 || sec > 59 {
            return Err(bad());
        }
        let ms = date.days_since_epoch() * MS_PER_DAY
            + ((h as i64 * 60 + m as i64) * 60 + sec as i64) * 1000
            + ms as i64;
        Ok(Moment(ms))
    }
    /// Writes `"YYYY-MM-DDTHH:MM:SS.mmmZ"`.
    pub fn to_text(&self) -> String {
        let date = FullDate::from_days_since_epoch(self.0.div_euclid(MS_PER_DAY))
            .expect("checked when made");
        let r = self.0.rem_euclid(MS_PER_DAY);
        let (h, m, s, ms) = (r / 3_600_000, r / 60_000 % 60, r / 1000 % 60, r % 1000);
        format!("{}T{h:02}:{m:02}:{s:02}.{ms:03}Z", date.to_text())
    }
    /// This moment plus `ms` milliseconds.
    pub fn plus_millis(&self, ms: i64) -> Result<Self, Error> {
        Moment::from_millis(self.0.saturating_add(ms))
    }
}
text_form!(Moment);

/// The unit of a length of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LengthUnit {
    Days,
    Weeks,
    Months,
    Years,
}

/// The largest count in a length of time.
pub const MAX_LENGTH_COUNT: u32 = 9_999;

/// A length of time in ISO 8601, one unit and a count from 1 to 9,999: `"P8W"`, `"P2D"`, `"P3M"`, `"P1Y"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Length {
    count: u32,
    unit: LengthUnit,
}

impl Length {
    /// `count` of `unit`; the count is from 1 to 9,999.
    pub fn new(count: u32, unit: LengthUnit) -> Result<Self, Error> {
        if !(1..=MAX_LENGTH_COUNT).contains(&count) {
            return Err(Error::format("a length of time counts from 1 to 9,999"));
        }
        Ok(Length { count, unit })
    }
    /// How many units.
    pub fn count(&self) -> u32 {
        self.count
    }
    /// Which unit.
    pub fn unit(&self) -> LengthUnit {
        self.unit
    }
    /// Parses `P<n>D`, `P<n>W`, `P<n>M` or `P<n>Y`.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let bad = || Error::format(format!("not a length of time: {s:?}"));
        let body = s.strip_prefix('P').ok_or_else(bad)?;
        let unit = match body.chars().last().ok_or_else(bad)? {
            'D' => LengthUnit::Days,
            'W' => LengthUnit::Weeks,
            'M' => LengthUnit::Months,
            'Y' => LengthUnit::Years,
            _ => return Err(bad()),
        };
        let n = &body[..body.len() - 1];
        if n.is_empty()
            || n.len() > 4
            || !n.bytes().all(|b| b.is_ascii_digit())
            || n.starts_with('0')
        {
            return Err(bad());
        }
        Length::new(n.parse().map_err(|_| bad())?, unit)
    }
    /// Writes it in ISO 8601.
    pub fn to_text(&self) -> String {
        let u = match self.unit {
            LengthUnit::Days => 'D',
            LengthUnit::Weeks => 'W',
            LengthUnit::Months => 'M',
            LengthUnit::Years => 'Y',
        };
        format!("P{}{u}", self.count)
    }
}
text_form!(Length);

/// The id of a word in a list: lower case letters, digits and underscores, starting with a letter.
/// `air_conditioner` is stored; "Air conditioner" is shown.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ListWord(String);

impl ListWord {
    /// Checks the word's form.
    pub fn parse(s: &str) -> Result<Self, Error> {
        let ok = s.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if !ok {
            return Err(Error::format(format!("not a list word id: {s:?}")));
        }
        Ok(ListWord(s.to_owned()))
    }
    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
    fn to_text(&self) -> String {
        self.0.clone()
    }
}
text_form!(ListWord);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip_as_canonical_json() {
        for text in [
            "\"the Honda\"",
            "2019",
            "-3",
            "true",
            "false",
            "null",
            "{\"a\":null,\"b\":\"x\",\"c\":1}",
        ] {
            let v = Value::parse(text).unwrap();
            assert_eq!(v.to_json_text().unwrap(), text);
        }
        assert_eq!(
            Value::parse("{ \"b\" : 1, \"a\" : 2 }")
                .unwrap()
                .to_json_text()
                .unwrap(),
            "{\"a\":2,\"b\":1}"
        );
    }

    #[test]
    fn values_refuse_what_formats_does_not_allow() {
        for text in ["1.5", "[1]", "{\"a\":{\"b\":1}}", "9007199254740992", "1e3"] {
            assert!(Value::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn text_must_be_composed() {
        // "é" written as e + combining acute: made into NFC by the constructor, refused anywhere else.
        assert_eq!(Value::text("Ze\u{301}"), Value::Text("Z\u{e9}".into()));
        assert!(Value::parse("\"Ze\u{301}\"").is_err());
        assert!(Value::parse("{\"Ze\u{301}\":1}").is_err());
        assert!(Value::Text("Ze\u{301}".into()).check().is_err());
        assert!(
            Value::Group([("a".to_string(), Value::Text("e\u{301}".into()))].into())
                .check()
                .is_err()
        );
        assert!(
            Value::Group([("a".to_string(), Value::Group(Default::default()))].into())
                .check()
                .is_err()
        );
        assert!(Value::Number(9_007_199_254_740_992).check().is_err());
        assert!(Value::Number(-9_007_199_254_740_991).check().is_ok());
        assert!(Value::Number(i64::MIN).to_json_text().is_err());
    }

    #[test]
    fn the_minimum_integer_is_refused_the_same_in_every_build() {
        // The review's probes: `abs()` panicked in debug and let i64::MIN through in release.
        assert!(Value::parse("-9223372036854775808").is_err());
        assert!(Value::parse("-9007199254740992").is_err());
        assert!(Value::parse("-9007199254740991").is_ok());
        assert!(canonical::to_vec(&i64::MIN).is_err());
        assert!(canonical::to_vec(&u64::MAX).is_err());
        assert!(Value::number(i64::MIN).is_err());
    }

    #[test]
    fn dates_in_every_form() {
        for s in [
            "2018-05-09",
            "--03-03",
            "--02-29",
            "2022-06",
            "2022",
            "2024-02-29",
        ] {
            assert_eq!(Date::parse(s).unwrap().to_text(), s);
        }
        for s in [
            "2023-02-29",
            "2022-13",
            "--04-31",
            "22-06-01",
            "2022-6-01",
            "",
            "2022-06-01-01",
            "--1-01",
        ] {
            assert!(Date::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn wall_times_and_event_starts() {
        let t = WallDateTime::parse("2027-01-14T09:00").unwrap();
        assert_eq!(t.to_text(), "2027-01-14T09:00");
        assert_eq!(
            EventStart::parse("2027-01-14").unwrap(),
            EventStart::Day(t.date())
        );
        assert_eq!(
            EventStart::parse("2027-01-14T09:00").unwrap(),
            EventStart::At(t)
        );
        for s in [
            "2027-01-14T24:00",
            "2027-01-14T09:60",
            "2027-01-14 09:00",
            "2027-01-14T9:00",
        ] {
            assert!(WallDateTime::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn moments_known_answers_and_round_trips() {
        let m = Moment::parse("2026-11-20T14:02:07.120Z").unwrap();
        assert_eq!(m.as_millis(), 1_795_183_327_120);
        assert_eq!(m.to_text(), "2026-11-20T14:02:07.120Z");
        assert_eq!(
            Moment::from_millis(0).unwrap().to_text(),
            "1970-01-01T00:00:00.000Z"
        );
        assert_eq!(
            Moment::from_millis(-1).unwrap().to_text(),
            "1969-12-31T23:59:59.999Z"
        );
        for ms in [
            0,
            951_782_400_000,
            4_102_444_800_000,
            1_795_183_327_120,
            253_402_300_799_999,
        ] {
            let m = Moment::from_millis(ms).unwrap();
            assert_eq!(Moment::parse(&m.to_text()).unwrap(), m);
        }
        for s in [
            "2026-11-20T14:02:07Z",
            "2026-11-20T14:02:07.12Z",
            "2026-11-20T14:02:07.120",
            "2026-11-20T14:02:07.120+00:00",
        ] {
            assert!(Moment::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn lengths() {
        for s in ["P8W", "P2D", "P3M", "P1Y", "P365D"] {
            assert_eq!(Length::parse(s).unwrap().to_text(), s);
        }
        for s in ["P0D", "P08W", "PW", "8W", "P1Y2M", "PT1H", "P-1D", "p8w"] {
            assert!(Length::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn list_words() {
        assert_eq!(
            ListWord::parse("air_conditioner").unwrap().as_str(),
            "air_conditioner"
        );
        for s in ["Air", "air conditioner", "", "_x", "1x", "air-con"] {
            assert!(ListWord::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn typed_forms_convert_to_and_from_values() {
        let d = FullDate::new(2018, 5, 9).unwrap();
        let v: Value = d.into();
        assert_eq!(v.to_json_text().unwrap(), "\"2018-05-09\"");
        assert_eq!(FullDate::try_from(&v).unwrap(), d);
        assert!(FullDate::try_from(&Value::Bool(true)).is_err());
    }
}
