//! The mailbox as a server: a restart on the same file, a failure injected inside a request's transaction,
//! and hostile HTTP.

mod common;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use common::*;
use homefellow_mailbox::{
    Config, MailboxService, ManualClock, MemoryStorage, SqliteStorage, Storage, WallClock,
};
use homefellow_mailbox::{
    FileMeta, HouseholdState, ItemHead, NonceState, Page, QueueState, StorageError, StoreResult,
    StoredBundle, StoredCopy, StoredInvite, StoredItem, Tx,
};
use homefellow_protocol::keys::{FileAddress, SealedHouseholdKey, TicketHash};
use homefellow_protocol::mailbox::*;
use homefellow_protocol::*;

#[test]
fn a_restart_loses_and_renumbers_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mailbox.db");
    let clock = Arc::new(ManualClock::new(t0()));
    let (server, client) = serve(
        SqliteStorage::open(&path).unwrap(),
        clock.clone(),
        Config::default(),
    );
    let mut f = Family::start_on(Harness {
        mailbox: Box::new(client),
        clock: clock.clone(),
        server: Some(server),
        dir: None,
    });
    let mut jo = f.add(&f.sam, true);
    let eli = f.add(&f.sam, false);
    f.send(&mut jo, 3).unwrap();
    let mut sam = f.sam.twin();
    f.remove(&mut sam, eli.id).unwrap();
    jo.take_keys(&f.collect_keys(&jo).unwrap());
    let last = f.send(&mut jo, 1).unwrap();
    let photo = b"the Honda's registration".to_vec();
    let id = RowId::file(&photo);
    let address = jo.ring.file_address(&id).unwrap();
    let put = PutFile {
        household: f.household,
        address,
        file: SealedFile::seal(&photo, &id, jo.ring.current().unwrap()),
    };
    f.h.mailbox.put_file(&jo.authed(put, f.now())).unwrap();
    let before = (
        f.collect_all(&jo),
        f.list(&jo),
        f.collect_keys(&jo).unwrap(),
    );

    f.h.server.take().unwrap().stop();
    let (server, client) = serve(
        SqliteStorage::open(&path).unwrap(),
        clock.clone(),
        Config::default(),
    );
    f.h.mailbox = Box::new(client);
    f.h.server = Some(server);

    let after = (
        f.collect_all(&jo),
        f.list(&jo),
        f.collect_keys(&jo).unwrap(),
    );
    assert_eq!(before, after);
    let got =
        f.h.mailbox
            .get_file(&jo.authed(
                GetFile {
                    household: f.household,
                    address,
                },
                f.now(),
            ))
            .unwrap();
    assert_eq!(&got.open(&id, &jo.ring).unwrap()[..], &photo[..]);
    // The count carries on, and a resend from before the restart still gets its old number.
    let next = f.send(&mut jo, 1).unwrap();
    assert_eq!(next.number, last.number + 1);
    // Nonces survive too: a request seen before the restart is still refused.
    let req = jo.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    );
    f.h.mailbox.read_members(&req).unwrap();
    f.h.server.take().unwrap().stop();
    let (server, client) = serve(
        SqliteStorage::open(&path).unwrap(),
        clock,
        Config::default(),
    );
    f.h.mailbox = Box::new(client);
    f.h.server = Some(server);
    assert!(matches!(
        f.h.mailbox.read_members(&req),
        Err(MailboxError::StaleRequest { .. })
    ));
}

/// How an injected failure shows itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Failure {
    Error,
    Panic,
}

/// A storage that fails on the n-th write after it is armed, then works again.
struct Flaky<S> {
    inner: S,
    fail_at: Arc<AtomicUsize>,
    how: Failure,
}

struct Failing<'a> {
    tx: &'a mut dyn Tx,
    fail_at: &'a AtomicUsize,
    how: Failure,
}

impl Failing<'_> {
    fn write(&self) -> StoreResult<()> {
        match self.fail_at.load(Ordering::SeqCst) {
            0 => Ok(()),
            1 => {
                self.fail_at.store(0, Ordering::SeqCst);
                match self.how {
                    Failure::Error => Err(StorageError("injected".into())),
                    Failure::Panic => panic!("injected"),
                }
            }
            n => {
                self.fail_at.store(n - 1, Ordering::SeqCst);
                Ok(())
            }
        }
    }
}

