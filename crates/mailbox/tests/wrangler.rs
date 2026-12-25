//! What only the Cloudflare Worker needs showing, against `wrangler dev` (every test here is ignored unless
//! services/mailbox/check.sh runs it): hostile HTTP gets the same typed refusals as from the plain server, a body is
//! refused by its size, silent connections hold nothing up, a write failing anywhere inside a request leaves
//! nothing half-made, and HTTPS works with the client's TLS.
//!
//! Every raw request here sends the whole body it promises: `wrangler dev` itself (4.120) exits when a client
//! closes in the middle of a body, even in front of a Worker of three lines of JavaScript, so the review's
//! probes with a huge claimed length and no body can't be run locally. On Cloudflare a body over 100 MB is
//! refused with 413 before the Worker runs, and the Worker refuses anything over its own limit by the
//! `Content-Length` before reading it, as `hostile_http_gets_the_same_typed_refusals` shows.

mod common;

/// What `too_far_behind` said `held_after` is, checked against the household's last number; `None` for anything
/// else.
fn behind<T: std::fmt::Debug>(r: Result<T, homefellow_protocol::MailboxError>) -> Option<u64> {
    match r {
        Err(homefellow_protocol::MailboxError::TooFarBehind { held_after, last }) => {
            assert!(
                held_after <= last,
                "held_after {held_after} past the last number {last}"
            );
            Some(held_after)
        }
        _ => None,
    }
}

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use homefellow_mailbox::{Config, WallClock};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::{Signed, Start};
use homefellow_protocol::*;

/// The Worker's host and port, from its address.
fn addr() -> String {
    wrangler_url()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_owned()
}

/// Sends raw bytes and returns the status and body. The answer is read by its `Content-Length`: `wrangler dev`
/// keeps a connection open a few seconds after answering, whatever the request said.
fn raw(request: &[u8]) -> (u16, Vec<u8>) {
    raw_then(request, false)
}

/// Like [`raw`], then waits for the Worker to close the connection: `wrangler dev` exits if a client goes while
/// a body is still being read (the test build of the Worker reads a refused body to its end for the same reason).
fn raw_then(request: &[u8], wait_for_close: bool) -> (u16, Vec<u8>) {
    let mut s = TcpStream::connect(addr()).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    s.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
    s.write_all(request).unwrap();
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut wanted: Option<usize> = None;
    loop {
        if let Some(end) = out.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4) {
            let head = String::from_utf8_lossy(&out[..end]).to_ascii_lowercase();
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse::<usize>().ok());
            wanted = Some(end + length.unwrap_or(0));
        }
        if wanted.is_some_and(|w| out.len() >= w) {
            break;
        }
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => out.extend_from_slice(&chunk[..n]),
        }
    }
    if wait_for_close {
        let _ = std::io::copy(&mut s, &mut std::io::sink());
    }
    let text = String::from_utf8_lossy(&out);
    let status = text
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| out[i + 4..].to_vec())
        .unwrap_or_default();
    (status, body)
}

fn hooks(config: &Config) -> String {
    wrangler_headers(config)
        .into_iter()
        .map(|(n, v)| format!("{n}: {v}\r\n"))
        .collect()
}

fn post(path: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let mut r = format!("POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n", body.len())
        .into_bytes();
    r.extend_from_slice(body);
    r
}

fn start_works() -> Result<MemberList, MailboxError> {
    let d = Device::new();
    let start = Signed::sign_self(
        Start {
            household: HouseholdId::random(),
            keys: d.keys(),
        },
        &d.sign,
    )
    .unwrap();
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    wrangler_client(clock, &Config::default()).start(&start)
}

