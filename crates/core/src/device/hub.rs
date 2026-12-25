//! Asking the household's always-on home hub (`homefellow-node`, "Home hub" in the apps) for what it serves: the
//! photos of the family's own Immich, for a family screen's frame or a holiday card, without a photo going
//! through the mailbox (its albums, and a search by who's in them, the year, favourites or words); and Ask, run on the hub against the household's own model while the phone sleeps, its
//! answer picked up later. One Rust contract for every app, so no app holds a copy of the crypto.
//!
//! Every request is signed with this device's own key, a request's body (an Ask question) is sealed under the
//! household's key, and every answer is sealed under it too, in the wire format the hub itself uses
//! (`homefellow_protocol::hub`): plain `http://` on the LAN stays private and the hub's own, and a device a
//! grown-up removes can neither ask nor open an answer once the household moves to a new key. A request is signed
//! by the mailbox's clock as this device knows it; one the hub finds stale is signed again once at the hub's own
//! time. An answer names the household key it's sealed under: one this device doesn't hold yet (the household
//! moved on and this device hasn't caught up) is `MissingKey`, and `sync` then fetches it.
//!
//! A hub's address is `http://…` or `https://…` (the LAN, Tailscale), or `iroh://…`: its tunnel, for a phone away
//! from home with no port forwarding or VPN. The device reaches a hub through a [`SharedHubLink`] the app gives it
//! (`set_hub_link`): `homefellow_mailbox_client::HubClient` takes either kind of address, as a
//! [`super::Connector`] reaches the mailbox. The same request, signed and sealed the same way, goes either way.
//! The hub's address and its device id are the app's to give: a grown-up types or scans the address, and the hub's
//! device id is on the member list (`device_settings.node` marks it).

use std::fmt;
use std::sync::Arc;

use homefellow_protocol::hub::{
    seal_hub_request_body, sign_hub_request, unseal_hub_response, HubAnswer, HubCall, HubLink,
    HubResponse, IrohHubAddress, SealError, SignedHubRequest, HEADER_HUB_TIME, HEADER_KEY,
    IROH_SCHEME, SEALED_CONTENT_TYPE,
};
use homefellow_protocol::{DeviceId, FullDate, KeyRing, Moment};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{Device, Status, SyncError, SyncResult};

/// How a device reaches a household's home hub.
pub type SharedHubLink = Arc<dyn HubLink>;

/// The longest a hub's refusal is kept to say why, in characters.
const MAX_REFUSAL_CHARS: usize = 300;
/// The most earlier turns of a chat sent with a question to the hub's Ask.
pub const MAX_HUB_ASK_HISTORY: usize = 6;
/// The longest earlier question or answer sent with a question, in characters.
pub const MAX_HUB_ASK_TURN_CHARS: usize = 2000;
/// The most people one photo search names (each in every photo found).
pub const MAX_HUB_PHOTO_SEARCH_PEOPLE: usize = 10;
/// The longest words a photo search takes, in characters.
pub const MAX_HUB_PHOTO_SEARCH_QUERY: usize = 120;
/// The most photos on one page of a search; a larger limit is taken as this.
pub const MAX_HUB_PHOTO_SEARCH_LIMIT: u32 = 100;
/// The photos on one page of a search when the limit isn't said.
pub const DEFAULT_HUB_PHOTO_SEARCH_LIMIT: u32 = 60;
/// The furthest page of a search asked for.
pub const MAX_HUB_PHOTO_SEARCH_PAGE: u32 = 100_000;
/// The longest id a photo search takes (an Immich id, or a person's in Home).
const MAX_HUB_PHOTO_ID: usize = 64;

/// A photo search's year: four digits, 1900 to 2999.
pub fn hub_photo_year(text: &str) -> Option<u16> {
    let year: u16 = (text.len() == 4 && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()?;
    (1900..=2999).contains(&year).then_some(year)
}

/// An id as a photo search takes it: letters, digits and dashes, at most 64.
fn is_photo_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_HUB_PHOTO_ID
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// One album the hub shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPhotoAlbum {
    /// Immich's id for it.
    pub id: String,
    /// Its name: "Summer at the lake".
    pub name: String,
    /// How many photos it holds (videos are left out).
    pub asset_count: u64,
    /// Where its feed is on the hub.
    pub feed_url: String,
}

