//! The local console: a small HTTP server, on this computer only unless `[ops] bind` says otherwise.
//!
//! | Request | Needs the token | Answer |
//! |---|---|---|
//! | `GET /healthz` | no | `200 ok`, while the process is up |
//! | `GET /api/status` | yes | the health ([`NodeHealth`]) as JSON |
//! | `POST /api/backup-now` | yes | asks for a backup now: `202` (or back to the page, from its button) |
//! | `POST /api/join` | yes | joins with an invite (`invite=` form field or `{"invite": …}`) |
//! | `POST /api/pair` | yes | shows a code to scan on the page for ten minutes |
//! | `GET /api/backups/<snapshot>/household.hfbackup` | yes | that snapshot's backup file |
//! | `GET /` | yes | the page: the household, keeping up to date, helping other phones, backups, photos, calendars, webhooks and the hub's API; or joining |
//!
//! The token is printed once by `init` (or `ops-token`); `node.toml` keeps only its salted SHA-256, checked in
//! constant time. Programs send it as `Authorization: Bearer <token>`; a browser asks for it as the password
//! (any user name). A form posted from another site is refused. The page has no script: it reloads itself.
//!
//! One request per connection, a thread per connection up to a limit, a deadline for each request, and nothing
//! read past a small size: the same shape as the mailbox's own server.

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;

use base64::Engine as _;
use homefellow_protocol::Moment;
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::backup::{BackupRecord, Vault, HFBACKUP};
use crate::http::{form_decode, Body, Limits, Request, Response, Server};
use crate::supervisor::{Control, HealthHandle, NodeHealth, NodeState};
use crate::{NodeError, NodeResult};

const HASH_PREFIX: &str = "sha256";
const HASH_CONTEXT: &[u8] = b"homefellow-node/ops-token/v1\n";

/// A new console token and the line `node.toml` keeps for it (`sha256:<salt>:<hash>`).
pub fn new_token() -> (Zeroizing<String>, String) {
    let mut raw = [0u8; 24];
    OsRng.fill_bytes(&mut raw);
    let token = Zeroizing::new(hex::encode(raw));
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let hash = hash_token(&token, &salt);
    (token, hash)
}

fn digest(token: &str, salt: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(HASH_CONTEXT);
    h.update(salt);
    h.update(token.as_bytes());
    h.finalize().into()
}

/// A token's salted hash, as `node.toml` keeps it.
pub fn hash_token(token: &str, salt: &[u8]) -> String {
    format!(
        "{HASH_PREFIX}:{}:{}",
        hex::encode(salt),
        hex::encode(digest(token, salt))
    )
}

fn parse_hash(stored: &str) -> Option<(Vec<u8>, [u8; 32])> {
    let mut parts = stored.trim().split(':');
    let (Some(HASH_PREFIX), Some(salt), Some(hash), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let salt = hex::decode(salt).ok().filter(|s| s.len() >= 16)?;
    let mut h = [0u8; 32];
    hex::decode_to_slice(hash, &mut h).ok()?;
    Some((salt, h))
}

/// Whether `stored` is a token hash this build reads.
pub fn is_token_hash(stored: &str) -> bool {
    parse_hash(stored).is_some()
}

/// Whether `token` is the one `stored` was made from, compared in constant time.
pub fn verify_token(token: &str, stored: &str) -> bool {
    let Some((salt, want)) = parse_hash(stored) else {
        return false;
    };
    digest(token.trim(), &salt).ct_eq(&want).into()
}

/// What the console works with.
#[derive(Clone)]
pub struct OpsState {
    /// The health it shows.
    pub health: HealthHandle,
    /// How it asks the loop for things.
    pub control: Arc<Control>,
    /// The token's hash.
    pub token_hash: String,
    /// The vault, for downloads.
    pub vault: Option<Vault>,
}

/// The running console. Stops when [`OpsServer::stop`] is called or it's dropped.
pub struct OpsServer {
    server: Server,
}

impl std::fmt::Debug for OpsServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpsServer")
            .field("addr", &self.server.addr())
            .finish_non_exhaustive()
    }
}

impl OpsServer {
    /// Listens on `bind` and serves the console.
    pub fn start(bind: &str, state: OpsState) -> NodeResult<OpsServer> {
        if !is_token_hash(&state.token_hash) {
            return Err(NodeError::Config(
                "ops.token_hash is missing; make one with `homefellow-node ops-token`, or set \
                 [ops] enabled = false"
                    .into(),
            ));
        }
        let state = Arc::new(state);
        let server = Server::start(
            bind,
            "console",
            Limits::default(),
            Arc::new(move |req: &Request| route(&state, req)),
        )?;
        Ok(OpsServer { server })
    }

    /// Where it listens.
    pub fn addr(&self) -> SocketAddr {
        self.server.addr()
    }

    /// Stops taking connections.
    pub fn stop(self) {
        self.server.stop();
    }
}

impl Response {
    fn back_to_page() -> Response {
        Response::text(303, "See /").with("Location", "/")
    }
}