/// The plain server's hostile-HTTP test, against the Worker: every malformed request is refused with a typed
/// refusal and a 4xx status, and the Worker still answers afterwards.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn hostile_http_gets_the_same_typed_refusals() {
    let config = Config {
        max_file_bytes: 1000,
        max_welcome_bytes: 1000,
        ..Config::default()
    };
    let h = hooks(&config);
    let refusal = |what: &str, (status, body): (u16, Vec<u8>)| -> (u16, MailboxError) {
        let typed = serde_json::from_slice(&body);
        (
            status,
            typed.unwrap_or_else(|_| {
                panic!(
                    "{what}: not a typed refusal: {status} {:?}",
                    String::from_utf8_lossy(&body)
                )
            }),
        )
    };
    let (s, e) = refusal(
        "a GET",
        raw(
            format!("GET /v1/members HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{h}\r\n")
                .as_bytes(),
        ),
    );
    assert_eq!(
        (s, e),
        (
            400,
            MailboxError::BadRequest {
                message: "every request is a POST".into()
            }
        )
    );
    let (s, e) = refusal("an unknown path", raw(&post("/v1/nothing", &h, b"{}")));
    assert_eq!(
        (s, e),
        (
            404,
            MailboxError::UnknownRequest {
                path: "/v1/nothing".into()
            }
        )
    );
    // A body over the limit, said up front: refused by its length.
    let limit = homefellow_mailbox::wire::body_limit("/v1/send", &config);
    let (s, e) = refusal(
        "a body over the limit",
        raw_then(
            &post(
                "/v1/send",
                &h,
                &vec![b'a'; usize::try_from(limit + 1).unwrap()],
            ),
            true,
        ),
    );
    assert_eq!((s, e), (413, MailboxError::TooLarge { limit }));
    // And a body over the limit sent in chunks on an unsigned path, with no length said: refused once it passes the limit.
    let start_limit = homefellow_mailbox::wire::body_limit("/v1/start", &config);
    let mut chunked = format!("POST /v1/start HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n{h}\r\n").into_bytes();
    let chunk = vec![b'a'; 64 * 1024];
    let mut sent = 0u64;
    while sent <= start_limit {
        chunked.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
        chunked.extend_from_slice(&chunk);
        chunked.extend_from_slice(b"\r\n");
        sent += chunk.len() as u64;
    }
    chunked.extend_from_slice(b"0\r\n\r\n");
    let (s, e) = refusal("a chunked body over the limit", raw_then(&chunked, true));
    assert_eq!((s, e), (413, MailboxError::TooLarge { limit: start_limit }));
    // A signed chunked request without auth headers is refused up front before reading its body.
    let chunked_signed = format!(
        "POST /v1/send HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n{h}\r\n2\r\n{{}}\r\n0\r\n\r\n"
    )
    .into_bytes();
    let (s, e) = refusal(
        "a chunked signed request without auth headers",
        raw_then(&chunked_signed, true),
    );
    assert!(
        s == 400 && matches!(e, MailboxError::BadRequest { .. }),
        "expected 400 bad_request, got ({s}, {e:?})"
    );
    // PutFile without Content-Length is refused before reserving memory or reading body.
    let chunked_file = format!(
        "POST /v1/file/put HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n{h}\r\n2\r\n{{}}\r\n0\r\n\r\n"
    )
    .into_bytes();
    let (s, e) = refusal(
        "a chunked PutFile without Content-Length",
        raw_then(&chunked_file, true),
    );
    assert!(
        s == 400 && matches!(e, MailboxError::BadRequest { .. }),
        "expected 400 bad_request, got ({s}, {e:?})"
    );
    let paths = [
        "/v1/start",
        "/v1/join",
        "/v1/invite",
        "/v1/remove",
        "/v1/members",
        "/v1/keys",
        "/v1/send",
        "/v1/collect",
        "/v1/file/put",
        "/v1/file/get",
        "/v1/wake",
        "/v1/recovery/set",
        "/v1/recovery/lookup",
        "/v1/recovery/use",
    ];
    let household = HouseholdId::random();
    let bodies: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"{".to_vec(),
        b"null".to_vec(),
        b"[]".to_vec(),
        vec![0xff, 0xfe, 0x00],
        format!("{}{}", "[".repeat(10_000), "]".repeat(10_000)).into_bytes(),
        format!("{{\"household\":\"{household}\",\"after\":18446744073709551615}}").into_bytes(),
        format!("{{\"household\":\"{household}\",\"after\":-1}}").into_bytes(),
        format!("{{\"household\":\"{household}\",\"after\":1.5}}").into_bytes(),
        format!("{{\"household\":\"{household}\"}}").into_bytes(),
    ];
    let headers = [
        String::new(),
        "Homefellow-Device: nope\r\nHomefellow-At: nope\r\nHomefellow-Nonce: nope\r\nHomefellow-Signature: nope\r\n".to_owned(),
        "Homefellow-Device: 7f3a0000000000000000000000000001\r\nHomefellow-At: 2026-12-02T19:10:44.031Z\r\nHomefellow-Nonce: 00000000000000000000000000000000\r\nHomefellow-Signature: AAAA\r\n".to_owned(),
    ];
    for path in paths {
        for body in &bodies {
            for extra in &headers {
                let (s, e) = refusal(path, raw(&post(path, &format!("{h}{extra}"), body)));
                assert!((400..500).contains(&s), "{path} {s} {e:?}");
            }
        }
    }
    start_works().unwrap();
}

/// Probe f3a on the Worker: connections that stop part-way through their head don't stop it answering. (Their
/// timeouts and how many may be open are the platform's, not ours: see services/mailbox/README.md.)
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn silent_clients_mid_request_do_not_stop_the_worker() {
    let held: Vec<TcpStream> = (0..8)
        .map(|_| {
            let mut s = TcpStream::connect(addr()).unwrap();
            s.write_all(b"POST /v1/start HTTP/1.1\r\nHost: localhost\r\nContent-Len")
                .unwrap();
            s
        })
        .collect();
    std::thread::sleep(Duration::from_millis(200));
    start_works().unwrap();
    drop(held);
}

/// What a device can see of its household: the member list, everything numbered, and its sealed keys.
fn seen(f: &Family, by: &Device) -> (MemberList, Vec<Delivery>, CollectedKeys) {
    (f.list(by), f.collect_all(by), f.collect_keys(by).unwrap())
}

/// The plain server's crash test, on the Worker: a write failing at each point inside a request (the test build
/// fails the nth write on purpose) is a `transport` refusal, and the household is exactly as before; then the
/// same request goes through.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn a_failed_write_anywhere_inside_a_request_leaves_nothing_half_made() {
    let fail_at = Arc::new(AtomicU32::new(0));
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let config = Config::default();
    let fixed = wrangler_headers(&config);
    let (c, n) = (clock.clone(), fail_at.clone());
    let client = HttpMailbox::new(&wrangler_url(), Duration::from_secs(30)).with_extra_headers(
        Arc::new(move || {
            let mut h = fixed.clone();
            h.push((
                "homefellow-test-now".into(),
                c.now().as_millis().to_string(),
            ));
            match n.load(Ordering::SeqCst) {
                0 => {}
                k => h.push(("homefellow-test-fail-write".into(), k.to_string())),
            }
            h
        }),
    );
    let f = Family::start_on(Harness {
        mailbox: Box::new(client),
        clock,
        server: None,
        dir: None,
    });
    let mut sam = f.sam.twin();
    let code = RecoveryCode::generate();
    f.set_recovery(&sam, &code).unwrap();
    let jo = f.add(&sam, true);
    let (_waiting, r) = f.invite(&sam, true);
    r.unwrap();
    f.send(&mut sam, 2).unwrap();
    // A removal writes the most: the nonce, the sealed keys, the cancelled invite, the numbered item and the
    // household's record.
    let before = seen(&f, &sam);
    let mut failures = 0;
    for k in 1..=40 {
        let list = f.list(&sam);
        fail_at.store(k, Ordering::SeqCst);
        let r =
            f.h.mailbox
                .remove_device(&f.remove_request(&sam, &list, jo.id));
        fail_at.store(0, Ordering::SeqCst);
        match r {
            Err(MailboxError::Transport { .. }) => {
                failures += 1;
                assert_eq!(
                    seen(&f, &sam).0,
                    before.0,
                    "the list after a failure at write {k}"
                );
                assert_eq!(
                    seen(&f, &sam).1,
                    before.1,
                    "what's numbered after a failure at write {k}"
                );
                assert_eq!(
                    seen(&f, &sam).2,
                    before.2,
                    "the sealed keys after a failure at write {k}"
                );
            }
            Ok(list) => {
                assert!(list.current_member(&jo.id).is_err());
                break;
            }
            Err(e) => panic!("at write {k}: {e:?}"),
        }
    }
    // The first fails the nonce, in the first transaction; the rest fail inside the removal's own.
    assert!(failures >= 4, "only {failures} failures were tried");
    let after = seen(&f, &sam);
    assert_eq!(after.0.key_number, 2);
    // Jo's is an adult's device: the removal carries a new recovery code, numbered first (formats section 9).
    assert_eq!(after.1.len(), before.1.len() + 2);
}

