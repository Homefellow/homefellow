//! A fixture behind the same signed hub client as a phone. Only the
//! optional headless member in this WASI instance may answer these calls.
use crate::{
    args::Args,
    error::{Code, Failure},
    hub_ask, hub_auth,
    session::DemoKeys,
    House,
};
use homefellow_core::{limits::Role, HubPhotoSearchQuery, HubPhotoSize};
use homefellow_protocol::{
    hub::{HubAnswer, HubCall, HubLink, NoAnswer},
    DeviceId, FullDate, MemberList, Moment, RowId,
};
use serde::Deserialize;
use serde_json::{json, Value as Json};
use std::{fs, sync::Arc};

pub(super) const ADDRESS: &str = "https://hub.example";
const INPUT: &str = "/tmp/library-input.jpg";
const OUTPUT: &str = "/tmp/library-output.jpg";

#[derive(Deserialize)]
struct Library {
    albums: Vec<String>,
    people: Vec<String>,
    photos: Vec<Photo>,
}
#[derive(Deserialize)]
struct Photo {
    key: String,
    title: String,
    days: i64,
    album: usize,
    people: Vec<String>,
    keywords: String,
    #[serde(default)]
    favorite: bool,
}
struct LocalHub {
    node: DeviceId,
    index: usize,
    members: MemberList,
    nonces: Arc<hub_auth::NonceCache>,
    jobs: Arc<hub_ask::Jobs>,
    ask_access: Option<String>,
    today: FullDate,
    searchable: bool,
    offline: bool,
}
fn unavailable() -> NoAnswer {
    NoAnswer("The local home hub is unavailable.".into())
}

impl LocalHub {
    fn answer(&self, req: &hub_auth::Request) -> Result<(&'static str, Vec<u8>), NoAnswer> {
        let mut library: Library = serde_json::from_str(include_str!("../ui/sampleLibrary.json"))
            .map_err(|_| unavailable())?;
        if let Some(key) = req.path.strip_prefix("/api/v1/photos/asset/") {
            if !library.photos.iter().any(|p| p.key == key)
                || req.param("size").and_then(HubPhotoSize::parse).is_none()
            {
                return Err(unavailable());
            }
            // The static JPEG is staged at one fixed WASI path for the
            // duration of the call. Never accept paths or URLs from JS.
            let bytes = fs::read(INPUT).map_err(|_| unavailable())?;
            if bytes.len() > 1024 * 1024 || !bytes.starts_with(&[255, 216]) {
                return Err(unavailable());
            }
            return Ok(("image/jpeg", bytes));
        }
        let reply = match req.path.as_str() {
            "/api/v1/photos/albums" => {
                let albums: Vec<_> = library
                    .albums
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, name)| {
                        let count = library.photos.iter().filter(|p| p.album == i).count();
                        json!({
                            "id": i.to_string(), "name": name, "asset_count": count,
                            "feed_url": format!("/api/v1/photos/feed?album={i}")
                        })
                    })
                    .collect();
                json!({"albums":albums})
            }
            "/api/v1/photos/people" => {
                let people: Vec<_> = library
                    .people
                    .iter()
                    .filter(|_| self.searchable)
                    .map(|name| json!({"id":name,"name":name}))
                    .collect();
                json!({"people":people,"library_search_enabled":self.searchable})
            }
            "/api/v1/photos/feed" | "/api/v1/photos/search" => {
                let album = req.param("album");
                let who = req
                    .param("people")
                    .unwrap_or("")
                    .split(',')
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>();
                let words = req.param("query").unwrap_or("").to_lowercase();
                if !self.searchable && (!who.is_empty() || !words.is_empty()) {
                    return Err(unavailable());
                }
                library.photos.sort_by_key(|p| p.days);
                let assets: Vec<_> = library
                    .photos
                    .into_iter()
                    .filter_map(|p| {
                        let taken =
                            homefellow_core::rounds::add_days(self.today, -p.days)?.to_text();
                        let desc = format!("{} {} {}", p.title, p.keywords, p.people.join(" "))
                            .to_lowercase();
                        if album.is_some_and(|a| a != p.album.to_string())
                            || req.param("year").is_some_and(|y| !taken.starts_with(y))
                            || (req.param("favorites") == Some("true") && !p.favorite)
                            || !who
                                .iter()
                                .all(|id| p.people.iter().any(|person| person == id))
                            || !words.split_whitespace().all(|w| desc.contains(w))
                        {
                            return None;
                        }
                        let path = format!("/api/v1/photos/asset/{}?size=", p.key);
                        Some(json!({
                            "asset_id": p.key,
                            "source_ref": format!("immich:{}", p.key),
                            "album_ids": [p.album.to_string()],
                            "is_favorite": p.favorite,
                            "taken_at": format!("{taken}T12:00:00Z"),
                            "thumb_url": format!("{path}thumb"),
                            "display_url": format!("{path}display"),
                            "original_url": format!("{path}original")
                        }))
                    })
                    .collect();
                if req.path.ends_with("/search") {
                    let number = |key, default| {
                        req.param(key)
                            .and_then(|n| n.parse::<usize>().ok())
                            .unwrap_or(default)
                    };
                    let page = number("page", 1);
                    let limit = number("limit", 60);
                    let start = page.saturating_sub(1).saturating_mul(limit);
                    let more = assets.len() > start.saturating_add(limit);
                    let selected: Vec<_> = assets.into_iter().skip(start).take(limit).collect();
                    json!({"page":page,"has_more":more,"assets":selected,"library_search_enabled":self.searchable})
                } else {
                    json!({"album":album,"assets":assets})
                }
            }
            _ => return Err(unavailable()),
        };
        Ok(("application/json", reply.to_string().into_bytes()))
    }
}

