//! Ask's commands: asking, stepping a question along, stopping it, this device's chats, and the model Ask uses.
//! Each returns at once; a model call runs in the background inside the core, and the app calls `ask_step`
//! again for its progress. The list, with each command's fields and reply, is at the end of this file.
//!
//! Ask's refusals are their own codes (`ask_unreachable`, `ask_no_model`, …).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use homefellow_core::ask::{
    AskChangesMode, AskChangesPolicy, AskError, Asker, ModelSetting, Progress,
};
use serde_json::{json, Value as Json};

use crate::args::{to_json, Args};
use crate::error::Failure;
use crate::session::Session;

/// Multiple handles on the same open copy can stop one another's
/// questions. The registry retains no conversations when the handles
/// close. Weights remain in the separate model cache.
type Engines = HashMap<(PathBuf, String), Weak<Asker>>;

pub(crate) struct AskSession {
    path: PathBuf,
    scope: homefellow_core::DeviceAccess,
    runtime: Arc<Asker>,
}

impl AskSession {
    pub fn open(
        path: &std::path::Path,
        store: &mut homefellow_core::Store,
    ) -> Result<Self, Failure> {
        let path = path
            .canonicalize()
            .map_err(|_| Failure::new(crate::Code::Storage, "Cannot find the open copy."))?;
        store.retire_stale_questions()?;
        let scope = store.device_access()?;
        Ok(Self::bound(path, scope))
    }

    fn bound(path: PathBuf, scope: homefellow_core::DeviceAccess) -> Self {
        static ENGINES: OnceLock<Mutex<Engines>> = OnceLock::new();
        let mut engines = ENGINES
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        engines.retain(|_, engine| engine.strong_count() > 0);
        let key = (path.clone(), scope.revision());
        let runtime = engines
            .get(&key)
            .and_then(Weak::upgrade)
            .unwrap_or_else(|| {
                let engine = Arc::new(Asker::new());
                engines.insert(key, Arc::downgrade(&engine));
                engine
            });
        Self {
            path,
            scope,
            runtime,
        }
    }

    pub fn refresh(&mut self, store: &homefellow_core::Store) -> Result<bool, Failure> {
        let scope = store.device_access()?;
        if self.scope == scope {
            return Ok(false);
        }
        self.runtime.pause_running();
        *self = Self::bound(self.path.clone(), scope);
        Ok(true)
    }
}

/// The folder the app keeps model files in, if given. Only a path that is absolute is taken.
fn models_folder(a: &Args) -> Result<Option<PathBuf>, Failure> {
    match a.opt_text("models_folder")? {
        None => Ok(None),
        Some(p) if p.len() <= 4096 && p.starts_with('/') => Ok(Some(PathBuf::from(p))),
        Some(_) => Err(Failure::arg("\"models_folder\" must be an absolute path")),
    }
}