/// The token a request carries: `Bearer <token>`, or a browser's `Basic` with the token as the password.
fn token_of(req: &Request) -> Option<Zeroizing<String>> {
    let h = req.header("authorization")?;
    if let Some(t) = h.strip_prefix("Bearer ") {
        return Some(Zeroizing::new(t.trim().to_owned()));
    }
    let b = h.strip_prefix("Basic ")?;
    let decoded = Zeroizing::new(
        base64::engine::general_purpose::STANDARD
            .decode(b.trim())
            .ok()?,
    );
    let text = std::str::from_utf8(&decoded).ok()?;
    let (_, password) = text.split_once(':')?;
    Some(Zeroizing::new(password.to_owned()))
}

fn authorized(state: &OpsState, req: &Request) -> bool {
    token_of(req).is_some_and(|t| verify_token(&t, &state.token_hash))
}

/// A change asked from another site (a form on a page elsewhere) is refused, even with the browser's password.
fn same_site(req: &Request) -> bool {
    if matches!(
        req.header("sec-fetch-site"),
        Some("cross-site" | "same-site")
    ) {
        return false;
    }
    match (req.header("origin"), req.header("host")) {
        (Some(origin), Some(host)) => {
            origin == format!("http://{host}") || origin == format!("https://{host}")
        }
        (Some(_), None) => false,
        (None, _) => true,
    }
}

/// Whether the request came from the page's own form (and so goes back to the page).
fn from_page(req: &Request) -> bool {
    req.header("content-type")
        .is_some_and(|c| c.starts_with("application/x-www-form-urlencoded"))
        || req
            .header("accept")
            .is_some_and(|a| a.contains("text/html"))
}

fn route(state: &OpsState, req: &Request) -> Response {
    let method = req.method.as_str();
    let path = req.path.as_str();
    if path == "/healthz" {
        return match method {
            "GET" | "HEAD" => Response::text(200, "ok"),
            _ => Response::text(405, "Method Not Allowed").with("Allow", "GET"),
        };
    }
    let known = matches!(
        path,
        "/" | "/api/status" | "/api/backup-now" | "/api/join" | "/api/pair"
    ) || path.starts_with("/api/backups/");
    if !known {
        return Response::text(404, "Not Found");
    }
    if !authorized(state, req) {
        let challenge = if path == "/" {
            "Basic realm=\"Home hub\", charset=\"UTF-8\""
        } else {
            "Bearer"
        };
        return Response::text(401, "The console's token is needed.")
            .with("WWW-Authenticate", challenge);
    }
    match (method, path) {
        ("GET", "/") => {
            let health = state.health.snapshot();
            let qr = health
                .pairing
                .code
                .as_deref()
                .and_then(|c| crate::pairing::qr_svg(c).ok());
            Response::new(
                200,
                "text/html; charset=utf-8",
                page(&health, qr.as_deref()),
            )
        }
        ("GET", "/api/status") => Response::json(200, &state.health.snapshot()),
        ("POST", "/api/backup-now" | "/api/join" | "/api/pair") if !same_site(req) => {
            Response::text(403, "Asked from another site.")
        }
        ("POST", "/api/backup-now") => {
            state.control.request_backup();
            if from_page(req) {
                Response::back_to_page()
            } else {
                Response::json(202, &serde_json::json!({"requested": "backup"}))
            }
        }
        ("POST", "/api/pair") => {
            state.control.request_pairing();
            if from_page(req) {
                Response::back_to_page()
            } else {
                Response::json(202, &serde_json::json!({"requested": "pairing"}))
            }
        }
        ("POST", "/api/join") => {
            let pasted = invite_field(req).unwrap_or_default();
            match crate::member::invite_text(&pasted) {
                Ok(invite) => {
                    state.control.request_join(&invite);
                    if from_page(req) {
                        Response::back_to_page()
                    } else {
                        Response::json(202, &serde_json::json!({"requested": "join"}))
                    }
                }
                Err(_) => {
                    state.health.update(|h| {
                        h.pairing.last_result = Some("That isn't a Homefellow invite.".to_owned())
                    });
                    if from_page(req) {
                        Response::back_to_page()
                    } else {
                        Response::json(400, &serde_json::json!({"error": "not an invite"}))
                    }
                }
            }
        }
        ("GET", p) if p.starts_with("/api/backups/") => download(state, p),
        _ => Response::text(405, "Method Not Allowed"),
    }
}

/// `invite` from a form or JSON body.
fn invite_field(req: &Request) -> Option<String> {
    let body = std::str::from_utf8(&req.body).ok()?;
    if req
        .header("content-type")
        .is_some_and(|c| c.starts_with("application/json"))
    {
        let v: serde_json::Value = serde_json::from_str(body).ok()?;
        return v.get("invite")?.as_str().map(str::to_owned);
    }
    body.split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == "invite")
        .map(|(_, v)| form_decode(v))
}