impl Tx for Failing<'_> {
    fn household(&mut self, id: &HouseholdId) -> StoreResult<Option<HouseholdState>> {
        self.tx.household(id)
    }
    fn put_household(&mut self, state: &HouseholdState) -> StoreResult<()> {
        self.write()?;
        self.tx.put_household(state)
    }
    fn household_count(&mut self) -> StoreResult<u64> {
        self.tx.household_count()
    }
    fn append(&mut self, household: &HouseholdId, item: &StoredItem) -> StoreResult<()> {
        self.write()?;
        self.tx.append(household, item)
    }
    fn items_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        self.tx.items_after(household, after, max_items, max_bytes)
    }
    fn bundle_by_first(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        first: u64,
    ) -> StoreResult<Option<StoredBundle>> {
        self.tx.bundle_by_first(household, device, first)
    }
    fn put_invite(&mut self, ticket: &TicketHash, invite: &StoredInvite) -> StoreResult<()> {
        self.write()?;
        self.tx.put_invite(ticket, invite)
    }
    fn invite(&mut self, ticket: &TicketHash) -> StoreResult<Option<StoredInvite>> {
        self.tx.invite(ticket)
    }
    fn invites_of(&mut self, household: &HouseholdId) -> StoreResult<Vec<TicketHash>> {
        self.tx.invites_of(household)
    }
    fn delete_invite(&mut self, ticket: &TicketHash) -> StoreResult<()> {
        self.write()?;
        self.tx.delete_invite(ticket)
    }
    fn add_sealed_key(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        key: &SealedHouseholdKey,
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.add_sealed_key(household, device, key)
    }
    fn sealed_keys(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
    ) -> StoreResult<Vec<SealedHouseholdKey>> {
        self.tx.sealed_keys(household, device)
    }
    fn put_file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        file: &SealedFile,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.put_file(household, address, file, meta)
    }
    fn file(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<SealedFile>> {
        self.tx.file(household, address)
    }
    fn set_wake(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        address: &str,
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.set_wake(household, device, address)
    }
    fn recovery_owner(&mut self, ticket: &TicketHash) -> StoreResult<Option<HouseholdId>> {
        self.tx.recovery_owner(ticket)
    }
    fn set_recovery_owner(
        &mut self,
        ticket: &TicketHash,
        household: Option<&HouseholdId>,
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.set_recovery_owner(ticket, household)
    }
    fn nonces(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<NonceState> {
        self.tx.nonces(household, device)
    }
    fn put_nonces(
        &mut self,
        household: &HouseholdId,
        device: &DeviceId,
        state: &NonceState,
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.put_nonces(household, device, state)
    }
    fn queue(&mut self, household: &HouseholdId) -> StoreResult<Option<QueueState>> {
        self.tx.queue(household)
    }
    fn put_queue(&mut self, household: &HouseholdId, queue: &QueueState) -> StoreResult<()> {
        self.write()?;
        self.tx.put_queue(household, queue)
    }
    fn bundle_heads(
        &mut self,
        household: &HouseholdId,
        after: u64,
        limit: usize,
    ) -> StoreResult<Vec<ItemHead>> {
        self.tx.bundle_heads(household, after, limit)
    }
    fn drop_item(&mut self, household: &HouseholdId, number: u64) -> StoreResult<()> {
        self.write()?;
        self.tx.drop_item(household, number)
    }
    fn membership_after(
        &mut self,
        household: &HouseholdId,
        after: u64,
        max_items: usize,
        max_bytes: u64,
    ) -> StoreResult<Page> {
        self.tx
            .membership_after(household, after, max_items, max_bytes)
    }
    fn file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
    ) -> StoreResult<Option<FileMeta>> {
        self.tx.file_meta(household, address)
    }
    fn put_file_meta(
        &mut self,
        household: &HouseholdId,
        address: &FileAddress,
        meta: &FileMeta,
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.put_file_meta(household, address, meta)
    }
    fn files_after(
        &mut self,
        household: &HouseholdId,
        after: Option<&FileAddress>,
        limit: usize,
    ) -> StoreResult<Vec<(FileAddress, FileMeta)>> {
        self.tx.files_after(household, after, limit)
    }
    fn drop_file(&mut self, household: &HouseholdId, address: &FileAddress) -> StoreResult<()> {
        self.write()?;
        self.tx.drop_file(household, address)
    }
    fn copies(&mut self, household: &HouseholdId) -> StoreResult<Vec<(String, StoredCopy)>> {
        self.tx.copies(household)
    }
    fn put_copy(
        &mut self,
        household: &HouseholdId,
        id: &str,
        copy: &StoredCopy,
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.put_copy(household, id, copy)
    }
    fn delete_copy(&mut self, household: &HouseholdId, id: &str) -> StoreResult<()> {
        self.write()?;
        self.tx.delete_copy(household, id)
    }
    fn copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
    ) -> StoreResult<Option<Vec<u8>>> {
        self.tx.copy_part(household, id, index)
    }
    fn put_copy_part(
        &mut self,
        household: &HouseholdId,
        id: &str,
        index: u32,
        part: &[u8],
    ) -> StoreResult<()> {
        self.write()?;
        self.tx.put_copy_part(household, id, index, part)
    }
    fn wakes(&mut self, household: &HouseholdId) -> StoreResult<Vec<(DeviceId, String)>> {
        self.tx.wakes(household)
    }
    fn clear_wake(&mut self, household: &HouseholdId, device: &DeviceId) -> StoreResult<()> {
        self.write()?;
        self.tx.clear_wake(household, device)
    }
    fn households_after(
        &mut self,
        after: Option<&HouseholdId>,
        limit: usize,
    ) -> StoreResult<Vec<HouseholdId>> {
        self.tx.households_after(after, limit)
    }
}

