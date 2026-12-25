//! The tunnel, end to end: the hub running with `[tunnel]` on loopback iroh (no relay) and its Immich bridge in
//! front of a stand-in Immich, and the Riveras' phones asking it through the core's one hub client at its
//! `iroh://` address (`Device::hub_photo_albums`, `hub_photo_feed`, `hub_photo_asset`, the calls every app makes
//! through the FFI), each request signed with the phone's key and each answer opened with the household's. The
//! hub's address is its tunnel key's, the same after a restart; only signed household requests to photos and Ask
//! are answered (nothing else is there, not even `/healthz`); a request already made over the LAN can't be made
//! again through the tunnel; and a removed phone is refused through the tunnel too.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use homefellow_core::keys::device_signing_key;
use homefellow_core::{HubPhotoSize, HubProblem, SyncError};
use homefellow_mailbox::WallClock as _;
use homefellow_mailbox_client::HubClient;
use homefellow_node::http::Response;
use homefellow_node::keystore::{EncryptedFileKeyStore, HubItem, KeyMode, MasterKey};
use homefellow_node::member;
use homefellow_node::tunnel;
use homefellow_protocol::hub::{
    sign_hub_request, unseal_hub_response, HubCall, HubLink, IrohHubAddress, TunnelRelay,
};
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
                Response::new(200, "image/webp", format!("thumbnail of {id}"))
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

fn refused_with(e: SyncError) -> u16 {
    match e {
        SyncError::Hub(HubProblem::Refused { status, .. }) => status,
        other => panic!("not a refusal: {other:?}"),
    }
}