/// One photo in a feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPhoto {
    /// Immich's id for it.
    pub asset_id: String,
    /// Where it's from, as a photo pick names it: `immich:<id>`.
    pub source_ref: String,
    /// When it was taken, as Immich has it.
    #[serde(default)]
    pub taken_at: Option<String>,
    /// Its width in pixels, when known.
    #[serde(default)]
    pub width: Option<u32>,
    /// Its height in pixels, when known.
    #[serde(default)]
    pub height: Option<u32>,
    /// The household's people in it, by their entity ids.
    #[serde(default)]
    pub entity_ids: Vec<String>,
    /// The albums it's in.
    #[serde(default)]
    pub album_ids: Vec<String>,
    /// Whether it's one of Immich's favourites (false from a hub that doesn't say).
    #[serde(default)]
    pub is_favorite: bool,
    /// Where its thumbnail is on the hub.
    pub thumb_url: String,
    /// Where its screen-size picture is.
    pub display_url: String,
    /// Where its original is, for printing.
    pub original_url: String,
}

/// An album's photos (or every album's, with no album named), newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPhotoFeed {
    /// The album, if one was named.
    #[serde(default)]
    pub album: Option<String>,
    /// Its photos.
    pub assets: Vec<HubPhoto>,
}

/// Someone the hub's Immich knows by name, for a photo search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPhotoPerson {
    /// Immich's id for them.
    pub id: String,
    /// Their name: Home's when they're someone in Home, else Immich's.
    pub name: String,
    /// The person in Home they are (by entity id), when the hub has linked them.
    #[serde(default)]
    pub entity_id: Option<String>,
    /// Whether they're one of Immich's favourites.
    #[serde(default)]
    pub is_favorite: bool,
}

/// The people a photo search can name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPhotoPeopleReply {
    /// Those linked to someone in Home first.
    pub people: Vec<HubPhotoPerson>,
    /// Whether the hub searches Immich's whole library (by words too), not just the albums it shows.
    #[serde(default)]
    pub library_search_enabled: bool,
}

/// A photo search: each part may be left out (or empty), and a search with none is every photo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPhotoSearchQuery {
    /// People who are all in each photo: Immich ids ([`HubPhotoPerson::id`]) or entity ids of people in Home; at
    /// most [`MAX_HUB_PHOTO_SEARCH_PEOPLE`].
    #[serde(default)]
    pub people: Vec<String>,
    /// The year each was taken: `2026` (1900 to 2999).
    #[serde(default)]
    pub year: Option<String>,
    /// Only Immich's favourites.
    #[serde(default)]
    pub favorites: bool,
    /// Words, at most [`MAX_HUB_PHOTO_SEARCH_QUERY`] characters: `snow`, `beach`.
    #[serde(default)]
    pub query: Option<String>,
    /// One album.
    #[serde(default)]
    pub album_id: Option<String>,
    /// The page, from 1 (the first when left out).
    #[serde(default)]
    pub page: Option<u32>,
    /// Photos on a page: 1 to [`MAX_HUB_PHOTO_SEARCH_LIMIT`] (a number outside that is taken as the nearest),
    /// [`DEFAULT_HUB_PHOTO_SEARCH_LIMIT`] when left out.
    #[serde(default)]
    pub limit: Option<u32>,
}

impl HubPhotoSearchQuery {
    /// The search's path and query on the hub, checked: `/api/v1/photos/search?people=…&year=…`.
    fn target(&self) -> SyncResult<String> {
        let bad = || problem(HubProblem::BadSearch);
        let mut people: Vec<&str> = Vec::new();
        for p in self
            .people
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
        {
            if !is_photo_id(p) {
                return Err(problem(HubProblem::BadId));
            }
            if !people.contains(&p) {
                people.push(p);
            }
        }
        if people.len() > MAX_HUB_PHOTO_SEARCH_PEOPLE {
            return Err(bad());
        }
        let given = |t: &Option<String>| {
            t.as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
        };
        let mut parts: Vec<String> = Vec::new();
        if !people.is_empty() {
            parts.push(format!("people={}", people.join(",")));
        }
        if let Some(year) = given(&self.year) {
            let year = hub_photo_year(&year).ok_or_else(bad)?;
            parts.push(format!("year={year}"));
        }
        if self.favorites {
            parts.push("favorites=true".to_owned());
        }
        if let Some(words) = given(&self.query) {
            if words.chars().count() > MAX_HUB_PHOTO_SEARCH_QUERY {
                return Err(bad());
            }
            parts.push(format!("query={}", encode(&words)?));
        }
        if let Some(album) = given(&self.album_id) {
            if !is_photo_id(&album) {
                return Err(problem(HubProblem::BadId));
            }
            parts.push(format!("album={album}"));
        }
        match self.page {
            None => {}
            Some(p) if (1..=MAX_HUB_PHOTO_SEARCH_PAGE).contains(&p) => {
                parts.push(format!("page={p}"))
            }
            Some(_) => return Err(bad()),
        }
        if let Some(limit) = self.limit {
            parts.push(format!(
                "limit={}",
                limit.clamp(1, MAX_HUB_PHOTO_SEARCH_LIMIT)
            ));
        }
        Ok(if parts.is_empty() {
            "/api/v1/photos/search".to_owned()
        } else {
            format!("/api/v1/photos/search?{}", parts.join("&"))
        })
    }
}

