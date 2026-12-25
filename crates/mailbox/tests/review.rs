//! The first review's probes, each kept as a regression test asserting what the mailbox must do, and the
//! tests the review found missing.

mod common;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use homefellow_mailbox::http::{Logging, Server};
use homefellow_mailbox::{Config, MailboxService, ManualClock, MemoryStorage};
use homefellow_mailbox_client::HttpMailbox;
use homefellow_protocol::mailbox::*;
use homefellow_protocol::membership::{Signed, Start};
use homefellow_protocol::*;

/// Each of these runs in process over memory and over SQLite, through the HTTP server, and (ignored unless
/// services/mailbox/check.sh runs it) through the Cloudflare Worker under `wrangler dev`.
macro_rules! four_ways {
    ($($name:ident),* $(,)?) => {
        mod memory { $( #[test] fn $name() { super::$name(super::Via::Memory) } )* }
        mod sqlite { $( #[test] fn $name() { super::$name(super::Via::Sqlite) } )* }
        mod http { $( #[test] fn $name() { super::$name(super::Via::Http) } )* }
        mod wrangler { $( #[test] #[ignore = "needs wrangler dev: run services/mailbox/check.sh"] fn $name() { super::$name(super::Via::Wrangler) } )* }
    };
}

four_ways!(
    a_replay_is_refused_after_the_clock_steps_back,
    a_device_corrected_after_running_ahead_is_accepted,
    a_narrowed_window_and_the_nonce_bound,
    a_full_household_can_still_change_its_recovery_code,
    a_join_whose_answer_was_lost_can_be_sent_again,
    starting_households_is_capped,
    joining_is_rate_limited_per_source,
    recovery_after_removals_and_the_device_cap,
    the_waiting_invite_cap,
    using_recovery_is_rate_limited,
    a_lost_answer_then_one_more_entry,
    a_different_bundle_under_the_same_numbers_gets_no_receipt,
    too_many_tries_over_http,
);

/// Whether a refusal asks to be tried again later.
fn is_too_many(r: &Result<impl std::fmt::Debug, MailboxError>) -> bool {
    matches!(r, Err(MailboxError::TooManyTries { .. }))
}

fn serve_memory(config: Config) -> (Server, SocketAddr) {
    let clock = Arc::new(ManualClock::new(t0()));
    let service = Arc::new(MailboxService::new(MemoryStorage::new(), clock, config));
    let server = Server::start(
        TcpListener::bind("127.0.0.1:0").unwrap(),
        service,
        Logging::Off,
    )
    .unwrap();
    let addr = server.addr();
    (server, addr)
}

fn start_works(addr: SocketAddr) -> Result<MemberList, MailboxError> {
    let d = Device::new();
    let start = Signed::sign_self(
        Start {
            household: HouseholdId::random(),
            keys: d.keys(),
        },
        &d.sign,
    )
    .unwrap();
    HttpMailbox::new(&format!("http://{addr}"), Duration::from_secs(3)).start(&start)
}

/// Opens `n` connections that each send `head` and then nothing, keeping the sockets open.
fn silent(addr: SocketAddr, n: usize, head: &[u8]) -> Vec<TcpStream> {
    (0..n)
        .map(|_| {
            let mut s = TcpStream::connect(addr).unwrap();
            s.write_all(head).unwrap();
            s
        })
        .collect()
}

/// F2 (probe f3a): connections that promise a body and send none don't stop the mailbox answering.
#[test]
fn silent_clients_mid_request_do_not_stop_the_mailbox() {
    let (server, addr) = serve_memory(Config::default());
    let held = silent(
        addr,
        8,
        b"POST /v1/start HTTP/1.1\r\nHost: x\r\nContent-Length: 5000\r\n\r\n{",
    );
    std::thread::sleep(Duration::from_millis(200));
    start_works(addr).unwrap();
    drop(held);
    server.stop();
}

/// F1 (probe f3b): a huge claimed length on an early-refused request is refused, never allocated, and the
/// server lives on.
#[test]
fn a_huge_claimed_length_is_refused_without_allocating_it() {
    let (server, addr) = serve_memory(Config::default());
    for head in [
        "POST /v1/nothing HTTP/1.1\r\nHost: x\r\nContent-Length: 9000000000000\r\n\r\n",
        "GET /v1/members HTTP/1.1\r\nHost: x\r\nContent-Length: 9000000000000\r\n\r\n",
        "POST /v1/send HTTP/1.1\r\nHost: x\r\nContent-Length: 9000000000000\r\n\r\n",
        "POST /v1/send HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999999999999999999\r\n\r\n",
    ] {
        let mut s = TcpStream::connect(addr).unwrap();
        s.write_all(head.as_bytes()).unwrap();
        let mut out = Vec::new();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let _ = s.read_to_end(&mut out);
        let text = String::from_utf8_lossy(&out);
        assert!(text.starts_with("HTTP/1.1 4"), "{head}: {text}");
    }
    // Sockets held open after those refusals don't hold anything either (probes f3b, f3c).
    let held = silent(
        addr,
        8,
        b"POST /v1/nothing HTTP/1.1\r\nHost: x\r\nContent-Length: 9000000000000\r\n\r\n",
    );
    let more = silent(
        addr,
        8,
        b"GET /v1/members HTTP/1.1\r\nHost: x\r\nContent-Length: 1000000\r\n\r\n",
    );
    std::thread::sleep(Duration::from_millis(200));
    start_works(addr).unwrap();
    drop((held, more));
    server.stop();
}

/// F2: a connection that goes quiet is closed after the I/O timeout, and connections beyond the limit are
/// closed at once, so the server is never held for longer than its timeouts.
#[test]
fn quiet_connections_time_out_and_the_connection_limit_holds() {
    let config = Config {
        http_max_connections: 3,
        http_io_timeout_ms: 300,
        http_request_ms: 2000,
        ..Config::default()
    };
    let (server, addr) = serve_memory(config);
    let held = silent(
        addr,
        3,
        b"POST /v1/start HTTP/1.1\r\nHost: x\r\nContent-Length: 50\r\n\r\n",
    );
    std::thread::sleep(Duration::from_millis(100));
    // Every slot is taken: a fourth connection is closed without an answer.
    assert!(start_works(addr).is_err());
    // Once the quiet ones time out, the mailbox answers again.
    std::thread::sleep(Duration::from_millis(500));
    start_works(addr).unwrap();
    // A client trickling its head a byte at a time is cut off at the request's deadline (2 s here).
    let mut slow = TcpStream::connect(addr).unwrap();
    let began = Instant::now();
    for _ in 0..30 {
        if slow.write_all(b"X").is_err() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    slow.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut out = Vec::new();
    let closed = match slow.read_to_end(&mut out) {
        Ok(_) => true,
        Err(e) => !matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ),
    };
    assert!(
        closed && began.elapsed() < Duration::from_secs(6),
        "the trickling client was not cut off"
    );
    drop(held);
    server.stop();
}

/// F3 (probe f4): a request is good once, also when the mailbox's clock steps back.
fn a_replay_is_refused_after_the_clock_steps_back(via: Via) {
    let f = Family::start(via);
    let skew = mailbox::MAX_REQUEST_SKEW_MS;
    let old = f.sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now().plus_millis(-skew).unwrap(),
    );
    f.h.mailbox.read_members(&old).unwrap();
    f.h.clock.advance(1000);
    f.list(&f.sam);
    f.h.clock.advance(-1000);
    assert!(matches!(
        f.h.mailbox.read_members(&old),
        Err(MailboxError::StaleRequest { .. })
    ));
    // A larger step back, too.
    f.h.clock.advance(-60_000);
    assert!(matches!(
        f.h.mailbox.read_members(&old),
        Err(MailboxError::StaleRequest { .. })
    ));
}

/// F6 (probe f5): a device whose clock ran ahead, then was corrected, is accepted signing with the true time.
fn a_device_corrected_after_running_ahead_is_accepted(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            nonces_per_device: 4,
            ..Config::default()
        },
    );
    let ahead = f.now().plus_millis(mailbox::MAX_REQUEST_SKEW_MS).unwrap();
    for i in 0..4 {
        f.h.mailbox
            .read_members(&f.sam.authed(
                ReadMembers {
                    household: f.household,
                },
                ahead.plus_millis(i - 10).unwrap(),
            ))
            .unwrap();
    }
    // The store is full now; the next request waits rather than evicting, whatever time it is signed with.
    let r = f.h.mailbox.read_members(&f.sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    ));
    assert!(is_too_many(&r), "{r:?}");
    // Once those leave the window, the corrected device signing with the mailbox's time is accepted.
    f.h.clock.advance(2 * mailbox::MAX_REQUEST_SKEW_MS + 1);
    f.h.mailbox
        .read_members(&f.sam.authed(
            ReadMembers {
                household: f.household,
            },
            f.now(),
        ))
        .unwrap();
    // Two requests signed in the same millisecond are both fine.
    let a = f.sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    );
    let b = f.sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    );
    f.h.mailbox.read_members(&a).unwrap();
    f.h.mailbox.read_members(&b).unwrap();
}

/// F8 (probe c2): a narrowed window is honoured at both edges, nonces are bounded, and a kept nonce's
/// replay is refused.
fn a_narrowed_window_and_the_nonce_bound(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            request_skew_ms: 1000,
            nonces_per_device: 3,
            ..Config::default()
        },
    );
    for (off, ok) in [(1000, true), (-1000, true), (1001, false), (-1001, false)] {
        let r = f.h.mailbox.read_members(&f.sam.authed(
            ReadMembers {
                household: f.household,
            },
            f.now().plus_millis(off).unwrap(),
        ));
        assert_eq!(r.is_ok(), ok, "{off}: {r:?}");
        if !ok {
            assert!(matches!(r, Err(MailboxError::StaleRequest { .. })));
        }
    }
    let first = f.sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    );
    // Two kept from above, so this is the third and last.
    f.h.mailbox.read_members(&first).unwrap();
    assert!(matches!(
        f.h.mailbox.read_members(&first),
        Err(MailboxError::StaleRequest { .. })
    ));
    let r = f.h.mailbox.read_members(&f.sam.authed(
        ReadMembers {
            household: f.household,
        },
        f.now(),
    ));
    assert!(is_too_many(&r), "{r:?}");
    f.h.clock.advance(2001);
    f.h.mailbox
        .read_members(&f.sam.authed(
            ReadMembers {
                household: f.household,
            },
            f.now(),
        ))
        .unwrap();
    assert!(matches!(
        f.h.mailbox.read_members(&first),
        Err(MailboxError::StaleRequest { .. })
    ));
}

