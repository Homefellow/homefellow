//! What the mailbox's tests share: the Riveras' devices, a mailbox reached four ways, and a household fixture.
#![allow(dead_code)]

pub mod state;

use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{
    Config, MailboxService, ManualClock, MemoryStorage, SqliteStorage, Storage, WallClock,
};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::{
    Authorisation, DeviceKeys, InviteCode, Join, Remove, SetRecovery, Signed, Start, UseRecovery,
    WelcomePackage,
};
use homefellow_protocol::*;

/// The time the tests start at.
pub fn t0() -> Moment {
    Moment::parse("2026-12-02T19:10:44.031Z").unwrap()
}

/// How the mailbox is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Memory,
    Sqlite,
    Http,
    /// The Worker under `wrangler dev`, at `HOMEFELLOW_WRANGLER_URL`: only from services/mailbox/check.sh.
    Wrangler,
}

/// Why the tests on the Worker are ignored by a plain `cargo test`.
pub const NEEDS_WRANGLER: &str = "needs wrangler dev: run services/mailbox/check.sh";

/// The Worker's address under `wrangler dev`.
pub fn wrangler_url() -> String {
    std::env::var("HOMEFELLOW_WRANGLER_URL")
        .expect("HOMEFELLOW_WRANGLER_URL (services/mailbox/check.sh sets it)")
}

/// The test hooks a test build of the Worker reads, besides the time: the limits, and a source of its own, so
/// this test's rate limits, household cap and recovery tickets are its own.
pub fn wrangler_headers(config: &Config) -> Vec<(String, String)> {
    vec![
        (
            "homefellow-test-config".into(),
            serde_json::to_string(config).unwrap(),
        ),
        (
            "homefellow-test-source".into(),
            format!("test-{}", HouseholdId::random()),
        ),
    ]
}

/// A client for the Worker under `wrangler dev`, with the test hooks from [`wrangler_headers`] and the
/// mailbox's time read from `clock` at each request.
pub fn wrangler_client(clock: Arc<ManualClock>, config: &Config) -> HttpMailbox {
    let fixed = wrangler_headers(config);
    let headers = move || {
        let mut h = fixed.clone();
        h.push((
            "homefellow-test-now".into(),
            clock.now().as_millis().to_string(),
        ));
        h
    };
    HttpMailbox::new(&wrangler_url(), Duration::from_secs(30)).with_extra_headers(Arc::new(headers))
}

/// A mailbox, the clock it reads, and whatever keeps it running.
pub struct Harness {
    pub mailbox: Box<dyn Mailbox + Send + Sync>,
    pub clock: Arc<ManualClock>,
    pub server: Option<Server>,
    pub dir: Option<tempfile::TempDir>,
}

impl Harness {
    pub fn now(&self) -> Moment {
        self.clock.now()
    }
}

/// Serves `storage` over HTTP on 127.0.0.1 and returns a client for it.
pub fn serve<S: Storage + 'static>(
    storage: S,
    clock: Arc<ManualClock>,
    config: Config,
) -> (Server, HttpMailbox) {
    let service = Arc::new(MailboxService::new(storage, clock, config));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = Server::start(listener, service, Logging::Off).unwrap();
    let client = HttpMailbox::new(
        &format!("http://{}", server.addr()),
        Duration::from_secs(10),
    );
    (server, client)
}

pub fn harness(via: Via, config: Config) -> Harness {
    let clock = Arc::new(ManualClock::new(t0()));
    match via {
        Via::Memory => Harness {
            mailbox: Box::new(MailboxService::new(
                MemoryStorage::new(),
                clock.clone(),
                config,
            )),
            clock,
            server: None,
            dir: None,
        },
        Via::Sqlite => {
            let dir = tempfile::tempdir().unwrap();
            let storage = SqliteStorage::open(&dir.path().join("mailbox.db")).unwrap();
            Harness {
                mailbox: Box::new(MailboxService::new(storage, clock.clone(), config)),
                clock,
                server: None,
                dir: Some(dir),
            }
        }
        Via::Http => {
            let dir = tempfile::tempdir().unwrap();
            let storage = SqliteStorage::open(&dir.path().join("mailbox.db")).unwrap();
            let (server, client) = serve(storage, clock.clone(), config);
            Harness {
                mailbox: Box::new(client),
                clock,
                server: Some(server),
                dir: Some(dir),
            }
        }
        Via::Wrangler => Harness {
            mailbox: Box::new(wrangler_client(clock.clone(), &config)),
            clock,
            server: None,
            dir: None,
        },
    }
}