/// One page of a photo search's photos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPhotoSearchReply {
    /// The photos: newest first, or, searched by words through the whole library, the best match first.
    pub assets: Vec<HubPhoto>,
    /// Which page.
    pub page: u32,
    /// Whether there's a page after it.
    #[serde(default)]
    pub has_more: bool,
    /// Whether the hub searched Immich's whole library, not just the albums it shows.
    #[serde(default)]
    pub library_search_enabled: bool,
}

/// A photo's size, as asked of the hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HubPhotoSize {
    /// Small, for a grid.
    Thumb,
    /// Screen-size, for a family screen's frame.
    Display,
    /// The original, for printing (a holiday card).
    Original,
}

impl HubPhotoSize {
    /// From its word: `thumb`, `display` or `original`.
    pub fn parse(word: &str) -> Option<HubPhotoSize> {
        match word {
            "thumb" => Some(HubPhotoSize::Thumb),
            "display" => Some(HubPhotoSize::Display),
            "original" => Some(HubPhotoSize::Original),
            _ => None,
        }
    }

    /// Its word, as the hub's API takes it.
    pub fn word(self) -> &'static str {
        match self {
            HubPhotoSize::Thumb => "thumb",
            HubPhotoSize::Display => "display",
            HubPhotoSize::Original => "original",
        }
    }
}

/// A photo's bytes, opened.
pub struct HubPhotoAsset {
    /// Its type: `image/webp`, `image/jpeg`, …
    pub content_type: String,
    /// Its bytes.
    pub bytes: Zeroizing<Vec<u8>>,
}

impl fmt::Debug for HubPhotoAsset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HubPhotoAsset")
            .field("content_type", &self.content_type)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

/// Where a question left with the hub's Ask has got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HubAskStatus {
    /// Still being answered (or waiting its turn).
    Running,
    /// Answered.
    Done,
    /// It couldn't be answered: `error` says why.
    Failed,
}

/// A question left with the hub's Ask, as the hub has it: bound to the device that asked, kept for a while after
/// it's answered, then let go.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubAskJob {
    /// The hub's id for it.
    pub job_id: String,
    /// Where it has got to.
    pub status: HubAskStatus,
    /// The model's answer, word for word, once it's done.
    #[serde(default)]
    pub answer: Option<String>,
    /// The lookups it ran, by name, in the order first run: `address_book`, `whats_on`, …
    #[serde(default)]
    pub tools_used: Vec<String>,
    /// Why it failed, in a code from Ask's own (`ask_unreachable`, `ask_model_failed`, `ask_too_slow`, `ask_core`).
    #[serde(default)]
    pub error_code: Option<String>,
    /// And in words.
    #[serde(default)]
    pub error: Option<String>,
    /// When the hub took it, by the hub's clock.
    #[serde(default)]
    pub created_at: Option<String>,
    /// When it was answered or failed.
    #[serde(default)]
    pub finished_at: Option<String>,
}

// A start must hand the device an ID it can actually poll. A poll must
// return that question's answer, including after a restart or a late reply.
fn valid_job_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id == id.trim()
}

impl HubAskJob {
    fn checked(self, expected: Option<&str>) -> SyncResult<Self> {
        if !valid_job_id(&self.job_id) || expected.is_some_and(|id| id != self.job_id) {
            return Err(problem(HubProblem::BadAnswer(
                "the question ID is invalid or belongs to another question".into(),
            )));
        }
        Ok(self)
    }
}

