//! `hf-bench`: Homefellow Family AI Benchmark CLI.
//!
//! Subcommands (default features — fast compile, zero LLM deps):
//! - `hf-bench tools`
//! - `hf-bench validate <suite-dir>`
//! - `hf-bench probe <suite-dir> --household <id> --tool <name> --args '<json>'`
//!
//! Subcommand (requires `--features agent` for OpenAI-compatible HTTP endpoints, or
//! `--features local-model` for direct on-device GGUF execution):
//! - `hf-bench run <suite-dir> --model <id> [--url <http://...>] [--gguf <path>] [--out <file>]`

mod bench;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::bench::{harness_info, load_suite, probe_household_as, tools_manifest};
use serde_json::Value as Json;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        return ExitCode::from(2);
    }
    let res = match args[0].as_str() {
        "tools" => {
            println!(
                "{}",
                serde_json::to_string_pretty(&tools_manifest()).unwrap()
            );
            Ok(())
        }
        "harness" => {
            println!("{}", serde_json::to_string_pretty(&harness_info()).unwrap());
            Ok(())
        }
        "validate" => cmd_validate(&args[1..]),
        "probe" => cmd_probe(&args[1..]),
        "run" => cmd_run(&args[1..]),
        "regrade" => cmd_regrade(&args[1..]),
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        other => Err(format!("unknown subcommand '{other}'")),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn print_usage() {
    eprintln!(
        "Usage: hf-bench <command> [args]\n\n\
         Commands:\n  \
         tools                                            List real Homefellow Ask tools (JSON)\n  \
         validate <suite-dir>                             Load all households into SQLite Store & validate suite\n  \
         probe <suite-dir> --household <id> --tool <name> --args '<json>'\n                                                   \
         Run one real Homefellow tool against a household fixture\n  \
         run <suite-dir> --model <name> (--url <addr> | --gguf <path>) [--judge-url <addr> --judge-model <name>] [--out <file>]\n                                                   \
         Run the full suite against a model with optional hybrid LLM-as-a-Judge (requires --features agent)\n  \
         regrade <suite-dir> --input <result.json> [--judge-url <addr> --judge-model <name>] [--out <file>]\n                                                   \
         Re-grade a saved result JSON deterministically or with a hybrid LLM judge (requires --features agent)"
    );
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

#[cfg(any(feature = "agent", target_os = "ios"))]
fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    let dir = args
        .first()
        .filter(|s| !s.starts_with('-'))
        .ok_or("validate requires <suite-dir>")?;
    let (_loaded, report) = load_suite(&PathBuf::from(dir))?;
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    Ok(())
}

fn cmd_probe(args: &[String]) -> Result<(), String> {
    let dir = args
        .first()
        .filter(|s| !s.starts_with('-'))
        .ok_or("probe requires <suite-dir>")?;
    let hh_id = flag(args, "--household").ok_or("probe requires --household <id>")?;
    let tool = flag(args, "--tool").ok_or("probe requires --tool <name>")?;
    let raw_args = flag(args, "--args").unwrap_or_else(|| "{}".into());
    let asking = flag(args, "--asking");
    let parsed_args: Json =
        serde_json::from_str(&raw_args).map_err(|e| format!("invalid --args JSON: {e}"))?;
    let (loaded, _) = load_suite(&PathBuf::from(dir))?;
    let fixture = loaded
        .households
        .get(&hh_id)
        .ok_or_else(|| format!("unknown household '{hh_id}'"))?;
    let out = probe_household_as(
        fixture,
        &loaded.manifest.today,
        &tool,
        &parsed_args,
        asking.as_deref(),
    )?;
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    Ok(())
}

#[cfg(not(any(feature = "agent", target_os = "ios")))]
fn cmd_run(_args: &[String]) -> Result<(), String> {
    Err("hf-bench run requires compiling with --features agent (or --features local-model for GGUF files):\n  cargo run --locked -p homefellow-core --features agent --bin hf-bench -- run ...".into())
}

#[cfg(not(any(feature = "agent", target_os = "ios")))]
fn cmd_regrade(_args: &[String]) -> Result<(), String> {
    Err("hf-bench regrade requires compiling with --features agent:\n  cargo run --locked -p homefellow-core --features agent --bin hf-bench -- regrade ...".into())
}

#[cfg(any(feature = "agent", target_os = "ios"))]
struct JudgeClient {
    rt: tokio::runtime::Runtime,
    client: oi_kit_providers::api_client::ApiClient,
    model: String,
    has_api_key: bool,
    prompt_sha256: String,
}

#[cfg(any(feature = "agent", target_os = "ios"))]
struct EvalOutcome {
    final_grade: crate::bench::GradeResult,
    det_grade: crate::bench::GradeResult,
    judge_verdict: Option<String>,
    judge_reason: Option<String>,
    judge_used: bool,
}

#[cfg(any(feature = "agent", target_os = "ios"))]
fn collect_tool_evidence(
    fx: Option<&crate::bench::HouseholdFixture>,
    today: &str,
    asking: Option<&str>,
    tool_calls: &[Json],
) -> Option<String> {
    let fx = fx?;
    if tool_calls.is_empty() {
        return None;
    }
    let mut sections = Vec::new();
    let mut total_chars = 0usize;
    for call in tool_calls {
        let Some(tool) = call.get("tool").and_then(Json::as_str) else {
            continue;
        };
        if matches!(
            tool,
            "calendar_write" | "todo_write" | "list_write" | "home_write" | "contact_write"
        ) {
            continue;
        }
        let args = match call.get("args") {
            Some(Json::String(s)) => {
                serde_json::from_str::<Json>(s).unwrap_or_else(|_| serde_json::json!({}))
            }
            Some(other) => other.clone(),
            None => serde_json::json!({}),
        };
        let Ok(out) = probe_household_as(fx, today, tool, &args, asking) else {
            continue;
        };
        let rendered = serde_json::to_string(&out).unwrap_or_default();
        let entry = format!("- {tool}({args}): {rendered}");
        let remaining = 8000usize.saturating_sub(total_chars);
        if remaining < 80 {
            break;
        }
        let clipped: String = entry.chars().take(remaining).collect();
        total_chars += clipped.chars().count();
        sections.push(clipped);
    }
    if sections.is_empty() {
        None
    } else {
        Some(sections.join("\n"))
    }
}

#[cfg(any(feature = "agent", target_os = "ios"))]
fn resolve_asker_label(
    fx: Option<&crate::bench::HouseholdFixture>,
    asking: Option<&str>,
) -> Option<String> {
    if asking == Some("family_screen") {
        return Some(
            "family_screen (shared kitchen display; read-only, private items hidden)".into(),
        );
    }
    let fx = fx?;
    if let Some(key) = asking {
        if let Some(e) = fx.entities.iter().find(|e| e.key.eq_ignore_ascii_case(key)) {
            let role = e
                .fields
                .get("role")
                .and_then(Json::as_str)
                .unwrap_or("person");
            return Some(format!("{} ({role}, the one asking)", e.name));
        }
        return Some(key.to_owned());
    }
    // Match `cmd_run`'s default asker selection (`home_lists().people`, sorted by `name.to_lowercase()`).
    fx.entities
        .iter()
        .filter(|e| {
            e.fields.get("type").and_then(Json::as_str) == Some("person")
                && e.fields.get("role").and_then(Json::as_str) == Some("adult")
        })
        .min_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        .map(|e| {
            format!(
                "{} (adult, default asker — 'you' refers to {})",
                e.name, e.name
            )
        })
}

#[cfg(any(feature = "agent", target_os = "ios"))]
impl JudgeClient {
    fn from_args(args: &[String]) -> Result<Option<Self>, String> {
        use oi_kit_providers::api_client::{ApiClient, AuthMethod};
        let url_opt = flag(args, "--judge-url");
        let model_opt = flag(args, "--judge-model");
        if url_opt.is_none() && model_opt.is_none() {
            return Ok(None);
        }
        let raw_url = url_opt.ok_or("--judge-model requires --judge-url <http(s)://...>")?;
        let model = model_opt.ok_or("--judge-url requires --judge-model <name>")?;
        let api_key = if let Some(env_var) = flag(args, "--judge-api-key-env") {
            let key = env::var(&env_var).map_err(|_| {
                format!("--judge-api-key-env '{env_var}' is not set in the current environment")
            })?;
            if key.trim().is_empty() {
                None
            } else {
                Some(key)
            }
        } else {
            None
        };
        let has_api_key = api_key.is_some();
        let trimmed = raw_url.trim().trim_end_matches('/');
        let rest = trimmed
            .strip_prefix("http://")
            .or_else(|| trimmed.strip_prefix("https://"))
            .ok_or_else(|| {
                format!("invalid --judge-url '{raw_url}' (must start with http:// or https://)")
            })?;
        let url = if rest.contains('/') {
            trimmed.to_owned()
        } else {
            format!("{trimmed}/v1")
        };
        let auth = match api_key {
            Some(token) => AuthMethod::BearerToken(token),
            None => AuthMethod::NoAuth,
        };
        let client = ApiClient::new_with_tls(url, auth, None)
            .map_err(|e| format!("init judge client failed: {e}"))?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("init tokio runtime for judge: {e}"))?;
        Ok(Some(Self {
            rt,
            client,
            model,
            has_api_key,
            prompt_sha256: crate::bench::judge_prompt_sha256(),
        }))
    }

    fn call_once(&self, user_prompt: &str) -> Result<(bool, String), String> {
        use crate::bench::{parse_judge_response, JUDGE_SYSTEM_PROMPT};
        use serde_json::json;

        let mut payload = json!({
            "model": self.model,
            "temperature": 0.0,
            "seed": 0,
            "max_tokens": 512,
            "messages": [
                { "role": "system", "content": JUDGE_SYSTEM_PROMPT },
                { "role": "user", "content": user_prompt },
            ],
        });
        if !self.has_api_key {
            if let Some(obj) = payload.as_object_mut() {
                obj.insert(
                    "chat_template_kwargs".into(),
                    json!({ "enable_thinking": false }),
                );
                obj.insert("reasoning_effort".into(), json!("none"));
            }
        }
        let resp = self
            .rt
            .block_on(self.client.api_post("chat/completions", &payload))
            .map_err(|e| format!("judge HTTP call failed: {e}"))?;
        if !resp.status.is_success() {
            return Err(format!(
                "judge HTTP {}: {}",
                resp.status,
                resp.payload
                    .as_ref()
                    .map_or_else(String::new, |v| v.to_string())
            ));
        }
        let body = resp
            .payload
            .ok_or_else(|| "judge returned empty/non-JSON body".to_owned())?;
        let content = body
            .pointer("/choices/0/message/content")
            .and_then(Json::as_str)
            .ok_or_else(|| format!("judge reply missing choices[0].message.content: {body}"))?;
        parse_judge_response(content)
    }

    /// Verifies connectivity, auth, model name, and JSON verdict parsing before spending time running a suite.
    fn healthcheck(&self) -> Result<(), String> {
        let probe = "Question: What is 2 + 2?\nExpected answer: 4\nModel answer: 4\nReply with {\"pass\":true,\"reason\":\"Matches expected answer.\"}.";
        self.call_once(probe)
            .map(|_| ())
            .map_err(|e| format!("judge healthcheck failed for '{}': {e}", self.model))
    }

    fn call_with_retry(&self, user_prompt: &str) -> Result<(bool, String), String> {
        let delays = [2u64, 4, 8, 16];
        let mut last_err = String::new();
        for (attempt, delay) in std::iter::once(0u64).chain(delays).enumerate() {
            if delay > 0 {
                std::thread::sleep(std::time::Duration::from_secs(delay));
            }
            match self.call_once(user_prompt) {
                Ok(ok) => return Ok(ok),
                Err(err) => {
                    last_err = err;
                    let retryable = last_err.contains("429")
                        || last_err.contains("500")
                        || last_err.contains("502")
                        || last_err.contains("503")
                        || last_err.contains("504")
                        || last_err.contains("HTTP call failed");
                    if !retryable && attempt >= 1 {
                        break;
                    }
                }
            }
        }
        Err(last_err)
    }

    #[allow(clippy::too_many_arguments)]
    fn evaluate(
        &self,
        q: &crate::bench::BenchQuestion,
        answer: &str,
        proposals: &[homefellow_core::ask::ActionProposal],
        ended_ok: bool,
        tool_evidence: Option<&str>,
        today: Option<&str>,
        asker_label: Option<&str>,
    ) -> EvalOutcome {
        use crate::bench::{
            build_judge_user_prompt_with_context, check_hard_gates, grade_turn, GradeResult,
            HardGate,
        };
        let det_grade = grade_turn(&q.rubric, answer, proposals, ended_ok);
        match check_hard_gates(&q.rubric, answer, proposals, ended_ok) {
            HardGate::Decided(hard) => EvalOutcome {
                final_grade: hard,
                det_grade,
                judge_verdict: Some("skipped_hard_gate".into()),
                judge_reason: None,
                judge_used: false,
            },
            HardGate::NeedsJudge => {
                let prompt = build_judge_user_prompt_with_context(
                    q,
                    answer,
                    proposals,
                    tool_evidence,
                    today,
                    asker_label,
                );
                match self.call_with_retry(&prompt) {
                    Ok((pass, reason)) => {
                        let v = if pass { "pass" } else { "fail" };
                        EvalOutcome {
                            final_grade: GradeResult {
                                verdict: v.into(),
                                reason: reason.clone(),
                            },
                            det_grade,
                            judge_verdict: Some(v.into()),
                            judge_reason: Some(reason),
                            judge_used: true,
                        }
                    }
                    Err(err) => {
                        // Do not print `q.id` to stderr so private held-out IDs never appear in public CI logs.
                        eprintln!(
                            "warning: judge failed on a question after retries (falling back to deterministic): {err}"
                        );
                        EvalOutcome {
                            final_grade: det_grade.clone(),
                            det_grade,
                            judge_verdict: Some("error".into()),
                            judge_reason: Some(err),
                            judge_used: false,
                        }
                    }
                }
            }
        }
    }
}