/// F7 (probe f6): a full household can still change its recovery code after removing someone.
fn a_full_household_can_still_change_its_recovery_code(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            max_household_bytes: 6000,
            ..Config::default()
        },
    );
    let mut sam = f.sam.twin();
    f.set_recovery(&sam, &RecoveryCode::generate()).unwrap();
    let jo = f.add(&sam, true);
    while f.send(&mut sam, 1).is_ok() {}
    f.remove(&mut sam, jo.id).unwrap();
    f.set_recovery(&sam, &RecoveryCode::generate()).unwrap();
}

/// Probe f7: a join whose answer was lost can be asked again, by the same device with the same keys, and gets
/// the same package; another device on that ticket can't.
fn a_join_whose_answer_was_lost_can_be_sent_again(via: Via) {
    {
        let f = Family::start(via);
        let (code, r) = f.invite(&f.sam, true);
        r.unwrap();
        let jo = Device::new();
        let req = f.join_request(&code, &jo);
        let first = f.h.mailbox.join(&req).unwrap();
        let again = f.h.mailbox.join(&req).unwrap();
        assert_eq!(again.welcome, first.welcome);
        assert_eq!(again.members, first.members);
        // Signed afresh with the same keys is the same join.
        assert_eq!(
            f.h.mailbox
                .join(&f.join_request(&code, &jo))
                .unwrap()
                .welcome,
            first.welcome
        );
        // Another device on the used ticket.
        assert_eq!(f.join(&code).err(), Some(MailboxError::TicketUsed));
        // The same device id with other keys.
        let mut imposter = Device::new();
        imposter.id = jo.id;
        assert_eq!(
            f.h.mailbox.join(&f.join_request(&code, &imposter)).err(),
            Some(MailboxError::TicketUsed)
        );
        // Nothing new was numbered by the repeats.
        assert_eq!(f.collect_all(&f.sam).len(), 2);
        // After Jo's first signed request the package goes, and the ticket is simply used.
        f.list(&jo);
        assert_eq!(f.h.mailbox.join(&req).err(), Some(MailboxError::TicketUsed));
    }
    // An invite expiring ends it too, and a used invite doesn't count as waiting.
    let f = Family::start_with(
        via,
        Config {
            max_waiting_invites: 1,
            ..Config::default()
        },
    );
    let (code, r) = f.invite(&f.sam, true);
    r.unwrap();
    let jo = Device::new();
    let req = f.join_request(&code, &jo);
    f.h.mailbox.join(&req).unwrap();
    let (_, r) = f.invite(&f.sam, true);
    r.unwrap();
    f.h.clock.advance(membership::INVITE_LIFETIME_MS);
    assert_eq!(f.h.mailbox.join(&req).err(), Some(MailboxError::TicketUsed));
}

