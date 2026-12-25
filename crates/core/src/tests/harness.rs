//! Several devices in temporary files, and a stand-in mailbox that numbers and stamps what each sends and
//! hands it to the others, in whatever order a test likes.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use homefellow_protocol::{Entry, Kind, Moment, Received, RowId, Value};

use crate::{Incoming, Outcome, Row, Saved, Store, StoreOptions, Who, Write};

/// A small seeded random source (SplitMix64), so a failing history can be replayed from its seed.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A number below `n` (`n` > 0).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> Option<&'a T> {
        if v.is_empty() {
            None
        } else {
            Some(&v[self.below(v.len())])
        }
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// The Riveras: Sam, Jo and Eli, with fixed entity ids.
pub fn sam() -> RowId {
    RowId::from_bytes([0x5a; 16])
}
pub fn jo() -> RowId {
    RowId::from_bytes([0x70; 16])
}
pub fn eli() -> RowId {
    RowId::from_bytes([0xe1; 16])
}

/// 2026-12-02T19:10:00.000Z, when every test world starts.
pub const START: i64 = 1_796_238_600_000;

/// One device: a store whose clock is the world's time plus its own offset.
pub struct Device {
    pub store: Store,
    pub offset: Arc<AtomicI64>,
    pub path: std::path::PathBuf,
    pub person: RowId,
}

/// Devices, the true time, and the mailbox's numbered, stamped entries.
pub struct World {
    pub dir: tempfile::TempDir,
    pub time: Arc<AtomicI64>,
    pub devices: Vec<Device>,
    /// Everything the mailbox holds, in its order.
    pub mailbox: Vec<Incoming>,
    next_bundle: u64,
}

impl World {
    pub fn new(people: &[RowId]) -> World {
        World::with_versions(people, &vec![1; people.len()])
    }

    /// Devices that know the given versions of the rules.
    pub fn with_versions(people: &[RowId], versions: &[u32]) -> World {
        let dir = test_dir();
        let time = Arc::new(AtomicI64::new(START));
        let mut w = World {
            dir,
            time,
            devices: Vec::new(),
            mailbox: Vec::new(),
            next_bundle: 1,
        };
        for (i, p) in people.iter().enumerate() {
            w.add_device(p.clone(), versions[i]);
        }
        w
    }

    pub fn add_device(&mut self, person: RowId, rules_version: u32) -> usize {
        let i = self.devices.len();
        let path = self.dir.path().join(format!("device-{i}.sqlite"));
        let offset = Arc::new(AtomicI64::new(0));
        let store = Store::open(&path, self.options(&offset, rules_version)).unwrap();
        self.devices.push(Device {
            store,
            offset,
            path,
            person,
        });
        i
    }

    pub fn options(&self, offset: &Arc<AtomicI64>, rules_version: u32) -> StoreOptions {
        let (time, offset) = (self.time.clone(), offset.clone());
        StoreOptions {
            rules_version,
            now: Arc::new(move || {
                Moment::from_millis(time.load(Ordering::SeqCst) + offset.load(Ordering::SeqCst))
                    .unwrap()
            }),
        }
    }

    /// Closes a device's store and opens it again.
    pub fn restart(&mut self, d: usize, rules_version: u32) {
        let opts = self.options(&self.devices[d].offset, rules_version);
        // Close first, as an app being killed would, then open the same file.
        let Device {
            store,
            offset,
            path,
            person,
        } = self.devices.remove(d);
        drop(store);
        let store = Store::open(&path, opts).unwrap();
        self.devices.insert(
            d,
            Device {
                store,
                offset,
                path,
                person,
            },
        );
    }

    pub fn advance(&mut self, ms: i64) {
        self.time.fetch_add(ms, Ordering::SeqCst);
    }

    pub fn now(&self) -> Moment {
        Moment::from_millis(self.time.load(Ordering::SeqCst)).unwrap()
    }

    pub fn store(&mut self, d: usize) -> &mut Store {
        &mut self.devices[d].store
    }

    /// A save by the device's person.
    pub fn save(&mut self, d: usize, kind: Kind, writes: Vec<Write>) -> Saved {
        let who = Who::person(self.devices[d].person.clone());
        self.devices[d].store.save(who, kind, writes).unwrap()
    }

    /// Sends a device's unsent entries as one bundle: the mailbox numbers and stamps it.
    pub fn send(&mut self, d: usize) {
        let unsent = self.devices[d].store.unsent().unwrap();
        if unsent.is_empty() {
            return;
        }
        let (number, stamp) = (self.next_bundle, self.now());
        self.next_bundle += 1;
        let ids: Vec<_> = unsent.iter().map(|e| e.id).collect();
        for e in unsent {
            self.mailbox.push(Incoming {
                entry: Received::Known(e),
                mailbox_number: number,
                stamp,
            });
        }
        let store = &mut self.devices[d].store;
        store.stamped(&ids, stamp, number).unwrap();
        store.mark_sent(&ids).unwrap();
    }

    /// Hands a device everything in the mailbox, in the mailbox's order.
    pub fn collect(&mut self, d: usize) {
        let all = self.mailbox.clone();
        deliver(&mut self.devices[d].store, &all);
    }

    /// Every device sends, then every device collects.
    pub fn sync(&mut self) {
        for d in 0..self.devices.len() {
            self.send(d);
        }
        for d in 0..self.devices.len() {
            self.collect(d);
        }
    }

    /// Asserts every device holds the same, and the same as a rebuild of its own record.
    pub fn assert_converged(&self) {
        let first = self.devices[0].store.snapshot().unwrap();
        for (i, d) in self.devices.iter().enumerate() {
            let snap = d.store.snapshot().unwrap();
            assert!(
                snap == first,
                "device {i} differs from device 0 in {:?}",
                snap.differences(&first)
            );
            let rebuilt = d
                .store
                .rebuild(
                    self.dir
                        .path()
                        .join(format!("rebuild-{i}-{}.sqlite", rand_suffix())),
                )
                .unwrap();
            let r = rebuilt.snapshot().unwrap();
            assert!(
                r == snap,
                "device {i} differs from its rebuild in {:?}",
                r.differences(&snap)
            );
        }
    }

    pub fn row(&self, d: usize, table: &str, id: &RowId) -> Option<Row> {
        self.devices[d].store.row(table, id).unwrap()
    }
}

fn rand_suffix() -> String {
    RowId::random().to_text()
}

/// Receives entries, failing the test on any refusal.
pub fn deliver(store: &mut Store, entries: &[Incoming]) -> Vec<Outcome> {
    store
        .receive(entries)
        .into_iter()
        .map(|r| r.unwrap())
        .collect()
}

/// A column's text, if the row is there.
pub fn text_of(row: &Option<Row>, column: &str) -> Option<String> {
    row.as_ref()
        .and_then(|r| r.get(column).as_text().map(str::to_owned))
}

pub fn t(s: &str) -> Value {
    Value::text(s)
}

/// The entry a save made, which a test expects to exist.
pub fn made(s: Saved) -> Entry {
    s.entry.expect("the save changed something")
}

/// A temporary folder for test stores: in memory where the machine has one (`/dev/shm`), since saves are
/// written with a full sync and the tests make thousands of them; on disk otherwise.
pub fn test_dir() -> tempfile::TempDir {
    let shm = std::path::Path::new("/dev/shm");
    if shm.is_dir() {
        if let Ok(d) = tempfile::tempdir_in(shm) {
            return d;
        }
    }
    tempfile::tempdir().unwrap()
}