/// Why a hub couldn't be asked, or its answer didn't check out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HubProblem {
    /// This device was given no way to reach a hub (`set_hub_link`).
    NoLink,
    /// The hub's address isn't an `http://`, `https://` or `iroh://` address.
    BadAddress,
    /// An album, photo or question's id that's blank or too long.
    BadId,
    /// A question for the hub's Ask that's blank or too long.
    BadQuestion,
    /// A photo search naming too many people, a year that isn't one, words that are too long, or page 0.
    BadSearch,
    /// The hub didn't answer.
    NoAnswer(String),
    /// The hub refused, with its status and its own short words for why (it never says more).
    Refused {
        /// The HTTP status: 403 for a device that isn't (or is no longer) the household's, 404 for a photo it
        /// doesn't show or photos turned off, 503 for a hub not yet in a household.
        status: u16,
        /// The hub's words.
        message: String,
    },
    /// The hub kept saying the request's time was off, even signed at its own time.
    Stale,
    /// The answer wasn't sealed, didn't open, or didn't read as what was asked for.
    BadAnswer(String),
}

impl fmt::Display for HubProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HubProblem::NoLink => f.write_str("this device can't reach a home hub"),
            HubProblem::BadAddress => {
                f.write_str("not a home hub's address (http://…, https://… or iroh://…)")
            }
            HubProblem::BadId => f.write_str("an id that's blank or too long"),
            HubProblem::BadQuestion => f.write_str(
                "a question that's blank or too long, or earlier turns that are too many or too long",
            ),
            HubProblem::BadSearch => f.write_str(
                "a photo search naming more than 10 people, a year that isn't 1900 to 2999, words longer than 120 \
                 characters, or a page that isn't from 1",
            ),
            HubProblem::NoAnswer(why) => write!(f, "the home hub didn't answer: {why}"),
            HubProblem::Refused { status, message } => {
                write!(f, "the home hub refused ({status}): {message}")
            }
            HubProblem::Stale => f.write_str(
                "the home hub kept saying this device's clock is off, even signed at its time",
            ),
            HubProblem::BadAnswer(why) => {
                write!(f, "the home hub's answer didn't check out: {why}")
            }
        }
    }
}

fn problem(p: HubProblem) -> SyncError {
    SyncError::Hub(p)
}

/// The hub's address, checked: `http://` or `https://` (visible ASCII, no query, no trailing `/`), or a tunnel
/// address `iroh://…`, written back the one way it's written.
fn base_url(hub_url: &str) -> SyncResult<String> {
    let url = hub_url.trim();
    if url.starts_with(IROH_SCHEME) {
        return IrohHubAddress::parse(url)
            .map(|a| a.to_text())
            .ok_or(problem(HubProblem::BadAddress));
    }
    let url = url.trim_end_matches('/');
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"));
    match rest {
        Some(host)
            if !host.is_empty()
                && url.len() <= 2048
                && url.bytes().all(|b| b.is_ascii_graphic())
                && !url.contains(['?', '#']) =>
        {
            Ok(url.to_owned())
        }
        _ => Err(problem(HubProblem::BadAddress)),
    }
}

/// An id as one part of a path or query: unreserved characters as they are, every other byte `%XX`.
fn encode(id: &str) -> SyncResult<String> {
    if id.trim().is_empty() || id.len() > 512 {
        return Err(problem(HubProblem::BadId));
    }
    let mut out = String::with_capacity(id.len());
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    Ok(out)
}

/// The hub's refusal, said briefly.
fn refused(answer: &HubAnswer) -> SyncError {
    #[derive(Deserialize)]
    struct Said {
        error: String,
    }
    let message = serde_json::from_slice::<Said>(&answer.body)
        .map(|s| s.error)
        .unwrap_or_else(|_| String::from_utf8_lossy(&answer.body).into_owned());
    problem(HubProblem::Refused {
        status: answer.status,
        message: message.chars().take(MAX_REFUSAL_CHARS).collect(),
    })
}