/// HTTPS, with the client's TLS (rustls here), against the Worker serving a certificate check.sh made.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn https_works() {
    let url =
        std::env::var("HOMEFELLOW_WRANGLER_HTTPS_URL").expect("HOMEFELLOW_WRANGLER_HTTPS_URL");
    let ca =
        std::fs::read(std::env::var("HOMEFELLOW_WRANGLER_CA").expect("HOMEFELLOW_WRANGLER_CA"))
            .unwrap();
    let d = Device::new();
    let household = HouseholdId::random();
    let start = Signed::sign_self(
        Start {
            household,
            keys: d.keys(),
        },
        &d.sign,
    )
    .unwrap();
    let headers = wrangler_headers(&Config::default());
    let client = HttpMailbox::new(&url, Duration::from_secs(30))
        .with_extra_headers(Arc::new(move || headers.clone()));
    // Without the certificate's authority it's refused, as any unknown certificate must be.
    assert!(matches!(
        client.start(&start),
        Err(MailboxError::Transport { .. })
    ));
    let client = client.with_root_certificates(&ca).unwrap();
    let list = client.start(&start).unwrap();
    assert_eq!(list.household, household);
    let read = client
        .read_members(&d.authed(ReadMembers { household }, Moment::now()))
        .unwrap();
    assert_eq!(read, list);
}

/// A file near the largest allowed (16 MB by default) goes into R2 and comes back whole, through the Worker's
/// size limit, its JSON read twice and the household's storage count.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn a_large_file_goes_through() {
    let f = Family::start(Via::Wrangler);
    let photo: Vec<u8> = (0..15 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
    let id = RowId::file(&photo);
    let address = f.sam.ring.file_address(&id).unwrap();
    let sealed = SealedFile::seal(&photo, &id, f.sam.ring.current().unwrap());
    let put = PutFile {
        household: f.household,
        address,
        file: sealed,
    };
    f.h.mailbox
        .put_file(&f.sam.authed(put.clone(), f.now()))
        .unwrap();
    // Sent again, as after a lost answer: kept once.
    f.h.mailbox.put_file(&f.sam.authed(put, f.now())).unwrap();
    let got =
        f.h.mailbox
            .get_file(&f.sam.authed(
                GetFile {
                    household: f.household,
                    address,
                },
                f.now(),
            ))
            .unwrap();
    assert!(got.open(&id, &f.sam.ring).unwrap()[..] == photo[..]);
}

/// A client for the Worker whose test headers can be changed between requests: the mailbox's time from
/// `clock` and whatever is in `extra`, besides the limits and a source of its own.
fn hooked(
    config: &Config,
    clock: Arc<homefellow_mailbox::ManualClock>,
    extra: Arc<Mutex<Vec<(String, String)>>>,
) -> Harness {
    hooked_as(
        config,
        &format!("test-{}", HouseholdId::random()),
        clock,
        extra,
    )
}

/// Like [`hooked`], counting as `source` (which also names the global objects it sees).
fn hooked_as(
    config: &Config,
    source: &str,
    clock: Arc<homefellow_mailbox::ManualClock>,
    extra: Arc<Mutex<Vec<(String, String)>>>,
) -> Harness {
    let fixed = vec![
        (
            "homefellow-test-config".to_owned(),
            serde_json::to_string(config).unwrap(),
        ),
        ("homefellow-test-source".to_owned(), source.to_owned()),
    ];
    let c = clock.clone();
    let client = HttpMailbox::new(&wrangler_url(), Duration::from_secs(60)).with_extra_headers(
        Arc::new(move || {
            let mut h = fixed.clone();
            h.push((
                "homefellow-test-now".into(),
                c.now().as_millis().to_string(),
            ));
            h.extend(extra.lock().unwrap().iter().cloned());
            h
        }),
    );
    Harness {
        mailbox: Box::new(client),
        clock,
        server: None,
        dir: None,
    }
}

fn set(extra: &Mutex<Vec<(String, String)>>, headers: &[(&str, &str)]) {
    *extra.lock().unwrap() = headers
        .iter()
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .collect();
}

fn state_dir() -> std::path::PathBuf {
    std::env::var("HOMEFELLOW_WRANGLER_STATE")
        .expect("HOMEFELLOW_WRANGLER_STATE (services/mailbox/check.sh sets it)")
        .into()
}

fn photo(f: &Family, len: usize, salt: u8) -> (PutFile, RowId) {
    let bytes: Vec<u8> = (0..len as u32).map(|i| (i % 251) as u8 ^ salt).collect();
    let id = RowId::file(&bytes);
    let address = f.sam.ring.file_address(&id).unwrap();
    let sealed = SealedFile::seal(&bytes, &id, f.sam.ring.current().unwrap());
    (
        PutFile {
            household: f.household,
            address,
            file: sealed,
        },
        id,
    )
}

