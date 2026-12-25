//! Exercise the same Arc<Handle> and the same two sessions the installed apps use.
mod growth;
mod visit_restart;
mod visits;

use super::*;
use crate::{Code, Failure, Handle};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Barrier,
};
#[cfg(feature = "ask-agent")]
use std::time::Duration;
use std::time::Instant;

fn run(handle: &Arc<Handle>, cmd: Json) -> Json {
    serde_json::from_str(&crate::command(handle.clone(), cmd.to_string())).unwrap()
}

#[track_caller]
fn accepted(handle: &Arc<Handle>, cmd: Json) -> Json {
    let r = run(handle, cmd.clone());
    assert_eq!(r["ok"], true, "{cmd} gave {r}");
    r
}

#[test]
fn only_confirmed_corruption_allows_database_recovery() {
    let w = World::new();
    for name in ["household.sqlite", "commands.sqlite"] {
        let path = w.dir.path().join(name);
        std::fs::create_dir_all(&path).unwrap();
        let bad = path.join(name);
        let invalid = b"this is an invalid SQLite header";
        std::fs::write(&bad, invalid).unwrap();
        let failure = crate::opened(Box::new(move || Session::open(&path)));
        let Err(crate::OpenError::Failed { code, .. }) = failure else {
            panic!("corrupt database unexpectedly opened")
        };
        assert_eq!(code, "damaged_store");
        assert_eq!(std::fs::read(&bad).unwrap(), invalid);
    }
    for code in [
        rusqlite::ffi::SQLITE_BUSY,
        rusqlite::ffi::SQLITE_LOCKED,
        rusqlite::ffi::SQLITE_FULL,
    ] {
        let error = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
        assert_eq!(Failure::opening_sql(error).code, Code::Storage);
    }
}

#[test]
fn a_decoded_but_damaged_identity_has_an_explicit_open_failure() {
    use homefellow_core::{KeyItem, KeyStore, MemoryKeyStore};
    let w = World::new();
    let path = w.dir.path().join("sam");
    let mut keys = MemoryKeyStore::new();
    keys.put(KeyItem::Identity, &[1]).unwrap();
    let original = keys.clone();
    let failure = crate::opened(Box::new(move || {
        Session::open_with(&path, Box::new(keys.clone()), None)
    }));
    let Err(crate::OpenError::Failed { code, .. }) = failure else {
        panic!("corrupt identity unexpectedly opened")
    };
    assert_eq!(code, "damaged_keys");
    assert_eq!(
        original.get(KeyItem::Identity).unwrap().unwrap().as_slice(),
        &[1]
    );
}

#[test]
fn an_unconfigured_save_keeps_the_same_refusal_with_an_id() {
    let w = World::new();
    let path = w.dir.path().join("sam");
    let handle = crate::opened(Box::new(move || Session::open(&path))).unwrap();
    let mut request = json!({"do":"add_todo","title":"Pears"});
    assert_eq!(run(&handle, request.clone())["error"], "not_set_up");
    request["id"] = json!("before-setup");
    assert_eq!(run(&handle, request.clone())["error"], "not_set_up");
    request["if_access"] = json!("a".repeat(64));
    assert_eq!(run(&handle, request)["error"], "record_changed");
}

#[test]
fn a_failed_reader_refresh_cannot_keep_serving_the_old_session() {
    let w = World::new();
    let path = w.dir.path().join("sam");
    let opens = Arc::new(AtomicUsize::new(0));
    let counter = opens.clone();
    let handle = crate::opened(Box::new(move || {
        if counter.fetch_add(1, Ordering::SeqCst) == 2 {
            return Err(Failure::new(Code::Storage, "injected reader error"));
        }
        Session::open(&path)
    }))
    .unwrap();
    // Preserve the writer's actual receipt. The next read must report the
    // missing replacement, then a retry must re-open the reader.
    accepted(
        &handle,
        json!({"do":"start","household":"The Riveras","name":"Sam","mailbox":w.url}),
    );
    let failure = run(&handle, json!({"do":"status"}));
    assert_eq!(
        failure["error"], "storage",
        "reader failure hidden: {failure}"
    );
    assert_eq!(accepted(&handle, json!({"do":"status"}))["state"], "member");
    assert_eq!(opens.load(Ordering::SeqCst), 4);
}

