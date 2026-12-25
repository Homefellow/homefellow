//! The Immich photo bridge, end to end: a stand-in Immich on loopback, the Riveras' phones, and the hub running
//! with its API. A household device signs its requests and opens the hub's sealed answers; a device a grown-up
//! removed is refused and can't open what the household's newer key seals; a replayed request, one signed for
//! the mailbox, one signed for another hub, and a stale one are refused.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use homefellow_core::keys::{device_signing_key, key_ring};
use homefellow_core::MemoryKeyStore;
use homefellow_mailbox::WallClock as _;
use homefellow_node::http::{Fetched, Response};
use homefellow_node::hub_auth::{
    sign_hub_request, unseal_hub_response, HubResponse, SealError, SignedHubRequest,
    SEALED_CONTENT_TYPE,
};
use homefellow_protocol::mailbox::RequestAuth;
use homefellow_protocol::{DeviceId, Moment};
use serde_json::{json, Value};

const KEY: &str = "riveras-immich-test-key";
const ALBUM: &str = "5b1f0a3e-2c4d-4e6f-8a1b-3c5d7e9f1a2b";
const LAKE: &str = "1111aaaa-0000-4000-8000-000000000001";
const PIER: &str = "2222bbbb-0000-4000-8000-000000000002";
const VIDEO: &str = "3333cccc-0000-4000-8000-000000000003";
const NOT_SHOWN: &str = "4444dddd-0000-4000-8000-000000000004";
const SAM_IN_IMMICH: &str = "9a8b7c6d-0000-4000-8000-00000000000a";

fn original_of(id: &str) -> Vec<u8> {
    let seed = id.as_bytes()[0] as u32;
    (0..3_000_000u32)
        .map(|i| ((i * 31 + seed) % 253) as u8)
        .collect()
}

/// A stand-in Immich: one shared album with two photos (one of Sam) and a video. `up` turns it off.
fn immich(up: Arc<AtomicBool>) -> MockHttp {
    MockHttp::start(move |r| {
        if !up.load(Ordering::SeqCst) {
            return Response::error(503, "down");
        }
        if r.header("x-api-key") != Some(KEY) {
            return Response::error(401, "Invalid API key");
        }
        let asset = |id: &str, taken: &str, people: Value| {
            json!({
                "id": id, "type": "IMAGE", "originalMimeType": "image/jpeg", "isTrashed": false,
                "fileCreatedAt": taken, "localDateTime": taken,
                "exifInfo": {"exifImageWidth": 4032, "exifImageHeight": 3024, "dateTimeOriginal": taken},
                "people": people,
            })
        };
        match r.path.as_str() {
            "/api/albums" if r.param("shared") == Some("true") => Response::json(
                200,
                &json!([{"id": ALBUM, "albumName": "Summer at the lake", "assetCount": 3}]),
            ),
            p if p == format!("/api/albums/{ALBUM}") => Response::json(
                200,
                &json!({
                    "id": ALBUM, "albumName": "Summer at the lake",
                    "assets": [
                        asset(LAKE, "2026-07-04T18:20:00.000Z", json!([{"id": SAM_IN_IMMICH, "name": "Sam"}])),
                        asset(PIER, "2026-07-05T09:00:00.000Z", json!([])),
                        {"id": VIDEO, "type": "VIDEO", "fileCreatedAt": "2026-07-06T10:00:00.000Z"},
                    ],
                }),
            ),
            p if p.ends_with("/thumbnail") => {
                let id = p
                    .trim_start_matches("/api/assets/")
                    .trim_end_matches("/thumbnail");
                match r.param("size") {
                    Some("thumbnail") => {
                        Response::new(200, "image/webp", format!("thumbnail of {id}"))
                    }
                    Some("preview") => Response::new(200, "image/jpeg", format!("preview of {id}")),
                    _ => Response::error(400, "size"),
                }
            }
            p if p.ends_with("/original") => {
                let id = p
                    .trim_start_matches("/api/assets/")
                    .trim_end_matches("/original");
                Response::new(200, "image/jpeg", original_of(id))
            }
            _ => Response::error(404, "Not found"),
        }
    })
}

fn wait_until(secs: u64, mut f: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("it never happened");
}

/// One of the household's devices, talking to the hub.
struct Asker<'a> {
    w: &'a World,
    keys: MemoryKeyStore,
    hub: DeviceId,
    url: String,
}

impl Asker<'_> {
    fn id(&self) -> DeviceId {
        device_signing_key(&self.keys).unwrap().unwrap().0
    }

    fn sign(&self, target: &str) -> SignedHubRequest {
        let (id, key) = device_signing_key(&self.keys).unwrap().unwrap();
        sign_hub_request(id, &key, self.hub, "GET", target, b"", self.w.clock.now())
    }

    fn send(&self, signed: &SignedHubRequest) -> Fetched {
        call(
            "GET",
            &format!("{}{}", self.url, signed.target),
            &signed.headers(),
            None,
        )
    }

    fn open(&self, signed: &SignedHubRequest, got: &Fetched) -> Result<HubResponse, SealError> {
        assert_eq!(got.status, 200, "{}", String::from_utf8_lossy(&got.body));
        assert_eq!(got.header("content-type"), Some(SEALED_CONTENT_TYPE));
        let n: u32 = got.header("homefellow-key").unwrap().parse().unwrap();
        unseal_hub_response(&key_ring(&self.keys).unwrap(), signed, n, &got.body)
    }

    /// Asks, and opens the answer.
    fn get(&self, target: &str) -> HubResponse {
        let signed = self.sign(target);
        let got = self.send(&signed);
        self.open(&signed, &got).unwrap()
    }

    fn json(&self, target: &str) -> Value {
        let r = self.get(target);
        assert_eq!(r.content_type, "application/json");
        serde_json::from_slice(&r.body).unwrap()
    }
}

