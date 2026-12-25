//! An appliance has one installation date. Older Ask cards could save the same
//! information as a named extra detail instead of filling the date column.

use homefellow_protocol::{Column, Date, DateParts, DetailsKey, Line, RowId};

use crate::error::Result;
use crate::store::{Row, Store};

/// Match structured field names only, never the family's question or notes.
pub(crate) fn installation_key(name: &str) -> bool {
    matches!(
        name.trim()
            .to_ascii_lowercase()
            .replace([' ', '_', '-'], "")
            .as_str(),
        "installed"
            | "installyear"
            | "installedyear"
            | "installationyear"
            | "yearinstalled"
            | "installdate"
            | "installeddate"
            | "installationdate"
            | "dateinstalled"
            | "installedon"
            | "installedin"
    )
}

/// The installed column accepts a year, month or day, never a birthday without a year.
pub(crate) fn installation_date(value: &str) -> Option<Date> {
    Date::parse(value.trim())
        .ok()
        .filter(|d| !matches!(d.parts(), DateParts::NoYear { .. }))
}

/// Recognize a single unambiguous legacy detail. Leave competing entries and
/// free text alone so the family can review them without losing information.
pub(crate) fn legacy_installation(entity: &Row) -> Option<(&str, Date)> {
    if entity.get("type").as_text() != Some("appliance") {
        return None;
    }
    let mut dates = entity.details.iter().filter_map(|d| {
        let DetailsKey::Free(name) = &d.key else {
            return None;
        };
        if !installation_key(name) {
            return None;
        }
        Some((name.as_str(), installation_date(d.value.as_text()?)?))
    });
    let first = dates.next()?;
    dates.next().is_none().then_some(first)
}

impl Store {
    /// Keep history and "Who set this?" attached to the original change until
    /// the family edits the projected date.
    pub(crate) fn installation_line(&self, id: &RowId) -> Result<Line> {
        if self
            .row("appliance", id)?
            .is_some_and(|r| r.get("installed").is_null())
        {
            if let Some(entity) = self.row("entity", id)? {
                if let Some((key, _)) = legacy_installation(&entity) {
                    return Ok(Line::new(
                        "entity",
                        id.clone(),
                        Column::Details(DetailsKey::free(key)?),
                    )?);
                }
            }
        }
        Ok(Line::plain("appliance", id.clone(), "installed")?)
    }
}

/// A rough age bounds the installation date. It never established an exact year.
pub(crate) fn estimate_words(range: &str) -> Option<String> {
    Some(match range.split_once('/')? {
        (start, "") => format!("{start} or later (estimate)"),
        ("", end) => format!("Before {end} (estimate)"),
        (start, end) => format!("Between {start} and {end} (estimate)"),
    })
}
