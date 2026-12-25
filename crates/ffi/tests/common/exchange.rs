//! Hold a successful mailbox reply on its way back to the installed handle.
#[path = "transport.rs"]
mod transport;

use super::{common::World, FakeKeychain};
use homefellow_ffi::{
    command, open_with_keychain, Handle, Header, Response, Transport, TransportError,
};
use serde_json::{json, Value as Json};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use transport::PlainTransport;

#[derive(Default)]
struct Paused(Mutex<Option<Pause>>);

struct Pause {
    path: &'static str,
    reached: mpsc::Sender<()>,
    resume: mpsc::Receiver<()>,
}

impl Transport for Paused {
    fn post(
        &self,
        url: String,
        headers: Vec<Header>,
        body: Vec<u8>,
    ) -> Result<Response, TransportError> {
        let pause = self.0.lock().unwrap().take_if(|p| url.ends_with(p.path));
        let response = PlainTransport.post(url, headers, body)?;
        if let Some(p) = pause {
            assert_eq!(response.status, 200);
            p.reached.send(()).unwrap();
            p.resume.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        Ok(response)
    }
}

fn request(handle: &Arc<Handle>, fields: Json) -> Json {
    serde_json::from_str(&command(handle.clone(), fields.to_string())).unwrap()
}

#[track_caller]
fn ok(handle: &Arc<Handle>, fields: Json) -> Json {
    let reply = request(handle, fields.clone());
    assert_eq!(reply["ok"], true, "{fields} gave {reply}");
    reply
}

fn round(handle: &Arc<Handle>) -> Json {
    ok(handle, json!({"do":"sync","include_hash":false}))
}

struct Pair {
    world: World,
    sam: Arc<Handle>,
    jo: Arc<Handle>,
    link: Arc<Paused>,
    keys: Arc<FakeKeychain>,
}

impl Pair {
    fn new() -> Self {
        let world = World::new();
        let link = Arc::new(Paused::default());
        let keys = Arc::new(FakeKeychain::default());
        let sam = open_with_keychain(
            world.folder("sam").to_string_lossy().into_owned(),
            keys.clone(),
            link.clone(),
            true,
        )
        .unwrap();
        let jo = open_with_keychain(
            world.folder("jo").to_string_lossy().into_owned(),
            Arc::new(FakeKeychain::default()),
            Arc::new(PlainTransport),
            true,
        )
        .unwrap();
        let mailbox = world.url.replacen("http://", "https://", 1);
        ok(
            &sam,
            json!({"do":"start","name":"Sam","household":"The Riveras","mailbox":mailbox}),
        );
        let invite = ok(&sam, json!({"do":"invite","adult":true}));
        ok(
            &jo,
            json!({"do":"join","name":"Jo","invite":invite["invite"]}),
        );
        for device in [&sam, &jo, &sam, &jo] {
            round(device);
        }
        Self {
            world,
            sam,
            jo,
            link,
            keys,
        }
    }

    fn other_handle(&self) -> Arc<Handle> {
        open_with_keychain(
            self.world.folder("sam").to_string_lossy().into_owned(),
            self.keys.clone(),
            self.link.clone(),
            true,
        )
        .unwrap()
    }

    fn pause(&self, path: &'static str) -> (std::thread::JoinHandle<Json>, mpsc::Sender<()>) {
        self.pause_command(path, json!({"do":"sync","include_hash":false}))
    }