/// A snapshot's backup file, by the snapshot's name as the vault lists it (never a path from the request).
fn download(state: &OpsState, path: &str) -> Response {
    let rest = &path["/api/backups/".len()..];
    let Some((name, file)) = rest.split_once('/') else {
        return Response::text(404, "Not Found");
    };
    if file != HFBACKUP {
        return Response::text(404, "Not Found");
    }
    let Some(snapshot) = state.vault.as_ref().and_then(|v| v.snapshot(name)) else {
        return Response::text(404, "Not Found");
    };
    let path = snapshot.path.join(HFBACKUP);
    match std::fs::File::open(&path).and_then(|f| Ok((f.metadata()?.len(), f))) {
        Ok((len, f)) => Response {
            status: 200,
            headers: vec![
                ("Content-Type", "application/octet-stream".to_owned()),
                (
                    "Content-Disposition",
                    format!(
                        "attachment; filename=\"homefellow-{}.hfbackup\"",
                        snapshot.name
                    ),
                ),
            ],
            body: Body::File(f, len),
        },
        Err(_) => Response::text(404, "Not Found"),
    }
}

// ----- the page -----

/// Text safe inside HTML, attributes included.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// "November 28 at 10:15 UTC".
fn when(text: &str) -> String {
    let Ok(m) = Moment::parse(text) else {
        return escape(text);
    };
    let t = m.to_text();
    let month = t[5..7].parse::<usize>().unwrap_or(1);
    let day = t[8..10].trim_start_matches('0');
    format!(
        "{} {} at {} UTC",
        MONTHS[month.clamp(1, 12) - 1],
        day,
        &t[11..16]
    )
}

/// "just now", "4 minutes ago", "3 hours ago", else the date.
fn ago(text: &str, now_ms: i64) -> String {
    let Ok(m) = Moment::parse(text) else {
        return escape(text);
    };
    let secs = (now_ms - m.as_millis()).max(0) / 1000;
    match secs {
        0..=59 => "just now".to_owned(),
        60..=119 => "a minute ago".to_owned(),
        120..=3599 => format!("{} minutes ago", secs / 60),
        3600..=7199 => "an hour ago".to_owned(),
        7200..=86_399 => format!("{} hours ago", secs / 3600),
        _ => when(text),
    }
}

fn in_time(secs: u64) -> String {
    match secs {
        0..=1 => "in a moment".to_owned(),
        2..=59 => format!("in {secs} seconds"),
        60..=119 => "in a minute".to_owned(),
        _ => format!("in {} minutes", secs / 60),
    }
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} bytes")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

const STYLE: &str = "\
:root{color-scheme:light dark;--ink:#2b2622;--paper:#fbf7f1;--muted:#776b61;--line:#e6ddd2;--warn:#a4501c;--ok:#3d6b45}\
@media (prefers-color-scheme:dark){:root{--ink:#f1ebe3;--paper:#1d1a17;--muted:#a89c90;--line:#3a332d;--warn:#e9a274;--ok:#93c79b}}\
body{font:16px/1.5 system-ui,-apple-system,'Segoe UI',sans-serif;background:var(--paper);color:var(--ink);margin:0}\
main{max-width:42rem;margin:0 auto;padding:2rem 1.25rem 4rem}\
h1{font-size:1.75rem;margin:0}h2{font-size:1.05rem;margin:0 0 .5rem}\
.sub,.note{color:var(--muted)}.note{font-size:.9rem}\
section{border-top:1px solid var(--line);padding:1.25rem 0}\
dl{display:grid;grid-template-columns:max-content 1fr;gap:.3rem 1.25rem;margin:.5rem 0 0}dt{color:var(--muted)}dd{margin:0}\
.warn{color:var(--warn)}.ok{color:var(--ok)}\
button{font:inherit;padding:.45rem 1.1rem;border-radius:999px;border:1px solid var(--ink);background:transparent;color:var(--ink);cursor:pointer}\
input[type=text]{font:inherit;width:100%;box-sizing:border-box;padding:.5rem .7rem;margin:.25rem 0 .6rem;border:1px solid var(--line);border-radius:.5rem;background:transparent;color:inherit}\
table{width:100%;border-collapse:collapse;margin:.5rem 0 1rem}td,th{text-align:left;padding:.35rem .5rem .35rem 0;border-bottom:1px solid var(--line);font-weight:normal}th{color:var(--muted)}\
a{color:inherit}.qr{background:#fff;display:inline-block;padding:.5rem;border-radius:.75rem;margin:.5rem 0}\
.digits{font-size:2.2rem;letter-spacing:.08em;margin:.25rem 0}\
pre{overflow-x:auto;padding:.6rem .8rem;border:1px solid var(--line);border-radius:.5rem;font-size:.85rem}";