#[test]
fn phones_away_from_home_reach_the_hubs_photos_through_its_tunnel() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let (mut jo, jo_keys) = joined_phone(&w, &mut sam, "jo", true);
    let hub = joined_hub(&w, &mut sam, "hub");
    jo.sync().unwrap();
    let tunnel_key = hub.tunnel_key.clone();
    for d in [&mut sam, &mut jo] {
        d.set_hub_link(Arc::new(HubClient::default()));
    }

    let mock = immich();
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[tunnel]\nenabled = true\nrelay_urls = [\"none\"]\nbind = \"127.0.0.1:0\"\n\
             [immich]\nenabled = true\nbase_url = \"{}\"\napi_key = \"{KEY}\"\n",
            mock.url()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    running.wait_for(20, |h| {
        h.connectors.immich.as_ref().is_some_and(|i| i.assets == 2)
    });
    let hub_id = running.ctx.device_id().unwrap();

    // The hub's address is its tunnel key's; this run's adds where it listens, on this computer.
    let stable = running.tunnel.as_ref().unwrap().address();
    assert_eq!(
        stable,
        tunnel::address_for(&tunnel_key, &cfg.tunnel).to_text()
    );
    let url = running.tunnel_url();
    let parsed = IrohHubAddress::parse(&url).unwrap();
    assert_eq!(parsed.relay, TunnelRelay::Disabled);
    assert!(!parsed.addrs.is_empty());
    assert!(parsed.addrs.iter().all(|a| a.ip().is_loopback()));
    assert!(url.starts_with(&stable));
    let shown = running.health.snapshot().connectors.tunnel.unwrap();
    assert_eq!(shown.address, stable);
    assert_eq!(shown.local_address.as_deref(), Some(url.as_str()));

    // The albums, an album's feed, a thumbnail and a print-size original, through the tunnel.
    let albums = sam.hub_photo_albums(&url, &hub_id).unwrap();
    assert_eq!(albums.len(), 1);
    assert_eq!(albums[0].name, "Summer at the lake");
    let feed = sam.hub_photo_feed(&url, &hub_id, ALBUM).unwrap();
    let ids: Vec<&str> = feed.assets.iter().map(|a| a.asset_id.as_str()).collect();
    assert_eq!(ids, vec![PIER, LAKE]);
    let thumb = sam
        .hub_photo_asset(&url, &hub_id, LAKE, HubPhotoSize::Thumb)
        .unwrap();
    assert_eq!(thumb.content_type, "image/webp");
    assert_eq!(&thumb.bytes[..], format!("thumbnail of {LAKE}").as_bytes());
    let original = sam
        .hub_photo_asset(&url, &hub_id, PIER, HubPhotoSize::Original)
        .unwrap();
    assert_eq!(original.content_type, "image/jpeg");
    assert_eq!(&original.bytes[..], &original_of(PIER)[..]);
    assert_eq!(jo.hub_photo_albums(&url, &hub_id).unwrap(), albums);
    // The same calls over the LAN, and the stable address alone is a well-formed one too.
    assert_eq!(
        sam.hub_photo_albums(&running.url(), &hub_id).unwrap(),
        albums
    );
    assert!(IrohHubAddress::parse(&stable).is_some());

    // Through the tunnel: a request nobody signed is refused; nothing but photos and Ask is there at all.
    let raw = HubClient::default();
    let send = |method: &str, target: &str, headers: &[(&'static str, String)]| {
        raw.send(&HubCall {
            hub_url: &url,
            method,
            target,
            headers,
            body: b"",
        })
        .unwrap()
    };
    assert_eq!(send("GET", "/api/v1/photos/albums", &[]).status, 401);
    for target in [
        "/healthz",
        "/mcp",
        "/api/v1/today",
        "/api/v1/lists",
        "/api/status",
        "/",
    ] {
        let got = send("GET", target, &[]);
        assert_eq!(got.status, 404, "{target}");
    }
    assert_eq!(send("POST", "/mcp", &[]).status, 404);

    // A request signed and made once over the LAN can't be made again through the tunnel: one nonce cache.
    let (jo_id, jo_key) = device_signing_key(&jo_keys).unwrap().unwrap();
    let target = "/api/v1/photos/albums";
    let signed = sign_hub_request(jo_id, &jo_key, hub_id, "GET", target, b"", w.clock.now());
    let lan = call(
        "GET",
        &format!("{}{target}", running.url()),
        &signed.headers(),
        None,
    );
    assert_eq!(lan.status, 200);
    let again = send("GET", target, &signed.headers());
    assert_eq!(
        again.status,
        401,
        "{}",
        String::from_utf8_lossy(&again.body)
    );
    // A fresh one through the tunnel opens as the LAN's does.
    let fresh = sign_hub_request(jo_id, &jo_key, hub_id, "GET", target, b"", w.clock.now());
    let got = send("GET", target, &fresh.headers());
    assert_eq!(got.status, 200);
    let n: u32 = got.header("homefellow-key").unwrap().parse().unwrap();
    let ring = homefellow_core::keys::key_ring(&jo_keys).unwrap();
    let opened = unseal_hub_response(&ring, &fresh, n, &got.body).unwrap();
    assert_eq!(opened.content_type, "application/json");
    assert!(
        !got.body.windows(7).any(|w| w == b"Summer "),
        "sealed on the way"
    );

    // Sam removes Jo's phone: the hub refuses it through the tunnel too.
    let old_key = running.ctx.key_ring().unwrap().current().unwrap().number();
    sam.remove_device(jo.device_id().unwrap(), None).unwrap();
    sam.sync().unwrap();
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
    sam.sync().unwrap();
    assert_eq!(sam.hub_photo_albums(&url, &hub_id).unwrap(), albums);
    let t = running.health.snapshot().connectors.tunnel.unwrap();
    assert!(t.requests >= 12, "{t:?}");
    assert!(t.refused >= 9, "{t:?}");

    // A hub that isn't there is no answer, and an address that isn't one is said as such.
    let data_dir = running.data_dir.clone();
    running.stop();
    sam.set_hub_link(Arc::new(HubClient::new(Duration::from_secs(2))));
    assert!(matches!(
        sam.hub_photo_albums(&url, &hub_id).unwrap_err(),
        SyncError::Hub(HubProblem::NoAnswer(_))
    ));
    assert!(matches!(
        sam.hub_photo_albums("iroh://hub", &hub_id).unwrap_err(),
        SyncError::Hub(HubProblem::BadAddress)
    ));

    // After a restart the tunnel's key, and so the hub's address, is the same: kept sealed with its other keys.
    let store = EncryptedFileKeyStore::open(
        member::keys_dir(&data_dir),
        KeyMode::Sealed(MasterKey::from_bytes([0x42; 32])),
    )
    .unwrap();
    let again = store.hub_secret(HubItem::TunnelKey).unwrap();
    assert_eq!(*again, *tunnel_key);
    assert_eq!(tunnel::address_for(&again, &cfg.tunnel).to_text(), stable);
}