impl Session {
    /// Runs one of Ask's commands, or says it isn't one.
    pub(crate) fn ask_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        if let Some(reply) = self.ops.ask_card(name, a) {
            return Some(reply);
        }
        Some(match name {
            "ask" => self.ask(a),
            "ask_step" => self.ask_step(a),
            "ask_stop" => self.ask_stop(a),
            "ask_chats" => self
                .ops
                .device
                .store()
                .chats()
                .map_err(Failure::from)
                .and_then(|c| Ok(json!({ "chats": to_json(&c)? }))),
            "ask_chat" => self.ask_chat(a),
            "ask_delete_chat" => self.ask_delete_chat(a),
            "ask_model" => ModelSetting::load(self.ops.device.store())
                .map_err(Failure::from)
                .and_then(|m| Ok(json!({ "model": to_json(&m)? }))),
            "set_ask_model" => self.set_ask_model(a),
            "ask_changes_policy" => AskChangesPolicy::load(self.ops.device.store())
                .map_err(Failure::from)
                .and_then(|p| Ok(json!({ "policy": to_json(&p)? }))),
            "set_ask_changes_policy" => self.set_ask_changes_policy(a),
            "test_ask_model" => self.test_ask_model(a),
            "ask_warm" => self.ask_warm(a),
            "ask_log_note" => self.ask_log_note(a),
            "ask_speed_check" => self.ask_speed_check(a),
            "ask_speed_check_state" => {
                let (running, done, total) = self.asker.runtime.speed_check_state();
                Ok(json!({ "running": running, "done": done, "total": total }))
            }
            "ask_pause" => Ok(json!({ "paused": self.asker.runtime.pause_running() })),
            "ask_release_model" => {
                self.asker.runtime.release_model();
                Ok(json!({ "released": true }))
            }
            "ask_warm_stop" => {
                self.asker.runtime.stop_warm();
                Ok(json!({ "stopped": true }))
            }
            "test_ask_model_result" => {
                let test = a.text("test").and_then(|t| {
                    if t.len() <= 64 {
                        Ok(t)
                    } else {
                        Err(Failure::arg("\"test\" is too long"))
                    }
                });
                test.and_then(|t| match self.asker.runtime.test_result(&t)? {
                    None => Ok(json!({ "state": "working" })),
                    Some(took) => Ok(
                        json!({ "state": "done", "seconds": (took.as_millis() as f64) / 1000.0 }),
                    ),
                })
            }
            _ => return None,
        })
    }

    fn ask(&mut self, a: &Args) -> Result<Json, Failure> {
        // Longer than any text field is still Ask's own refusal, so a long paste is told apart from a bad field;
        // shorter ones are measured by Ask itself.
        if let Some(Json::String(q)) = a.raw("question") {
            if q.len() > crate::args::MAX_TEXT && !q.trim().is_empty() {
                return Err(Failure::from(AskError::QuestionTooLong));
            }
        }
        let question = a.text("question")?;
        let chat = a.opt_row("chat")?;
        let (chat, turn) = self.asker.runtime.begin_question(
            self.ops.device.store_mut(),
            chat.as_ref(),
            &question,
        )?;
        Ok(json!({ "chat": chat.to_text(), "turn":turn }))
    }

    fn ask_step(&mut self, a: &Args) -> Result<Json, Failure> {
        let chat = a.row("chat")?;
        let today = a.date("today")?;
        let folder = models_folder(a)?;
        let setting = ModelSetting::load(self.ops.device.store())?
            .ok_or_else(|| Failure::from(AskError::NoModel))?;
        match self.asker.runtime.step_for(
            self.ops.device.store_mut(),
            &chat,
            today,
            &setting,
            folder.as_deref(),
            a.opt_row("turn")?.as_ref(),
        )? {
            Progress::Working {
                looked_up,
                partial,
                stage,
                running,
            } => Ok(
                json!({ "state": "working", "looked_up": to_json(&looked_up)?, "partial": partial, "stage": to_json(&stage)?, "running": to_json(&running)? }),
            ),
            Progress::Done(line) => Ok(json!({ "state": "done", "line": to_json(&line)? })),
        }
    }

    fn ask_stop(&mut self, a: &Args) -> Result<Json, Failure> {
        let chat = a.row("chat")?;
        let line = self.asker.runtime.stop_for(
            self.ops.device.store_mut(),
            &chat,
            a.opt_row("turn")?.as_ref(),
        )?;
        Ok(json!({ "line": to_json(&line)? }))
    }

    fn ask_chat(&mut self, a: &Args) -> Result<Json, Failure> {
        let chat = a.row("chat")?;
        let lines = self.ops.device.store().chat_lines(&chat)?;
        let waiting = lines
            .last()
            .is_some_and(|l| l.speaker == homefellow_core::ask::Speaker::Person);
        Ok(
            json!({ "lines": to_json(&lines)?, "waiting": waiting, "working": self.asker.runtime.is_working(&chat) }),
        )
    }

    fn ask_delete_chat(&mut self, a: &Args) -> Result<Json, Failure> {
        let chat = a.row("chat")?;
        // A question still running there is stopped first, so nothing is left running for a chat that's gone.
        self.asker.runtime.stop_for(
            self.ops.device.store_mut(),
            &chat,
            a.opt_row("turn")?.as_ref(),
        )?;
        self.ops.device.store_mut().delete_chat(&chat)?;
        Ok(json!({ "deleted": chat.to_text() }))
    }

    fn set_ask_model(&mut self, a: &Args) -> Result<Json, Failure> {
        let expected = a
            .raw("if_model")
            .map(|_| a.opt_json("if_model"))
            .transpose()?;
        let kept =
            ModelSetting::replace(self.ops.device.store_mut(), expected, a.opt_json("model")?)?;
        Ok(json!({ "model": to_json(&kept)? }))
    }

    fn set_ask_changes_policy(&mut self, a: &Args) -> Result<Json, Failure> {
        let mut policy = if let Some(p) = a.opt_json::<AskChangesPolicy>("policy")? {
            p
        } else {
            let mut cur = AskChangesPolicy::load(self.ops.device.store())?;
            if let Some(m) = a.opt_json::<AskChangesMode>("mode")? {
                cur.mode = m;
            }
            if let Some(overrides) = a
                .opt_json::<std::collections::BTreeMap<String, AskChangesMode>>(
                    "domain_overrides",
                )?
            {
                cur.domain_overrides = overrides;
            }
            cur
        };
        policy = policy.save(self.ops.device.store_mut())?;
        Ok(json!({ "policy": to_json(&policy)? }))
    }

    /// Starts Ask's speed check in the background, for the model files given (in the models folder): three questions
    /// against a built-in household, as shipped and with thinking off, written to Ask's log as one table.
    fn ask_speed_check(&mut self, a: &Args) -> Result<Json, Failure> {
        let folder =
            models_folder(a)?.ok_or_else(|| Failure::arg("\"models_folder\" is needed"))?;
        let today = a.date("today")?;
        let files = a.opt_json::<Vec<String>>("files")?.unwrap_or_default();
        let files: Vec<String> = files
            .into_iter()
            .filter(|f| {
                ModelSetting::OnDevice {
                    file: f.clone(),
                    thinking: None,
                }
                .checked()
                .is_ok()
            })
            .take(4)
            .collect();
        self.asker
            .runtime
            .start_speed_check(&folder, files, today)?;
        Ok(json!({ "started": true }))
    }

    /// Adds the app's line to Ask's log (the phone's model, memory and temperature; a question's start or end): numbers,
    /// flags and short words only. The log is beside the models folder.
    fn ask_log_note(&mut self, a: &Args) -> Result<Json, Failure> {
        let folder =
            models_folder(a)?.ok_or_else(|| Failure::arg("\"models_folder\" is needed"))?;
        let note = a
            .opt_json::<Json>("note")?
            .ok_or_else(|| Failure::arg("\"note\" is needed"))?;
        let kept = folder
            .parent()
            .is_some_and(|f| homefellow_core::ask::telemetry::note(f, &note));
        Ok(json!({ "kept": kept }))
    }

    /// Has the chosen model read the guidance in the background, so the first question is quicker; nothing is
    /// asked. `ask_warm_stop` stops it.
    fn ask_warm(&mut self, a: &Args) -> Result<Json, Failure> {
        let today = a.date("today")?;
        let folder = models_folder(a)?;
        let Some(setting) = ModelSetting::load(self.ops.device.store())? else {
            return Ok(json!({ "warming": false }));
        };
        let started =
            self.asker
                .runtime
                .warm(self.ops.device.store(), today, &setting, folder.as_deref())?;
        Ok(json!({ "warming": started }))
    }

    /// Starts a test of a model, the one given or the one chosen, in the background: `test_ask_model_result`
    /// says how it went. Nothing waits on the model here.
    fn test_ask_model(&mut self, a: &Args) -> Result<Json, Failure> {
        let folder = models_folder(a)?;
        let setting = match a.opt_json::<ModelSetting>("model")? {
            Some(m) => m.checked()?,
            None => ModelSetting::load(self.ops.device.store())?
                .ok_or_else(|| Failure::from(AskError::NoModel))?,
        };
        let test = self.asker.runtime.start_test(&setting, folder.as_deref())?;
        Ok(json!({ "test": test }))
    }
}