/// The console's page, from the health. `qr` is the code to scan, as SVG, while one is up.
pub fn page(h: &NodeHealth, qr: Option<&str>) -> String {
    let now = Moment::now().as_millis();
    let household = h
        .household_name
        .as_deref()
        .unwrap_or("Not part of a home yet");
    let refresh = if h.pairing.code.is_some() || h.backup.running {
        3
    } else {
        15
    };
    let mut out = String::new();
    let _ = write!(
        out,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta http-equiv=\"refresh\" content=\"{refresh}\"><title>Home hub · {}</title><style>{STYLE}</style>\
         </head><body><main><h1>Home hub</h1><p class=\"sub\">{} · {}</p>",
        escape(household),
        escape(household),
        escape(&h.device_name),
    );
    match h.state {
        NodeState::Member => joined_sections(&mut out, h, now),
        NodeState::RefusedGrownUps => {
            out.push_str(
                "<section><h2>This hub can't be a grown-up's device</h2><p class=\"warn\">It was added as a \
                 grown-up's phone. On a grown-up's phone, go to Settings, then Devices, and remove it. Then add \
                 it again as a child's device.</p></section>",
            );
        }
        NodeState::Removed | NodeState::NeedsInvite => {
            out.push_str(
                "<section><h2>Join your home again</h2><p class=\"warn\">This hub was removed from the \
                 household, or set up again without its keys. It needs a new invite.</p></section>",
            );
            join_section(&mut out, h, qr);
        }
        NodeState::WaitingToJoin | NodeState::Starting => join_section(&mut out, h, qr),
    }
    let _ = write!(
        out,
        "<section class=\"note\">Homefellow {} · this page updates itself.</section></main></body></html>",
        escape(&h.version)
    );
    out
}

fn joined_sections(out: &mut String, h: &NodeHealth, now: i64) {
    // Keeping up to date.
    out.push_str("<section><h2>Keeping up to date</h2>");
    if h.consecutive_errors == 0 && h.last_ok_at.is_some() {
        let _ = write!(
            out,
            "<p class=\"ok\">Up to date. Caught up {}.</p>",
            ago(h.last_ok_at.as_deref().unwrap_or_default(), now)
        );
    } else if h.consecutive_errors > 0 {
        let since = match &h.last_ok_at {
            Some(t) => format!(" since {}", when(t)),
            None => String::new(),
        };
        let _ = write!(
            out,
            "<p class=\"warn\">Not connected{since}. Trying again {}.</p>",
            in_time(h.next_sync_in_secs)
        );
        if let Some(e) = &h.last_error {
            let _ = write!(out, "<p class=\"note\">{}</p>", escape(e));
        }
    } else {
        out.push_str("<p>Catching up…</p>");
    }
    if h.copy_state == "waiting" {
        out.push_str("<p class=\"note\">Waiting for another device in your home.</p>");
    } else if h.copy_state == "gap" {
        out.push_str("<p class=\"note\">Some older changes may be missing here.</p>");
    }
    let _ = write!(
        out,
        "<dl><dt>Changes kept</dt><dd>{}</dd></dl></section>",
        h.position
    );

    // Helping other phones.
    out.push_str("<section><h2>Helping your other phones</h2><dl>");
    let _ = write!(
        out,
        "<dt>Copies for phones catching up</dt><dd>{}</dd>\
         <dt>Photos stored again for phones that asked</dt><dd>{}</dd><dt>Photos kept here</dt><dd>{}{}</dd>",
        h.copies_answered,
        h.files_healed,
        h.files_held,
        if h.files_missing > 0 {
            format!(", {} still coming", h.files_missing)
        } else {
            String::new()
        }
    );
    if let Some(m) = &h.mailbox {
        let _ = write!(out, "<dt>Phones connect at</dt><dd>{}</dd>", escape(m));
    }
    out.push_str("</dl></section>");

    // Backups.
    out.push_str("<section><h2>Backups</h2>");
    if h.backup.needs_recovery_code {
        out.push_str(
            "<p class=\"warn\">Backups need a recovery code. On a grown-up's phone, go to Settings, then \
             Recovery code.</p>",
        );
    }
    if let Some(e) = &h.backup.last_error {
        let _ = write!(
            out,
            "<p class=\"warn\">The last backup didn't finish.</p><p class=\"note\">{}</p>",
            escape(e)
        );
    }
    match (&h.backup.last, h.backup.running) {
        (_, true) => out.push_str("<p>Backing up…</p>"),
        (Some(last), false) => {
            let _ = write!(out, "<p>Last backup {}.</p>", ago(&last.created_at, now));
            if last.missing_files > 0 {
                let _ = write!(
                    out,
                    "<p class=\"warn\">Missing files in this backup: {}.</p>",
                    last.missing_files
                );
            }
        }
        (None, false) => out.push_str("<p>No backups yet.</p>"),
    }
    if !h.backup.history.is_empty() {
        out.push_str("<table><tr><th>When</th><th>Photos</th><th>Size</th><th></th><th></th></tr>");
        for r in &h.backup.history {
            history_row(out, r);
        }
        out.push_str("</table>");
    }
    out.push_str(
        "<form method=\"post\" action=\"/api/backup-now\"><button type=\"submit\">Back up now</button></form>",
    );
    out.push_str("<dl>");
    if let Some(next) = &h.backup.next_due_at {
        if h.backup.enabled {
            let _ = write!(out, "<dt>Next backup</dt><dd>{}</dd>", when(next));
        }
    }
    if !h.backup.enabled {
        out.push_str("<dt>Backing up on its own</dt><dd>Off</dd>");
    }
    if let Some(d) = &h.backup.dir {
        let _ = write!(out, "<dt>Folder</dt><dd>{}</dd>", escape(d));
    }
    out.push_str(
        "</dl><p class=\"note\">Every backup opens only with the household's recovery code.</p></section>",
    );
    connector_sections(out, &h.connectors, now);
}