/// One of the Riveras' devices: its keys, the household keys it holds, and its own entries.
pub struct Device {
    pub id: DeviceId,
    pub sign: DeviceSigningKey,
    pub seal: SealingSecretKey,
    pub ring: KeyRing,
    pub next: u64,
    pub hlc: Hlc,
    pub person: RowId,
}

impl Device {
    pub fn new() -> Self {
        Device {
            id: DeviceId::random(),
            sign: DeviceSigningKey::generate(),
            seal: SealingSecretKey::generate(),
            ring: KeyRing::new(),
            next: 1,
            hlc: Hlc::default(),
            person: RowId::random(),
        }
    }
    pub fn keys(&self) -> DeviceKeys {
        DeviceKeys {
            device: self.id,
            signing_key: self.sign.verifying_key(),
            sealing_key: self.seal.public_key(),
        }
    }
    pub fn authed<R: Request>(&self, request: R, at: Moment) -> Authed<R> {
        Authed::sign(request, self.id, &self.sign, at).unwrap()
    }
    /// `n` new entries: the Honda's plate, changed `n` times.
    pub fn entries(&mut self, n: usize, now: Moment) -> Vec<Entry> {
        self.entries_sized(n, now, 7)
    }
    pub fn entries_sized(&mut self, n: usize, now: Moment, text_len: usize) -> Vec<Entry> {
        let honda = RowId::random();
        (0..n)
            .map(|_| {
                let plate = Line::plain("vehicle", honda.clone(), "plate").unwrap();
                let value = "A".repeat(text_len);
                let e = NewEntry::edit(
                    self.person.clone(),
                    vec![Change::new(plate, value.as_str())],
                )
                .finish(self.id, self.next, &mut self.hlc, now)
                .unwrap();
                self.next += 1;
                e
            })
            .collect()
    }
    /// Seals entries with the newest household key this device holds.
    pub fn seal(&self, household: HouseholdId, entries: &[Entry]) -> Bundle {
        Bundle::seal(
            household,
            entries,
            self.ring.current().unwrap(),
            self.id,
            &self.sign,
        )
        .unwrap()
    }
    /// A second handle on the same device, so a test can hold it mutably while the family is borrowed.
    pub fn twin(&self) -> Device {
        Device {
            id: self.id,
            sign: DeviceSigningKey::from_secret_bytes(&self.sign.to_secret_bytes()),
            seal: SealingSecretKey::from_secret_bytes(&self.seal.to_secret_bytes()),
            ring: self.ring.clone(),
            next: self.next,
            hlc: self.hlc,
            person: self.person.clone(),
        }
    }
    /// Opens the keys collected from the mailbox and adds them to its ring.
    pub fn take_keys(&mut self, keys: &CollectedKeys) {
        for k in &keys.keys {
            self.ring.insert(k.open(&self.seal).unwrap());
        }
    }
}

/// A household at the mailbox, started by Sam's phone.
pub struct Family {
    pub h: Harness,
    pub household: HouseholdId,
    pub sam: Device,
    /// The recovery code the last removal of an adult's device set (formats section 9).
    pub code_now: std::sync::Mutex<Option<RecoveryCode>>,
}

impl Family {
    pub fn start(via: Via) -> Family {
        Self::start_with(via, Config::default())
    }

    pub fn start_with(via: Via, config: Config) -> Family {
        Self::start_on(harness(via, config))
    }

    /// Starts a household on a mailbox made elsewhere.
    pub fn start_on(h: Harness) -> Family {
        let household = HouseholdId::random();
        let mut sam = Device::new();
        sam.ring.insert(HouseholdKey::generate(1));
        let start = Signed::sign_self(
            Start {
                household,
                keys: sam.keys(),
            },
            &sam.sign,
        )
        .unwrap();
        let list = h.mailbox.start(&start).unwrap();
        assert_eq!(list.version, 1);
        Family {
            h,
            household,
            sam,
            code_now: std::sync::Mutex::new(None),
        }
    }

