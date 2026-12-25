//! What the objects share: a transaction over a Durable Object's SQLite, reading rows, the clock and alarms.
//! Everything takes the object's raw storage, so work deferred past a reply can hold it.

use js_sys::{Function, Promise, Reflect};
use serde::de::DeserializeOwned;
use wasm_bindgen::closure::ScopedClosure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use worker::{SqlStorage, SqlStorageValue, State};

/// Something in storage went wrong. Never carries what was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreError;

/// The object's storage, as JavaScript holds it.
pub fn raw_storage(state: &State) -> JsValue {
    Reflect::get(state.as_raw(), &JsValue::from_str("storage")).unwrap_or(JsValue::UNDEFINED)
}

fn method(storage: &JsValue, name: &str) -> Result<Function, StoreError> {
    Reflect::get(storage, &JsValue::from_str(name))
        .ok()
        .and_then(|f| f.dyn_into().ok())
        .ok_or(StoreError)
}

/// Runs `f` inside the Durable Object's `transactionSync`: if `f` fails, or the commit does, nothing it wrote is
/// kept. Nothing else runs in the object meanwhile. The same shape as the mailbox's (cloudflare/src/store.rs).
pub fn transact<T>(
    storage: &JsValue,
    f: &mut dyn FnMut() -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let run = method(storage, "transactionSync")?;
    let mut out: Option<Result<T, StoreError>> = None;
    let mut body = || -> Result<JsValue, JsValue> {
        let r = f();
        let refused = r.is_err();
        out = Some(r);
        // Throwing is how transactionSync is told to roll back.
        if refused {
            Err(JsValue::from_str("rolled back"))
        } else {
            Ok(JsValue::UNDEFINED)
        }
    };
    let closure = ScopedClosure::<dyn FnMut() -> Result<JsValue, JsValue>>::borrow_mut(&mut body);
    let called = run.call1(storage, closure.as_ref());
    drop(closure);
    match (out, called) {
        (Some(Ok(t)), Ok(_)) => Ok(t),
        (Some(Err(e)), _) => Err(e),
        _ => Err(StoreError),
    }
}

/// Runs a statement that writes.
pub fn exec(
    sql: &SqlStorage,
    query: &str,
    bindings: Vec<SqlStorageValue>,
) -> Result<(), StoreError> {
    note("write");
    sql.exec(query, bindings)
        .map(|_| ())
        .map_err(|_| StoreError)
}

/// Current schema version for wake Durable Objects (`Shard`, `Tally`, `Limit`).
pub const SCHEMA_VERSION: i64 = 1;

/// Makes tables if they aren't there, checks expand-and-contract `min_code_schema` guard,
/// and records `meta(name='schema') = SCHEMA_VERSION` once. Not counted as per-request work.
pub fn schema(sql: &SqlStorage, schema: &str) -> Result<(), StoreError> {
    sql.exec(
        "CREATE TABLE IF NOT EXISTS meta (name TEXT PRIMARY KEY, value INTEGER NOT NULL)",
        None,
    )
    .map_err(|_| StoreError)?;
    #[derive(serde::Deserialize)]
    struct Row {
        name: String,
        value: i64,
    }
    let meta_rows: Vec<Row> = sql
        .exec(
            "SELECT name, value FROM meta WHERE name IN ('schema', 'min_code_schema')",
            None,
        )
        .and_then(|c| c.to_array())
        .map_err(|_| StoreError)?;
    let mut current: Option<i64> = None;
    for row in meta_rows {
        if row.name == "min_code_schema" && row.value > SCHEMA_VERSION {
            return Err(StoreError);
        }
        if row.name == "schema" {
            current = Some(row.value);
        }
    }
    sql.exec(schema, None).map_err(|_| StoreError)?;
    if current.is_none_or(|v| v < SCHEMA_VERSION) {
        sql.exec(
            "INSERT INTO meta (name, value) VALUES ('schema', ?) ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            vec![SqlStorageValue::Integer(SCHEMA_VERSION)],
        )
        .map_err(|_| StoreError)?;
    }
    Ok(())
}

/// Runs a query and reads its rows.
pub fn rows<T: DeserializeOwned>(
    sql: &SqlStorage,
    query: &str,
    bindings: Vec<SqlStorageValue>,
) -> Result<Vec<T>, StoreError> {
    note("read");
    sql.exec(query, bindings)
        .and_then(|c| c.to_array())
        .map_err(|_| StoreError)
}

/// Text for a binding.
pub fn text(s: &str) -> SqlStorageValue {
    SqlStorageValue::String(s.to_owned())
}

/// A number for a binding.
pub fn int(n: i64) -> SqlStorageValue {
    SqlStorageValue::Integer(n)
}

/// The platform's clock, in ms. In a Worker it moves on only between inputs and outputs, which is all a
/// request needs.
pub fn now() -> i64 {
    js_sys::Date::now() as i64
}

/// When the object's alarm is set for, if it is.
pub async fn get_alarm(storage: &JsValue) -> Result<Option<i64>, StoreError> {
    let promise: Promise = method(storage, "getAlarm")?
        .call0(storage)
        .map_err(|_| StoreError)?
        .dyn_into()
        .map_err(|_| StoreError)?;
    let at = JsFuture::from(promise).await.map_err(|_| StoreError)?;
    Ok(at.as_f64().map(|f| f as i64))
}

/// Sets the object's alarm for `at` (ms since 1970).
pub async fn set_alarm(storage: &JsValue, at: i64) -> Result<(), StoreError> {
    note("alarm");
    let date = js_sys::Date::new(&JsValue::from_f64(at as f64));
    let promise: Promise = method(storage, "setAlarm")?
        .call1(storage, &date)
        .map_err(|_| StoreError)?
        .dyn_into()
        .map_err(|_| StoreError)?;
    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|_| StoreError)
}

/// Makes sure the object's alarm goes off no later than `at`.
pub async fn alarm_by(storage: &JsValue, at: i64) -> Result<(), StoreError> {
    let set = get_alarm(storage).await?;
    if set.is_none_or(|s| s > at) {
        set_alarm(storage, at).await?;
    }
    Ok(())
}

/// Deletes everything the object holds, and its alarm.
pub async fn delete_all(storage: &JsValue) -> Result<(), StoreError> {
    let promise: Promise = method(storage, "deleteAll")?
        .call0(storage)
        .map_err(|_| StoreError)?
        .dyn_into()
        .map_err(|_| StoreError)?;
    JsFuture::from(promise)
        .await
        .map(|_| ())
        .map_err(|_| StoreError)
}

#[cfg(feature = "test-hooks")]
thread_local! {
    /// The work done since `take_work`: test build only.
    static WORK: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes one step of work (a read, a write, an alarm, a fetch) for a test to compare: in the test build only.
pub fn note(step: &'static str) {
    #[cfg(feature = "test-hooks")]
    WORK.with(|w| w.borrow_mut().push(step));
    #[cfg(not(feature = "test-hooks"))]
    let _ = step;
}

/// The steps noted since the last call, and starts again: test build only.
#[cfg(feature = "test-hooks")]
pub fn take_work() -> Vec<&'static str> {
    WORK.with(|w| std::mem::take(&mut *w.borrow_mut()))
}
