//! How many registrations one source has made lately: a Durable Object per source (`source64:<address>` for an
//! IPv4 address or IPv6 /64, and `source48:<prefix>` for an IPv6 /48 as well), holding one number
//! ([`crate::bucket`]). Once the bucket is full again nothing in it is needed, and its alarm deletes everything.

use serde::{Deserialize, Serialize};
use worker::{
    durable_object, DurableObject, Env, Method, Request, RequestInit, Response, Result, SqlStorage,
    State, Stub,
};

use crate::bucket;
use crate::store::{self, exec, int, rows, transact, StoreError};

/// Whether the bucket's table exists, without making it.
fn held(sql: &SqlStorage) -> std::result::Result<u64, StoreError> {
    let t: Vec<Name> = rows(
        sql,
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = 'bucket'",
        vec![],
    )?;
    if t.is_empty() {
        return Ok(0);
    }
    let n: Vec<Tat> = rows(sql, "SELECT COUNT(*) AS tat FROM bucket", vec![])?;
    Ok(n.first().map_or(0, |c| u64::try_from(c.tat).unwrap_or(0)))
}

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS bucket (id INTEGER PRIMARY KEY CHECK (id = 1), tat INTEGER NOT NULL);";

/// Take one from this source's bucket.
#[derive(Debug, Serialize, Deserialize)]
pub struct Take {
    /// One more per this many ms.
    pub interval: i64,
    /// So many at once.
    pub burst: u32,
    /// Only count the rows held, taking nothing: the test build's check that the alarm deletes them.
    #[serde(default)]
    pub peek: bool,
}

/// Whether it was taken, and if not, in how many ms one will be.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Taken {
    /// None if taken.
    pub retry_after_ms: Option<i64>,
    /// The rows held (answer to a peek).
    #[serde(default)]
    pub rows: u64,
}

#[derive(Deserialize)]
struct Name {
    #[allow(dead_code)]
    name: String,
}

#[derive(Deserialize)]
struct Tat {
    tat: i64,
}

/// One source's bucket.
#[durable_object]
pub struct Limit {
    state: State,
    sql: SqlStorage,
}

impl Limit {
    fn take(&self, take: &Take, now: i64) -> std::result::Result<(Taken, i64), StoreError> {
        if take.peek {
            return Ok((
                Taken {
                    retry_after_ms: None,
                    rows: held(&self.sql)?,
                },
                0,
            ));
        }
        store::schema(&self.sql, SCHEMA)?;
        let tat = rows::<Tat>(&self.sql, "SELECT tat FROM bucket WHERE id = 1", vec![])?
            .first()
            .map_or(0, |t| t.tat);
        match bucket::take(tat, now, take.interval, take.burst) {
            Ok(tat) => {
                exec(
                    &self.sql,
                    "INSERT OR REPLACE INTO bucket (id, tat) VALUES (1, ?)",
                    vec![int(tat)],
                )?;
                Ok((
                    Taken {
                        retry_after_ms: None,
                        rows: 1,
                    },
                    tat,
                ))
            }
            Err(at) => Ok((
                Taken {
                    retry_after_ms: Some(at.saturating_sub(now).max(1)),
                    rows: 1,
                },
                tat,
            )),
        }
    }
}

impl DurableObject for Limit {
    fn new(state: State, _env: Env) -> Self {
        let sql = state.storage().sql();
        Limit { state, sql }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let body = req.bytes().await?;
        let Ok(take) = serde_json::from_slice::<Take>(&body) else {
            return Ok(Response::empty()?.with_status(400));
        };
        let now = store::now();
        let storage = store::raw_storage(&self.state);
        let Ok((taken, full_at)) = transact(&storage, &mut || self.take(&take, now)) else {
            return Ok(Response::empty()?.with_status(500));
        };
        if !take.peek {
            // The bucket is full again at its tat, which only moves later: nothing need be kept after that.
            let _ = store::set_alarm(&storage, full_at.max(now.saturating_add(1))).await;
        }
        Response::from_json(&taken)
    }

    async fn alarm(&self) -> Result<Response> {
        store::delete_all(&store::raw_storage(&self.state))
            .await
            .map_err(|_| worker::Error::RustError("limit: couldn't delete".into()))?;
        Response::empty()
    }
}

/// Takes one from the bucket `stub`.
pub async fn take(stub: &Stub, take: &Take) -> std::result::Result<Taken, StoreError> {
    let body = serde_json::to_string(take).map_err(|_| StoreError)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_body(Some(body.into()));
    let req = Request::new_with_init("https://limit.internal/", &init).map_err(|_| StoreError)?;
    let mut res = stub.fetch_with_request(req).await.map_err(|_| StoreError)?;
    if res.status_code() != 200 {
        return Err(StoreError);
    }
    res.json().await.map_err(|_| StoreError)
}

/// Where a request came from, for the registration limits: the caller's address as Cloudflare saw it. An IPv4
/// address counts alone. An IPv6 address counts by its /64, since a mobile network hands each phone its own
/// /64, and also by its /48 with a larger allowance, since one /48 (a tunnel broker hands them out free) holds
/// 65,536 /64s.
pub fn source_of(ip: &str) -> (String, Option<String>) {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
            Some(v4) => (v4.to_string(), None),
            None => {
                let s = v6.segments();
                (
                    format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3]),
                    Some(format!("{:x}:{:x}:{:x}::/48", s[0], s[1], s[2])),
                )
            }
        },
        Ok(v4) => (v4.to_string(), None),
        Err(_) => ("unknown".to_owned(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::source_of;

    #[test]
    fn sources_group_ipv6_by_its_64_and_its_48_and_keep_ipv4_whole() {
        assert_eq!(source_of("192.0.2.7"), ("192.0.2.7".into(), None));
        assert_eq!(
            source_of("2001:db8:1234:5678::1"),
            (
                "2001:db8:1234:5678::/64".into(),
                Some("2001:db8:1234::/48".into())
            )
        );
        assert_eq!(
            source_of("2001:db8:1234:ffff:ffff::9"),
            (
                "2001:db8:1234:ffff::/64".into(),
                Some("2001:db8:1234::/48".into())
            )
        );
        assert_eq!(source_of("::ffff:192.0.2.7"), ("192.0.2.7".into(), None));
        assert_eq!(source_of(""), ("unknown".into(), None));
        assert_eq!(source_of("not an address"), ("unknown".into(), None));
    }
}
