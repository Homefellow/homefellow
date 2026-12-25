//! Actual feed to Jo, with the provider and mailbox on loopback.
use super::*;
use std::fmt::Write;
use std::sync::Mutex;

#[derive(Clone)]
struct Body {
    code: u16,
    bytes: Vec<u8>,
    range: bool,
}

impl Body {
    fn new(code: u16, data: impl Into<Vec<u8>>) -> Self {
        Self {
            code,
            bytes: data.into(),
            range: false,
        }
    }
}

type Reply = Arc<Mutex<Body>>;

fn running(
    w: &World,
    sam: &mut Device,
    kind: &str,
    reply: &Reply,
) -> (RunningHub, Device, MockHttp) {
    let mut hub = joined_hub(w, sam, "hub");
    let (jo, _) = joined_phone(w, sam, "jo", true);
    sam_lets_hub_device(
        sam,
        &mut hub,
        NodeSettingsChange {
            write_calendars: Some(true),
            ..Default::default()
        },
    );
    let body = reply.clone();
    let server = MockHttp::start(move |req| {
        let body = body.lock().unwrap().clone();
        let reply = Response::new(
            body.code,
            if req.method == "GET" {
                "text/calendar"
            } else {
                "application/xml"
            },
            body.bytes,
        );
        if body.range {
            reply.with("Content-Range", "bytes 0-40/500")
        } else {
            reply
        }
    });
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            r#"
[writes]
calendars = true
[[calendars]]
name = "School"
url = "{}/private-address"
kind = "{kind}"
interval_secs = 3600
horizon_days = 500
"#,
            server.url()
        ),
    );
    let running = RunningHub::start(w, hub, &cfg);
    wait_first_read(&running);
    (running, jo, server)
}

fn calendar(events: &str) -> String {
    format!("BEGIN:VCALENDAR\nVERSION:2.0\n{events}END:VCALENDAR\n")
}

fn event(id: &str, when: &str) -> String {
    format!("BEGIN:VEVENT\nUID:{id}\nDTSTART:{when}\nSUMMARY:{id}\nEND:VEVENT\n")
}

fn resource(path: &str, blob: &str, status: u16) -> String {
    format!(
        r#"<d:response><d:href>/{path}.ics</d:href><d:propstat><d:prop>
    <c:calendar-data><![CDATA[{blob}]]></c:calendar-data></d:prop>
    <d:status>HTTP/1.1 {status} Status</d:status></d:propstat></d:response>"#
    )
}

fn report(resources: &str) -> String {
    format!(
        r#"<d:multistatus xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">{resources}</d:multistatus>"#
    )
}

fn answer(kind: &str, text: &str) -> Body {
    if kind == "ics" {
        Body::new(200, text)
    } else {
        Body::new(207, report(&resource("school", text, 200)))
    }
}

fn status(jo: &Device) -> (i64, i64) {
    let rows = jo
        .store()
        .query(
            "SELECT count(*), count(*) FILTER (WHERE status='gone_from_its_calendar')
         FROM event WHERE gone IS NOT 1",
            &[],
        )
        .unwrap();
    match rows[0][..] {
        [Value::Number(n), Value::Number(gone)] => (n, gone),
        _ => panic!("missing counts"),
    }
}