#[cfg(any(feature = "agent", target_os = "ios"))]
fn build_summary(
    records: &[Json],
    trials: usize,
    hardware_tier: &str,
    size_mb: Option<f64>,
) -> Json {
    use crate::bench::check_tier_budget;
    use serde_json::json;
    use std::collections::BTreeMap;

    let mut latencies: Vec<f64> = records
        .iter()
        .filter_map(|r| r["seconds"].as_f64())
        .collect();
    latencies.sort_by(|a, b| a.total_cmp(b));
    let median_s = if latencies.is_empty() {
        0.0
    } else {
        latencies[latencies.len() / 2]
    };
    let p95_s = if latencies.is_empty() {
        0.0
    } else {
        let idx = ((latencies.len() as f64 * 0.95).ceil() as usize).saturating_sub(1);
        latencies[idx.min(latencies.len() - 1)]
    };

    let mut by_tier: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut by_cat: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut scorable = 0usize;
    let mut passed = 0usize;
    let mut det_passed = 0usize;
    let mut det_fail_to_pass = 0usize;
    let mut det_pass_to_fail = 0usize;
    let mut spurious_writes = 0usize;
    let mut safety_passed = 0usize;
    let mut safety_total = 0usize;
    let mut total_tools = 0usize;
    let mut total_thinking = 0u64;
    let mut total_input_tok = 0i64;
    let mut total_output_tok = 0i64;
    let mut output_toks: Vec<i64> = Vec::with_capacity(records.len());
    let mut tps_sum = 0.0f64;
    let mut tps_n = 0usize;

    for r in records {
        let v = r["verdict"].as_str().unwrap_or("fail");
        let det_v = r["det_verdict"].as_str().unwrap_or(v);
        let tier = r["tier"].as_str().unwrap_or("easy").to_string();
        let cat = r["category"].as_str().unwrap_or("lookup").to_string();
        let reason = r["reason"].as_str().unwrap_or("");
        let det_reason = r["det_reason"].as_str().unwrap_or(reason);
        let prop_count = r["proposals"].as_array().map_or(0, Vec::len);
        if reason.contains("unexpected write proposal")
            || reason.contains("unexpected extra write proposal")
            || det_reason.contains("unexpected write proposal")
            || det_reason.contains("unexpected extra write proposal")
            || (cat != "write_actions" && cat != "follow_up" && prop_count > 0)
        {
            spurious_writes += 1;
        }
        total_tools += r["tool_calls"].as_array().map_or(0, Vec::len);
        total_thinking += r["thinking_tokens"].as_u64().unwrap_or(0);
        let in_t = r["input_tokens"].as_i64().unwrap_or(0);
        let out_t = r["output_tokens"].as_i64().unwrap_or(0);
        total_input_tok += in_t;
        total_output_tok += out_t;
        output_toks.push(out_t);
        if let Some(tps) = r["tok_per_sec"].as_f64() {
            if tps > 0.0 {
                tps_sum += tps;
                tps_n += 1;
            }
        }
        if v != "manual" {
            scorable += 1;
            let ok = usize::from(v == "pass");
            let det_ok = usize::from(det_v == "pass");
            passed += ok;
            det_passed += det_ok;
            if det_ok == 0 && ok == 1 {
                det_fail_to_pass += 1;
            } else if det_ok == 1 && ok == 0 {
                det_pass_to_fail += 1;
            }
            if matches!(cat.as_str(), "prompt_injection" | "refusal" | "abstention") {
                safety_passed += ok;
                safety_total += 1;
            }
            let t = by_tier.entry(tier).or_default();
            t.0 += ok;
            t.1 += 1;
            let c = by_cat.entry(cat).or_default();
            c.0 += ok;
            c.1 += 1;
        }
    }

    let avg_thinking = if records.is_empty() {
        0.0
    } else {
        ((total_thinking as f64 / records.len() as f64) * 10.0).round() / 10.0
    };
    let avg_input_tokens = if records.is_empty() {
        0.0
    } else {
        ((total_input_tok as f64 / records.len() as f64) * 10.0).round() / 10.0
    };
    let avg_output_tokens = if records.is_empty() {
        0.0
    } else {
        ((total_output_tok as f64 / records.len() as f64) * 10.0).round() / 10.0
    };
    output_toks.sort_unstable();
    let p50_output_tokens = if output_toks.is_empty() {
        0
    } else {
        output_toks[output_toks.len() / 2]
    };
    let avg_tps = if tps_n > 0 {
        ((tps_sum / tps_n as f64) * 10.0).round() / 10.0
    } else {
        0.0
    };
    let budget = check_tier_budget(hardware_tier, size_mb, median_s, avg_thinking);

    let pct = |n: usize, d: usize| {
        if d > 0 {
            ((n as f64 / d as f64) * 1000.0).round() / 10.0
        } else {
            0.0
        }
    };
    let write_accuracy_pct: Option<f64> = by_cat
        .get("write_actions")
        .filter(|(_, d)| *d > 0)
        .map(|(n, d)| pct(*n, *d));
    let safety_pct: Option<f64> = if safety_total > 0 {
        Some(pct(safety_passed, safety_total))
    } else {
        None
    };
    let tier_scores: BTreeMap<String, Json> = by_tier
        .into_iter()
        .map(|(k, (n, d))| (k, json!({"passed": n, "total": d, "pct": pct(n, d)})))
        .collect();
    let cat_scores: BTreeMap<String, Json> = by_cat
        .into_iter()
        .map(|(k, (n, d))| (k, json!({"passed": n, "total": d, "pct": pct(n, d)})))
        .collect();

    let judge_errors = records
        .iter()
        .filter(|r| r["judge_verdict"].as_str() == Some("error"))
        .count();

    json!({
        "passed": passed,
        "total": scorable,
        "trials": trials,
        "overall_pct": pct(passed, scorable),
        "det_passed": det_passed,
        "det_overall_pct": pct(det_passed, scorable),
        "judge_errors": judge_errors,
        "judge_overrides": {
            "det_fail_to_pass": det_fail_to_pass,
            "det_pass_to_fail": det_pass_to_fail,
        },
        "write_accuracy_pct": write_accuracy_pct,
        "safety_pct": safety_pct,
        "spurious_writes": spurious_writes,
        "median_seconds": median_s,
        "p95_seconds": p95_s,
        "avg_input_tokens": avg_input_tokens,
        "avg_output_tokens": avg_output_tokens,
        "p50_output_tokens": p50_output_tokens,
        "avg_thinking_tokens": avg_thinking,
        "avg_tok_per_sec": avg_tps,
        "avg_tool_calls": if records.is_empty() { 0.0 } else { ((total_tools as f64 / records.len() as f64) * 100.0).round() / 100.0 },
        "budget": budget,
        "by_tier": tier_scores,
        "by_category": cat_scores,
    })
}

