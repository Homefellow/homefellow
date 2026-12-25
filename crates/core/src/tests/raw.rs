//! Entries built by hand, as another device might send them, for the tests adopted from the review of this
//! package: `fuzz`, `review` and `gap`.

use std::sync::atomic::AtomicI64;
use std::sync::Arc;

use homefellow_protocol::{
    Audience, Change, Clock, Column, DeviceId, Entry, EntryId, HeldEntry, Kind, Line, Moment,
    Received, RowId, Value,
};

use super::harness::START;
use crate::{Incoming, Store, StoreOptions};

pub fn opts(time: &Arc<AtomicI64>, rules: u32) -> StoreOptions {
    let t = time.clone();
    StoreOptions {
        rules_version: rules,
        now: Arc::new(move || {
            Moment::from_millis(t.load(std::sync::atomic::Ordering::SeqCst)).unwrap()
        }),
    }
}

pub fn clock_at_start() -> Arc<AtomicI64> {
    Arc::new(AtomicI64::new(START))
}

pub fn rid(b: u8) -> RowId {
    RowId::from_bytes([b; 16])
}

pub fn dev(b: u8) -> DeviceId {
    DeviceId::from_bytes([b; 16])
}

/// A raw entry. With no `by` it's a calendar reading.
#[allow(clippy::too_many_arguments)]
pub fn raw(
    id: EntryId,
    kind: Kind,
    by: Option<RowId>,
    device: DeviceId,
    number: u64,
    time: u64,
    counter: u16,
    undoes: Option<EntryId>,
    needs: u32,
    changes: Vec<Change>,
) -> Entry {
    Entry {
        id,
        kind,
        actor: if by.is_none() {
            Some("calendar".into())
        } else {
            None
        },
        by,
        device,
        number,
        at: Moment::from_millis(time as i64).unwrap(),
        clock: Clock::new(time, counter, device).unwrap(),
        undoes,
        needs,
        audience: Audience::Household,
        rank: 0,
        changes,
    }
}

pub fn ch(table: &str, row: &RowId, column: &str, v: Value) -> Change {
    Change::new(
        Line::new(table, row.clone(), Column::parse(column).unwrap()).unwrap(),
        v,
    )
}

/// As a bundle would hand it over: held if it needs more than the protocol crate knows.
pub fn incoming(e: &Entry, mailbox_number: u64, stamp: i64) -> Incoming {
    let entry = if e.is_applicable() {
        Received::Known(e.clone())
    } else {
        Received::Held(HeldEntry {
            id: e.id,
            device: e.device,
            number: e.number,
            clock: e.clock,
            needs: e.needs,
            json: String::from_utf8(e.to_canonical_json().unwrap()).unwrap(),
        })
    };
    Incoming {
        entry,
        mailbox_number,
        stamp: Moment::from_millis(stamp).unwrap(),
    }
}

pub fn diff(a: &Store, b: &Store) -> Vec<String> {
    a.snapshot().unwrap().differences(&b.snapshot().unwrap())
}