/// Opens a sealed answer: under the key it names, or, when it names none, under each key this device holds,
/// newest first.
fn open(keys: &KeyRing, signed: &SignedHubRequest, answer: &HubAnswer) -> SyncResult<HubResponse> {
    let kind = answer
        .header("content-type")
        .and_then(|c| c.split(';').next())
        .map(str::trim);
    if kind != Some(SEALED_CONTENT_TYPE) {
        return Err(problem(HubProblem::BadAnswer(
            "it isn't sealed under the household's key".into(),
        )));
    }
    let cannot_open = || problem(HubProblem::BadAnswer(SealError::CannotOpen.to_string()));
    match answer.header(HEADER_KEY) {
        Some(n) => {
            let n: u32 = n.trim().parse().map_err(|_| cannot_open())?;
            unseal_hub_response(keys, signed, n, &answer.body).map_err(|e| match e {
                SealError::UnknownKey(n) => SyncError::MissingKey(n),
                _ => cannot_open(),
            })
        }
        None => {
            let mut numbers: Vec<u32> = keys.iter().map(|k| k.number()).collect();
            numbers.reverse();
            numbers
                .into_iter()
                .find_map(|n| unseal_hub_response(keys, signed, n, &answer.body).ok())
                .ok_or_else(cannot_open)
        }
    }
}

impl Device {
    /// Gives the device its way to reach a household's home hub (an HTTP client, in the app).
    pub fn set_hub_link(&mut self, link: SharedHubLink) {
        self.hub_link = Some(link);
    }

    /// The albums the household's home hub at `hub_url` (device `hub_device_id`) shows.
    pub fn hub_photo_albums(
        &self,
        hub_url: &str,
        hub_device_id: &DeviceId,
    ) -> SyncResult<Vec<HubPhotoAlbum>> {
        #[derive(Deserialize)]
        struct Albums {
            albums: Vec<HubPhotoAlbum>,
        }
        let albums: Albums = self.hub_json(hub_url, hub_device_id, "/api/v1/photos/albums")?;
        Ok(albums.albums)
    }

    /// An album's photos on the home hub, newest first; every album's when `album_id` is empty.
    pub fn hub_photo_feed(
        &self,
        hub_url: &str,
        hub_device_id: &DeviceId,
        album_id: &str,
    ) -> SyncResult<HubPhotoFeed> {
        let target = if album_id.is_empty() {
            "/api/v1/photos/feed".to_owned()
        } else {
            format!("/api/v1/photos/feed?album={}", encode(album_id)?)
        };
        self.hub_json(hub_url, hub_device_id, &target)
    }

    /// The people the home hub's Immich knows by name, for a photo search ([`Device::hub_photo_search`]); refused
    /// (`403`) on a family screen.
    pub fn hub_photo_people(
        &self,
        hub_url: &str,
        hub_device_id: &DeviceId,
    ) -> SyncResult<HubPhotoPeopleReply> {
        self.hub_json(hub_url, hub_device_id, "/api/v1/photos/people")
    }

    /// One page of the home hub's photos `query` asks for: through the albums it shows, or Immich's whole library
    /// when the hub allows it (`library_search_enabled`); refused (`403`) on a family screen. A photo found can be
    /// fetched with [`Device::hub_photo_asset`].
    pub fn hub_photo_search(
        &self,
        hub_url: &str,
        hub_device_id: &DeviceId,
        query: &HubPhotoSearchQuery,
    ) -> SyncResult<HubPhotoSearchReply> {
        let target = query.target()?;
        self.hub_json(hub_url, hub_device_id, &target)
    }

    /// A photo from the home hub at a size: its thumbnail, its screen-size picture, or its original.
    pub fn hub_photo_asset(
        &self,
        hub_url: &str,
        hub_device_id: &DeviceId,
        asset_id: &str,
        size: HubPhotoSize,
    ) -> SyncResult<HubPhotoAsset> {
        let target = format!(
            "/api/v1/photos/asset/{}?size={}",
            encode(asset_id)?,
            size.word()
        );
        let opened = self.hub_get(hub_url, hub_device_id, &target)?;
        Ok(HubPhotoAsset {
            content_type: opened.content_type,
            bytes: opened.body,
        })
    }

