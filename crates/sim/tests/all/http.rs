//! The same device code over HTTP: the mailbox's server on 127.0.0.1 and its HTTP client, no other network.

use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use homefellow_core::{
    Connector, Device, FileKeyStore, MailboxAddress, MemoryKeyStore, SharedMailbox, StoreOptions,
    SyncResult, Who, Write,
};
use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::Kind;
use homefellow_sim::temp_dir;

use crate::common::*;

#[test]
fn two_devices_keep_in_step_over_http() {
    let service = Arc::new(MailboxService::new(
        MemoryStorage::new(),
        Arc::new(SystemClock),
        Config::default(),
    ));
    let server = Server::start(
        TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        Logging::Off,
    )
    .unwrap();
    let url = format!("http://{}", server.addr());
    let dir = temp_dir();
    // The app's connector: an address is an HTTP base URL.
    let connector: Connector = Arc::new(|a: &MailboxAddress| -> SyncResult<SharedMailbox> {
        Ok(Arc::new(HttpMailbox::new(
            a.as_str(),
            Duration::from_secs(10),
        )))
    });
    let open = |name: &str, keys: Box<dyn homefellow_core::KeyStore>| {
        Device::open(
            dir.path().join(name),
            StoreOptions::default(),
            keys,
            connector.clone(),
        )
        .unwrap()
    };
    let mut sam = open("sam.sqlite", Box::new(MemoryKeyStore::new()));
    // Jo's keys are in files, as on the thin build's simulators.
    let jo_keys = FileKeyStore::open(dir.path().join("jo-keys")).unwrap();
    let mut jo = open("jo.sqlite", Box::new(jo_keys.clone()));
    sam.start_household(&url, "The Riveras", "Sam's iPhone", Some(sam_p()).into())
        .unwrap();
    let text = sam.invite(true).unwrap().to_text();
    jo.join(&text, "Jo's iPhone", Some(jo_p()).into()).unwrap();
    let todo = sam
        .store_mut()
        .save(
            Who::person(sam_p()),
            Kind::Add,
            vec![Write::add("todo", [("title", t("Fill the bird feeder"))])],
        )
        .unwrap()
        .ids[0]
        .clone();
    sam.sync().unwrap();
    jo.sync().unwrap();
    jo.store_mut()
        .save(
            Who::person(jo_p()),
            Kind::Edit,
            vec![Write::set(
                "todo",
                todo.clone(),
                [("title", t("Fill the bird feeder on Sunday"))],
            )],
        )
        .unwrap();
    jo.sync().unwrap();
    sam.sync().unwrap();
    assert_eq!(
        sam.store().snapshot().unwrap(),
        jo.store().snapshot().unwrap()
    );
    assert_eq!(
        row(sam.store(), "todo", &todo).unwrap().get("title"),
        &t("Fill the bird feeder on Sunday")
    );
    // Jo's app is closed and opened again: its keys come back from the files, and its mailbox from the address
    // it kept, which came in the invite.
    drop(jo);
    let mut jo = open("jo.sqlite", Box::new(jo_keys));
    assert_eq!(jo.mailbox_address().unwrap().unwrap().as_str(), url);
    assert!(jo.sync().unwrap().stopped.is_none());
}