/// Whether the hub writes one kind: its own `[writes]` first, then, on a hub the household knows as its home hub,
/// a grown-up's say from their phone.
fn writes_cell(local: bool, home_hub: bool, grown_up: bool) -> &'static str {
    match (local, home_hub && !grown_up) {
        (false, _) => "Off",
        (true, true) => "Waiting for a grown-up",
        (true, false) => "On",
    }
}

fn yes_no(on: bool) -> &'static str {
    if on {
        "On"
    } else {
        "Off"
    }
}

/// The people Immich knows by name, who each is in Home and how, and the `[immich.person_map]` lines to pin each
/// link or fill one in, ready to paste: ids and names only, never a secret.
fn immich_people(out: &mut String, i: &crate::connectors::ImmichHealth) {
    if let Some(e) = &i.people_error {
        let _ = write!(
            out,
            "<p class=\"warn\">Immich's people couldn't be read.</p><p class=\"note\">{}</p>",
            escape(e)
        );
    }
    if i.people.is_empty() {
        return;
    }
    out.push_str("<table><tr><th>In Immich</th><th>In Home</th></tr>");
    for p in &i.people {
        let home = match (&p.entity_id, p.linked_by.as_deref()) {
            (None, _) => "<span class=\"note\">Not linked</span>".to_owned(),
            (Some(id), by) => {
                let name = p.entity_name.as_deref().unwrap_or(id.as_str());
                let how = match by {
                    Some("name") => "by name",
                    _ => "from person_map",
                };
                format!("{} <span class=\"note\">({how})</span>", escape(name))
            }
        };
        let _ = write!(out, "<tr><td>{}</td><td>{home}</td></tr>", escape(&p.name));
    }
    out.push_str("</table>");
    // Names go in comments, on lines of their own: a name never makes a line of settings.
    let mut lines = String::from("[immich.person_map]\n");
    for p in &i.people {
        let name = one_line(&p.name);
        match &p.entity_id {
            Some(e) => {
                let _ = writeln!(
                    lines,
                    "\"{}\" = \"{}\"  # {name}",
                    one_line(&p.id),
                    one_line(e)
                );
            }
            None => {
                let _ = writeln!(
                    lines,
                    "# \"{}\" = \"\"  # {name}: not linked yet",
                    one_line(&p.id)
                );
            }
        }
    }
    if !i.unlinked_home_people.is_empty() {
        lines.push_str("# People in Home no one in Immich is linked to yet:\n");
        for h in &i.unlinked_home_people {
            let _ = writeln!(lines, "#   {}: \"{}\"", one_line(&h.name), one_line(&h.id));
        }
    }
    let _ = write!(
        out,
        "<p class=\"note\">Someone in Immich is linked to the one person in Home with the same name. To link \
         someone else, or to keep a link whatever the names, put these lines in the hub's settings file, after \
         <code>[immich]</code>, and restart it:</p><pre>{}</pre>",
        escape(&lines)
    );
}

/// Text on one line, for a comment in the hub's settings file.
fn one_line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

