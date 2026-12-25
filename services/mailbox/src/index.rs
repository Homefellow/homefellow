//! The pieces that can't belong to one household, each its own small Durable Object of one class, found by
//! name, so none of them is a bottleneck for the others:
//!
//! | Name | Holds | Until |
//! |---|---|---|
//! | `households` | Every household started, so their number can be capped | always |
//! | `ticket:<hash>` | Which household one recovery ticket is for | the ticket is let go: then the object deletes everything |
//! | `rate:<kind>:<source>` | One source's tries at starting, or at recovery, in its current window | the window ends: an alarm deletes everything |
//!
//! Each operation is one synchronous step inside `transactionSync`, so it's atomic. Asking which household a
//! ticket is for only reads, and makes nothing: a lookup of a ticket nobody holds leaves no state behind.

use homefellow_mailbox::{rate_step, RateWindow};
use homefellow_protocol::{HouseholdId, MailboxError, Moment};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use worker::{
    durable_object, DurableObject, Env, Method, Request, RequestInit, Response, Result, SqlStorage,
    SqlStorageValue, State, Stub,
};

use crate::context::{alarm_at, platform_now};
use crate::store::transact;

const REGISTRY: &str = "CREATE TABLE IF NOT EXISTS household (id TEXT PRIMARY KEY);";
const OWNER: &str = "CREATE TABLE IF NOT EXISTS owner (id INTEGER PRIMARY KEY CHECK (id = 1), household TEXT NOT NULL);";
const RATE: &str = "CREATE TABLE IF NOT EXISTS rate (id INTEGER PRIMARY KEY CHECK (id = 1), window TEXT NOT NULL);";
const INDEX_SCHEMA_VERSION: i64 = 1;

#[derive(Deserialize)]
struct MetaRow {
    name: String,
    value: i64,
}

/// Ensures the `meta` table exists, checks optional `min_code_schema` (expand-and-contract rollback guard),
/// and records `schema = INDEX_SCHEMA_VERSION`. Only called on write paths so read-only lookups on missing
/// tickets still leave zero state behind.
fn ensure_meta(sql: &SqlStorage) -> std::result::Result<(), MailboxError> {
    sql.exec(
        "CREATE TABLE IF NOT EXISTS meta (name TEXT PRIMARY KEY, value INTEGER NOT NULL)",
        None,
    )
    .map_err(db)?;
    let meta_rows: Vec<MetaRow> = rows(
        sql,
        "SELECT name, value FROM meta WHERE name IN ('schema', 'min_code_schema')",
        vec![],
    )?;
    let mut current: Option<i64> = None;
    for row in meta_rows {
        if row.name == "min_code_schema" && row.value > INDEX_SCHEMA_VERSION {
            return Err(failed("the index schema is newer than this build"));
        }
        if row.name == "schema" {
            current = Some(row.value);
        }
    }
    if current.is_none_or(|v| v < INDEX_SCHEMA_VERSION) {
        sql.exec(
            "INSERT INTO meta (name, value) VALUES ('schema', ?) ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            vec![SqlStorageValue::Integer(INDEX_SCHEMA_VERSION)],
        )
        .map_err(db)?;
    }
    Ok(())
}

/// What the index is asked.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Counts `household` among those started, if there's room for it under `max` (or it's counted already).
    Reserve { household: HouseholdId, max: u64 },
    /// Stops counting `household`: its start was refused.
    Release { household: HouseholdId },
    /// Points this ticket at `household` unless it's another's.
    Claim { household: HouseholdId },
    /// Points this ticket at nothing, if it was `household`'s.
    Unclaim { household: HouseholdId },
    /// Which household this ticket is for.
    Owner,
    /// Counts one try in this source's window. `at` is the test's clock, read only by a test build; a
    /// deployed object reads its own.
    Rate { at: i64, attempts: u32, window: i64 },
}

/// What the index answers.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    /// To `Reserve`: whether it's counted, and how many households were counted before it.
    Reserved { ok: bool, before: u64 },
    /// To `Claim` and `Owner`: the ticket's household now, and whether this claim just set it.
    Owner {
        household: Option<HouseholdId>,
        newly: bool,
    },
    /// To `Rate`: when the source may try again, if not now.
    Rate { retry_after: Option<i64> },
    /// Done.
    Done,
}

