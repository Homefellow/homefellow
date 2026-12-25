//! The Immich photo bridge: the household's photos for family screens and holiday cards, from the family's own
//! Immich on the LAN or Tailscale, without a photo going through the mailbox.
//!
//! Every `refresh_interval_secs` the hub reads the albums named in `[immich] album_ids` (or, with none named,
//! every album shared with the API key's user) through Immich's REST API (`GET /api/albums`,
//! `GET /api/albums/{id}`), keeping a manifest of their pictures (videos are left out). Thumbnails and
//! display-size pictures (`GET /api/assets/{id}/thumbnail?size=thumbnail|preview`) are fetched when first asked
//! for (the newest thumbnails ahead of time) and kept in `cache_dir`, at most `cache_max_bytes`: the pictures
//! used longest ago go first. Only the cache's own files (`<asset id>.thumb`, `<asset id>.display`) are ever
//! counted or let go, whatever else is in the folder, and `node.toml` refuses a `cache_dir` that is, holds or
//! overlaps the data folder, the keys, the household's files or the backups. A print-size original (`GET /api/assets/{id}/original`) is fetched each time it's
//! asked for, up to `max_original_bytes`, and never kept.
//!
//! Immich's API key is sent only to Immich, as `x-api-key`; it never leaves the hub otherwise and is never
//! logged. Only pictures in the albums shown can be asked for, unless `allow_library_search` lets phones search
//! the whole library: then a picture a search gave lately can be fetched too (the newest [`MAX_SEARCHED`] given),
//! never one no search gave. What the hub's API answers is sealed ([`crate::hub_auth`], [`crate::api::photos`]).
//!
//! **People.** On each read the hub also reads the people Immich knows (`GET /api/people?withHidden=false`; the
//! hidden and the unnamed are left out) and links each to someone in Home: the one `[immich.person_map]` names, or
//! else the one person in Home of the same name (case and spacing aside), when Home has just one of that name and
//! the map doesn't already link them to someone else in Immich. The console shows each, and the lines to pin or
//! fill in `[immich.person_map]`.
//!
//! **Search** ([`ImmichBridge::search`]): people who are all in a picture, the year it was taken, favourites only,
//! words, one album; a page at a time. With `allow_library_search` off it looks through the albums shown, in
//! memory, and never asks Immich; on, it asks Immich's whole library (`POST /api/search/metadata`, or
//! `/api/search/smart` for words).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, RwLock, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use homefellow_core::{
    hub_photo_year, DEFAULT_HUB_PHOTO_SEARCH_LIMIT, MAX_HUB_PHOTO_SEARCH_LIMIT,
    MAX_HUB_PHOTO_SEARCH_PAGE, MAX_HUB_PHOTO_SEARCH_PEOPLE, MAX_HUB_PHOTO_SEARCH_QUERY,
};
use homefellow_protocol::RowId;
use serde::Serialize;
use serde_json::{json, Value as Json};
use zeroize::Zeroizing;

use crate::config::{read_secret, NodeConfig};
use crate::connectors::{AlbumHealth, HomePersonHealth, ImmichHealth, ImmichPersonHealth};
use crate::context::HubContext;
use crate::http::{self, Fetched};
use crate::supervisor::HealthHandle;
use crate::{NodeError, NodeResult};

/// How long one request to Immich may take.
const IMMICH_TIMEOUT: Duration = Duration::from_secs(60);
/// The largest album answer read.
const MAX_ALBUM_BYTES: u64 = 64 * 1024 * 1024;
/// The largest thumbnail read.
const MAX_THUMB_BYTES: u64 = 8 * 1024 * 1024;
/// The largest display-size picture read.
const MAX_DISPLAY_BYTES: u64 = 24 * 1024 * 1024;
/// How many thumbnails are fetched ahead of time on each read of the albums.
const PREFETCH_THUMBS: usize = 120;
/// The cache is trimmed to this share of its limit, so it isn't trimmed on every picture.
const TRIM_TO_PERCENT: u64 = 90;
/// The largest answer to a search, or to one page of Immich's people.
const MAX_SEARCH_BYTES: u64 = 16 * 1024 * 1024;
/// How many of the pictures searches of the whole library gave may be fetched afterwards: the newest given (or
/// fetched).
pub const MAX_SEARCHED: usize = 5_000;
/// The most pages of Immich's people read, and how many people on each.
const PEOPLE_PAGES: u32 = 10;
const PEOPLE_PAGE_SIZE: u32 = 500;
/// The most of Immich's people kept.
const MAX_PEOPLE: usize = 1_000;
/// The longest name of Immich's kept, in characters.
const MAX_NAME_CHARS: usize = 120;

/// A picture's size, as asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Size {
    /// Small, for a grid (Immich's `thumbnail`).
    Thumb,
    /// Screen-size, for a family screen's frame (Immich's `preview`).
    Display,
    /// The original, for printing (a holiday card).
    Original,
}

impl Size {
    /// From the API's `size=` value: `thumb`, `display` or `original`.
    pub fn parse(s: &str) -> Option<Size> {
        match s {
            "thumb" | "thumbnail" => Some(Size::Thumb),
            "display" | "preview" => Some(Size::Display),
            "original" => Some(Size::Original),
            _ => None,
        }
    }
    fn word(self) -> &'static str {
        match self {
            Size::Thumb => "thumb",
            Size::Display => "display",
            Size::Original => "original",
        }
    }

    /// Every size, as its word names a cached file.
    const ALL: [Size; 3] = [Size::Thumb, Size::Display, Size::Original];
}

/// One album as the hub's API lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AlbumView {
    /// Immich's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its pictures.
    pub asset_count: usize,
    /// Where its feed is.
    pub feed_url: String,
}

/// One picture in a feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FeedItem {
    /// Immich's id.
    pub asset_id: String,
    /// Where it's from, as the household's records would name it: `immich:<id>`.
    pub source_ref: String,
    /// When it was taken, as Immich has it.
    pub taken_at: Option<String>,
    /// Its width in pixels, when known.
    pub width: Option<u32>,
    /// Its height in pixels, when known.
    pub height: Option<u32>,
    /// The household's people in it (through `[immich.person_map]`).
    pub entity_ids: Vec<String>,
    /// The albums it's in (of those shown).
    pub album_ids: Vec<String>,
    /// Whether it's one of Immich's favourites.
    pub is_favorite: bool,
    /// The thumbnail.
    pub thumb_url: String,
    /// The display-size picture.
    pub display_url: String,
    /// The original, for printing.
    pub original_url: String,
}

/// Someone Immich knows by name, as the hub's API lists them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImmichPerson {
    /// Immich's id.
    pub id: String,
    /// Their name: Home's when they're linked to someone in Home, else Immich's.
    pub name: String,
    /// The person in Home they're linked to (through `[immich.person_map]`, or by name).
    pub entity_id: Option<String>,
    /// Whether they're one of Immich's favourites.
    pub is_favorite: bool,
}

/// A photo search as asked for; each part may be left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    /// People who are all in each picture: Immich person ids, or the ids of people in Home linked to them.
    pub people: Vec<String>,
    /// The year each was taken: `2026`.
    pub year: Option<String>,
    /// Only Immich's favourites.
    pub favorites: bool,
    /// Words: Immich's smart search with the whole library searched; an album's name or a date otherwise.
    pub query: Option<String>,
    /// One album.
    pub album: Option<String>,
    /// The page, from 1.
    pub page: u32,
    /// Pictures on a page: 1 to 100, a number outside that taken as the nearest.
    pub limit: u32,
}

impl Default for SearchQuery {
    fn default() -> Self {
        SearchQuery {
            people: Vec::new(),
            year: None,
            favorites: false,
            query: None,
            album: None,
            page: 1,
            limit: DEFAULT_HUB_PHOTO_SEARCH_LIMIT,
        }
    }
}

