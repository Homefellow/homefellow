//! The core's one hub client, end to end against a real hub: a stand-in Immich on loopback, the hub running with
//! its photo bridge, and the Riveras' phones asking it through `Device::hub_photo_albums`, `hub_photo_feed` and
//! `hub_photo_asset` (the same calls every app makes through the FFI), each request signed with the phone's key
//! and each answer opened with the household's. Sam picks one of the hub's photos into the holiday card's
//! collection as an `immich:` pick with its thumbnail as the proof, and Jo's phone has it. A clock the hub finds
//! off is corrected once; a household key the phone doesn't hold yet waits for it to catch up; a removed phone, a
//! request for another hub, a photo the hub doesn't show and a hub that's unplugged are each said plainly.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::*;
use homefellow_core::photos::{NewPhotoCollection, NewPhotoPick};
use homefellow_core::{HubPhotoSize, HubProblem, SaveOptions, SyncError};
use homefellow_mailbox::WallClock as _;
use homefellow_mailbox_client::HttpHub;
use homefellow_node::http::Response;
use homefellow_protocol::hub::{HubAnswer, HubCall, HubLink, NoAnswer, HEADER_HUB_TIME};
use homefellow_protocol::mailbox::HEADER_AT;
use homefellow_protocol::{DeviceId, Moment};
use serde_json::json;

const KEY: &str = "riveras-immich-test-key";
const ALBUM: &str = "5b1f0a3e-2c4d-4e6f-8a1b-3c5d7e9f1a2b";
const LAKE: &str = "1111aaaa-0000-4000-8000-000000000001";
const PIER: &str = "2222bbbb-0000-4000-8000-000000000002";

fn original_of(id: &str) -> Vec<u8> {
    let seed = u32::from(id.as_bytes()[0]);
    (0..1_500_000u32)
        .map(|i| ((i * 31 + seed) % 253) as u8)
        .collect()
}

fn thumb_of(id: &str) -> Vec<u8> {
    format!("thumbnail of {id}").into_bytes()
}

