//! Calendar feeds through the hub: the Riveras' school publishes an `.ics` file and the soccer club a CalDAV
//! calendar; the hub reads both, writes their events into the household once Sam lets it from his phone
//! (`device_settings.node_write_calendars`), and Jo's phone has them after keeping in step. An unchanged feed
//! writes nothing; a changed one moves and marks gone; with `[writes] calendars = false` nothing is written; a feed
//! that fails says why and the hub goes on.

mod common;
#[path = "calendars/complete.rs"]
mod complete;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use homefellow_core::family_screen::NodeSettingsChange;
use homefellow_core::Device;
use homefellow_node::connectors::CalendarHealth;
use homefellow_node::http::{basic_auth, Request, Response};
use homefellow_protocol::Value;

/// The school's calendar. Version 2 drops winter break and moves back-to-school night a week on.
fn school_ics(version: u32) -> String {
    let night = if version == 1 { "20261203" } else { "20261210" };
    let winter = if version == 1 {
        "BEGIN:VEVENT\r\nUID:winter-break@lincoln.test\r\nSUMMARY:Winter break\r\n\
         DTSTART;VALUE=DATE:20261221\r\nDTEND;VALUE=DATE:20270104\r\n\
         DESCRIPTION:No school\\, back on the 4th.\r\nEND:VEVENT\r\n"
    } else {
        ""
    };
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Lincoln Elementary//Riveras test//EN\r\n\
         X-WR-CALNAME:Lincoln Elementary\r\n\
         BEGIN:VEVENT\r\nUID:thanksgiving@lincoln.test\r\nSUMMARY:Thanksgiving break\r\n\
         DTSTART;VALUE=DATE:20261126\r\nDTEND;VALUE=DATE:20261128\r\nEND:VEVENT\r\n\
         {winter}\
         BEGIN:VEVENT\r\nUID:night@lincoln.test\r\nSUMMARY:Back to school night\r\n\
         DTSTART:{night}T003000Z\r\nDURATION:PT1H30M\r\nLOCATION:Gym\\, Building B\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:soccer@lincoln.test\r\nSUMMARY:Soccer practice\r\n\
         DTSTART;TZID=America/Chicago:20261201T170000\r\nDTEND;TZID=America/Chicago:20261201T183000\r\n\
         RRULE:FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270301T000000Z\r\n\
         EXDATE;TZID=America/Chicago:20261208T170000\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:soccer@lincoln.test\r\n\
         RECURRENCE-ID;TZID=America/Chicago:20261203T170000\r\nSUMMARY:Soccer practice (indoor)\r\n\
         DTSTART;TZID=America/Chicago:20261203T180000\r\nDTEND;TZID=America/Chicago:20261203T193000\r\n\
         END:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:assembly@lincoln.test\r\nSUMMARY:Winter assembly\r\nSTATUS:CANCELLED\r\n\
         DTSTART:20261204T150000Z\r\nDURATION:PT1H\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:bake-sale@lincoln.test\r\nSUMMARY:Bake sale\r\n\
         DTSTART:20261205T100000\r\nDTEND:20261205T130000\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:spring-fair@lincoln.test\r\nSUMMARY:Spring fair\r\n\
         DTSTART;VALUE=DATE:20260418\r\nEND:VEVENT\r\n\
         END:VCALENDAR\r\n"
    )
}

/// The school's feed: version `v`, with an ETag, answering 304 to a request that has it already.
fn school_feed(version: Arc<AtomicU32>) -> MockHttp {
    MockHttp::start(move |req: &Request| {
        let v = version.load(Ordering::SeqCst);
        let etag = format!("\"lincoln-v{v}\"");
        if req.method != "GET" || req.path != "/lincoln/school.ics" {
            return Response::text(404, "Not Found");
        }
        if req.header("if-none-match") == Some(etag.as_str()) {
            return Response::new(304, "text/calendar", Vec::new()).with("ETag", etag);
        }
        Response::new(200, "text/calendar; charset=utf-8", school_ics(v)).with("ETag", etag)
    })
}

const CLUB_PASSWORD: &str = "kick-off-2026";