    fn pause_command(
        &self,
        path: &'static str,
        command: Json,
    ) -> (std::thread::JoinHandle<Json>, mpsc::Sender<()>) {
        let (reached, waiting) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        *self.link.0.lock().unwrap() = Some(Pause {
            path,
            reached,
            resume,
        });
        let sam = self.sam.clone();
        let sync = std::thread::spawn(move || request(&sam, command));
        waiting.recv_timeout(Duration::from_secs(5)).unwrap();
        (sync, release)
    }
}

#[test]
fn a_late_collect_cannot_apply_for_another_person() {
    let pair = Pair::new();
    let user = ok(&pair.jo, json!({"do":"status"}))["person"].clone();
    ok(&pair.jo, json!({"do":"add_todo","title":"Incoming"}));
    round(&pair.jo);
    let other = pair.other_handle();
    let (sync, release) = pair.pause("/v1/collect");
    ok(
        &other,
        json!({"do":"set_device_person","person":user,"change":true}),
    );
    release.send(()).unwrap();
    let report = sync.join().unwrap();
    assert_eq!(report["error"], "record_changed", "{report}");
    assert!(ok(&pair.sam, json!({"do":"todos"}))["todos"]
        .as_array()
        .unwrap()
        .is_empty());
    round(&pair.sam);
    assert_eq!(
        ok(&pair.sam, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_late_send_receipt_stays_pending_until_the_next_collect() {
    let pair = Pair::new();
    let user = ok(&pair.jo, json!({"do":"status"}))["person"].clone();
    let sam = &pair.sam;
    let original = ok(sam, json!({"do":"status"}));
    ok(sam, json!({"do":"add_todo","id":"stamps","title":"Stamps"}));
    let other = pair.other_handle();
    let (sync, release) = pair.pause("/v1/send");
    for person in [user, original["person"].clone()] {
        ok(
            &other,
            json!({"do":"set_device_person","person":person,"change":true}),
        );
    }
    let before = ok(&other, json!({"do":"status"}));
    assert_ne!(before["access_revision"], original["access_revision"]);
    release.send(()).unwrap();
    assert_eq!(sync.join().unwrap()["error"], "record_changed");
    assert_eq!(ok(sam, json!({"do":"status"}))["unsent"], before["unsent"]);
    for device in [sam, &pair.jo, sam, &pair.jo] {
        round(device);
    }
    assert_eq!(ok(sam, json!({"do":"status"}))["unsent"], 0);
    assert_eq!(
        ok(&pair.jo, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        ok(sam, json!({"do":"snapshot"}))["hash"],
        ok(&pair.jo, json!({"do":"snapshot"}))["hash"]
    );
}

#[test]
fn a_save_finishes_while_the_mailbox_holds_an_accepted_bundle() {
    let pair = Pair::new();
    let sam = &pair.sam;
    let first = ok(sam, json!({"do":"add_todo","id":"pears","title":"Pears"}));
    let status = ok(sam, json!({"do":"status"}));
    let (sync, release) = pair.pause("/v1/send");
    let save =
        json!({"do":"add_todo","id":"bread","title":"Bread","if_access":status["access_revision"]});
    let now = Instant::now();
    let (sent, pending) = mpsc::channel();
    let (finished, saved) = std::thread::scope(|scope| {
        let command = save.clone();
        let submit = scope.spawn(move || {
            let result = request(sam, command);
            let _ = sent.send(());
            result
        });
        let finished = pending.recv_timeout(Duration::from_secs(1)).is_ok();
        println!(
            "save after {:?}, before network release={finished}",
            now.elapsed()
        );
        if finished {
            assert_eq!(ok(sam, json!({"do":"status"}))["unsent"], 2);
        }
        release.send(()).unwrap();
        (finished, submit.join().unwrap())
    });
    let report = sync.join().unwrap();
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(saved["ok"], true, "{saved}");
    assert_eq!(ok(sam, save)["entry"], saved["entry"]);
    for device in [sam, &pair.jo, sam, &pair.jo] {
        round(device);
    }
    let tasks = ok(&pair.jo, json!({"do":"todos"}));
    assert_eq!(tasks["todos"].as_array().unwrap().len(), 2);
    assert_ne!(first["entry"], saved["entry"]);
    assert_eq!(
        ok(sam, json!({"do":"snapshot"}))["hash"],
        ok(&pair.jo, json!({"do":"snapshot"}))["hash"]
    );
    assert!(finished, "save blocked behind the network");
}

fn photo(pair: &Pair, device: &Arc<Handle>, name: &str) -> Json {
    let id = ok(
        device,
        json!({"do":"add_entity","entity":{
            "name": name, "fields":{"type":"animal","kind":"dog"}
        }}),
    )["id"]
        .clone();
    let path = pair.world.folder(&format!("{name}.jpg"));
    std::fs::write(&path, [b"\xff\xd8\xff", name.as_bytes()].concat()).unwrap();
    ok(device, json!({"do":"set_photo","entity":id,"path":path}));
    ok(
        device,
        json!({"do":"entity_page","entity":id,"today":"2026-11-24"}),
    )["page"]["picture"]
        .clone()
}

#[test]
fn saves_finish_while_the_mailbox_holds_file_replies() {
    let pair = Pair::new();
    let sam = &pair.sam;
    let upload = photo(&pair, sam, "Biscuit");
    let mut late = Vec::new();
    for (action, path) in [
        ("send_files", "/v1/file/put"),
        ("fetch_files", "/v1/file/get"),
        ("fetch_file", "/v1/file/get"),
    ] {
        let mut cmd = json!({"do":action});
        let file = if action == "send_files" {
            upload.clone()
        } else {
            let file = photo(
                &pair,
                &pair.jo,
                if action == "fetch_files" {
                    "Pip"
                } else {
                    "Coco"
                },
            );
            ok(&pair.jo, json!({"do":"send_files"}));
            for device in [&pair.jo, sam, &pair.jo, sam] {
                round(device);
            }
            if action == "fetch_file" {
                cmd["file"] = file.clone();
            }
            file
        };
        let (transfer, release) = pair.pause_command(path, cmd);
        let save = json!({"do":"add_todo", "id":action,"title":format!("Check {action}")});
        let (sent, pending) = mpsc::channel();
        let now = Instant::now();
        let reply = std::thread::scope(|scope| {
            let input = save.clone();
            let submit = scope.spawn(move || {
                let result = request(sam, input);
                let _ = sent.send(());
                result
            });
            if pending.recv_timeout(Duration::from_secs(1)).is_err() {
                late.push(action);
            }
            println!("save during {action} after {:?}", now.elapsed());
            release.send(()).unwrap();
            submit.join().unwrap()
        });
        let result = transfer.join().unwrap();
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(reply["ok"], true, "{reply}");
        assert_eq!(ok(sam, save)["entry"], reply["entry"]);
        match action {
            "send_files" => assert_eq!(result["sent"], json!([file])),
            "fetch_files" => assert_eq!(result["fetched"], json!([file])),
            _ => assert!(result["path"].is_string()),
        }
    }
    for device in [sam, &pair.jo, sam, &pair.jo] {
        round(device);
    }
    assert_eq!(
        ok(&pair.jo, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        ok(&pair.jo, json!({"do":"fetch_files"}))["fetched"],
        json!([upload])
    );
    assert_eq!(
        ok(sam, json!({"do":"snapshot"}))["hash"],
        ok(&pair.jo, json!({"do":"snapshot"}))["hash"]
    );
    assert!(late.is_empty(), "saves blocked behind {late:?}");
}

/// Exercise the installed writer through all pages in a long catch-up.
/// Set HF_GROWTH_TASKS to 100, 3300 or 20000. Keep the mailbox in memory.
#[test]
#[ignore = "local growth measurement, run optimized with --nocapture"]
fn foreground_during_catchup() {
    let n: usize = std::env::var("HF_GROWTH_TASKS")
        .map(|s| s.parse().expect("numeric HF_GROWTH_TASKS"))
        .unwrap_or(3300);
    assert!(matches!(n, 100 | 3300 | 20000));
    let pair = Pair::new();
    let sam = &pair.sam;
    let jo = &pair.jo;
    let start = Instant::now();
    for i in 0..n {
        ok(
            jo,
            json!({"do":"add_todo","id":format!("todo{i}"),"title":format!("Rivera service {i:05}")}),
        );
    }
    println!("seeded {n} in {:?}", start.elapsed());
    let send = Instant::now();
    let mut while_sending = Vec::new();
    let mut outgoing = Vec::new();
    std::thread::scope(|scope| {
        let upload = scope.spawn(|| round(jo));
        while !upload.is_finished() && outgoing.len() < 21 {
            // The first edit usually lands while the queue is still being
            // prepared. Keep sampling as successive bundles are confirmed.
            std::thread::sleep(Duration::from_millis(10));
            let action = json!({"do":"add_todo","id":format!("out{}",outgoing.len()),
                "title":format!("Fruit {}",outgoing.len())});
            let before = Instant::now();
            let receipt = ok(jo, action.clone());
            while_sending.push(before.elapsed());
            outgoing.push((action, receipt["entry"].clone()));
        }
        assert!(upload.join().unwrap()["stopped"].is_null());
    });
    println!(
        "sent in {:?}, upload waits {while_sending:?}",
        send.elapsed()
    );
    for (action, entry) in &outgoing {
        assert_eq!(ok(jo, action.clone())["entry"], *entry);
    }
    round(jo);
    assert_eq!(ok(jo, json!({"do":"status"}))["unsent"], 0);
    let n = n + outgoing.len();
    let db = rusqlite::Connection::open_with_flags(
        pair.world.folder("sam/household.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let count = || {
        db.query_row("SELECT count(*) FROM todo", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(count(), 0);
    let begin = Instant::now();
    let mut edits = Vec::new();
    let mut reads = Vec::new();
    let mut saves = Vec::new();
    let apply = std::thread::scope(|scope| {
        let catchup = scope.spawn(|| round(sam));
        while !catchup.is_finished() && edits.len() < 21 {
            // Spread samples over the whole backlog, including the tail.
            let received = count() as usize - edits.len();
            if received <= edits.len() * n / 21 {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            let view = Instant::now();
            let status = ok(sam, json!({"do":"status"}));
            reads.push(view.elapsed());
            let action = json!({"do":"add_todo","id":format!("edit{}",edits.len()),
                "title":format!("Bread {}",edits.len()),"if_access":status["access_revision"]});
            let before = Instant::now();
            let receipt = ok(sam, action.clone());
            saves.push(before.elapsed());
            edits.push((action, receipt["entry"].clone()));
            println!(
                "after {received}/{n} received, elapsed {:?}",
                begin.elapsed()
            );
        }
        let reply = catchup.join().unwrap();
        assert!(reply["stopped"].is_null());
        begin.elapsed()
    });
    println!("catch-up {apply:?}, {} concurrent edits", edits.len());
    assert!(!edits.is_empty());
    for (cmd, entry) in &edits {
        assert_eq!(ok(sam, cmd.clone())["entry"], *entry);
    }
    for handle in [sam, jo, sam, jo] {
        round(handle);
    }
    let mut idle = Vec::new();
    for _ in 0..21 {
        let now = Instant::now();
        assert!(round(sam)["stopped"].is_null());
        idle.push(now.elapsed());
    }
    for (name, mut times) in [
        ("outgoing", while_sending),
        ("read", reads),
        ("save", saves),
        ("idle", idle),
    ] {
        println!("{name} samples {times:?}");
        times.sort();
        println!(
            "{name} median {:?} p95 {:?} max {:?}",
            times[times.len() / 2],
            times[times.len() * 95 / 100],
            times.last().unwrap()
        );
    }
    assert_eq!(count(), (n + edits.len()) as i64);
    assert_eq!(
        ok(sam, json!({"do":"snapshot"}))["hash"],
        ok(jo, json!({"do":"snapshot"}))["hash"]
    );
}