/// Photos, calendars, webhooks and the hub's API: what each is doing, never a secret or a feed's address.
fn connector_sections(out: &mut String, c: &crate::connectors::ConnectorsHealth, now: i64) {
    if let Some(i) = &c.immich {
        out.push_str("<section><h2>Photos from Immich</h2>");
        if let Some(e) = &i.last_error {
            let _ = write!(
                out,
                "<p class=\"warn\">The albums couldn't be read.</p><p class=\"note\">{}</p>",
                escape(e)
            );
        } else if let Some(at) = &i.last_ok_at {
            let _ = write!(out, "<p class=\"ok\">Albums read {}.</p>", ago(at, now));
        } else {
            out.push_str("<p>Reading the albums…</p>");
        }
        if !i.albums.is_empty() {
            out.push_str("<table><tr><th>Album</th><th>Photos</th></tr>");
            for a in &i.albums {
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td></tr>",
                    escape(&a.name),
                    a.assets
                );
            }
            out.push_str("</table>");
        }
        immich_people(out, i);
        let _ = write!(
            out,
            "<dl><dt>Kept here for screens</dt><dd>{} pictures, {} of {}</dd><dt>Sent to screens and phones</dt>\
             <dd>{}</dd><dt>Phones search</dt><dd>{}</dd><dt>Searches</dt><dd>{}</dd></dl></section>",
            i.cached_files,
            size(i.cached_bytes),
            size(i.cache_max_bytes),
            i.served,
            if i.library_search {
                "The whole library"
            } else {
                "Only these albums"
            },
            i.searches
        );
    }
    if !c.calendars.is_empty() {
        out.push_str(
            "<section><h2>Calendars</h2><table><tr><th>Calendar</th><th>Events</th><th>Read</th>\
             <th>Into the household</th></tr>",
        );
        for f in &c.calendars {
            let read = match (&f.last_error, &f.last_ok_at) {
                (Some(e), _) => format!("<span class=\"warn\">{}</span>", escape(e)),
                (None, Some(at)) => ago(at, now),
                (None, None) => "not yet".to_owned(),
            };
            let _ = write!(
                out,
                "<tr><td>{}</td><td>{}</td><td>{read}</td><td>{}</td></tr>",
                escape(&f.name),
                f.events,
                if f.waiting_for_grown_up {
                    "Waiting for a grown-up"
                } else {
                    yes_no(f.writes)
                }
            );
        }
        out.push_str("</table></section>");
    }
    if let Some(wh) = &c.webhooks {
        let _ = write!(
            out,
            "<section><h2>Webhooks</h2><dl><dt>Delivered</dt><dd>{}</dd><dt>Didn't arrive</dt><dd>{}</dd></dl>",
            wh.delivered, wh.failed
        );
        if !wh.recent.is_empty() {
            out.push_str(
                "<table><tr><th>When</th><th>Webhook</th><th>Event</th><th>Answer</th></tr>",
            );
            for d in wh.recent.iter().take(10) {
                let answer = match (d.ok, d.status, &d.error) {
                    (true, Some(s), _) => format!("<span class=\"ok\">{s}</span>"),
                    (_, _, Some(e)) => format!("<span class=\"warn\">{}</span>", escape(e)),
                    (_, Some(s), None) => format!("<span class=\"warn\">{s}</span>"),
                    _ => "—".to_owned(),
                };
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{answer}</td></tr>",
                    ago(&d.at, now),
                    escape(&d.webhook),
                    escape(&d.event)
                );
            }
            out.push_str("</table>");
        }
        out.push_str("</section>");
    }
    if let Some(api) = &c.api {
        let _ = write!(
            out,
            "<section><h2>The hub's API</h2><dl><dt>Address</dt><dd>{}</dd><dt>Requests</dt><dd>{} ({} refused)</dd>\
             <dt>Writes calendars</dt><dd>{}</dd><dt>Writes lists</dt><dd>{}</dd><dt>Writes to-dos</dt><dd>{}</dd></dl>",
            escape(&api.bind),
            api.requests,
            api.refused,
            writes_cell(
                c.writes.calendars,
                c.writes.node,
                c.writes.household.calendars
            ),
            writes_cell(c.writes.lists, c.writes.node, c.writes.household.lists),
            writes_cell(c.writes.todos, c.writes.node, c.writes.household.todos)
        );
        if c.writes.node {
            out.push_str(
                "<p class=\"note\">A write needs both: <code>[writes]</code> here, and a grown-up letting the home \
                 hub write it from their phone (Settings, then Devices).</p>",
            );
        }
        if api.tokens.is_empty() {
            out.push_str("<p class=\"note\">No tokens yet: make one with <code>homefellow-node api-token</code>.</p>");
        } else {
            out.push_str("<table><tr><th>Token</th><th>May</th></tr>");
            for t in &api.tokens {
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td></tr>",
                    escape(&t.name),
                    escape(&t.scopes.join(", "))
                );
            }
            out.push_str("</table>");
        }
        out.push_str(
            "<p class=\"note\">Only each token's name and what it may do are shown; the tokens themselves are \
             never kept here.</p></section>",
        );
    }
    if let Some(t) = &c.tunnel {
        let _ = write!(
            out,
            "<section><h2>Away from home</h2><p>Phones reach this hub's photos and Ask from anywhere at this \
             address, with no port forwarding:</p><p><code>{}</code></p><dl><dt>Requests</dt><dd>{} ({} refused)</dd>\
             </dl>",
            escape(&t.address),
            t.requests,
            t.refused
        );
        if let Some(l) = &t.local_address {
            let _ = write!(
                out,
                "<p class=\"note\">On this network, quicker: <code>{}</code></p>",
                escape(l)
            );
        }
        out.push_str(
            "<p class=\"note\">Only the household's own phones get answers, and everything sent is sealed.</p>\
             </section>",
        );
    }
    if let Some(a) = &c.ask {
        let _ = write!(
            out,
            "<section><h2>Ask on the hub</h2><dl><dt>Model</dt><dd>{}</dd><dt>Asked</dt><dd>{}</dd><dt>Answered</dt>\
             <dd>{}</dd><dt>Couldn't be answered</dt><dd>{}</dd><dt>Waiting now</dt><dd>{}</dd></dl><p class=\"note\">\
             Questions and answers are never shown here; each is kept only for the phone that asked.</p></section>",
            escape(&a.model),
            a.asked,
            a.answered,
            a.failed,
            a.waiting
        );
    }
}