    pub fn now(&self) -> Moment {
        self.h.now()
    }

    pub fn list(&self, by: &Device) -> MemberList {
        self.h
            .mailbox
            .read_members(&by.authed(
                ReadMembers {
                    household: self.household,
                },
                self.now(),
            ))
            .unwrap()
    }

    /// Leaves an invite from `by` against the list as it stands.
    pub fn invite(&self, by: &Device, adult: bool) -> (InviteCode, Result<Done, MailboxError>) {
        let list = self.list(by);
        self.invite_against(by, &list, adult)
    }

    pub fn invite_against(
        &self,
        by: &Device,
        list: &MemberList,
        adult: bool,
    ) -> (InviteCode, Result<Done, MailboxError>) {
        let code = InviteCode::generate();
        let authorisation = Signed::sign(
            Authorisation::new(list, &code, adult, self.now()).unwrap(),
            by.id,
            &by.sign,
        )
        .unwrap();
        let welcome = WelcomePackage {
            household: self.household,
            keys: by.ring.clone(),
            members: list.clone(),
        }
        .seal(&code.wrap_key())
        .unwrap();
        let r = self.h.mailbox.leave_invite(&by.authed(
            LeaveInvite {
                authorisation,
                welcome,
            },
            self.now(),
        ));
        (code, r)
    }

    pub fn join_request(&self, code: &InviteCode, device: &Device) -> JoinRequest {
        Signed::sign_self(
            Join::new(self.household, code, device.keys()).unwrap(),
            &device.sign,
        )
        .unwrap()
    }

    /// A new device joins on `code` and takes the keys from its welcome package.
    pub fn join(&self, code: &InviteCode) -> Result<(Device, JoinResponse), MailboxError> {
        let mut d = Device::new();
        let r = self.h.mailbox.join(&self.join_request(code, &d))?;
        let welcome = r.welcome.open(&code.wrap_key()).unwrap();
        d.ring = welcome.keys;
        Ok((d, r))
    }

    /// Invites and joins a device, by `by`.
    pub fn add(&self, by: &Device, adult: bool) -> Device {
        let (code, r) = self.invite(by, adult);
        r.unwrap();
        self.join(&code).unwrap().0
    }

    /// A removal of `target`: for an adult's device in a household with a recovery key, carrying a new recovery code
    /// (formats section 9), with the removal made against the list that change leaves.
    pub fn remove_request(
        &self,
        by: &Device,
        list: &MemberList,
        target: DeviceId,
    ) -> Authed<RemoveRequest> {
        self.remove_request_keyed(
            by,
            list,
            target,
            &HouseholdKey::generate(list.key_number + 1),
        )
    }

    fn remove_request_keyed(
        &self,
        by: &Device,
        list: &MemberList,
        target: DeviceId,
        key: &HouseholdKey,
    ) -> Authed<RemoveRequest> {
        let adult = list.current_member(&target).is_ok_and(|m| m.adult);
        let request = if adult && list.recovery.is_some() {
            let code = RecoveryCode::generate();
            let set = Signed::sign(
                SetRecovery::build(list, &code, &by.ring).unwrap(),
                by.id,
                &by.sign,
            )
            .unwrap();
            *self.code_now.lock().unwrap() = Some(RecoveryCode::parse(&code.words()).unwrap());
            let at = homefellow_protocol::mailbox::Delivery {
                number: list.as_of + 1,
                received: self.now(),
                item: homefellow_protocol::mailbox::DeliveryItem::RecoverySet {
                    set: set.clone(),
                    words_for: vec![],
                },
            };
            let after = list.apply(&at).unwrap();
            let remove =
                Signed::sign(Remove::build(&after, target, key).unwrap(), by.id, &by.sign).unwrap();
            RemoveRequest {
                remove,
                recovery: Some(Box::new(SetRecoveryRequest::from(set))),
            }
        } else {
            RemoveRequest::from(
                Signed::sign(Remove::build(list, target, key).unwrap(), by.id, &by.sign).unwrap(),
            )
        };
        by.authed(request, self.now())
    }

