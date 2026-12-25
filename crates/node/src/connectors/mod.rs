//! What the hub reaches out to: Immich for photos ([`immich`]), and calendar feeds — subscribed `.ics` files read
//! by [`ics`] and CalDAV calendars — fetched and written into the household by [`caldav`]. And what each says
//! about how it's going, for the console ([`ConnectorsHealth`]): never a secret, never a feed's address (a
//! private calendar's address is itself a secret).

pub mod caldav;
pub mod ics;
pub mod immich;

use serde::{Deserialize, Serialize};

/// The hub's API and connectors, as the console shows them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectorsHealth {
    /// The hub's API, when it runs.
    pub api: Option<ApiHealth>,
    /// What the hub may write: its own `[writes]`, and what a grown-up has let it.
    pub writes: WritesHealth,
    /// The Immich photo bridge, when it runs.
    pub immich: Option<ImmichHealth>,
    /// Each calendar feed.
    pub calendars: Vec<CalendarHealth>,
    /// The webhooks, when there are any.
    pub webhooks: Option<WebhooksHealth>,
    /// The tunnel for phones away from home, when it runs.
    #[serde(default)]
    pub tunnel: Option<crate::tunnel::TunnelHealth>,
    /// Ask on the hub, when it runs.
    #[serde(default)]
    pub ask: Option<crate::ask::AskHealth>,
}

/// The hub's API.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiHealth {
    /// Where it listens.
    pub bind: String,
    /// Each token's name and what it may do (never the token or its hash).
    pub tokens: Vec<TokenHealth>,
    /// Requests answered since starting.
    pub requests: u64,
    /// Requests refused (no token, a wrong one, not allowed, a bad signature) since starting.
    pub refused: u64,
}

/// One API token, as shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenHealth {
    /// Its name.
    pub name: String,
    /// What it may do.
    pub scopes: Vec<String>,
}

/// What the hub may write. A write needs both: the hub's own guardrail (`[writes]`, these first three), and, once
/// the household knows it as its home hub (`node`), a grown-up's say (`household`, synced from their phone).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WritesHealth {
    /// Calendar feeds' events (`[writes] calendars`).
    pub calendars: bool,
    /// Lists, through the REST API (`[writes] lists`).
    pub lists: bool,
    /// To-dos, through the REST API (`[writes] todos`).
    pub todos: bool,
    /// Whether the household knows this device as its home hub, so a grown-up's say counts too.
    #[serde(default)]
    pub node: bool,
    /// What a grown-up has let the hub write (`device_settings.node_write_*`), as last synced.
    #[serde(default)]
    pub household: HouseholdWrites,
}

/// What a grown-up has let the hub write, from their phone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseholdWrites {
    /// Adding to lists and ticking items.
    pub lists: bool,
    /// Calendar feeds' readings.
    pub calendars: bool,
    /// Adding to-dos and saying they're done.
    pub todos: bool,
    /// The home's details and notes.
    pub home: bool,
}

impl From<homefellow_core::limits::NodeWrites> for HouseholdWrites {
    fn from(w: homefellow_core::limits::NodeWrites) -> Self {
        HouseholdWrites {
            lists: w.lists,
            calendars: w.calendars,
            todos: w.todos,
            home: w.home,
        }
    }
}

impl WritesHealth {
    /// Takes the hub's own guardrail from `node.toml`, keeping what the household says.
    pub fn set_local(&mut self, w: crate::config::WritesConfig) {
        self.calendars = w.calendars;
        self.lists = w.lists;
        self.todos = w.todos;
    }
}

impl From<crate::config::WritesConfig> for WritesHealth {
    fn from(w: crate::config::WritesConfig) -> Self {
        let mut h = WritesHealth::default();
        h.set_local(w);
        h
    }
}

