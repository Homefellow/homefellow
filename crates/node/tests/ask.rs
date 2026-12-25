//! Ask on the hub, end to end: the hub running with `[ask]` in front of a stand-in OpenAI-compatible model, and
//! Sam's phone leaving "What is the Millers' address?" with it through the core's one hub client
//! (`Device::hub_ask_start`, then `hub_ask_poll` until it's answered), over the LAN and through the tunnel alike.
//! The model asks for the `address_book` tool; the hub runs it as a lookup against the Riveras' household and hands
//! back what it found; the model answers from that, and Sam's phone gets the answer word for word with the lookup
//! named. The question is sealed on its way to the hub, the answer on its way back. Jo's phone can't see Sam's
//! question, the family screen can't ask, a model that fails is said as a failure, and a question is let go once
//! it's been kept long enough.

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use homefellow_core::family_screen::DeviceSettingsChange;
use homefellow_core::{
    HubAskJob, HubAskStatus, HubProblem, NewContact, SaveOptions, SyncError, Who,
};
use homefellow_mailbox_client::HubClient;
use homefellow_node::http::Response;
use homefellow_protocol::hub::{HubAnswer, HubCall, HubLink, NoAnswer, SEALED_CONTENT_TYPE};
use homefellow_protocol::{DeviceId, RowId};
use serde_json::{json, Value};

const MODEL_KEY: &str = "riveras-model-test-key";
const QUESTION: &str = "What is the Millers' address?";
const ANSWER: &str = "The Millers live at 12 Elm Street, Springfield.";

/// A stand-in model at an OpenAI-compatible address: asked a question, it calls `address_book` for the Millers;
/// handed what that found, it answers from it. "Make it fail" makes it fail. Every call it was sent is kept.
fn model(seen: Arc<Mutex<Vec<Value>>>) -> MockHttp {
    MockHttp::start(move |r| {
        if (r.method.as_str(), r.path.as_str()) != ("POST", "/v1/chat/completions") {
            return Response::error(404, "not found");
        }
        if r.header("authorization") != Some(&format!("Bearer {MODEL_KEY}")) {
            return Response::error(401, "bad key");
        }
        let body: Value = serde_json::from_slice(&r.body).unwrap();
        seen.lock().unwrap().push(body.clone());
        let messages = body["messages"].as_array().unwrap();
        let asked = messages
            .iter()
            .find(|m| m["role"] == "user")
            .and_then(|m| m["content"].as_str())
            .unwrap_or_default();
        if asked.contains("Make it fail") {
            return Response::error(500, "the model fell over");
        }
        match messages.iter().rev().find(|m| m["role"] == "tool") {
            None => Response::json(
                200,
                &json!({"choices": [{"index": 0, "finish_reason": "tool_calls", "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{"id": "call_1", "type": "function", "function": {
                        "name": "address_book",
                        "arguments": "{\"query\":\"Millers\"}",
                    }}],
                }}]}),
            ),
            Some(found) => {
                let text = found["content"].as_str().unwrap_or_default();
                let answer = if text.contains("12 Elm Street") {
                    ANSWER
                } else {
                    "I couldn't find that in your home."
                };
                Response::json(
                    200,
                    &json!({"choices": [{"index": 0, "finish_reason": "stop", "message": {
                        "role": "assistant", "content": answer,
                    }}]}),
                )
            }
        }
    })
}

/// One request as it went: its method, content type and body.
type Sent = (String, Option<String>, Vec<u8>);

/// The phones' hub client, keeping what each request carried.
struct Spy {
    inner: HubClient,
    sent: Mutex<Vec<Sent>>,
}

impl HubLink for Spy {
    fn send(&self, call: &HubCall<'_>) -> Result<HubAnswer, NoAnswer> {
        let kind = call
            .headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case("content-type"))
            .map(|(_, v)| v.clone());
        self.sent
            .lock()
            .unwrap()
            .push((call.method.to_owned(), kind, call.body.to_vec()));
        let answer = self.inner.send(call)?;
        assert!(
            !answer.body.windows(9).any(|w| w == b"Elm Stree"),
            "every answer is sealed on its way"
        );
        Ok(answer)
    }
}