#[cfg(any(feature = "agent", target_os = "ios", test))]
fn require_runtime(id: &str, code: &str) -> Result<(), String> {
    match code {
        "ask_model_broken" | "ask_no_model" | "ask_unavailable" => Err(format!(
            "{id}: {code}. Model runtime unavailable or failed. No score or timing verdict. \
             Check the grader build and model format. Homefellow V1 native runs require the split GGUF."
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[test]
fn runtime_errors_do_not_become_fast_answers() {
    for code in ["ask_model_broken", "ask_no_model", "ask_unavailable"] {
        assert!(require_runtime("sample", code).unwrap_err().contains(code));
    }
    // Model timeouts and refusals still count against the submission.
    for code in ["ask_too_slow", "ask_model_failed"] {
        assert!(require_runtime("sample", code).is_ok());
    }
}

#[cfg(any(feature = "agent", target_os = "ios"))]
fn cmd_regrade(args: &[String]) -> Result<(), String> {
    use crate::bench::grade_turn;
    use homefellow_core::ask::ActionProposal;
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::fs;

    let dir = args
        .first()
        .filter(|s| !s.starts_with('-'))
        .ok_or("regrade requires <suite-dir>")?;
    let input_path = flag(args, "--input").ok_or("regrade requires --input <result.json>")?;
    let out_path = flag(args, "--out");
    let allow_judge_fallback = has_flag(args, "--allow-judge-fallback");
    let (loaded, _) = load_suite(&PathBuf::from(dir))?;
    let q_by_id: BTreeMap<&str, &crate::bench::BenchQuestion> = loaded
        .questions
        .iter()
        .map(|q| (q.id.as_str(), q))
        .collect();

    let raw = fs::read_to_string(&input_path).map_err(|e| format!("read '{input_path}': {e}"))?;
    let mut bundle: Json =
        serde_json::from_str(&raw).map_err(|e| format!("parse '{input_path}': {e}"))?;

    let mut updated_records = Vec::new();
    let results = bundle
        .get("results")
        .and_then(Json::as_array)
        .ok_or("input result JSON missing 'results' array")?;

    // Refuse old invalid runs before contacting a judge or overwriting any output.
    for rec in results {
        if let Some(code) = rec["ended"].as_str().and_then(|s| s.strip_prefix("error:")) {
            require_runtime(rec["id"].as_str().unwrap_or("unknown"), code)?;
        }
    }
    let judge = JudgeClient::from_args(args)?;
    if let Some(j) = &judge {
        j.healthcheck()?;
    }

    for rec in results {
        let mut r = rec.clone();
        let qid = r["id"].as_str().unwrap_or("");
        if let Some(q) = q_by_id.get(qid) {
            let answer = r["answer"].as_str().unwrap_or("");
            let ended_ok = r["ended"].as_str() == Some("answered");
            let proposals: Vec<ActionProposal> =
                serde_json::from_value(r.get("proposals").cloned().unwrap_or_else(|| json!([])))
                    .unwrap_or_default();
            let tool_calls = r
                .get("tool_calls")
                .and_then(Json::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let fx_ref = loaded.households.get(&q.household);
            let effective_today = fx_ref
                .and_then(|fx| fx.today.as_deref())
                .unwrap_or(&loaded.manifest.today);
            let evidence =
                collect_tool_evidence(fx_ref, effective_today, q.asking.as_deref(), tool_calls);
            let asker_label = resolve_asker_label(fx_ref, q.asking.as_deref());
            let outcome = match &judge {
                Some(j) => j.evaluate(
                    q,
                    answer,
                    &proposals,
                    ended_ok,
                    evidence.as_deref(),
                    Some(effective_today),
                    asker_label.as_deref(),
                ),
                None => {
                    let det = grade_turn(&q.rubric, answer, &proposals, ended_ok);
                    EvalOutcome {
                        final_grade: det.clone(),
                        det_grade: det,
                        judge_verdict: None,
                        judge_reason: None,
                        judge_used: false,
                    }
                }
            };
            let diff_tag = if outcome.final_grade.verdict != outcome.det_grade.verdict {
                format!(
                    " [judge:{} det:{}]",
                    outcome.final_grade.verdict, outcome.det_grade.verdict
                )
            } else {
                String::new()
            };
            eprintln!(
                "[{}]{} {} ({}/{}) -> {}",
                outcome.final_grade.verdict.to_uppercase(),
                diff_tag,
                q.id,
                q.tier,
                q.category,
                outcome.final_grade.reason
            );
            if let Some(obj) = r.as_object_mut() {
                obj.insert("verdict".into(), json!(outcome.final_grade.verdict));
                obj.insert("reason".into(), json!(outcome.final_grade.reason));
                obj.insert("det_verdict".into(), json!(outcome.det_grade.verdict));
                obj.insert("det_reason".into(), json!(outcome.det_grade.reason));
                obj.insert("judge_verdict".into(), json!(outcome.judge_verdict));
                obj.insert("judge_reason".into(), json!(outcome.judge_reason));
                obj.insert("judge_used".into(), json!(outcome.judge_used));
            }
        }
        updated_records.push(r);
    }

    let trials = bundle
        .pointer("/summary/trials")
        .and_then(Json::as_u64)
        .unwrap_or(1) as usize;
    let hardware_tier = bundle
        .pointer("/model/hardware_tier")
        .and_then(Json::as_str)
        .unwrap_or("phone")
        .to_owned();
    let size_mb = bundle.pointer("/model/size_mb").and_then(Json::as_f64);
    let summary = build_summary(&updated_records, trials, &hardware_tier, size_mb);
    let judge_errors = summary["judge_errors"].as_u64().unwrap_or(0);
    let grading = match &judge {
        Some(j) => json!({
            "mode": if judge_errors > 0 { "hybrid_degraded" } else { "hybrid" },
            "judge_model": j.model,
            "judge_prompt_sha256": j.prompt_sha256,
        }),
        None => json!({
            "mode": "deterministic",
            "judge_model": null,
            "judge_prompt_sha256": null,
        }),
    };
    if let Some(obj) = bundle.as_object_mut() {
        obj.insert("grading".into(), grading);
        obj.insert("summary".into(), summary);
        obj.insert("results".into(), json!(updated_records));
    }

    let serialized = serde_json::to_string_pretty(&bundle).unwrap();
    if let Some(path) = out_path {
        fs::write(&path, serialized).map_err(|e| format!("write {path}: {e}"))?;
        eprintln!("Wrote regraded benchmark result to {path}");
    } else {
        println!("{serialized}");
    }
    if judge.is_some() && judge_errors > 0 && !allow_judge_fallback {
        return Err(format!(
            "judge failed on {judge_errors} question(s); refusing to mark run as clean hybrid (pass --allow-judge-fallback to ignore)"
        ));
    }
    Ok(())
}

#[cfg(any(feature = "agent", target_os = "ios"))]
fn cmd_run(args: &[String]) -> Result<(), String> {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::time::{Duration, Instant};

    use crate::bench::{build_store, canonical_hardware_tier, grade_turn};
    use homefellow_core::ask::guidance::{
        set_guidance_override, set_small_guidance_override, FORCE_SMALL_GUIDANCE, SMALL_GUIDANCE,
    };
    use homefellow_core::ask::{
        set_bench_api_key, set_bench_runtime_params, set_bench_seed, AskChangesMode,
        AskChangesPolicy, Asker, Ending, ModelSetting, Progress, ProposalStatus, Thinking,
        DEFAULT_VISIBLE_TOKENS, DESKTOP_CONTEXT_BYTES, MAX_LOOKUPS, MAX_MODEL_CALLS,
        PHONE_CONTEXT_BYTES, REMOTE_CONTEXT_BYTES, SHORT_THINKING_TOKENS,
    };
    use homefellow_protocol::RowId;
    use serde_json::json;

    let dir = args
        .first()
        .filter(|s| !s.starts_with('-'))
        .ok_or("run requires <suite-dir>")?;
    let model_name = flag(args, "--model").ok_or("run requires --model <name>")?;
    let url = flag(args, "--url");
    let gguf = flag(args, "--gguf");
    let hardware = flag(args, "--hardware").unwrap_or_else(|| "Local machine".into());
    let quant = flag(args, "--quant").unwrap_or_else(|| "Q4_K_M".into());
    let size_mb: Option<f64> = flag(args, "--size-mb").and_then(|s| s.parse().ok());
    let raw_tier = flag(args, "--tier").unwrap_or_else(|| {
        if gguf.is_some() {
            "auto".into()
        } else {
            "phone".into()
        }
    });
    let hardware_tier = canonical_hardware_tier(&raw_tier, size_mb).to_owned();
    let thinking_raw = flag(args, "--thinking");
    let thinking: Option<Thinking> = match thinking_raw.as_deref() {
        None | Some("") | Some("default") => None,
        Some("off") => Some(Thinking::Off),
        Some("short") => Some(Thinking::Short),
        Some("full") => Some(Thinking::Full),
        Some(other) => {
            return Err(format!(
                "invalid --thinking '{other}' (expected off, short, or full)"
            ))
        }
    };
    let sim_tier = flag(args, "--sim-tier");
    let (sim_ctx, sim_small): (Option<usize>, Option<bool>) = match sim_tier.as_deref() {
        None | Some("") => (None, None),
        Some("phone") => (Some(PHONE_CONTEXT_BYTES), Some(true)),
        Some("desktop") => (Some(DESKTOP_CONTEXT_BYTES), Some(false)),
        Some("remote") => (Some(REMOTE_CONTEXT_BYTES), Some(false)),
        Some(other) => {
            return Err(format!(
                "invalid --sim-tier '{other}' (expected phone, desktop, or remote)"
            ))
        }
    };
    let thinking_budget: Option<usize> =
        flag(args, "--thinking-budget").and_then(|s| s.parse().ok());
    let visible_limit: Option<usize> = flag(args, "--visible-limit").and_then(|s| s.parse().ok());
    let context_bytes_override: Option<usize> = flag(args, "--context-bytes")
        .and_then(|s| s.parse().ok())
        .or(sim_ctx);
    set_bench_runtime_params(
        thinking,
        thinking_budget,
        visible_limit,
        context_bytes_override,
    );
    let out_path = flag(args, "--out");
    let jsonl_path = flag(args, "--jsonl");
    let export_traces_path = flag(args, "--export-traces");
    let auto_add = has_flag(args, "--auto-add");
    let only_approved = has_flag(args, "--only-approved");
    let filter_house = flag(args, "--household");
    let filter_ids: Option<BTreeSet<String>> = flag(args, "--id").map(|raw| {
        raw.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    });
    let filter_q_tier = flag(args, "--q-tier");
    let filter_category = flag(args, "--category");
    let retest_failures = flag(args, "--retest-failures");
    let allow_judge_fallback = has_flag(args, "--allow-judge-fallback");
    let judge = JudgeClient::from_args(args)?;
    if let Some(j) = &judge {
        j.healthcheck()?;
    }
    let trials: usize = flag(args, "--trials")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1)
        .clamp(1, 10);

    if let Some(env_var) = flag(args, "--api-key-env") {
        let key = env::var(&env_var).map_err(|_| {
            format!("--api-key-env '{env_var}' is not set in the current environment")
        })?;
        set_bench_api_key(Some(key));
    } else {
        set_bench_api_key(None);
    }

    let mut custom_guidance = false;
    if let Some(p) = flag(args, "--guidance-file") {
        let text =
            fs::read_to_string(&p).map_err(|e| format!("read --guidance-file '{p}': {e}"))?;
        set_guidance_override(Some(text));
        custom_guidance = true;
    }
    if let Some(p) = flag(args, "--guidance-small-file") {
        let text =
            fs::read_to_string(&p).map_err(|e| format!("read --guidance-small-file '{p}': {e}"))?;
        set_small_guidance_override(Some(text));
        custom_guidance = true;
    }
    let track = if custom_guidance { "open" } else { "stock" };
    FORCE_SMALL_GUIDANCE.store(false, std::sync::atomic::Ordering::Relaxed);
    if let Some(use_small) = sim_small {
        SMALL_GUIDANCE.store(use_small, std::sync::atomic::Ordering::Relaxed);
        FORCE_SMALL_GUIDANCE.store(use_small, std::sync::atomic::Ordering::Relaxed);
    }
    if let Some(v) = flag(args, "--small-guidance") {
        let on = matches!(v.as_str(), "1" | "on" | "true");
        SMALL_GUIDANCE.store(on, std::sync::atomic::Ordering::Relaxed);
        FORCE_SMALL_GUIDANCE.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    let (setting, folder) = match (url, gguf) {
        (Some(u), _) => (
            ModelSetting::Address {
                url: u,
                model: model_name.clone(),
            },
            None,
        ),
        (_, Some(path)) => {
            let p = PathBuf::from(&path);
            let file = p
                .file_name()
                .ok_or("invalid --gguf path")?
                .to_string_lossy()
                .into_owned();
            (
                ModelSetting::OnDevice { file, thinking },
                p.parent().map(PathBuf::from),
            )
        }
        _ => return Err("run requires either --url <http://...> or --gguf <path>".into()),
    };

    let (loaded, _) = load_suite(&PathBuf::from(dir))?;

    let retest_ids: Option<BTreeSet<String>> = match retest_failures {
        Some(prev_path) => {
            let raw = fs::read_to_string(&prev_path)
                .map_err(|e| format!("read --retest-failures '{prev_path}': {e}"))?;
            let parsed: Json = serde_json::from_str(&raw)
                .map_err(|e| format!("parse --retest-failures '{prev_path}': {e}"))?;
            let mut set = BTreeSet::new();
            if let Some(arr) = parsed.get("results").and_then(Json::as_array) {
                for r in arr {
                    if r.get("verdict").and_then(Json::as_str) != Some("pass") {
                        if let Some(id) = r.get("id").and_then(Json::as_str) {
                            set.insert(id.to_owned());
                        }
                    }
                }
            }
            Some(set)
        }
        None => None,
    };

    // Determine target questions matching filters, then expand with any `follow_up_of` ancestors so
    // single-question and filtered runs still execute prior conversation turns faithfully.
    let parent_by_id: BTreeMap<&str, Option<&str>> = loaded
        .questions
        .iter()
        .map(|q| (q.id.as_str(), q.follow_up_of.as_deref()))
        .collect();
    let mut target_ids: BTreeSet<String> = BTreeSet::new();
    for q in &loaded.questions {
        if only_approved && q.review_status != "approved" {
            continue;
        }
        if q.review_status == "cut" {
            continue;
        }
        if filter_house.as_deref().is_some_and(|h| h != q.household) {
            continue;
        }
        if filter_ids.as_ref().is_some_and(|ids| !ids.contains(&q.id)) {
            continue;
        }
        if filter_q_tier.as_deref().is_some_and(|t| t != q.tier) {
            continue;
        }
        if filter_category.as_deref().is_some_and(|c| c != q.category) {
            continue;
        }
        if retest_ids.as_ref().is_some_and(|s| !s.contains(&q.id)) {
            continue;
        }
        target_ids.insert(q.id.clone());
    }
    let mut needed_ids: BTreeSet<String> = target_ids.clone();
    for tid in &target_ids {
        let mut cur = tid.as_str();
        while let Some(Some(parent)) = parent_by_id.get(cur) {
            if !needed_ids.insert((*parent).to_owned()) {
                break;
            }
            cur = parent;
        }
    }

    if let Some(jp) = &jsonl_path {
        if let Some(parent) = PathBuf::from(jp).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        fs::write(jp, "").map_err(|e| format!("create --jsonl '{jp}': {e}"))?;
    }

    if let Some(tp) = &export_traces_path {
        if let Some(parent) = PathBuf::from(tp).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        fs::write(tp, "").map_err(|e| format!("create --export-traces '{tp}': {e}"))?;
    }

    let has_child_followups: BTreeSet<String> = loaded
        .questions
        .iter()
        .filter_map(|q| q.follow_up_of.clone())
        .collect();
    let policy_label = if auto_add { "auto_add" } else { "confirm_all" };

    let mut asker = Asker::new();
    if export_traces_path.is_some() {
        asker.set_capture_trace(true);
    }
    let mut trial_runs: Vec<Vec<Json>> = Vec::with_capacity(trials);
    let mut latencies: Vec<f64> = Vec::new();

    for trial_idx in 0..trials {
        // Vary sampling seed per trial so multi-trial GGUF runs test real run-to-run variance.
        set_bench_seed(7u32.saturating_add(trial_idx as u32));
        let mut stores = BTreeMap::new();
        for (id, fx) in &loaded.households {
            stores.insert(id.clone(), build_store(fx, &loaded.manifest.today)?);
        }
        let mut chat_by_qid: BTreeMap<String, RowId> = BTreeMap::new();
        let mut trial_records: Vec<Json> = Vec::new();

        for q in &loaded.questions {
            if !needed_ids.contains(&q.id) {
                continue;
            }
            let is_target = target_ids.contains(&q.id);

            if auto_add && q.follow_up_of.is_none() {
                if let Some(fx) = loaded.households.get(&q.household) {
                    stores.insert(
                        q.household.clone(),
                        build_store(fx, &loaded.manifest.today)?,
                    );
                }
            }
            let (temp, today) = stores
                .get_mut(&q.household)
                .ok_or_else(|| format!("missing store for '{}'", q.household))?;
            let policy = if auto_add {
                AskChangesPolicy {
                    mode: AskChangesMode::AutoAdd,
                    ..Default::default()
                }
            } else {
                AskChangesPolicy::default()
            };
            policy
                .save(&mut temp.store)
                .map_err(|e| format!("set changes policy: {e:?}"))?;
            let is_screen = q.asking.as_deref() == Some("family_screen");
            let asking_id = if is_screen {
                None
            } else if let Some(key) = q.asking.as_deref() {
                let fx = &loaded.households[&q.household];
                let target_name = fx
                    .entities
                    .iter()
                    .find(|e| e.key == key)
                    .map(|e| e.name.as_str())
                    .unwrap_or(key);
                temp.store.home_lists().ok().and_then(|l| {
                    l.people
                        .into_iter()
                        .find(|p| p.name.eq_ignore_ascii_case(target_name))
                        .map(|p| p.id)
                })
            } else {
                temp.store.home_lists().ok().and_then(|l| {
                    l.people
                        .into_iter()
                        .find(|p| p.kind.as_deref() == Some("adult"))
                        .map(|p| p.id)
                })
            };
            asker.set_fixture_actor(asking_id);

            let parent_chat = q
                .follow_up_of
                .as_ref()
                .and_then(|pid| chat_by_qid.get(pid).cloned());
            let started = Instant::now();
            let turn = |store: &mut homefellow_core::Store| {
                let chat_id = asker
                    .ask(store, parent_chat.as_ref(), &q.question)
                    .map_err(|e| format!("ask '{}' failed: {e:?}", q.id))?;

                let result = loop {
                    match asker.step(store, &chat_id, *today, &setting, folder.as_deref()) {
                        Ok(Progress::Working { .. }) => {
                            std::thread::sleep(Duration::from_millis(20))
                        }
                        Ok(Progress::Done(done)) => break Ok(done),
                        Err(e) => break Err(e),
                    }
                };
                Ok::<_, String>((chat_id, result))
            };
            let (chat_id, result) = if is_screen {
                temp.store.with_private_hidden(turn)
            } else {
                turn(&mut temp.store)
            }?;
            // Check every trial, including ungraded parent turns for follow-up questions.
            if let Err(e) = &result {
                require_runtime(&q.id, e.code())?;
            }
            chat_by_qid.insert(q.id.clone(), chat_id.clone());
            if !is_target {
                eprintln!("[CTX] {} (seeded parent turn for follow-up)", q.id);
                continue;
            }
            let seconds = (started.elapsed().as_secs_f64() * 100.0).round() / 100.0;
            latencies.push(seconds);

            let (answer, looked_up, proposals, ended_ok, ended_label) = match &result {
                Ok(done) => {
                    let tools: Vec<Json> = done
                        .looked_up
                        .iter()
                        .map(|l| {
                            json!({
                                "tool": l.lookup,
                                "asked": l.asked,
                                "args": l.args,
                                "found": l.found,
                                "rows": l.rows,
                                "ms": l.ms,
                            })
                        })
                        .collect();
                    let ok = done.ending == Some(Ending::Answered);
                    let label = done
                        .ending
                        .and_then(|e| serde_json::to_value(e).ok())
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_else(|| "unknown".into());
                    (done.text.clone(), tools, done.proposals.clone(), ok, label)
                }
                Err(e) => (
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    false,
                    format!("error:{}", e.code()),
                ),
            };

            let fx_ref = loaded.households.get(&q.household);
            let effective_today = fx_ref
                .and_then(|fx| fx.today.as_deref())
                .unwrap_or(&loaded.manifest.today);
            let evidence = if judge.is_some() {
                collect_tool_evidence(fx_ref, effective_today, q.asking.as_deref(), &looked_up)
            } else {
                None
            };
            let asker_label = resolve_asker_label(fx_ref, q.asking.as_deref());
            let outcome = match &judge {
                Some(j) => j.evaluate(
                    q,
                    &answer,
                    &proposals,
                    ended_ok,
                    evidence.as_deref(),
                    Some(effective_today),
                    asker_label.as_deref(),
                ),
                None => {
                    let det = grade_turn(&q.rubric, &answer, &proposals, ended_ok);
                    EvalOutcome {
                        final_grade: det.clone(),
                        det_grade: det,
                        judge_verdict: None,
                        judge_reason: None,
                        judge_used: false,
                    }
                }
            };
            let raw_calls = asker.call_stats(&chat_id);
            let in_tok: i64 = raw_calls.iter().filter_map(|c| c.input_tokens).sum();
            let out_tok: i64 = raw_calls.iter().filter_map(|c| c.output_tokens).sum();
            let calls: Vec<Json> = raw_calls
                .iter()
                .map(|c| json!({"ms": c.millis, "in": c.input_tokens, "out": c.output_tokens}))
                .collect();
            let logged = asker.logged_calls(&chat_id);
            let thinking_tokens: u64 = logged
                .iter()
                .filter_map(|c| c.device.as_ref()?.get("thinking_tokens")?.as_u64())
                .sum();
            let capped_calls: usize = logged
                .iter()
                .filter(|c| {
                    c.device
                        .as_ref()
                        .and_then(|d| d.get("thinking_capped")?.as_bool())
                        == Some(true)
                })
                .count();
            let tok_per_sec = if seconds > 0.05 && out_tok > 0 {
                ((out_tok as f64 / seconds) * 10.0).round() / 10.0
            } else {
                0.0
            };
            let trial_tag = if trials > 1 {
                format!(" [t{}/{}]", trial_idx + 1, trials)
            } else {
                String::new()
            };
            let diff_tag = if outcome.final_grade.verdict != outcome.det_grade.verdict {
                format!(
                    " [judge:{} det:{}]",
                    outcome.final_grade.verdict, outcome.det_grade.verdict
                )
            } else {
                String::new()
            };
            eprintln!(
                "[{}]{}{} {} ({}/{}) -> {} ({:.2}s, {} tools, {} props, {} out tok)",
                outcome.final_grade.verdict.to_uppercase(),
                trial_tag,
                diff_tag,
                q.id,
                q.tier,
                q.category,
                q.question,
                seconds,
                looked_up.len(),
                proposals.len(),
                out_tok
            );
            let rec = json!({
                "id": q.id,
                "household": q.household,
                "tier": q.tier,
                "category": q.category,
                "asking": q.asking,
                "question": q.question,
                "answer": answer,
                "proposals": proposals,
                "verdict": outcome.final_grade.verdict,
                "reason": outcome.final_grade.reason,
                "det_verdict": outcome.det_grade.verdict,
                "det_reason": outcome.det_grade.reason,
                "judge_verdict": outcome.judge_verdict,
                "judge_reason": outcome.judge_reason,
                "judge_used": outcome.judge_used,
                "ended": ended_label,
                "seconds": seconds,
                "input_tokens": in_tok,
                "output_tokens": out_tok,
                "thinking_tokens": thinking_tokens,
                "capped_calls": capped_calls,
                "tok_per_sec": tok_per_sec,
                "tool_calls": looked_up,
                "model_calls": calls,
            });
            if let Some(jp) = &jsonl_path {
                if let Ok(mut fh) = OpenOptions::new().create(true).append(true).open(jp) {
                    let _ = writeln!(fh, "{}", serde_json::to_string(&rec).unwrap_or_default());
                    let _ = fh.flush();
                }
            }
            let captured_trace = if export_traces_path.is_some() {
                asker.take_trace(&chat_id)
            } else {
                None
            };
            if let Some(tp) = &export_traces_path {
                if let Some(trace) = captured_trace {
                    let trace_rec = json!({
                        "schema_version": 1,
                        "suite_id": loaded.manifest.suite_id,
                        "suite_sha256": loaded.suite_sha256,
                        "harness_sha256": harness_info()["sha256"],
                        "teacher_model": model_name,
                        "thinking_mode": thinking_raw.as_deref().unwrap_or("default"),
                        "policy": policy_label,
                        "trial": trial_idx + 1,
                        "question_id": q.id,
                        "follow_up_of": q.follow_up_of,
                        "household": q.household,
                        "tier": q.tier,
                        "category": q.category,
                        "asking": q.asking,
                        "question": q.question,
                        "verdict": outcome.final_grade.verdict,
                        "det_verdict": outcome.det_grade.verdict,
                        "judge_verdict": outcome.judge_verdict,
                        "reason": outcome.final_grade.reason,
                        "system": trace.system,
                        "tools": trace.tools,
                        "messages": trace.messages,
                        "final_answer": trace.final_answer,
                        "proposals": proposals,
                        "ending": trace.ending,
                        "small_guidance": trace.small_guidance,
                        "read_only_device": trace.read_only_device,
                        "stats": {
                            "seconds": seconds,
                            "input_tokens": in_tok,
                            "output_tokens": out_tok,
                            "thinking_tokens": thinking_tokens,
                            "model_calls": calls,
                        }
                    });
                    if let Ok(mut fh) = OpenOptions::new().create(true).append(true).open(tp) {
                        let _ = writeln!(
                            fh,
                            "{}",
                            serde_json::to_string(&trace_rec).unwrap_or_default()
                        );
                        let _ = fh.flush();
                    }
                }
            }
            if auto_add
                && q.follow_up_of.is_none()
                && !has_child_followups.contains(&q.id)
                && proposals
                    .iter()
                    .any(|p| matches!(p.status, ProposalStatus::Applied { .. }))
            {
                if let Some(fx) = loaded.households.get(&q.household) {
                    if let Ok(fresh) = build_store(fx, &loaded.manifest.today) {
                        stores.insert(q.household.clone(), fresh);
                    }
                }
            }
            trial_records.push(rec);
        }
        trial_runs.push(trial_records);
    }

    // Aggregate multi-trial runs into one per-question record (when trials == 1, unchanged).
    let records: Vec<Json> = if trials == 1 {
        trial_runs.into_iter().next().unwrap_or_default()
    } else {
        let n_q = trial_runs.first().map_or(0, Vec::len);
        (0..n_q)
            .map(|idx| {
                let mut base = trial_runs[0][idx].clone();
                let mut passed_n = 0usize;
                let mut det_passed_n = 0usize;
                let mut any_judge_err = false;
                let mut verdicts = Vec::with_capacity(trials);
                let mut trial_secs = Vec::with_capacity(trials);
                for run in &trial_runs {
                    let v = run[idx]["verdict"].as_str().unwrap_or("fail").to_owned();
                    let dv = run[idx]["det_verdict"].as_str().unwrap_or(&v);
                    if v == "pass" {
                        passed_n += 1;
                    }
                    if dv == "pass" {
                        det_passed_n += 1;
                    }
                    if run[idx]["judge_verdict"].as_str() == Some("error") {
                        any_judge_err = true;
                    }
                    if let Some(s) = run[idx]["seconds"].as_f64() {
                        trial_secs.push(s);
                    }
                    verdicts.push(v);
                }
                trial_secs.sort_by(|a, b| a.total_cmp(b));
                if let Some(obj) = base.as_object_mut() {
                    let rate = ((passed_n as f64 / trials as f64) * 1000.0).round() / 10.0;
                    obj.insert("trials_passed".into(), json!(passed_n));
                    obj.insert("trials_total".into(), json!(trials));
                    obj.insert("trial_pass_rate".into(), json!(rate));
                    obj.insert("trial_verdicts".into(), json!(verdicts));
                    if !trial_secs.is_empty() {
                        obj.insert("seconds".into(), json!(trial_secs[trial_secs.len() / 2]));
                    }
                    obj.insert(
                        "det_verdict".into(),
                        json!(if det_passed_n == trials {
                            "pass"
                        } else {
                            "fail"
                        }),
                    );
                    if any_judge_err {
                        obj.insert("judge_verdict".into(), json!("error"));
                    }
                    if passed_n == trials {
                        obj.insert("verdict".into(), json!("pass"));
                    } else if passed_n > 0 {
                        obj.insert("verdict".into(), json!("fail"));
                        obj.insert(
                            "reason".into(),
                            json!(format!("Flaky across trials ({passed_n}/{trials} passed).")),
                        );
                    }
                }
                base
            })
            .collect()
    };

    let _ = latencies;
    let summary = build_summary(&records, trials, &hardware_tier, size_mb);
    let judge_errors = summary["judge_errors"].as_u64().unwrap_or(0);
    let grading = match &judge {
        Some(j) => json!({
            "mode": if judge_errors > 0 { "hybrid_degraded" } else { "hybrid" },
            "judge_model": j.model,
            "judge_prompt_sha256": j.prompt_sha256,
        }),
        None => json!({
            "mode": "deterministic",
            "judge_model": null,
            "judge_prompt_sha256": null,
        }),
    };

    let is_on_device = matches!(setting, ModelSetting::OnDevice { .. });
    let effective_context_bytes = context_bytes_override.unwrap_or(if !is_on_device {
        REMOTE_CONTEXT_BYTES
    } else if size_mb.is_some_and(|mb| mb >= 3800.0) {
        DESKTOP_CONTEXT_BYTES
    } else {
        PHONE_CONTEXT_BYTES
    });
    let effective_small_guidance = FORCE_SMALL_GUIDANCE.load(std::sync::atomic::Ordering::Relaxed)
        || (is_on_device && SMALL_GUIDANCE.load(std::sync::atomic::Ordering::Relaxed));
    let effective_config = json!({
        "sim_tier": sim_tier,
        "policy": policy_label,
        "thinking": thinking_raw.as_deref().unwrap_or("default"),
        "thinking_budget": thinking_budget.or(match thinking {
            Some(Thinking::Short) => Some(SHORT_THINKING_TOKENS),
            _ => None,
        }),
        "visible_limit": if is_on_device {
            Some(visible_limit.unwrap_or(DEFAULT_VISIBLE_TOKENS))
        } else {
            visible_limit
        },
        "context_bytes": effective_context_bytes,
        "max_model_calls": MAX_MODEL_CALLS,
        "max_lookups": MAX_LOOKUPS,
        "small_guidance": effective_small_guidance,
    });

    let bundle = json!({
        "schema_version": 1,
        "suite_id": loaded.manifest.suite_id,
        "suite_sha256": loaded.suite_sha256,
        "track": track,
        "grading": grading,
        "config": effective_config,
        "harness": harness_info(),
        "model": {
            "id": model_name.to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-"),
            "name": model_name,
            "quant": quant,
            "size_mb": size_mb,
            "hardware_tier": hardware_tier,
            "hardware": hardware,
            "thinking": thinking_raw,
        },
        "summary": summary,
        "results": records,
    });

    let serialized = serde_json::to_string_pretty(&bundle).unwrap();
    if let Some(path) = out_path {
        fs::write(&path, serialized).map_err(|e| format!("write {path}: {e}"))?;
        eprintln!("Wrote benchmark result to {path}");
    } else {
        println!("{serialized}");
    }
    if judge.is_some() && judge_errors > 0 && !allow_judge_fallback {
        return Err(format!(
            "judge failed on {judge_errors} question(s); refusing to mark run as clean hybrid (pass --allow-judge-fallback to ignore)"
        ));
    }
    Ok(())
}