#[test]
fn a_temporary_open_failure_keeps_the_writer_and_reader_usable() {
    let w = World::new();
    let path = w.dir.path().join("sam");
    let opens = Arc::new(AtomicUsize::new(0));
    let counter = opens.clone();
    let handle = crate::opened(Box::new(move || {
        if counter.fetch_add(1, Ordering::SeqCst) == 3 {
            return Err(Failure::new(Code::Storage, "injected edit error"));
        }
        Session::open(&path)
    }))
    .unwrap();
    accepted(
        &handle,
        json!({"do":"start","household":"The Riveras","name":"Sam","mailbox":w.url}),
    );
    let save = json!({"do":"add_todo","id":"bread","title":"Bread"});
    let writer = &handle.writer;
    let receipt = writer.run(
        Some("sync"),
        || {
            writer.exchange(|| {
                assert_eq!(run(&handle, save.clone())["error"], "storage");
                assert_eq!(accepted(&handle, json!({"do":"status"}))["state"], "member");
                let mut stale = save.clone();
                stale["if_access"] = json!("a".repeat(64));
                assert_eq!(run(&handle, stale)["error"], "record_changed");
                accepted(&handle, save.clone())["entry"].clone()
            })
        },
        || unreachable!(),
    );
    assert_eq!(accepted(&handle, save)["entry"], receipt);
    assert_eq!(
        accepted(&handle, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(opens.load(Ordering::SeqCst), 6);
}

#[test]
fn only_a_projection_or_external_runtime_work_can_use_the_reader() {
    use homefellow_commands::{native_policy, Effect};
    for (name, kind) in crate::COMMAND_META {
        let effect = native_policy(name).unwrap().effect;
        if matches!(
            effect,
            Effect::Turn | Effect::Local | Effect::Household | Effect::Membership
        ) {
            assert_ne!(*kind, crate::CommandKind::Read, "durable effect {name}");
        }
    }
}

/// All callers start a wave at the same barrier. Count every refusal even
/// though a retry on a different connection could hide a lost action.
fn competing_sessions(separate: bool) {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    riveras(&w, &mut sam, &mut jo);
    drop(sam);
    ok(&mut jo, json!({"do":"add_todo","title":"Jo's reminder"}));
    ok(&mut jo, json!({"do":"sync"}));
    let open = || crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
    let first = open();
    let second = if separate { open() } else { first.clone() };
    const STEPS: usize = 48;
    let wave = Barrier::new(3);
    let worker = |track: usize, handle: &Arc<Handle>| {
        let mut failures = Vec::new();
        let mut waits = Vec::new();
        for n in 0..STEPS {
            let cmd = match track {
                0 => json!({"do":"add_todo","id":format!("save-{n}"),"title":format!("Task {n}")}),
                1 if n % 12 == 0 => json!({"do":"sync"}),
                1 => {
                    json!({"do":"add_todo","id":format!("second-{n}"),"title":format!("Another {n}")})
                }
                _ => json!({"do":"ask","question":"Which to-dos are due?"}),
            };
            wave.wait();
            let started = Instant::now();
            let result = run(handle, cmd);
            waits.push(started.elapsed().as_micros());
            if result["ok"] != true {
                failures.push((n, result["error"].clone()));
            }
        }
        (failures, waits)
    };
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| worker(0, &first));
        let b = s.spawn(|| worker(1, &second));
        let c = s.spawn(|| worker(2, &first));
        [a.join().unwrap(), b.join().unwrap(), c.join().unwrap()]
    });
    let tasks = accepted(&first, json!({"do":"todos"}))["todos"]
        .as_array()
        .unwrap()
        .len();
    let chats = accepted(&first, json!({"do":"ask_chats"}))["chats"]
        .as_array()
        .unwrap()
        .len();
    let failures = results.iter().flat_map(|(f, _)| f).collect::<Vec<_>>();
    let mut waits = results.iter().flat_map(|(_, w)| w).collect::<Vec<_>>();
    waits.sort_unstable();
    println!("separate={separate} calls={} failed={} p50_us={} p95_us={} max_us={} tasks={tasks} chats={chats}",
        waits.len(), failures.len(), waits[waits.len()/2], waits[waits.len()*95/100], waits.last().unwrap());
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(tasks, STEPS * 2 - STEPS / 12 + 1);
    assert_eq!(chats, STEPS);
    accepted(&first, json!({"do":"sync"}));
    ok(&mut jo, json!({"do":"sync"}));
    assert_eq!(
        ok(&mut jo, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        tasks
    );
}

