//! Interruptions, ported from the review of package F: secure storage that fails at each write (as if the
//! app were killed just there), and every request cut after each count and the device restarted.

use crate::common::*;
use homefellow_core::{
    Device, KeyItem, KeyStore, KeyStoreError, MemoryKeyStore, Status, Stop, StoreOptions,
    SyncError, Who, Write,
};
use homefellow_protocol::*;
use homefellow_sim::{is_offline, Sim, SimDevice};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use zeroize::Zeroizing;

/// Secure storage whose n-th write fails once: the device stops there, as if killed just before that write.
struct Flaky {
    inner: MemoryKeyStore,
    left: Arc<AtomicI64>,
}
impl Flaky {
    fn hit(&self) -> Result<(), KeyStoreError> {
        if self.left.fetch_sub(1, Ordering::SeqCst) == 0 {
            Err(KeyStoreError::Io(std::io::ErrorKind::Other))
        } else {
            Ok(())
        }
    }
}
impl KeyStore for Flaky {
    fn get(&self, i: KeyItem) -> Result<Option<Zeroizing<Vec<u8>>>, KeyStoreError> {
        self.inner.get(i)
    }
    fn put(&mut self, i: KeyItem, b: &[u8]) -> Result<(), KeyStoreError> {
        self.hit()?;
        self.inner.put(i, b)
    }
    fn delete(&mut self, i: KeyItem) -> Result<(), KeyStoreError> {
        self.hit()?;
        self.inner.delete(i)
    }
}

struct Raw {
    path: std::path::PathBuf,
    keys: MemoryKeyStore,
    left: Arc<AtomicI64>,
    clock: Arc<AtomicI64>,
    wire: Arc<homefellow_sim::Wire>,
    restarts: usize,
}
impl Raw {
    fn new(sim: &mut Sim, name: &str, fail_at: i64) -> Raw {
        let d = sim.device(name);
        let mut path = d.path.clone();
        path.set_extension("raw.sqlite");
        Raw {
            path,
            keys: MemoryKeyStore::new(),
            left: Arc::new(AtomicI64::new(fail_at)),
            clock: Arc::new(AtomicI64::new(sim.now().as_millis())),
            wire: d.wire.clone(),
            restarts: 0,
        }
    }
    fn open(&self) -> Device {
        let c = self.clock.clone();
        let o = StoreOptions {
            rules_version: homefellow_protocol::RULES_VERSION,
            now: Arc::new(move || Moment::from_millis(c.load(Ordering::SeqCst)).unwrap()),
        };
        Device::open(
            &self.path,
            o,
            Box::new(Flaky {
                inner: self.keys.clone(),
                left: self.left.clone(),
            }),
            homefellow_core::fixed_mailbox(self.wire.clone()),
        )
        .expect("opens")
    }
    /// Runs `op` on a freshly opened device until it succeeds; each failure is a restart.
    fn until_ok<T>(
        &mut self,
        sim: &Sim,
        mut op: impl FnMut(&mut Device) -> Result<T, SyncError>,
    ) -> T {
        for _ in 0..30 {
            self.clock.store(sim.now().as_millis(), Ordering::SeqCst);
            let mut d = self.open();
            match op(&mut d) {
                Ok(t) => return t,
                Err(SyncError::WaitUntil(u)) => {
                    sim.advance(u.as_millis() - sim.now().as_millis() + 1)
                }
                Err(e) => {
                    eprintln!("    interrupted: {e}");
                    self.restarts += 1;
                }
            }
        }
        panic!("never got through");
    }
}

fn join_or_sync(d: &mut Device, text: &str) -> Result<(), SyncError> {
    match d.status()? {
        Status::Member { .. } => {
            let r = d.sync()?;
            assert!(r.stopped.is_none(), "{:?}", r.stopped);
            Ok(())
        }
        _ => d.join(text, "raw", None.into()).map(|_| ()),
    }
}

#[test]
fn join_stopped_at_each_secure_storage_write() {
    for k in 0..6 {
        let mut sim = Sim::new(40 + k as u64, 2);
        let (mut d, _) = family(&mut sim, &[]);
        let sam = &mut d[0];
        let todo = add_todo(sam, "Vet");
        settle(&mut [sam]);
        let text = sam.dev().invite(true).unwrap().to_text();
        let mut x = Raw::new(&mut sim, "x", k);
        x.until_ok(&sim, |d| join_or_sync(d, &text));
        // Joined: the stop being tested is behind it. Later writes (the recovery key shared to this adult's
        // device by Sam's, formats section 9) aren't stopped.
        x.left.store(-1, Ordering::SeqCst);
        let mut dev = x.open();
        dev.store_mut()
            .save(
                Who::person(jo_p()),
                Kind::Edit,
                vec![Write::set("todo", todo.clone(), [("title", t("from x"))])],
            )
            .unwrap();
        let r = dev.sync().unwrap();
        assert!(r.stopped.is_none());
        settle(&mut [sam]);
        let r = dev.sync().unwrap();
        assert!(r.stopped.is_none(), "{:?}", r);
        assert!(
            dev.store().snapshot().unwrap() == sam.snapshot(),
            "k={k}: differ"
        );
        assert_eq!(title(sam, &todo).as_deref(), Some("from x"));
    }
}

