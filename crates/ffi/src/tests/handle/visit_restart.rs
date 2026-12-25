//! Parent and child use separate processes and the same temporary copy.
//! Hold the child at the test-only lost-reply boundary until it is killed.
use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};

#[test]
fn kill_after_visit_commit_then_retry_and_undo_on_sams_tablet() {
    const CHILD: &str = "HF_TEST_VISIT_CHILD";
    const READY: &str = "visit committed";
    if let Some(path) = std::env::var_os(CHILD) {
        let mut sam = Session::open(std::path::Path::new(&path)).unwrap();
        let mut request = String::new();
        std::io::stdin().read_line(&mut request).unwrap();
        sam.crash_after_effect = true;
        assert_eq!(
            go(&mut sam, serde_json::from_str(&request).unwrap())["error"],
            "crashed_for_the_test"
        );
        println!("{READY}");
        std::io::stdout().flush().unwrap();
        // Closing the parent also closes the pipe.
        let _ = std::io::stdin().read_exact(&mut [0]);
        panic!("expected a process kill");
    }

    let w = World::new();
    let (mut sam, mut jo, mut tablet) = (w.device("phone"), w.device("jo"), w.device("tablet"));
    riveras(&w, &mut sam, &mut jo);
    let person = ok(&mut sam, json!({"do":"status"}))["person"].clone();
    let invite = ok(&mut sam, json!({"do":"invite","adult":true}));
    ok(
        &mut tablet,
        json!({"do":"join","invite":invite["invite"],"person":person,"device_type":"tablet"}),
    );
    let entity = ok(&mut sam,json!({"do":"add_entity","entity":{"name":"The Honda","fields":{"type":"vehicle","kind":"car"}}}))["id"].clone();
    settle(&mut [&mut sam, &mut jo, &mut tablet]);
    let visit = json!({"do":"save_service","id":"service-once","entity":entity,"track_delivery":true,
        "service":{"work":["oil_change"],"note":"Rivera visit"}});
    drop(sam);
    let path = w.dir.path().join("phone");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            std::thread::current().name().unwrap(),
            "--nocapture",
        ])
        .env(CHILD, &path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.as_mut().unwrap(), "{visit}").unwrap();
    let ready = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .any(|line| line.unwrap() == READY);
    if !ready {
        panic!("child stopped early: {:?}", child.wait());
    }
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());

    let mut sam = w.device("phone");
    assert!(sam
        .ops
        .journal
        .lookup("service-once")
        .unwrap()
        .unwrap()
        .reply
        .is_none());
    let read = json!({"do":"service_delivery","entity":entity});
    let pending = ok(&mut sam, read.clone())["pending"].take();
    assert_eq!(pending["state"], "committed");
    let saved = ok(&mut sam, visit.clone());
    assert_eq!(saved["repeated"], true);
    for key in ["id", "entry"] {
        assert_eq!(saved[key], pending["receipt"][key]);
    }
    let mut altered = visit.clone();
    altered["service"]["note"] = json!("Different work");
    fails(&mut sam, altered, "id_reused");
    ok(
        &mut sam,
        json!({"do":"acknowledge_service","entity":entity,"delivery":"service-once"}),
    );
    settle(&mut [&mut sam, &mut jo, &mut tablet]);
    let records = |device: &mut Session| {
        ok(
            device,
            json!({"do":"entity_page","entity":entity,"today":"2026-12-22"}),
        )["page"]["service"]["records"]
            .take()
    };
    for device in [&mut sam, &mut jo, &mut tablet] {
        let rows = records(device);
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert_eq!(rows[0]["id"], saved["id"]);
        assert!(ok(device, read.clone())["pending"].is_null());
    }
    let undo = json!({"do":"undo","entry":saved["entry"],"id":"reverse-once"});
    let done = ok(&mut tablet, undo.clone());
    assert_eq!(ok(&mut tablet, undo)["entry"], done["entry"]);
    settle(&mut [&mut sam, &mut jo, &mut tablet]);
    assert_eq!(ok(&mut sam, visit)["entry"], saved["entry"]);
    settle(&mut [&mut sam, &mut jo, &mut tablet]);
    agree(&mut [&mut sam, &mut jo, &mut tablet]);
    for device in [&mut sam, &mut jo, &mut tablet] {
        assert_eq!(records(device), json!([]));
        assert!(ok(device, read.clone())["pending"].is_null());
    }
}
