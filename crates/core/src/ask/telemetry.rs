//! Ask's log of where the time went, for measuring on a phone: one JSON line per model call (and the app's lines at
//! the start and end of each question), in a small file beside the models that the person can share from Settings.
//! Counts and timings only: never a question, an answer or a name from the household.

use std::io::Write;
use std::path::Path;

use serde_json::{json, Map, Value as Json};

/// The file's name, in the folder above the models.
pub const LOG_FILE: &str = "ask-log.jsonl";
/// The most the log holds; past it, the older half goes.
const MAX_LOG: u64 = 256 * 1024;
/// The longest a line the app adds may be, and the longest any text value in it.
const MAX_NOTE: usize = 2048;
const MAX_TEXT: usize = 64;

/// One model call, as measured: the parts every model has, and the device's own report when it ran on the phone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallLog {
    /// "device" or "address".
    pub runs: &'static str,
    pub model: String,
    pub file_bytes: Option<u64>,
    pub millis: u64,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    /// "lookups", "answer", "cut_off", or the error's code.
    pub ended: String,
    /// The device's report, as JSON.
    pub device: Option<Json>,
}

impl CallLog {
    fn json(&self, chat: &str) -> Json {
        let mut m = Map::new();
        m.insert("kind".into(), json!("call"));
        m.insert("chat".into(), json!(short(chat)));
        m.insert("runs".into(), json!(self.runs));
        m.insert("model".into(), json!(self.model));
        if let Some(b) = self.file_bytes {
            m.insert("file_bytes".into(), json!(b));
        }
        m.insert("ms".into(), json!(self.millis));
        m.insert("in".into(), json!(self.input_tokens));
        m.insert("out".into(), json!(self.output_tokens));
        m.insert("ended".into(), json!(self.ended));
        if let Some(d) = &self.device {
            m.insert("device".into(), d.clone());
        }
        Json::Object(m)
    }
}

/// A chat's id cut short: enough to tell one question's calls from another's.
fn short(chat: &str) -> String {
    chat.chars().take(8).collect()
}

/// Seconds since 1970, to the millisecond.
fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Adds a line to the log in `folder`, keeping it small. A log that can't be written is no reason to fail a question.
pub(super) fn append(folder: &Path, mut line: Json) {
    if let Json::Object(m) = &mut line {
        m.insert("t".into(), json!((now() * 1000.0).round() / 1000.0));
    }
    let path = folder.join(LOG_FILE);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let keep: Vec<&str> = text.lines().collect();
            let half = &keep[keep.len() / 2..];
            let _ = std::fs::write(&path, half.join("\n") + "\n");
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(f, "{line}");
    }
}

/// A question's line, as it ends: counts only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct QuestionLog {
    pub calls: usize,
    /// Lookups asked for, repeats included.
    pub lookups: usize,
    /// An answer ran past the token limit (or wouldn't stop) and was asked for again.
    pub hit_limit: bool,
    /// Lines the answer said again, dropped from it.
    pub repeated_lines_dropped: usize,
    pub ending: String,
}

/// A question's line.
pub(super) fn question(folder: &Path, chat: &str, q: &QuestionLog) {
    append(
        folder,
        json!({"kind": "question", "chat": short(chat), "calls": q.calls, "lookups": q.lookups, "hit_limit": q.hit_limit,
               "repeated_lines_dropped": q.repeated_lines_dropped, "ending": q.ending}),
    );
}

/// A model call's line.
pub(super) fn call(folder: &Path, chat: &str, call: &CallLog) {
    append(folder, call.json(chat));
}

/// A line from the app (the phone's model and memory, Low Power Mode, its temperature, a question's start or end):
/// kept only if it's an object of numbers, flags and short words, so nothing the family wrote can get in.
pub fn note(folder: &Path, note: &Json) -> bool {
    let Json::Object(m) = note else { return false };
    if note.to_string().len() > MAX_NOTE {
        return false;
    }
    let plain = m.values().all(|v| match v {
        Json::Null | Json::Bool(_) | Json::Number(_) => true,
        Json::String(s) => s.chars().count() <= MAX_TEXT,
        _ => false,
    });
    if !plain {
        return false;
    }
    let mut line = m.clone();
    line.insert("kind".into(), json!("app"));
    append(folder, Json::Object(line));
    true
}