#[test]
fn household_devices_see_the_albums_sealed_and_everyone_else_is_refused() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (mut jo, jo_keys) = joined_phone(&w, &mut sam, "jo", true);
    let (screen, screen_keys) = joined_phone(&w, &mut sam, "screen", false);
    let hub = joined_hub(&w, &mut sam, "hub");
    jo.sync().unwrap();

    let up = Arc::new(AtomicBool::new(true));
    let mock = immich(up.clone());
    let key_file = hub.data_dir.join("immich.key");
    std::fs::write(&key_file, format!("{KEY}\n")).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(
        &key_file,
        std::os::unix::fs::PermissionsExt::from_mode(0o600),
    )
    .unwrap();
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[api]\nenabled = true\n[immich]\nenabled = true\nbase_url = \"{}\"\napi_key_file = \"immich.key\"\n\
             [immich.person_map]\n\"{SAM_IN_IMMICH}\" = \"{}\"\n",
            mock.url(),
            sam_id().to_text()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    running.wait_for(20, |h| {
        h.connectors
            .immich
            .as_ref()
            .is_some_and(|i| i.assets == 2 && i.cached_files >= 2)
    });
    let hub_id = running.ctx.device_id().unwrap();
    let jo_asks = Asker {
        w: &w,
        keys: jo_keys.clone(),
        hub: hub_id,
        url: running.url(),
    };
    let screen_asks = Asker {
        w: &w,
        keys: screen_keys.clone(),
        hub: hub_id,
        url: running.url(),
    };

    // The albums and the feed, sealed: the video and the library outside the album never show.
    let albums = jo_asks.json("/api/v1/photos/albums");
    assert_eq!(albums["albums"][0]["id"], ALBUM);
    assert_eq!(albums["albums"][0]["name"], "Summer at the lake");
    assert_eq!(albums["albums"][0]["asset_count"], 2);
    let feed = jo_asks.json(&format!("/api/v1/photos/feed?album={ALBUM}"));
    let assets = feed["assets"].as_array().unwrap();
    assert_eq!(assets.len(), 2, "{feed}");
    assert_eq!(assets[0]["asset_id"], PIER, "newest first");
    let lake = &assets[1];
    assert_eq!(lake["source_ref"], format!("immich:{LAKE}"));
    assert_eq!(lake["taken_at"], "2026-07-04T18:20:00.000Z");
    assert_eq!(lake["width"], 4032);
    assert_eq!(lake["height"], 3024);
    assert_eq!(lake["entity_ids"], json!([sam_id().to_text()]));
    assert_eq!(
        lake["thumb_url"],
        format!("/api/v1/photos/asset/{LAKE}?size=thumb")
    );
    assert_eq!(
        lake["display_url"],
        format!("/api/v1/photos/asset/{LAKE}?size=display")
    );
    assert_eq!(
        lake["original_url"],
        format!("/api/v1/photos/asset/{LAKE}?size=original")
    );
    assert_eq!(
        jo_asks.json("/api/v1/photos/feed")["assets"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "every album's without one named"
    );

    // Thumbnails (fetched ahead of time), display-size pictures (kept once fetched) and originals (fetched
    // each time) open with their own types.
    for _ in 0..2 {
        let t = jo_asks.get(&format!("/api/v1/photos/asset/{LAKE}?size=thumb"));
        assert_eq!(t.content_type, "image/webp");
        assert_eq!(&t.body[..], format!("thumbnail of {LAKE}").as_bytes());
        let d = jo_asks.get(&format!("/api/v1/photos/asset/{LAKE}?size=display"));
        assert_eq!(d.content_type, "image/jpeg");
        assert_eq!(&d.body[..], format!("preview of {LAKE}").as_bytes());
    }
    let o = jo_asks.get(&format!("/api/v1/photos/asset/{PIER}?size=original"));
    assert_eq!(o.content_type, "image/jpeg");
    assert_eq!(&o.body[..], &original_of(PIER)[..]);
    let asked = |path: &str, size: Option<&str>| {
        mock.requests()
            .iter()
            .filter(|r| r.path == path && r.param("size") == size)
            .count()
    };
    let thumb_path = format!("/api/assets/{LAKE}/thumbnail");
    assert_eq!(asked(&thumb_path, Some("thumbnail")), 1, "kept");
    assert_eq!(asked(&thumb_path, Some("preview")), 1, "kept");
    assert!(mock
        .requests()
        .iter()
        .all(|r| r.header("x-api-key") == Some(KEY)));

    // The plain answer never crosses the LAN: what's sent is sealed.
    let signed = jo_asks.sign("/api/v1/photos/albums");
    let raw = jo_asks.send(&signed);
    assert!(!String::from_utf8_lossy(&raw.body).contains("Summer at the lake"));
    // And it opens only as the answer to its own request.
    let other = jo_asks.sign("/api/v1/photos/albums");
    let n: u32 = raw.header("homefellow-key").unwrap().parse().unwrap();
    assert_eq!(
        unseal_hub_response(&key_ring(&jo_keys).unwrap(), &other, n, &raw.body).unwrap_err(),
        SealError::CannotOpen
    );

    // A replayed request.
    let again = jo_asks.send(&signed);
    assert_eq!(
        again.status,
        401,
        "{}",
        String::from_utf8_lossy(&again.body)
    );

    // One signed for the mailbox, with the mailbox's own signing.
    let (jo_id, jo_key) = device_signing_key(&jo_keys).unwrap().unwrap();
    let target = "/api/v1/photos/albums";
    let auth = RequestAuth::sign(jo_id, &jo_key, "GET", target, b"", w.clock.now());
    let got = call(
        "GET",
        &format!("{}{target}", running.url()),
        &auth.to_headers(),
        None,
    );
    assert_eq!(got.status, 401);

    // One signed for another hub.
    let elsewhere = sign_hub_request(
        jo_id,
        &jo_key,
        sam.device_id().unwrap(),
        "GET",
        target,
        b"",
        w.clock.now(),
    );
    assert_eq!(jo_asks.send(&elsewhere).status, 401);

    // A stale one, told the hub's time.
    let stale = sign_hub_request(
        jo_id,
        &jo_key,
        hub_id,
        "GET",
        target,
        b"",
        w.clock.now().plus_millis(-6 * 60 * 1000).unwrap(),
    );
    let got = jo_asks.send(&stale);
    assert_eq!(got.status, 401);
    assert_eq!(
        got.header("homefellow-hub-time"),
        Some(w.clock.now().to_text().as_str())
    );

    // None at all, a stranger's, and a picture outside the albums.
    let bare = call("GET", &format!("{}{target}", running.url()), &[], None);
    assert_eq!(bare.status, 401);
    let stranger = homefellow_protocol::DeviceSigningKey::generate();
    let s = sign_hub_request(
        DeviceId::random(),
        &stranger,
        hub_id,
        "GET",
        target,
        b"",
        w.clock.now(),
    );
    assert_eq!(jo_asks.send(&s).status, 403);
    let s = jo_asks.sign(&format!("/api/v1/photos/asset/{NOT_SHOWN}?size=original"));
    assert_eq!(jo_asks.send(&s).status, 404);
    let s = jo_asks.sign("/api/v1/photos/asset/..%2F..%2Fetc%2Fpasswd?size=thumb");
    assert_eq!(jo_asks.send(&s).status, 404);
    let s = jo_asks.sign(&format!("/api/v1/photos/asset/{LAKE}?size=huge"));
    assert_eq!(jo_asks.send(&s).status, 400);

    // The kitchen screen sees the photos until Sam removes it.
    let before = screen_asks.json("/api/v1/photos/albums");
    assert_eq!(before["albums"][0]["id"], ALBUM);
    let old_key = running.ctx.key_ring().unwrap().current().unwrap().number();
    sam.remove_device(screen.device_id().unwrap(), None)
        .unwrap();
    sam.sync().unwrap();
    let screen_id = screen_asks.id();
    wait_until(20, || {
        running
            .ctx
            .members()
            .unwrap()
            .is_some_and(|m| m.current_member(&screen_id).is_err())
            && running.ctx.key_ring().unwrap().current().unwrap().number() > old_key
    });
    let s = screen_asks.sign("/api/v1/photos/albums");
    let got = screen_asks.send(&s);
    assert_eq!(got.status, 403, "{}", String::from_utf8_lossy(&got.body));

    // Jo's phone takes the household's new key, and what the hub seals now opens for it, never for the
    // removed screen.
    jo.sync().unwrap();
    let signed = jo_asks.sign(&format!("/api/v1/photos/asset/{PIER}?size=thumb"));
    let got = jo_asks.send(&signed);
    let n: u32 = got.header("homefellow-key").unwrap().parse().unwrap();
    assert!(n > old_key, "sealed under the new key");
    jo_asks.open(&signed, &got).unwrap();
    assert_eq!(
        unseal_hub_response(&key_ring(&screen_keys).unwrap(), &signed, n, &got.body).unwrap_err(),
        SealError::UnknownKey(n)
    );

    // Immich going away keeps what the hub has, and says so.
    up.store(false, Ordering::SeqCst);
    running.photos().unwrap().refresh().unwrap_err();
    let h = running.health.snapshot();
    let i = h.connectors.immich.as_ref().unwrap();
    assert!(i.last_error.as_deref().unwrap().contains("503"), "{i:?}");
    assert_eq!(i.assets, 2);
    assert_eq!(
        jo_asks.json("/api/v1/photos/albums")["albums"][0]["id"],
        ALBUM
    );
    assert!(i.served >= 5);
    assert!(h.connectors.api.as_ref().unwrap().refused >= 5);

    // Immich's key is nowhere in what the hub reports or keeps beside the household.
    let status = serde_json::to_string(&h).unwrap();
    assert!(!status.contains(KEY));
    let data_dir = running.data_dir.clone();
    running.stop();
    let file = std::fs::read_to_string(data_dir.join("status.json")).unwrap();
    assert!(!file.contains(KEY));
    assert!(file.contains("Summer at the lake"));
}