impl HubLink for LocalHub {
    fn send(&self, call: &HubCall<'_>) -> Result<HubAnswer, NoAnswer> {
        let start = call.method == "POST" && call.target == hub_ask::PATH;
        if self.offline
            || call.hub_url != ADDRESS
            || (!start && (call.method != "GET" || !call.body.is_empty()))
        {
            return Err(unavailable());
        }
        let (path, query) = call.target.split_once('?').unwrap_or((call.target, ""));
        let req = hub_auth::Request {
            method: call.method.to_owned(),
            target: call.target.to_owned(),
            path: path.to_owned(),
            query: hub_auth::parse_query(query),
            headers: call
                .headers
                .iter()
                .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
                .collect(),
            body: call.body.to_vec(),
        };
        let verified =
            hub_auth::verify_request(&req, &self.node, &self.members, Moment::now(), &self.nonces)
                .map_err(|_| unavailable())?;
        let keys =
            homefellow_core::keys::key_ring(&DemoKeys(self.index)).map_err(|_| unavailable())?;
        let (kind, body) = if start {
            if req.header("content-type") != Some(hub_auth::SEALED_CONTENT_TYPE) {
                return Err(unavailable());
            }
            let opened = homefellow_protocol::hub::open_hub_request_body(
                &keys,
                &self.node,
                &verified.device,
                &verified.method,
                &verified.target,
                &req.body,
            )
            .map_err(|_| unavailable())?;
            if opened.content_type != "application/json" {
                return Err(unavailable());
            }
            (
                "application/json",
                self.jobs
                    .start(
                        self.node,
                        verified.device,
                        self.ask_access.as_deref().ok_or_else(unavailable)?,
                        &opened.body,
                    )
                    .ok_or_else(unavailable)?,
            )
        } else if let Some(job) = req.path.strip_prefix("/api/v1/ask/jobs/") {
            (
                "application/json",
                self.jobs
                    .poll(
                        self.node,
                        verified.device,
                        self.ask_access.as_deref().ok_or_else(unavailable)?,
                        job,
                    )
                    .ok_or_else(unavailable)?,
            )
        } else {
            self.answer(&req)?
        };
        let sealed = hub_auth::seal_response(&keys, &self.node, &verified, kind, &body)
            .map_err(|_| unavailable())?;
        Ok(HubAnswer {
            status: if start { 202 } else { 200 },
            headers: vec![
                ("content-type".into(), hub_auth::SEALED_CONTENT_TYPE.into()),
                (
                    hub_auth::HEADER_KEY.to_ascii_lowercase(),
                    sealed.key_number.to_string(),
                ),
            ],
            body: sealed.body,
        })
    }
}

// A frame never gets the personal catalogue. The signed album responses
// are narrowed here to the picker labels and the order of this album.
// Recheck the proof's source when actually opening a display picture.
fn frame(device: &homefellow_core::Device, node: &DeviceId, a: &Args) -> Result<Json, Failure> {
    let denied = || Failure::new(Code::NotOnAScreen, "Choose an available frame or album.");
    let read = a.text("read")?;
    if read == "albums" {
        let albums: Vec<_> = device
            .hub_photo_albums(ADDRESS, node)?
            .into_iter()
            .map(|album| json!({"id": album.id,"name":album.name}))
            .collect();
        return Ok(json!({"albums": albums}));
    }
    if !matches!(read.as_str(), "slides" | "display") || a.raw("size").is_some() {
        return Err(denied());
    }
    let key = if let Some(collection) = a.opt_row("collection")? {
        if read != "display" || a.raw("album").is_some() {
            return Err(denied());
        }
        let key = a.text("key")?;
        let reference = format!("immich:{key}");
        // Store::photo_collection itself refuses a personal collection.
        let page = device
            .store()
            .photo_collection(&collection)?
            .ok_or_else(denied)?;
        if !page.picks.iter().any(|p| p.ref_key == reference)
            || !device
                .hub_photo_feed(ADDRESS, node, "")?
                .assets
                .iter()
                .any(|p| p.asset_id == key && !p.album_ids.is_empty())
        {
            return Err(denied());
        }
        key
    } else {
        let album = a.text("album")?;
        if album.is_empty()
            || !device
                .hub_photo_albums(ADDRESS, node)?
                .iter()
                .any(|c| c.id == album)
        {
            return Err(denied());
        }
        let feed = device.hub_photo_feed(ADDRESS, node, &album)?;
        let slides: Vec<_> = feed
            .assets
            .into_iter()
            .filter(|p| p.album_ids.contains(&album))
            .take(60)
            .map(|p| p.asset_id)
            .collect();
        if read == "slides" {
            return Ok(json!({"slides":slides}));
        }
        let key = a.text("key")?;
        if !slides.contains(&key) {
            return Err(denied());
        }
        key
    };
    let asset = device.hub_photo_asset(ADDRESS, node, &key, HubPhotoSize::Display)?;
    fs::write(OUTPUT, &*asset.bytes).map_err(|_| Failure::arg("Can’t open this photo."))?;
    Ok(json!({"type":asset.content_type}))
}