/// One line under an answer, for "Show Ask's timings": the calls, the time, and for the device the load, the prompt
/// read and the tokens written. Empty with no calls.
pub(super) fn summary(calls: &[CallLog]) -> String {
    if calls.is_empty() {
        return String::new();
    }
    let total: u64 = calls.iter().map(|c| c.millis).sum();
    let mut parts = vec![format!(
        "{} call{}, {:.1} s",
        calls.len(),
        if calls.len() == 1 { "" } else { "s" },
        total as f64 / 1000.0
    )];
    let num = |d: &Json, k: &str| d.get(k).and_then(Json::as_f64).unwrap_or(0.0);
    let devices: Vec<&Json> = calls.iter().filter_map(|c| c.device.as_ref()).collect();
    if devices.is_empty() {
        let input: i64 = calls.iter().filter_map(|c| c.input_tokens).sum();
        let output: i64 = calls.iter().filter_map(|c| c.output_tokens).sum();
        parts.push(format!("{input} tokens read, {output} written"));
    } else {
        if let Some(start) = devices
            .iter()
            .find_map(|d| d.get("backend_start_ms").and_then(Json::as_f64))
        {
            parts.push(format!("start {:.1} s", start / 1000.0));
        }
        if let Some(load) = devices
            .iter()
            .find_map(|d| d.get("load_ms").and_then(Json::as_f64))
        {
            parts.push(format!("load {:.1} s", load / 1000.0));
        }
        let (prompt, evaluated, prompt_ms) = devices.iter().fold((0.0, 0.0, 0.0), |a, d| {
            (
                a.0 + num(d, "prompt_tokens"),
                a.1 + num(d, "evaluated_tokens"),
                a.2 + num(d, "prompt_ms"),
            )
        });
        parts.push(format!(
            "read {evaluated:.0} of {prompt:.0} tokens in {:.1} s",
            prompt_ms / 1000.0
        ));
        let (thinking, visible, gen_ms, generated) =
            devices.iter().fold((0.0, 0.0, 0.0, 0.0), |a, d| {
                (
                    a.0 + num(d, "thinking_tokens"),
                    a.1 + num(d, "visible_tokens"),
                    a.2 + num(d, "generation_ms"),
                    a.3 + num(d, "generated_tokens"),
                )
            });
        let rate = if gen_ms > 0.0 {
            generated / (gen_ms / 1000.0)
        } else {
            0.0
        };
        parts.push(format!(
            "wrote {thinking:.0} thinking + {visible:.0} tokens at {rate:.0}/s"
        ));
        if let Some(gpu) = devices
            .first()
            .and_then(|d| d.get("gpu").and_then(Json::as_str))
        {
            parts.push(gpu.to_owned());
        }
    }
    let ends: Vec<&str> = calls.iter().map(|c| c.ended.as_str()).collect();
    parts.push(ends.join(" → "));
    parts.join(" · ")
}

