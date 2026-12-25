//! The Worker as it would be deployed (no test hooks), under `wrangler dev` with the deploy configuration's
//! shape: only from services/mailbox/check.sh, which sets `HOMEFELLOW_DEPLOY_URL`, `HOMEFELLOW_DEPLOY_STATE` (its
//! persist folder) and `HOMEFELLOW_DEPLOY_WINDOW_MS` and `HOMEFELLOW_DEPLOY_STARTS` (the start and recovery
//! window it was given, shortened so a test can wait one out, and the starts allowed in it). Its own clock,
//! its own configuration and the caller's address as the source: none of it can be set by a request.

mod common;

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use common::state::{databases, mailbox_tables};
use common::*;
use homefellow_mailbox::ManualClock;
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::keys::FileAddress;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::{InviteCode, Join, Signed, Start};
use homefellow_protocol::*;

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} (services/mailbox/check.sh sets it)"))
}

fn url() -> String {
    env("HOMEFELLOW_DEPLOY_URL")
}

fn state() -> PathBuf {
    env("HOMEFELLOW_DEPLOY_STATE").into()
}

fn window() -> Duration {
    Duration::from_millis(env("HOMEFELLOW_DEPLOY_WINDOW_MS").parse().unwrap())
}

/// Every header a test build would read, a client-sent context, and a source of its own, all of which the
/// deploy build must ignore.
fn every_test_header() -> Vec<(String, String)> {
    let hostile_context = format!(
        r#"{{"now":{},"config":{{"max_households":0}},"test":{{"namespace":"x/","fail_write":1,"abandon_upload":true,"sweep_age_ms":0}}}}"#,
        t0().as_millis()
    );
    [
        ("homefellow-test-now", t0().as_millis().to_string()),
        (
            "homefellow-test-config",
            r#"{"max_households":0,"max_file_bytes":10}"#.to_owned(),
        ),
        (
            "homefellow-test-source",
            format!("elsewhere-{}", HouseholdId::random()),
        ),
        ("homefellow-test-fail-write", "1".to_owned()),
        ("homefellow-test-abandon-upload", "1".to_owned()),
        ("homefellow-test-sweep-age", "0".to_owned()),
        ("hf-context", hostile_context),
        ("hf-household", HouseholdId::random().to_text()),
    ]
    .into_iter()
    .map(|(n, v)| (n.to_owned(), v))
    .collect()
}

/// A mailbox client for the deploy build; with `hostile`, it sends every test header too.
fn client(hostile: bool) -> HttpMailbox {
    let c = HttpMailbox::new(&url(), Duration::from_secs(60));
    if hostile {
        let headers = every_test_header();
        return c.with_extra_headers(Arc::new(move || headers.clone()));
    }
    c
}

/// A family on the deploy build, signing with the real clock.
fn family(mailbox: HttpMailbox) -> Family {
    let clock = Arc::new(ManualClock::new(Moment::now()));
    Family::start_on(Harness {
        mailbox: Box::new(mailbox),
        clock,
        server: None,
        dir: None,
    })
}

fn tick(f: &Family) {
    f.h.clock.set(Moment::now());
}

/// A request with a signature of zeros, as the review's probe sent: refused, and nothing kept.
fn zero_signed(path: &str, body: &str) -> u16 {
    let addr = url().trim_start_matches("http://").to_owned();
    let mut s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let zeros = "A".repeat(86) + "==";
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\nHomefellow-Device: 7f3a0000000000000000000000000001\r\nHomefellow-At: {}\r\nHomefellow-Nonce: 00000000000000000000000000000000\r\nHomefellow-Signature: {zeros}\r\n\r\n{body}",
        body.len(),
        Moment::now().to_text()
    );
    s.write_all(head.as_bytes()).unwrap();
    let mut out = [0u8; 12];
    s.read_exact(&mut out).unwrap();
    String::from_utf8_lossy(&out[9..12]).parse().unwrap()
}

/// What the objects created since `before` hold that the mailbox wrote: (object, table, rows).
fn stored_since(before: &BTreeSet<PathBuf>) -> Vec<(String, String, i64)> {
    let mut stored = Vec::new();
    for class in ["Household", "Index"] {
        for db in databases(&state(), class).difference(before) {
            for (table, rows) in mailbox_tables(db) {
                stored.push((
                    format!("{class} {}", db.file_name().unwrap().to_string_lossy()),
                    table,
                    rows,
                ));
            }
        }
    }
    stored
}

fn all_databases() -> BTreeSet<PathBuf> {
    let mut all = databases(&state(), "Household");
    all.extend(databases(&state(), "Index"));
    all
}

#[test]
#[ignore = "needs the deploy build under wrangler dev: run services/mailbox/check.sh"]
fn the_deploy_build() {
    // Against a staging deployment (DEPLOY.md), only the household's checks: the rest wait out rate windows and
    // read local state.
    if std::env::var("HOMEFELLOW_DEPLOY_ONLY").as_deref() == Ok("household") {
        return a_household_works_with_the_real_clock_and_ignores_test_headers();
    }
    unsigned_requests_leave_nothing_stored();
    a_household_works_with_the_real_clock_and_ignores_test_headers();
    starting_is_limited_by_the_callers_address();
}

