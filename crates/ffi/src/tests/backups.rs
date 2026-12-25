use super::*;

fn items(client: &mut Session) -> Vec<String> {
    let list = ok(client, json!({"do":"list"}));
    let mut texts: Vec<_> = list["list"]["to_get"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["text"].as_str().unwrap().to_owned())
        .collect();
    texts.sort();
    texts
}

#[test]
fn backup_receipt_matches_another_offline_members_restore_before_and_after_sync() {
    let w = World::new();
    let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
    let words = riveras(&w, &mut sam, &mut jo);
    ok(
        &mut sam,
        json!({"do":"set_household_app","app":"lists","enabled":true}),
    );
    settle(&mut [&mut sam, &mut jo]);
    ok(&mut jo, json!({"do":"set_offline","offline":true}));
    assert!(items(&mut jo).is_empty());
    ok(&mut sam, json!({"do":"add_list_items","text":"Pears"}));
    settle(&mut [&mut sam]);
    ok(&mut sam, json!({"do":"set_offline","offline":true}));
    ok(
        &mut sam,
        json!({"do":"add_list_items","text":"Blueberries"}),
    );
    assert_eq!(items(&mut sam), ["Blueberries", "Pears"]);

    let first = w.dir.path().join("first.hfbackup");
    let path = w.dir.path().join("next.hfbackup");
    let request = json!({"do":"write_backup","path":first,"id":"first"});
    let early = ok(&mut sam, request.clone());
    ok(
        &mut jo,
        json!({"do":"load_backup","path":first,"words":words}),
    );
    assert_eq!(items(&mut jo), ["Pears"]);
    let partial = &early["coverage"];
    assert_eq!(partial["complete"], false);
    assert_eq!(partial["unconfirmed"], 1);
    assert_eq!(partial["omitted"], 1);
    assert_eq!(partial["gaps"], json!([]));
    assert_eq!(partial["waiting_for_copy"], false);
    assert_eq!(partial["refresh"], true);
    assert_eq!(partial["photos"], false);
    assert_eq!(partial["device_data"], false);
    assert_eq!(partial["recovery_signed"], true);
    assert_eq!(partial["current_key"], true);
    assert_eq!(partial["maker_belongs"], true);
    assert!(partial["list_version"].is_number());
    assert!(partial["key_number"].is_number());

    drop(sam);
    let mut sam = w.device("sam");
    let status = ok(&mut sam, json!({"do":"status"}));
    assert_eq!(status["backup_wanted"], true);
    assert_eq!(status["unsent"], 1);
    ok(&mut sam, json!({"do":"set_offline","offline":false}));
    settle(&mut [&mut sam]);
    assert_eq!(ok(&mut sam, json!({"do":"status"}))["backup_wanted"], true);
    let replay = ok(&mut sam, request);
    assert_eq!(replay["repeated"], true);
    assert_eq!(replay["coverage"], *partial);
    assert_eq!(replay["sha256"], early["sha256"]);

    let late = ok(&mut sam, json!({"do":"write_backup","path":path}));
    assert_eq!(late["coverage"]["complete"], true);
    assert_eq!(late["coverage"]["refresh"], false);
    assert_eq!(late["coverage"]["unconfirmed"], 0);
    assert_eq!(late["coverage"]["omitted"], 0);
    assert_eq!(ok(&mut sam, json!({"do":"status"}))["backup_wanted"], false);
    assert!(late["position"].as_u64() > early["position"].as_u64());
    assert_eq!(
        late["records"].as_u64().unwrap(),
        early["records"].as_u64().unwrap() + 1
    );
    let checked = ok(&mut jo, json!({"do":"copy_hash","path":path}));
    assert_eq!(checked["sha256"], late["sha256"]);
    assert_eq!(checked["length"], late["length"]);
    ok(
        &mut jo,
        json!({"do":"load_backup","path":path,"words":words}),
    );
    assert_eq!(ok(&mut jo, json!({"do":"sync"}))["offline"], true);
    assert_eq!(items(&mut jo), ["Blueberries", "Pears"]);
}

/// Run another real connection at the point the exporter asks for signing
/// material. This pins the interleaving without sleeping or pausing a writer.
struct InterleavedKeys {
    keys: homefellow_core::FileKeyStore,
    once: Arc<std::sync::Mutex<Option<Session>>>,
    rotate: bool,
}

impl homefellow_core::KeyStore for InterleavedKeys {
    fn get(
        &self,
        item: homefellow_core::KeyItem,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, homefellow_core::KeyStoreError> {
        let result = self.keys.get(item);
        if item == homefellow_core::KeyItem::RecoveryKey {
            if let Some(mut writer) = self.once.lock().unwrap().take() {
                if self.rotate {
                    ok(&mut writer, json!({"do":"set_recovery","keep":true}));
                } else {
                    ok(&mut writer, json!({"do":"add_list_items","text":"Limes"}));
                    settle(&mut [&mut writer]);
                }
            }
        }
        result
    }
    fn put(
        &mut self,
        item: homefellow_core::KeyItem,
        bytes: &[u8],
    ) -> Result<(), homefellow_core::KeyStoreError> {
        self.keys.put(item, bytes)
    }
    fn delete(
        &mut self,
        item: homefellow_core::KeyItem,
    ) -> Result<(), homefellow_core::KeyStoreError> {
        self.keys.delete(item)
    }
}

#[test]
fn an_edit_or_new_words_during_export_cannot_move_the_snapshot_or_cancel_the_refresh() {
    for rotate in [false, true] {
        let w = World::new();
        let (mut sam, mut jo) = (w.device("sam"), w.device("jo"));
        let words = riveras(&w, &mut sam, &mut jo);
        ok(&mut sam, json!({"do":"add_list_items","text":"Pears"}));
        settle(&mut [&mut sam]);
        ok(&mut jo, json!({"do":"set_offline","offline":true}));
        let folder = w.dir.path().join("sam");
        let once = Arc::new(std::sync::Mutex::new(None));
        let keys = InterleavedKeys {
            keys: homefellow_core::FileKeyStore::open(folder.join("keys")).unwrap(),
            once: once.clone(),
            rotate,
        };
        let mut exporter = Session::open_with(&folder, Box::new(keys), None).unwrap();
        *once.lock().unwrap() = Some(sam);
        let path = w.dir.path().join("before.hfbackup");
        let out = ok(&mut exporter, json!({"do":"write_backup","path":path}));
        assert!(once.lock().unwrap().is_none());
        assert_eq!(out["coverage"]["complete"], true);
        assert_eq!(out["coverage"]["current_key"], !rotate);
        assert_eq!(out["coverage"]["refresh"], true);
        assert_eq!(
            ok(&mut exporter, json!({"do":"status"}))["backup_wanted"],
            true
        );
        ok(
            &mut jo,
            json!({"do":"load_backup","path":path,"words":words}),
        );
        assert_eq!(items(&mut jo), ["Pears"]);
        if rotate {
            let header = ok(&mut exporter, json!({"do":"backup_info","path":path}));
            assert_eq!(header["current_key"], false);
        } else {
            assert_eq!(items(&mut exporter), ["Limes", "Pears"]);
        }
    }
}