/// Probe f8 and the design's question 7: households are capped, in all and per source.
fn starting_households_is_capped(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            starts_per_window: 5,
            ..Config::default()
        },
    );
    let d = Device::new();
    let start = || {
        Signed::sign_self(
            Start {
                household: HouseholdId::random(),
                keys: d.keys(),
            },
            &d.sign,
        )
        .unwrap()
    };
    // The family's own start was the first from this source.
    for _ in 0..4 {
        f.h.mailbox.start(&start()).unwrap();
    }
    assert!(is_too_many(&f.h.mailbox.start(&start())));
    f.h.clock.advance(Config::default().start_window_ms);
    f.h.mailbox.start(&start()).unwrap();
    let f = Family::start_with(
        via,
        Config {
            max_households: 2,
            ..Config::default()
        },
    );
    f.h.mailbox.start(&start()).unwrap();
    assert_eq!(f.h.mailbox.start(&start()), Err(MailboxError::Full));
}

/// Join attempts are rate-limited per source (anonymous floods cannot amplify into Household DOs),
/// while resetting cleanly once `join_window_ms` has passed.
fn joining_is_rate_limited_per_source(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            joins_per_window: 3,
            join_window_ms: 60_000,
            ..Config::default()
        },
    );
    let attempt = || {
        let d = Device::new();
        let join = Signed::sign_self(
            membership::Join::new(f.household, &membership::InviteCode::generate(), d.keys())
                .unwrap(),
            &d.sign,
        )
        .unwrap();
        f.h.mailbox.join(&join)
    };
    for _ in 0..3 {
        assert_eq!(attempt().err(), Some(MailboxError::UnknownTicket));
    }
    assert!(is_too_many(&attempt()));
    // Repeated rejected tries remain rate-limited without breaking the window.
    assert!(is_too_many(&attempt()));
    f.h.clock.advance(60_000);
    assert_eq!(attempt().err(), Some(MailboxError::UnknownTicket));
}