#[cfg(any(target_os = "ios", feature = "local-model"))]
/// The device's report as JSON, with its rates worked out.
pub(super) fn device_json(r: &oi_kit_providers::local_inference::probe::CallReport) -> Json {
    let rate = |n: u32, ms: f64| {
        if ms > 0.0 {
            (f64::from(n) / (ms / 1000.0) * 10.0).round() / 10.0
        } else {
            0.0
        }
    };
    let gpu = if r.devices.iter().any(|d| !d.starts_with("CPU"))
        && r.gpu_offload
        && r.gpu_layers_asked != Some(0)
    {
        "GPU"
    } else {
        "CPU only"
    };
    json!({
        "was_loaded": r.was_loaded,
        "load_ms": r.load_ms,
        "backend_start_ms": r.backend_start_ms,
        "memory_before_load": r.memory_before_load,
        "memory_after_load": r.memory_after_load,
        "gpu": gpu,
        "gpu_layers_asked": r.gpu_layers_asked.map_or_else(|| "all (default)".to_owned(), |n| n.to_string()),
        "model_layers": r.model_layers,
        "gpu_offload": r.gpu_offload,
        "devices": r.devices,
        "threads": r.threads,
        "threads_batch": r.threads_batch,
        "context": r.context,
        "batch": r.batch,
        "prompt_tokens": r.prompt_tokens,
        "evaluated_tokens": r.evaluated_tokens,
        "reused_tokens": r.reused_tokens,
        "kept_bytes": r.kept_bytes,
        "prompt_ms": (r.prompt_ms * 10.0).round() / 10.0,
        "prompt_per_s": rate(r.evaluated_tokens, r.prompt_ms),
        "generated_tokens": r.generated_tokens,
        "thinking_tokens": r.thinking_tokens,
        "thinking_capped": r.thinking_capped,
        "visible_tokens": r.visible_tokens,
        "generation_ms": (r.generation_ms * 10.0).round() / 10.0,
        "generation_per_s": rate(r.generated_tokens, r.generation_ms),
        "first_token_ms": r.first_token_ms.map(|t| (t * 10.0).round() / 10.0),
        "end": r.end,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_keeps_counts_and_refuses_words() {
        let d = tempfile::tempdir().unwrap();
        assert!(note(
            d.path(),
            &json!({"phase": "question_start", "thermal": "nominal", "memory_available": 2_900_000_000_u64, "low_power": false})
        ));
        // A long text (a question, an answer) isn't taken; nor anything that isn't flat.
        assert!(!note(
            d.path(),
            &json!({"question": "When is Nora's dentist appointment and what do I need to bring along with me?"})
        ));
        assert!(!note(d.path(), &json!({"words": ["a", "b"]})));
        assert!(!note(d.path(), &json!("just text")));
        let c = CallLog {
            runs: "address",
            model: "m".into(),
            millis: 3500,
            input_tokens: Some(1700),
            output_tokens: Some(30),
            ended: "answer".into(),
            ..CallLog::default()
        };
        call(d.path(), "abcdefghijk", &c);
        let text = std::fs::read_to_string(d.path().join(LOG_FILE)).unwrap();
        let lines: Vec<Json> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["kind"], "app");
        assert_eq!(lines[1]["chat"], "abcdefgh");
        assert!(lines[1]["t"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn the_log_stays_small() {
        let d = tempfile::tempdir().unwrap();
        for _ in 0..6000 {
            note(
                d.path(),
                &json!({"phase": "question_start", "padding": "x".repeat(40)}),
            );
        }
        assert!(std::fs::metadata(d.path().join(LOG_FILE)).unwrap().len() <= MAX_LOG + 1024);
    }

    #[test]
    fn a_summary_for_the_device_says_where_the_time_went() {
        let device = json!({"load_ms": 3100.0, "prompt_tokens": 1800, "evaluated_tokens": 1800, "prompt_ms": 6400.0,
                            "thinking_tokens": 400, "visible_tokens": 12, "generation_ms": 20000.0, "generated_tokens": 412, "gpu": "GPU"});
        let c = CallLog {
            runs: "device",
            millis: 30000,
            ended: "lookups".into(),
            device: Some(device),
            ..CallLog::default()
        };
        let s = summary(&[
            c.clone(),
            CallLog {
                ended: "answer".into(),
                ..c
            },
        ]);
        assert!(
            s.starts_with("2 calls, 60.0 s · load 3.1 s · read 3600 of 3600 tokens in 12.8 s"),
            "{s}"
        );
        assert!(s.ends_with("GPU · lookups → answer"), "{s}");
    }
}