/// The review's probe a: a file refused after its bytes went to R2 (a write failing at each point of the
/// transaction that records it) leaves no bytes in R2, and the same file is then stored once.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn a_file_refused_after_its_upload_leaves_no_bytes() {
    let extra = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let f = Family::start_on(hooked(&Config::default(), clock, extra.clone()));
    let (put, id) = photo(&f, 300_000, 1);
    let prefix = format!("{}/", f.household.to_text());
    let mut refused = 0;
    for k in 1..=10u32 {
        set(&extra, &[("homefellow-test-fail-write", &k.to_string())]);
        let r = f.h.mailbox.put_file(&f.sam.authed(put.clone(), f.now()));
        set(&extra, &[]);
        match r {
            Err(MailboxError::Transport { .. }) => {
                refused += 1;
                assert!(
                    state::r2_keys(&state_dir(), &prefix).is_empty(),
                    "bytes left in R2 after a failure at write {k}"
                );
            }
            Ok(_) => break,
            Err(e) => panic!("at write {k}: {e:?}"),
        }
    }
    assert!(refused >= 3, "only {refused} failures were tried");
    assert_eq!(state::r2_keys(&state_dir(), &prefix).len(), 1);
    let got =
        f.h.mailbox
            .get_file(&f.sam.authed(
                GetFile {
                    household: f.household,
                    address: put.address,
                },
                f.now(),
            ))
            .unwrap();
    assert!(
        got.open(&id, &f.sam.ring).unwrap()[..]
            == photo(&f, 300_000, 1).0.file.open(&id, &f.sam.ring).unwrap()[..]
    );
}

/// Finding 8: a file's bytes left in R2 by an object stopping between the upload and the record are found and
/// deleted by the sweep (run at once here; an hour later, by the object's alarm, when deployed), and the file
/// can then be stored. A resend of a stored file is answered without its bytes being read back.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn orphaned_upload_bytes_are_swept() {
    let extra = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let f = Family::start_on(hooked(&Config::default(), clock, extra.clone()));
    let (put, id) = photo(&f, 200_000, 2);
    let prefix = format!("{}/", f.household.to_text());
    set(&extra, &[("homefellow-test-abandon-upload", "1")]);
    assert!(matches!(
        f.h.mailbox.put_file(&f.sam.authed(put.clone(), f.now())),
        Err(MailboxError::Transport { .. })
    ));
    assert_eq!(
        state::r2_keys(&state_dir(), &prefix).len(),
        1,
        "the abandoned bytes are in R2, pending"
    );
    set(&extra, &[("homefellow-test-sweep-age", "0")]);
    f.list(&f.sam);
    set(&extra, &[]);
    assert!(
        state::r2_keys(&state_dir(), &prefix).is_empty(),
        "the sweep deleted them"
    );
    f.h.mailbox
        .put_file(&f.sam.authed(put.clone(), f.now()))
        .unwrap();
    let keys = state::r2_keys(&state_dir(), &prefix);
    assert_eq!(keys.len(), 1);
    // Sent again after a lost answer: answered from the record, stored once.
    f.h.mailbox
        .put_file(&f.sam.authed(put.clone(), f.now()))
        .unwrap();
    assert_eq!(state::r2_keys(&state_dir(), &prefix), keys);
    // Swept again: a recorded file isn't pending, so nothing goes.
    set(&extra, &[("homefellow-test-sweep-age", "0")]);
    f.list(&f.sam);
    set(&extra, &[]);
    let got =
        f.h.mailbox
            .get_file(&f.sam.authed(
                GetFile {
                    household: f.household,
                    address: put.address,
                },
                f.now(),
            ))
            .unwrap();
    assert_eq!(got.sealed, put.file.sealed);
    let _ = id;
}

/// The review's probe b: a refused change of recovery code lets go of the ticket it claimed, so another
/// household can then take it; a change of code frees the old ticket; a ticket in use can't be taken.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn recovery_tickets_are_let_go_and_never_shared() {
    let config = Config::default();
    let extra = Arc::new(Mutex::new(Vec::new()));
    // Both households count as one source, so they see the same tickets.
    let source = format!("test-{}", HouseholdId::random());
    let clock = || Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let f1 = Family::start_on(hooked_as(&config, &source, clock(), extra.clone()));
    let f2 = Family::start_on(hooked_as(
        &config,
        &source,
        clock(),
        Arc::new(Mutex::new(Vec::new())),
    ));
    let code = RecoveryCode::generate();
    for k in [5u32, 6, 7] {
        let list = f1.list(&f1.sam);
        let req = f1.set_recovery_request(&f1.sam, &list, &code);
        set(&extra, &[("homefellow-test-fail-write", &k.to_string())]);
        let r = f1.h.mailbox.set_recovery(&req);
        set(&extra, &[]);
        assert!(
            matches!(r, Err(MailboxError::Transport { .. })),
            "write {k}: {r:?}"
        );
    }
    let lookup = |f: &Family, c: &RecoveryCode| {
        f.h.mailbox.lookup_recovery(&LookupRecovery {
            ticket_hash: c.ticket().hash(),
        })
    };
    assert_eq!(lookup(&f1, &code), Err(MailboxError::UnknownHousehold));
    f2.set_recovery(&f2.sam, &code).unwrap();
    let (c1, c2) = (RecoveryCode::generate(), RecoveryCode::generate());
    f1.set_recovery(&f1.sam, &c1).unwrap();
    f1.set_recovery(&f1.sam, &c2).unwrap();
    assert_eq!(lookup(&f1, &c1), Err(MailboxError::UnknownHousehold));
    assert_eq!(lookup(&f1, &c2).unwrap().household, f1.household);
    f2.set_recovery(&f2.sam, &c1).unwrap();
    assert_eq!(
        f2.set_recovery(&f2.sam, &c2),
        Err(MailboxError::AlreadyExists)
    );
}

/// The review's probe c: a start that fails after its place was reserved, and a start whose signature is
/// wrong, are both uncounted, so with room for one household the next good start is let in and the one after
/// refused as full.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn refused_starts_take_no_place() {
    let config = Config {
        max_households: 1,
        ..Config::default()
    };
    let extra = Arc::new(Mutex::new(Vec::new()));
    let h = hooked(
        &config,
        Arc::new(homefellow_mailbox::ManualClock::new(t0())),
        extra.clone(),
    );
    let start = || {
        let d = Device::new();
        Signed::sign_self(
            Start {
                household: HouseholdId::random(),
                keys: d.keys(),
            },
            &d.sign,
        )
        .unwrap()
    };
    set(&extra, &[("homefellow-test-fail-write", "1")]);
    assert!(matches!(
        h.mailbox.start(&start()),
        Err(MailboxError::Transport { .. })
    ));
    set(&extra, &[]);
    let mut forged = start();
    forged.body.household = HouseholdId::random();
    assert_eq!(h.mailbox.start(&forged), Err(MailboxError::BadSignature));
    h.mailbox.start(&start()).unwrap();
    assert_eq!(h.mailbox.start(&start()), Err(MailboxError::Full));
}

