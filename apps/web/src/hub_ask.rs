//! Ask on the temporary home hub. Only the in-process model worker replaces
//! the node's model service. Start and poll cross the same signed, sealed
//! HubLink as on a phone. Neither side appends to a personal Ask archive.
use crate::{args::Args, error::Failure, hub::ADDRESS};
use homefellow_core::{
    ask::{self, hub},
    lookups::LOOKUPS,
    Device, HubAskJob, HubAskStatus, Store, MAX_HUB_ASK_HISTORY, MAX_HUB_ASK_TURN_CHARS,
};
use homefellow_protocol::{DeviceId, FullDate, Moment, RowId};
use serde::Deserialize;
use serde_json::{json, Value as Json};
use std::{collections::VecDeque, sync::Mutex};

pub(super) const PATH: &str = "/api/v1/ask/jobs";
// crates/node/src/ask.rs. Jobs live only for this preview session.
const WAITING_PER_DEVICE: usize = 4;
const MAX_ANSWER_BYTES: usize = 32 * 1024;
const KEPT: usize = 64;

#[derive(Deserialize)]
struct Turn {
    question: String,
    answer: String,
}
#[derive(Deserialize)]
struct Asked {
    today: String,
    question: String,
    history: Vec<Turn>,
}

pub(super) fn client(
    device: &Device,
    node: DeviceId,
    today: FullDate,
    a: &Args,
) -> Result<Json, Failure> {
    let job = if a.text("read")? == "start" {
        let history: Vec<Turn> = a.json("history")?;
        let clip = |s: String| s.chars().take(MAX_HUB_ASK_TURN_CHARS).collect();
        let turns = history
            .into_iter()
            .map(|t| (clip(t.question), clip(t.answer)))
            .collect::<Vec<_>>();
        device.hub_ask_start(ADDRESS, &node, &a.text("question")?, Some(today), &turns)?
    } else {
        device.hub_ask_poll(ADDRESS, &node, &a.text("job_id")?)?
    };
    Ok(json!(job))
}

struct Job {
    node: DeviceId,
    sender: DeviceId,
    // Local demo metadata, kept outside the signed request and response.
    // A return to the personal layout cannot reopen the previous UI's job.
    access: String,
    started: Moment,
    today: FullDate,
    question: String,
    calls: usize,
    reply: HubAskJob,
}
impl Job {
    fn matches(&self, node: DeviceId, sender: DeviceId, access: &str, id: &str) -> bool {
        self.node == node
            && self.sender == sender
            && self.access == access
            && self.reply.job_id == id
    }

    fn finish(&mut self, status: HubAskStatus, answer: Option<String>, code: Option<&str>) {
        self.question.clear();
        self.reply.status = status;
        self.reply.answer = answer;
        self.reply.error_code = code.map(str::to_owned);
        self.reply.finished_at = Some(Moment::now().to_text());
    }

    fn expire(&mut self) {
        if self.reply.status == HubAskStatus::Running
            && Moment::now().as_millis() - self.started.as_millis() >= 15 * 60 * 1000
        {
            self.finish(HubAskStatus::Failed, None, Some("ask_too_slow"));
        }
    }
}