/// Findings 1 and 5: requests that don't check out (strangers' signatures, signatures of zeros, joins and
/// starts that fail their own checks, lookups of tickets nobody holds) leave no table and no row in any
/// object. The rate limits' own windows are kept while they run and are gone once they've passed.
fn unsigned_requests_leave_nothing_stored() {
    let before = all_databases();
    let mailbox = client(false);
    let stranger = Device::new();
    for _ in 0..40 {
        let r = mailbox.read_members(&stranger.authed(
            ReadMembers {
                household: HouseholdId::random(),
            },
            Moment::now(),
        ));
        assert_eq!(r, Err(MailboxError::UnknownHousehold));
    }
    for _ in 0..10 {
        let status = zero_signed(
            "/v1/members",
            &format!(r#"{{"household":"{}"}}"#, HouseholdId::random()),
        );
        assert_eq!(status, 404);
    }
    for _ in 0..10 {
        let r = mailbox.get_file(&stranger.authed(
            GetFile {
                household: HouseholdId::random(),
                address: FileAddress::parse(&"ab".repeat(16)).unwrap(),
            },
            Moment::now(),
        ));
        assert_eq!(r, Err(MailboxError::UnknownHousehold));
    }
    for _ in 0..20 {
        let d = Device::new();
        let join = Signed::sign_self(
            Join::new(HouseholdId::random(), &InviteCode::generate(), d.keys()).unwrap(),
            &d.sign,
        )
        .unwrap();
        assert_eq!(
            mailbox.join(&join).err(),
            Some(MailboxError::UnknownHousehold)
        );
    }
    for _ in 0..10 {
        let d = Device::new();
        let mut forged = Signed::sign_self(
            Start {
                household: HouseholdId::random(),
                keys: d.keys(),
            },
            &d.sign,
        )
        .unwrap();
        forged.body.household = HouseholdId::random();
        let r = mailbox.start(&forged);
        assert!(
            matches!(
                r,
                Err(MailboxError::BadSignature) | Err(MailboxError::TooManyTries { .. })
            ),
            "{r:?}"
        );
    }
    for _ in 0..30 {
        let r = mailbox.lookup_recovery(&LookupRecovery {
            ticket_hash: RecoveryCode::generate().ticket().hash(),
        });
        assert!(
            matches!(
                r,
                Err(MailboxError::UnknownHousehold) | Err(MailboxError::TooManyTries { .. })
            ),
            "{r:?}"
        );
    }
    // While the windows run, only the rate limits' windows are kept: one row each, beside the object's schema
    // row (`meta`, the rollback guard every index object writes with its first change).
    for (object, table, rows) in stored_since(&before) {
        assert!(
            (table == "rate" || table == "meta") && rows == 1,
            "{object} keeps {table} ({rows} rows) after requests that didn't check out"
        );
    }
    // Once the windows have passed, their alarms delete them too.
    std::thread::sleep(window() + Duration::from_secs(3));
    assert_eq!(
        stored_since(&before),
        vec![],
        "something was kept after the rate windows passed"
    );
}

/// Finding 3: the deploy build starts, invites, joins, sends, collects and stores a file, with its own clock;
/// a request signed at a time a test build could have been told is stale to it; and every test header and a
/// client-sent context are ignored.
fn a_household_works_with_the_real_clock_and_ignores_test_headers() {
    for hostile in [false, true] {
        let f = family(client(hostile));
        let mut jo = f.add(&f.sam, true);
        tick(&f);
        let receipt = f.send(&mut jo, 3).unwrap();
        tick(&f);
        let items = f.collect_all(&f.sam);
        assert_eq!(items.last().unwrap().number, receipt.number);
        // A file, fetched by the other device.
        let bytes: Vec<u8> = (0..2_000_000u32).map(|i| (i % 251) as u8).collect();
        let id = RowId::file(&bytes);
        let address = f.sam.ring.file_address(&id).unwrap();
        let put = PutFile {
            household: f.household,
            address,
            file: SealedFile::seal(&bytes, &id, f.sam.ring.current().unwrap()),
        };
        tick(&f);
        f.h.mailbox.put_file(&f.sam.authed(put, f.now())).unwrap();
        tick(&f);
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
        assert!(got.open(&id, &jo.ring).unwrap()[..] == bytes[..]);
        // Signed at the tests' fixed time: stale to the real clock, whatever the headers say.
        let old = f.sam.authed(
            ReadMembers {
                household: f.household,
            },
            t0(),
        );
        assert!(matches!(
            f.h.mailbox.read_members(&old),
            Err(MailboxError::StaleRequest { .. })
        ));
        // A household nobody started.
        tick(&f);
        let nowhere = f.sam.authed(
            ReadMembers {
                household: HouseholdId::random(),
            },
            f.now(),
        );
        assert_eq!(
            f.h.mailbox.read_members(&nowhere),
            Err(MailboxError::UnknownHousehold)
        );
        // A device not on the list. (A body over its limit is refused by its length before it's read, which a
        // deployed Worker does and `wrangler dev` mishandles, so that's shown on the test build.)
        tick(&f);
        let stranger = Device::new().authed(
            ReadMembers {
                household: f.household,
            },
            f.now(),
        );
        assert_eq!(
            f.h.mailbox.read_members(&stranger),
            Err(MailboxError::NotAMember)
        );
    }
}

/// Finding 5: starts are counted by the caller's address, which no header changes.
fn starting_is_limited_by_the_callers_address() {
    std::thread::sleep(window() + Duration::from_secs(1));
    let allowed: usize = env("HOMEFELLOW_DEPLOY_STARTS").parse().unwrap();
    let mailbox = client(true);
    let mut results = Vec::new();
    for _ in 0..=allowed {
        let d = Device::new();
        let start = Signed::sign_self(
            Start {
                household: HouseholdId::random(),
                keys: d.keys(),
            },
            &d.sign,
        )
        .unwrap();
        results.push(mailbox.start(&start).map(|_| ()));
    }
    assert!(results[..allowed].iter().all(|r| r.is_ok()), "{results:?}");
    assert!(
        matches!(results[allowed], Err(MailboxError::TooManyTries { .. })),
        "{results:?}"
    );
}
