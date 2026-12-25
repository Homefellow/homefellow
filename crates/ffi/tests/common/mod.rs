//! Shared harness helpers for `crates/ffi` integration tests.
#![allow(dead_code)]

pub mod contract;

use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;

use homefellow_ffi::Session;
use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
use serde_json::{json, Value as Json};

/// A real mailbox server on `127.0.0.1` and a temporary folder for test devices.
pub struct World {
    _server: Server,
    pub url: String,
    pub dir: tempfile::TempDir,
}

impl World {
    pub fn new() -> World {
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
        // Every save is fully synced; memory-backed files keep the tests fast where the machine has them.
        let shm = std::path::Path::new("/dev/shm");
        let dir = if shm.is_dir() {
            tempfile::tempdir_in(shm).unwrap()
        } else {
            tempfile::tempdir().unwrap()
        };
        World {
            _server: server,
            url,
            dir,
        }
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn device(&self, name: &str) -> Session {
        Session::open(&self.folder(name)).unwrap()
    }
}

pub fn go(s: &mut Session, cmd: Json) -> Json {
    let reply = serde_json::from_str(&s.run(&cmd.to_string())).unwrap();
    contract::check(&cmd, &reply);
    reply
}

#[track_caller]
pub fn ok(s: &mut Session, cmd: Json) -> Json {
    let r = go(s, cmd.clone());
    assert_eq!(r["ok"], true, "{cmd} gave {r}");
    r
}

#[track_caller]
pub fn fails(s: &mut Session, cmd: Json, code: &str) -> Json {
    let r = go(s, cmd.clone());
    assert_eq!(r["ok"], false, "{cmd} gave {r}");
    assert_eq!(r["error"], code, "{cmd} gave {r}");
    assert!(r["message"].as_str().is_some_and(|m| !m.is_empty()), "{r}");
    r
}

#[track_caller]
pub fn settle(devices: &mut [&mut Session]) {
    for _ in 0..8 {
        let mut quiet = true;
        for d in devices.iter_mut() {
            let r = ok(d, json!({"do": "sync"}));
            assert!(r["stopped"].is_null(), "{r}");
            quiet &= r["sent"].as_array().unwrap().is_empty()
                && r["received"].as_array().unwrap().is_empty();
        }
        if quiet {
            return;
        }
    }
    panic!("never settled");
}