#[derive(Default)]
pub(super) struct Jobs(Mutex<VecDeque<Job>>);
impl Jobs {
    // Called by LocalHub only after authenticating the device and opening
    // the body. A sender can neither read nor advance another sender's job.
    pub(super) fn start(
        &self,
        node: DeviceId,
        sender: DeviceId,
        access: &str,
        bytes: &[u8],
    ) -> Option<Vec<u8>> {
        let asked: Asked = serde_json::from_slice(bytes).ok()?;
        let today = FullDate::parse(&asked.today).ok()?;
        let question = asked.question.trim();
        let long = |s: &str| s.chars().count() > MAX_HUB_ASK_TURN_CHARS;
        if question.is_empty()
            || question.chars().count() > ask::MAX_QUESTION
            || asked.history.len() > MAX_HUB_ASK_HISTORY
            || asked
                .history
                .iter()
                .any(|t| long(&t.question) || long(&t.answer))
        {
            return None;
        }
        let mut jobs = self.0.lock().ok()?;
        jobs.retain(|job| job.sender != sender || job.access == access);
        jobs.iter_mut().for_each(Job::expire);
        if jobs
            .iter()
            .filter(|j| j.sender == sender && j.reply.status == HubAskStatus::Running)
            .count()
            >= WAITING_PER_DEVICE
        {
            return None;
        }
        if jobs.len() >= KEPT {
            let done = jobs
                .iter()
                .position(|j| j.reply.status != HubAskStatus::Running)?;
            jobs.remove(done);
        }
        let turns: Vec<_> = asked
            .history
            .into_iter()
            .map(|t| (t.question, t.answer))
            .collect();
        let started = Moment::now();
        let reply = HubAskJob {
            job_id: RowId::random().to_text(),
            status: HubAskStatus::Running,
            answer: None,
            tools_used: vec![],
            error: None,
            error_code: None,
            created_at: Some(started.to_text()),
            finished_at: None,
        };
        let response = serde_json::to_vec(&reply).ok()?;
        jobs.push_back(Job {
            node,
            sender,
            access: access.to_owned(),
            started,
            today,
            question: hub::question(question, &turns),
            calls: 0,
            reply,
        });
        Some(response)
    }

    pub(super) fn poll(
        &self,
        node: DeviceId,
        sender: DeviceId,
        access: &str,
        id: &str,
    ) -> Option<Vec<u8>> {
        let mut jobs = self.0.lock().ok()?;
        let job = jobs
            .iter_mut()
            .find(|j| j.matches(node, sender, access, id))?;
        job.expire();
        serde_json::to_vec(&job.reply).ok()
    }

    // Only the opted-in model runs here. Lookups always read the hub's own
    // synced copy, with the day, device and history accepted at start.
    pub(super) fn run(
        &self,
        node: DeviceId,
        sender: DeviceId,
        access: &str,
        store: &Store,
        a: &Args,
    ) -> Result<Json, Failure> {
        let unavailable = || Failure::arg("No such question waiting on this hub.");
        let id = a.text("job_id")?;
        let mut jobs = self.0.lock().map_err(|_| unavailable())?;
        let job = jobs
            .iter_mut()
            .find(|j| j.matches(node, sender, access, &id))
            .ok_or_else(unavailable)?;
        job.expire();
        if job.reply.status != HubAskStatus::Running {
            return Err(unavailable());
        }
        match a.text("read")?.as_str() {
            "prepare" => {
                let person_device = RowId::from_bytes(*sender.as_bytes());
                let system = hub::guidance(store, job.today, &person_device)?;
                return Ok(json!({
                    "system": system, "tools": hub::tools(), "question": job.question,
                    "max_calls": ask::MAX_MODEL_CALLS, "max_lookups": ask::MAX_LOOKUPS,
                    "max_per_round": ask::MAX_CALLS_PER_ROUND,
                }));
            }
            "lookup" => {
                let name = a.text("name")?;
                let args = a
                    .raw("arguments")
                    .filter(|v| v.is_object())
                    .ok_or_else(unavailable)?;
                if job.calls >= ask::MAX_LOOKUPS || !LOOKUPS.iter().any(|l| l.name == name) {
                    return Err(Failure::arg(
                        "The home hub can only look up household records.",
                    ));
                }
                job.calls += 1;
                let result = store.lookup(&name, args, job.today, &store.calendar_events())?;
                if !job.reply.tools_used.contains(&name) {
                    job.reply.tools_used.push(name);
                }
                return Ok(json!({"text":result.to_text()}));
            }
            "answer" => {
                let mut answer = a.text("answer")?;
                if answer.trim().is_empty() {
                    return Err(unavailable());
                }
                if answer.len() > MAX_ANSWER_BYTES {
                    let mut at = MAX_ANSWER_BYTES;
                    while !answer.is_char_boundary(at) {
                        at -= 1;
                    }
                    answer.truncate(at);
                }
                job.finish(HubAskStatus::Done, Some(answer), None);
            }
            "failed" => job.finish(HubAskStatus::Failed, None, Some("ask_model_failed")),
            _ => return Err(unavailable()),
        }
        Ok(json!({}))
    }
}