impl House {
    pub(super) fn hub(&mut self, i: usize, name: &str, a: &Args) -> Result<Json, Failure> {
        let denied = || Failure::new(Code::NotOnAScreen, "Use the home hub on a personal device.");
        let missing = || Failure::arg("Can’t reach the home hub right now.");
        let client = &self.devices[i];
        let store = client.ops.device.store();
        let on_screen = name == "hub_frame_demo";
        if store.on_family_screen()? != on_screen
            || client.ops.device.role()? == Role::Node
            || (name != "hub_ask_demo"
                && !store
                    .household_apps()?
                    .get("photos")
                    .copied()
                    .unwrap_or(false))
        {
            return Err(denied());
        }
        if !on_screen {
            client.ops.author()?;
        }
        let node = a.device("device")?;
        let row = RowId::from_bytes(*node.as_bytes());
        if !store.node_settings(&row)?.node
            || client
                .ops
                .device
                .members()?
                .ok_or_else(missing)?
                .current_member(&node)
                .is_err()
        {
            return Err(missing());
        }
        let index = self
            .devices
            .iter()
            .position(|s| s.ops.device.device_id().ok() == Some(node))
            .ok_or_else(missing)?;
        let hub = &self.devices[index].ops.device;
        if hub.role()? != Role::Node
            || !matches!(hub.status()?, homefellow_core::Status::Member { .. })
        {
            return Err(missing());
        }
        let members = hub.members()?.ok_or_else(missing)?;
        let mode = a.text("mode")?;
        let today = a.date("today")?;
        let ask_access = if name == "hub_ask_demo" {
            let sender = client.ops.device.device_id()?;
            let person_device = RowId::from_bytes(*sender.as_bytes());
            if members.current_member(&sender).is_err()
                || hub.store().device_is_shared(&person_device)?
            {
                return Err(denied());
            }
            let access = client.ops.access_revision()?.ok_or_else(denied)?;
            if !matches!(a.text("read")?.as_str(), "start" | "poll") {
                return self.hub_jobs.run(node, sender, &access, hub.store(), a);
            }
            Some(access)
        } else {
            None
        };
        let link = LocalHub {
            node,
            ask_access,
            index,
            members,
            nonces: self.hub_nonces.clone(),
            jobs: self.hub_jobs.clone(),
            today,
            searchable: mode == "example",
            offline: !matches!(mode.as_str(), "example" | "albums"),
        };
        let device = &mut self.devices[i].ops.device;
        device.set_hub_link(Arc::new(link));
        if on_screen {
            return frame(device, &node, a);
        }
        if name == "hub_ask_demo" {
            return hub_ask::client(device, node, today, a);
        }
        if name == "hub_asset_demo" {
            let size = HubPhotoSize::parse(&a.text("size")?).ok_or_else(missing)?;
            let asset = device.hub_photo_asset(ADDRESS, &node, &a.text("key")?, size)?;
            fs::write(OUTPUT, &*asset.bytes).map_err(|_| missing())?;
            return Ok(json!({"type":asset.content_type}));
        }
        match a.text("read")?.as_str() {
            "catalog" => Ok(json!({
                "albums": device.hub_photo_albums(ADDRESS, &node)?,
                "filters": device.hub_photo_people(ADDRESS, &node)?
            })),
            "feed" => Ok(json!(device.hub_photo_feed(
                ADDRESS,
                &node,
                &a.opt_text("album")?.unwrap_or_default()
            )?)),
            "search" => {
                let q: HubPhotoSearchQuery = a.json("filter")?;
                Ok(json!(device.hub_photo_search(ADDRESS, &node, &q)?))
            }
            _ => Err(Failure::arg("Choose a library view.")),
        }
    }
}