#[test]
fn a_wrong_key_is_said_plainly_and_nothing_is_shown() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let mock = immich(Arc::new(AtomicBool::new(true)));
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[api]\nenabled = true\n[immich]\nenabled = true\nbase_url = \"{}\"\napi_key = \"not-the-key\"\n\
             album_ids = [\"{ALBUM}\"]\n",
            mock.url()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    running.wait_for(20, |h| {
        h.connectors
            .immich
            .as_ref()
            .is_some_and(|i| i.last_error.is_some())
    });
    let h = running.health.snapshot();
    let i = h.connectors.immich.unwrap();
    assert!(
        i.last_error.as_deref().unwrap().contains("API key"),
        "{i:?}"
    );
    assert_eq!(i.assets, 0);
    assert!(!format!("{:?}", cfg.immich).contains("not-the-key"));
    let _ = Moment::now();
    running.stop();
}

// ----- People and search -----

const SUMMER: &str = "5b1f0a3e-2c4d-4e6f-8a1b-3c5d7e9f1a2b";
const WINTER: &str = "6c2a1b4f-3d5e-4f70-9b2c-4d6e8f0a2b3c";
const SNOWMAN: &str = "5555eeee-0000-4000-8000-000000000005";
const SLED: &str = "6666ffff-0000-4000-8000-000000000006";
const BEACH: &str = "7777aaaa-0000-4000-8000-000000000007";
const SNOW_HILL: &str = "8888bbbb-0000-4000-8000-000000000008";
const SNOWBALL: &str = "9999cccc-0000-4000-8000-000000000009";
const ARCHIVED: &str = "aaaadddd-0000-4000-8000-00000000000a";
const NORA_IN_IMMICH: &str = "1b2c3d4e-0000-4000-8000-00000000000b";
const ELI_IN_IMMICH: &str = "2c3d4e5f-0000-4000-8000-00000000000c";
const GRANDMA_IN_IMMICH: &str = "3d4e5f60-0000-4000-8000-00000000000d";
const DAD_IN_IMMICH: &str = "4e5f6071-0000-4000-8000-00000000000e";
const COACH_IN_IMMICH: &str = "5f607182-0000-4000-8000-00000000000f";

