//! Only a complete, bounded feed can be split. Check the last part before
//! submitting the first. The entire pass is one local transaction, even
//! though the core makes its usual small, independently syncable entries.
use std::collections::BTreeSet;

use homefellow_core::calendar::{MAX_EVENTS, MAX_OCCURRENCES};
use homefellow_core::{edit_group, CalendarReading, CoreError, ReadPart, SaveOptions, Store};
use homefellow_protocol::value::nfc;
use sha2::{Digest, Sha256};

use super::{ics, Built};

pub(super) struct Pass {
    pub hash: [u8; 32],
    pub events: usize,
    parts: Vec<CalendarReading>,
}

#[derive(Debug)]
pub(super) enum Refused {
    Disabled,
    Stopped,
    Core(CoreError),
}

impl From<CoreError> for Refused {
    fn from(e: CoreError) -> Self {
        Self::Core(e)
    }
}

impl Pass {
    pub(super) fn prepare(built: Built) -> Option<Self> {
        let mut reading = built.reading;
        let events = reading.events.len();
        if !reading.finished
            || !reading.permission
            || built.unreadable != 0
            || events > ics::MAX_PARSED_EVENTS
        {
            return None;
        }
        // A single digest for the whole observation, independent of part sizes.
        let hash: [u8; 32] = Sha256::digest(serde_json::to_vec(&reading).ok()?).into();
        let all = std::mem::take(&mut reading.events);
        let mut piece = reading.clone();
        let mut parts = Vec::new();
        let mut seen = BTreeSet::new();
        let mut exceptions = 0;
        for event in all {
            // The core compares composed identifiers, including across parts.
            if !seen.insert(nfc(&event.source_id)) {
                return None;
            }
            if piece.events.len() == MAX_EVENTS
                || exceptions + event.occurrences.len() > MAX_OCCURRENCES
            {
                parts.push(piece);
                piece = reading.clone();
                exceptions = 0;
            }
            exceptions += event.occurrences.len();
            piece.events.push(event);
        }
        parts.push(piece); // An empty, complete feed still needs one reading.
        let count = parts.len();
        for (index, part) in parts.iter_mut().enumerate() {
            if count > 1 {
                part.part = Some(ReadPart {
                    pass: hex::encode(hash),
                    last: index + 1 == count,
                });
            }
            part.check().ok()?;
        }
        Some(Self {
            hash,
            events,
            parts,
        })
    }

    pub(super) fn commit(
        &self,
        store: &mut Store,
        stopped: impl FnMut() -> bool,
    ) -> Result<usize, Refused> {
        edit_group(store, |store| {
            if !store.active_node_writes()?.is_some_and(|w| w.calendars) {
                return Err(Refused::Disabled);
            }
            self.take(store, stopped)
        })
    }

    fn take(&self, store: &mut Store, mut stopped: impl FnMut() -> bool) -> Result<usize, Refused> {
        let mut entries = 0;
        for (index, part) in self.parts.iter().enumerate() {
            if stopped() {
                return Err(Refused::Stopped);
            }
            let result = store.take_calendar_reading(part, &SaveOptions::default())?;
            if !result.taken || result.judged != (index + 1 == self.parts.len()) {
                return Err(Refused::Disabled);
            }
            entries += result.entries.len();
        }
        if stopped() {
            return Err(Refused::Stopped);
        }
        Ok(entries)
    }
}

#[cfg(test)]
mod tests;