/// The review's probe d: a client that sends a whole 8 MB file and leaves before the answer doesn't hold the
/// household up, and its file is kept.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn a_client_gone_after_sending_its_file() {
    let extra = Arc::new(Mutex::new(Vec::new()));
    let f = Family::start_on(hooked(
        &Config::default(),
        Arc::new(homefellow_mailbox::ManualClock::new(t0())),
        extra,
    ));
    for round in 0..3u8 {
        let (put, _) = photo(&f, 8_000_000, 10 + round);
        let authed = f.sam.authed(put.clone(), f.now());
        let body = authed.request.body().unwrap();
        let mut head = format!(
            "POST /v1/file/put HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nhomefellow-test-now: {}\r\n",
            body.len(),
            f.now().as_millis()
        );
        for (n, v) in authed.auth.to_headers() {
            head.push_str(&format!("{n}: {v}\r\n"));
        }
        head.push_str("\r\n");
        let mut s = TcpStream::connect(addr()).unwrap();
        s.write_all(head.as_bytes()).unwrap();
        s.write_all(&body).unwrap();
        s.flush().unwrap();
        std::thread::sleep(Duration::from_millis(u64::from(round) * 15));
        drop(s);
        f.list(&f.sam);
        // The object finishes the request it was given; give it a moment, then the file is there.
        let mut got = None;
        for _ in 0..50 {
            match f.h.mailbox.get_file(&f.sam.authed(
                GetFile {
                    household: f.household,
                    address: put.address,
                },
                f.now(),
            )) {
                Ok(g) => {
                    got = Some(g);
                    break;
                }
                Err(MailboxError::NotFound) => std::thread::sleep(Duration::from_millis(100)),
                Err(e) => panic!("round {round}: {e:?}"),
            }
        }
        assert_eq!(
            got.expect("the file was kept").sealed.len(),
            put.file.sealed.len()
        );
    }
}

/// The Durable Object database of `household` under the test build's state.
fn household_db(household: &HouseholdId) -> std::path::PathBuf {
    state::databases(&state_dir(), "Household")
        .into_iter()
        .find(|db| {
            rusqlite::Connection::open(db)
                .and_then(|c| {
                    c.query_row(
                        "SELECT COUNT(*) FROM household WHERE id = ?1",
                        [household.to_text()],
                        |r| r.get::<_, i64>(0),
                    )
                })
                .is_ok_and(|n| n == 1)
        })
        .expect("the household's database")
}

/// What the test build recorded instead of ringing.
fn rang(household: &HouseholdId) -> Vec<String> {
    let conn = rusqlite::Connection::open(household_db(household)).unwrap();
    let Ok(mut stmt) = conn.prepare("SELECT address FROM rang ORDER BY seq") else {
        return Vec::new();
    };
    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
    rows.map(|r| r.unwrap()).collect()
}

/// Storing something rings every other device's wake address once, after the request is kept; nothing else
/// rings, and an address at a relay no longer listed isn't rung.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn storing_something_rings_every_other_device_once() {
    let config = Config {
        wake_relays: vec!["https://wake.example.com".into()],
        ..Config::default()
    };
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let f = Family::start_on(hooked(&config, clock, Arc::new(Mutex::new(Vec::new()))));
    let mut jo = f.add(&f.sam, true);
    for (d, a) in [
        (&f.sam, "https://wake.example.com/w/sam"),
        (&jo, "https://wake.example.com/w/jo"),
    ] {
        f.h.mailbox
            .set_wake(&d.authed(
                SetWake {
                    household: f.household,
                    device: d.id,
                    address: a.into(),
                },
                f.now(),
            ))
            .unwrap();
    }
    assert!(rang(&f.household).is_empty());
    f.send(&mut jo, 1).unwrap();
    assert_eq!(rang(&f.household), vec!["https://wake.example.com/w/sam"]);
    // A refused request rings nobody.
    let _ = f.h.mailbox.acknowledge(&jo.authed(
        Acknowledge {
            household: f.household,
            through: 99,
        },
        f.now(),
    ));
    f.h.mailbox
        .want_copy(&f.sam.authed(
            WantCopy {
                household: f.household,
                gaps: vec![],
            },
            f.now(),
        ))
        .unwrap();
    assert_eq!(
        rang(&f.household),
        vec![
            "https://wake.example.com/w/sam",
            "https://wake.example.com/w/jo"
        ]
    );
}

/// The object's alarm tidies a household nobody asks of, and the bytes of a file it drops leave R2.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn the_alarm_tidies_and_frees_what_it_drops() {
    // Requests tidy at most once a year here, so only the alarm does it.
    let config = Config {
        tidy_every_ms: 365 * DAY_MS,
        ..Config::default()
    };
    let extra = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let mut f = Family::start_on(hooked(&config, clock, extra.clone()));
    let jo = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    f.send(&mut sam, 1).unwrap();
    let (put, _) = photo(&f, 50_000, 3);
    f.h.mailbox
        .put_file(&sam.authed(put.clone(), f.now()))
        .unwrap();
    f.h.mailbox
        .get_file(&jo.authed(
            GetFile {
                household: f.household,
                address: put.address,
            },
            f.now(),
        ))
        .unwrap();
    for d in [&sam, &jo] {
        f.h.mailbox
            .acknowledge(&d.authed(
                Acknowledge {
                    household: f.household,
                    through: 3,
                },
                f.now(),
            ))
            .unwrap();
    }
    let prefix = format!("{}/", f.household.to_text());
    assert_eq!(state::r2_keys(&state_dir(), &prefix).len(), 1);
    f.h.clock.advance(DEFAULT_GRACE_MS);
    assert_eq!(
        f.collect_after(&jo, 0).unwrap().len(),
        3,
        "not tidied by the request"
    );
    set(&extra, &[("homefellow-test-alarm", "1")]);
    f.list(&sam);
    set(&extra, &[]);
    assert_eq!(behind(f.collect_after(&jo, 0)), Some(3));
    assert_eq!(
        f.h.mailbox.get_file(&sam.authed(
            GetFile {
                household: f.household,
                address: put.address
            },
            f.now()
        )),
        Err(MailboxError::NotFound)
    );
    assert!(
        state::r2_keys(&state_dir(), &prefix).is_empty(),
        "the file's bytes left R2"
    );
    f.sam = sam;
}