/// The soccer club's CalDAV calendar, which asks for the Riveras' user name and password.
fn club_caldav() -> MockHttp {
    MockHttp::start(|req: &Request| {
        if req.header("authorization") != Some(basic_auth("riveras", CLUB_PASSWORD).as_str()) {
            return Response::text(401, "Unauthorized")
                .with("WWW-Authenticate", "Basic realm=\"club\"");
        }
        if req.method != "REPORT" || req.header("depth") != Some("1") {
            return Response::text(405, "Method Not Allowed");
        }
        let body = String::from_utf8_lossy(&req.body);
        if !body.contains("calendar-query") || !body.contains("time-range") {
            return Response::text(400, "Bad Request");
        }
        Response::new(
            207,
            "application/xml; charset=utf-8",
            r#"<?xml version="1.0" encoding="utf-8"?>
<d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav">
 <d:response><d:href>/club/riveras/game-1.ics</d:href><d:propstat><d:prop>
  <d:getetag>"g1"</d:getetag>
  <cal:calendar-data>BEGIN:VCALENDAR&#13;
VERSION:2.0&#13;
BEGIN:VEVENT&#13;
UID:game-1@club.test&#13;
SUMMARY:Game vs. Tigers &amp; Lions&#13;
DTSTART:20261205T150000Z&#13;
DTEND:20261205T163000Z&#13;
LOCATION:Riverside Field&#13;
END:VEVENT&#13;
END:VCALENDAR&#13;
</cal:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
 <d:response><d:href>/club/riveras/tournament.ics</d:href><d:propstat><d:prop>
  <d:getetag>"t1"</d:getetag>
  <cal:calendar-data><![CDATA[BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:tournament@club.test
SUMMARY:Winter tournament <all day>
DTSTART;VALUE=DATE:20270116
DTEND;VALUE=DATE:20270118
END:VEVENT
END:VCALENDAR
]]></cal:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
</d:multistatus>"#,
        )
    })
}

fn feeds_toml(writes: bool, school: &str, club: &str) -> String {
    format!(
        r#"
[writes]
calendars = {writes}

[[calendars]]
name = "School"
url = "{school}/lincoln/school.ics"
kind = "ics"
interval_secs = 3600

[[calendars]]
name = "Soccer club"
url = "{club}/club/riveras/"
kind = "caldav"
username = "riveras"
password_file = "club.password"
interval_secs = 3600
"#
    )
}