impl<S: Storage> Storage for Flaky<S> {
    fn transact<T>(
        &mut self,
        f: &mut dyn FnMut(&mut dyn Tx) -> Result<T, MailboxError>,
    ) -> Result<T, MailboxError> {
        let (fail_at, how) = (self.fail_at.clone(), self.how);
        self.inner.transact(&mut |tx| {
            f(&mut Failing {
                tx,
                fail_at: &fail_at,
                how,
            })
        })
    }
}

/// Every row of every table but the nonces, which a refused request may legitimately add to.
fn dump(path: &Path) -> Vec<String> {
    let conn = rusqlite::Connection::open(path).unwrap();
    let mut out = Vec::new();
    for table in [
        "household",
        "item",
        "invite",
        "sealed_key",
        "file",
        "wake",
        "recovery",
        "queue",
        "copy",
        "copy_part",
    ] {
        let mut stmt = conn
            .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
            .unwrap();
        let n = stmt.column_count();
        let rows = stmt
            .query_map([], |r| {
                (0..n)
                    .map(|i| {
                        r.get::<_, rusqlite::types::Value>(i)
                            .map(|v| format!("{v:?}"))
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .unwrap();
        for row in rows {
            out.push(format!("{table}: {}", row.unwrap().join(" | ")));
        }
    }
    out
}

struct Crashing {
    f: Family,
    fail_at: Arc<AtomicUsize>,
    file: Option<PathBuf>,
}

impl Crashing {
    fn new(sqlite: bool, how: Failure) -> Crashing {
        let clock = Arc::new(ManualClock::new(t0()));
        let fail_at = Arc::new(AtomicUsize::new(0));
        let config = Config {
            recovery_attempts_per_window: 1000,
            ..Config::default()
        };
        let (mailbox, dir, file): (Box<dyn Mailbox + Send + Sync>, _, _) = if sqlite {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("mailbox.db");
            let inner = SqliteStorage::open(&file).unwrap();
            let storage = Flaky {
                inner,
                fail_at: fail_at.clone(),
                how,
            };
            (
                Box::new(MailboxService::new(storage, clock.clone(), config)),
                Some(dir),
                Some(file),
            )
        } else {
            let storage = Flaky {
                inner: MemoryStorage::new(),
                fail_at: fail_at.clone(),
                how,
            };
            (
                Box::new(MailboxService::new(storage, clock.clone(), config)),
                None,
                None,
            )
        };
        let f = Family::start_on(Harness {
            mailbox,
            clock,
            server: None,
            dir,
        });
        Crashing { f, fail_at, file }
    }

    fn snapshot(&self, who: &Device) -> String {
        let f = &self.f;
        let mut s = format!(
            "{:?}\n{:?}\n{:?}",
            f.collect_all(who),
            f.list(who),
            f.collect_keys(who)
        );
        if let Some(path) = &self.file {
            s.push_str(&dump(path).join("\n"));
        }
        s
    }

    /// Runs `op`, failing it at its first write, then its second, and so on until it succeeds. Each failure
    /// must leave everything as it was.
    fn each_failure<T>(
        &self,
        who: &Device,
        mut op: impl FnMut(&Family) -> Result<T, MailboxError>,
    ) -> T {
        let mut before = self.snapshot(who);
        for k in 1.. {
            self.fail_at.store(k, Ordering::SeqCst);
            let got = std::panic::catch_unwind(AssertUnwindSafe(|| op(&self.f)));
            let armed = self.fail_at.swap(0, Ordering::SeqCst);
            match got {
                Ok(Ok(t)) => {
                    assert!(k > 2, "the request made too few writes to test");
                    assert_ne!(armed, 0, "the request succeeded although a write failed");
                    return t;
                }
                Ok(Err(e)) => assert!(matches!(e, MailboxError::Transport { .. }), "{e:?}"),
                Err(_) => {}
            }
            assert_eq!(armed, 0, "the request failed without the injected failure");
            let after = self.snapshot(who);
            assert_eq!(after, before, "a failure at write {k} left a change behind");
            // Reading the snapshot made no change either, so it is the next attempt's starting point.
            before = after;
        }
        unreachable!()
    }
}

fn crash_inside_requests(sqlite: bool, how: Failure) {
    let c = Crashing::new(sqlite, how);
    let sam = c.f.sam.twin();
    let code = RecoveryCode::generate();
    c.each_failure(&sam, |f| f.set_recovery(&sam, &code));
    let (invite, _) = c.each_failure(&sam, |f| {
        let (code, r) = f.invite(&sam, true);
        r.map(|d| (code, d))
    });
    let mut jo = c.each_failure(&sam, |f| f.join(&invite)).0;
    // Jo's first signed request lets the kept welcome package go; it is a change of its own, made here so the
    // snapshots below compare only what each request does.
    c.f.list(&jo);
    c.each_failure(&sam, |f| {
        let mut j = jo.twin();
        let r = f.send(&mut j, 2);
        if r.is_ok() {
            jo.next = j.next;
        }
        r
    });
    let photo = b"Nora's school photo".to_vec();
    let id = RowId::file(&photo);
    c.each_failure(&sam, |f| {
        let put = PutFile {
            household: f.household,
            address: jo.ring.file_address(&id).unwrap(),
            file: SealedFile::seal(&photo, &id, jo.ring.current().unwrap()),
        };
        f.h.mailbox.put_file(&jo.authed(put, f.now()))
    });
    let (waiting, _) = c.f.invite(&sam, false);
    let eli = c.f.add(&sam, false);
    let mut s = sam.twin();
    c.each_failure(&sam, |f| {
        let mut by = sam.twin();
        let r = f.remove(&mut by, eli.id);
        s = by;
        r
    });
    assert_eq!(c.f.join(&waiting).err(), Some(MailboxError::UnknownTicket));
    c.each_failure(&s, |f| f.recover(&code));
    jo.take_keys(&c.f.collect_keys(&jo).unwrap());
    list_from_deliveries(c.f.household, &c.f.collect_all(&jo))
        .check_same(&c.f.list(&jo))
        .unwrap();
}

#[test]
fn a_failure_inside_a_request_leaves_no_half_made_change_in_memory() {
    crash_inside_requests(false, Failure::Error);
}

#[test]
fn a_failure_inside_a_request_leaves_no_half_made_change_in_sqlite() {
    crash_inside_requests(true, Failure::Error);
}

#[test]
fn a_panic_inside_a_request_leaves_no_half_made_change() {
    crash_inside_requests(true, Failure::Panic);
    crash_inside_requests(false, Failure::Panic);
}

/// Sends raw bytes to the server and returns the status and body.
fn raw(addr: std::net::SocketAddr, request: &[u8]) -> (u16, Vec<u8>) {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(request).unwrap();
    // Nothing more is coming, even where the headers promised more: the server mustn't wait for it.
    s.shutdown(std::net::Shutdown::Write).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out);
    let status = text
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| out[i + 4..].to_vec())
        .unwrap_or_default();
    (status, body)
}

fn post(path: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let mut r = format!("POST {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n", body.len()).into_bytes();
    r.extend_from_slice(body);
    r
}

#[test]
fn hostile_http_gets_typed_refusals_and_the_server_stays_up() {
    let clock = Arc::new(ManualClock::new(t0()));
    let config = Config {
        max_file_bytes: 1000,
        max_welcome_bytes: 1000,
        ..Config::default()
    };
    let service = Arc::new(MailboxService::new(
        MemoryStorage::new(),
        clock.clone(),
        config.clone(),
    ));
    let server = homefellow_mailbox::http::Server::start(
        std::net::TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        homefellow_mailbox::http::Logging::Off,
    )
    .unwrap();
    let addr = server.addr();
    let refusal = |(status, body): (u16, Vec<u8>)| -> (u16, MailboxError) {
        (
            status,
            serde_json::from_slice(&body)
                .unwrap_or_else(|_| panic!("not a typed refusal: {status} {body:?}")),
        )
    };
    let (s, e) = refusal(raw(
        addr,
        b"GET /v1/members HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
    ));
    assert!(s == 400 && matches!(e, MailboxError::BadRequest { .. }));
    let (s, e) = refusal(raw(addr, &post("/v1/nothing", "", b"{}")));
    assert_eq!(
        (s, e),
        (
            404,
            MailboxError::UnknownRequest {
                path: "/v1/nothing".into()
            }
        )
    );
    // A body over the limit, said up front or not.
    let limit = homefellow_mailbox::wire::body_limit("/v1/send", &config);
    let (s, e) = refusal(raw(
        addr,
        format!(
            "POST /v1/send HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            limit + 1
        )
        .as_bytes(),
    ));
    assert_eq!((s, e), (413, MailboxError::TooLarge { limit }));
    let paths = [
        "/v1/start",
        "/v1/join",
        "/v1/invite",
        "/v1/remove",
        "/v1/members",
        "/v1/keys",
        "/v1/send",
        "/v1/collect",
        "/v1/file/put",
        "/v1/file/get",
        "/v1/wake",
        "/v1/recovery/set",
        "/v1/recovery/lookup",
        "/v1/recovery/use",
    ];
    let household = HouseholdId::random();
    let bodies: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"{".to_vec(),
        b"null".to_vec(),
        b"[]".to_vec(),
        vec![0xff, 0xfe, 0x00],
        format!("{}{}", "[".repeat(10_000), "]".repeat(10_000)).into_bytes(),
        format!("{{\"household\":\"{household}\",\"after\":18446744073709551615}}").into_bytes(),
        format!("{{\"household\":\"{household}\",\"after\":-1}}").into_bytes(),
        format!("{{\"household\":\"{household}\",\"after\":1.5}}").into_bytes(),
        format!("{{\"household\":\"{household}\"}}").into_bytes(),
    ];
    let headers = [
        "",
        "Homefellow-Device: nope\r\nHomefellow-At: nope\r\nHomefellow-Nonce: nope\r\nHomefellow-Signature: nope\r\n",
        "Homefellow-Device: 7f3a0000000000000000000000000001\r\nHomefellow-At: 2026-12-02T19:10:44.031Z\r\nHomefellow-Nonce: 00000000000000000000000000000000\r\nHomefellow-Signature: AAAA\r\n",
    ];
    for path in paths {
        for body in &bodies {
            for h in headers {
                let (s, e) = refusal(raw(addr, &post(path, h, body)));
                assert!((400..500).contains(&s), "{path} {s} {e:?}");
            }
        }
    }
    // After all that, the one worker still answers a real request.
    let d = Device::new();
    let start = membership::Signed::sign_self(
        membership::Start {
            household,
            keys: d.keys(),
        },
        &d.sign,
    )
    .unwrap();
    let client = homefellow_mailbox_client::HttpMailbox::new(
        &format!("http://{addr}"),
        std::time::Duration::from_secs(5),
    );
    client.start(&start).unwrap();
    let after = client
        .collect(&d.authed(
            CollectAfter {
                household,
                after: 0,
                ack_through: None,
            },
            clock.now(),
        ))
        .unwrap();
    assert_eq!(after.items.len(), 1);
    // The client refuses an answer over its limit rather than reading it all.
    let small = homefellow_mailbox_client::HttpMailbox::new(
        &format!("http://{addr}"),
        std::time::Duration::from_secs(5),
    )
    .with_response_limit(10);
    let r = small.collect(&d.authed(
        CollectAfter {
            household,
            after: 0,
            ack_through: None,
        },
        clock.now(),
    ));
    assert!(matches!(r, Err(MailboxError::Transport { .. })));
    // Nobody listening: a transport error, not a hang or a panic.
    server.stop();
    let client = homefellow_mailbox_client::HttpMailbox::new(
        &format!("http://{addr}"),
        std::time::Duration::from_secs(5),
    );
    let r = client.collect(&d.authed(
        CollectAfter {
            household,
            after: 0,
            ack_through: None,
        },
        clock.now(),
    ));
    assert!(matches!(r, Err(MailboxError::Transport { .. })));
}

/// A step of pruning that fails at any of its writes, as an error or a panic, leaves every table as it was; the
/// step that finally succeeds drops what it should, and the bytes counted go down with it.
#[test]
fn pruning_stopped_at_any_write_leaves_the_household_whole() {
    for how in [Failure::Error, Failure::Panic] {
        let clock = Arc::new(ManualClock::new(t0()));
        let fail_at = Arc::new(AtomicUsize::new(0));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("mailbox.db");
        let config = Config {
            tidy_every_ms: 0,
            tidy_batch: 3,
            ..Config::default()
        };
        let storage = Flaky {
            inner: SqliteStorage::open(&file).unwrap(),
            fail_at: fail_at.clone(),
            how,
        };
        let mailbox: Box<dyn Mailbox + Send + Sync> =
            Box::new(MailboxService::new(storage, clock.clone(), config));
        let mut f = Family::start_on(Harness {
            mailbox,
            clock,
            server: None,
            dir: None,
        });
        let mut sam = f.sam.twin();
        for _ in 0..5 {
            f.send(&mut sam, 1).unwrap();
        }
        let photo = b"Biscuit at the park".to_vec();
        let id = RowId::file(&photo);
        let put = PutFile {
            household: f.household,
            address: sam.ring.file_address(&id).unwrap(),
            file: SealedFile::seal(&photo, &id, sam.ring.current().unwrap()),
        };
        f.h.mailbox.put_file(&sam.authed(put, f.now())).unwrap();
        f.h.mailbox
            .acknowledge(&sam.authed(
                Acknowledge {
                    household: f.household,
                    through: 6,
                },
                f.now(),
            ))
            .unwrap();
        f.h.clock.advance(DEFAULT_GRACE_MS);
        let before = dump(&file);
        for k in 1.. {
            fail_at.store(k, Ordering::SeqCst);
            let got = std::panic::catch_unwind(AssertUnwindSafe(|| {
                f.h.mailbox.read_members(&sam.authed(
                    ReadMembers {
                        household: f.household,
                    },
                    f.now(),
                ))
            }));
            let armed = fail_at.swap(0, Ordering::SeqCst);
            if matches!(got, Ok(Ok(_))) {
                assert_ne!(armed, 0, "succeeded although a write failed");
                assert!(k > 3, "the step made too few writes to test");
                break;
            }
            assert_eq!(armed, 0);
            assert_eq!(
                dump(&file),
                before,
                "a failure at write {k} left a change behind"
            );
        }
        // Three bundles went in that step (the batch), and the file.
        let held = match f.h.mailbox.collect(&sam.authed(
            CollectAfter {
                household: f.household,
                after: 0,
                ack_through: None,
            },
            f.now(),
        )) {
            Err(MailboxError::TooFarBehind { held_after, last }) => {
                assert!(held_after <= last);
                held_after
            }
            other => panic!("{other:?}"),
        };
        assert!(held >= 4, "{held}");
        let conn = rusqlite::Connection::open(&file).unwrap();
        let used: String = conn
            .query_row("SELECT state FROM household", [], |r| r.get(0))
            .unwrap();
        let used: HouseholdState = serde_json::from_str(&used).unwrap();
        let items: i64 = conn
            .query_row("SELECT COALESCE(SUM(size), 0) FROM item", [], |r| r.get(0))
            .unwrap();
        let files: i64 = conn
            .query_row("SELECT COALESCE(SUM(size), 0) FROM file", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            used.used_bytes as i64,
            items + files,
            "the bytes counted are the bytes held"
        );
        f.sam = sam;
    }
}

#[test]
fn maintenance_and_min_protocol_gates_answer_cleanly() {
    // 1. Maintenance mode returns 503 + Retry-After + Maintenance JSON before touching storage.
    let maint_cfg = Config {
        maintenance: true,
        maintenance_retry_after_secs: Some(120),
        ..Config::default()
    };
    let clock = Arc::new(ManualClock::new(t0()));
    let service = Arc::new(MailboxService::new(
        MemoryStorage::new(),
        clock.clone(),
        maint_cfg,
    ));
    let server = homefellow_mailbox::http::Server::start(
        std::net::TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        homefellow_mailbox::http::Logging::Off,
    )
    .unwrap();
    let addr = server.addr();
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(&post("/v1/start", "Homefellow-Protocol: 1\r\n", b"{}"))
        .unwrap();
    s.shutdown(std::net::Shutdown::Write).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let resp_text = String::from_utf8_lossy(&out);
    assert!(
        resp_text.contains("HTTP/1.1 503 Service Unavailable\r\n"),
        "expected 503, got: {resp_text}"
    );
    assert!(
        resp_text.contains("Retry-After: 120\r\n"),
        "expected Retry-After: 120, got: {resp_text}"
    );
    let body = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| &out[i + 4..])
        .unwrap_or_default();
    let e: MailboxError = serde_json::from_slice(body).unwrap();
    assert_eq!(
        e,
        MailboxError::Maintenance {
            retry_after_secs: Some(120),
            message: "mailbox unavailable for maintenance".into(),
        }
    );
    server.stop();

    // 2. min_protocol = Some(2) refuses Homefellow-Protocol: 1 with 426 UpgradeRequired via HttpMailbox.
    let upgrade_cfg = Config {
        min_protocol: Some(2),
        ..Config::default()
    };
    let service = Arc::new(MailboxService::new(
        MemoryStorage::new(),
        clock,
        upgrade_cfg,
    ));
    let server = homefellow_mailbox::http::Server::start(
        std::net::TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        homefellow_mailbox::http::Logging::Off,
    )
    .unwrap();
    let addr = server.addr();
    let client = homefellow_mailbox_client::HttpMailbox::new(
        &format!("http://{addr}"),
        std::time::Duration::from_secs(5),
    );
    let d = Device::new();
    let start = membership::Signed::sign_self(
        membership::Start {
            household: HouseholdId::random(),
            keys: d.keys(),
        },
        &d.sign,
    )
    .unwrap();
    assert!(matches!(
        client.start(&start),
        Err(MailboxError::UpgradeRequired { .. })
    ));
    server.stop();
}