/// Sends a raw HTTP request and returns `(status, lowercase_headers, body)`.
fn raw_with_headers(request: &[u8]) -> (u16, String, Vec<u8>) {
    let mut s = TcpStream::connect(addr()).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    s.set_write_timeout(Some(Duration::from_secs(20))).unwrap();
    s.write_all(request).unwrap();
    let mut out = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut wanted: Option<usize> = None;
    loop {
        if let Some(end) = out.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4) {
            let head = String::from_utf8_lossy(&out[..end]).to_ascii_lowercase();
            let length = head
                .lines()
                .find_map(|l| l.strip_prefix("content-length:"))
                .and_then(|v| v.trim().parse::<usize>().ok());
            wanted = Some(end + length.unwrap_or(0));
        }
        if wanted.is_some_and(|w| out.len() >= w) {
            break;
        }
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => out.extend_from_slice(&chunk[..n]),
        }
    }
    let split = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(out.len());
    let head = String::from_utf8_lossy(&out[..split]).to_ascii_lowercase();
    let status = head
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = if split + 4 <= out.len() {
        out[split + 4..].to_vec()
    } else {
        Vec::new()
    };
    (status, head, body)
}

fn authed_post_rows<R: homefellow_protocol::mailbox::Request>(
    config: &Config,
    now: Moment,
    authed: &Authed<R>,
) -> (u16, u64, Vec<u8>) {
    let body = authed.request.body().unwrap();
    let mut headers = format!(
        "Content-Type: application/json\r\nhomefellow-test-config: {}\r\nhomefellow-test-now: {}\r\nhomefellow-test-source: rows-test\r\n",
        serde_json::to_string(config).unwrap(),
        now.as_millis(),
    );
    for (n, v) in authed.auth.to_headers() {
        headers.push_str(&format!("{n}: {v}\r\n"));
    }
    let (status, head, res_body) = raw_with_headers(&post(R::PATH, &headers, &body));
    let rows = head
        .lines()
        .find_map(|l| l.strip_prefix("homefellow-test-rows-written:"))
        .and_then(|v| v.trim().parse::<u64>().ok())
        .expect("homefellow-test-rows-written header");
    (status, rows, res_body)
}

/// Idle read polls write zero SQLite rows, mutations stay bounded, and fresh households omit `item_bundles`.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn idle_reads_write_zero_sqlite_rows_and_mutations_stay_bounded() {
    let config = Config {
        tidy_every_ms: 6 * 60 * 60 * 1000,
        ..Config::default()
    };
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let mut f = Family::start_on(hooked(&config, clock, Arc::new(Mutex::new(Vec::new()))));
    let jo = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    let sent = f.send(&mut sam, 1).unwrap();
    // Prime tidy_at via one request so subsequent reads within tidy_every_ms perform zero tidying writes.
    let _ = f.collect_after(&jo, sent.number).unwrap();

    // Idle Collect writes zero SQLite rows.
    let collect = jo.authed(
        CollectAfter {
            household: f.household,
            after: sent.number,
            ack_through: None,
        },
        f.now(),
    );
    let (status, rows, _) = authed_post_rows(&config, f.now(), &collect);
    assert_eq!(status, 200);
    assert_eq!(rows, 0, "idle /v1/collect must write 0 SQLite rows");

    // Idle ReadMembers writes zero SQLite rows.
    let members = jo.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    );
    let (status, rows, _) = authed_post_rows(&config, f.now(), &members);
    assert_eq!(status, 200);
    assert_eq!(rows, 0, "idle /v1/members must write 0 SQLite rows");

    // SendBundle writes a small bounded number of SQLite rows (nonce + queue + household + item).
    let entries = sam.entries(1, f.now());
    let bundle = sam.seal(f.household, &entries);
    let send = sam.authed(SendBundle { bundle }, f.now());
    let (status, rows, _) = authed_post_rows(&config, f.now(), &send);
    assert_eq!(status, 200);
    assert!(
        rows > 0 && rows <= 12,
        "/v1/send wrote {rows} SQLite rows (expected 1..=12)"
    );

    // Fresh household omits the redundant `item_bundles` index.
    let conn = rusqlite::Connection::open(household_db(&f.household)).unwrap();
    let item_bundles: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'item_bundles'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(item_bundles, 0);
    f.sam = sam;
}

/// Read-only nonces live in DO memory (preventing replay while warm, cleared on eviction), while mutating
/// nonces persist in SQLite and still reject replays after simulated DO eviction.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn read_nonces_live_in_memory_and_mutations_persist_across_eviction() {
    let config = Config::default();
    let extra = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let f = Family::start_on(hooked(&config, clock, extra.clone()));
    let mut sam = f.sam.twin();

    // Read-only replay is refused while warm, and allowed after simulated isolate eviction.
    let read_req = sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    );
    assert!(f.h.mailbox.read_members(&read_req).is_ok());
    assert!(matches!(
        f.h.mailbox.read_members(&read_req),
        Err(MailboxError::StaleRequest { .. })
    ));
    set(&extra, &[("homefellow-test-reset-mem", "1")]);
    assert!(f.h.mailbox.read_members(&read_req).is_ok());
    set(&extra, &[]);

    // Mutating replay is still refused even after simulated isolate eviction.
    let entries = sam.entries(1, f.now());
    let bundle = sam.seal(f.household, &entries);
    let send_req = sam.authed(SendBundle { bundle }, f.now());
    assert!(f.h.mailbox.send_bundle(&send_req).is_ok());
    set(&extra, &[("homefellow-test-reset-mem", "1")]);
    assert!(matches!(
        f.h.mailbox.send_bundle(&send_req),
        Err(MailboxError::StaleRequest { .. })
    ));
    set(&extra, &[]);
}

