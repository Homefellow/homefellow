//! The count of registrations across every shard: one small Durable Object (`tally`) holding each shard's
//! count, which each shard reports whenever its own changes. The front reads the total before a registration
//! to know whether the relay is full. Two shards taking the last places at the same moment can both get in:
//! a circuit breaker, not an exact bound.

use serde::{Deserialize, Serialize};
use worker::{
    durable_object, DurableObject, Env, Method, Request, RequestInit, Response, Result, SqlStorage,
    State, Stub,
};

use crate::store::{self, exec, int, rows, transact, StoreError};

const SCHEMA: &str =
    "CREATE TABLE IF NOT EXISTS shard (id INTEGER PRIMARY KEY, n INTEGER NOT NULL);";

/// What the tally is asked.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Shard `shard` now holds `n`.
    Report { shard: u8, n: u64 },
    /// How many in all.
    Total,
}

/// The total, before and after the operation.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Totals {
    /// Before.
    pub before: u64,
    /// After.
    pub after: u64,
}

#[derive(Deserialize)]
struct Sum {
    n: Option<i64>,
}

/// The tally.
#[durable_object]
pub struct Tally {
    state: State,
    sql: SqlStorage,
}

impl Tally {
    fn total(&self) -> std::result::Result<u64, StoreError> {
        let sum: Vec<Sum> = rows(&self.sql, "SELECT SUM(n) AS n FROM shard", vec![])?;
        Ok(sum
            .first()
            .and_then(|s| s.n)
            .map_or(0, |n| u64::try_from(n).unwrap_or(0)))
    }

    fn answer(&self, op: &Op) -> std::result::Result<Totals, StoreError> {
        store::schema(&self.sql, SCHEMA)?;
        let before = self.total()?;
        if let Op::Report { shard, n } = op {
            let n = i64::try_from(*n).map_err(|_| StoreError)?;
            exec(
                &self.sql,
                "INSERT OR REPLACE INTO shard (id, n) VALUES (?, ?)",
                vec![int(i64::from(*shard)), int(n)],
            )?;
        }
        Ok(Totals {
            before,
            after: self.total()?,
        })
    }
}

impl DurableObject for Tally {
    fn new(state: State, _env: Env) -> Self {
        let sql = state.storage().sql();
        Tally { state, sql }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let body = req.bytes().await?;
        let Ok(op) = serde_json::from_slice::<Op>(&body) else {
            return Ok(Response::empty()?.with_status(400));
        };
        match transact(&store::raw_storage(&self.state), &mut || self.answer(&op)) {
            Ok(totals) => Response::from_json(&totals),
            Err(_) => Ok(Response::empty()?.with_status(500)),
        }
    }
}

/// The tally for namespace `ns`.
pub fn stub(env: &Env, ns: &str) -> std::result::Result<Stub, StoreError> {
    env.durable_object("TALLY")
        .and_then(|t| t.get_by_name(&format!("{ns}tally")))
        .map_err(|_| StoreError)
}

/// Asks the tally.
pub async fn ask(stub: &Stub, op: &Op) -> std::result::Result<Totals, StoreError> {
    let body = serde_json::to_string(op).map_err(|_| StoreError)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_body(Some(body.into()));
    let req = Request::new_with_init("https://tally.internal/", &init).map_err(|_| StoreError)?;
    let mut res = stub.fetch_with_request(req).await.map_err(|_| StoreError)?;
    if res.status_code() != 200 {
        return Err(StoreError);
    }
    res.json().await.map_err(|_| StoreError)
}