#[test]
fn a_member_stopped_at_each_secure_storage_write_while_taking_a_removal() {
    for k in 0..4 {
        let mut sim = Sim::new(50 + k as u64, 2);
        let (mut d, _) = family(&mut sim, &[("eli", false)]);
        let [sam, eli] = &mut d[..] else {
            unreachable!()
        };
        let todo = add_todo(sam, "Vet");
        settle(&mut [sam, eli]);
        let text = sam.dev().invite(true).unwrap().to_text();
        let mut x = Raw::new(&mut sim, "x", -1);
        x.until_ok(&sim, |d| join_or_sync(d, &text));
        settle(&mut [sam, eli]);
        // x has an unsent change; sam removes eli; x comes back and is stopped at write k.
        {
            let mut dev = x.open();
            dev.store_mut()
                .save(
                    Who::person(jo_p()),
                    Kind::Edit,
                    vec![Write::set(
                        "todo",
                        todo.clone(),
                        [("title", t("x offline"))],
                    )],
                )
                .unwrap();
        }
        let eli_id = eli.dev().device_id().unwrap();
        sam.dev().remove_device(eli_id, Some(sam_p())).unwrap();
        x.left.store(k, Ordering::SeqCst);
        x.until_ok(&sim, |d| {
            let r = d.sync()?;
            assert!(r.stopped.is_none(), "{:?}", r);
            Ok(())
        });
        settle(&mut [sam]);
        let mut dev = x.open();
        let r = dev.sync().unwrap();
        assert!(r.stopped.is_none());
        assert_eq!(dev.key_numbers().unwrap(), vec![1, 2]);
        assert!(
            dev.store().snapshot().unwrap() == sam.snapshot(),
            "k={k}: differ"
        );
        assert_eq!(title(sam, &todo).as_deref(), Some("x offline"));
    }
}

#[test]
fn recover_stopped_at_each_secure_storage_write_after_several_key_changes() {
    for k in -1..10 {
        let mut sim = Sim::new(60 + (k + 1) as u64, 2);
        let (mut d, words) = family(&mut sim, &[("jo", true), ("eli", false), ("nora", false)]);
        let [sam, jo, eli, nora] = &mut d[..] else {
            unreachable!()
        };
        let todo = add_todo(sam, "Vet");
        settle(&mut [sam, jo, eli, nora]);
        let (e, n) = (
            eli.dev().device_id().unwrap(),
            nora.dev().device_id().unwrap(),
        );
        sam.dev().remove_device(e, Some(sam_p())).unwrap();
        rename(jo, jo_p(), &todo, "under key 2");
        settle(&mut [sam, jo]);
        jo.dev().remove_device(n, Some(jo_p())).unwrap();
        rename(sam, sam_p(), &todo, "under key 3");
        settle(&mut [sam, jo]);
        let mut x = Raw::new(&mut sim, "found", k);
        x.until_ok(&sim, |d| match d.status()? {
            Status::Member { .. } => {
                let r = d.sync()?;
                if r.stopped.is_some() {
                    eprintln!("    stopped {:?}", r.stopped);
                    return Err(SyncError::TooManyRounds);
                }
                Ok(())
            }
            _ => d
                .recover(ADDRESS, &words, "found", None.into())
                .map(|r| assert!(r.stopped.is_none(), "{:?}", r.stopped)),
        });
        x.left.store(-1, Ordering::SeqCst);
        settle(&mut [sam, jo]);
        let mut dev = x.open();
        let r = dev.sync().unwrap();
        assert!(r.stopped.is_none(), "{:?}", r);
        assert_eq!(dev.key_numbers().unwrap(), vec![1, 2, 3], "k={k}");
        dev.store_mut()
            .save(
                Who::person(sam_p()),
                Kind::Edit,
                vec![Write::set(
                    "todo",
                    todo.clone(),
                    [("title", t("from the recovered phone"))],
                )],
            )
            .unwrap();
        let r = dev.sync().unwrap();
        assert!(r.stopped.is_none() && !r.sent.is_empty(), "k={k} {:?}", r);
        settle(&mut [sam, jo]);
        let r = dev.sync().unwrap();
        assert!(r.stopped.is_none());
        assert!(
            dev.store().snapshot().unwrap() == sam.snapshot(),
            "k={k}: differ"
        );
        assert_eq!(
            title(jo, &todo).as_deref(),
            Some("from the recovered phone")
        );
        assert!(
            x.keys.get(KeyItem::RecoveryCodeInUse).unwrap().is_none(),
            "k={k}: the words are still kept"
        );
    }
}