impl SearchQuery {
    /// The search a request's query asks for: `people=<id>,<id>&year=2026&favorites=true&query=snow&album=<id>&
    /// page=1&limit=60`. An empty value is the same as none.
    pub fn from_params(params: &[(String, String)]) -> Result<SearchQuery, PhotoError> {
        let get = |name: &str| {
            params
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.trim())
                .filter(|v| !v.is_empty())
        };
        let bad = |why: &str| PhotoError::BadSearch(why.to_owned());
        let favorites = match get("favorites") {
            None | Some("false" | "0") => false,
            Some("true" | "1") => true,
            Some(_) => return Err(bad("favorites is true or false")),
        };
        let page = match get("page") {
            None => 1,
            Some(p) => p
                .parse::<u32>()
                .map_err(|_| bad("page is a whole number from 1"))?,
        };
        let limit = match get("limit") {
            None => DEFAULT_HUB_PHOTO_SEARCH_LIMIT,
            Some(l) => l
                .parse::<u64>()
                .map_err(|_| bad("limit is a whole number from 1 to 100"))?
                .min(u64::from(MAX_HUB_PHOTO_SEARCH_LIMIT)) as u32,
        };
        Ok(SearchQuery {
            people: get("people")
                .map(|p| {
                    p.split(',')
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            year: get("year").map(str::to_owned),
            favorites,
            query: get("query").map(str::to_owned),
            album: get("album").map(str::to_owned),
            page,
            limit,
        })
    }

    /// The search, checked: at most ten people, each an id; a year from 1900 to 2999; words of at most 120
    /// characters; a page from 1; the limit taken into 1 to 100.
    fn check(&self) -> Result<Checked, PhotoError> {
        let bad = |why: String| Err(PhotoError::BadSearch(why));
        let mut people: Vec<String> = Vec::new();
        for p in &self.people {
            let p = p.trim().to_ascii_lowercase();
            if !is_safe_id(&p) {
                return bad(format!("{p:?} isn't a person's id"));
            }
            if !people.contains(&p) {
                people.push(p);
            }
        }
        if people.len() > MAX_HUB_PHOTO_SEARCH_PEOPLE {
            return bad(format!(
                "a search names at most {MAX_HUB_PHOTO_SEARCH_PEOPLE} people"
            ));
        }
        let year = match self
            .year
            .as_deref()
            .map(str::trim)
            .filter(|y| !y.is_empty())
        {
            None => None,
            Some(y) => match hub_photo_year(y) {
                Some(y) => Some(y),
                None => return bad("year is four digits, 1900 to 2999".to_owned()),
            },
        };
        let query = self
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_owned);
        if query
            .as_ref()
            .is_some_and(|q| q.chars().count() > MAX_HUB_PHOTO_SEARCH_QUERY)
        {
            return bad(format!(
                "a search's words are at most {MAX_HUB_PHOTO_SEARCH_QUERY} characters"
            ));
        }
        let album = match self
            .album
            .as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty())
        {
            None => None,
            Some(a) if is_safe_id(a) => Some(a.to_ascii_lowercase()),
            Some(a) => return bad(format!("{a:?} isn't an album's id")),
        };
        if !(1..=MAX_HUB_PHOTO_SEARCH_PAGE).contains(&self.page) {
            return bad(format!(
                "page is a whole number from 1 to {MAX_HUB_PHOTO_SEARCH_PAGE}"
            ));
        }
        Ok(Checked {
            people,
            year,
            favorites: self.favorites,
            query,
            album,
            page: self.page,
            limit: self.limit.clamp(1, MAX_HUB_PHOTO_SEARCH_LIMIT),
        })
    }
}

/// A search, checked ([`SearchQuery::check`]).
#[derive(Debug)]
struct Checked {
    people: Vec<String>,
    year: Option<u16>,
    favorites: bool,
    query: Option<String>,
    album: Option<String>,
    page: u32,
    limit: u32,
}

/// One page of a search's pictures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchPage {
    /// The pictures: newest first, or, searched by words through the whole library, the best match first.
    pub assets: Vec<FeedItem>,
    /// Which page.
    pub page: u32,
    /// Whether there's a page after it.
    pub has_more: bool,
    /// Whether the whole library was searched (`[immich] allow_library_search`), not just the albums shown.
    pub library_search_enabled: bool,
}

/// A picture's bytes and type.
pub struct Picture {
    /// `image/webp`, `image/jpeg`, …
    pub content_type: String,
    /// The bytes.
    pub bytes: Vec<u8>,
}

/// Why a photo couldn't be given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhotoError {
    /// Not an album or picture the hub shows.
    NotFound,
    /// Immich couldn't be reached, or refused.
    Unreachable(String),
    /// A search that isn't one: too many people, a year that isn't one, and so on. Says which.
    BadSearch(String),
}

impl std::fmt::Display for PhotoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PhotoError::NotFound => f.write_str("that isn't one of the photos this hub shows"),
            PhotoError::Unreachable(why) => write!(f, "Immich: {why}"),
            PhotoError::BadSearch(why) => f.write_str(why),
        }
    }
}

#[derive(Debug, Clone)]
struct Asset {
    id: String,
    taken_at: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    /// Immich's people in it, by Immich's ids.
    faces: Vec<String>,
    /// The household's people in it, by their ids in Home (through the links).
    people: Vec<String>,
    albums: Vec<String>,
    is_favorite: bool,
}

/// How someone in Immich is linked to someone in Home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LinkedBy {
    /// `[immich.person_map]` names them.
    Map,
    /// The one person in Home of the same name.
    Name,
}

impl LinkedBy {
    fn word(self) -> &'static str {
        match self {
            LinkedBy::Map => "person_map",
            LinkedBy::Name => "name",
        }
    }
}

/// Someone Immich knows by name, and who they are in Home.
#[derive(Debug, Clone)]
struct Person {
    id: String,
    /// Their name in Immich.
    name: String,
    is_favorite: bool,
    /// The person in Home they're linked to.
    entity_id: Option<String>,
    /// That person's name in Home, when Home has them.
    entity_name: Option<String>,
    linked_by: Option<LinkedBy>,
}

impl Person {
    /// As Immich has them, linked to no one yet.
    fn unlinked(&self) -> Person {
        Person {
            entity_id: None,
            entity_name: None,
            linked_by: None,
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone)]
struct Album {
    id: String,
    name: String,
    assets: Vec<String>,
}

#[derive(Debug, Default)]
struct Manifest {
    albums: Vec<Album>,
    assets: HashMap<String, Asset>,
    /// Immich's people, in Immich's order.
    people: Vec<Person>,
    /// Immich person id to the person's id in Home: `[immich.person_map]`'s, then those linked by name.
    links: BTreeMap<String, String>,
}

/// What's asked of Immich, so a refusal says plainly what to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asking {
    /// Albums and pictures.
    Pictures,
    /// The people it knows.
    People,
    /// A search of the library.
    Search,
}

const KEY_REFUSED: &str =
    "Immich refused the API key; make a new one in Immich (Account settings, then API keys) \
                           and put it in api_key_file";

struct Client {
    agent: ureq::Agent,
    base: String,
    key: Zeroizing<String>,
}

impl Client {
    fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<&Json>,
        limit: u64,
        asking: Asking,
    ) -> Result<Fetched, String> {
        let url = format!("{}{path}", self.base);
        let mut headers = vec![
            ("x-api-key", self.key.as_str().to_owned()),
            ("Accept", "application/json, image/*".to_owned()),
        ];
        let body = body.map(|b| serde_json::to_vec(b).unwrap_or_default());
        if body.is_some() {
            headers.push(("Content-Type", "application/json".to_owned()));
        }
        let got = http::fetch(&self.agent, method, &url, &headers, body, limit)?;
        let said = match (got.status, asking) {
            (200..=299, _) => return Ok(got),
            (401, _) | (403, Asking::Pictures) => KEY_REFUSED,
            (403, Asking::People) => {
                "Immich's API key may not read people; give it the person.read permission (Account settings, \
                 then API keys)"
            }
            (403, Asking::Search) => {
                "Immich's API key may not search; give it the asset.read permission (Account settings, then API \
                 keys)"
            }
            (404, Asking::Pictures) => "Immich has no such album or picture (was it deleted?)",
            (404, Asking::People) => "this Immich has no list of people to read",
            (404, Asking::Search) => "this Immich has no search to ask",
            (400, Asking::Search) => "Immich didn't take the search",
            (s, _) => return Err(format!("Immich answered {s}")),
        };
        Err(said.to_owned())
    }

    fn get(&self, path: &str, limit: u64) -> Result<Fetched, String> {
        self.send("GET", path, None, limit, Asking::Pictures)
    }

    fn json(&self, path: &str, asking: Asking) -> Result<Json, String> {
        let limit = match asking {
            Asking::Pictures => MAX_ALBUM_BYTES,
            Asking::People | Asking::Search => MAX_SEARCH_BYTES,
        };
        let got = self.send("GET", path, None, limit, asking)?;
        serde_json::from_slice(&got.body).map_err(|_| "Immich's answer didn't read".to_owned())
    }

    fn post_json(&self, path: &str, body: &Json, asking: Asking) -> Result<Json, String> {
        let got = self.send("POST", path, Some(body), MAX_SEARCH_BYTES, asking)?;
        serde_json::from_slice(&got.body).map_err(|_| "Immich's answer didn't read".to_owned())
    }
}