/// What to do after an operation's transaction.
enum Then {
    Nothing,
    /// The object holds nothing worth keeping: delete all of it.
    DeleteAll,
    /// Make sure an alarm is set for this time (ms), to delete everything then.
    AlarmAt(i64),
}

/// One of the index's objects.
#[durable_object]
pub struct Index {
    state: State,
    sql: SqlStorage,
}

fn failed(message: &str) -> MailboxError {
    MailboxError::Transport {
        message: message.to_owned(),
    }
}

fn db(_: worker::Error) -> MailboxError {
    failed("the index's database")
}

fn rows<T: DeserializeOwned>(
    sql: &SqlStorage,
    query: &str,
    bindings: Vec<SqlStorageValue>,
) -> std::result::Result<Vec<T>, MailboxError> {
    sql.exec(query, bindings)
        .map_err(db)?
        .to_array()
        .map_err(db)
}

#[derive(Deserialize)]
struct Text {
    v: String,
}

#[derive(Deserialize)]
struct Count {
    n: i64,
}

fn has_table(sql: &SqlStorage, name: &str) -> std::result::Result<bool, MailboxError> {
    let found: Vec<Text> = rows(
        sql,
        "SELECT name AS v FROM sqlite_master WHERE type = 'table' AND name = ?",
        vec![SqlStorageValue::String(name.to_owned())],
    )?;
    Ok(!found.is_empty())
}

fn owner(sql: &SqlStorage) -> std::result::Result<Option<HouseholdId>, MailboxError> {
    if !has_table(sql, "owner")? {
        return Ok(None);
    }
    let found: Vec<Text> = rows(sql, "SELECT household AS v FROM owner WHERE id = 1", vec![])?;
    found
        .into_iter()
        .next()
        .map(|t| HouseholdId::parse(&t.v).map_err(|_| failed("an index record doesn't read")))
        .transpose()
}

impl Index {
    fn answer(&self, op: &Op) -> std::result::Result<(Answer, Then), MailboxError> {
        let sql = &self.sql;
        let id = |h: &HouseholdId| SqlStorageValue::String(h.to_text());
        match op {
            Op::Reserve { household, max } => {
                ensure_meta(sql)?;
                sql.exec(REGISTRY, None).map_err(db)?;
                let counted: Vec<Count> = rows(
                    sql,
                    "SELECT COUNT(*) AS n FROM household WHERE id = ?",
                    vec![id(household)],
                )?;
                let all: Vec<Count> = rows(sql, "SELECT COUNT(*) AS n FROM household", vec![])?;
                let before = all.first().map_or(0, |c| u64::try_from(c.n).unwrap_or(0));
                if counted.first().is_some_and(|c| c.n > 0) {
                    return Ok((
                        Answer::Reserved {
                            ok: true,
                            before: before.saturating_sub(1),
                        },
                        Then::Nothing,
                    ));
                }
                if before >= *max {
                    return Ok((Answer::Reserved { ok: false, before }, Then::Nothing));
                }
                sql.exec("INSERT INTO household (id) VALUES (?)", vec![id(household)])
                    .map_err(db)?;
                Ok((Answer::Reserved { ok: true, before }, Then::Nothing))
            }
            Op::Release { household } => {
                if has_table(sql, "household")? {
                    sql.exec("DELETE FROM household WHERE id = ?", vec![id(household)])
                        .map_err(db)?;
                }
                Ok((Answer::Done, Then::Nothing))
            }
            Op::Claim { household } => match owner(sql)? {
                Some(h) => Ok((
                    Answer::Owner {
                        household: Some(h),
                        newly: false,
                    },
                    Then::Nothing,
                )),
                None => {
                    ensure_meta(sql)?;
                    sql.exec(OWNER, None).map_err(db)?;
                    sql.exec(
                        "INSERT INTO owner (id, household) VALUES (1, ?)",
                        vec![id(household)],
                    )
                    .map_err(db)?;
                    Ok((
                        Answer::Owner {
                            household: Some(*household),
                            newly: true,
                        },
                        Then::Nothing,
                    ))
                }
            },
            Op::Unclaim { household } => match owner(sql)? {
                Some(h) if h == *household => Ok((Answer::Done, Then::DeleteAll)),
                _ => Ok((Answer::Done, Then::Nothing)),
            },
            Op::Owner => Ok((
                Answer::Owner {
                    household: owner(sql)?,
                    newly: false,
                },
                Then::Nothing,
            )),
            Op::Rate {
                at,
                attempts,
                window,
            } => {
                #[cfg(feature = "test-hooks")]
                let now = *at;
                #[cfg(not(feature = "test-hooks"))]
                let now = {
                    let _ = at;
                    platform_now()
                };
                let moment = Moment::from_millis(now)
                    .map_err(|_| failed("a time outside the moments allowed"))?;
                ensure_meta(sql)?;
                sql.exec(RATE, None).map_err(db)?;
                let found: Vec<Text> =
                    rows(sql, "SELECT window AS v FROM rate WHERE id = 1", vec![])?;
                let current: Option<RateWindow> =
                    found.first().and_then(|t| serde_json::from_str(&t.v).ok());
                let (kept, allowed) = rate_step(current, moment, (*attempts, *window));
                let then = if allowed.is_ok() {
                    let ends = kept.start.saturating_add((*window).max(1));
                    let kept = serde_json::to_string(&kept)
                        .map_err(|_| failed("couldn't write a window"))?;
                    sql.exec(
                        "INSERT OR REPLACE INTO rate (id, window) VALUES (1, ?)",
                        vec![SqlStorageValue::String(kept)],
                    )
                    .map_err(db)?;
                    // The window's end by the platform's clock, however a test set the mailbox's.
                    let alarm = platform_now().saturating_add(ends.saturating_sub(now).max(0));
                    Then::AlarmAt(alarm)
                } else {
                    // Already at the limit: `rate_step` didn't change the window and the cleanup alarm is
                    // already armed, so skip writing SQLite on rejected flood attempts.
                    Then::Nothing
                };
                Ok((
                    Answer::Rate {
                        retry_after: allowed.err().map(|m| m.as_millis()),
                    },
                    then,
                ))
            }
        }
    }

