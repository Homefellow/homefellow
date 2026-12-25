//! A household stored by main's build, from before the queue, opened by this one: in the plain server's SQLite
//! (tests/fixtures/main-before-queue.db) and in the Worker's Durable Object (cloudflare/fixtures/, run by
//! services/mailbox/check.sh). Both were made by tests/fixtures/make_main_household.rs, run against main's build: Sam
//! started the household and invited Jo, Sam sent three bundles and Jo one, Sam stored a photo that Jo fetched,
//! Sam set a wake address of the old shape, and left an invite waiting.
//!
//! The household must open, keep everything, carry its count on, and lose nothing until every device that
//! belongs has said how far it has stored; from then the queue's rules apply.

mod common;

/// What `too_far_behind` said `held_after` is, checked against the household's last number; `None` for anything
/// else.
fn behind<T: std::fmt::Debug>(r: Result<T, homefellow_protocol::MailboxError>) -> Option<u64> {
    match r {
        Err(homefellow_protocol::MailboxError::TooFarBehind { held_after, last }) => {
            assert!(
                held_after <= last,
                "held_after {held_after} past the last number {last}"
            );
            Some(held_after)
        }
        _ => None,
    }
}

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::*;
use homefellow_mailbox::{
    Config, HouseholdState, MailboxService, ManualClock, SqliteStorage, WallClock,
};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::copy::{BodyPlan, CopyKey, CopySeal, CopyWriter};
use homefellow_protocol::keys::TicketHash;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::*;

const HOUSEHOLD: &str = "48f0000000000000000000000000c0de";
/// When the fixture was made, by the mailbox's clock.
const MADE_AT: &str = "2026-11-20T09:00:00.000Z";

fn fixed(n: u8, id: &str, next: u64) -> Device {
    let mut d = Device {
        id: DeviceId::parse(id).unwrap(),
        sign: DeviceSigningKey::from_secret_bytes(&[n; 32]),
        seal: SealingSecretKey::from_secret_bytes(&[n + 1; 32]),
        ring: KeyRing::new(),
        next,
        hlc: Hlc::default(),
        person: RowId::from_bytes([n; 16]),
    };
    d.ring.insert(HouseholdKey::from_bytes(1, &[0x42; 32]));
    d
}

fn sam() -> Device {
    fixed(0x11, "5a000000000000000000000000000001", 7)
}

fn jo() -> Device {
    fixed(0x21, "70000000000000000000000000000002", 2)
}

fn ticket_of(db: &Path) -> Option<TicketHash> {
    let conn = rusqlite::Connection::open(db).unwrap();
    // Tidying deletes an expired invite on its own (formats section 16), so the fixture's may be gone. (check.sh
    // starts the Worker's copy without the alarms main's build left set, which would otherwise go off at the
    // platform's real time, long after the invite expired.)
    let hex: String = conn
        .query_row("SELECT ticket FROM invite", [], |r| r.get(0))
        .ok()?;
    let mut t = [0u8; 32];
    for (i, b) in t.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap();
    }
    Some(TicketHash(t))
}

fn numbers(items: &[Delivery]) -> Vec<u64> {
    items.iter().map(|d| d.number).collect()
}

/// What every device of the household does after the change, and what it must find.
fn carry_on(
    mailbox: Box<dyn Mailbox + Send + Sync>,
    clock: Arc<ManualClock>,
    ticket: Option<TicketHash>,
) {
    let household = HouseholdId::parse(HOUSEHOLD).unwrap();
    let (mut sam, jo) = (sam(), jo());
    let f = Family {
        h: Harness {
            mailbox,
            clock: clock.clone(),
            server: None,
            dir: None,
        },
        household,
        sam: sam.twin(),
        code_now: std::sync::Mutex::new(None),
    };
    // Everything is there, in order, as it was.
    let items = f.collect_all(&jo);
    assert_eq!(numbers(&items), vec![1, 2, 3, 4, 5, 6]);
    list_from_deliveries(household, &items)
        .check_same(&f.list(&sam))
        .unwrap();
    let address = sam
        .ring
        .file_address(&RowId::file(b"Biscuit at the park, before the queue"))
        .unwrap();
    let get = |d: &Device| {
        f.h.mailbox
            .get_file(&d.authed(GetFile { household, address }, f.now()))
    };
    assert!(get(&sam).is_ok());
    // The invite left before the change takes its copy from the device that left it (if tidying hasn't deleted it).
    let list = f.list(&sam);
    if let Some(ticket) = ticket {
        let header = BodyPlan::new().header(
            household,
            sam.id,
            f.now(),
            6,
            list.version,
            1,
            CopySeal::Invite {
                ticket_hash: ticket,
            },
        );
        let w = CopyWriter::new(header, sam.id, &sam.sign, CopyKey::generate()).unwrap();
        let mut copy = w.start();
        copy.extend(w.finish().unwrap());
        let put = PutInviteCopy {
            household,
            ticket_hash: ticket,
            part: CopyPart {
                index: 0,
                last: true,
                part: copy,
            },
        };
        assert_eq!(
            f.h.mailbox
                .put_invite_copy(&sam.authed(put.clone(), f.now())),
            Ok(Done {})
        );
        assert_eq!(
            f.h.mailbox.put_invite_copy(&jo.authed(put, f.now())),
            Err(MailboxError::UnknownTicket)
        );
    }
    // Sam acknowledges through 6; Jo hasn't acknowledged yet, so grace-period pruning holds off while
    // everything is still within limit_ms.
    f.h.mailbox
        .acknowledge(&sam.authed(
            Acknowledge {
                household,
                through: 6,
            },
            f.now(),
        ))
        .unwrap();
    clock.advance(DEFAULT_GRACE_MS + DAY_MS);
    f.list(&sam);
    assert_eq!(numbers(&f.collect_all(&jo)), vec![1, 2, 3, 4, 5, 6]);
    assert!(get(&jo).is_ok());
    // The count carries on.
    let seven = f.send(&mut sam, 1).unwrap();
    assert_eq!(seven.number, 7);
    // Jo acknowledges through 6. What both have stored goes a grace period on; the photo from before
    // is held by both once each has fetched it.
    f.h.mailbox
        .acknowledge(&jo.authed(
            Acknowledge {
                household,
                through: 6,
            },
            f.now(),
        ))
        .unwrap();
    f.h.mailbox
        .acknowledge(&sam.authed(
            Acknowledge {
                household,
                through: 7,
            },
            f.now(),
        ))
        .unwrap();
    f.list(&sam);
    assert_eq!(numbers(&f.collect_all(&jo)), vec![1, 2, 3, 4, 5, 6, 7]);
    assert!(get(&sam).is_ok());
    assert!(get(&jo).is_ok());
    clock.advance(DEFAULT_GRACE_MS);
    f.list(&sam);
    assert_eq!(behind(f.collect_after(&jo, 0)), Some(6));
    assert_eq!(numbers(&f.collect_after(&jo, 6).unwrap()), vec![7]);
    let members =
        f.h.mailbox
            .read_membership(&jo.authed(
                ReadMembership {
                    household,
                    after: 0,
                },
                f.now(),
            ))
            .unwrap();
    assert_eq!(numbers(&members.items), vec![1, 2]);
    assert_eq!(get(&sam), Err(MailboxError::NotFound));
    // Jo never says past 6: number 7 goes at the limit, counted from when it was received.
    clock.set(seven.received.plus_millis(DEFAULT_LIMIT_MS).unwrap());
    f.list(&sam);
    assert_eq!(behind(f.collect_after(&jo, 6)), Some(7));
}