/// The Immich photo bridge.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImmichHealth {
    /// The albums shown, with how many pictures each has.
    pub albums: Vec<AlbumHealth>,
    /// Pictures across them.
    pub assets: u64,
    /// Pictures kept in the cache.
    pub cached_files: u64,
    /// Bytes kept in the cache.
    pub cached_bytes: u64,
    /// The most the cache keeps.
    pub cache_max_bytes: u64,
    /// When the albums were last read.
    pub last_refresh_at: Option<String>,
    /// When that last went well.
    pub last_ok_at: Option<String>,
    /// Why the last read didn't.
    pub last_error: Option<String>,
    /// Pictures sent to family screens and phones since starting.
    pub served: u64,
    /// Whether phones' photo search reaches the whole library (`[immich] allow_library_search`).
    #[serde(default)]
    pub library_search: bool,
    /// The people Immich knows by name (never the hidden or unnamed), and who each is in Home.
    #[serde(default)]
    pub people: Vec<ImmichPersonHealth>,
    /// The people in Home no Immich person is linked to yet, for filling in `[immich.person_map]`.
    #[serde(default)]
    pub unlinked_home_people: Vec<HomePersonHealth>,
    /// Why Immich's people couldn't be read last time (the albums are still shown).
    #[serde(default)]
    pub people_error: Option<String>,
    /// Photo searches answered since starting.
    #[serde(default)]
    pub searches: u64,
}

/// One person Immich knows by name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImmichPersonHealth {
    /// Immich's id.
    pub id: String,
    /// The name in Immich.
    pub name: String,
    /// The person in Home it's linked to, if any: their id and name.
    pub entity_id: Option<String>,
    /// Their name in Home.
    pub entity_name: Option<String>,
    /// How: `person_map` (named in `[immich.person_map]`) or `name` (the one person in Home of that name).
    pub linked_by: Option<String>,
}

/// A person in Home, by id and name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomePersonHealth {
    /// Their id in Home.
    pub id: String,
    /// Their name.
    pub name: String,
}

/// One album.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumHealth {
    /// Immich's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its pictures.
    pub assets: u64,
}

/// One calendar feed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarHealth {
    /// What the household sees it called.
    pub name: String,
    /// `ics` or `caldav`.
    pub kind: String,
    /// Whether its events are written into the household (`[writes] calendars`).
    pub writes: bool,
    /// Its events wait for a grown-up to let the hub write calendars (or to make it the home hub again).
    #[serde(default)]
    pub waiting_for_grown_up: bool,
    /// When it was last read.
    pub last_read_at: Option<String>,
    /// When that last went well.
    pub last_ok_at: Option<String>,
    /// Events in the last reading, inside the days read.
    pub events: u64,
    /// When what it holds last changed.
    pub last_changed_at: Option<String>,
    /// When the household was last written to from it.
    pub last_written_at: Option<String>,
    /// Entries it has made in the household since starting.
    pub entries: u64,
    /// Why the last read (or write) didn't go.
    pub last_error: Option<String>,
}

/// The webhooks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhooksHealth {
    /// Each webhook's name and what it's sent for (never its address's secret or its signing secret).
    pub hooks: Vec<WebhookHealth>,
    /// Deliveries that arrived since starting.
    pub delivered: u64,
    /// Deliveries that didn't, after every try, since starting.
    pub failed: u64,
    /// The latest deliveries, newest first.
    pub recent: Vec<DeliveryHealth>,
}

/// One webhook, as shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhookHealth {
    /// Its name.
    pub name: String,
    /// What it's sent for.
    pub events: Vec<String>,
}

/// One delivery.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryHealth {
    /// When it was last tried.
    pub at: String,
    /// The webhook.
    pub webhook: String,
    /// The event.
    pub event: String,
    /// The delivery's id (`X-Homefellow-Delivery`).
    pub delivery: String,
    /// The answer's status, if one came.
    pub status: Option<u16>,
    /// Tries made.
    pub attempts: u32,
    /// Whether it arrived.
    pub ok: bool,
    /// Why not.
    pub error: Option<String>,
}
