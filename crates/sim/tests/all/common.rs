//! What the tests share: the Riveras, comparing devices, and settling a household.

use homefellow_core::{Row, Saved, Store, SyncReport, Who, Write};
use homefellow_protocol::{Kind, RowId, Value};
use homefellow_sim::SimDevice;
pub use homefellow_sim::ADDRESS;

pub fn sam_p() -> RowId {
    RowId::from_bytes([0x5a; 16])
}
pub fn jo_p() -> RowId {
    RowId::from_bytes([0x70; 16])
}

pub fn t(s: &str) -> Value {
    Value::text(s)
}

/// Every device holds exactly the same tables, record and order.
#[track_caller]
pub fn agree(devices: &mut [&mut SimDevice]) {
    let (first, rest) = devices.split_first_mut().expect("at least one device");
    let a = first.snapshot();
    for d in rest {
        let b = d.snapshot();
        if a != b {
            for t in a.differences(&b) {
                eprintln!(
                    "{t}:\n  {}: {:?}\n  {}: {:?}",
                    first.name,
                    a.tables.get(&t),
                    d.name,
                    b.tables.get(&t)
                );
            }
            panic!(
                "{} and {} differ in {:?}",
                first.name,
                d.name,
                a.differences(&b)
            );
        }
    }
}

/// Everyone syncs until a whole round changes nothing on any device, riding out a rough wire.
#[track_caller]
pub fn settle(devices: &mut [&mut SimDevice]) -> Vec<SyncReport> {
    let mut reports = Vec::new();
    for _ in 0..12 {
        let before: Vec<_> = devices.iter_mut().map(|d| d.snapshot()).collect();
        for d in devices.iter_mut() {
            let r = d
                .settle(200)
                .unwrap_or_else(|e| panic!("{} couldn't sync: {e}", d.name));
            assert!(r.stopped.is_none(), "{} stopped: {:?}", d.name, r.stopped);
            if std::env::var("SIM_DEBUG").is_ok() {
                eprintln!("{}: {:?}", d.name, r);
            }
            reports.push(r);
        }
        let after: Vec<_> = devices.iter_mut().map(|d| d.snapshot()).collect();
        if before == after {
            return reports;
        }
    }
    panic!("the household never settled");
}

pub fn save(d: &mut SimDevice, who: RowId, kind: Kind, writes: Vec<Write>) -> Saved {
    d.dev()
        .store_mut()
        .save(Who::person(who), kind, writes)
        .expect("the save is accepted")
}

pub fn row(store: &Store, table: &str, id: &RowId) -> Option<Row> {
    store.row(table, id).expect("a read")
}

pub fn title(d: &mut SimDevice, todo: &RowId) -> Option<String> {
    row(d.dev().store(), "todo", todo).and_then(|r| r.get("title").as_text().map(str::to_owned))
}

/// A household: the first device starts it, sets the recovery code, and invites each of the others
/// (`adult` for each), all settled. Returns the devices and the recovery words.
pub fn family(sim: &mut homefellow_sim::Sim, others: &[(&str, bool)]) -> (Vec<SimDevice>, String) {
    let mut first = sim.device("sam");
    first
        .dev()
        .start_household(ADDRESS, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    let words = first.dev().set_recovery().unwrap().to_string();
    first.dev().recovery_shown().unwrap();
    let mut devices = vec![first];
    for (name, adult) in others {
        let text = devices[0].dev().invite(*adult).unwrap().to_text();
        let mut d = sim.device(name);
        d.dev().join(&text, name, None.into()).unwrap();
        devices.push(d);
    }
    let mut refs: Vec<&mut SimDevice> = devices.iter_mut().collect();
    settle(&mut refs);
    agree(&mut refs);
    (devices, words)
}

/// A to-do added on `d`, by Sam.
pub fn add_todo(d: &mut SimDevice, title: &str) -> RowId {
    save(
        d,
        sam_p(),
        Kind::Add,
        vec![Write::add("todo", [("title", t(title))])],
    )
    .ids[0]
        .clone()
}

pub fn rename(
    d: &mut SimDevice,
    who: RowId,
    todo: &RowId,
    title: &str,
) -> homefellow_protocol::EntryId {
    save(
        d,
        who,
        Kind::Edit,
        vec![Write::set("todo", todo.clone(), [("title", t(title))])],
    )
    .entry
    .expect("a change")
    .id
}

/// Hides from `d` the bundles it sent itself at the end of what it collects, as if it never learned they
/// arrived (no gap is made: they're the newest items).
pub fn hide_own_bundles(d: &mut SimDevice) {
    let me = d.dev().device_id().unwrap();
    d.wire.set_tamper(Some(Box::new(move |c: &mut homefellow_protocol::mailbox::Collected| {
        while matches!(c.items.last(), Some(homefellow_protocol::mailbox::Delivery { item: homefellow_protocol::mailbox::DeliveryItem::Bundle { bundle }, .. }) if bundle.device == me) {
            c.items.pop();
            c.more = false;
        }
    })));
}

/// Whether every device holds exactly the same.
pub fn same(devices: &mut [&mut SimDevice]) -> bool {
    let a = devices[0].snapshot();
    devices.iter_mut().skip(1).all(|d| d.snapshot() == a)
}