    /// Leaves a question with the hub's Ask: it runs on the hub against the household's own model while this device
    /// sleeps, using the same lookups as Ask here, and its answer is picked up with [`Device::hub_ask_poll`]. `today`
    /// is this device's today (the hub's own when left out); `history` the chat's earlier (question, answer) turns,
    /// oldest first (only the newest [`MAX_HUB_ASK_HISTORY`] are sent). The question and its turns are sealed under
    /// the household's key on the way.
    pub fn hub_ask_start(
        &self,
        hub_url: &str,
        hub_device_id: &DeviceId,
        question: &str,
        today: Option<FullDate>,
        history: &[(String, String)],
    ) -> SyncResult<HubAskJob> {
        let question = question.trim();
        if question.is_empty() || question.chars().count() > crate::ask::MAX_QUESTION {
            return Err(problem(HubProblem::BadQuestion));
        }
        let start = history.len().saturating_sub(MAX_HUB_ASK_HISTORY);
        let mut turns = Vec::new();
        for (q, a) in &history[start..] {
            if q.chars().count() > MAX_HUB_ASK_TURN_CHARS
                || a.chars().count() > MAX_HUB_ASK_TURN_CHARS
            {
                return Err(problem(HubProblem::BadQuestion));
            }
            turns.push(serde_json::json!({ "question": q, "answer": a }));
        }
        let body = serde_json::json!({
            "question": question,
            "today": today.map(|d| d.to_text()),
            "history": turns,
        });
        let body = serde_json::to_vec(&body).map_err(|_| problem(HubProblem::BadQuestion))?;
        let opened = self.hub_send(
            hub_url,
            hub_device_id,
            "POST",
            "/api/v1/ask/jobs",
            Some(("application/json", &body)),
        )?;
        read_json::<HubAskJob>(&opened)?.checked(None)
    }

    /// Where a question left with the hub's Ask has got to, and its answer once it's done. Only the device that asked
    /// may ask after it: any other is told there's no such question.
    pub fn hub_ask_poll(
        &self,
        hub_url: &str,
        hub_device_id: &DeviceId,
        job_id: &str,
    ) -> SyncResult<HubAskJob> {
        let job_id = job_id.trim();
        if !valid_job_id(job_id) {
            return Err(problem(HubProblem::BadId));
        }
        let target = format!("/api/v1/ask/jobs/{}", encode(job_id)?);
        let opened = self.hub_send(hub_url, hub_device_id, "GET", &target, None)?;
        read_json::<HubAskJob>(&opened)?.checked(Some(job_id))
    }

    /// A JSON answer from the hub, read as `T`.
    fn hub_json<T: serde::de::DeserializeOwned>(
        &self,
        hub_url: &str,
        hub: &DeviceId,
        target: &str,
    ) -> SyncResult<T> {
        let opened = self.hub_get(hub_url, hub, target)?;
        read_json(&opened)
    }

    /// One signed `GET` to the hub and its answer, opened.
    fn hub_get(&self, hub_url: &str, hub: &DeviceId, target: &str) -> SyncResult<HubResponse> {
        self.hub_send(hub_url, hub, "GET", target, None)
    }

    /// One signed request to the hub, its body (of a content type) sealed under the household's newest key, and its
    /// answer, opened. A request the hub finds stale is signed again, once, at the hub's own time.
    fn hub_send(
        &self,
        hub_url: &str,
        hub: &DeviceId,
        method: &str,
        target: &str,
        body: Option<(&str, &[u8])>,
    ) -> SyncResult<HubResponse> {
        let link = self.hub_link.clone().ok_or(problem(HubProblem::NoLink))?;
        let base = base_url(hub_url)?;
        match self.status()? {
            Status::Member { .. } => {}
            Status::NotSetUp => return Err(SyncError::NotSetUp),
            Status::NeedsInvite => return Err(SyncError::NeedsInvite),
            Status::Removed { .. } => return Err(SyncError::Removed),
        }
        let id = self.identity()?;
        let keys = self.ring()?;
        let sealed = match body {
            Some((content_type, bytes)) => {
                seal_hub_request_body(&keys, hub, &id.device, method, target, content_type, bytes)
                    .map_err(|_| SyncError::NotSetUp)?
            }
            None => Vec::new(),
        };
        let mut at = self.mailbox_now()?;
        for second in [false, true] {
            let signed =
                sign_hub_request(id.device, &id.signing, *hub, method, target, &sealed, at);
            let mut headers = signed.headers().to_vec();
            if body.is_some() {
                headers.push(("Content-Type", SEALED_CONTENT_TYPE.to_owned()));
            }
            let answer = link
                .send(&HubCall {
                    hub_url: &base,
                    method,
                    target,
                    headers: &headers,
                    body: &sealed,
                })
                .map_err(|e| problem(HubProblem::NoAnswer(e.0)))?;
            if (200..300).contains(&answer.status) {
                return open(&keys, &signed, &answer);
            }
            let hub_time = answer
                .header(HEADER_HUB_TIME)
                .and_then(|t| Moment::parse(t.trim()).ok());
            match (answer.status, hub_time) {
                (401, Some(_)) if second => return Err(problem(HubProblem::Stale)),
                (401, Some(t)) => at = t,
                _ => return Err(refused(&answer)),
            }
        }
        Err(problem(HubProblem::Stale))
    }
}

