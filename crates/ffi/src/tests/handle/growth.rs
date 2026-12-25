//! Local release measurements on the installed clients' two-session path.
//! Keep timings diagnostic. The ordering, visibility, reader replacement and
//! recovery checks below have to hold even on a very slow test machine.

use super::*;
use std::sync::Mutex;
use std::time::Duration;

fn report(label: &str, samples: &mut [Duration]) {
    samples.sort();
    println!(
        "{label} n={} median {:?} p95 {:?} max {:?}",
        samples.len(),
        samples[samples.len() / 2],
        samples[samples.len() * 95 / 100],
        samples.last().unwrap()
    );
}

#[test]
#[ignore = "release growth check with eight enrolled devices, 200 chats and 20,000 tasks"]
fn reader_replacement_and_recovery_over_time() {
    let w = World::new();
    let mut sam = w.device("sam");
    let mut jo = w.device("jo");
    let words = riveras(&w, &mut sam, &mut jo);
    let person = ok(&mut sam, json!({"do":"status"}))["person"].clone();
    for i in 2..8 {
        let invite = ok(&mut sam, json!({"do":"invite","adult":true}))["invite"].clone();
        let mut extra = w.device(&format!("device-{i}"));
        ok(
            &mut extra,
            json!({"do":"join","invite":invite,"person":person,"device_name":format!("Tablet {i}")}),
        );
        settle(&mut [&mut sam, &mut jo, &mut extra]);
    }
    ok(&mut jo, json!({"do":"set_offline","offline":true}));
    drop(sam);

    let path = w.dir.path().join("sam");
    let openings = Arc::new(Mutex::new(Vec::new()));
    let record = openings.clone();
    let sam = crate::opened(Box::new(move || {
        let start = Instant::now();
        let session = Session::open(&path)?;
        record.lock().unwrap().push(start.elapsed());
        Ok(session)
    }))
    .unwrap();
    assert_eq!(openings.lock().unwrap().len(), 2);
    // Several stopped turns per chat exercise the saved state without
    // involving a model. Only Sam's enrolled phone has these conversations.
    for i in 0..200 {
        let mut chat = Json::Null;
        for k in 0..4 {
            let turn = accepted(
                &sam,
                json!({"do":"ask","question":format!("Rivera shopping note {i}, part {k}?"),"chat":chat}),
            );
            chat = turn["chat"].clone();
            accepted(
                &sam,
                json!({"do":"ask_stop","chat":chat,"turn":turn["turn"]}),
            );
        }
    }
    let sync = json!({"do":"sync","include_hash":false});
    let mut count = 0;
    for goal in [100, 3300, 20000] {
        println!("Growth check with {goal} tasks");
        let new_edits = goal - count;
        while count < goal {
            accepted(
                &sam,
                json!({"do":"add_todo","id":format!("todo{count}"),"title":format!("Rivera service {count:05}")}),
            );
            count += 1;
        }
        assert_eq!(accepted(&sam, json!({"do":"status"}))["unsent"], new_edits);
        let start = Instant::now();
        let result = accepted(&sam, sync.clone());
        assert!(result["stopped"].is_null());
        println!("Send and collect {:?}", start.elapsed());
        assert_eq!(accepted(&sam, json!({"do":"status"}))["unsent"], 0);

        for (name, field, expected) in [("devices", "devices", 8), ("ask_chats", "chats", 200)] {
            let mut times = Vec::new();
            for _ in 0..21 {
                let start = Instant::now();
                let reply = accepted(&sam, json!({"do":name}));
                times.push(start.elapsed());
                assert_eq!(reply[field].as_array().unwrap().len(), expected);
            }
            report(name, &mut times);
        }

        openings.lock().unwrap().clear();
        let mut total = Vec::new();
        for _ in 0..21 {
            let start = Instant::now();
            let result = accepted(&sam, sync.clone());
            total.push(start.elapsed());
            assert!(result["stopped"].is_null());
        }
        let mut opens = openings.lock().unwrap();
        assert_eq!(opens.len(), total.len());
        let mut rest = total
            .iter()
            .zip(opens.iter())
            .map(|(t, o)| *t - *o)
            .collect::<Vec<_>>();
        report("Sync including reader refresh", &mut total);
        report("Reader refresh", &mut opens);
        report("Remainder", &mut rest);
        drop(opens);

        let backup = w.dir.path().join(format!("riveras-{goal}.hfbackup"));
        let start = Instant::now();
        let made = accepted(&sam, json!({"do":"write_backup","path":backup}));
        println!("Export {:?}, {} bytes", start.elapsed(), made["length"]);
        assert_eq!(made["coverage"]["complete"], true);
        let verified = ok(&mut jo, json!({"do":"copy_hash","path":backup}));
        assert_eq!(verified["sha256"], made["sha256"]);
        let start = Instant::now();
        ok(
            &mut jo,
            json!({"do":"load_backup","path":backup,"words":words}),
        );
        println!("Restore {:?}", start.elapsed());
        assert_eq!(ok(&mut jo, sync.clone())["offline"], true);
        assert_eq!(ok(&mut jo, json!({"do":"ask_chats"}))["chats"], json!([]));
        assert_eq!(
            accepted(&sam, json!({"do":"snapshot"}))["hash"],
            hash(&mut jo)
        );
    }
}
