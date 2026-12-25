//! Two of the core's devices keeping in step through the Cloudflare Worker under `wrangler dev`, over this
//! client: start, invite, join, save, sync, remove, recover. Ignored unless services/mailbox/check.sh runs it (it
//! sets `HOMEFELLOW_WRANGLER_URL`). The devices and the Worker both use the real clock.

use std::sync::Arc;
use std::time::Duration;

use homefellow_core::{
    Connector, Device, MailboxAddress, MemoryKeyStore, Person, SharedMailbox, StoreOptions,
    SyncResult, Who, Write,
};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::{HouseholdId, Kind, RowId, Value};

fn person(byte: u8) -> RowId {
    RowId::from_bytes([byte; 16])
}

fn title(device: &Device, todo: &RowId) -> Value {
    device
        .store()
        .row("todo", todo)
        .unwrap()
        .expect("the to-do is there")
        .get("title")
        .clone()
}

#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn two_devices_keep_in_step_through_the_worker() {
    let url = std::env::var("HOMEFELLOW_WRANGLER_URL")
        .expect("HOMEFELLOW_WRANGLER_URL (services/mailbox/check.sh sets it)");
    // A source of this test's own, so its starts and recovery attempts count only against itself.
    let source = format!("devices-{}", HouseholdId::random());
    let connector: Connector = Arc::new(move |a: &MailboxAddress| -> SyncResult<SharedMailbox> {
        let headers = vec![("homefellow-test-source".to_owned(), source.clone())];
        Ok(Arc::new(
            HttpMailbox::new(a.as_str(), Duration::from_secs(30))
                .with_extra_headers(Arc::new(move || headers.clone())),
        ))
    });
    let dir = tempfile::tempdir().unwrap();
    let open = |name: &str| {
        Device::open(
            dir.path().join(name),
            StoreOptions::default(),
            Box::new(MemoryKeyStore::new()),
            connector.clone(),
        )
        .unwrap()
    };
    let (sam_p, jo_p) = (person(0x5a), person(0x70));

    // Sam starts the household and invites Jo; Jo joins.
    let mut sam = open("sam.sqlite");
    sam.start_household(
        &url,
        "The Riveras",
        "Sam's iPhone",
        Some(sam_p.clone()).into(),
    )
    .unwrap();
    let mut jo = open("jo.sqlite");
    let invite = sam.invite(true).unwrap().to_text();
    jo.join(&invite, "Jo's iPhone", Some(jo_p.clone()).into())
        .unwrap();

    // Sam saves a to-do; Jo edits it; both agree.
    let todo = sam
        .store_mut()
        .save(
            Who::person(sam_p.clone()),
            Kind::Add,
            vec![Write::add(
                "todo",
                [("title", Value::text("Fill the bird feeder"))],
            )],
        )
        .unwrap()
        .ids[0]
        .clone();
    sam.sync().unwrap();
    jo.sync().unwrap();
    assert_eq!(title(&jo, &todo), Value::text("Fill the bird feeder"));
    jo.store_mut()
        .save(
            Who::person(jo_p.clone()),
            Kind::Edit,
            vec![Write::set(
                "todo",
                todo.clone(),
                [("title", Value::text("Fill the bird feeder on Sunday"))],
            )],
        )
        .unwrap();
    jo.sync().unwrap();
    sam.sync().unwrap();
    assert_eq!(
        sam.store().snapshot().unwrap(),
        jo.store().snapshot().unwrap()
    );

    // Sam sets the recovery code, then a third device joins and Sam removes it.
    let first_words = sam.set_recovery().unwrap();
    sam.recovery_shown().unwrap();
    let mut old = open("old.sqlite");
    let invite = sam.invite(true).unwrap().to_text();
    old.join(&invite, "The old iPad", Person::Nobody).unwrap();
    let old_id = old.device_id().unwrap();
    sam.remove_device(old_id, Some(sam_p.clone())).unwrap();
    jo.sync().unwrap();
    assert_eq!(sam.key_numbers().unwrap(), vec![1, 2]);
    assert_eq!(jo.key_numbers().unwrap(), vec![1, 2]);
    assert!(jo
        .members()
        .unwrap()
        .unwrap()
        .current_member(&old_id)
        .is_err());

    // Removing an adult's device changed the recovery code first (formats section 9): the words are the new ones.
    let words = sam
        .recovery_words()
        .unwrap()
        .expect("an adult's device holds the words");
    assert_ne!(words.as_str(), first_words.as_str());

    // Every device is lost: a new one recovers the household from the words alone, and has what the others had.
    let mut found = open("found.sqlite");
    let report = found
        .recover(
            &url,
            &words,
            "Sam's replacement iPhone",
            Some(sam_p.clone()).into(),
        )
        .unwrap();
    assert!(report.stopped.is_none(), "{report:?}");
    found.sync().unwrap();
    assert_eq!(found.key_numbers().unwrap(), vec![1, 2]);
    assert_eq!(
        title(&found, &todo),
        Value::text("Fill the bird feeder on Sunday")
    );
    // And the others take its arrival in.
    sam.sync().unwrap();
    jo.sync().unwrap();
    found.sync().unwrap();
    assert_eq!(
        sam.store().snapshot().unwrap(),
        jo.store().snapshot().unwrap()
    );
    assert_eq!(
        found.store().snapshot().unwrap(),
        jo.store().snapshot().unwrap()
    );
}