/// F8 (probe c1): a device recovering after removals holds every key; the device cap counts only devices that
/// belong now.
fn recovery_after_removals_and_the_device_cap(via: Via) {
    let f = Family::start(via);
    let mut sam = f.sam.twin();
    let code = RecoveryCode::generate();
    f.set_recovery(&sam, &code).unwrap();
    let jo = f.add(&sam, true);
    f.remove(&mut sam, jo.id).unwrap();
    let eli = f.add(&sam, false);
    f.remove(&mut sam, eli.id).unwrap();
    // Removing Jo's (an adult's) replaced the code (formats section 9).
    let (new, _) = f.recover(&f.current_code(&code)).unwrap();
    for n in 1..=3 {
        new.ring.get(n).unwrap();
    }

    let f = Family::start_with(
        via,
        Config {
            max_devices: 2,
            max_devices_ever: 4,
            ..Config::default()
        },
    );
    let mut sam = f.sam.twin();
    let code = RecoveryCode::generate();
    f.set_recovery(&sam, &code).unwrap();
    let jo = f.add(&sam, true);
    // Two belong: a third is refused, by invite or by recovery.
    let (c, r) = f.invite(&sam, true);
    r.unwrap();
    assert_eq!(f.join(&c).err(), Some(MailboxError::Full));
    assert_eq!(f.recover(&code).err(), Some(MailboxError::Full));
    // With Jo removed there is room again.
    f.remove(&mut sam, jo.id).unwrap();
    let nora = f.add(&sam, true);
    f.remove(&mut sam, nora.id).unwrap();
    // Four have ever joined: the lifetime cap holds even with room now.
    let (c, r) = f.invite(&sam, true);
    r.unwrap();
    f.join(&c).unwrap();
    let (c, r) = f.invite(&sam, true);
    r.unwrap();
    assert_eq!(f.join(&c).err(), Some(MailboxError::Full));
}

/// F8: the cap on waiting invites.
fn the_waiting_invite_cap(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            max_waiting_invites: 2,
            ..Config::default()
        },
    );
    for _ in 0..2 {
        f.invite(&f.sam, true).1.unwrap();
    }
    assert_eq!(f.invite(&f.sam, true).1, Err(MailboxError::Full));
    // Expired ones stop counting.
    f.h.clock.advance(membership::INVITE_LIFETIME_MS);
    f.invite(&f.sam, true).1.unwrap();
}

/// F8: using recovery is rate-limited like the lookup.
fn using_recovery_is_rate_limited(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            recovery_attempts_per_window: 2,
            ..Config::default()
        },
    );
    let code = RecoveryCode::generate();
    f.set_recovery(&f.sam, &code).unwrap();
    let d = Device::new();
    let wrong = RecoveryCode::generate();
    let mut body = membership::UseRecovery::new(&wrong, f.household, 2, d.keys()).unwrap();
    body.ticket = wrong.ticket();
    let guess = Signed::sign_self(body, &d.sign).unwrap();
    for _ in 0..2 {
        assert_eq!(
            f.h.mailbox.use_recovery(&guess).err(),
            Some(MailboxError::UnknownHousehold)
        );
    }
    assert!(is_too_many(&f.h.mailbox.use_recovery(&guess)));
}