fn arrive(jo: &mut Device, expected: (i64, i64)) {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        jo.sync().unwrap();
        let counts = status(jo);
        if counts == expected {
            break;
        }
        assert!(
            Instant::now() < deadline && counts.1 <= expected.1,
            "Jo saw {counts:?}, expected {expected:?}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn school(h: &RunningHub) -> CalendarHealth {
    h.health.snapshot().connectors.calendars[0].clone()
}

fn exceptions(name: &str, count: i64) -> String {
    let start = homefellow_node::connectors::ics::Day::from_ymd(2026, 12, 3).unwrap();
    let dates = (1..=count)
        .map(|n| start.plus(n).to_text().replace('-', "") + "T160000Z")
        .collect::<Vec<_>>()
        .join(",");
    event(name, "20261203T160000Z").replace(
        "END:VEVENT",
        &format!("RRULE:FREQ=DAILY\nEXDATE:{dates}\nEND:VEVENT"),
    )
}

fn partial_reads(kind: &str) {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let appointment = event("Dentist", "20261204T160000Z");
    let full = calendar(&appointment);
    let reply = Arc::new(Mutex::new(answer(kind, &full)));
    let (hub, mut jo, receiver) = running(&w, &mut sam, kind, &reply);
    assert_eq!(school(&hub).last_error, None);
    arrive(&mut jo, (1, 0));
    let old = log_count(&hub);
    let last_write = school(&hub).last_written_at;
    w.advance(1000);
    let activity = calendar(&event("Practice", "20261203T160000Z"));
    let mut bad = Vec::new();
    if kind == "caldav" {
        let good = resource("open", &activity, 200);
        let partial = "<d:response><d:href>/other</d:href>
                       <d:status>HTTP/1.1 507 Too many</d:status></d:response>";
        let with = |other: &str| report(&format!("{good}{other}"));
        let no_status = good.replace("<d:status>HTTP/1.1 200 Status</d:status>", "");
        for (label, xml) in [
            ("mixed status", with(&resource("other", "", 503))),
            ("mixed missing data", with(&resource("blank", "", 200))),
            (
                "unreadable resource",
                with(&resource("broken", "not a calendar", 200)),
            ),
            ("duplicate resource", with(&good)),
            ("empty text", String::from("not a multistatus")),
            (
                "incomplete report",
                report(&good).replace("</d:multistatus>", ""),
            ),
            ("missing status", report(&no_status)),
            ("partial report", with(partial)),
            (
                "server error",
                report("<d:error><d:number-of-matches-within-limits/></d:error>"),
            ),
            (
                "non-DAV response",
                String::from(r#"<multistatus xmlns="urn:unrelated"/>"#),
            ),
            (
                "unexpected response",
                String::from("<x><!-- multistatus --></x>"),
            ),
            (
                "unexpected namespace",
                report(&good).replace("urn:ietf:params:xml:ns:caldav", "other"),
            ),
            ("extra root", format!("{}{}", report(&good), report(""))),
            ("doctype", format!("<!DOCTYPE multistatus>{}", report(""))),
            (
                "resource without an event",
                report(&resource("empty", &calendar(""), 200)),
            ),
        ] {
            bad.push((label, Body::new(207, xml)));
        }
    } else {
        bad.push(("range response", Body::new(206, &activity[..])));
    }
    let mut range = answer(kind, &activity);
    range.range = true;
    bad.push(("partial content with success status", range));
    for (label, blob) in [
        ("truncated calendar", activity.replace("END:VCALENDAR", "")),
        (
            "line budget",
            calendar(&"X:A\n".repeat(homefellow_node::connectors::ics::MAX_LINES)),
        ),
        (
            "broken argument",
            activity.replace("DTSTART:", "DTSTART;TZID:"),
        ),
        (
            "wrong type",
            activity
                .replace("DTSTART:", "DTSTART;VALUE=DATE-TIME:")
                .replace("T160000Z", ""),
        ),
        (
            "two zones",
            activity.replace("DTSTART:", "DTSTART;TZID=UTC;TZID=UTC:"),
        ),
        ("empty identifier", activity.replace("UID:Practice", "UID:")),
        ("misspelled event", activity.replace("VEVENT", "VEVENTX")),
        (
            "no event boundaries",
            activity
                .replace("BEGIN:VEVENT", "")
                .replace("END:VEVENT", ""),
        ),
        (
            "missing start",
            activity.replace("DTSTART:20261203T160000Z", ""),
        ),
        (
            "mismatched end",
            activity.replace("END:VEVENT", "END:VTODO"),
        ),
        (
            "invalid end",
            activity.replace("END:VEVENT", "DTEND:not-a-day\nEND:VEVENT"),
        ),
        (
            "unknown zone",
            activity.replace(
                "DTSTART:20261203T160000Z",
                "DTSTART;TZID=No/Such_Zone:20261203T160000",
            ),
        ),
        (
            "bad exception",
            activity.replace("END:VEVENT", "RRULE:FREQ=DAILY\nEXDATE:broken\nEND:VEVENT"),
        ),
        ("trailing calendar", format!("{activity}BEGIN:VCALENDAR\n")),
        (
            "bad second event",
            activity.replace(
                "END:VCALENDAR",
                "BEGIN:VEVENT\nDTSTART:broken\nEND:VEVENT\nEND:VCALENDAR",
            ),
        ),
    ] {
        bad.push((label, answer(kind, &blob)));
    }
    for (label, extra) in [
        ("invalid recurrence", "RRULE:FREQ=DAILY;INTERVAL=0"),
        (
            "trailing exception",
            "RRULE:FREQ=DAILY\nEXDATE:20261203T160000Z,broken",
        ),
        ("unreadable conversion", "DTEND:20261203T140000Z"),
        ("two starts", "DTSTART:20261203T170000Z"),
        ("two identifiers", "UID:Another"),
        ("unfinished duration", "DURATION:P1DT"),
        ("two rules", "RRULE:FREQ=WEEKLY\nRRULE:FREQ=DAILY"),
    ] {
        let blob = activity.replace("END:VEVENT", &format!("{extra}\nEND:VEVENT"));
        bad.push((label, answer(kind, &blob)));
    }
    for count in [201, 2001] {
        let blob = calendar(&exceptions("Extra", count));
        bad.push(("too many exceptions for one event", answer(kind, &blob)));
    }
    let mut broken = answer(kind, &activity);
    broken
        .bytes
        .insert(broken.bytes.iter().position(|b| *b == b'P').unwrap(), 0xff);
    bad.push(("bad encoding", broken));
    for (label, body) in bad {
        *reply.lock().unwrap() = body;
        read_now(&hub);
        let state = school(&hub);
        jo.sync().unwrap();
        eprintln!(
            "{kind} {label}, Jo counts {:?}, health error {:?}",
            status(&jo),
            state.last_error
        );
        assert_eq!(log_count(&hub), old, "{kind} {label}");
        assert_eq!(status(&jo), (1, 0), "{kind} {label}");
        assert!(state.last_error.is_some(), "{kind} {label}");
        assert!(!state.last_error.unwrap().contains("private-address"));
        assert_eq!(state.events, 1);
        assert_eq!(state.last_written_at, last_write);
        assert_ne!(state.last_read_at, state.last_ok_at);
    }
    *reply.lock().unwrap() = if kind == "ics" {
        answer(kind, &calendar(""))
    } else {
        Body::new(207, report(""))
    };
    read_now(&hub);
    arrive(&mut jo, (1, 1));
    assert_eq!(school(&hub).events, 0);
    assert!(school(&hub).last_error.is_none());
    let removed = log_count(&hub);
    assert!(removed > old);
    read_now(&hub);
    assert_eq!(log_count(&hub), removed);
    jo.sync().unwrap();
    assert_eq!(status(&jo), (1, 1));
    let changes = jo
        .store()
        .query(
            r#"SELECT count(*) FROM "change" WHERE "table"='event'
           AND "column"='status' AND "value"='"gone_from_its_calendar"'"#,
            &[],
        )
        .unwrap();
    assert_eq!(changes, vec![vec![Value::Number(1)]]);
    assert!(receiver.requests().len() > 5);
    hub.stop();
}

#[test]
fn caldav_failures_keep_appointments_until_a_complete_empty_report() {
    partial_reads("caldav")
}
#[test]
fn ics_failures_keep_appointments_until_a_complete_empty_calendar() {
    partial_reads("ics")
}

#[test]
fn the_last_allowed_exception_survives_the_first_disallowed_one() {
    for kind in ["ics", "caldav"] {
        let w = World::new();
        let (mut sam, _) = riveras(&w);
        let good = answer(kind, &calendar(&exceptions("Practice", 200)));
        let reply = Arc::new(Mutex::new(good));
        let (hub, mut jo, _server) = running(&w, &mut sam, kind, &reply);
        assert_eq!(school(&hub).last_error, None);
        arrive(&mut jo, (1, 0));
        assert_eq!(jo.store().rows("event_change", false).unwrap().len(), 200);
        let old = log_count(&hub);
        *reply.lock().unwrap() = answer(kind, &calendar(&exceptions("Practice", 201)));
        read_now(&hub);
        assert!(school(&hub).last_error.is_some());
        assert_eq!(log_count(&hub), old);
        jo.sync().unwrap();
        assert_eq!(jo.store().rows("event_change", false).unwrap().len(), 200);
        assert_eq!(status(&jo), (1, 0));
        hub.stop();
    }
}

fn large_feed(kind: &str) {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let mut events = String::new();
    for n in 0..5000 {
        write!(
            events,
            "{}",
            event(&format!("Activity {n:04}"), "20261205T150000Z")
        )
        .unwrap();
    }
    let reply = Arc::new(Mutex::new(answer(kind, &calendar(&events))));
    let (hub, mut jo, _server) = running(&w, &mut sam, kind, &reply);
    eprintln!("first read {:?}", school(&hub));
    assert_eq!(school(&hub).last_error, None);
    arrive(&mut jo, (5000, 0));
    let last = jo
        .store()
        .query("SELECT id FROM event WHERE title='Activity 4999'", &[])
        .unwrap()[0][0]
        .clone();
    events.push_str(&event("Earlier", "20261201T150000Z"));
    *reply.lock().unwrap() = answer(kind, &calendar(&events));
    read_now(&hub);
    eprintln!("second read {:?}", school(&hub));
    arrive(&mut jo, (5001, 0));
    let rows = jo
        .store()
        .query(
            "SELECT title FROM event WHERE id=?1 AND status IS NOT 'gone_from_its_calendar'",
            &[last],
        )
        .unwrap();
    assert_eq!(rows, vec![vec![Value::text("Activity 4999")]]);
    assert_eq!(school(&hub).events, 5001);
    assert!(school(&hub).last_error.is_none());
    events.push_str(&event("Earlier still", "20261130T150000Z"));
    *reply.lock().unwrap() = answer(kind, &calendar(&events));
    read_now(&hub);
    arrive(&mut jo, (5002, 0));
    assert_eq!(school(&hub).events, 5002);
    let count = log_count(&hub);
    read_now(&hub);
    assert_eq!(log_count(&hub), count);
    assert_eq!(status(&jo), (5002, 0));
    hub.stop();
}

#[test]
#[ignore = "scripts/test.sh growth runs the 5,002 appointment sync in release mode"]
fn earlier_events_keep_all_appointments_from_ics() {
    large_feed("ics");
}

#[test]
#[ignore = "scripts/test.sh growth runs the 5,002 appointment sync in release mode"]
fn earlier_events_keep_all_appointments_from_caldav() {
    large_feed("caldav");
}