/// A stand-in Immich: one shared album, two photos.
fn immich() -> MockHttp {
    MockHttp::start(move |r| {
        if r.header("x-api-key") != Some(KEY) {
            return Response::error(401, "Invalid API key");
        }
        let asset = |id: &str, taken: &str| {
            json!({
                "id": id, "type": "IMAGE", "originalMimeType": "image/jpeg", "isTrashed": false,
                "fileCreatedAt": taken, "localDateTime": taken,
                "exifInfo": {"exifImageWidth": 4032, "exifImageHeight": 3024, "dateTimeOriginal": taken},
                "people": [],
            })
        };
        match r.path.as_str() {
            "/api/albums" => Response::json(
                200,
                &json!([{"id": ALBUM, "albumName": "Summer at the lake", "assetCount": 2}]),
            ),
            p if p == format!("/api/albums/{ALBUM}") => Response::json(
                200,
                &json!({
                    "id": ALBUM, "albumName": "Summer at the lake",
                    "assets": [asset(LAKE, "2026-07-04T18:20:00.000Z"), asset(PIER, "2026-07-05T09:00:00.000Z")],
                }),
            ),
            p if p.ends_with("/thumbnail") => {
                let id = p
                    .trim_start_matches("/api/assets/")
                    .trim_end_matches("/thumbnail");
                match r.param("size") {
                    Some("thumbnail") => Response::new(200, "image/webp", thumb_of(id)),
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

/// A link that says the request's time is off (as a hub whose clock differs would) while `stale` is on, with
/// `hub_time` as the hub's time; otherwise it passes the request on, keeping each one's `Homefellow-At`.
struct ClockOff {
    inner: HttpHub,
    stale: AtomicBool,
    always: AtomicBool,
    hub_time: Moment,
    sent_at: Mutex<Vec<String>>,
}

impl HubLink for ClockOff {
    fn send(&self, call: &HubCall<'_>) -> Result<HubAnswer, NoAnswer> {
        let at = call
            .headers
            .iter()
            .find(|(n, _)| *n == HEADER_AT)
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        self.sent_at.lock().unwrap().push(at);
        if self.always.load(Ordering::SeqCst) || self.stale.swap(false, Ordering::SeqCst) {
            return Ok(HubAnswer {
                status: 401,
                headers: vec![(
                    HEADER_HUB_TIME.to_ascii_lowercase(),
                    self.hub_time.to_text(),
                )],
                body: br#"{"error":"the request's time is more than five minutes from the hub's"}"#
                    .to_vec(),
            });
        }
        self.inner.send(call)
    }
}

fn refused_with(e: SyncError) -> u16 {
    match e {
        SyncError::Hub(HubProblem::Refused { status, .. }) => status,
        other => panic!("not a refusal: {other:?}"),
    }
}

#[test]
fn phones_browse_and_fetch_the_hubs_photos_through_the_cores_client_and_pick_one() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (mut jo, _) = joined_phone(&w, &mut sam, "jo", true);
    let (mut nora, _) = joined_phone(&w, &mut sam, "nora", false);
    let hub = joined_hub(&w, &mut sam, "hub");
    jo.sync().unwrap();
    nora.sync().unwrap();
    for d in [&mut sam, &mut jo, &mut nora] {
        d.set_hub_link(Arc::new(HttpHub::default()));
    }

    let mock = immich();
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[api]\nenabled = true\n[immich]\nenabled = true\nbase_url = \"{}\"\napi_key = \"{KEY}\"\n",
            mock.url()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    running.wait_for(20, |h| {
        h.connectors.immich.as_ref().is_some_and(|i| i.assets == 2)
    });
    let url = running.url();
    let hub_id = running.ctx.device_id().unwrap();

    // The albums, and the album's feed (and every album's), newest first.
    let albums = sam.hub_photo_albums(&url, &hub_id).unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].id, ALBUM);
    assert_eq!(albums[0].name, "Summer at the lake");
    assert_eq!(albums[0].asset_count, 2);
    let feed = sam.hub_photo_feed(&url, &hub_id, ALBUM).unwrap();
    assert_eq!(feed.album.as_deref(), Some(ALBUM));
    let ids: Vec<&str> = feed.assets.iter().map(|a| a.asset_id.as_str()).collect();
    assert_eq!(ids, vec![PIER, LAKE]);
    let lake = &feed.assets[1];
    assert_eq!(lake.source_ref, format!("immich:{LAKE}"));
    assert_eq!(lake.taken_at.as_deref(), Some("2026-07-04T18:20:00.000Z"));
    assert_eq!((lake.width, lake.height), (Some(4032), Some(3024)));
    assert_eq!(
        lake.thumb_url,
        format!("/api/v1/photos/asset/{LAKE}?size=thumb")
    );
    let everything = sam.hub_photo_feed(&format!("{url}/"), &hub_id, "").unwrap();
    assert_eq!(everything.album, None);
    assert_eq!(everything.assets.len(), 2);

    // Each size, opened with its own type.
    let thumb = sam
        .hub_photo_asset(&url, &hub_id, LAKE, HubPhotoSize::Thumb)
        .unwrap();
    assert_eq!(thumb.content_type, "image/webp");
    assert_eq!(&thumb.bytes[..], &thumb_of(LAKE)[..]);
    let display = sam
        .hub_photo_asset(&url, &hub_id, LAKE, HubPhotoSize::Display)
        .unwrap();
    assert_eq!(display.content_type, "image/jpeg");
    assert_eq!(&display.bytes[..], format!("preview of {LAKE}").as_bytes());
    let original = sam
        .hub_photo_asset(&url, &hub_id, PIER, HubPhotoSize::Original)
        .unwrap();
    assert_eq!(original.content_type, "image/jpeg");
    assert_eq!(&original.bytes[..], &original_of(PIER)[..]);
    // A child's phone asks the same way.
    assert_eq!(nora.hub_photo_albums(&url, &hub_id).unwrap(), albums);

    // Sam picks the lake photo into the holiday card's collection: an `immich:` pick, its thumbnail the proof.
    let card = sam
        .store_mut()
        .add_photo_collection(
            &sam_id(),
            &NewPhotoCollection {
                title: "2026 holiday card picks".into(),
                kind: Some("holiday_card".into()),
                year: Some("2026".into()),
                note: None,
                external_source: Some(format!("immich:{ALBUM}")),
            },
            &SaveOptions::default(),
        )
        .unwrap()
        .id;
    sam.add_photo_pick_file(
        &sam_id(),
        &card,
        &thumb.bytes,
        &NewPhotoPick {
            ref_key: Some(lake.source_ref.clone()),
            caption: Some("The lake at sunset".into()),
            ..Default::default()
        },
        &SaveOptions::default(),
    )
    .unwrap();
    sam.sync().unwrap();
    sam.send_files().unwrap();
    jo.sync().unwrap();
    jo.fetch_files().unwrap();
    let page = jo.store().photo_collection(&card).unwrap().unwrap();
    assert_eq!(page.picks.len(), 1);
    let pick = &page.picks[0];
    assert_eq!(pick.ref_key, format!("immich:{LAKE}"));
    assert_eq!(pick.source, "immich");
    assert_eq!(pick.caption.as_deref(), Some("The lake at sunset"));
    let proof = pick.file.clone().expect("its proof");
    assert_eq!(
        std::fs::read(jo.file_path(&proof).unwrap()).unwrap(),
        thumb_of(LAKE),
        "Jo's phone holds the thumbnail as the pick's proof"
    );

    // A clock the hub finds off: signed again, once, at the hub's own time; and said if it keeps finding it off.
    let given = w.clock.now();
    let link = Arc::new(ClockOff {
        inner: HttpHub::default(),
        stale: AtomicBool::new(true),
        always: AtomicBool::new(false),
        hub_time: given,
        sent_at: Mutex::new(Vec::new()),
    });
    sam.set_hub_link(link.clone());
    assert_eq!(sam.hub_photo_albums(&url, &hub_id).unwrap(), albums);
    assert_eq!(
        link.sent_at.lock().unwrap().last().unwrap(),
        &given.to_text()
    );
    assert_eq!(link.sent_at.lock().unwrap().len(), 2);
    link.always.store(true, Ordering::SeqCst);
    assert!(matches!(
        sam.hub_photo_albums(&url, &hub_id).unwrap_err(),
        SyncError::Hub(HubProblem::Stale)
    ));
    sam.set_hub_link(Arc::new(HttpHub::default()));

    // Signed for another hub, a photo the hub doesn't show, and a hub that isn't there.
    let not_the_hub = sam.device_id().unwrap();
    assert_eq!(
        refused_with(sam.hub_photo_albums(&url, &not_the_hub).unwrap_err()),
        401
    );
    assert_eq!(
        refused_with(
            sam.hub_photo_asset(&url, &hub_id, "4444dddd", HubPhotoSize::Original)
                .unwrap_err()
        ),
        404
    );
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let gone = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    assert!(matches!(
        sam.hub_photo_albums(&gone, &hub_id).unwrap_err(),
        SyncError::Hub(HubProblem::NoAnswer(_))
    ));
    assert!(matches!(
        sam.hub_photo_albums("hub.local", &hub_id).unwrap_err(),
        SyncError::Hub(HubProblem::BadAddress)
    ));

    // Sam removes Jo's phone: the household moves to a new key. Jo's phone, not yet told, is refused by the
    // hub; Nora's phone, not yet caught up, can't open what the hub now seals until it is.
    let old_key = running.ctx.key_ring().unwrap().current().unwrap().number();
    sam.remove_device(jo.device_id().unwrap(), None).unwrap();
    sam.sync().unwrap();
    let jo_id = jo.device_id().unwrap();
    running.wait_for(20, |_| {
        running
            .ctx
            .members()
            .unwrap()
            .is_some_and(|m| m.current_member(&jo_id).is_err())
            && running.ctx.key_ring().unwrap().current().unwrap().number() > old_key
    });
    assert_eq!(
        refused_with(jo.hub_photo_albums(&url, &hub_id).unwrap_err()),
        403
    );
    let new_key = running.ctx.key_ring().unwrap().current().unwrap().number();
    match nora.hub_photo_albums(&url, &hub_id).unwrap_err() {
        SyncError::MissingKey(n) => assert_eq!(n, new_key),
        other => panic!("{other:?}"),
    }
    nora.sync().unwrap();
    assert_eq!(nora.hub_photo_albums(&url, &hub_id).unwrap(), albums);
    jo.sync().unwrap();
    assert!(matches!(
        jo.hub_photo_albums(&url, &hub_id).unwrap_err(),
        SyncError::Removed
    ));
    let stranger = DeviceId::random();
    assert_eq!(
        refused_with(sam.hub_photo_albums(&url, &stranger).unwrap_err()),
        401
    );
    running.stop();
}

const BEACH: &str = "7777aaaa-0000-4000-8000-000000000007";
const SNOW_HILL: &str = "8888bbbb-0000-4000-8000-000000000008";
const SAM_IN_IMMICH: &str = "9a8b7c6d-0000-4000-8000-00000000000a";
const NORA_IN_IMMICH: &str = "1b2c3d4e-0000-4000-8000-00000000000b";

/// A stand-in Immich whose whole library can be searched: the summer album's two photos, the beach (Sam and Nora,
/// a favourite, 2024) and the snowy hill (Nora, 2026) beyond it; Sam and Nora as its people. A search finds what
/// has every person named, in the year, a favourite if asked, with the words if any.
fn searchable_immich() -> MockHttp {
    let photo = |id: &str, taken: &str, people: &[&str], favorite: bool, words: &str| {
        json!({
            "id": id, "type": "IMAGE", "isTrashed": false, "isFavorite": favorite,
            "fileCreatedAt": taken, "localDateTime": taken,
            "exifInfo": {"exifImageWidth": 4032, "exifImageHeight": 3024, "dateTimeOriginal": taken, "description": words},
            "people": people.iter().map(|p| json!({"id": p})).collect::<Vec<_>>(),
        })
    };
    let lake = photo(
        LAKE,
        "2026-07-04T18:20:00.000Z",
        &[SAM_IN_IMMICH, NORA_IN_IMMICH],
        true,
        "lake",
    );
    let pier = photo(PIER, "2026-07-05T09:00:00.000Z", &[], false, "pier");
    let library = [
        pier.clone(),
        lake.clone(),
        photo(
            SNOW_HILL,
            "2026-02-02T10:00:00.000Z",
            &[NORA_IN_IMMICH],
            false,
            "snow on the hill",
        ),
        photo(
            BEACH,
            "2024-08-01T12:00:00.000Z",
            &[SAM_IN_IMMICH, NORA_IN_IMMICH],
            true,
            "beach",
        ),
    ];
    MockHttp::start(move |r| {
        if r.header("x-api-key") != Some(KEY) {
            return Response::error(401, "Invalid API key");
        }
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/api/albums") => Response::json(
                200,
                &json!([{"id": ALBUM, "albumName": "Summer at the lake", "assetCount": 2}]),
            ),
            ("GET", p) if p == format!("/api/albums/{ALBUM}") => Response::json(
                200,
                &json!({"id": ALBUM, "albumName": "Summer at the lake", "assets": [lake, pier]}),
            ),
            ("GET", "/api/people") => Response::json(
                200,
                &json!({"people": [
                    {"id": SAM_IN_IMMICH, "name": "Sam", "isHidden": false},
                    {"id": NORA_IN_IMMICH, "name": "Nora", "isHidden": false, "isFavorite": true},
                ], "hasNextPage": false}),
            ),
            ("POST", "/api/search/metadata" | "/api/search/smart") => {
                let body: serde_json::Value = serde_json::from_slice(&r.body).unwrap();
                let wanted: Vec<&str> = body["personIds"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|p| p.as_str()).collect())
                    .unwrap_or_default();
                let items: Vec<&serde_json::Value> = library
                    .iter()
                    .filter(|a| {
                        let taken = a["fileCreatedAt"].as_str().unwrap();
                        wanted.iter().all(|p| {
                            a["people"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|x| x["id"] == *p)
                        }) && body["takenAfter"].as_str().is_none_or(|t| taken >= t)
                            && body["takenBefore"].as_str().is_none_or(|t| taken <= t)
                            && body["isFavorite"]
                                .as_bool()
                                .is_none_or(|f| a["isFavorite"] == f)
                            && body["query"].as_str().is_none_or(|q| {
                                a["exifInfo"]["description"].as_str().unwrap().contains(q)
                            })
                    })
                    .collect();
                Response::json(200, &json!({"assets": {"items": items, "nextPage": null}}))
            }
            (_, p) if p.ends_with("/thumbnail") => {
                let id = p
                    .trim_start_matches("/api/assets/")
                    .trim_end_matches("/thumbnail");
                Response::new(200, "image/webp", thumb_of(id))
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

#[test]
fn phones_search_the_hubs_photos_by_people_year_favourites_and_words_on_the_lan_and_through_the_tunnel(
) {
    use homefellow_core::family_screen::DeviceSettingsChange;
    use homefellow_core::home::{KindFields, NewEntity};
    use homefellow_core::{HubPhotoPerson, HubPhotoSearchQuery, Who};
    use homefellow_mailbox_client::HubClient;
    use homefellow_protocol::RowId;

    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let nora = sam
        .store_mut()
        .add_entity(
            &sam_id(),
            &NewEntity {
                name: "Nora".into(),
                picture: None,
                fields: KindFields::Person(Default::default()),
            },
            &SaveOptions::default(),
        )
        .unwrap()
        .id;
    sam.sync().unwrap();
    let (mut screen, _) = joined_phone(&w, &mut sam, "kitchen", false);
    let screen_row = RowId::from_bytes(*screen.device_id().unwrap().as_bytes());
    sam.store_mut()
        .set_device_settings(
            &Who::person(sam_id()),
            &screen_row,
            &DeviceSettingsChange {
                shared: Some(true),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    screen.sync().unwrap();
    let hub = joined_hub(&w, &mut sam, "hub");
    for d in [&mut sam, &mut screen] {
        d.set_hub_link(Arc::new(HubClient::default()));
    }

    let mock = searchable_immich();
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[api]\nenabled = true\n[tunnel]\nenabled = true\nrelay_urls = [\"none\"]\nbind = \"127.0.0.1:0\"\n\
             [immich]\nenabled = true\nbase_url = \"{}\"\napi_key = \"{KEY}\"\nallow_library_search = true\n",
            mock.url()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    running.wait_for(20, |h| {
        h.connectors
            .immich
            .as_ref()
            .is_some_and(|i| i.assets == 2 && i.people.len() == 2)
    });
    let hub_id = running.ctx.device_id().unwrap();

    for url in [running.url(), running.tunnel_url()] {
        // Immich's people, linked by name to Home's.
        let people = sam.hub_photo_people(&url, &hub_id).unwrap();
        assert!(people.library_search_enabled);
        assert_eq!(
            people.people,
            vec![
                HubPhotoPerson {
                    id: SAM_IN_IMMICH.into(),
                    name: "Sam".into(),
                    entity_id: Some(sam_id().to_text()),
                    is_favorite: false,
                },
                HubPhotoPerson {
                    id: NORA_IN_IMMICH.into(),
                    name: "Nora".into(),
                    entity_id: Some(nora.to_text()),
                    is_favorite: true,
                },
            ],
            "{url}"
        );

        // Sam and Nora (by Home's ids), 2024, favourites: the beach, beyond the albums; and its photos.
        let found = sam
            .hub_photo_search(
                &url,
                &hub_id,
                &HubPhotoSearchQuery {
                    people: vec![sam_id().to_text(), nora.to_text()],
                    year: Some("2024".into()),
                    favorites: true,
                    album_id: Some(String::new()),
                    page: Some(1),
                    limit: Some(60),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(found.page, 1);
        assert!(!found.has_more);
        assert!(found.library_search_enabled);
        let ids: Vec<&str> = found.assets.iter().map(|a| a.asset_id.as_str()).collect();
        assert_eq!(ids, vec![BEACH]);
        let beach = &found.assets[0];
        assert!(beach.is_favorite);
        assert_eq!(beach.source_ref, format!("immich:{BEACH}"));
        assert_eq!(beach.taken_at.as_deref(), Some("2024-08-01T12:00:00.000Z"));
        let mut people_in = vec![sam_id().to_text(), nora.to_text()];
        people_in.sort();
        assert_eq!(beach.entity_ids, people_in);
        let thumb = sam
            .hub_photo_asset(&url, &hub_id, BEACH, HubPhotoSize::Thumb)
            .unwrap();
        assert_eq!(&thumb.bytes[..], &thumb_of(BEACH)[..]);
        let original = sam
            .hub_photo_asset(&url, &hub_id, BEACH, HubPhotoSize::Original)
            .unwrap();
        assert_eq!(&original.bytes[..], &original_of(BEACH)[..]);

        // By words: the snowy hill. Until a search gives it, it can't be fetched.
        let snow = sam
            .hub_photo_search(
                &url,
                &hub_id,
                &HubPhotoSearchQuery {
                    query: Some("snow".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let ids: Vec<&str> = snow.assets.iter().map(|a| a.asset_id.as_str()).collect();
        assert_eq!(ids, vec![SNOW_HILL]);
        sam.hub_photo_asset(&url, &hub_id, SNOW_HILL, HubPhotoSize::Display)
            .unwrap();
        assert_eq!(
            refused_with(
                sam.hub_photo_asset(&url, &hub_id, "4444dddd", HubPhotoSize::Thumb)
                    .unwrap_err()
            ),
            404
        );

        // The feed says which are favourites too.
        let feed = sam.hub_photo_feed(&url, &hub_id, ALBUM).unwrap();
        let favourites: Vec<bool> = feed.assets.iter().map(|a| a.is_favorite).collect();
        assert_eq!(favourites, vec![false, true]);

        // A search that isn't one isn't sent; the family screen is refused.
        assert!(matches!(
            sam.hub_photo_search(
                &url,
                &hub_id,
                &HubPhotoSearchQuery {
                    year: Some("26".into()),
                    ..Default::default()
                }
            )
            .unwrap_err(),
            SyncError::Hub(HubProblem::BadSearch)
        ));
        assert_eq!(
            refused_with(screen.hub_photo_people(&url, &hub_id).unwrap_err()),
            403
        );
        assert_eq!(
            refused_with(
                screen
                    .hub_photo_search(&url, &hub_id, &HubPhotoSearchQuery::default())
                    .unwrap_err()
            ),
            403
        );
        assert_eq!(
            refused_with(
                screen
                    .hub_photo_asset(&url, &hub_id, BEACH, HubPhotoSize::Thumb)
                    .unwrap_err()
            ),
            404
        );
        assert_eq!(screen.hub_photo_albums(&url, &hub_id).unwrap().len(), 1);
    }
    let searches = running
        .health
        .snapshot()
        .connectors
        .immich
        .unwrap()
        .searches;
    assert_eq!(searches, 4);
    running.stop();
}
