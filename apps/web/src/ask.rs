//! Browser Ask uses the native chat tables, guidance and proposal engine. A
//! worker can request structured calls and return prose. The core supplies
//! the list of validated drafts and the receipts kept with the answer.
use crate::{
    args::Args,
    error::{Code, Failure},
    session::Session,
};
use homefellow_core::ask::{
    self, AskChangesMode, AskChangesPolicy, Asker, Ending, LocalTool, TurnTools,
};
use homefellow_protocol::RowId;
use serde_json::{json, Value as Json};

#[derive(Default)]
pub struct Turn {
    chat: Option<RowId>,
    question: Option<String>,
    access: Option<String>,
    tools: TurnTools,
}

impl Session {
    // The same person may already be back by the end of the sync. Retire
    // the old turn at the access boundary, independently of mounted views.
    pub fn interrupt_private_turn(&mut self) -> Result<(), Failure> {
        if self.turn.chat.is_none() {
            return Ok(());
        }
        if self.ops.device.store().on_family_screen()?
            || self.turn.access.is_none()
            || self.turn.access != self.ops.access_revision()?
        {
            self.ops.device.store_mut().retire_stale_questions()?;
            self.turn = Turn::default();
        }
        Ok(())
    }

    fn finish_stopped(&mut self, chat: &RowId) -> Result<ask::ChatLine, Failure> {
        let line = Asker::new().finish_local_turn(
            self.ops.device.store_mut(),
            chat,
            "",
            &self.turn.tools,
            Ending::Stopped,
        )?;
        self.turn = Turn::default();
        Ok(line)
    }

    pub fn ask(&mut self, name: &str, a: &Args) -> Result<Json, Failure> {
        if self.ops.device.store().hides_private()? {
            return Err(Failure::new(Code::NotOnAScreen, "Ask is personal."));
        }
        self.interrupt_private_turn()?;
        let by = self.ops.author()?;
        let asker = Asker::new();
        match name {
            "ask_policy" => {
                return Ok(json!({"policy":AskChangesPolicy::load(self.ops.device.store())?}))
            }
            "ask_set_policy" => {
                let policy = AskChangesPolicy {
                    mode: if a.flag("auto", false)? {
                        AskChangesMode::AutoAdd
                    } else {
                        AskChangesMode::ConfirmAll
                    },
                    ..Default::default()
                };
                return Ok(json!({"policy":policy.save(self.ops.device.store_mut())?}));
            }
            "ask_chats" => return Ok(json!({"chats":self.ops.device.store().chats()?})),
            "ask_begin" => {
                let question = a.text("question")?;
                if self.turn.chat.is_some() {
                    return Err(Failure::arg("A question is already running."));
                }
                let access = self.ops.access_revision()?;
                let chat = asker.ask(
                    self.ops.device.store_mut(),
                    a.opt_row("chat")?.as_ref(),
                    &question,
                )?;
                let text = asker.local_question(self.ops.device.store(), &chat)?;
                let turn = self
                    .ops
                    .device
                    .store()
                    .ask_turn(&chat)?
                    .ok_or(ask::AskError::NothingAsked)?;
                self.turn = Turn {
                    question: Some(turn.clone()),
                    access,
                    chat: Some(chat.clone()),
                    ..Default::default()
                };
                return Ok(json!({"chat":chat.to_text(),"question":text,"turn":turn}));
            }
            "ask_describe" => {
                let today = a.date("today")?;
                // A tested computer example gets the native address model's
                // guidance. The model itself still runs in the local worker.
                let (system, tools) = asker.local_description(
                    self.ops.device.store(),
                    today,
                    &by,
                    !a.flag("computer", false)?,
                )?;
                return Ok(
                    json!({"system":system,"tools":tools,"max_calls":ask::MAX_MODEL_CALLS,"max_lookups":ask::MAX_LOOKUPS,"max_per_round":ask::MAX_CALLS_PER_ROUND}),
                );
            }
            _ => {}
        }
        if let Some(reply) = self.ops.ask_card(name, a) {
            return reply;
        }
        let chat = a.row("chat")?;
        let active = self.turn.chat.as_ref() == Some(&chat);
        if let Some(expected) = a.opt_row("turn")? {
            if !active || self.turn.question.as_ref() != Some(&expected.to_text()) {
                return Err(Failure::new(
                    Code::RecordChanged,
                    "Open the latest question.",
                ));
            }
        }
        match name {
            "ask_chat" => {
                Ok(json!({"lines":self.ops.device.store().chat_lines(&chat)?,"active":active}))
            }
            "ask_delete_chat" => {
                if active {
                    return Err(Failure::arg("Stop the question first."));
                }
                self.ops.device.store_mut().delete_chat(&chat)?;
                Ok(json!({}))
            }
            "ask_stop" => {
                let line = if active {
                    Some(self.finish_stopped(&chat)?)
                } else {
                    asker.stop(self.ops.device.store_mut(), &chat)?
                };
                Ok(json!({"line":line}))
            }
            "ask_tool" if active => self.tool_call(&chat, &by, a),
            "ask_answer" if active => {
                let text = a
                    .raw("text")
                    .and_then(Json::as_str)
                    .ok_or_else(|| Failure::arg("Missing reply"))?;
                let ending = if a.flag("failed", false)? {
                    Ending::GaveUp
                } else {
                    Ending::Answered
                };
                let line = asker.finish_local_turn(
                    self.ops.device.store_mut(),
                    &chat,
                    text,
                    &self.turn.tools,
                    ending,
                )?;
                self.turn = Turn::default();
                Ok(json!({"line":line}))
            }
            _ => Err(Failure::arg("No active question for this chat.")),
        }
    }

    fn tool_call(&mut self, chat: &RowId, by: &RowId, a: &Args) -> Result<Json, Failure> {
        let name = a.text("name")?;
        let today = a.date("today")?;
        let args = a
            .raw("arguments")
            .filter(|v| v.is_object())
            .ok_or_else(|| Failure::arg("Invalid arguments"))?;
        match self
            .turn
            .tools
            .call(self.ops.device.store_mut(), chat, by, today, &name, args)?
        {
            LocalTool::Lookup(text, lookup) => Ok(json!({"text":text,"lookup":lookup})),
            LocalTool::Card { text, applied } => {
                Ok(json!({"text":text,"draft":true,"applied":applied}))
            }
            LocalTool::Note(text) => Ok(json!({"text":text})),
            LocalTool::Unknown => Err(Failure::arg("Unknown tool")),
            LocalTool::Limit => Err(Failure::arg("Ask has reached its tool limit.")),
        }
    }
}