fn op_under_budget(name: &str, max: usize, mut f: impl FnMut(&mut Sim, usize) -> bool) {
    let mut bad = vec![];
    for b in 0..max {
        let mut sim = Sim::new(900 + b as u64, 2);
        if !f(&mut sim, b) {
            bad.push(b);
        }
    }
    eprintln!(
        "RESULT budget sweep {name}: {} budgets, failures at {:?}",
        max, bad
    );
    assert!(bad.is_empty());
}
fn until(d: &mut SimDevice, mut op: impl FnMut(&mut SimDevice) -> Result<(), SyncError>) {
    for _ in 0..50 {
        match op(d) {
            Ok(()) => return,
            Err(e) if is_offline(&e) => {}
            Err(e) => panic!("{}: {e}", d.name),
        }
    }
    panic!("never");
}

#[test]
fn every_request_cut_then_restart() {
    // remove, with the remover cut after b requests and restarted
    op_under_budget("remove", 14, |sim, b| {
        let (mut d, _) = family(sim, &[("jo", true), ("eli", false)]);
        let [sam, jo, eli] = &mut d[..] else {
            unreachable!()
        };
        let todo = add_todo(sam, "Vet");
        settle(&mut [sam, jo, eli]);
        jo.wire.set_offline(true);
        rename(jo, jo_p(), &todo, "jo offline");
        rename(sam, sam_p(), &todo, "sam before");
        let e = eli.dev().device_id().unwrap();
        sam.wire.set_budget(Some(b));
        let _ = sam.dev().remove_device(e, Some(sam_p()));
        sam.restart();
        sam.wire.set_budget(None);
        sam.wire.set_offline(false);
        until(sam, |s| s.dev().remove_device(e, Some(sam_p())).map(|_| ()));
        jo.wire.set_offline(false);
        // jo cut too
        jo.wire.set_budget(Some(b));
        let _ = jo.dev().sync();
        jo.restart();
        jo.wire.set_budget(None);
        jo.wire.set_offline(false);
        settle(&mut [sam, jo]);
        let ok = same(&mut [sam, jo])
            && sam.dev().key_numbers().unwrap() == vec![1, 2]
            && jo.dev().key_numbers().unwrap() == vec![1, 2]
            && sam.dev().store().rows("device", true).unwrap().len() == 3;
        let entries = |d: &mut SimDevice| {
            d.dev()
                .store()
                .progress()
                .unwrap()
                .values()
                .map(|p| format!("{p:?}"))
                .collect::<Vec<_>>()
        };
        ok && entries(sam) == entries(jo)
    });
    // join, cut after b requests
    op_under_budget("join", 10, |sim, b| {
        let (mut d, _) = family(sim, &[]);
        let sam = &mut d[0];
        add_todo(sam, "Vet");
        settle(&mut [sam]);
        let text = sam.dev().invite(true).unwrap().to_text();
        let mut jo = sim.device("jo");
        jo.wire.set_budget(Some(b));
        let _ = jo.dev().join(&text, "jo", None.into());
        jo.restart();
        jo.wire.set_budget(None);
        jo.wire.set_offline(false);
        if !matches!(jo.status(), Status::Member { .. }) {
            until(&mut jo, |j| {
                j.dev().join(&text, "jo", None.into()).map(|_| ())
            });
        }
        settle(&mut [sam, &mut jo]);
        same(&mut [sam, &mut jo]) && sam.dev().store().rows("device", false).unwrap().len() == 2
    });
    // recover, cut after b requests
    op_under_budget("recover", 12, |sim, b| {
        let (mut d, words) = family(sim, &[("eli", false)]);
        let [sam, eli] = &mut d[..] else {
            unreachable!()
        };
        add_todo(sam, "Vet");
        let e = eli.dev().device_id().unwrap();
        sam.dev().remove_device(e, Some(sam_p())).unwrap();
        add_todo(sam, "Under key 2");
        settle(&mut [sam]);
        let mut f = sim.device("found");
        f.wire.set_budget(Some(b));
        let _ = f.dev().recover(ADDRESS, &words, "found", None.into());
        f.restart();
        f.wire.set_budget(None);
        f.wire.set_offline(false);
        for _ in 0..20 {
            if matches!(f.status(), Status::Member { .. }) {
                break;
            }
            match f.dev().recover(ADDRESS, &words, "found", None.into()) {
                Ok(_) => break,
                Err(SyncError::WaitUntil(u)) => {
                    sim.advance(u.as_millis() - sim.now().as_millis() + 1)
                }
                Err(e) if is_offline(&e) => {}
                Err(e) => {
                    eprintln!("recover b={b}: {e}");
                    return false;
                }
            }
        }
        let r = f.settle(50);
        if !matches!(&r, Ok(r) if r.stopped.is_none()) {
            eprintln!(
                "recover b={b}: settle {:?}",
                r.map(|r| (r.stopped, r.events)).map_err(|e| e.to_string())
            );
            return false;
        }
        add_todo(&mut f, "from found");
        settle(&mut [sam, &mut f]);
        let _ = Stop::Offline;
        same(&mut [sam, &mut f]) && f.dev().key_numbers().unwrap() == vec![1, 2]
    });
}