/// The cache of thumbnails and display-size pictures: one file each, the content type on its first line,
/// written beside and renamed over. Its total is counted as it's written and trimmed past the limit.
struct Cache {
    dir: PathBuf,
    max_bytes: u64,
    total: Mutex<Option<u64>>,
}

impl Cache {
    fn path(&self, id: &str, size: Size) -> PathBuf {
        self.dir.join(format!("{id}.{}", size.word()))
    }

    fn get(&self, id: &str, size: Size) -> Option<Picture> {
        let path = self.path(id, size);
        let bytes = std::fs::read(&path).ok()?;
        let split = bytes.iter().position(|b| *b == b'\n')?;
        let content_type = std::str::from_utf8(&bytes[..split]).ok()?.to_owned();
        // Used now: the last to go.
        if let Ok(f) = std::fs::File::options().write(true).open(&path) {
            let _ = f.set_modified(SystemTime::now());
        }
        Some(Picture {
            content_type,
            bytes: bytes[split + 1..].to_vec(),
        })
    }

    fn put(&self, id: &str, size: Size, p: &Picture) {
        let mut contents = Vec::with_capacity(p.content_type.len() + 1 + p.bytes.len());
        contents.extend_from_slice(p.content_type.as_bytes());
        contents.push(b'\n');
        contents.extend_from_slice(&p.bytes);
        let path = self.path(id, size);
        let tmp = self.dir.join(format!(".{id}.{}.new", size.word()));
        let mut total = self.total.lock().unwrap_or_else(|p| p.into_inner());
        // Counted before this picture is written (and less whatever it replaces), so it's counted once.
        let replaced = std::fs::metadata(&path).map_or(0, |m| m.len());
        let before = total
            .unwrap_or_else(|| self.scan().1)
            .saturating_sub(replaced);
        let written = std::fs::write(&tmp, &contents).and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            log_line!("warn", "keeping a picture in {}: {e}", self.dir.display());
            return;
        }
        let now = before + contents.len() as u64;
        *total = Some(now);
        if now > self.max_bytes {
            *total = Some(self.trim());
        }
    }

    /// The cache's own files (oldest use first) and their total: only those named as [`Cache::path`] names them,
    /// so nothing else that may be in the folder is ever counted or let go.
    fn scan(&self) -> (Vec<(SystemTime, u64, PathBuf)>, u64) {
        let mut files = Vec::new();
        let mut total = 0;
        if let Ok(dir) = std::fs::read_dir(&self.dir) {
            for e in dir.flatten() {
                let name = e.file_name();
                if !name.to_str().is_some_and(is_cache_file) {
                    continue;
                }
                let Ok(m) = e.metadata() else { continue };
                if !m.is_file() {
                    continue;
                }
                total += m.len();
                files.push((
                    m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    m.len(),
                    e.path(),
                ));
            }
        }
        files.sort();
        (files, total)
    }

    /// Lets the pictures used longest ago go until the cache is within its trimmed size; the new total.
    fn trim(&self) -> u64 {
        let (files, mut total) = self.scan();
        let target = self.max_bytes / 100 * TRIM_TO_PERCENT;
        for (_, len, path) in files {
            if total <= target {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
        total
    }

    fn counts(&self) -> (u64, u64) {
        let (files, total) = self.scan();
        (files.len() as u64, total)
    }
}

/// The pictures searches of the whole library gave lately, so they can be fetched afterwards: at most `cap`, the
/// one given (or fetched) longest ago let go first.
struct Searched {
    cap: usize,
    next: u64,
    at: HashMap<String, u64>,
    order: BTreeMap<u64, String>,
}

impl Searched {
    fn new(cap: usize) -> Searched {
        Searched {
            cap,
            next: 0,
            at: HashMap::new(),
            order: BTreeMap::new(),
        }
    }

    /// Keeps `id`, as the newest.
    fn keep(&mut self, id: &str) {
        if let Some(was) = self.at.remove(id) {
            self.order.remove(&was);
        }
        self.next += 1;
        self.at.insert(id.to_owned(), self.next);
        self.order.insert(self.next, id.to_owned());
        while self.at.len() > self.cap {
            match self.order.pop_first() {
                Some((_, old)) => {
                    self.at.remove(&old);
                }
                None => break,
            }
        }
    }

    fn has(&self, id: &str) -> bool {
        self.at.contains_key(id)
    }

    fn len(&self) -> usize {
        self.at.len()
    }
}

struct Signal {
    stop: bool,
    refresh: bool,
}

/// The bridge: its manifest, its cache, and the thread that reads the albums again.
pub struct ImmichBridge {
    client: Client,
    album_ids: Vec<String>,
    refresh_every: Duration,
    max_original: u64,
    person_map: BTreeMap<String, String>,
    library_search: bool,
    /// The household, for its people's names; none for a bridge started without it.
    household: Option<Arc<HubContext>>,
    manifest: RwLock<Manifest>,
    searched: Mutex<Searched>,
    cache: Cache,
    health: HealthHandle,
    signal: Mutex<Signal>,
    wake: Condvar,
    poller: Mutex<Option<JoinHandle<()>>>,
}

impl std::fmt::Debug for ImmichBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImmichBridge")
            .field("albums", &self.album_ids)
            .finish_non_exhaustive()
    }
}

impl ImmichBridge {
    /// Starts the bridge `[immich]` describes: reads the API key, makes the cache folder, and starts the thread
    /// that reads the albums now and every `refresh_interval_secs`.
    pub fn start(cfg: &NodeConfig, ctx: Arc<HubContext>) -> NodeResult<Arc<ImmichBridge>> {
        let mut bridge = ImmichBridge::new(cfg, ctx.health().clone())?;
        bridge.household = Some(ctx);
        let bridge = Arc::new(bridge);
        let weak = Arc::downgrade(&bridge);
        let handle = std::thread::Builder::new()
            .name("immich".into())
            .spawn(move || poll(weak))
            .map_err(|e| NodeError::io("starting the Immich bridge", e))?;
        *bridge.poller.lock().unwrap_or_else(|p| p.into_inner()) = Some(handle);
        Ok(bridge)
    }

