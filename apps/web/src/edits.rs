//! A browser form may need the id of its first edit. Run those dependent
//! writes synchronously on one device, with no opportunity to sync between
//! them. Pairing, screen changes, Ask and calendar delivery stay outside.
use crate::args::Args;
use crate::error::{Code, Failure};
use crate::session::Session;
use homefellow_core::{edit_group, Store};
use serde::Deserialize;
use serde_json::{json, Map, Value as Json};
use sha2::{Digest, Sha256};
use std::fs;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Step {
    op: String,
    args: Map<String, Json>,
    link: Option<String>,
    #[serde(default)]
    photo: bool,
}

impl AsMut<Store> for Session {
    fn as_mut(&mut self) -> &mut Store {
        self.ops.device.store_mut()
    }
}

fn photo_path(index: usize) -> String {
    format!("/tmp/group-{index}.jpg")
}

fn bad_photo() -> Failure {
    Failure::new(Code::Unreadable, "Choose a sample picture.")
}

impl Step {
    fn source(&self, first: &str) -> Result<Option<&'static str>, Failure> {
        Ok(match (self.op.as_str(), self.link.as_deref(), first) {
            (_, None, _) => None,
            ("set_colour" | "set_photo", Some("entity"), "add_entity") => Some("id"),
            ("add_photo_pick", Some("collection"), "add_photo_collection") => Some("collection"),
            ("tie_appointment", Some("event"), "add_event") => Some("event"),
            ("set_private", Some("row"), "add_todo" | "add_list") => Some("id"),
            _ => return Err(Failure::arg("Invalid reference to an earlier edit.")),
        })
    }

    pub(super) fn read(
        session: &Session,
        args: &Args,
        request: &mut Json,
    ) -> Result<Vec<Self>, Failure> {
        let steps: Vec<Self> = args.json("steps")?;
        if steps.is_empty() || steps.len() > 256 {
            return Err(Failure::arg("Choose between 1 and 256 edits."));
        }
        for (index, step) in steps.iter().enumerate() {
            if !matches!(
                step.op.as_str(),
                "add_entity"
                    | "change_entity"
                    | "set_colour"
                    | "set_photo"
                    | "add_photo_collection"
                    | "add_photo_pick"
                    | "add_list"
                    | "change_list"
                    | "set_private"
                    | "add_todo"
                    | "change_todo"
                    | "set_timing"
                    | "set_todo_about"
                    | "take_back_tick"
                    | "tick"
                    | "add_event"
                    | "tie_appointment"
                    | "change_own_event"
                    | "set_event_note"
                    | "change_contact"
                    | "set_contact_tags"
                    | "save_service"
                    | "restock_supply"
                    | "remove_service"
                    | "undo"
            ) || step.args.contains_key("path")
                || step.args.contains_key("track_delivery")
                || step
                    .link
                    .as_ref()
                    .is_some_and(|key| index == 0 || step.args.contains_key(key))
            {
                return Err(Failure::arg("This action cannot be grouped."));
            }
            step.source(&steps[0].op)?;
            // The journal can satisfy the whole group before run_step.
            session
                .ops
                .check_personal_app(&step.op, &Args(&step.args))?;
            if step.photo {
                if !matches!(step.op.as_str(), "set_photo" | "add_photo_pick") {
                    return Err(bad_photo());
                }
                // Include the content in the delivery digest without putting
                // files or paths in JSON, the journal or the resulting reply.
                let bytes = fs::read(photo_path(index)).map_err(|_| bad_photo())?;
                if bytes.len() > 1024 * 1024 || !bytes.starts_with(&[0xff, 0xd8]) {
                    return Err(bad_photo());
                }
                request["args"]["steps"][index]["photo"] =
                    json!(hex::encode(Sha256::digest(bytes)));
            }
        }
        Ok(steps)
    }
}

pub(super) fn apply(session: &mut Session, steps: Vec<Step>, id: &str) -> Result<Json, Failure> {
    edit_group(session, |s| {
        let mut first = Json::Null;
        let mut entries = Vec::new();
        let source = steps[0].op.clone();
        for (index, mut step) in steps.into_iter().enumerate() {
            if let (Some(from), Some(to)) = (step.source(&source)?, &step.link) {
                let value = first[from]
                    .as_str()
                    .ok_or_else(|| Failure::arg("Missing edit id."))?;
                step.args.insert(to.clone(), json!(value));
            }
            if step.photo {
                fs::rename(photo_path(index), "/tmp/picked.jpg").map_err(|_| bad_photo())?;
                step.args
                    .insert("path".to_owned(), json!("/tmp/picked.jpg"));
            }
            // The colon cannot occur in a caller's own command id. Keep each
            // save token stable across a lost journal response.
            let token = format!("form:{id}:{index}");
            let result = s.run_step(&step.op, &Args(&step.args), None, Some(token));
            if step.photo {
                let _ = fs::remove_file("/tmp/picked.jpg");
            }
            let reply = result?;
            if let Some(entry) = reply["entry"].as_str() {
                entries.push(entry.to_owned());
            }
            if index == 0 {
                first = reply;
            }
        }
        first["entry"] = if entries.is_empty() {
            Json::Null
        } else {
            json!(entries)
        };
        Ok(first)
    })
}
