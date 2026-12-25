//! What the hub's API and connectors share: a read-only look at the household (a second connection to the
//! device's database, which is in WAL mode, so reading never waits for the loop), the household keys and member
//! list (for `hub_auth`), the household's today, and the way to hand the loop a write ([`HubContext::on_device`]).
//!
//! Reads go through [`HubContext::read`]; every write goes through the device on the loop's thread, and so through
//! the household's one door, `Store::save`, as any phone's do.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use homefellow_core::limits::NodeWrites;
use homefellow_core::{Device, Store, StoreOptions};
use homefellow_protocol::{DeviceId, FullDate, KeyRing, MemberList, Moment};

use crate::keystore::SharedKeyStore;
use crate::supervisor::{Control, HealthHandle, JobRefused};
use crate::{NodeError, NodeResult};

/// How long one read connection is kept before it's opened again (so a household joined, or forgotten and
/// joined again, is seen).
const READER_LIFE: Duration = Duration::from_secs(30);

/// The members' list setting the core keeps.
const MEMBERS_SETTING: &str = "sync.members";
/// The household setting the core keeps.
const HOUSEHOLD_SETTING: &str = "sync.household";

/// What the API and connectors share. Cheap to clone behind an `Arc`.
pub struct HubContext {
    store_path: PathBuf,
    options: StoreOptions,
    keys: SharedKeyStore,
    control: Arc<Control>,
    health: HealthHandle,
    reader: Mutex<Option<(Store, Instant)>>,
}

impl std::fmt::Debug for HubContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HubContext")
            .field("store_path", &self.store_path)
            .finish_non_exhaustive()
    }
}

impl HubContext {
    /// The context for the device whose database is at `store_path`, opened with `options` (whose clock is
    /// the hub's "now" everywhere), its shared keys, and the loop's control and health.
    pub fn new(
        store_path: PathBuf,
        options: StoreOptions,
        keys: SharedKeyStore,
        control: Arc<Control>,
        health: HealthHandle,
    ) -> Arc<HubContext> {
        Arc::new(HubContext {
            store_path,
            options,
            keys,
            control,
            health,
            reader: Mutex::new(None),
        })
    }

    /// Now, by the hub's clock.
    pub fn now(&self) -> Moment {
        (self.options.now)()
    }

    /// The health the console shows.
    pub fn health(&self) -> &HealthHandle {
        &self.health
    }

    /// The loop's control.
    pub fn control(&self) -> &Arc<Control> {
        &self.control
    }

    /// Reads the household with `f`, on a read connection of its own.
    pub fn read<R>(&self, f: impl FnOnce(&Store) -> NodeResult<R>) -> NodeResult<R> {
        let mut slot = self.reader.lock().unwrap_or_else(|p| p.into_inner());
        if slot
            .as_ref()
            .is_none_or(|(_, opened)| opened.elapsed() > READER_LIFE)
        {
            *slot = None;
            let store = Store::open(&self.store_path, self.options.clone())
                .map_err(|e| NodeError::Sync(e.into()))?;
            *slot = Some((store, Instant::now()));
        }
        let (store, _) = slot.as_ref().expect("opened above");
        let result = f(store);
        if result.is_err() {
            // Opened again next time, in case the database underneath changed.
            *slot = None;
        }
        result
    }

    /// Whether the hub is part of a household now.
    pub fn joined(&self) -> bool {
        self.health.snapshot().joined
    }

    /// The household's member list as the device last checked it.
    pub fn members(&self) -> NodeResult<Option<MemberList>> {
        self.read(|s| {
            let Some(json) = s.local_get(MEMBERS_SETTING).map_err(core)? else {
                return Ok(None);
            };
            serde_json::from_str(&json)
                .map(Some)
                .map_err(|e| NodeError::Config(format!("the member list doesn't read: {e}")))
        })
    }

    /// This device's id.
    pub fn device_id(&self) -> NodeResult<DeviceId> {
        self.read(|s| s.device_id().map_err(core))
    }

    /// The household's id, once joined.
    pub fn household_id(&self) -> NodeResult<Option<String>> {
        self.read(|s| s.local_get(HOUSEHOLD_SETTING).map_err(core))
    }

    /// What a grown-up has let this hub write (`device_settings.node_write_*`): `None` when the household doesn't
    /// know it as its home hub (a grown-up said it isn't one), which every connector takes as "write nothing":
    /// failing closed, never as leave to write as any other device that isn't a grown-up's.
    pub fn household_writes(&self) -> NodeResult<Option<NodeWrites>> {
        self.read(|s| s.active_node_writes().map_err(core))
    }

    /// The household keys the device holds.
    pub fn key_ring(&self) -> NodeResult<KeyRing> {
        Ok(self.keys.key_ring()?)
    }

    /// The household's zone (its name, and whether the zone database knows it; else UTC).
    pub fn zone(&self) -> NodeResult<(String, jiff::tz::TimeZone, bool)> {
        let name = self.read(|s| {
            Ok(s.household()
                .map_err(core)?
                .and_then(|h| h.time_zone)
                .filter(|z| !z.trim().is_empty()))
        })?;
        Ok(
            match name
                .as_deref()
                .and_then(|n| homefellow_core::repeats::zone(n).map(|z| (n.to_owned(), z)))
            {
                Some((n, z)) => (n, z, true),
                None => ("UTC".to_owned(), jiff::tz::TimeZone::UTC, false),
            },
        )
    }

    /// Today in the household's zone.
    pub fn today(&self) -> NodeResult<FullDate> {
        let (_, zone, _) = self.zone()?;
        Ok(day_in(&zone, self.now()))
    }

    /// Runs `f` with the device on the loop's thread (a write through the household's door), waiting up to
    /// `timeout`.
    pub fn on_device<R: Send + 'static>(
        &self,
        timeout: Duration,
        f: impl FnOnce(&mut Device) -> R + Send + 'static,
    ) -> Result<R, JobRefused> {
        self.control.on_device(timeout, f)
    }
}

/// The day a moment falls on in a zone.
pub fn day_in(zone: &jiff::tz::TimeZone, at: Moment) -> FullDate {
    let text = jiff::Timestamp::from_millisecond(at.as_millis())
        .map(|t| zone.to_datetime(t).date().to_string())
        .unwrap_or_else(|_| at.to_text()[..10].to_owned());
    FullDate::parse(&text).unwrap_or_else(|_| {
        FullDate::parse(&at.to_text()[..10]).expect("a moment's text starts with its day")
    })
}

fn core(e: homefellow_core::CoreError) -> NodeError {
    NodeError::Sync(e.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_falls_on_its_zones_day() {
        let at = Moment::parse("2026-11-28T03:30:00.000Z").unwrap();
        assert_eq!(day_in(&jiff::tz::TimeZone::UTC, at).to_text(), "2026-11-28");
        let chicago = homefellow_core::repeats::zone("America/Chicago").unwrap();
        assert_eq!(day_in(&chicago, at).to_text(), "2026-11-27");
    }
}