    /// The bridge without its thread (nor the household, so Immich's people are linked through
    /// `[immich.person_map]` only): [`ImmichBridge::refresh`] reads the albums.
    pub fn new(cfg: &NodeConfig, health: HealthHandle) -> NodeResult<ImmichBridge> {
        let i = &cfg.immich;
        let key = match (&i.api_key_file, &i.api_key) {
            (Some(f), _) => read_secret(f, "immich.api_key_file")?,
            (None, Some(k)) => {
                log_line!(
                    "warn",
                    "immich.api_key is written in node.toml; keep it in its own file (api_key_file) instead"
                );
                Zeroizing::new(k.expose().to_owned())
            }
            (None, None) => return Err(NodeError::Config("immich needs api_key_file".to_owned())),
        };
        let dir = cfg.immich_cache_dir();
        crate::keystore::make_private_dir(&dir)?;
        let cache = Cache {
            dir,
            max_bytes: i.cache_max_bytes,
            total: Mutex::new(None),
        };
        let (files, bytes) = cache.counts();
        let max = i.cache_max_bytes;
        let library_search = i.allow_library_search;
        health.update(|h| {
            h.connectors.immich = Some(ImmichHealth {
                cached_files: files,
                cached_bytes: bytes,
                cache_max_bytes: max,
                library_search,
                ..ImmichHealth::default()
            })
        });
        // Immich's ids are lower case, however node.toml writes them.
        let person_map = i
            .person_map
            .iter()
            .map(|(person, entity)| (person.to_ascii_lowercase(), entity.clone()))
            .collect();
        Ok(ImmichBridge {
            client: Client {
                agent: http::client(IMMICH_TIMEOUT, false),
                base: i.base_url.trim_end_matches('/').to_owned(),
                key,
            },
            album_ids: i.album_ids.clone(),
            refresh_every: Duration::from_secs(i.refresh_interval_secs),
            max_original: i.max_original_bytes,
            person_map,
            library_search,
            household: None,
            manifest: RwLock::new(Manifest::default()),
            searched: Mutex::new(Searched::new(MAX_SEARCHED)),
            cache,
            health,
            signal: Mutex::new(Signal {
                stop: false,
                refresh: false,
            }),
            wake: Condvar::new(),
            poller: Mutex::new(None),
        })
    }

    /// Reads the albums again now (on the bridge's thread).
    pub fn refresh_now(&self) {
        self.signal
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .refresh = true;
        self.wake.notify_all();
    }

    /// Stops the bridge's thread.
    pub fn stop(&self) {
        self.signal.lock().unwrap_or_else(|p| p.into_inner()).stop = true;
        self.wake.notify_all();
        let handle = self.poller.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }

    /// Reads the albums and their pictures into the manifest, and the people Immich knows (linked to Home's), then
    /// fetches the newest thumbnails ahead of time. On failure the last manifest stays, and why is in the health;
    /// people that can't be read leave those read last time, and say why too.
    pub fn refresh(&self) -> Result<(), String> {
        let at = homefellow_protocol::Moment::now().to_text();
        let result = self.read_albums();
        let mut manifest = match result {
            Ok(m) => m,
            Err(why) => {
                let changed = self
                    .health
                    .snapshot()
                    .connectors
                    .immich
                    .is_none_or(|i| i.last_error.as_deref() != Some(&why));
                if changed {
                    log_line!("warn", "reading Immich's albums: {why}");
                }
                let said = why.clone();
                self.health.update(|h| {
                    if let Some(i) = h.connectors.immich.as_mut() {
                        i.last_refresh_at = Some(at.clone());
                        i.last_error = Some(said);
                    }
                });
                return Err(why);
            }
        };
        let (read, people_error) = match self.read_people() {
            Ok(p) => (p, None),
            Err(why) => {
                let last = self.manifest.read().unwrap_or_else(|p| p.into_inner());
                (
                    last.people.iter().map(Person::unlinked).collect(),
                    Some(why),
                )
            }
        };
        let home = self.home_people();
        let (people, links) = link_people(&self.person_map, read, &home);
        for a in manifest.assets.values_mut() {
            a.people = people_in(&a.faces, &links);
        }
        manifest.people = people;
        manifest.links = links;

        let albums: Vec<AlbumHealth> = manifest
            .albums
            .iter()
            .map(|a| AlbumHealth {
                id: a.id.clone(),
                name: a.name.clone(),
                assets: a.assets.len() as u64,
            })
            .collect();
        let assets = manifest.assets.len() as u64;
        let people_health: Vec<ImmichPersonHealth> = manifest
            .people
            .iter()
            .map(|p| ImmichPersonHealth {
                id: p.id.clone(),
                name: p.name.clone(),
                entity_id: p.entity_id.clone(),
                entity_name: p.entity_name.clone(),
                linked_by: p.linked_by.map(|b| b.word().to_owned()),
            })
            .collect();
        let linked: HashSet<&str> = manifest.links.values().map(String::as_str).collect();
        let unlinked: Vec<HomePersonHealth> = home
            .iter()
            .filter(|(id, _)| !linked.contains(id.as_str()))
            .map(|(id, name)| HomePersonHealth {
                id: id.clone(),
                name: name.clone(),
            })
            .collect();
        let said_before = self
            .health
            .snapshot()
            .connectors
            .immich
            .and_then(|i| i.people_error);
        if let Some(why) = people_error
            .as_ref()
            .filter(|w| said_before.as_ref() != Some(*w))
        {
            log_line!("warn", "reading Immich's people: {why}");
        }
        self.health.update(|h| {
            if let Some(i) = h.connectors.immich.as_mut() {
                i.albums = albums;
                i.assets = assets;
                i.people = people_health;
                i.unlinked_home_people = unlinked;
                i.people_error = people_error;
                i.last_refresh_at = Some(at.clone());
                i.last_ok_at = Some(at.clone());
                i.last_error = None;
            }
        });
        let newest: Vec<String> = newest_first(&manifest)
            .into_iter()
            .take(PREFETCH_THUMBS)
            .map(|a| a.id.clone())
            .collect();
        *self.manifest.write().unwrap_or_else(|p| p.into_inner()) = manifest;
        for id in newest {
            if self.stopping() {
                break;
            }
            if self.cache.get(&id, Size::Thumb).is_none() {
                let _ = self.fetch_cached(&id, Size::Thumb);
            }
        }
        self.count_cache();
        Ok(())
    }

    fn stopping(&self) -> bool {
        self.signal.lock().unwrap_or_else(|p| p.into_inner()).stop
    }

    fn read_albums(&self) -> Result<Manifest, String> {
        let ids: Vec<String> = if self.album_ids.is_empty() {
            let list = self
                .client
                .json("/api/albums?shared=true", Asking::Pictures)?;
            list.as_array()
                .ok_or("Immich's album list didn't read")?
                .iter()
                .filter_map(|a| a.get("id")?.as_str().map(str::to_owned))
                .filter(|id| is_safe_id(id))
                .collect()
        } else {
            self.album_ids.clone()
        };
        let mut manifest = Manifest::default();
        for id in ids {
            let a = self.client.json(
                &format!("/api/albums/{}?withoutAssets=false", http::encode(&id)),
                Asking::Pictures,
            )?;
            let name = a
                .get("albumName")
                .and_then(Json::as_str)
                .unwrap_or("Photos")
                .to_owned();
            let mut assets = Vec::new();
            for x in a
                .get("assets")
                .and_then(Json::as_array)
                .into_iter()
                .flatten()
            {
                let Some(asset) = asset_of(x) else {
                    continue;
                };
                assets.push(asset.id.clone());
                manifest
                    .assets
                    .entry(asset.id.clone())
                    .or_insert(asset)
                    .albums
                    .push(id.clone());
            }
            manifest.albums.push(Album { id, name, assets });
        }
        Ok(manifest)
    }

    /// The people Immich knows by name, page by page (an Immich that answers with a plain list, or with
    /// `{"people": [...]}` and no `hasNextPage`, in one), at most [`MAX_PEOPLE`].
    fn read_people(&self) -> Result<Vec<Person>, String> {
        let mut out: Vec<Person> = Vec::new();
        let mut seen = HashSet::new();
        for page in 1..=PEOPLE_PAGES {
            let got = self.client.json(
                &format!("/api/people?withHidden=false&page={page}&size={PEOPLE_PAGE_SIZE}"),
                Asking::People,
            )?;
            let (list, more) = match &got {
                Json::Array(list) => (list, false),
                Json::Object(o) => match o.get("people").and_then(Json::as_array) {
                    Some(list) => (
                        list,
                        o.get("hasNextPage").and_then(Json::as_bool) == Some(true),
                    ),
                    None => return Err("Immich's people didn't read".to_owned()),
                },
                _ => return Err("Immich's people didn't read".to_owned()),
            };
            for p in list.iter().filter_map(person_of) {
                if out.len() < MAX_PEOPLE && seen.insert(p.id.clone()) {
                    out.push(p);
                }
            }
            if !more || list.is_empty() || out.len() >= MAX_PEOPLE {
                break;
            }
        }
        Ok(out)
    }