#[test]
fn one_handle_receives_while_asking_and_saving() {
    competing_sessions(false)
}

#[test]
fn a_read_cannot_return_the_old_person_after_another_handle_switches() {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    riveras(&w, &mut sam, &mut jo);
    let other = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    drop(sam);
    let open = || crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
    let a = open();
    let b = open();
    let read = a.reader.lock().unwrap().read(&a.open_session, |reader| {
        let before = reader.run(r#"{"do":"status"}"#);
        accepted(
            &b,
            json!({"do":"set_device_person","person":other,"change":true}),
        );
        before
    });
    assert_eq!(read.unwrap_err().code, Code::RecordChanged);
    assert_eq!(accepted(&a, json!({"do":"status"}))["person"], other);
}

#[cfg(feature = "ask-agent")]
#[test]
fn scripted_model_waits_outside_the_write_session() {
    scripted_model(WhilePaused::Continue)
}

#[cfg(feature = "ask-agent")]
#[test]
fn reassignment_retires_a_paused_turn_before_the_model_can_answer() {
    scripted_model(WhilePaused::Reassign)
}

#[cfg(feature = "ask-agent")]
#[test]
fn a_second_handle_can_cancel_without_an_old_model_answer_leaking_into_the_next_question() {
    scripted_model(WhilePaused::Stop)
}

#[cfg(feature = "ask-agent")]
enum WhilePaused {
    Continue,
    Stop,
    Reassign,
}

#[cfg(feature = "ask-agent")]
fn scripted_model(action: WhilePaused) {
    use std::io::{Read, Write};
    use std::sync::mpsc;
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    riveras(&w, &mut sam, &mut jo);
    drop(sam);
    let handle = crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (armed, ready) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let limit = Duration::from_secs(15);
    let model = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(limit)).unwrap();
        let mut buf = [0; 8192];
        let mut input = Vec::new();
        loop {
            let read = stream.read(&mut buf).unwrap();
            assert!(read > 0 && input.len() < 1024 * 1024);
            input.extend_from_slice(&buf[..read]);
            if let Some(offset) = input.windows(4).position(|w| w == b"\r\n\r\n") {
                let header = String::from_utf8_lossy(&input[..offset]).to_ascii_lowercase();
                let n = header
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .unwrap()
                    .trim()
                    .parse::<usize>()
                    .unwrap();
                if input.len() >= offset + 4 + n {
                    break;
                }
            }
        }
        armed.send(()).unwrap();
        wait.recv_timeout(limit).unwrap();
        let body = concat!(
            "data: {\"id\":\"test\",\"object\":\"chat.completion.chunk\",\"created\":0,\"model\":\"scripted\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Good morning.\"},\"finish_reason\":null}]}\n\n",
            "data: {\"id\":\"test\",\"object\":\"chat.completion.chunk\",\"created\":0,\"model\":\"scripted\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
            "data: [DONE]\n\n");
        let sent = write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
        // A stop may already have closed the client side.
        sent.is_ok()
    });
    accepted(
        &handle,
        json!({"do":"set_ask_model","model":{"kind":"address","url":url,"model":"m"}}),
    );
    let chat = accepted(&handle, json!({"do":"ask","question":"Hello"}))["chat"].clone();
    let step = json!({"do":"ask_step","chat":chat,"today":"2026-11-24"});
    assert_eq!(accepted(&handle, step.clone())["state"], "working");
    ready.recv_timeout(limit).unwrap();
    let t = Instant::now();
    ok(&mut jo, json!({"do":"add_todo","title":"Jo's reminder"}));
    ok(&mut jo, json!({"do":"sync"}));
    accepted(&handle, json!({"do":"sync"}));
    let cmd = json!({"do":"add_todo","id":"while-asking","title":"Pick up pears"});
    let receipt = accepted(&handle, cmd.clone());
    assert_eq!(accepted(&handle, cmd)["entry"], receipt["entry"]);
    assert_eq!(
        accepted(&handle, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    println!(
        "model paused, sync, save, retry and read took {:?}",
        t.elapsed()
    );
    if !matches!(action, WhilePaused::Continue) {
        let other = crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
        let first = accepted(&handle, json!({"do":"status"}))["person"].clone();
        let next = ok(&mut jo, json!({"do":"status"}))["person"].clone();
        if matches!(action, WhilePaused::Reassign) {
            accepted(
                &other,
                json!({"do":"set_device_person","person":next,"change":true}),
            );
            assert_eq!(
                accepted(&handle, json!({"do":"ask_chats"}))["chats"],
                json!([])
            );
            accepted(
                &other,
                json!({"do":"set_device_person","person":first,"change":true}),
            );
        } else {
            assert_eq!(
                accepted(&other, json!({"do":"ask_stop","chat":chat}))["line"]["ending"],
                "stopped"
            );
        }
        release.send(()).unwrap();
        model.join().unwrap();
        let after = accepted(&handle, json!({"do":"ask_chat","chat":chat}));
        assert_eq!(after["working"], false, "stale background call");
        assert_eq!(after["lines"].as_array().unwrap().len(), 2);
        assert_eq!(after["lines"][1]["ending"], "stopped");
        assert_eq!(after["lines"][1]["text"], "");
        assert_eq!(run(&handle, step)["error"], "ask_nothing_asked");
        accepted(&other, json!({"do":"ask","chat":chat,"question":"Hello"}));
        assert_eq!(
            accepted(&handle, json!({"do":"ask_stop","chat":chat}))["line"]["text"],
            ""
        );
        return;
    }
    release.send(()).unwrap();
    assert!(model.join().unwrap());
    let until = Instant::now() + limit;
    loop {
        let result = accepted(&handle, step.clone());
        if result["state"] == "done" {
            assert_eq!(result["line"]["text"], "Good morning.");
            break;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn separate_handles_receive_while_asking_and_saving() {
    competing_sessions(true)
}

#[test]
fn concurrent_first_opens_agree_on_one_device() {
    let w = World::new();
    let path = w.dir.path().join("sam").to_string_lossy().into_owned();
    let ready = Barrier::new(4);
    let worker = || {
        ready.wait();
        let handle = crate::open(path.clone()).unwrap();
        let status = accepted(&handle, json!({"do":"status"}));
        status["device"].as_str().unwrap().to_owned()
    };
    let ids = std::thread::scope(|s| {
        let workers: Vec<_> = (0..4).map(|_| s.spawn(worker)).collect();
        workers
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert!(ids.iter().all(|id| id == &ids[0]));
}

#[test]
fn a_queued_save_cannot_follow_a_device_through_an_actor_change() {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    riveras(&w, &mut sam, &mut jo);
    let other = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    let original = ok(&mut sam, json!({"do":"status"}));
    let before = original["access_revision"].clone();
    // V1 caller, independently assembling the delivery key.
    let columns = sam.ops.device.store().device_access_revisions().unwrap();
    let key = json!([
        original["household"],
        original["device"],
        original["role"],
        original["person"],
        columns
    ]);
    assert_eq!(before, crate::journal::hash(&key.to_string()));
    let second = crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
    sam.before_dispatch = Some(Box::new(move || {
        accepted(
            &second,
            json!({"do":"set_device_person","person":other,"change":true}),
        );
        accepted(
            &second,
            json!({"do":"set_device_person","person":original["person"],"change":true}),
        );
    }));
    let request =
        json!({"do":"add_todo","id":"sam-queued","title":"Private task","if_access":before});
    let result: Json = serde_json::from_str(&sam.run(&request.to_string())).unwrap();
    assert_eq!(result["error"], "record_changed", "{result}");
    assert!(todos(&mut sam).is_empty());
    ok(
        &mut sam,
        json!({"do":"add_todo","id":"sam-next","title":"Review receipt"}),
    );
    assert_eq!(todos(&mut sam).len(), 1);
}

#[test]
fn a_personal_chat_and_auto_add_do_not_follow_a_reassigned_device() {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    riveras(&w, &mut sam, &mut jo);
    let first = ok(&mut sam, json!({"do":"status"}))["person"].clone();
    let next = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    drop(sam);
    let open = || crate::open(w.dir.path().join("sam").to_string_lossy().into_owned()).unwrap();
    let a = open();
    let b = open();
    let question = json!({"do":"ask","question":"Where is my note?","id":"personal-turn"});
    let chat = accepted(&a, question.clone())["chat"].clone();
    let stop = json!({"do":"ask_stop","chat":chat,"id":"finish-turn"});
    accepted(&a, stop.clone());
    accepted(&a, json!({"do":"set_ask_changes_policy","mode":"auto_add"}));
    accepted(
        &a,
        json!({"do":"set_ask_model","model":{"kind":"address","url":"http://127.0.0.1","model":"sam"}}),
    );
    accepted(
        &b,
        json!({"do":"set_device_person","person":next,"change":true}),
    );
    assert_eq!(accepted(&a, json!({"do":"ask_chats"}))["chats"], json!([]));
    for op in ["ask_chat", "ask_delete_chat", "ask_stop"] {
        assert_eq!(
            run(&a, json!({"do":op,"chat":chat}))["error"],
            "ask_no_such_chat"
        );
    }
    for cmd in [question, stop] {
        assert_eq!(run(&b, cmd)["error"], "id_reused");
    }
    assert_eq!(
        accepted(&a, json!({"do":"ask_changes_policy"}))["policy"]["mode"],
        "confirm_all"
    );
    assert_eq!(accepted(&a, json!({"do":"ask_model"}))["model"], Json::Null);
    let own = accepted(&b, json!({"do":"ask","question":"What is my next event?"}))["chat"].clone();
    accepted(
        &a,
        json!({"do":"set_device_person","person":first,"change":true}),
    );
    drop((a, b));
    let back = open();
    let result = accepted(&back, json!({"do":"ask_chats"}));
    assert_eq!(result["chats"].as_array().unwrap().len(), 1);
    assert_eq!(result["chats"][0]["id"], chat);
    assert_ne!(chat, own);
    assert_eq!(
        accepted(&back, json!({"do":"ask_changes_policy"}))["policy"]["mode"],
        "auto_add"
    );
    assert_eq!(
        accepted(&back, json!({"do":"ask_model"}))["model"]["model"],
        "sam"
    );
}

#[cfg(feature = "ask-agent")]
#[test]
fn pausing_one_device_does_not_cancel_the_other_persons_model() {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    riveras(&w, &mut sam, &mut jo);
    drop((sam, jo));
    let open =
        |name: &str| crate::open(w.dir.path().join(name).to_string_lossy().into_owned()).unwrap();
    let sam = open("sam");
    let jo = open("jo");
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let begin = |handle: &Arc<Handle>| {
        accepted(
            handle,
            json!({"do":"set_ask_model","model":{"kind":"address","url":url,"model":"scripted"}}),
        );
        let chat =
            accepted(handle, json!({"do":"ask","question":"What is on today?"}))["chat"].clone();
        accepted(
            handle,
            json!({"do":"ask_step","chat":chat,"today":"2026-11-24"}),
        );
        chat
    };
    let left = begin(&sam);
    let right = begin(&jo);
    assert_eq!(accepted(&sam, json!({"do":"ask_pause"}))["paused"], 1);
    assert_eq!(
        accepted(&jo, json!({"do":"ask_chat","chat":right}))["working"],
        true
    );
    assert_eq!(
        run(&jo, json!({"do":"ask_stop","chat":left}))["error"],
        "ask_no_such_chat"
    );
    assert_eq!(accepted(&jo, json!({"do":"ask_pause"}))["paused"], 1);
    for (handle, chat) in [(&sam, left), (&jo, right)] {
        assert_eq!(
            accepted(handle, json!({"do":"ask_stop","chat":chat}))["line"]["ending"],
            "stopped"
        );
    }
}

#[test]
fn a_late_stop_or_poll_cannot_consume_the_next_identical_question() {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    riveras(&w, &mut sam, &mut jo);
    ok(
        &mut sam,
        json!({"do":"set_ask_model","model":{"kind":"on_device","file":"missing.gguf"}}),
    );
    let first = ok(&mut sam, json!({"do":"ask","question":"Hello?"}));
    let chat = &first["chat"];
    let old = &first["turn"];
    let mut second = w.device("sam");
    let next = ok(
        &mut second,
        json!({"do":"ask","chat":chat,"question":"Hello?"}),
    );
    assert_ne!(&next["turn"], old);
    for op in ["ask_step", "ask_stop"] {
        fails(
            &mut sam,
            json!({"do":op,"chat":chat,"turn":old,"today":"2026-11-24"}),
            "record_changed",
        );
        assert_eq!(
            ok(&mut second, json!({"do":"ask_chat","chat":chat}))["waiting"],
            true
        );
    }
    let ended = ok(
        &mut sam,
        json!({"do":"ask_stop","chat":chat,"turn":next["turn"]}),
    );
    assert_eq!(ended["line"]["ending"], "stopped");
    assert_eq!(
        ok(&mut second, json!({"do":"ask_chat","chat":chat}))["lines"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

#[test]
fn losing_the_process_between_received_entries_replays_only_the_suffix() {
    const CHILD: &str = "HF_TEST_RECEIVED_PREFIX";
    if std::env::var_os(CHILD).is_some() {
        let mut sam = Session::open(std::path::Path::new("sam")).unwrap();
        sam.ops.device.set_receive_checkpoint(|store| {
            if store.rows("todo", false)?.len() == 1 {
                std::process::exit(86);
            }
            Ok(())
        });
        ok(&mut sam, json!({"do":"sync"}));
        panic!("missed interruption");
    }
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let position = |s: &Session| s.ops.device.store().local_get("sync.collected_to").unwrap();
    let before = position(&sam);
    drop(sam);
    let mut entries = Vec::new();
    for title in ["Apples", "Bread", "Pears"] {
        entries.push(ok(&mut jo, json!({"do":"add_todo","title":title}))["entry"].clone());
    }
    ok(&mut jo, json!({"do":"sync"}));
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "tests::handle::losing_the_process_between_received_entries_replays_only_the_suffix",
        ])
        .env(CHILD, "1")
        .current_dir(w.dir.path())
        .status()
        .unwrap();
    assert_eq!(child.code(), Some(86));
    let mut sam = w.device("sam");
    assert_eq!(
        position(&sam),
        before,
        "an incomplete bundle was acknowledged"
    );
    let tasks = ok(&mut sam, json!({"do":"todos"}));
    assert_eq!(tasks["todos"].as_array().unwrap().len(), 1);
    assert_eq!(tasks["todos"][0]["title"], "Apples");
    let sync = ok(&mut sam, json!({"do":"sync"}));
    assert_eq!(sync["received"], json!(entries[1..]));
    assert_ne!(position(&sam), before);
    assert_eq!(ok(&mut sam, json!({"do":"sync"}))["received"], json!([]));
    assert_eq!(
        ok(&mut sam, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    agree(&mut [&mut sam, &mut jo]);
    // An Undo attributed to Sam cannot take back Jo's work. It takes
    // effect when the original author uses the second device.
    ok(&mut sam, json!({"do":"undo","entry":entries[1]}));
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    assert_eq!(
        ok(&mut jo, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let author = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    ok(
        &mut sam,
        json!({"do":"set_device_person","person":author,"change":true}),
    );
    let undo = json!({"do":"undo","id":"undo-bread","entry":entries[1]});
    let receipt = ok(&mut sam, undo.clone());
    assert_eq!(receipt["entry"], ok(&mut sam, undo)["entry"]);
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
    let after = ok(&mut jo, json!({"do":"todos"}));
    let mut titles: Vec<_> = after["todos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect();
    titles.sort();
    assert_eq!(titles, ["Apples", "Pears"]);
}

#[test]
fn an_actor_round_trip_during_a_receive_handoff_stops_both_old_actions() {
    use std::sync::mpsc;
    use std::time::Duration;

    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    riveras(&w, &mut sam, &mut jo);
    let original = ok(&mut sam, json!({"do":"status"}));
    let other_person = ok(&mut jo, json!({"do":"status"}))["person"].clone();
    drop(sam);
    for title in ["Apples", "Pears"] {
        ok(&mut jo, json!({"do":"add_todo","title":title}));
    }
    ok(&mut jo, json!({"do":"sync"}));

    // The other open handle reassigns this copy while a foreground
    // edit obtains its temporary connection, then restores the name.
    let path = w.dir.path().join("sam");
    let independent = crate::open(path.to_string_lossy().into_owned()).unwrap();
    let first_person = original["person"].clone();
    let opens = AtomicUsize::new(0);
    let handle = crate::opened(Box::new(move || {
        if opens.fetch_add(1, Ordering::SeqCst) == 2 {
            for person in [&other_person, &first_person] {
                accepted(
                    &independent,
                    json!({"do":"set_device_person","person":person,"change":true}),
                );
            }
        }
        Session::open(&path)
    }))
    .unwrap();
    let (start, ready) = mpsc::channel();
    let writer = handle.writer.clone();
    let issued = std::sync::atomic::AtomicBool::new(false);
    handle
        .session
        .lock()
        .unwrap()
        .ops
        .device
        .set_receive_checkpoint(move |store| {
            if store.rows("todo", false)?.len() == 1 && !issued.swap(true, Ordering::SeqCst) {
                start.send(()).unwrap();
                let bound = Instant::now() + Duration::from_secs(5);
                while !writer.has_waiting_edit() {
                    assert!(Instant::now() < bound, "no queued foreground edit");
                    std::thread::yield_now();
                }
            }
            writer.between_entries(store)
        });
    let sync = std::thread::scope(|scope| {
        let device = handle.clone();
        let edit=scope.spawn(move || {
            ready.recv_timeout(Duration::from_secs(5)).unwrap();
            run(&device,json!({"do":"add_todo","title":"Bread","id":"bread","if_access":original["access_revision"]}))
        });
        let sync = run(&handle, json!({"do":"sync","include_hash":false}));
        assert_eq!(edit.join().unwrap()["error"], "record_changed");
        sync
    });
    assert_eq!(sync["error"], "record_changed", "{sync}");
    assert_eq!(
        accepted(&handle, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    accepted(&handle, json!({"do":"sync"}));
    assert_eq!(
        accepted(&handle, json!({"do":"todos"}))["todos"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    drop(handle);
    let mut sam = w.device("sam");
    settle(&mut [&mut sam, &mut jo]);
    agree(&mut [&mut sam, &mut jo]);
}