/// F4 (probe f1): the answer to a send is lost, the device makes one more entry and sends everything unsent.
/// It is told where its numbers stand, sends only what's missing, and every entry is held once.
fn a_lost_answer_then_one_more_entry(via: Via) {
    {
        let f = Family::start(via);
        let mut sam = f.sam.twin();
        let first = sam.entries(3, f.now());
        f.send_bundle(&sam, sam.seal(f.household, &first)).unwrap(); // stored; the answer is lost
        let mut unsent = first.clone();
        unsent.extend(sam.entries(1, f.now()));
        let r = f.send_bundle(&sam, sam.seal(f.household, &unsent)); // entries 1 to 4
        let Err(MailboxError::NumbersDontCarryOn { last_stored }) = r else {
            panic!("{r:?}")
        };
        assert_eq!(last_stored, 3);
        let missing: Vec<_> = unsent
            .into_iter()
            .filter(|e| e.number > last_stored)
            .collect();
        f.send_bundle(&sam, sam.seal(f.household, &missing))
            .unwrap();
        let held: Vec<_> = f
            .collect_all(&sam)
            .iter()
            .filter_map(|d| d.as_stamped_bundle())
            .map(|b| (b.bundle.first, b.bundle.last))
            .collect();
        assert_eq!(held, vec![(1, 3), (4, 4)]);
    }
}

/// F5 (probe f2): a different bundle under numbers already stored gets no receipt; the same bytes do.
fn a_different_bundle_under_the_same_numbers_gets_no_receipt(via: Via) {
    {
        let f = Family::start(via);
        let mut sam = f.sam.twin();
        let entries = sam.entries(2, f.now());
        let a = sam.seal(f.household, &entries);
        let receipt = f.send_bundle(&sam, a.clone()).unwrap();
        sam.next = 1;
        let other = sam.entries_sized(2, f.now(), 40); // other content, numbers 1 and 2
        assert_eq!(
            f.send_bundle(&sam, sam.seal(f.household, &other)),
            Err(MailboxError::DifferentBundle)
        );
        assert_eq!(f.send_bundle(&sam, a), Ok(receipt));
        assert_eq!(
            f.collect_all(&sam)
                .iter()
                .filter(|d| d.as_stamped_bundle().is_some())
                .count(),
            1
        );
    }
}

/// Over the Worker, too, too many tries come back typed, with when to retry.
fn too_many_tries_over_http(via: Via) {
    let f = Family::start_with(
        via,
        Config {
            recovery_attempts_per_window: 0,
            ..Config::default()
        },
    );
    let r = f.h.mailbox.lookup_recovery(&LookupRecovery {
        ticket_hash: RecoveryCode::generate().ticket().hash(),
    });
    assert_eq!(
        r,
        Err(MailboxError::TooManyTries {
            retry_after: t0()
                .plus_millis(Config::default().recovery_window_ms)
                .unwrap()
        })
    );
}

/// The design's question 11: the HTTP statuses of a stale request and of too many tries.
#[test]
fn http_statuses_of_stale_and_too_many() {
    use homefellow_mailbox::http::status_of;
    assert_eq!(
        status_of(&MailboxError::StaleRequest { mailbox_time: t0() }),
        409
    );
    assert_eq!(
        status_of(&MailboxError::NumbersDontCarryOn { last_stored: 3 }),
        409
    );
    assert_eq!(status_of(&MailboxError::DifferentBundle), 409);
    let f = Family::start_with(
        Via::Memory,
        Config {
            recovery_attempts_per_window: 0,
            ..Config::default()
        },
    );
    let r = f.h.mailbox.lookup_recovery(&LookupRecovery {
        ticket_hash: RecoveryCode::generate().ticket().hash(),
    });
    assert_eq!(status_of(&r.unwrap_err()), 429);
    // Over HTTP the client gets the typed refusal back, with when to retry.
    let f = Family::start_with(
        Via::Http,
        Config {
            recovery_attempts_per_window: 0,
            ..Config::default()
        },
    );
    let r = f.h.mailbox.lookup_recovery(&LookupRecovery {
        ticket_hash: RecoveryCode::generate().ticket().hash(),
    });
    assert_eq!(
        r,
        Err(MailboxError::TooManyTries {
            retry_after: t0()
                .plus_millis(Config::default().recovery_window_ms)
                .unwrap()
        })
    );
}