    /// The people in Home, by id and name, from the hub's own read of the household; none before it has joined
    /// one, or for a bridge started without it.
    fn home_people(&self) -> Vec<(String, String)> {
        let Some(ctx) = &self.household else {
            return Vec::new();
        };
        let rows = ctx.read(|s| {
            s.rows("entity", false)
                .map_err(|e| NodeError::Sync(e.into()))
        });
        rows.map(|rows| {
            rows.iter()
                .filter(|r| r.get("type").as_text() == Some("person"))
                .filter_map(|r| {
                    let name = clean_name(r.get("name").as_text()?);
                    (!name.is_empty()).then(|| (r.id.clone(), name))
                })
                .collect()
        })
        .unwrap_or_default()
    }

    /// The albums shown.
    pub fn albums(&self) -> Vec<AlbumView> {
        let m = self.manifest.read().unwrap_or_else(|p| p.into_inner());
        m.albums
            .iter()
            .map(|a| AlbumView {
                id: a.id.clone(),
                name: a.name.clone(),
                asset_count: a.assets.len(),
                feed_url: format!("/api/v1/photos/feed?album={}", http::encode(&a.id)),
            })
            .collect()
    }

    /// One album's pictures, newest first; with no album, every album's.
    pub fn feed(&self, album: Option<&str>) -> Result<Vec<FeedItem>, PhotoError> {
        let m = self.manifest.read().unwrap_or_else(|p| p.into_inner());
        let assets: Vec<&Asset> = match album {
            Some(id) => {
                let a = m
                    .albums
                    .iter()
                    .find(|a| a.id == id)
                    .ok_or(PhotoError::NotFound)?;
                let mut v: Vec<&Asset> = a.assets.iter().filter_map(|i| m.assets.get(i)).collect();
                sort_newest_first(&mut v);
                v
            }
            None => newest_first(&m),
        };
        Ok(assets.into_iter().map(feed_item).collect())
    }

    /// Whether phones' search reaches Immich's whole library (`[immich] allow_library_search`).
    pub fn library_search(&self) -> bool {
        self.library_search
    }

    /// The people Immich knows by name, those linked to someone in Home first, then in Immich's order (its
    /// favourites, then those in the most pictures). With the whole library not searched, only those in the albums
    /// shown: the hub's API never says more of the library than the albums do.
    pub fn people(&self) -> Vec<ImmichPerson> {
        let m = self.manifest.read().unwrap_or_else(|p| p.into_inner());
        let in_albums: Option<HashSet<&str>> = (!self.library_search).then(|| {
            m.assets
                .values()
                .flat_map(|a| a.faces.iter().map(String::as_str))
                .collect()
        });
        let mut people: Vec<ImmichPerson> = m
            .people
            .iter()
            .filter(|p| {
                in_albums
                    .as_ref()
                    .is_none_or(|shown| shown.contains(p.id.as_str()))
            })
            .map(|p| ImmichPerson {
                id: p.id.clone(),
                name: p.entity_name.clone().unwrap_or_else(|| p.name.clone()),
                entity_id: p.entity_id.clone(),
                is_favorite: p.is_favorite,
            })
            .collect();
        people.sort_by_key(|p| p.entity_id.is_none());
        people
    }

    /// One page of the pictures `q` asks for. With the whole library not searched, only the albums shown are
    /// looked through (an album that isn't one of them is [`PhotoError::NotFound`]), newest first. Searched, Immich
    /// is asked (by words, the best match first; otherwise newest first), and each picture it gives may be fetched
    /// afterwards.
    pub fn search(&self, q: &SearchQuery) -> Result<SearchPage, PhotoError> {
        let q = q.check()?;
        let page = if self.library_search {
            self.search_library(&q)?
        } else {
            self.search_albums(&q)?
        };
        self.health.update(|h| {
            if let Some(i) = h.connectors.immich.as_mut() {
                i.searches += 1;
            }
        });
        Ok(page)
    }

    fn search_albums(&self, q: &Checked) -> Result<SearchPage, PhotoError> {
        let m = self.manifest.read().unwrap_or_else(|p| p.into_inner());
        let pool: Vec<&Asset> = match &q.album {
            Some(id) => {
                let a = m
                    .albums
                    .iter()
                    .find(|a| &a.id == id)
                    .ok_or(PhotoError::NotFound)?;
                a.assets.iter().filter_map(|i| m.assets.get(i)).collect()
            }
            None => m.assets.values().collect(),
        };
        let Some(wanted) = resolve(&m, &q.people) else {
            return Ok(no_more(q.page, false));
        };
        let album_names: HashMap<&str, String> = m
            .albums
            .iter()
            .map(|a| (a.id.as_str(), a.name.to_lowercase()))
            .collect();
        let words = q.query.as_ref().map(|w| w.to_lowercase());
        let mut found: Vec<&Asset> = pool
            .into_iter()
            .filter(|a| {
                wanted
                    .iter()
                    .all(|any_of| any_of.iter().any(|id| a.faces.contains(id)))
                    && q.year.is_none_or(|y| taken_in(a, y))
                    && (!q.favorites || a.is_favorite)
                    && words.as_ref().is_none_or(|w| {
                        a.taken_at
                            .as_ref()
                            .is_some_and(|t| t.to_lowercase().contains(w.as_str()))
                            || a.albums.iter().any(|al| {
                                album_names
                                    .get(al.as_str())
                                    .is_some_and(|n| n.contains(w.as_str()))
                            })
                    })
            })
            .collect();
        sort_newest_first(&mut found);
        let limit = q.limit as usize;
        let start = (q.page as usize - 1).saturating_mul(limit);
        Ok(SearchPage {
            assets: found
                .iter()
                .skip(start)
                .take(limit)
                .map(|a| feed_item(a))
                .collect(),
            page: q.page,
            has_more: found.len() > start.saturating_add(limit),
            library_search_enabled: false,
        })
    }

    fn search_library(&self, q: &Checked) -> Result<SearchPage, PhotoError> {
        // What's needed of the manifest is taken first: it isn't held while Immich is asked.
        let (wanted, in_album) = {
            let m = self.manifest.read().unwrap_or_else(|p| p.into_inner());
            let in_album: Option<HashSet<String>> = q
                .album
                .as_ref()
                .and_then(|id| m.albums.iter().find(|a| &a.id == id))
                .map(|a| a.assets.iter().cloned().collect());
            (resolve(&m, &q.people), in_album)
        };
        let Some(wanted) = wanted else {
            return Ok(no_more(q.page, true));
        };
        // Immich's search takes each id given as one more person in the picture, so someone in Home linked to more
        // than one person in Immich is searched for by the one Immich lists first.
        let mut person_ids: Vec<&str> = Vec::new();
        for any_of in &wanted {
            if let Some(first) = any_of.first() {
                if !person_ids.contains(&first.as_str()) {
                    person_ids.push(first);
                }
            }
        }
        // Both the older words for "in the timeline" (`isArchived`) and the newer (`visibility`): Immich drops
        // what it doesn't know, and what it answers is checked again below.
        let mut body = json!({
            "type": "IMAGE",
            "isTrashed": false,
            "isArchived": false,
            "visibility": "timeline",
            "withExif": true,
            "withPeople": true,
            "page": q.page,
            "size": q.limit,
        });
        if !person_ids.is_empty() {
            body["personIds"] = json!(person_ids);
        }
        if let Some(y) = q.year {
            body["takenAfter"] = json!(format!("{y:04}-01-01T00:00:00.000Z"));
            body["takenBefore"] = json!(format!("{y:04}-12-31T23:59:59.999Z"));
        }
        if q.favorites {
            body["isFavorite"] = json!(true);
        }
        if let Some(album) = &q.album {
            body["albumIds"] = json!([album]);
        }
        let path = match &q.query {
            Some(words) => {
                body["query"] = json!(words);
                "/api/search/smart"
            }
            None => {
                body["order"] = json!("desc");
                "/api/search/metadata"
            }
        };
        let got = self
            .client
            .post_json(path, &body, Asking::Search)
            .map_err(PhotoError::Unreachable)?;
        let (items, next) = match got.get("assets") {
            Some(a) => (a.get("items").and_then(Json::as_array), a.get("nextPage")),
            None => (None, None),
        };
        let items = items.ok_or_else(|| {
            PhotoError::Unreachable("Immich's search answer didn't read".to_owned())
        })?;
        let limit = q.limit as usize;
        let mut has_more = match next {
            None => items.len() >= limit,
            Some(Json::Null) => false,
            Some(Json::String(s)) => !s.trim().is_empty(),
            Some(Json::Bool(b)) => *b,
            Some(_) => true,
        };
        let mut found: Vec<Asset> = Vec::new();
        for x in items {
            if found.len() >= limit {
                has_more = true;
                break;
            }
            let Some(a) = asset_of(x).filter(|_| in_timeline(x)) else {
                continue;
            };
            // An album shown is held to the pictures the hub knows are in it, whether or not Immich took
            // `albumIds` (an older one doesn't).
            if in_album.as_ref().is_some_and(|ids| !ids.contains(&a.id)) {
                continue;
            }
            found.push(a);
        }
        {
            let m = self.manifest.read().unwrap_or_else(|p| p.into_inner());
            for a in &mut found {
                if let Some(known) = m.assets.get(&a.id) {
                    a.albums = known.albums.clone();
                    if a.faces.is_empty() {
                        a.faces = known.faces.clone();
                    }
                }
                a.people = people_in(&a.faces, &m.links);
            }
        }
        let mut searched = self.searched.lock().unwrap_or_else(|p| p.into_inner());
        for a in &found {
            searched.keep(&a.id);
        }
        drop(searched);
        Ok(SearchPage {
            assets: found.iter().map(feed_item).collect(),
            page: q.page,
            has_more,
            library_search_enabled: true,
        })
    }