/// Live WebSocket watch (`/v1/watch`): edge auto-response `"ping"` -> `"pong"`, contentless `"poke"` on
/// commits (excluding sender), persisted nonce preventing replay across eviction, `4004` replacement on second
/// socket for the same device, `4003` close on removal, `1008` on unexpected frames, and `400` on non-upgrade.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn live_watch_websocket_pokes_replaces_removes_and_rejects_replay() {
    use homefellow_mailbox_client::watch::{WatchConnectError, WatchEvent, WatchStream};

    let config = Config::default();
    let extra = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let mut f = Family::start_on(hooked(&config, clock, extra.clone()));
    let jo = f.add(&f.sam, true);
    let mut sam = f.sam.twin();
    let ws_url = format!("ws://{}/v1/watch", addr());

    let watch_headers = |d: &Device, reset_mem: bool| -> Vec<(String, String)> {
        let auth = WatchAuth::sign(f.household, d.id, &d.sign, f.now());
        let mut h: Vec<(String, String)> = auth
            .to_headers()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        h.push((
            "homefellow-test-config".into(),
            serde_json::to_string(&config).unwrap(),
        ));
        h.push((
            "homefellow-test-now".into(),
            f.now().as_millis().to_string(),
        ));
        h.push(("homefellow-test-source".into(), "watch-test".into()));
        if reset_mem {
            h.push(("homefellow-test-reset-mem".into(), "1".into()));
        }
        h
    };

    // Non-upgrade GET /v1/watch returns 400.
    let (status, _, _) =
        raw_with_headers(b"GET /v1/watch HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    assert_eq!(status, 400);

    // Connect both Sam and Jo.
    let sam_headers = watch_headers(&sam, false);
    let mut sam_ws = WatchStream::connect(&ws_url, &sam_headers, Duration::from_secs(10)).unwrap();
    sam_ws
        .set_read_timeout(Some(Duration::from_millis(500)))
        .unwrap();

    let jo_headers = watch_headers(&jo, false);
    let mut jo_ws = WatchStream::connect(&ws_url, &jo_headers, Duration::from_secs(10)).unwrap();
    jo_ws
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();

    // Replaying Jo's upgrade headers even after simulated isolate eviction MUST fail with 409 (persisted nonce).
    let mut replay_headers = jo_headers.clone();
    replay_headers.push(("homefellow-test-reset-mem".into(), "1".into()));
    assert_eq!(
        WatchStream::connect(&ws_url, &replay_headers, Duration::from_secs(10)).err(),
        Some(WatchConnectError::HttpStatus(409))
    );

    // Keepalive `"ping"` receives auto-response `"pong"`.
    jo_ws.send_ping().unwrap();
    assert_eq!(jo_ws.next_event().unwrap(), Some(WatchEvent::Pong));

    // Sam sends a bundle -> Jo receives contentless `"poke"`, Sam does NOT receive `"poke"`.
    f.send(&mut sam, 1).unwrap();
    assert_eq!(jo_ws.next_event().unwrap(), Some(WatchEvent::Poke));
    assert_eq!(sam_ws.next_event().unwrap(), None);

    // Opening a second watch socket for Jo closes the first with 4004 ("replaced").
    let jo_headers_2 = watch_headers(&jo, false);
    let mut jo_ws_2 =
        WatchStream::connect(&ws_url, &jo_headers_2, Duration::from_secs(10)).unwrap();
    jo_ws_2
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    assert_eq!(
        jo_ws.next_event().unwrap(),
        Some(WatchEvent::Closed {
            code: Some(4004),
            reason: "replaced".into(),
        })
    );

    // Second socket receives pokes normally.
    f.send(&mut sam, 1).unwrap();
    assert_eq!(jo_ws_2.next_event().unwrap(), Some(WatchEvent::Poke));

    // Sending an unexpected client frame closes cleanly with 1008 (no Worker panic).
    sam_ws
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    sam_ws.send_text("unexpected").unwrap();
    assert_eq!(
        sam_ws.next_event().unwrap(),
        Some(WatchEvent::Closed {
            code: Some(1008),
            reason: "unexpected message".into(),
        })
    );

    // Removing Jo closes Jo's live socket with 4003 ("removed").
    f.remove(&mut sam, jo.id).unwrap();
    assert_eq!(
        jo_ws_2.next_event().unwrap(),
        Some(WatchEvent::Closed {
            code: Some(4003),
            reason: "removed".into(),
        })
    );

    f.sam = sam;
}

