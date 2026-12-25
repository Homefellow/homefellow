//! The hub's four writes share a key namespace. Keep the normalized meaning
//! and effective completion day with the save, including successful no-ops.
//! No request body or bearer token is retained.
use homefellow_core::{edit_group, CoreError, SaveOptions, Store};
use homefellow_protocol::{FullDate, RowId, Value};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    internal, is_yes, refused, ApiState, ApiTokenConfig, Request, Response, WriteKind, MAX_KEY,
    WRITE_TIMEOUT,
};

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Intent<'a> {
    AddItems(&'a RowId, &'a [String]),
    TickItem(&'a RowId, &'a RowId, bool),
    AddTodo(&'a [(&'a str, Value)]),
    Complete(&'a RowId, Option<&'a RowId>, Option<FullDate>),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    request: String,
    day: Option<FullDate>,
}

pub(super) struct Delivery {
    key: Option<String>,
    binding: Binding,
    kind: WriteKind,
}

pub(super) struct Rejected(Response);

impl From<CoreError> for Rejected {
    fn from(error: CoreError) -> Self {
        Self(refused(&error))
    }
}

impl From<Response> for Rejected {
    fn from(response: Response) -> Self {
        Self(response)
    }
}

fn conflict() -> Rejected {
    Rejected(Response::error(
        409,
        "This key belongs to another request or its original request cannot be verified. \
         Check the household before making a new request.",
    ))
}

impl Delivery {
    pub fn prepare(
        state: &ApiState,
        req: &Request,
        token: &ApiTokenConfig,
        intent: Intent<'_>,
    ) -> Result<Self, Response> {
        let key = match req.header("idempotency-key").map(str::trim) {
            None | Some("") => None,
            Some(k) if k.len() > MAX_KEY => {
                return Err(Response::error(
                    400,
                    &format!("Idempotency-Key is at most {MAX_KEY} bytes"),
                ))
            }
            // Keep the old namespace so installed hubs can't repeat an old
            // change on upgrade. A legacy key without a binding fails closed.
            Some(k) => Some(format!("hub-api:{}:{k}", token.name)),
        };
        let kind = match intent {
            Intent::AddItems(..) | Intent::TickItem(..) => WriteKind::Lists,
            Intent::AddTodo(..) | Intent::Complete(..) => WriteKind::Todos,
        };
        let day = match intent {
            Intent::Complete(_, _, Some(day)) => Some(day),
            Intent::Complete(_, _, None) => Some(state.ctx.today().map_err(internal)?),
            _ => None,
        };
        // The digest distinguishes an omitted day from the caller asking
        // for a specific date, and a replacement token with the same name.
        let normalized = serde_json::to_vec(&(1, &token.hash, &intent)).map_err(internal)?;
        let request = hex::encode(Sha256::digest(normalized));
        Ok(Self {
            key,
            binding: Binding { request, day },
            kind,
        })
    }

    fn options(&mut self, store: &Store) -> Result<(SaveOptions, bool), Rejected> {
        if !store
            .active_node_writes()?
            .is_some_and(|w| match self.kind {
                WriteKind::Lists => w.lists,
                WriteKind::Todos => w.todos,
            })
        {
            return Err(Rejected(Response::error(
                403,
                "The household has not allowed this hub to make that change.",
            )));
        }
        let mut opts = SaveOptions::default();
        let mut known = false;
        if let Some(key) = self.key.take() {
            let name = format!(
                "hub.delivery.{}",
                hex::encode(Sha256::digest(key.as_bytes()))
            );
            if let Some(value) = store.local_get(&name)? {
                let previous: Binding = serde_json::from_str(&value).map_err(|_| conflict())?;
                if previous.request != self.binding.request
                    || previous.day.is_some() != self.binding.day.is_some()
                {
                    return Err(conflict());
                }
                self.binding = previous;
                known = true;
            }
            let value = serde_json::to_string(&self.binding).map_err(|_| conflict())?;
            opts = SaveOptions {
                token: Some(key),
                local: Some((name, value)),
            };
        }
        Ok((opts, known))
    }

    /// Run checks and the action under one writer. The second return value
    /// reports replay from the core's token, independently of the binding.
    pub fn run<T: Send + 'static>(
        mut self,
        state: &ApiState,
        save: impl FnOnce(&mut Store, &SaveOptions, Option<FullDate>) -> Result<(T, bool), Rejected>
            + Send
            + 'static,
    ) -> Result<T, Response> {
        state
            .ctx
            .on_device(WRITE_TIMEOUT, move |device| {
                edit_group(device.store_mut(), |store| {
                    let (opts, known) = self.options(store)?;
                    let (reply, repeated) = save(store, &opts, self.binding.day)?;
                    // Do not trust a missing half, even if the core could replay a
                    // row ID. Returning an error here also rolls back any new entry.
                    if repeated != known {
                        return Err(conflict());
                    }
                    Ok(reply)
                })
            })
            .map_err(|e| Response::error(503, &e.to_string()))?
            .map_err(|e| e.0)
    }
}

/// A list or item could have moved or become private since resolving the
/// path. Check the actual IDs again before even returning an earlier result.
pub(super) fn visible_list(
    store: &Store,
    list: &RowId,
    item: Option<&RowId>,
) -> Result<(), Rejected> {
    let hidden = || Rejected(Response::error(404, "The list or item is unavailable."));
    match store.row("list", list)? {
        Some(row) if !is_yes(row.get("private")) && !is_yes(row.get("gone")) => {}
        None if *list == homefellow_core::family_lists::groceries_id() && item.is_none() => {}
        _ => return Err(hidden()),
    }
    if let Some(item) = item {
        let row = store.row("list_item", item)?.ok_or_else(hidden)?;
        if is_yes(row.get("gone")) || row.get("list") != &Value::from(list) {
            return Err(hidden());
        }
    }
    Ok(())
}