    /// The household's recovery code as it now stands: `code`, unless an adult's removal has replaced it since.
    pub fn current_code(&self, code: &RecoveryCode) -> RecoveryCode {
        let now = self.code_now.lock().unwrap();
        RecoveryCode::parse(&now.as_ref().unwrap_or(code).words()).unwrap()
    }

    /// Removes `target`, by `by`, and gives `by` the new key.
    pub fn remove(&self, by: &mut Device, target: DeviceId) -> Result<MemberList, MailboxError> {
        let list = self.list(by);
        let key = HouseholdKey::generate(list.key_number + 1);
        let r = self
            .h
            .mailbox
            .remove_device(&self.remove_request_keyed(by, &list, target, &key))?;
        by.ring.insert(key);
        Ok(r)
    }

    pub fn set_recovery_request(
        &self,
        by: &Device,
        list: &MemberList,
        code: &RecoveryCode,
    ) -> Authed<SetRecoveryRequest> {
        let set = Signed::sign(
            SetRecovery::build(list, code, &by.ring).unwrap(),
            by.id,
            &by.sign,
        )
        .unwrap();
        by.authed(SetRecoveryRequest::from(set), self.now())
    }

    pub fn set_recovery(&self, by: &Device, code: &RecoveryCode) -> Result<Done, MailboxError> {
        let list = self.list(by);
        self.h
            .mailbox
            .set_recovery(&self.set_recovery_request(by, &list, code))
    }

    /// A new device recovers the household with the code.
    pub fn recover(&self, code: &RecoveryCode) -> Result<(Device, RecoveryResponse), MailboxError> {
        let lookup = self.h.mailbox.lookup_recovery(&LookupRecovery {
            ticket_hash: code.ticket().hash(),
        })?;
        let mut d = Device::new();
        let body = UseRecovery::new(code, lookup.household, lookup.list_version, d.keys()).unwrap();
        let r = self
            .h
            .mailbox
            .use_recovery(&Signed::sign_self(body, &d.sign).unwrap())?;
        let secret = code.recovery_key();
        for k in &r.keys {
            d.ring.insert(k.open(&secret).unwrap());
        }
        Ok((d, r))
    }

    /// Seals and sends `n` new entries from `d`.
    pub fn send(&self, d: &mut Device, n: usize) -> Result<Receipt, MailboxError> {
        let entries = d.entries(n, self.now());
        let bundle = d.seal(self.household, &entries);
        self.send_bundle(d, bundle)
    }

    pub fn send_bundle(&self, d: &Device, bundle: Bundle) -> Result<Receipt, MailboxError> {
        self.h
            .mailbox
            .send_bundle(&d.authed(SendBundle { bundle }, self.now()))
    }

    /// Everything after `after`, following every page.
    pub fn collect_after(&self, d: &Device, mut after: u64) -> Result<Vec<Delivery>, MailboxError> {
        let mut all = Vec::new();
        loop {
            let page = self.h.mailbox.collect(&d.authed(
                CollectAfter {
                    household: self.household,
                    after,
                    ack_through: None,
                },
                self.now(),
            ))?;
            if let Some(last) = page.items.last() {
                after = last.number;
            }
            all.extend(page.items);
            if !page.more {
                return Ok(all);
            }
        }
    }

    pub fn collect_all(&self, d: &Device) -> Vec<Delivery> {
        self.collect_after(d, 0).unwrap()
    }

    pub fn collect_keys(&self, d: &Device) -> Result<CollectedKeys, MailboxError> {
        self.h.mailbox.collect_keys(&d.authed(
            CollectKeys {
                household: self.household,
            },
            self.now(),
        ))
    }
}

/// The member list a device works out for itself: the first device from `Started`, then every change.
pub fn list_from_deliveries(household: HouseholdId, deliveries: &[Delivery]) -> MemberList {
    let DeliveryItem::Started { member } = &deliveries[0].item else {
        panic!("the first item is the start")
    };
    MemberList::start(household, member.clone())
        .catch_up(deliveries)
        .unwrap()
}
