//! A single local checkpoint commits the position and its audience together.
//! A bare V1 position cannot prove who was subscribed. An older reader also
//! treats this record as a fresh subscription because it is no longer an integer.

use super::{Hook, CURSOR_SETTING};
use homefellow_core::{Result, Store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Cursor {
    pub position: i64,
    pub scope: String,
    subscriptions: BTreeSet<String>,
}

impl Cursor {
    pub fn at(position: i64, scope: String, hooks: &[Hook]) -> Self {
        Self {
            position,
            scope,
            subscriptions: hooks
                .iter()
                .flat_map(|h| h.events.values().cloned())
                .collect(),
        }
    }

    pub fn includes(&self, subscription: &str) -> bool {
        self.subscriptions.contains(subscription)
    }

    pub fn load(store: &Store) -> Result<Option<Self>> {
        Ok(store
            .local_get(CURSOR_SETTING)?
            .and_then(|text| Self::parse(&text)))
    }

    fn parse(text: &str) -> Option<Self> {
        serde_json::from_str::<Self>(text)
            .ok()
            .filter(|c| c.position >= 0)
    }

    pub fn save(&self, store: &mut Store) -> Result<()> {
        let value = serde_json::to_string(self).expect("a position and strings");
        store.local_set(CURSOR_SETTING, &value)
    }

    pub fn clear(store: &mut Store) -> Result<()> {
        store.local_remove(CURSOR_SETTING)
    }

    // A restart can end before the first completed sync. Retire discontinued
    // routes at startup so restoring the old config cannot revive their backlog.
    pub fn restrict(store: &mut Store, hooks: &[Hook]) -> Result<()> {
        let Some(text) = store.local_get(CURSOR_SETTING)? else {
            return Ok(());
        };
        let Some(mut prior) = Self::parse(&text) else {
            log_line!(
                "info",
                "webhooks: previous subscriptions unknown, starting after catch-up"
            );
            return Self::clear(store);
        };
        let before = prior.subscriptions.len();
        let configured: BTreeSet<_> = hooks.iter().flat_map(|h| h.events.values()).collect();
        prior.subscriptions.retain(|key| configured.contains(key));
        if prior.subscriptions.is_empty() {
            Self::clear(store)
        } else if prior.subscriptions.len() != before {
            prior.save(store)
        } else {
            Ok(())
        }
    }
}