    /// How many pictures searches gave that may still be fetched.
    pub fn searched_count(&self) -> usize {
        self.searched
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .len()
    }

    /// A picture at a size: from the cache, or fetched from Immich (and kept, but for an original). One in the
    /// albums shown; or, with the whole library searched, one a search gave lately, when `searched_too` says the
    /// device asking may have those (a family screen may not). Any other is [`PhotoError::NotFound`].
    pub fn asset(
        &self,
        id: &str,
        size: Size,
        searched_too: impl FnOnce() -> bool,
    ) -> Result<Picture, PhotoError> {
        if !is_safe_id(id) {
            return Err(PhotoError::NotFound);
        }
        let shown = self
            .manifest
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .assets
            .contains_key(id);
        if !shown {
            let given = self.library_search
                && self
                    .searched
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .has(id);
            if !given || !searched_too() {
                return Err(PhotoError::NotFound);
            }
            // Fetched now: the last to go.
            self.searched
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .keep(id);
        }
        let picture = match size {
            Size::Original => self.fetch(id, size)?,
            _ => match self.cache.get(id, size) {
                Some(p) => p,
                None => {
                    let p = self.fetch_cached(id, size)?;
                    self.count_cache();
                    p
                }
            },
        };
        self.health.update(|h| {
            if let Some(i) = h.connectors.immich.as_mut() {
                i.served += 1;
            }
        });
        Ok(picture)
    }

    fn fetch_cached(&self, id: &str, size: Size) -> Result<Picture, PhotoError> {
        let p = self.fetch(id, size)?;
        self.cache.put(id, size, &p);
        Ok(p)
    }

    fn fetch(&self, id: &str, size: Size) -> Result<Picture, PhotoError> {
        let id = http::encode(id);
        let (path, limit) = match size {
            Size::Thumb => (
                format!("/api/assets/{id}/thumbnail?size=thumbnail"),
                MAX_THUMB_BYTES,
            ),
            Size::Display => (
                format!("/api/assets/{id}/thumbnail?size=preview"),
                MAX_DISPLAY_BYTES,
            ),
            Size::Original => (format!("/api/assets/{id}/original"), self.max_original),
        };
        let got = self
            .client
            .get(&path, limit)
            .map_err(PhotoError::Unreachable)?;
        let content_type = got
            .header("content-type")
            .map(|c| c.split(';').next().unwrap_or(c).trim().to_owned())
            .filter(|c| c.starts_with("image/"))
            .unwrap_or_else(|| "application/octet-stream".to_owned());
        Ok(Picture {
            content_type,
            bytes: got.body,
        })
    }

    fn count_cache(&self) {
        let (files, bytes) = self.cache.counts();
        self.health.update(|h| {
            if let Some(i) = h.connectors.immich.as_mut() {
                i.cached_files = files;
                i.cached_bytes = bytes;
            }
        });
    }

    /// The cache's folder.
    pub fn cache_dir(&self) -> &Path {
        &self.cache.dir
    }
}

fn sort_newest_first(v: &mut [&Asset]) {
    v.sort_by(|a, b| b.taken_at.cmp(&a.taken_at).then_with(|| a.id.cmp(&b.id)));
}

fn newest_first(m: &Manifest) -> Vec<&Asset> {
    let mut v: Vec<&Asset> = m.assets.values().collect();
    sort_newest_first(&mut v);
    v
}

/// A picture as a feed or a search gives it.
fn feed_item(a: &Asset) -> FeedItem {
    let url = |size: &str| format!("/api/v1/photos/asset/{}?size={size}", http::encode(&a.id));
    FeedItem {
        asset_id: a.id.clone(),
        source_ref: format!("immich:{}", a.id),
        taken_at: a.taken_at.clone(),
        width: a.width,
        height: a.height,
        entity_ids: a.people.clone(),
        album_ids: a.albums.clone(),
        is_favorite: a.is_favorite,
        thumb_url: url("thumb"),
        display_url: url("display"),
        original_url: url("original"),
    }
}

/// An empty page: nothing (more) matches.
fn no_more(page: u32, library_search_enabled: bool) -> SearchPage {
    SearchPage {
        assets: Vec::new(),
        page,
        has_more: false,
        library_search_enabled,
    }
}

/// Whether a picture was taken in `year`, as Immich has its date (`2026-07-04T…`).
fn taken_in(a: &Asset, year: u16) -> bool {
    a.taken_at
        .as_deref()
        .and_then(|t| t.get(..5))
        .is_some_and(|start| start == format!("{year:04}-"))
}

/// A picture from Immich's asset JSON; none for a video, something trashed, or an id that isn't one. Its people
/// in Home are filled in from the links afterwards ([`people_in`]).
fn asset_of(x: &Json) -> Option<Asset> {
    let id = x.get("id")?.as_str()?.to_owned();
    if !is_safe_id(&id) {
        return None;
    }
    if x.get("type").and_then(Json::as_str).unwrap_or("IMAGE") != "IMAGE" {
        return None;
    }
    if x.get("isTrashed").and_then(Json::as_bool) == Some(true) {
        return None;
    }
    let exif = x.get("exifInfo");
    let dimension = |exif_key: &str, key: &str| {
        exif.and_then(|e| e.get(exif_key))
            .and_then(Json::as_u64)
            .or_else(|| x.get(key).and_then(Json::as_u64))
            .and_then(|n| u32::try_from(n).ok())
    };
    let taken_at = exif
        .and_then(|e| e.get("dateTimeOriginal"))
        .and_then(Json::as_str)
        .or_else(|| x.get("localDateTime").and_then(Json::as_str))
        .or_else(|| x.get("fileCreatedAt").and_then(Json::as_str))
        .map(str::to_owned);
    let faces: BTreeSet<String> = x
        .get("people")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| p.get("id")?.as_str())
        .filter(|p| is_safe_id(p))
        .map(str::to_owned)
        .collect();
    Some(Asset {
        id,
        taken_at,
        width: dimension("exifImageWidth", "width"),
        height: dimension("exifImageHeight", "height"),
        faces: faces.into_iter().collect(),
        people: Vec::new(),
        albums: Vec::new(),
        is_favorite: x.get("isFavorite").and_then(Json::as_bool).unwrap_or(false),
    })
}

/// Whether a picture a search of the whole library gave is one Immich's own timeline shows: not archived, nor
/// hidden or locked away.
fn in_timeline(x: &Json) -> bool {
    x.get("isArchived").and_then(Json::as_bool) != Some(true)
        && x.get("visibility")
            .and_then(Json::as_str)
            .is_none_or(|v| v == "timeline")
}

