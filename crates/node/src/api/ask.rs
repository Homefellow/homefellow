//! Ask on the hub's routes ([`crate::ask`]), for the household's own devices, over the LAN or the tunnel alike.
//! Every request is signed by one of the household's devices, a question is sealed under the household key on its
//! way in, and every answer is sealed on its way out ([`crate::hub_auth`]); a refusal is a short plain message that
//! says nothing about the household.
//!
//! | Request | Sealed answer |
//! |---|---|
//! | `POST /api/v1/ask/jobs`, its body sealed: `{"question", "today"?, "history"?: [{question, answer}]}` | `202` and the question as the hub holds it: `{job_id, status: "running", tools_used: [], created_at, …}` |
//! | `GET /api/v1/ask/jobs/<id>` | the question: `status` `running`, `done` (with `answer` and `tools_used`) or `failed` (with `error_code` and `error`) |
//! | `GET /api/v1/ask/jobs` | `{"jobs": [...]}`: this device's questions still kept, newest first |
//!
//! A question another device asked, or one let go, is `404` to everyone but the device that asked. A family
//! screen can't ask (`403`), as on the device; a device with as many questions waiting as it may, or a hub holding
//! as many as it keeps, waits (`429`).

use homefellow_core::ask::MAX_QUESTION;
use homefellow_core::{MAX_HUB_ASK_HISTORY, MAX_HUB_ASK_TURN_CHARS};
use homefellow_protocol::hub::{open_hub_request_body, SealError, SEALED_CONTENT_TYPE};
use homefellow_protocol::{FullDate, RowId};
use serde::Deserialize;
use serde_json::json;

use super::{sealed_answer, verify_signed, ApiState, Signed};
use crate::ask::{NotTaken, Question};
use crate::http::{Request, Response};

/// What a device sends with a question, once opened.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    question: String,
    #[serde(default)]
    today: Option<String>,
    #[serde(default)]
    history: Vec<Turn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    question: String,
    answer: String,
}

/// Answers a request under `/api/v1/ask/jobs`.
pub fn route(state: &ApiState, req: &Request) -> Response {
    let Some(ask) = &state.ask else {
        return Response::error(
            404,
            "Ask isn't turned on on this hub ([ask] enabled = false)",
        );
    };
    let id = req.path.strip_prefix("/api/v1/ask/jobs/");
    match (req.method.as_str(), id) {
        ("GET", _) | ("POST", None) => {}
        (_, None) => return Response::error(405, "only GET or POST").with("Allow", "GET, POST"),
        (_, Some(_)) => return Response::error(405, "only GET").with("Allow", "GET"),
    }
    let signed = match verify_signed(state, req) {
        Ok(s) => s,
        Err(refused) => return refused,
    };
    let device = signed.verified.device;
    match id {
        None if req.method == "POST" => submit(state, req, &signed),
        None => {
            let jobs = ask.list(&device);
            sealed_answer(
                &signed,
                200,
                "application/json",
                &json_bytes(&json!({ "jobs": jobs })),
            )
        }
        Some(id) => match ask.get(&device, id) {
            Some(job) => sealed_answer(&signed, 200, "application/json", &json_bytes(&job)),
            None => Response::error(404, "there's no such question for this device"),
        },
    }
}

fn submit(state: &ApiState, req: &Request, signed: &Signed) -> Response {
    let Some(ask) = &state.ask else {
        return Response::error(404, "Ask isn't turned on on this hub");
    };
    let device = signed.verified.device;
    let shared = state.ctx.read(|s| {
        s.device_is_shared(&RowId::from_bytes(*device.as_bytes()))
            .map_err(|e| crate::NodeError::Sync(e.into()))
    });
    match shared {
        Ok(false) => {}
        Ok(true) => return Response::error(403, "Ask isn't on a family screen"),
        Err(_) => return Response::error(503, "the hub can't read the household just now"),
    }
    let sealed_kind = req
        .header("content-type")
        .and_then(|c| c.split(';').next())
        .map(str::trim);
    if sealed_kind != Some(SEALED_CONTENT_TYPE) {
        return Response::error(
            415,
            "a question is sealed under the household's key (Content-Type: application/vnd.homefellow.hub-sealed)",
        );
    }
    let opened = match open_hub_request_body(
        &signed.keys,
        &signed.hub,
        &device,
        &signed.verified.method,
        &signed.verified.target,
        &req.body,
    ) {
        Ok(o) => o,
        Err(SealError::UnknownKey(_)) => return Response::error(
            503,
            "the hub hasn't caught up with the household's newest key yet; ask again in a moment",
        ),
        Err(_) => return Response::error(400, "the question doesn't open"),
    };
    if !opened.content_type.starts_with("application/json") {
        return Response::error(400, "the question isn't JSON");
    }
    let asked: Asked = match serde_json::from_slice(&opened.body) {
        Ok(a) => a,
        Err(e) => return Response::error(400, &format!("the question isn't what's expected: {e}")),
    };
    let question = asked.question.trim();
    if question.is_empty() || question.chars().count() > MAX_QUESTION {
        return Response::error(
            400,
            &format!("a question is 1 to {MAX_QUESTION} characters"),
        );
    }
    let too_long = |t: &Turn| {
        t.question.chars().count() > MAX_HUB_ASK_TURN_CHARS
            || t.answer.chars().count() > MAX_HUB_ASK_TURN_CHARS
    };
    if asked.history.len() > MAX_HUB_ASK_HISTORY || asked.history.iter().any(too_long) {
        return Response::error(
            400,
            &format!(
                "at most {MAX_HUB_ASK_HISTORY} earlier turns, each at most {MAX_HUB_ASK_TURN_CHARS} characters"
            ),
        );
    }
    let today = match asked.today.as_deref() {
        Some(t) => match FullDate::parse(t) {
            Ok(d) => d,
            Err(_) => return Response::error(400, "today is a date, YYYY-MM-DD"),
        },
        None => match state.ctx.today() {
            Ok(d) => d,
            Err(_) => return Response::error(503, "the hub can't read the household just now"),
        },
    };
    let q = Question {
        question: question.to_owned(),
        today,
        history: asked
            .history
            .into_iter()
            .map(|t| (t.question, t.answer))
            .collect(),
    };
    match ask.submit(device, q) {
        Ok(job) => sealed_answer(signed, 202, "application/json", &json_bytes(&job)),
        Err(NotTaken::Full) => Response::error(
            429,
            "the hub is holding as many questions as it keeps; ask again in a while",
        )
        .with("Retry-After", "60"),
        Err(NotTaken::DeviceBusy) => Response::error(
            429,
            "this device has as many questions waiting as it may; wait for one to be answered",
        )
        .with("Retry-After", "30"),
    }
}

fn json_bytes(v: &impl serde::Serialize) -> Vec<u8> {
    serde_json::to_vec(v).unwrap_or_else(|_| b"{}".to_vec())
}