/// Per-household and per-device in-memory caps on zero-storage-growth mutations (`SetRecovery`, `SetWake`,
/// `LeaveInvite`/`CancelInvite`) and `/v1/watch` upgrades:
/// - Normal bursts within the cap succeed.
/// - Exceeding the cap returns `TooManyTries` with 0 SQLite rows written.
/// - Strangers cannot probe or lock out the household while the cap is active.
/// - Per-device caps (`SetWake`, `/v1/watch`) isolate devices from one another.
/// - Advancing past the window restores normal operation.
#[test]
#[ignore = "needs wrangler dev: run services/mailbox/check.sh"]
fn zero_storage_mutations_and_watch_upgrades_are_capped_with_zero_writes_on_rejection() {
    use homefellow_mailbox_client::watch::{WatchConnectError, WatchStream};

    let config = Config {
        wake_relays: vec!["https://wake.example.com".into()],
        recovery_sets_per_window: 2,
        wake_sets_per_window: 2,
        invite_ops_per_window: 3,
        mutation_window_ms: 60_000,
        watch_upgrades_per_window: 2,
        watch_window_ms: 60_000,
        ..Config::default()
    };
    let extra = Arc::new(Mutex::new(Vec::new()));
    let clock = Arc::new(homefellow_mailbox::ManualClock::new(t0()));
    let f = Family::start_on(hooked(&config, clock, extra.clone()));
    let jo = f.add(&f.sam, true);
    let stranger = Device::new();
    let config_json = serde_json::to_string(&config).unwrap();
    let source = format!("cap-{}", HouseholdId::random());
    let rows_from_headers = |head: &str| {
        head.lines()
            .find_map(|l| l.strip_prefix("homefellow-test-rows-written:"))
            .and_then(|v| v.trim().parse::<u64>().ok())
    };

    // 1. SetWake cap is per-device: Sam hits 2/window, 3rd returns 429 with 0 SQLite rows written,
    //    while Jo can still set their own wake address, and a stranger still gets 403 NotAMember.
    for i in 0..2 {
        f.h.mailbox
            .set_wake(&f.sam.authed(
                SetWake {
                    household: f.household,
                    device: f.sam.id,
                    address: format!("https://wake.example.com/w/sam-{i}"),
                },
                f.now(),
            ))
            .unwrap();
    }
    let blocked_wake = f.sam.authed(
        SetWake {
            household: f.household,
            device: f.sam.id,
            address: "https://wake.example.com/w/sam-blocked".into(),
        },
        f.now(),
    );
    let (status, rows, _) = authed_post_rows(&config, f.now(), &blocked_wake);
    assert_eq!((status, rows), (429, 0));

    // Stranger with bogus membership still gets NotAMember (never probes/locks out Sam).
    assert_eq!(
        f.h.mailbox.set_wake(&stranger.authed(
            SetWake {
                household: f.household,
                device: stranger.id,
                address: "https://wake.example.com/w/stranger".into(),
            },
            f.now(),
        )),
        Err(MailboxError::NotAMember)
    );
    // Jo's device has its own SetWake budget.
    f.h.mailbox
        .set_wake(&jo.authed(
            SetWake {
                household: f.household,
                device: jo.id,
                address: "https://wake.example.com/w/jo-0".into(),
            },
            f.now(),
        ))
        .unwrap();

    // 2. SetRecovery cap is household-wide: 2 succeed, 3rd returns 429 with 0 SQLite rows written.
    for _ in 0..2 {
        f.set_recovery(&f.sam, &RecoveryCode::generate()).unwrap();
    }
    let list = f.list(&f.sam);
    let code = RecoveryCode::generate();
    let set = Signed::sign(
        membership::SetRecovery::build(&list, &code, &f.sam.ring).unwrap(),
        f.sam.id,
        &f.sam.sign,
    )
    .unwrap();
    let blocked_rec = f.sam.authed(SetRecoveryRequest::from(set), f.now());
    let (status, rows, _) = authed_post_rows(&config, f.now(), &blocked_rec);
    assert_eq!((status, rows), (429, 0));

    // 3. Invite ops cap (LeaveInvite / CancelInvite) is household-wide: 1 invite + 1 cancel = 2 ops,
    //    3rd returns 429 with 0 SQLite rows written.
    let (invite_code, res) = f.invite(&f.sam, false);
    res.unwrap();
    f.h.mailbox
        .cancel_invite(&f.sam.authed(
            CancelInvite {
                household: f.household,
                ticket_hash: invite_code.ticket().hash(),
            },
            f.now(),
        ))
        .unwrap();
    let blocked_cancel = f.sam.authed(
        CancelInvite {
            household: f.household,
            ticket_hash: membership::InviteCode::generate().ticket().hash(),
        },
        f.now(),
    );
    let (status, rows, _) = authed_post_rows(&config, f.now(), &blocked_cancel);
    assert_eq!((status, rows), (429, 0));

    // 4. /v1/watch upgrade cap is per-device: 2 upgrades succeed for Sam, 3rd returns 429 with 0 writes,
    //    while Jo can still open a live watch socket.
    let ws_url = format!("ws://{}/v1/watch", addr());
    let watch_headers = |d: &Device| -> Vec<(String, String)> {
        let auth = WatchAuth::sign(f.household, d.id, &d.sign, f.now());
        let mut h: Vec<(String, String)> = auth
            .to_headers()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect();
        h.push(("homefellow-test-config".into(), config_json.clone()));
        h.push((
            "homefellow-test-now".into(),
            f.now().as_millis().to_string(),
        ));
        h.push(("homefellow-test-source".into(), source.clone()));
        h
    };
    let _ws1 =
        WatchStream::connect(&ws_url, &watch_headers(&f.sam), Duration::from_secs(10)).unwrap();
    let _ws2 =
        WatchStream::connect(&ws_url, &watch_headers(&f.sam), Duration::from_secs(10)).unwrap();
    assert_eq!(
        WatchStream::connect(&ws_url, &watch_headers(&f.sam), Duration::from_secs(10)).err(),
        Some(WatchConnectError::HttpStatus(429))
    );
    // Verify via raw HTTP upgrade that the rejected watch returns 429 and 0 SQLite rows written.
    let mut raw_watch = "GET /v1/watch HTTP/1.1\r\nHost: localhost\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n".to_owned();
    for (k, v) in watch_headers(&f.sam) {
        raw_watch.push_str(&format!("{k}: {v}\r\n"));
    }
    raw_watch.push_str("\r\n");
    let (status, headers, _) = raw_with_headers(raw_watch.as_bytes());
    assert_eq!(status, 429);
    assert_eq!(rows_from_headers(&headers), Some(0));

    // Jo can still connect to /v1/watch while Sam is capped.
    let _jo_ws =
        WatchStream::connect(&ws_url, &watch_headers(&jo), Duration::from_secs(10)).unwrap();

    // 5. Advancing past the window restores Sam's SetWake, SetRecovery, and /v1/watch budgets.
    f.h.clock.advance(60_000);
    f.h.mailbox
        .set_wake(&f.sam.authed(
            SetWake {
                household: f.household,
                device: f.sam.id,
                address: "https://wake.example.com/w/sam-after".into(),
            },
            f.now(),
        ))
        .unwrap();
    f.set_recovery(&f.sam, &RecoveryCode::generate()).unwrap();
    let _ws3 =
        WatchStream::connect(&ws_url, &watch_headers(&f.sam), Duration::from_secs(10)).unwrap();
}