fn refused_with(e: SyncError) -> u16 {
    match e {
        SyncError::Hub(HubProblem::Refused { status, .. }) => status,
        other => panic!("not a refusal: {other:?}"),
    }
}

/// Polls until the question is no longer running.
fn answered(d: &homefellow_core::Device, url: &str, hub: &DeviceId, job: &HubAskJob) -> HubAskJob {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let now = d.hub_ask_poll(url, hub, &job.job_id).unwrap();
        assert_eq!(now.job_id, job.job_id);
        if now.status != HubAskStatus::Running {
            return now;
        }
        assert!(Instant::now() < deadline, "never answered: {now:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_question_left_with_the_hub_is_answered_by_the_households_model_with_its_lookups() {
    let w = World::new();
    let (mut sam, _) = riveras(&w);
    sam.store_mut()
        .add_contact(
            &sam_id(),
            &NewContact {
                label: "The Miller Family".into(),
                street1: Some("12 Elm Street".into()),
                city: Some("Springfield".into()),
                ..NewContact::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    let (mut jo, _) = joined_phone(&w, &mut sam, "jo", true);
    // The kitchen's family screen: the household's, shared.
    let (mut screen, _) = joined_phone(&w, &mut sam, "screen", false);
    let screen_row = RowId::from_bytes(*screen.device_id().unwrap().as_bytes());
    sam.store_mut()
        .set_device_settings(
            &Who::person(sam_id()),
            &screen_row,
            &DeviceSettingsChange {
                shared: Some(true),
                name: Some("Kitchen".into()),
                ..Default::default()
            },
            &SaveOptions::default(),
        )
        .unwrap();
    sam.sync().unwrap();
    screen.sync().unwrap();
    let hub = joined_hub(&w, &mut sam, "hub");
    jo.sync().unwrap();
    screen.set_hub_link(Arc::new(HubClient::default()));
    let spy = Arc::new(Spy {
        inner: HubClient::default(),
        sent: Mutex::new(Vec::new()),
    });
    sam.set_hub_link(spy.clone());
    jo.set_hub_link(Arc::new(HubClient::default()));

    let seen = Arc::new(Mutex::new(Vec::new()));
    let mock = model(seen.clone());
    let key_file = hub.data_dir.join("model.key");
    std::fs::write(&key_file, format!("{MODEL_KEY}\n")).unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(
        &key_file,
        std::os::unix::fs::PermissionsExt::from_mode(0o600),
    )
    .unwrap();
    let cfg = hub_config(
        &hub.data_dir,
        &format!(
            "[api]\nenabled = true\n\
             [tunnel]\nenabled = true\nrelay_urls = [\"none\"]\nbind = \"127.0.0.1:0\"\n\
             [ask]\nenabled = true\nendpoint = \"{}/v1\"\nmodel = \"riveras-test-model\"\n\
             api_key_file = \"model.key\"\njob_ttl_secs = 600\n",
            mock.url()
        ),
    );
    let running = RunningHub::start(&w, hub, &cfg);
    let hub_id = running.ctx.device_id().unwrap();

    for url in [running.url(), running.tunnel_url()] {
        seen.lock().unwrap().clear();
        let job = sam
            .hub_ask_start(&url, &hub_id, QUESTION, None, &[])
            .unwrap();
        assert_eq!(job.job_id.len(), 32, "{url}");
        assert!(job.answer.is_none());
        let done = answered(&sam, &url, &hub_id, &job);
        assert_eq!(done.status, HubAskStatus::Done, "{url}: {done:?}");
        assert_eq!(done.answer.as_deref(), Some(ANSWER), "word for word");
        assert_eq!(done.tools_used, vec!["address_book"]);
        assert!(done.finished_at.is_some());
        assert_eq!(done.error_code, None);

        // What the model was sent: Ask's guidance, the lookups as tools, the question as asked, and the address
        // book's answer from the Riveras' household.
        let calls = seen.lock().unwrap().clone();
        assert_eq!(calls.len(), 2, "{url}");
        let first = &calls[0];
        assert_eq!(first["model"], "riveras-test-model");
        assert_eq!(first["tool_choice"], "auto");
        let system = first["messages"][0]["content"].as_str().unwrap();
        assert!(system.starts_with("You are Ask, in Homefellow"), "{system}");
        assert!(system.contains("The Riveras"));
        assert!(system.contains("You're talking with Sam"));
        assert_eq!(first["messages"][1]["content"], QUESTION);
        let tools: Vec<&str> = first["tools"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["function"]["name"].as_str())
            .collect();
        assert!(tools.contains(&"address_book") && tools.contains(&"whats_on"));
        let looked_up = calls[1]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "tool")
            .unwrap();
        assert_eq!(looked_up["tool_call_id"], "call_1");
        assert!(looked_up["content"]
            .as_str()
            .unwrap()
            .contains("12 Elm Street"));

        // Jo's phone, the household's too, can't see Sam's question.
        assert_eq!(
            refused_with(jo.hub_ask_poll(&url, &hub_id, &job.job_id).unwrap_err()),
            404
        );
    }

    // The question went sealed: no word of it on the way.
    let sent = spy.sent.lock().unwrap().clone();
    let posts: Vec<_> = sent.iter().filter(|(m, _, _)| m == "POST").collect();
    assert_eq!(posts.len(), 2);
    for (_, kind, body) in posts {
        assert_eq!(kind.as_deref(), Some(SEALED_CONTENT_TYPE));
        assert!(!body.windows(7).any(|w| w == b"Millers"));
    }

    // Earlier turns go with a question, as Ask here gives them.
    seen.lock().unwrap().clear();
    let url = running.url();
    let job = sam
        .hub_ask_start(
            &url,
            &hub_id,
            "And their city?",
            Some(homefellow_protocol::FullDate::parse("2026-11-28").unwrap()),
            &[(QUESTION.to_owned(), ANSWER.to_owned())],
        )
        .unwrap();
    assert_eq!(
        answered(&sam, &url, &hub_id, &job).status,
        HubAskStatus::Done
    );
    let first = seen.lock().unwrap()[0].clone();
    let asked = first["messages"][1]["content"].as_str().unwrap();
    assert!(asked.starts_with("Earlier in this chat"), "{asked}");
    assert!(asked.ends_with("The question now: And their city?"));

    // A model that fails is said as a failure, in Ask's own code.
    let job = sam
        .hub_ask_start(&url, &hub_id, "Make it fail", None, &[])
        .unwrap();
    let failed = answered(&sam, &url, &hub_id, &job);
    assert_eq!(failed.status, HubAskStatus::Failed);
    assert_eq!(failed.error_code.as_deref(), Some("ask_model_failed"));
    assert!(failed.answer.is_none());

    // A family screen can't ask, as on the screen itself.
    assert_eq!(
        refused_with(
            screen
                .hub_ask_start(&url, &hub_id, QUESTION, None, &[])
                .unwrap_err()
        ),
        403
    );

    // A blank question isn't sent; nor is an id that isn't one.
    assert!(matches!(
        sam.hub_ask_start(&url, &hub_id, "   ", None, &[])
            .unwrap_err(),
        SyncError::Hub(HubProblem::BadQuestion)
    ));
    assert_eq!(
        refused_with(sam.hub_ask_poll(&url, &hub_id, "nope").unwrap_err()),
        404
    );
    let health = running.health.snapshot().connectors.ask.unwrap();
    assert_eq!(health.model, "riveras-test-model");
    assert_eq!((health.asked, health.answered, health.failed), (4, 3, 1));

    // Once kept as long as `job_ttl_secs`, a question and its answer are let go.
    w.advance(601_000);
    assert_eq!(
        refused_with(sam.hub_ask_poll(&url, &hub_id, &job.job_id).unwrap_err()),
        404
    );
    running.stop();
}