/// The household's people in a picture, by their ids in Home, from Immich's people in it.
fn people_in(faces: &[String], links: &BTreeMap<String, String>) -> Vec<String> {
    let people: BTreeSet<&String> = faces.iter().filter_map(|f| links.get(f)).collect();
    people.into_iter().cloned().collect()
}

/// Someone from Immich's people; none for the hidden, the unnamed, or an id that isn't one.
fn person_of(p: &Json) -> Option<Person> {
    let id = p.get("id")?.as_str()?;
    if !is_safe_id(id) || p.get("isHidden").and_then(Json::as_bool) == Some(true) {
        return None;
    }
    let name: String = clean_name(p.get("name")?.as_str()?)
        .chars()
        .take(MAX_NAME_CHARS)
        .collect();
    if name.is_empty() {
        return None;
    }
    Some(Person {
        id: id.to_ascii_lowercase(),
        name,
        is_favorite: p.get("isFavorite").and_then(Json::as_bool).unwrap_or(false),
        entity_id: None,
        entity_name: None,
        linked_by: None,
    })
}

/// A name on one line: no control characters, its spaces each one.
fn clean_name(name: &str) -> String {
    name.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A name as matched: case and spacing aside.
fn fold(name: &str) -> String {
    clean_name(name).to_lowercase()
}

/// Links each of Immich's people to someone in Home: the one `map` (`[immich.person_map]`) names; or else the one
/// person in Home whose name is the same (case and spacing aside), when Home has just one of that name and the map
/// doesn't already link them to someone in Immich. The people, and every link: the map's own, then those by name.
fn link_people(
    map: &BTreeMap<String, String>,
    people: Vec<Person>,
    home: &[(String, String)],
) -> (Vec<Person>, BTreeMap<String, String>) {
    let names: HashMap<&str, &str> = home
        .iter()
        .map(|(id, name)| (id.as_str(), name.as_str()))
        .collect();
    let mut by_name: HashMap<String, Vec<&str>> = HashMap::new();
    for (id, name) in home {
        by_name.entry(fold(name)).or_default().push(id);
    }
    let mapped: HashSet<&str> = map.values().map(String::as_str).collect();
    let mut links = map.clone();
    let people = people
        .into_iter()
        .map(|p| {
            let (entity, by) = match map.get(&p.id) {
                Some(e) => (Some(e.clone()), Some(LinkedBy::Map)),
                None => match by_name.get(&fold(&p.name)).map(Vec::as_slice) {
                    Some([only]) if !mapped.contains(only) => {
                        links.insert(p.id.clone(), (*only).to_owned());
                        (Some((*only).to_owned()), Some(LinkedBy::Name))
                    }
                    _ => (None, None),
                },
            };
            Person {
                entity_name: entity
                    .as_deref()
                    .and_then(|e| names.get(e))
                    .map(|n| (*n).to_owned()),
                entity_id: entity,
                linked_by: by,
                ..p
            }
        })
        .collect();
    (people, links)
}

/// Each person a search asks for, as the Immich ids any one of which in a picture means they're in it: someone in
/// Home as the people in Immich linked to them (in Immich's order), anyone else as Immich's id itself. None when
/// one is someone in Home nobody in Immich is linked to, so no picture has them all.
fn resolve(m: &Manifest, asked: &[String]) -> Option<Vec<Vec<String>>> {
    let order = |id: &str| {
        m.people
            .iter()
            .position(|p| p.id == id)
            .unwrap_or(usize::MAX)
    };
    asked
        .iter()
        .map(|who| {
            let mut linked: Vec<String> = m
                .links
                .iter()
                .filter(|(_, entity)| *entity == who)
                .map(|(person, _)| person.clone())
                .collect();
            linked.sort_by_key(|p| order(p));
            if !linked.is_empty() {
                Some(linked)
            } else if RowId::parse(who).is_ok() && !m.people.iter().any(|p| &p.id == who) {
                None
            } else {
                Some(vec![who.clone()])
            }
        })
        .collect()
}

/// Whether a file's name is one the cache gives a picture: `<asset id>.<size>` ([`Cache::path`]).
fn is_cache_file(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(id, size)| is_safe_id(id) && Size::ALL.iter().any(|s| s.word() == size))
}