// The commands:
//
// | Command | Fields | Reply |
// |---|---|---|
// | `ask` | `question`, `chat` (optional: a new chat without it) | `chat`, `turn` |
// | `ask_step` | `chat`, optional `turn`, `today` (YYYY-MM-DD, the household's), `models_folder` (absolute, for a model on the device) | `state` `working` with `looked_up` and `partial`, or `done` with `line` |
// | `ask_stop` | `chat`, optional `turn` | `line`, or null when nothing was waiting |
// | `ask_chats` | | `chats`: `id`, `title`, `started_at`, `last_at`, newest first |
// | `ask_chat` | `chat` | `lines`; `waiting` (a question has no answer yet); `working` (a model call is running) |
// | `ask_delete_chat` | `chat` | `deleted` |
// | `ask_model` | | `model`: `{"kind":"on_device","file":…}`, `{"kind":"address","url":…,"model":…}` or null |
// | `set_ask_model` | `model` (null forgets it), optional `if_model` (the original choice, including null) | `model`, as kept |
// | `test_ask_model` | `model` (optional: the chosen one without it), `models_folder` | `test`, its id |
// | `test_ask_model_result` | `test` | `state` `working`, or `done` with `seconds`; or Ask's refusal |

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use serde_json::{json, Value as Json};

    use crate::Session;

    fn go(s: &mut Session, cmd: Json) -> Json {
        serde_json::from_str(&s.run(&cmd.to_string())).unwrap()
    }

    /// An address where something takes the call and then says nothing, ever.
    fn silent() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut held = Vec::new();
            for mut s in listener.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                held.push(s);
            }
        });
        url
    }

    #[test]
    fn a_delayed_model_choice_cannot_replace_or_forget_the_new_selection() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::open(&dir.path().join("sam")).unwrap();
        let a = json!({"kind":"on_device", "file":"A.gguf"});
        let b = json!({"kind":"on_device", "file":"B.gguf", "thinking":"short"});
        let choose = |s: &mut Session, previous: &Json, next: &Json| {
            go(
                s,
                json!({"do":"set_ask_model", "if_model":previous, "model":next}),
            )
        };
        assert_eq!(choose(&mut s, &Json::Null, &a)["model"], a);
        assert_eq!(choose(&mut s, &Json::Null, &b)["error"], "record_changed");
        assert_eq!(choose(&mut s, &a, &b)["model"], b);
        assert_eq!(choose(&mut s, &a, &Json::Null)["error"], "record_changed");
        assert_eq!(
            choose(&mut s, &json!(false), &Json::Null)["error"],
            "bad_argument"
        );
        assert_eq!(go(&mut s, json!({"do":"ask_model"}))["model"], b);
        assert_eq!(choose(&mut s, &b, &Json::Null)["model"], Json::Null);
        // A V1 caller may still send the original form without the condition.
        assert_eq!(
            go(&mut s, json!({"do":"set_ask_model","model":a}))["model"],
            a
        );
    }

    #[test]
    fn asking_with_no_model_or_an_unreachable_one_is_refused_by_kind() {
        std::env::set_var("GOOSE_PROVIDER_SKIP_BACKOFF", "true");
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::open(&dir.path().join("sam")).unwrap();
        assert_eq!(go(&mut s, json!({"do": "ask_model"}))["model"], Json::Null);
        assert_eq!(go(&mut s, json!({"do": "ask_chats"}))["chats"], json!([]));
        let chat = go(
            &mut s,
            json!({"do": "ask", "question": "What's on this weekend?"}),
        )["chat"]
            .as_str()
            .unwrap()
            .to_owned();

        let r = go(
            &mut s,
            json!({"do": "ask_step", "chat": chat, "today": "2026-11-24"}),
        );
        assert_eq!(
            (r["ok"].clone(), r["error"].clone()),
            (json!(false), json!("ask_no_model"))
        );

        // An address with nothing there; what's kept is what was checked.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let kept = go(
            &mut s,
            json!({"do": "set_ask_model", "model": {"kind": "address", "url": format!("http://127.0.0.1:{port}"), "model": "m"}}),
        );
        assert_eq!(kept["model"]["url"], format!("http://127.0.0.1:{port}/v1"));
        assert_eq!(
            go(&mut s, json!({"do": "ask_model"}))["model"],
            kept["model"]
        );
        let mut last = Json::Null;
        for _ in 0..5000 {
            last = go(
                &mut s,
                json!({"do": "ask_step", "chat": chat, "today": "2026-11-24"}),
            );
            if last["state"] != "working" {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        // Without the agent in this build, the step says so, typed.
        let want = if homefellow_core::ask::AGENT {
            "ask_unreachable"
        } else {
            "ask_unavailable"
        };
        assert_eq!(last["error"], want, "{last}");
        let started = go(&mut s, json!({"do": "test_ask_model"}));
        if homefellow_core::ask::AGENT {
            let test = started["test"].as_str().unwrap().to_owned();
            let mut r = Json::Null;
            for _ in 0..5000 {
                r = go(&mut s, json!({"do": "test_ask_model_result", "test": test}));
                if r["state"] != "working" {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(r["error"], "ask_unreachable", "{r}");
            assert_eq!(
                go(&mut s, json!({"do": "test_ask_model_result", "test": test}))["error"],
                "ask_no_such_test",
                "collected once"
            );
        } else {
            assert_eq!(started["error"], "ask_unavailable");
        }

        let c = go(&mut s, json!({"do": "ask_chat", "chat": chat}));
        assert_eq!(
            (c["waiting"].clone(), c["working"].clone()),
            (json!(true), json!(false))
        );
        assert_eq!(c["lines"][0]["speaker"], "person");
        let stopped = go(&mut s, json!({"do": "ask_stop", "chat": chat}));
        assert_eq!(stopped["line"]["ending"], "stopped");
        assert_eq!(
            go(&mut s, json!({"do": "ask_chats"}))["chats"][0]["title"],
            "What's on this weekend?"
        );
        assert_eq!(
            go(&mut s, json!({"do": "ask_delete_chat", "chat": chat}))["deleted"],
            chat
        );
        assert_eq!(
            go(&mut s, json!({"do": "ask_chat", "chat": chat}))["error"],
            "ask_no_such_chat"
        );
        assert_eq!(
            go(&mut s, json!({"do": "set_ask_model", "model": null}))["model"],
            Json::Null
        );
    }

    #[test]
    fn a_save_during_a_test_of_a_model_does_not_wait_for_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::open(&dir.path().join("sam")).unwrap();
        go(
            &mut s,
            json!({"do": "set_ask_model", "model": {"kind": "address", "url": silent(), "model": "m"}}),
        );
        let t = Instant::now();
        let started = go(&mut s, json!({"do": "test_ask_model"}));
        assert!(
            t.elapsed() < Duration::from_millis(500),
            "starting a test took {:?}",
            t.elapsed()
        );
        if homefellow_core::ask::AGENT {
            let test = started["test"].as_str().unwrap().to_owned();
            // The model is silent; a save and a read go straight through meanwhile.
            let t = Instant::now();
            let saved = go(
                &mut s,
                json!({"do": "add_entity", "entity": {"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}}),
            );
            assert!(
                t.elapsed() < Duration::from_millis(500),
                "a save during a test took {:?}: {saved}",
                t.elapsed()
            );
            assert_eq!(
                go(&mut s, json!({"do": "test_ask_model_result", "test": test}))["state"],
                "working"
            );
        }
    }

    #[test]
    fn every_ask_refusal_has_its_own_code() {
        let all: Vec<&str> = crate::Code::ALL.iter().map(|c| c.as_str()).collect();
        for code in homefellow_core::ask::ERROR_CODES
            .iter()
            .filter(|c| **c != "ask_core")
        {
            assert!(all.contains(code), "{code} has no code in the ffi");
        }
    }

    #[test]
    fn bad_fields_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::open(&dir.path().join("sam")).unwrap();
        // Blank text is this layer's own refusal; a question too long for Ask is Ask's own, however long.
        assert_eq!(
            go(&mut s, json!({"do": "ask", "question": "  "}))["error"],
            "bad_argument"
        );
        for len in [
            homefellow_core::ask::MAX_QUESTION + 1,
            crate::args::MAX_TEXT + 1,
        ] {
            let long = go(&mut s, json!({"do": "ask", "question": "x".repeat(len)}));
            assert_eq!(long["error"], "ask_question_too_long", "{long}");
        }
        let fits = go(
            &mut s,
            json!({"do": "ask", "question": format!("  {}  ", "x".repeat(homefellow_core::ask::MAX_QUESTION))}),
        );
        assert!(fits["chat"].is_string(), "{fits}");
        assert_eq!(
            go(&mut s, json!({"do": "ask", "question": 4}))["error"],
            "bad_argument"
        );
        assert_eq!(
            go(
                &mut s,
                json!({"do": "ask_step", "chat": "nope", "today": "2026-11-24"})
            )["error"],
            "bad_argument"
        );
        let bad = go(
            &mut s,
            json!({"do": "set_ask_model", "model": {"kind": "address", "url": "ftp://x", "model": "m"}}),
        );
        assert_eq!(bad["error"], "ask_bad_address");
        let far = go(
            &mut s,
            json!({"do": "set_ask_model", "model": {"kind": "address", "url": "http://203.0.113.5:8080", "model": "m"}}),
        );
        assert_eq!(far["error"], "ask_not_home_network");
        assert_eq!(
            go(
                &mut s,
                json!({"do": "set_ask_model", "model": {"kind": "elsewhere"}})
            )["error"],
            "bad_argument"
        );
        assert_eq!(
            go(
                &mut s,
                json!({"do": "test_ask_model_result", "test": "nothing"})
            )["error"],
            "ask_no_such_test"
        );
        let chat = go(&mut s, json!({"do": "ask", "question": "Hi"}))["chat"].clone();
        assert_eq!(
            go(
                &mut s,
                json!({"do": "ask_step", "chat": chat, "today": "2026-11-24", "models_folder": "relative"})
            )["error"],
            "bad_argument"
        );
    }

    #[test]
    fn changes_policy_and_missing_proposal_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let mut s = Session::open(&d.path().join("sam")).unwrap();
        let pol = go(&mut s, json!({"do": "ask_changes_policy"}));
        assert_eq!(pol["policy"]["mode"], "confirm_all");

        let updated = go(
            &mut s,
            json!({"do": "set_ask_changes_policy", "mode": "auto_add"}),
        );
        assert_eq!(updated["policy"]["mode"], "auto_add");
        let reloaded = go(&mut s, json!({"do": "ask_changes_policy"}));
        assert_eq!(reloaded["policy"]["mode"], "auto_add");

        let chat = go(&mut s, json!({"do": "ask", "question": "Add milk"}))["chat"].clone();
        let miss = go(
            &mut s,
            json!({"do": "ask_dismiss_proposal", "chat": chat, "message": "missing", "proposal": "prop_1"}),
        );
        assert_eq!(miss["error"], "ask_no_such_proposal");
    }
}