fn write_password(hub: &Hub) {
    let path = hub.data_dir.join("club.password");
    std::fs::write(&path, format!("{CLUB_PASSWORD}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
}

fn calendar<'a>(h: &'a homefellow_node::supervisor::NodeHealth, name: &str) -> &'a CalendarHealth {
    h.connectors
        .calendars
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no calendar {name}: {:#?}", h.connectors))
}

/// Asks the hub to read every feed now and waits until it has.
fn read_now(hub: &RunningHub) {
    let feeds = hub.feeds().unwrap();
    let ask = feeds.refresh_now();
    let deadline = Instant::now() + Duration::from_secs(60);
    while feeds.read_through() < ask {
        assert!(Instant::now() < deadline, "the feeds weren't read");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_first_read(hub: &RunningHub) {
    let feeds = hub.feeds().unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while feeds.read_through() < 1 {
        assert!(Instant::now() < deadline, "the feeds weren't read at start");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn log_count(hub: &RunningHub) -> i64 {
    hub.ctx
        .read(|s| {
            Ok(s.query(r#"SELECT COUNT(*) FROM "log""#, &[])
                .unwrap()
                .first()
                .and_then(|r| r.first().cloned()))
        })
        .unwrap()
        .and_then(|v| match v {
            Value::Number(n) => Some(n),
            _ => None,
        })
        .unwrap()
}

/// The events a device holds: title, status and start, by title.
fn events(d: &Device) -> Vec<(String, String, String)> {
    let mut out: Vec<(String, String, String)> = d
        .store()
        .rows("event", false)
        .unwrap()
        .iter()
        .map(|r| {
            let text = |c: &str| r.get(c).as_text().unwrap_or_default().to_owned();
            (text("title"), text("status"), text("starts"))
        })
        .collect();
    out.sort();
    out
}

fn has(events: &[(String, String, String)], title: &str) -> bool {
    events.iter().any(|(t, _, _)| t == title)
}

/// Keeps Jo's phone in step until `f` holds of the events it has (the hub sends between its ticks).
fn jo_until(jo: &mut Device, what: &str, f: impl Fn(&[(String, String, String)]) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        jo.sync().unwrap();
        let ev = events(jo);
        if f(&ev) {
            return;
        }
        assert!(Instant::now() < deadline, "{what}: Jo's phone has {ev:#?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn the_hub_writes_school_and_club_calendars_into_the_household_and_a_phone_gets_them() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let (mut jo, _) = joined_phone(&w, &mut sam, "jo", true);
    let version = Arc::new(AtomicU32::new(1));
    let school = school_feed(version.clone());
    let club = club_caldav();
    write_password(&hub);
    let cfg = hub_config(&hub.data_dir, &feeds_toml(true, &school.url(), &club.url()));
    let running = RunningHub::start(&w, hub, &cfg);
    wait_first_read(&running);
    // The hub's own [writes] calendars is on, but no grown-up has let it write calendars yet: both feeds are
    // read, and nothing is written.
    running.wait_for(60, |h| {
        h.connectors.calendars.len() == 2
            && h.connectors
                .calendars
                .iter()
                .all(|c| c.waiting_for_grown_up && c.events > 0)
    });
    assert!(running
        .health
        .snapshot()
        .connectors
        .calendars
        .iter()
        .all(|c| c.entries == 0 && c.last_written_at.is_none()));
    // Sam lets it, from his phone; the next read writes both.
    sam_lets_the_hub(
        &mut sam,
        &running,
        NodeSettingsChange {
            write_calendars: Some(true),
            ..Default::default()
        },
    );
    read_now(&running);
    running.wait_for(60, |h| {
        h.connectors.calendars.len() == 2 && h.connectors.calendars.iter().all(|c| c.entries > 0)
    });
    let h = running.health.snapshot();
    let s = calendar(&h, "School");
    assert_eq!(s.kind, "ics");
    assert!(s.writes);
    assert!(!s.waiting_for_grown_up);
    assert_eq!(s.last_error, None);
    assert_eq!(s.events, 6, "everything but last spring's fair");
    assert!(s.last_written_at.is_some());
    let c = calendar(&h, "Soccer club");
    assert_eq!(c.kind, "caldav");
    assert_eq!(c.events, 2);
    // Never the feed's address or its password in what the hub says.
    let status = serde_json::to_string(&h).unwrap();
    assert!(!status.contains("/lincoln/school.ics") && !status.contains(CLUB_PASSWORD));

    // Jo's phone, keeping in step, has every event, on calendars named as the hub's node.toml says.
    jo_until(&mut jo, "first read", |ev| {
        has(ev, "Soccer practice") && has(ev, "Game vs. Tigers & Lions")
    });
    let ev = events(&jo);
    for title in [
        "Thanksgiving break",
        "Winter break",
        "Back to school night",
        "Soccer practice",
        "Winter assembly",
        "Bake sale",
        "Game vs. Tigers & Lions",
        "Winter tournament <all day>",
    ] {
        assert!(has(&ev, title), "{title} missing from {ev:#?}");
    }
    assert!(!has(&ev, "Spring fair"), "before the days read");
    let assembly = ev.iter().find(|e| e.0 == "Winter assembly").unwrap();
    assert_eq!(assembly.1, "cancelled");
    let soccer = ev.iter().find(|e| e.0 == "Soccer practice").unwrap();
    assert_eq!(soccer.2, "2026-12-01T17:00");
    let mut calendars: Vec<String> = jo
        .store()
        .rows("calendar", false)
        .unwrap()
        .iter()
        .filter_map(|r| r.get("name").as_text().map(str::to_owned))
        .collect();
    calendars.sort();
    assert_eq!(calendars, vec!["School", "Soccer club"]);
    let account = jo.store().rows("calendar", false).unwrap()[0]
        .get("account")
        .as_text()
        .map(str::to_owned);
    assert_eq!(account.as_deref(), Some("Home hub"));
    // The repeating practice came with its rule and its skipped and moved occurrences, for the core to work out.
    let practice = jo
        .store()
        .rows("event", false)
        .unwrap()
        .into_iter()
        .find(|r| r.get("title").as_text() == Some("Soccer practice"))
        .unwrap();
    assert_eq!(
        practice.get("repeats").as_text(),
        Some("FREQ=WEEKLY;BYDAY=TU,TH;UNTIL=20270301T000000Z")
    );
    assert_eq!(practice.get("time_zone").as_text(), Some("America/Chicago"));
    let changes = jo.store().rows("event_change", false).unwrap();
    assert!(
        changes.len() >= 2,
        "a skipped and a moved occurrence: {changes:#?}"
    );

    // The club asked for a password, and got it.
    let asked = club.requests();
    assert!(asked
        .iter()
        .all(|r| r.header("authorization") == Some(basic_auth("riveras", CLUB_PASSWORD).as_str())));

    // Read again with nothing changed: no entries, no new log, and the school's feed answered 304.
    let entries = |h: &homefellow_node::supervisor::NodeHealth| {
        (
            calendar(h, "School").entries,
            calendar(h, "Soccer club").entries,
        )
    };
    let before = entries(&running.health.snapshot());
    let logged = log_count(&running);
    read_now(&running);
    read_now(&running);
    assert_eq!(entries(&running.health.snapshot()), before);
    assert_eq!(
        log_count(&running),
        logged,
        "an unchanged feed writes nothing"
    );
    let gets: Vec<Request> = school.requests();
    assert!(gets.len() >= 3);
    assert_eq!(gets[0].header("if-none-match"), None);
    assert!(gets[1..]
        .iter()
        .all(|r| r.header("if-none-match") == Some("\"lincoln-v1\"")));

    // The school changes its calendar: winter break is gone, back-to-school night moves a week on.
    version.store(2, Ordering::SeqCst);
    read_now(&running);
    let after = entries(&running.health.snapshot());
    assert!(after.0 > before.0, "the change was written");
    assert_eq!(after.1, before.1, "the club's calendar didn't change");
    jo_until(&mut jo, "the change", |ev| {
        ev.iter()
            .any(|(t, s, _)| t == "Winter break" && s == "gone_from_its_calendar")
            && ev
                .iter()
                .any(|(t, _, at)| t == "Back to school night" && at.starts_with("2026-12-10"))
    });
    let h = running.health.snapshot();
    assert_eq!(calendar(&h, "School").events, 5);
    running.stop();
}

#[test]
fn with_calendar_writes_off_the_hub_reads_but_writes_nothing() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let school = school_feed(Arc::new(AtomicU32::new(1)));
    let club = club_caldav();
    write_password(&hub);
    let cfg = hub_config(
        &hub.data_dir,
        &feeds_toml(false, &school.url(), &club.url()),
    );
    assert!(!cfg.writes.calendars);
    let running = RunningHub::start(&w, hub, &cfg);
    let logged = log_count(&running);
    wait_first_read(&running);
    read_now(&running);
    let h = running.health.snapshot();
    for (name, events) in [("School", 6), ("Soccer club", 2)] {
        let c = calendar(&h, name);
        assert!(!c.writes);
        assert_eq!(c.events, events, "{name}");
        assert_eq!(c.entries, 0, "{name}");
        assert_eq!(c.last_written_at, None);
        assert_eq!(c.last_error, None);
        assert!(c.last_ok_at.is_some());
    }
    assert_eq!(log_count(&running), logged, "nothing was written");
    let hub_device = running.stop();
    assert!(events(&hub_device).is_empty());
    sam.sync().unwrap();
    assert!(events(&sam).is_empty());
}

#[test]
fn a_hub_a_grown_up_says_isnt_the_home_hub_writes_nothing_through_its_api_or_feeds() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let version = Arc::new(AtomicU32::new(1));
    let school = school_feed(version.clone());
    let (token, hash) = homefellow_node::api::new_token();
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            r#"
[writes]
calendars = true
lists = true

[[calendars]]
name = "School"
url = "{}/lincoln/school.ics"
interval_secs = 3600

[[api_tokens]]
name = "home-assistant"
hash = "{hash}"
scopes = ["write:lists"]
"#,
            school.url()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    wait_first_read(&running);
    let add = |text: &str| {
        call(
            "POST",
            &format!("{}/api/v1/lists/groceries/items", running.url()),
            &[
                ("Authorization", format!("Bearer {}", token.as_str())),
                ("Content-Type", "application/json".to_owned()),
            ],
            Some(serde_json::to_vec(&serde_json::json!({ "text": text })).unwrap()),
        )
    };
    // Sam lets the home hub write lists and calendars: both go through.
    sam_lets_the_hub(
        &mut sam,
        &running,
        NodeSettingsChange {
            write_lists: Some(true),
            write_calendars: Some(true),
            ..Default::default()
        },
    );
    read_now(&running);
    running.wait_for(60, |h| calendar(h, "School").entries > 0);
    assert_eq!(add("Milk").status, 201);

    // Sam's phone says it isn't the household's home hub any more.
    let me = homefellow_protocol::RowId::from_bytes(*running.ctx.device_id().unwrap().as_bytes());
    sam.store_mut()
        .set_node_settings(
            &homefellow_core::Who::person(sam_id()),
            &me,
            &NodeSettingsChange {
                node: Some(false),
                ..Default::default()
            },
            &homefellow_core::SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    running.wait_for(20, |h| !h.connectors.writes.node);
    let written = calendar(&running.health.snapshot(), "School").entries;
    sam.sync().unwrap();
    let before = events(&sam);

    // Its own [writes] still says yes and the token is still allowed, but the API writes nothing: it fails closed.
    let refused = add("Eggs");
    assert_eq!(refused.status, 403);
    assert!(
        String::from_utf8_lossy(&refused.body).contains("home hub"),
        "{}",
        String::from_utf8_lossy(&refused.body)
    );
    // Nor do its calendar feeds: a changed feed is read, and waits.
    version.store(2, Ordering::SeqCst);
    read_now(&running);
    let h = running.health.snapshot();
    let s = calendar(&h, "School");
    assert!(s.waiting_for_grown_up, "{s:?}");
    assert_eq!(s.entries, written, "nothing more written");
    assert_eq!(s.last_error, None);
    let hub_device = running.stop();
    assert!(!hub_device
        .store()
        .list(&homefellow_core::family_lists::groceries_id())
        .unwrap()
        .unwrap()
        .to_get
        .iter()
        .any(|i| i.text == "Eggs"));
    sam.sync().unwrap();
    assert_eq!(
        events(&sam),
        before,
        "winter break is still there; nothing moved"
    );
}

#[test]
fn a_feed_that_fails_says_why_and_the_hub_goes_on() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    let hub = joined_hub(&w, &mut sam, "hub");
    let broken = MockHttp::start(|req: &Request| match req.path.as_str() {
        "/down.ics" => Response::text(500, "Internal Server Error"),
        "/page.ics" => Response::new(200, "text/html", "<html><body>Sign in</body></html>"),
        "/gone.ics" => Response::text(404, "Not Found"),
        _ => Response::text(401, "Unauthorized"),
    });
    let base = broken.url();
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            r#"
[writes]
calendars = true

[[calendars]]
name = "Down"
url = "{base}/down.ics"

[[calendars]]
name = "Page"
url = "{base}/page.ics"

[[calendars]]
name = "Gone"
url = "{base}/gone.ics"

[[calendars]]
name = "Locked"
url = "{base}/club/"
kind = "caldav"
"#
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    wait_first_read(&running);
    let h = running.health.snapshot();
    let error = |name: &str| calendar(&h, name).last_error.clone().unwrap_or_default();
    assert!(error("Down").contains("HTTP 500"), "{}", error("Down"));
    assert!(
        error("Page").contains("isn't a calendar"),
        "{}",
        error("Page")
    );
    assert!(error("Gone").contains("check its url"), "{}", error("Gone"));
    assert!(
        error("Locked").contains("username and password_file"),
        "{}",
        error("Locked")
    );
    for c in &h.connectors.calendars {
        assert_eq!(c.entries, 0);
        assert_eq!(c.last_ok_at, None);
        assert!(c.last_read_at.is_some());
        assert!(!c.last_error.as_deref().unwrap_or_default().contains(&base));
    }
    // The hub keeps going, and reads again when asked.
    read_now(&running);
    assert_eq!(
        running.health.snapshot().state,
        homefellow_node::supervisor::NodeState::Member
    );
    running.stop();
}