    async fn then(&self, then: Then) -> std::result::Result<(), MailboxError> {
        let storage = self.state.storage();
        match then {
            Then::Nothing => Ok(()),
            Then::DeleteAll => {
                storage.delete_alarm().await.map_err(db)?;
                storage.delete_all().await.map_err(db)
            }
            Then::AlarmAt(at) => {
                let set = storage.get_alarm().await.map_err(db)?;
                if set.is_none_or(|s| s < at) {
                    storage.set_alarm(alarm_at(at)).await.map_err(db)?;
                }
                Ok(())
            }
        }
    }
}

impl DurableObject for Index {
    fn new(state: State, _env: Env) -> Self {
        let sql = state.storage().sql();
        Index { state, sql }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let body = req.bytes().await?;
        let result = match serde_json::from_slice::<Op>(&body) {
            Ok(op) => transact(&self.state, &mut || self.answer(&op)),
            Err(_) => Err(failed("an index request doesn't read")),
        };
        let result = match result {
            Ok((answer, then)) => self.then(then).await.map(|_| answer),
            Err(e) => Err(e),
        };
        match result {
            Ok(answer) => Response::from_json(&answer),
            Err(e) => Ok(Response::from_json(&e)?.with_status(500)),
        }
    }

    /// A rate window has passed: nothing in this object is needed any more.
    async fn alarm(&self) -> Result<Response> {
        self.state.storage().delete_all().await?;
        Response::empty()
    }
}

/// Asks the index object `stub` to do `op`.
pub async fn ask(stub: &Stub, op: &Op) -> std::result::Result<Answer, MailboxError> {
    let body = serde_json::to_string(op).map_err(|_| failed("couldn't write an index request"))?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_body(Some(body.into()));
    let req = Request::new_with_init("https://index.internal/", &init)
        .map_err(|_| failed("couldn't make an index request"))?;
    let mut res = stub
        .fetch_with_request(req)
        .await
        .map_err(|_| failed("the index didn't answer"))?;
    if res.status_code() != 200 {
        return Err(res
            .json::<MailboxError>()
            .await
            .unwrap_or_else(|_| failed("the index failed")));
    }
    res.json()
        .await
        .map_err(|_| failed("the index's answer doesn't read"))
}

/// The index object called `name` (with the context's namespace, if a test set one, in front).
pub fn stub(env: &Env, namespace: &str, name: &str) -> std::result::Result<Stub, MailboxError> {
    let objects = env
        .durable_object("INDEX")
        .map_err(|_| failed("no index binding"))?;
    objects
        .id_from_name(&format!("{namespace}{name}"))
        .and_then(|id| id.get_stub())
        .map_err(|_| failed("no index object"))
}