fn config() -> Config {
    Config {
        tidy_every_ms: 0,
        ..Config::default()
    }
}

fn start_clock() -> Arc<ManualClock> {
    Arc::new(ManualClock::new(
        Moment::parse(MADE_AT)
            .unwrap()
            .plus_millis(3_600_000)
            .unwrap(),
    ))
}

#[test]
fn a_sqlite_database_from_main_opens_and_carries_on() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("mailbox.db");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/main-before-queue.db"),
        &db,
    )
    .unwrap();
    let before: i64 = rusqlite::Connection::open(&db)
        .unwrap()
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(before, 0, "made by main's build");
    let ticket = ticket_of(&db);
    let storage = SqliteStorage::open(&db).unwrap();
    assert_eq!(storage.schema_version().unwrap(), 1);
    // Opening it again changes nothing more.
    drop(storage);
    let storage = SqliteStorage::open(&db).unwrap();
    assert_eq!(storage.schema_version().unwrap(), 1);
    let clock = start_clock();
    carry_on(
        Box::new(MailboxService::new(storage, clock.clone(), config())),
        clock,
        ticket,
    );
    // What the household counts against its limit is what it holds.
    let conn = rusqlite::Connection::open(&db).unwrap();
    let state: String = conn
        .query_row("SELECT state FROM household", [], |r| r.get(0))
        .unwrap();
    let state: HouseholdState = serde_json::from_str(&state).unwrap();
    let items: i64 = conn
        .query_row("SELECT COALESCE(SUM(size), 0) FROM item", [], |r| r.get(0))
        .unwrap();
    let files: i64 = conn
        .query_row("SELECT COALESCE(SUM(size), 0) FROM file", [], |r| r.get(0))
        .unwrap();
    let copies: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(length(part)), 0) FROM copy_part",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(state.used_bytes as i64, items + files + copies);
}

/// The Durable Object database of the household under `state` (a `wrangler dev` persist folder).
fn household_db(state: &Path) -> PathBuf {
    state::databases(state, "Household")
        .into_iter()
        .find(|db| {
            rusqlite::Connection::open(db)
                .and_then(|c| {
                    c.query_row(
                        "SELECT COUNT(*) FROM household WHERE id = ?1",
                        [HOUSEHOLD],
                        |r| r.get::<_, i64>(0),
                    )
                })
                .is_ok_and(|n| n == 1)
        })
        .expect("the household's database")
}

#[test]
#[ignore = "needs wrangler dev on the fixture: run services/mailbox/check.sh"]
fn a_durable_object_from_main_opens_and_carries_on() {
    let url = std::env::var("HOMEFELLOW_LEGACY_URL")
        .expect("HOMEFELLOW_LEGACY_URL (services/mailbox/check.sh sets it)");
    let state: PathBuf = std::env::var("HOMEFELLOW_LEGACY_STATE")
        .expect("HOMEFELLOW_LEGACY_STATE")
        .into();
    let db = household_db(&state);
    let ticket = ticket_of(&db);
    let clock = start_clock();
    let c = clock.clone();
    let config = serde_json::to_string(&config()).unwrap();
    let client =
        HttpMailbox::new(&url, Duration::from_secs(30)).with_extra_headers(Arc::new(move || {
            vec![
                ("homefellow-test-source".into(), "legacy".into()),
                ("homefellow-test-config".into(), config.clone()),
                (
                    "homefellow-test-now".into(),
                    c.now().as_millis().to_string(),
                ),
            ]
        }));
    carry_on(Box::new(client), clock, ticket);
    let conn = rusqlite::Connection::open(&db).unwrap();
    let version: i64 = conn
        .query_row("SELECT value FROM meta WHERE name = 'schema'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(version, 2);
    let item_bundles: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'item_bundles'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(item_bundles, 0, "migration v2 drops item_bundles");
}