/// One of Immich's pictures, as its albums and searches give it.
fn picture(id: &str, taken: &str, people: &[&str], favorite: bool, words: &str) -> Value {
    json!({
        "id": id, "type": "IMAGE", "originalMimeType": "image/jpeg", "isTrashed": false,
        "isFavorite": favorite, "visibility": "timeline",
        "fileCreatedAt": taken, "localDateTime": taken,
        "exifInfo": {"exifImageWidth": 4032, "exifImageHeight": 3024, "dateTimeOriginal": taken, "description": words},
        "people": people.iter().map(|p| json!({"id": p, "name": "?"})).collect::<Vec<_>>(),
    })
}

/// A stand-in Immich with people, albums and a library to search. `people` is what `GET /api/people` answers;
/// `albums` each album's id, name and pictures; `library` every picture (each with the albums it's in), which
/// `POST /api/search/metadata` and `/api/search/smart` look through as Immich does: every person named in the
/// picture, taken between the dates, a favourite if asked, in the album if asked, newest first (by words: the
/// order given, as relevance), a page at a time with `nextPage`. It leaves archived pictures and videos in, as an
/// Immich that ignored the hub's asking would: the hub drops them itself.
fn library_immich(
    people: Value,
    albums: Vec<(&'static str, &'static str, Vec<Value>)>,
    library: Vec<(Value, Vec<&'static str>)>,
) -> MockHttp {
    MockHttp::start(move |r| {
        if r.header("x-api-key") != Some(KEY) {
            return Response::error(401, "Invalid API key");
        }
        if let Some((id, name, assets)) = albums
            .iter()
            .find(|(id, _, _)| r.path == format!("/api/albums/{id}"))
        {
            return Response::json(200, &json!({"id": id, "albumName": name, "assets": assets}));
        }
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/api/people") if r.param("withHidden") == Some("false") => {
                Response::json(200, &people)
            }
            ("POST", "/api/search/metadata" | "/api/search/smart") => {
                let body: Value = serde_json::from_slice(&r.body).unwrap();
                let words = body["query"].as_str().map(str::to_lowercase);
                let wanted: Vec<&str> = body["personIds"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default();
                let in_albums: Vec<&str> = body["albumIds"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default();
                let mut hits: Vec<&Value> = library
                    .iter()
                    .filter(|(a, albums_in)| {
                        let taken = a["fileCreatedAt"].as_str().unwrap();
                        let has = |p: &&str| {
                            a["people"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|x| x["id"] == *p)
                        };
                        wanted.iter().all(has)
                            && body["takenAfter"].as_str().is_none_or(|t| taken >= t)
                            && body["takenBefore"].as_str().is_none_or(|t| taken <= t)
                            && body["isFavorite"]
                                .as_bool()
                                .is_none_or(|f| a["isFavorite"] == f)
                            && in_albums.iter().all(|al| albums_in.contains(al))
                            && words.as_ref().is_none_or(|w| {
                                a["exifInfo"]["description"]
                                    .as_str()
                                    .unwrap()
                                    .to_lowercase()
                                    .contains(w.as_str())
                            })
                    })
                    .map(|(a, _)| a)
                    .collect();
                if words.is_none() {
                    hits.sort_by(|a, b| {
                        b["fileCreatedAt"]
                            .as_str()
                            .cmp(&a["fileCreatedAt"].as_str())
                    });
                }
                let page = body["page"].as_u64().unwrap_or(1) as usize;
                let size = body["size"].as_u64().unwrap_or(250) as usize;
                let items: Vec<&Value> = hits
                    .iter()
                    .skip((page - 1) * size)
                    .take(size)
                    .copied()
                    .collect();
                let next = if hits.len() > page * size {
                    json!((page + 1).to_string())
                } else {
                    Value::Null
                };
                Response::json(
                    200,
                    &json!({
                        "albums": {"total": 0, "count": 0, "items": [], "nextPage": null},
                        "assets": {"total": hits.len(), "count": items.len(), "items": items, "nextPage": next},
                    }),
                )
            }
            (_, p) if p.ends_with("/thumbnail") => {
                let id = p
                    .trim_start_matches("/api/assets/")
                    .trim_end_matches("/thumbnail");
                match r.param("size") {
                    Some("thumbnail") => {
                        Response::new(200, "image/webp", format!("thumbnail of {id}"))
                    }
                    Some("preview") => Response::new(200, "image/jpeg", format!("preview of {id}")),
                    _ => Response::error(400, "size"),
                }
            }
            (_, p) if p.ends_with("/original") => {
                let id = p
                    .trim_start_matches("/api/assets/")
                    .trim_end_matches("/original");
                Response::new(200, "image/jpeg", original_of(id))
            }
            _ => Response::error(404, "Not found"),
        }
    })
}

/// Someone in Home: a person entity added on Sam's phone.
fn add_person(sam: &mut homefellow_core::Device, name: &str) -> homefellow_protocol::RowId {
    let new = homefellow_core::home::NewEntity {
        name: name.into(),
        picture: None,
        fields: homefellow_core::home::KindFields::Person(Default::default()),
    };
    sam.store_mut()
        .add_entity(&sam_id(), &new, &homefellow_core::SaveOptions::default())
        .unwrap()
        .id
}

/// A phone joined to the household and made the kitchen's family screen.
fn family_screen(w: &World, sam: &mut homefellow_core::Device) -> MemoryKeyStore {
    let (mut screen, keys) = joined_phone(w, sam, "kitchen", false);
    let row = homefellow_protocol::RowId::from_bytes(*screen.device_id().unwrap().as_bytes());
    sam.store_mut()
        .set_device_settings(
            &homefellow_core::Who::person(sam_id()),
            &row,
            &homefellow_core::family_screen::DeviceSettingsChange {
                shared: Some(true),
                name: Some("Kitchen".into()),
                ..Default::default()
            },
            &homefellow_core::SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    screen.sync().unwrap();
    keys
}

fn ids(page: &Value) -> Vec<String> {
    page["assets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["asset_id"].as_str().unwrap().to_owned())
        .collect()
}

impl Asker<'_> {
    /// The status a request is answered with, refused or not.
    fn status(&self, target: &str) -> u16 {
        self.send(&self.sign(target)).status
    }
}

#[test]
fn phones_search_the_albums_shown_by_who_is_in_them_and_never_reach_beyond_them() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let nora = add_person(&mut sam, "Nora");
    let eli = add_person(&mut sam, "Eli");
    let grandpa = add_person(&mut sam, "Grandpa Joe");
    sam.sync().unwrap();
    let (_jo, jo_keys) = joined_phone(&w, &mut sam, "jo", true);
    let screen_keys = family_screen(&w, &mut sam);
    let hub = joined_hub(&w, &mut sam, "hub");

    let lake = picture(
        LAKE,
        "2026-07-04T18:20:00.000Z",
        &[SAM_IN_IMMICH, NORA_IN_IMMICH],
        true,
        "lake",
    );
    let pier = picture(
        PIER,
        "2026-07-05T09:00:00.000Z",
        &[NORA_IN_IMMICH],
        false,
        "pier",
    );
    let snowman = picture(
        SNOWMAN,
        "2025-12-24T15:00:00.000Z",
        &[SAM_IN_IMMICH, NORA_IN_IMMICH, GRANDMA_IN_IMMICH],
        true,
        "snowman",
    );
    let sled = picture(
        SLED,
        "2025-12-26T11:00:00.000Z",
        &[NORA_IN_IMMICH],
        false,
        "sled",
    );
    let beach = picture(
        BEACH,
        "2024-08-01T12:00:00.000Z",
        &[SAM_IN_IMMICH, NORA_IN_IMMICH],
        true,
        "beach",
    );
    // Immich's people, as a newer Immich answers: `{"people": [...]}`. "nora" matches Home's Nora whatever the
    // case; Eli is in no album; Grandma is no one in Home; the hidden and the unnamed are left out.
    let people = json!({
        "people": [
            {"id": SAM_IN_IMMICH, "name": "Sam", "isHidden": false, "isFavorite": true},
            {"id": NORA_IN_IMMICH, "name": " nora ", "isHidden": false},
            {"id": ELI_IN_IMMICH, "name": "Eli", "isHidden": false},
            {"id": GRANDMA_IN_IMMICH, "name": "Grandma", "isHidden": false},
            {"id": "6070a1b2-0000-4000-8000-000000000010", "name": "Secret", "isHidden": true},
            {"id": "7081b2c3-0000-4000-8000-000000000011", "name": "", "isHidden": false},
        ],
        "total": 6, "hidden": 1, "hasNextPage": false,
    });
    let mock = library_immich(
        people,
        vec![
            (
                SUMMER,
                "Summer at the lake",
                vec![lake.clone(), pier.clone()],
            ),
            (
                WINTER,
                "Winter at Grandma's",
                vec![snowman.clone(), sled.clone()],
            ),
        ],
        vec![
            (lake, vec![SUMMER]),
            (pier, vec![SUMMER]),
            (snowman, vec![WINTER]),
            (sled, vec![WINTER]),
            (beach, vec![]),
        ],
    );
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[api]\nenabled = true\n[immich]\nenabled = true\nbase_url = \"{}\"\napi_key = \"{KEY}\"\n\
             album_ids = [\"{SUMMER}\", \"{WINTER}\"]\n",
            mock.url()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    running.wait_for(20, |h| {
        h.connectors
            .immich
            .as_ref()
            .is_some_and(|i| i.assets == 4 && i.people.len() == 4)
    });
    let hub_id = running.ctx.device_id().unwrap();
    let jo = Asker {
        w: &w,
        keys: jo_keys,
        hub: hub_id,
        url: running.url(),
    };
    let screen = Asker {
        w: &w,
        keys: screen_keys,
        hub: hub_id,
        url: running.url(),
    };

    // The people in the albums, linked by name to Home's (Home's name for each): never Eli, in no album here,
    // nor the hidden or the unnamed.
    let found = jo.json("/api/v1/photos/people");
    assert_eq!(found["library_search_enabled"], false);
    assert_eq!(
        found["people"],
        json!([
            {"id": SAM_IN_IMMICH, "name": "Sam", "entity_id": sam_id().to_text(), "is_favorite": true},
            {"id": NORA_IN_IMMICH, "name": "Nora", "entity_id": nora.to_text(), "is_favorite": false},
            {"id": GRANDMA_IN_IMMICH, "name": "Grandma", "entity_id": null, "is_favorite": false},
        ])
    );
    // The feed says who's in each picture through those links too, and which are favourites.
    let feed = jo.json(&format!("/api/v1/photos/feed?album={SUMMER}"));
    assert_eq!(feed["assets"][1]["asset_id"], LAKE);
    assert_eq!(
        feed["assets"][1]["entity_ids"],
        json!([nora.to_text(), sam_id().to_text()]
            .iter()
            .collect::<std::collections::BTreeSet<_>>())
    );
    assert_eq!(feed["assets"][1]["is_favorite"], true);
    assert_eq!(feed["assets"][0]["is_favorite"], false);

    // Everyone named is in each picture found (by Home's id or Immich's), newest first, with the feed's shape.
    let sam_and_nora = format!("people={},{NORA_IN_IMMICH}", sam_id().to_text());
    let page = jo.json(&format!("/api/v1/photos/search?{sam_and_nora}"));
    assert_eq!(ids(&page), vec![LAKE, SNOWMAN]);
    assert_eq!(page["page"], 1);
    assert_eq!(page["has_more"], false);
    assert_eq!(page["library_search_enabled"], false);
    let first = &page["assets"][0];
    assert_eq!(first["source_ref"], format!("immich:{LAKE}"));
    assert_eq!(first["is_favorite"], true);
    assert_eq!(first["album_ids"], json!([SUMMER]));
    assert_eq!(
        first["thumb_url"],
        format!("/api/v1/photos/asset/{LAKE}?size=thumb")
    );
    assert_eq!(
        ids(&jo.json(&format!("/api/v1/photos/search?{sam_and_nora}&year=2025"))),
        vec![SNOWMAN]
    );
    assert_eq!(
        ids(&jo.json(&format!(
            "/api/v1/photos/search?people={}&favorites=true",
            nora.to_text()
        ))),
        vec![LAKE, SNOWMAN]
    );
    assert_eq!(
        ids(&jo.json(&format!(
            "/api/v1/photos/search?people={}&album={WINTER}",
            nora.to_text()
        ))),
        vec![SLED, SNOWMAN]
    );
    // Words look through the albums' names and the dates.
    assert_eq!(
        ids(&jo.json("/api/v1/photos/search?query=GRANDMA%27S")),
        vec![SLED, SNOWMAN]
    );
    assert_eq!(
        ids(&jo.json("/api/v1/photos/search?query=2026-07")),
        vec![PIER, LAKE]
    );
    // A page at a time.
    let one = jo.json(&format!(
        "/api/v1/photos/search?people={NORA_IN_IMMICH}&limit=3"
    ));
    assert_eq!(ids(&one), vec![PIER, LAKE, SLED]);
    assert_eq!(one["has_more"], true);
    let two = jo.json(&format!(
        "/api/v1/photos/search?people={NORA_IN_IMMICH}&limit=3&page=2"
    ));
    assert_eq!(ids(&two), vec![SNOWMAN]);
    assert_eq!(two["page"], 2);
    assert_eq!(two["has_more"], false);
    assert_eq!(
        ids(&jo.json("/api/v1/photos/search?limit=500")).len(),
        4,
        "every picture shown, the limit taken as 100"
    );
    // Someone in no picture shown, and someone in Home nobody in Immich is linked to: nothing.
    for nobody in [eli.to_text(), grandpa.to_text()] {
        let page = jo.json(&format!("/api/v1/photos/search?people={nobody}"));
        assert_eq!(ids(&page), Vec::<String>::new(), "{nobody}");
    }

    // The library outside the albums is never reached: no search is sent to Immich, and the beach isn't found or
    // given, even to someone who knows its id.
    assert_eq!(
        ids(&jo.json("/api/v1/photos/search?query=beach")),
        Vec::<String>::new()
    );
    assert!(mock
        .requests()
        .iter()
        .all(|r| !r.path.starts_with("/api/search")));
    assert_eq!(
        jo.status(&format!("/api/v1/photos/asset/{BEACH}?size=thumb")),
        404
    );

    // A search that isn't one is said plainly; an album not shown isn't there.
    for (bad, status) in [
        ("year=26".to_owned(), 400),
        ("year=3000".to_owned(), 400),
        ("favorites=maybe".to_owned(), 400),
        ("page=0".to_owned(), 400),
        ("page=two".to_owned(), 400),
        ("limit=-1".to_owned(), 400),
        (format!("query={}", "w".repeat(121)), 400),
        (
            format!(
                "people={}",
                (0..11)
                    .map(|n| format!("p{n}"))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            400,
        ),
        ("people=..%2Fetc".to_owned(), 400),
        (format!("album={ALBUM}x"), 404),
    ] {
        assert_eq!(
            jo.status(&format!("/api/v1/photos/search?{bad}")),
            status,
            "{bad}"
        );
    }

    // The kitchen's family screen shows the albums and their pictures, and is refused people and search.
    assert_eq!(
        screen.json("/api/v1/photos/albums")["albums"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        screen
            .get(&format!("/api/v1/photos/asset/{LAKE}?size=display"))
            .content_type,
        "image/jpeg"
    );
    for target in [
        "/api/v1/photos/people",
        "/api/v1/photos/search",
        "/api/v1/photos/search?year=2026",
    ] {
        let got = screen.send(&screen.sign(target));
        assert_eq!(got.status, 403, "{target}");
        assert!(String::from_utf8_lossy(&got.body).contains("family screen"));
    }

    // The console has each of Immich's people, who they are in Home and how, and who in Home isn't linked yet.
    let h = running.health.snapshot();
    let i = h.connectors.immich.clone().unwrap();
    assert!(!i.library_search);
    assert!(i.people_error.is_none(), "{i:?}");
    let shown: Vec<(&str, Option<&str>, Option<&str>)> = i
        .people
        .iter()
        .map(|p| {
            (
                p.name.as_str(),
                p.entity_name.as_deref(),
                p.linked_by.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        vec![
            ("Sam", Some("Sam"), Some("name")),
            ("nora", Some("Nora"), Some("name")),
            ("Eli", Some("Eli"), Some("name")),
            ("Grandma", None, None),
        ]
    );
    let unlinked: Vec<&str> = i
        .unlinked_home_people
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(unlinked, vec!["Grandpa Joe"]);
    assert_eq!(i.searches, 12, "each search answered, not those refused");
    let html = homefellow_node::ops::page(&h, None);
    assert!(html.contains(&format!(
        "&quot;{NORA_IN_IMMICH}&quot; = &quot;{}&quot;  # nora",
        nora.to_text()
    )));
    assert!(html.contains(&format!(
        "#   Grandpa Joe: &quot;{}&quot;",
        grandpa.to_text()
    )));
    assert!(!html.contains(KEY));
    running.stop();
}

#[test]
fn with_the_library_searched_phones_find_and_fetch_any_photo_and_nothing_no_search_gave() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let nora = add_person(&mut sam, "Nora");
    sam.sync().unwrap();
    let (_jo, jo_keys) = joined_phone(&w, &mut sam, "jo", true);
    let screen_keys = family_screen(&w, &mut sam);
    let hub = joined_hub(&w, &mut sam, "hub");

    let lake = picture(
        LAKE,
        "2026-07-04T18:20:00.000Z",
        &[DAD_IN_IMMICH, NORA_IN_IMMICH],
        true,
        "the lake",
    );
    let pier = picture(
        PIER,
        "2026-07-05T09:00:00.000Z",
        &[NORA_IN_IMMICH],
        false,
        "the pier",
    );
    let snow_hill = picture(
        SNOW_HILL,
        "2026-02-02T10:00:00.000Z",
        &[NORA_IN_IMMICH],
        false,
        "Snow on the hill",
    );
    let mut video = picture(
        VIDEO,
        "2025-06-01T10:00:00.000Z",
        &[NORA_IN_IMMICH],
        false,
        "a video",
    );
    video["type"] = json!("VIDEO");
    let snowball = picture(
        SNOWBALL,
        "2025-01-03T14:00:00.000Z",
        &[DAD_IN_IMMICH, NORA_IN_IMMICH],
        true,
        "snowball fight",
    );
    let mut archived = picture(
        ARCHIVED,
        "2024-10-10T10:00:00.000Z",
        &[NORA_IN_IMMICH],
        false,
        "archived",
    );
    archived["visibility"] = json!("archive");
    let beach = picture(
        BEACH,
        "2024-08-01T12:00:00.000Z",
        &[DAD_IN_IMMICH, NORA_IN_IMMICH],
        true,
        "the beach",
    );
    // Immich's people as an older Immich answers: a plain list. "Dad" is Sam, through `[immich.person_map]`; the
    // "Sam" in Immich is the swim coach, who isn't linked to Sam by name since the map links Sam already.
    let people = json!([
        {"id": DAD_IN_IMMICH, "name": "Dad", "isHidden": false, "isFavorite": true},
        {"id": COACH_IN_IMMICH, "name": "Sam", "isHidden": false},
        {"id": NORA_IN_IMMICH, "name": "Nora", "isHidden": false},
    ]);
    let mock = library_immich(
        people,
        vec![(
            SUMMER,
            "Summer at the lake",
            vec![lake.clone(), pier.clone()],
        )],
        vec![
            (lake, vec![SUMMER]),
            (pier, vec![SUMMER]),
            (snow_hill, vec![]),
            (video, vec![]),
            (snowball, vec![]),
            (archived, vec![]),
            (beach, vec![]),
        ],
    );
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[api]\nenabled = true\n[immich]\nenabled = true\nbase_url = \"{}\"\napi_key = \"{KEY}\"\n\
             album_ids = [\"{SUMMER}\"]\nallow_library_search = true\n\
             [immich.person_map]\n\"{}\" = \"{}\"\n",
            mock.url(),
            DAD_IN_IMMICH.to_uppercase(),
            sam_id().to_text()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    running.wait_for(20, |h| {
        h.connectors
            .immich
            .as_ref()
            .is_some_and(|i| i.assets == 2 && i.people.len() == 3)
    });
    let hub_id = running.ctx.device_id().unwrap();
    let jo = Asker {
        w: &w,
        keys: jo_keys,
        hub: hub_id,
        url: running.url(),
    };
    let screen = Asker {
        w: &w,
        keys: screen_keys,
        hub: hub_id,
        url: running.url(),
    };

    // Everyone Immich knows by name, whichever pictures they're in: the map's link wins over a name.
    let found = jo.json("/api/v1/photos/people");
    assert_eq!(found["library_search_enabled"], true);
    assert_eq!(
        found["people"],
        json!([
            {"id": DAD_IN_IMMICH, "name": "Sam", "entity_id": sam_id().to_text(), "is_favorite": true},
            {"id": NORA_IN_IMMICH, "name": "Nora", "entity_id": nora.to_text(), "is_favorite": false},
            {"id": COACH_IN_IMMICH, "name": "Sam", "entity_id": null, "is_favorite": false},
        ])
    );

    // Sam and Nora, 2024, favourites: the beach, from the library beyond the albums. What the hub asked Immich.
    let page = jo.json(&format!(
        "/api/v1/photos/search?people={},{}&year=2024&favorites=true",
        sam_id().to_text(),
        nora.to_text()
    ));
    assert_eq!(ids(&page), vec![BEACH]);
    assert_eq!(page["library_search_enabled"], true);
    assert_eq!(page["has_more"], false);
    let beach_found = &page["assets"][0];
    assert_eq!(beach_found["is_favorite"], true);
    assert_eq!(beach_found["album_ids"], json!([]));
    assert_eq!(
        beach_found["entity_ids"],
        json!([nora.to_text(), sam_id().to_text()]
            .iter()
            .collect::<std::collections::BTreeSet<_>>())
    );
    let asked: Vec<Value> = mock
        .requests()
        .iter()
        .filter(|r| r.path == "/api/search/metadata")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert_eq!(asked.len(), 1);
    let body = &asked[0];
    assert_eq!(body["type"], "IMAGE");
    assert_eq!(body["isTrashed"], false);
    assert_eq!(body["isArchived"], false);
    assert_eq!(body["personIds"], json!([DAD_IN_IMMICH, NORA_IN_IMMICH]));
    assert_eq!(body["takenAfter"], "2024-01-01T00:00:00.000Z");
    assert_eq!(body["takenBefore"], "2024-12-31T23:59:59.999Z");
    assert_eq!(body["isFavorite"], true);
    assert_eq!(body["page"], 1);
    assert_eq!(body["size"], 60);
    assert!(body.get("albumIds").is_none() && body.get("query").is_none());

    // What a search gave can be fetched, sealed, at every size; a picture no search gave can't, though Immich
    // has it and the key could reach it.
    let t = jo.get(&format!("/api/v1/photos/asset/{BEACH}?size=thumb"));
    assert_eq!(t.content_type, "image/webp");
    assert_eq!(&t.body[..], format!("thumbnail of {BEACH}").as_bytes());
    let d = jo.get(&format!("/api/v1/photos/asset/{BEACH}?size=display"));
    assert_eq!(&d.body[..], format!("preview of {BEACH}").as_bytes());
    let o = jo.get(&format!("/api/v1/photos/asset/{BEACH}?size=original"));
    assert_eq!(&o.body[..], &original_of(BEACH)[..]);
    assert_eq!(
        jo.status(&format!("/api/v1/photos/asset/{SNOW_HILL}?size=thumb")),
        404
    );
    assert_eq!(
        jo.status(&format!("/api/v1/photos/asset/{NOT_SHOWN}?size=original")),
        404
    );

    // Smart search by words, in Immich's order (its best match first); then the snowy hill can be fetched.
    let snow = jo.json("/api/v1/photos/search?query=snow");
    assert_eq!(ids(&snow), vec![SNOW_HILL, SNOWBALL]);
    let smart: Vec<Value> = mock
        .requests()
        .iter()
        .filter(|r| r.method == "POST" && r.path == "/api/search/smart")
        .map(|r| serde_json::from_slice(&r.body).unwrap())
        .collect();
    assert_eq!(smart.len(), 1);
    assert_eq!(smart[0]["query"], "snow");
    assert_eq!(smart[0]["type"], "IMAGE");
    assert_eq!(
        jo.get(&format!("/api/v1/photos/asset/{SNOW_HILL}?size=thumb"))
            .body[..],
        *format!("thumbnail of {SNOW_HILL}").as_bytes()
    );
    let snowy_with_dad = jo.json(&format!(
        "/api/v1/photos/search?query=snow&people={}",
        sam_id().to_text()
    ));
    assert_eq!(ids(&snowy_with_dad), vec![SNOWBALL]);

    // Page by page, as Immich's `nextPage` says; videos and archived pictures are never given.
    let one = jo.json(&format!(
        "/api/v1/photos/search?people={NORA_IN_IMMICH}&limit=2"
    ));
    assert_eq!(ids(&one), vec![PIER, LAKE]);
    assert_eq!(one["has_more"], true);
    let two = jo.json(&format!(
        "/api/v1/photos/search?people={NORA_IN_IMMICH}&limit=2&page=2"
    ));
    assert_eq!(ids(&two), vec![SNOW_HILL]);
    assert_eq!(two["has_more"], true);
    let three = jo.json(&format!(
        "/api/v1/photos/search?people={NORA_IN_IMMICH}&limit=2&page=3"
    ));
    assert_eq!(ids(&three), vec![SNOWBALL]);
    let four = jo.json(&format!(
        "/api/v1/photos/search?people={NORA_IN_IMMICH}&limit=2&page=4"
    ));
    assert_eq!(ids(&four), vec![BEACH]);
    assert_eq!(four["has_more"], false);
    assert_eq!(
        jo.status(&format!("/api/v1/photos/asset/{VIDEO}?size=thumb")),
        404
    );
    assert_eq!(
        jo.status(&format!("/api/v1/photos/asset/{ARCHIVED}?size=thumb")),
        404
    );
    // One album, as Immich has it and as the hub knows it.
    let summer = jo.json(&format!("/api/v1/photos/search?album={SUMMER}"));
    assert_eq!(ids(&summer), vec![PIER, LAKE]);
    assert_eq!(summer["assets"][0]["album_ids"], json!([SUMMER]));
    // The coach, by Immich's own id: in nothing.
    assert_eq!(
        ids(&jo.json(&format!("/api/v1/photos/search?people={COACH_IN_IMMICH}"))),
        Vec::<String>::new()
    );

    // The family screen is refused people and search, and is given only the albums' pictures: never one a
    // phone's search gave.
    assert_eq!(screen.status("/api/v1/photos/people"), 403);
    assert_eq!(screen.status("/api/v1/photos/search?query=snow"), 403);
    assert_eq!(
        screen.status(&format!("/api/v1/photos/asset/{BEACH}?size=thumb")),
        404
    );
    assert_eq!(
        screen
            .get(&format!("/api/v1/photos/asset/{LAKE}?size=thumb"))
            .content_type,
        "image/webp"
    );

    // The console says the whole library is searched, and how each of Immich's people is linked.
    let h = running.health.snapshot();
    let i = h.connectors.immich.as_ref().unwrap();
    assert!(i.library_search);
    let coach = i.people.iter().find(|p| p.id == COACH_IN_IMMICH).unwrap();
    assert_eq!(coach.entity_id, None);
    let dad = i.people.iter().find(|p| p.id == DAD_IN_IMMICH).unwrap();
    assert_eq!(dad.linked_by.as_deref(), Some("person_map"));
    assert_eq!(dad.entity_id, Some(sam_id().to_text()));
    // The five pictures searches gave, each kept once.
    assert_eq!(running.photos().unwrap().searched_count(), 5);
    running.stop();
}