#[test]
fn live_watch_websocket_pokes_replaces_removes_and_rejects_replay() {
    use homefellow_mailbox_client::watch::{WatchConnectError, WatchEvent, WatchStream};
    use homefellow_protocol::mailbox::WatchAuth;
    use std::time::Duration;

    let clock = Arc::new(ManualClock::new(t0()));
    let service = Arc::new(MailboxService::new(
        MemoryStorage::new(),
        clock.clone(),
        Config::default(),
    ));
    let server = homefellow_mailbox::http::Server::start(
        std::net::TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        homefellow_mailbox::http::Logging::Off,
    )
    .unwrap();
    let addr = server.addr();
    let http_client = homefellow_mailbox_client::HttpMailbox::new(
        &format!("http://{addr}"),
        Duration::from_secs(5),
    );
    let mut f = Family::start_on(Harness {
        mailbox: Box::new(http_client),
        clock: clock.clone(),
        server: Some(server),
        dir: None,
    });
    let jo = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    let ws_url = format!("ws://{addr}/v1/watch");

    let watch_headers = |d: &Device| -> Vec<(String, String)> {
        let auth = WatchAuth::sign(f.household, d.id, &d.sign, f.now());
        auth.to_headers()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect()
    };

    // Non-upgrade GET /v1/watch returns 400.
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(b"GET /v1/watch HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    s.shutdown(std::net::Shutdown::Write).unwrap();
    let mut raw_resp = Vec::new();
    let _ = s.read_to_end(&mut raw_resp);
    assert!(
        String::from_utf8_lossy(&raw_resp).starts_with("HTTP/1.1 400 "),
        "expected 400 for non-upgrade /v1/watch"
    );

    // Connect both Sam and Jo.
    let sam_headers = watch_headers(&sam);
    let mut sam_ws = WatchStream::connect(&ws_url, &sam_headers, Duration::from_secs(5)).unwrap();
    sam_ws
        .set_read_timeout(Some(Duration::from_millis(350)))
        .unwrap();

    let jo_headers = watch_headers(&jo);
    let mut jo_ws = WatchStream::connect(&ws_url, &jo_headers, Duration::from_secs(5)).unwrap();
    jo_ws
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();

    // Replaying Jo's upgrade headers MUST fail with 409 (persisted nonce).
    assert_eq!(
        WatchStream::connect(&ws_url, &jo_headers, Duration::from_secs(5)).err(),
        Some(WatchConnectError::HttpStatus(409))
    );

    // Keepalive `"ping"` receives `"pong"`.
    jo_ws.send_ping().unwrap();
    assert_eq!(jo_ws.next_event().unwrap(), Some(WatchEvent::Pong));

    // Sam sends a bundle -> Jo receives contentless `"poke"`, Sam does NOT receive `"poke"`.
    f.send(&mut sam, 1).unwrap();
    assert_eq!(jo_ws.next_event().unwrap(), Some(WatchEvent::Poke));
    assert_eq!(sam_ws.next_event().unwrap(), None);

    // Opening a second watch socket for Jo closes the first with 4004 ("replaced").
    let jo_headers_2 = watch_headers(&jo);
    let mut jo_ws_2 = WatchStream::connect(&ws_url, &jo_headers_2, Duration::from_secs(5)).unwrap();
    jo_ws_2
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    assert_eq!(
        jo_ws.next_event().unwrap(),
        Some(WatchEvent::Closed {
            code: Some(4004),
            reason: "replaced".into(),
        })
    );

    // Second socket receives pokes normally.
    f.send(&mut sam, 1).unwrap();
    assert_eq!(jo_ws_2.next_event().unwrap(), Some(WatchEvent::Poke));

    // Unexpected client frame closes cleanly with 1008 ("unexpected message").
    sam_ws
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    sam_ws.send_text("unexpected").unwrap();
    assert_eq!(
        sam_ws.next_event().unwrap(),
        Some(WatchEvent::Closed {
            code: Some(1008),
            reason: "unexpected message".into(),
        })
    );

    // Removing Jo closes Jo's live socket with 4003 ("removed").
    f.remove(&mut sam, jo.id).unwrap();
    assert_eq!(
        jo_ws_2.next_event().unwrap(),
        Some(WatchEvent::Closed {
            code: Some(4003),
            reason: "removed".into(),
        })
    );

    f.sam = sam;
    drop(f);
}