/// An Immich id safe as a file name and in a URL: letters, digits and dashes.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The bridge's thread: reads the albums now, then every interval or when asked, until stopped.
fn poll(bridge: Weak<ImmichBridge>) {
    loop {
        let Some(b) = bridge.upgrade() else { return };
        let _ = b.refresh();
        let mut signal = b.signal.lock().unwrap_or_else(|p| p.into_inner());
        let deadline = std::time::Instant::now() + b.refresh_every;
        while !signal.stop && !signal.refresh {
            let now = std::time::Instant::now();
            if now >= deadline {
                break;
            }
            signal = b
                .wake
                .wait_timeout(signal, deadline - now)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
        if signal.stop {
            return;
        }
        signal.refresh = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache(dir: &Path, max: u64) -> Cache {
        Cache {
            dir: dir.to_path_buf(),
            max_bytes: max,
            total: Mutex::new(None),
        }
    }

    #[test]
    fn the_cache_keeps_type_and_bytes_and_lets_the_longest_unused_go() {
        let dir = tempfile::tempdir().unwrap();
        let c = cache(dir.path(), 10_000);
        let pic = |n: u8| Picture {
            content_type: "image/webp".into(),
            bytes: vec![n; 3000],
        };
        c.put("a", Size::Thumb, &pic(1));
        std::thread::sleep(Duration::from_millis(20));
        c.put("b", Size::Thumb, &pic(2));
        std::thread::sleep(Duration::from_millis(20));
        c.put("c", Size::Display, &pic(3));
        // "a" is used again: "b" is now the longest unused.
        std::thread::sleep(Duration::from_millis(20));
        let a = c.get("a", Size::Thumb).unwrap();
        assert_eq!(a.content_type, "image/webp");
        assert_eq!(a.bytes, vec![1; 3000]);
        std::thread::sleep(Duration::from_millis(20));
        c.put("d", Size::Thumb, &pic(4));
        assert!(c.get("b", Size::Thumb).is_none(), "the longest unused went");
        assert!(c.get("a", Size::Thumb).is_some());
        assert!(c.get("d", Size::Thumb).is_some());
        let (_, total) = c.counts();
        assert!(total <= 10_000, "{total}");
    }

    #[test]
    fn trimming_lets_only_the_caches_own_pictures_go() {
        let dir = tempfile::tempdir().unwrap();
        // Whatever else is in the folder (here, as if it were the data folder) is never counted or let go.
        let others = [
            "household.sqlite",
            "household.sqlite-wal",
            "node.toml",
            "mailbox.db",
            "status.json",
            "master.key",
            "0b5e2f4a1c2d4e5f8a9b0c1d2e3f4a5b",
            "a.thumb.new",
            ".b.thumb",
            "../a.thumb",
            "a b.thumb",
        ];
        for name in others {
            if !name.contains('/') {
                std::fs::write(dir.path().join(name), vec![9u8; 4000]).unwrap();
            }
        }
        let c = cache(dir.path(), 4096);
        assert_eq!(c.counts(), (0, 0), "nothing of the cache's yet");
        let pic = |n: u8| Picture {
            content_type: "image/webp".into(),
            bytes: vec![n; 3000],
        };
        c.put("a", Size::Thumb, &pic(1));
        std::thread::sleep(Duration::from_millis(20));
        c.put("b", Size::Display, &pic(2));
        // Over its limit: its own oldest picture goes, nothing else.
        assert!(c.get("a", Size::Thumb).is_none());
        assert!(c.get("b", Size::Display).is_some());
        for name in others.iter().filter(|n| !n.contains('/')) {
            assert!(dir.path().join(name).exists(), "{name} is left alone");
        }
        assert_eq!(c.counts().0, 1);
        for (name, is) in [
            ("0b5e2f4a-1c2d-4e5f-8a9b-0c1d2e3f4a5b.thumb", true),
            ("abc.display", true),
            ("abc.original", true),
            ("household.sqlite", false),
            ("node.toml", false),
            ("abc.thumb.new", false),
            (".abc.thumb", false),
            ("abc", false),
            ("abc.", false),
            (".thumb", false),
        ] {
            assert_eq!(is_cache_file(name), is, "{name}");
        }
    }

    #[test]
    fn searched_pictures_are_kept_to_the_newest_given_or_fetched() {
        let mut seen = Searched::new(3);
        for id in ["a", "b", "c"] {
            seen.keep(id);
        }
        // "a" fetched again: "b" is now the one given longest ago.
        seen.keep("a");
        seen.keep("d");
        assert!(!seen.has("b"));
        for id in ["a", "c", "d"] {
            assert!(seen.has(id), "{id}");
        }
        assert_eq!(seen.len(), 3);
        // The real bound: the newest five thousand.
        let mut many = Searched::new(MAX_SEARCHED);
        for n in 0..MAX_SEARCHED + 10 {
            many.keep(&format!("p{n}"));
        }
        assert_eq!(many.len(), MAX_SEARCHED);
        assert!(!many.has("p9") && many.has("p10"));
        assert_eq!(many.order.len(), MAX_SEARCHED);
    }

    fn immich_person(id: &str, name: &str) -> Person {
        person_of(&json!({"id": id, "name": name})).unwrap()
    }

    #[test]
    fn immichs_people_link_through_the_map_first_then_by_one_name() {
        let home = vec![
            (
                "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a".to_owned(),
                "Sam".to_owned(),
            ),
            (
                "5a1e0000000000000000000000000004".to_owned(),
                "Nora".to_owned(),
            ),
            (
                "5a1e0000000000000000000000000005".to_owned(),
                "Eli".to_owned(),
            ),
            (
                "5a1e0000000000000000000000000006".to_owned(),
                "Eli".to_owned(),
            ),
        ];
        let map: BTreeMap<String, String> = [(
            "dad".to_owned(),
            "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a".to_owned(),
        )]
        .into();
        let people = vec![
            immich_person("dad", "Dad"),
            immich_person("coach", "Sam"),
            immich_person("nora", "  NORA "),
            immich_person("eli", "Eli"),
            immich_person("rosa", "Grandma Rosa"),
        ];
        let (people, links) = link_people(&map, people, &home);
        type Linked<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Option<LinkedBy>);
        let linked: Vec<Linked> = people
            .iter()
            .map(|p| {
                (
                    p.id.as_str(),
                    p.entity_id.as_deref(),
                    p.entity_name.as_deref(),
                    p.linked_by,
                )
            })
            .collect();
        assert_eq!(
            linked,
            vec![
                // The map wins, and Home's name is shown.
                (
                    "dad",
                    Some("5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a"),
                    Some("Sam"),
                    Some(LinkedBy::Map)
                ),
                // Sam is linked by the map already: another "Sam" in Immich isn't Sam.
                ("coach", None, None, None),
                // Case and spacing aside.
                (
                    "nora",
                    Some("5a1e0000000000000000000000000004"),
                    Some("Nora"),
                    Some(LinkedBy::Name)
                ),
                // Two Elis in Home: neither.
                ("eli", None, None, None),
                ("rosa", None, None, None),
            ]
        );
        assert_eq!(
            links,
            [
                (
                    "dad".to_owned(),
                    "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a".to_owned()
                ),
                (
                    "nora".to_owned(),
                    "5a1e0000000000000000000000000004".to_owned()
                ),
            ]
            .into()
        );
        assert_eq!(
            people_in(&["nora".into(), "dad".into(), "rosa".into()], &links),
            vec![
                "5a1e0000000000000000000000000004".to_owned(),
                "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a".to_owned()
            ]
        );
        // A map naming someone Home doesn't have still links them, by id.
        let (people, _) = link_people(&map, vec![immich_person("dad", "Dad")], &[]);
        assert_eq!(people[0].entity_name, None);
        assert_eq!(people[0].linked_by, Some(LinkedBy::Map));
    }

    #[test]
    fn only_named_shown_people_are_kept_on_one_line() {
        assert!(person_of(&json!({"id": "p", "name": "Nora", "isHidden": true})).is_none());
        assert!(person_of(&json!({"id": "p", "name": "  "})).is_none());
        assert!(person_of(&json!({"id": "p"})).is_none());
        assert!(person_of(&json!({"id": "../p", "name": "Nora"})).is_none());
        let p =
            person_of(&json!({"id": "P-1", "name": "Grandma\n[api]\tRosa", "isFavorite": true}))
                .unwrap();
        assert_eq!(p.id, "p-1");
        assert_eq!(p.name, "Grandma [api] Rosa");
        assert!(p.is_favorite);
        let long = person_of(&json!({"id": "p", "name": "n".repeat(500)})).unwrap();
        assert_eq!(long.name.chars().count(), MAX_NAME_CHARS);
        assert!(in_timeline(&json!({"visibility": "timeline"})));
        assert!(in_timeline(&json!({})));
        for not in [
            json!({"visibility": "archive"}),
            json!({"visibility": "locked"}),
            json!({"isArchived": true}),
        ] {
            assert!(!in_timeline(&not), "{not}");
        }
    }

    #[test]
    fn a_search_reads_and_checks_strictly() {
        let params = |q: &str| crate::http::parse_query(q);
        let q = SearchQuery::from_params(&params(
            "people=a1,+B2+,,a1&year=2026&favorites=true&query=snow+day&album=X1&page=2&limit=900",
        ))
        .unwrap();
        assert_eq!(q.people, vec!["a1", "B2", "a1"]);
        assert_eq!(q.limit, MAX_HUB_PHOTO_SEARCH_LIMIT, "taken as the most");
        let c = q.check().unwrap();
        assert_eq!(c.people, vec!["a1", "b2"]);
        assert_eq!(c.year, Some(2026));
        assert!(c.favorites);
        assert_eq!(c.query.as_deref(), Some("snow day"));
        assert_eq!(c.album.as_deref(), Some("x1"));
        assert_eq!((c.page, c.limit), (2, 100));
        let c = SearchQuery::from_params(&params("year=&query=&limit=0"))
            .unwrap()
            .check()
            .unwrap();
        assert_eq!((c.year, c.query, c.page, c.limit), (None, None, 1, 1));
        assert_eq!(
            SearchQuery::from_params(&[]).unwrap(),
            SearchQuery::default()
        );
        for bad in [
            "year=26",
            "year=1899",
            "year=3000",
            "year=２０２６",
            "favorites=yes",
            "page=0",
            "page=-1",
            "limit=many",
            "people=a/b",
            "album=a.b",
        ] {
            let checked = SearchQuery::from_params(&params(bad)).and_then(|q| q.check());
            assert!(matches!(checked, Err(PhotoError::BadSearch(_))), "{bad}");
        }
        let eleven = (0..11)
            .map(|n| format!("p{n}"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(
            SearchQuery::from_params(&params(&format!("people={eleven}")))
                .unwrap()
                .check()
                .is_err()
        );
        let words = SearchQuery {
            query: Some("é".repeat(MAX_HUB_PHOTO_SEARCH_QUERY)),
            ..SearchQuery::default()
        };
        assert!(words.check().is_ok(), "characters, not bytes");
        let too_many = SearchQuery {
            query: Some("w".repeat(MAX_HUB_PHOTO_SEARCH_QUERY + 1)),
            ..SearchQuery::default()
        };
        assert!(too_many.check().is_err());
    }

    #[test]
    fn ids_and_sizes_read_strictly() {
        assert!(is_safe_id("0b5e2f4a-1c2d-4e5f-8a9b-0c1d2e3f4a5b"));
        for bad in ["", "../etc/passwd", "a/b", "a.b", "a b", &"x".repeat(65)] {
            assert!(!is_safe_id(bad), "{bad}");
        }
        assert_eq!(Size::parse("thumb"), Some(Size::Thumb));
        assert_eq!(Size::parse("display"), Some(Size::Display));
        assert_eq!(Size::parse("original"), Some(Size::Original));
        assert_eq!(Size::parse("huge"), None);
    }
}
