//! Ask voice commands: bundled voice model catalog and per-device tier plan, device-local voice
//! settings (selected Pocket TTS preset voice, read-aloud mode, wake word), household STT
//! keyterms, and presentation-layer spoken text chunking.

use std::sync::OnceLock;

use homefellow_voice::{
    clean_for_speech, household_keyterms, voice_models, SentenceChunker, VoiceCatalog,
    VoiceSettings, VOICE_SETTING_KEY,
};
use serde_json::{json, Value as Json};

use crate::args::{to_json, Args};
use crate::error::Failure;
use crate::session::Session;

const KNOWN_PLATFORMS: &[&str] = &["ios", "android", "macos"];

fn catalog() -> &'static VoiceCatalog {
    static CATALOG: OnceLock<VoiceCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| voice_models().expect("bundled assets/lists/voice_models.json is valid"))
}

impl Session {
    /// Runs one of Ask's voice commands, or says it isn't one.
    pub(crate) fn voice_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "voice_catalog" => self.voice_catalog(a),
            "voice_settings" => self.voice_settings(),
            "set_voice_settings" => self.set_voice_settings(a),
            "voice_keyterms" => self.voice_keyterms(),
            "voice_prepare_spoken" => Self::voice_prepare_spoken(a),
            _ => return None,
        })
    }

    fn voice_catalog(&self, a: &Args) -> Result<Json, Failure> {
        let cat = catalog();
        let platform = match a.opt_text("platform")? {
            None => None,
            Some(p) if KNOWN_PLATFORMS.contains(&p.as_str()) => Some(p),
            Some(p) => {
                return Err(Failure::arg(format!(
                    "\"platform\" must be ios, android or macos, not {p:?}"
                )))
            }
        };

        let memory_bytes = match a.raw("memory_bytes") {
            None | Some(Json::Null) => None,
            Some(v) => match v.as_u64() {
                Some(n) if n > 0 => Some(n),
                _ => {
                    return Err(Failure::arg(
                        "\"memory_bytes\" must be a positive whole number",
                    ))
                }
            },
        };

        let is_32bit_arm = a.flag("is_32bit_arm", false)?;
        let has_home_node = a.flag("has_home_node", false)?;

        let models: Vec<_> = match &platform {
            Some(p) => cat
                .models
                .iter()
                .filter(|m| m.supports_platform(p))
                .collect(),
            None => cat.models.iter().collect(),
        };

        let plan = match (&platform, memory_bytes) {
            (Some(p), Some(mem)) => Some(cat.recommend_plan(p, mem, is_32bit_arm, has_home_node)),
            _ => None,
        };

        Ok(json!({
            "models": to_json(&models)?,
            "voices": to_json(&cat.tts_voices())?,
            "plan": to_json(&plan)?,
        }))
    }

    fn voice_settings(&self) -> Result<Json, Failure> {
        let cat = catalog();
        let settings = self
            .ops
            .device
            .store()
            .local_get(VOICE_SETTING_KEY)?
            .and_then(|raw| serde_json::from_str::<VoiceSettings>(&raw).ok())
            .and_then(|s| s.checked(cat).ok())
            .unwrap_or_default();
        Ok(json!({ "settings": to_json(&settings)? }))
    }

    fn set_voice_settings(&mut self, a: &Args) -> Result<Json, Failure> {
        let cat = catalog();
        let saved = match a.raw("settings") {
            None | Some(Json::Null) => {
                self.ops
                    .device
                    .store_mut()
                    .local_remove(VOICE_SETTING_KEY)?;
                VoiceSettings::default()
            }
            Some(raw) => {
                let parsed: VoiceSettings = serde_json::from_value(raw.clone())
                    .map_err(|e| Failure::arg(format!("invalid voice settings: {e}")))?;
                let checked = parsed
                    .checked(cat)
                    .map_err(|e| Failure::arg(e.to_string()))?;
                let text = serde_json::to_string(&checked)
                    .map_err(|e| Failure::arg(format!("could not encode voice settings: {e}")))?;
                self.ops
                    .device
                    .store_mut()
                    .local_set(VOICE_SETTING_KEY, &text)?;
                checked
            }
        };
        Ok(json!({ "settings": to_json(&saved)? }))
    }

    fn voice_keyterms(&self) -> Result<Json, Failure> {
        let lists = self.ops.device.store().home_lists()?;
        let mut names = Vec::new();
        for summary in lists
            .people
            .iter()
            .chain(&lists.animals)
            .chain(&lists.vehicles)
            .chain(&lists.appliances)
            .chain(&lists.providers)
        {
            names.push(summary.name.as_str());
        }
        let keyterms = household_keyterms(&names);
        Ok(json!({ "keyterms": to_json(&keyterms)? }))
    }

    fn voice_prepare_spoken(a: &Args) -> Result<Json, Failure> {
        let raw = match a.raw("text") {
            Some(Json::String(s)) if s.len() <= crate::args::MAX_TEXT => s.as_str(),
            Some(Json::String(_)) => {
                return Err(Failure::arg(format!(
                    "\"text\" is longer than {} bytes",
                    crate::args::MAX_TEXT
                )))
            }
            _ => return Err(Failure::arg("missing text field \"text\"")),
        };
        let finish = a.flag("finish", true)?;
        let cleaned = clean_for_speech(raw);
        let mut chunker = SentenceChunker::new();
        if let Some(previous) = a.opt_text("previous")? {
            // Reconstruct the per-answer position without retaining text between
            // calls. Only completed chunks were sent to the speaker last time.
            chunker.push_cumulative(&previous);
        }
        let chunks = if finish {
            chunker.finish(raw)
        } else {
            chunker.push_cumulative(raw)
        };
        Ok(json!({
            "cleaned": cleaned,
            "chunks": chunks,
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::sync::Arc;

    use homefellow_mailbox::http::{Logging, Server};
    use homefellow_mailbox::{Config, MailboxService, MemoryStorage, SystemClock};
    use serde_json::{json, Value as Json};
    use tempfile::TempDir;

    use crate::Session;

    fn run(session: &mut Session, cmd: Json) -> Json {
        let raw = session.run(&cmd.to_string());
        serde_json::from_str(&raw).expect("valid JSON reply")
    }

    #[test]
    fn voice_catalog_settings_keyterms_and_spoken_roundtrip() {
        let service = Arc::new(MailboxService::new(
            MemoryStorage::new(),
            Arc::new(SystemClock),
            Config::default(),
        ));
        let server = Server::start(
            TcpListener::bind("127.0.0.1:0").unwrap(),
            service,
            Logging::Off,
        )
        .unwrap();
        let url = format!("http://{}", server.addr());

        let dir = TempDir::new().unwrap();
        let mut session = Session::open(dir.path()).unwrap();

        // Start a Riveras household so voice_keyterms has real entities.
        let started = run(
            &mut session,
            json!({"do": "start", "mailbox": url, "household": "The Riveras", "name": "Sam"}),
        );
        assert_eq!(started["ok"], true, "start failed: {started}");

        for entity in [
            json!({"name": "Nora", "fields": {"type": "person", "role": "child"}}),
            json!({"name": "Biscuit", "fields": {"type": "animal", "kind": "dog"}}),
            json!({"name": "Paws & Claws", "fields": {"type": "provider", "does": "vet"}}),
            json!({"name": "Honda CR-V", "fields": {"type": "vehicle", "kind": "car"}}),
        ] {
            let added = run(&mut session, json!({"do": "add_entity", "entity": entity}));
            assert_eq!(added["ok"], true, "add_entity failed: {added}");
        }

        // 1. voice_catalog for an iPhone and for a 1 GB 32-bit Android picture frame.
        let phone = run(
            &mut session,
            json!({"do": "voice_catalog", "platform": "ios", "memory_bytes": 6_000_000_000u64}),
        );
        assert_eq!(phone["ok"], true);
        assert_eq!(phone["plan"]["tts_id"], "pocket-tts-int8");
        assert_eq!(phone["plan"]["tts_strategy"], "on_device");
        assert_eq!(phone["plan"]["stt_id"], "moonshine-base-en");
        assert_eq!(phone["plan"]["sequential_unload"], false);

        let frame = run(
            &mut session,
            json!({
                "do": "voice_catalog",
                "platform": "android",
                "memory_bytes": 1_000_000_000u64,
                "is_32bit_arm": true,
                "has_home_node": true
            }),
        );
        assert_eq!(frame["ok"], true);
        assert_eq!(frame["plan"]["stt_id"], "moonshine-tiny-en");
        assert_eq!(frame["plan"]["tts_strategy"], "home_node");
        assert!(frame["plan"]["tts_id"].is_null());

        // 2. voice_settings defaults -> update -> persist -> invalid rejected -> reset.
        let initial = run(&mut session, json!({"do": "voice_settings"}));
        assert_eq!(initial["ok"], true);
        assert_eq!(initial["settings"]["voice_id"], "alba");
        assert_eq!(initial["settings"]["wake_word_enabled"], false);

        let updated = run(
            &mut session,
            json!({
                "do": "set_voice_settings",
                "settings": {
                    "read_aloud": "always",
                    "voice_id": "marius",
                    "speech_rate": 1.1,
                    "wake_word_enabled": true,
                    "wake_phrase": "Hey Homefellow",
                    "auto_send_on_pause": true,
                    "follow_up_window_secs": 8
                }
            }),
        );
        assert_eq!(updated["ok"], true, "set_voice_settings failed: {updated}");
        assert_eq!(updated["settings"]["voice_id"], "marius");
        assert_eq!(updated["settings"]["wake_word_enabled"], true);

        let reread = run(&mut session, json!({"do": "voice_settings"}));
        assert_eq!(reread["settings"]["voice_id"], "marius");
        assert_eq!(reread["settings"]["read_aloud"], "always");

        let bad = run(
            &mut session,
            json!({"do": "set_voice_settings", "settings": {"voice_id": "robot9000"}}),
        );
        assert_eq!(bad["ok"], false);
        assert_eq!(bad["error"], "bad_argument");

        let reset = run(
            &mut session,
            json!({"do": "set_voice_settings", "settings": null}),
        );
        assert_eq!(reset["ok"], true);
        assert_eq!(reset["settings"]["voice_id"], "alba");

        // 3. voice_keyterms reads household entities for STT biasing.
        let kt = run(&mut session, json!({"do": "voice_keyterms"}));
        assert_eq!(kt["ok"], true);
        let terms: Vec<String> = serde_json::from_value(kt["keyterms"].clone()).unwrap();
        for expected in ["Sam", "Nora", "Biscuit", "Paws & Claws", "Honda CR-V"] {
            assert!(
                terms.iter().any(|t| t == expected),
                "missing {expected:?} in {terms:?}"
            );
        }

        // 4. voice_prepare_spoken cleans <think> & Markdown and chunks cleanly.
        let spoken = run(
            &mut session,
            json!({
                "do": "voice_prepare_spoken",
                "text": "<think>Check groomer</think>**Biscuit** was groomed March 12. Next due May 7.",
                "finish": true
            }),
        );
        assert_eq!(spoken["ok"], true);
        assert_eq!(
            spoken["chunks"],
            json!(["Biscuit was groomed March 12.", "Next due May 7."])
        );

        // The next cumulative update finishes the piece after the last
        // sentence. Neither repeat the first sentence nor drop "Next due".
        let first = "**Biscuit** was groomed March 12. Next due";
        let partial = run(
            &mut session,
            json!({"do": "voice_prepare_spoken", "text": first, "finish": false}),
        );
        assert_eq!(partial["chunks"], json!(["Biscuit was groomed March 12."]));
        let rest = run(
            &mut session,
            json!({"do": "voice_prepare_spoken", "previous": first,
                   "text": "**Biscuit** was groomed March 12. Next due May 7."}),
        );
        assert_eq!(rest["chunks"], json!(["Next due May 7."]));
        let reset = run(
            &mut session,
            json!({"do": "voice_prepare_spoken", "previous": first, "text": "A different answer."}),
        );
        assert_eq!(reset["chunks"], json!(["A different answer."]));
        for invalid in [json!(true), json!("a".repeat(crate::args::MAX_TEXT + 1))] {
            let reply = run(
                &mut session,
                json!({"do": "voice_prepare_spoken", "previous": invalid, "text": "Here."}),
            );
            assert_eq!(reply["ok"], false);
            assert_eq!(reply["error"], "bad_argument");
        }
    }
}
