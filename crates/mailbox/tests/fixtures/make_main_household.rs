//! Not part of any repository: makes a household with main's mailbox (before the queue), for the queue's
//! migration tests. Into an SQLite file at HOMEFELLOW_LEGACY_DB, or through a Worker at HOMEFELLOW_LEGACY_URL.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use homefellow_mailbox::{Config, MailboxService, ManualClock, SqliteStorage, WallClock};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::{Join, Signed, Start};
use homefellow_protocol::*;

fn fixed(n: u8, id: &str) -> Device {
    Device {
        id: DeviceId::parse(id).unwrap(),
        sign: DeviceSigningKey::from_secret_bytes(&[n; 32]),
        seal: SealingSecretKey::from_secret_bytes(&[n + 1; 32]),
        ring: KeyRing::new(),
        next: 1,
        hlc: Hlc::default(),
        person: RowId::from_bytes([n; 16]),
    }
}

#[test]
#[ignore = "makes a fixture"]
fn make_legacy_household() {
    let household = HouseholdId::parse("48f0000000000000000000000000c0de").unwrap();
    let clock = Arc::new(ManualClock::new(Moment::parse("2026-11-20T09:00:00.000Z").unwrap()));
    let mailbox: Box<dyn Mailbox + Send + Sync> = if let Ok(db) = std::env::var("HOMEFELLOW_LEGACY_DB") {
        Box::new(MailboxService::new(SqliteStorage::open(std::path::Path::new(&db)).unwrap(), clock.clone(), Config::default()))
    } else {
        let url = std::env::var("HOMEFELLOW_LEGACY_URL").unwrap();
        let c = clock.clone();
        Box::new(HttpMailbox::new(&url, Duration::from_secs(30)).with_extra_headers(Arc::new(move || {
            vec![("homefellow-test-source".into(), "legacy".into()), ("homefellow-test-now".into(), c.now().as_millis().to_string())]
        })))
    };
    let mut sam = fixed(0x11, "5a000000000000000000000000000001");
    sam.ring.insert(HouseholdKey::from_bytes(1, &[0x42; 32]));
    mailbox.start(&Signed::sign_self(Start { household, keys: sam.keys() }, &sam.sign).unwrap()).unwrap();
    let f = Family { h: Harness { mailbox, clock: clock.clone(), server: None, dir: None }, household, sam: sam.twin() };
    let (code, r) = f.invite(&sam, true);
    r.unwrap();
    let mut jo = fixed(0x21, "70000000000000000000000000000002");
    let join = Signed::sign_self(Join::new(household, &code, jo.keys()).unwrap(), &jo.sign).unwrap();
    let r = f.h.mailbox.join(&join).unwrap();
    jo.ring = r.welcome.open(&code.wrap_key()).unwrap().keys;
    clock.advance(60_000);
    for _ in 0..3 {
        f.send(&mut sam, 2).unwrap();
        clock.advance(60_000);
    }
    f.send(&mut jo, 1).unwrap();
    let photo = b"Biscuit at the park, before the queue".to_vec();
    let id = RowId::file(&photo);
    let address = sam.ring.file_address(&id).unwrap();
    let put = PutFile { household, address, file: SealedFile::seal(&photo, &id, sam.ring.current().unwrap()) };
    f.h.mailbox.put_file(&sam.authed(put, f.now())).unwrap();
    f.h.mailbox.get_file(&jo.authed(GetFile { household, address }, f.now())).unwrap();
    f.h.mailbox.set_wake(&sam.authed(SetWake { household, device: sam.id, address: "opaque-token".into() }, f.now())).unwrap();
    // An invite left and waiting.
    let (_, r) = f.invite(&sam, false);
    r.unwrap();
    let items = f.collect_after(&sam, 0).unwrap();
    assert_eq!(items.len(), 6);
}