/// An opened answer, read as JSON of `T`.
fn read_json<T: serde::de::DeserializeOwned>(opened: &HubResponse) -> SyncResult<T> {
    if !opened.content_type.starts_with("application/json") {
        return Err(problem(HubProblem::BadAnswer(format!(
            "{} where JSON was expected",
            opened.content_type
        ))));
    }
    serde_json::from_slice(&opened.body)
        .map_err(|e| problem(HubProblem::BadAnswer(format!("it doesn't read: {e}"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hubs_tunnel_address_is_read_and_written_back_one_way() {
        let key = homefellow_protocol::DeviceSigningKey::generate()
            .verifying_key()
            .to_bytes();
        let id = hex::encode(key);
        assert_eq!(
            base_url(&format!(" iroh://{}/ ", id.to_uppercase())).unwrap(),
            format!("iroh://{id}")
        );
        assert_eq!(
            base_url(&format!("iroh://{id}?relay=none&addr=127.0.0.1:7423")).unwrap(),
            format!("iroh://{id}?relay=none&addr=127.0.0.1:7423")
        );
        for bad in [
            "iroh://".to_owned(),
            "iroh://hub".to_owned(),
            format!("iroh://{id}?relay=ftp://x"),
        ] {
            assert!(
                matches!(base_url(&bad), Err(SyncError::Hub(HubProblem::BadAddress))),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_hubs_address_is_http_or_https_and_ids_are_encoded() {
        assert_eq!(
            base_url(" http://192.0.2.20:7421/ ").unwrap(),
            "http://192.0.2.20:7421"
        );
        assert_eq!(
            base_url("https://hub.example").unwrap(),
            "https://hub.example"
        );
        for bad in [
            "",
            "hub.local",
            "ftp://hub",
            "http://",
            "http://a b",
            "http://hub/?x",
        ] {
            assert!(
                matches!(base_url(bad), Err(SyncError::Hub(HubProblem::BadAddress))),
                "{bad}"
            );
        }
        assert_eq!(encode("5b1f-0a3e").unwrap(), "5b1f-0a3e");
        assert_eq!(encode("../etc/passwd").unwrap(), "..%2Fetc%2Fpasswd");
        assert_eq!(encode("a b&c=d").unwrap(), "a%20b%26c%3Dd");
        assert!(matches!(
            encode("  "),
            Err(SyncError::Hub(HubProblem::BadId))
        ));
        assert_eq!(HubPhotoSize::parse("display"), Some(HubPhotoSize::Display));
        assert_eq!(HubPhotoSize::parse("huge"), None);
        assert_eq!(HubPhotoSize::Original.word(), "original");
    }

    #[test]
    fn a_photo_search_is_checked_and_written_one_way() {
        let target = |q: HubPhotoSearchQuery| q.target();
        assert_eq!(
            target(HubPhotoSearchQuery::default()).unwrap(),
            "/api/v1/photos/search"
        );
        let all = HubPhotoSearchQuery {
            people: vec![
                " 9a8b7c6d-0000-4000-8000-00000000000a ".into(),
                "5a1e0000000000000000000000000004".into(),
                String::new(),
                "9a8b7c6d-0000-4000-8000-00000000000a".into(),
            ],
            year: Some(" 2026 ".into()),
            favorites: true,
            query: Some("snow & sledges".into()),
            album_id: Some("5b1f0a3e-2c4d-4e6f-8a1b-3c5d7e9f1a2b".into()),
            page: Some(2),
            limit: Some(500),
        };
        assert_eq!(
            target(all.clone()).unwrap(),
            "/api/v1/photos/search?people=9a8b7c6d-0000-4000-8000-00000000000a,5a1e0000000000000000000000000004\
             &year=2026&favorites=true&query=snow%20%26%20sledges&album=5b1f0a3e-2c4d-4e6f-8a1b-3c5d7e9f1a2b\
             &page=2&limit=100"
        );
        // Empty parts are left out.
        let empty = HubPhotoSearchQuery {
            year: Some(" ".into()),
            query: Some(String::new()),
            album_id: Some(String::new()),
            limit: Some(0),
            ..Default::default()
        };
        assert_eq!(target(empty).unwrap(), "/api/v1/photos/search?limit=1");
        let bad_search = |q: HubPhotoSearchQuery| {
            matches!(target(q), Err(SyncError::Hub(HubProblem::BadSearch)))
        };
        for year in ["26", "1899", "3000", "20x6", "+202"] {
            assert!(
                bad_search(HubPhotoSearchQuery {
                    year: Some(year.into()),
                    ..Default::default()
                }),
                "{year}"
            );
        }
        assert!(bad_search(HubPhotoSearchQuery {
            people: (0..11).map(|n| format!("p{n}")).collect(),
            ..Default::default()
        }));
        assert!(bad_search(HubPhotoSearchQuery {
            query: Some("w".repeat(121)),
            ..Default::default()
        }));
        assert!(bad_search(HubPhotoSearchQuery {
            page: Some(0),
            ..Default::default()
        }));
        for bad in ["a,b", "../x", "a b", &"x".repeat(65)] {
            assert!(matches!(
                target(HubPhotoSearchQuery {
                    people: vec![bad.into()],
                    ..Default::default()
                }),
                Err(SyncError::Hub(HubProblem::BadId))
            ));
            assert!(matches!(
                target(HubPhotoSearchQuery {
                    album_id: Some(bad.into()),
                    ..Default::default()
                }),
                Err(SyncError::Hub(HubProblem::BadId))
            ));
        }
        assert_eq!(hub_photo_year("1900"), Some(1900));
        assert_eq!(hub_photo_year("2999"), Some(2999));
        // A photo from a hub from before favourites reads as not one.
        let photo: HubPhoto = serde_json::from_str(
            r#"{"asset_id":"p1","source_ref":"immich:p1","thumb_url":"t","display_url":"d","original_url":"o"}"#,
        )
        .unwrap();
        assert!(!photo.is_favorite);
    }

    #[test]
    fn a_hub_job_can_be_resumed_only_for_its_own_question() {
        let job = |id: &str| {
            serde_json::from_value::<HubAskJob>(serde_json::json!({
                "job_id": id, "status": "done", "answer": "  Back porch.\n",
            }))
            .unwrap()
        };
        for bad in [
            "",
            " ",
            " earlier",
            "later ",
            &"x".repeat(65),
            &"🍎".repeat(17),
        ] {
            assert!(matches!(
                job(bad).checked(None),
                Err(SyncError::Hub(HubProblem::BadAnswer(_)))
            ));
        }
        assert!(matches!(
            job("earlier").checked(Some("later")),
            Err(SyncError::Hub(HubProblem::BadAnswer(_)))
        ));
        let id = "x".repeat(64);
        let started = job(&id).checked(None).unwrap();
        let done = job(&id).checked(Some(&started.job_id)).unwrap();
        assert_eq!(done.answer.as_deref(), Some("  Back porch.\n"));
    }

    #[test]
    fn a_refusal_says_the_hubs_own_words_briefly() {
        let answer = HubAnswer {
            status: 403,
            headers: Vec::new(),
            body: br#"{"error":"this device isn't one of the household's"}"#.to_vec(),
        };
        match refused(&answer) {
            SyncError::Hub(HubProblem::Refused { status, message }) => {
                assert_eq!(status, 403);
                assert_eq!(message, "this device isn't one of the household's");
            }
            other => panic!("{other:?}"),
        }
        let long = HubAnswer {
            status: 502,
            headers: Vec::new(),
            body: vec![b'x'; 5000],
        };
        match refused(&long) {
            SyncError::Hub(HubProblem::Refused { message, .. }) => {
                assert_eq!(message.chars().count(), MAX_REFUSAL_CHARS)
            }
            other => panic!("{other:?}"),
        }
    }
}