fn history_row(out: &mut String, r: &BackupRecord) {
    let hook = match r.hook.as_deref() {
        None | Some("ok") => String::new(),
        Some(other) => format!(
            "<span class=\"warn\">Copy after backup: {}</span>",
            escape(other)
        ),
    };
    let _ = write!(
        out,
        "<tr><td>{}</td><td>{}</td><td>{}</td><td><a href=\"/api/backups/{}/{HFBACKUP}\">Download</a></td>\
         <td>{hook}</td></tr>",
        when(&r.created_at),
        r.files,
        size(r.bytes),
        escape(&r.snapshot),
    );
}

fn join_section(out: &mut String, h: &NodeHealth, qr: Option<&str>) {
    out.push_str("<section><h2>Join your home</h2>");
    if let Some(result) = &h.pairing.last_result {
        let _ = write!(out, "<p class=\"note\">{}</p>", escape(result));
    }
    match (qr, &h.pairing.digits) {
        (Some(svg), digits) => {
            out.push_str(
                "<p>On a grown-up's phone, go to Settings, then Devices, then Add a device side by side. Scan \
                 this code. When it asks whose it is, choose The household's, shared.</p>",
            );
            let _ = write!(out, "<div class=\"qr\">{svg}</div>");
            if let Some(d) = digits {
                let _ = write!(
                    out,
                    "<p>Check the phone shows</p><p class=\"digits\">{}</p>",
                    escape(d)
                );
            }
            if let Some(until) = &h.pairing.open_until {
                let _ = write!(
                    out,
                    "<p class=\"note\">The code works until {}.</p>",
                    when(until)
                );
            }
        }
        (None, _) => {
            out.push_str(
                "<form method=\"post\" action=\"/api/pair\"><button type=\"submit\">Show a code to scan</button>\
                 </form>",
            );
        }
    }
    out.push_str(
        "</section><section><h2>Or use an invite</h2><p>On a grown-up's phone, go to Settings, then Devices, \
         then Invite someone, then A child's device, then Send a link. Paste it here.</p>\
         <form method=\"post\" action=\"/api/join\"><input type=\"text\" name=\"invite\" autocomplete=\"off\" \
         spellcheck=\"false\" placeholder=\"homefellow://join?invite=…\" aria-label=\"Invite\">\
         <button type=\"submit\">Join</button></form>",
    );
    out.push_str("</section>");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_check_against_their_salted_hash_only() {
        let (token, hash) = new_token();
        assert!(is_token_hash(&hash));
        assert!(hash.starts_with("sha256:"));
        assert!(
            !hash.contains(token.as_str()),
            "the token itself isn't kept"
        );
        assert!(verify_token(&token, &hash));
        assert!(verify_token(&format!(" {} ", token.as_str()), &hash));
        assert!(!verify_token("wrong", &hash));
        assert!(!verify_token(&token[1..], &hash));
        let (_, other) = new_token();
        assert!(!verify_token(&token, &other), "another salt, another hash");
        for bad in [
            "",
            "sha256",
            "sha256:00:11",
            "md5:aa:bb",
            "sha256:zz:zz",
            &format!("{hash}:x"),
        ] {
            assert!(!is_token_hash(bad), "{bad}");
            assert!(!verify_token(&token, bad), "{bad}");
        }
    }

    #[test]
    fn household_text_is_escaped_everywhere() {
        let h = NodeHealth {
            state: NodeState::Member,
            household_name: Some("<script>alert('Riveras')</script>".into()),
            device_name: "Hub \"one\"".into(),
            last_error: Some("<b>".into()),
            consecutive_errors: 2,
            ..NodeHealth::default()
        };
        let html = page(&h, None);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(&#39;Riveras&#39;)&lt;/script&gt;"));
        assert!(html.contains("Hub &quot;one&quot;"));
        assert!(!html.contains("<b>"));
        assert!(html.contains("Not connected"));
        for never in ["node", "server", "sync", "database", "mailbox"] {
            assert!(
                !html.to_lowercase().contains(never),
                "the page says {never:?}"
            );
        }
    }

    #[test]
    fn connectors_show_without_secrets_or_forbidden_words() {
        use crate::connectors::*;
        let h = NodeHealth {
            state: NodeState::Member,
            household_name: Some("The Riveras".into()),
            connectors: ConnectorsHealth {
                api: Some(ApiHealth {
                    bind: "192.0.2.10:7422".into(),
                    tokens: vec![TokenHealth {
                        name: "home-assistant".into(),
                        scopes: vec!["read:today".into(), "write:lists".into()],
                    }],
                    requests: 12,
                    refused: 2,
                }),
                writes: WritesHealth {
                    calendars: true,
                    lists: true,
                    todos: false,
                    node: true,
                    household: crate::connectors::HouseholdWrites {
                        lists: true,
                        ..Default::default()
                    },
                },
                immich: Some(ImmichHealth {
                    albums: vec![AlbumHealth {
                        id: "a1".into(),
                        name: "Summer <at> the lake".into(),
                        assets: 42,
                    }],
                    assets: 42,
                    cached_files: 40,
                    cached_bytes: 3_000_000,
                    cache_max_bytes: 512 * 1024 * 1024,
                    last_ok_at: Some("2026-11-28T10:15:00.000Z".into()),
                    library_search: true,
                    people: vec![
                        ImmichPersonHealth {
                            id: "9a8b7c6d-0000-4000-8000-00000000000a".into(),
                            name: "Nora".into(),
                            entity_id: Some("5a1e0000000000000000000000000004".into()),
                            entity_name: Some("Nora".into()),
                            linked_by: Some("name".into()),
                        },
                        ImmichPersonHealth {
                            id: "7b6a5c4d-0000-4000-8000-00000000000b".into(),
                            name: "Grandma <Rosa>\n[api]".into(),
                            ..ImmichPersonHealth::default()
                        },
                    ],
                    unlinked_home_people: vec![HomePersonHealth {
                        id: "5a1e0000000000000000000000000003".into(),
                        name: "Eli".into(),
                    }],
                    searches: 4,
                    ..ImmichHealth::default()
                }),
                calendars: vec![CalendarHealth {
                    name: "School".into(),
                    kind: "ics".into(),
                    writes: true,
                    events: 17,
                    last_ok_at: Some("2026-11-28T10:15:00.000Z".into()),
                    ..CalendarHealth::default()
                }],
                webhooks: Some(WebhooksHealth {
                    hooks: vec![WebhookHealth {
                        name: "ha".into(),
                        events: vec!["list.item_added".into()],
                    }],
                    delivered: 3,
                    failed: 1,
                    recent: vec![DeliveryHealth {
                        at: "2026-11-28T10:15:00.000Z".into(),
                        webhook: "ha".into(),
                        event: "list.item_added".into(),
                        delivery: "d1".into(),
                        status: Some(200),
                        attempts: 1,
                        ok: true,
                        error: None,
                    }],
                }),
                tunnel: Some(crate::tunnel::TunnelHealth {
                    address: "iroh://5f1c0a3e".into(),
                    local_address: Some("iroh://5f1c0a3e?addr=192.0.2.10:7423".into()),
                    requests: 9,
                    refused: 1,
                }),
                ask: Some(crate::ask::AskHealth {
                    model: "riveras-test-model".into(),
                    asked: 3,
                    answered: 2,
                    failed: 1,
                    waiting: 0,
                }),
            },
            ..NodeHealth::default()
        };
        let html = page(&h, None);
        for shown in [
            "Away from home",
            "iroh://5f1c0a3e",
            "192.0.2.10:7423",
            "Ask on the hub",
            "riveras-test-model",
            "Photos from Immich",
            "Summer &lt;at&gt; the lake",
            "The whole library",
            "[immich.person_map]",
            "&quot;9a8b7c6d-0000-4000-8000-00000000000a&quot; = &quot;5a1e0000000000000000000000000004&quot;  # Nora\n",
            "Nora <span class=\"note\">(by name)</span>",
            "\n# &quot;7b6a5c4d-0000-4000-8000-00000000000b&quot; = &quot;&quot;  # Grandma &lt;Rosa&gt;[api]: not \
             linked yet\n",
            "#   Eli: &quot;5a1e0000000000000000000000000003&quot;",
            "School",
            "Webhooks",
            "list.item_added",
            "home-assistant",
            "read:today, write:lists",
            "Waiting for a grown-up",
            "letting the home hub write it",
        ] {
            assert!(html.contains(shown), "{shown}");
        }
        for never in ["node", "server", "sync", "database", "mailbox", "sha256"] {
            assert!(
                !html.to_lowercase().contains(never),
                "the page says {never:?}"
            );
        }
    }

    #[test]
    fn the_page_shows_joining_until_joined() {
        let mut h = NodeHealth::default();
        let html = page(&h, None);
        assert!(html.contains("Show a code to scan"));
        assert!(html.contains("A child&#39;s device") || html.contains("A child's device"));
        h.pairing.code = Some("hfnear2:x".into());
        h.pairing.digits = Some("481 205".into());
        let html = page(&h, Some("<svg></svg>"));
        assert!(html.contains("<svg></svg>"));
        assert!(html.contains("481 205"));
        h.state = NodeState::RefusedGrownUps;
        assert!(
            page(&h, None).contains("can&#39;t be a grown-up&#39;s")
                || page(&h, None).contains("can't be a grown-up's")
        );
    }

    #[test]
    fn form_values_decode() {
        assert_eq!(form_decode("a+b%2Fc%3D%3d"), "a b/c==");
        assert_eq!(form_decode("100%"), "100%");
        assert_eq!(form_decode("%zz"), "%zz");
        assert_eq!(size(999), "999 bytes");
        assert_eq!(size(1_500_000), "1.5 MB");
        assert_eq!(when("2026-11-28T10:15:00.000Z"), "November 28 at 10:15 UTC");
        let now = Moment::parse("2026-11-28T10:20:00.000Z")
            .unwrap()
            .as_millis();
        assert_eq!(ago("2026-11-28T10:15:00.000Z", now), "5 minutes ago");
        assert_eq!(ago("2026-11-28T10:19:30.000Z", now), "just now");
        assert_eq!(
            ago("2026-11-20T10:15:00.000Z", now),
            "November 20 at 10:15 UTC"
        );
    }
}
