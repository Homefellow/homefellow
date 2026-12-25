//! An interrupted new visit belongs to one editor on one copy. No text
//! matching and no background resend. Recover the actual Store token even
//! when the process stopped before writing the journal response.
use homefellow_core::home::ServiceDraft;
use homefellow_protocol::RowId;
use serde::Serialize;
use serde_json::{json, Value as Json};

use crate::args::{to_json, Args};
use crate::catalog::{AcknowledgeService, ReviewService};
use crate::error::{Code, Failure};
use crate::Commands;

pub(crate) struct Visit {
    pub entity: RowId,
    pub draft: Json,
}

// Native requests are flat. Only the browser wraps the fields in args.
fn fields(request: &Json) -> &Json {
    if request.get("do").is_some() {
        request
    } else {
        &request["args"]
    }
}

impl Visit {
    pub fn read(input: &Json, normalized: &mut Option<Json>) -> Result<Option<Self>, Failure> {
        let fields = fields(input);
        if fields.get("track_delivery") != Some(&Json::Bool(true)) {
            return Ok(None);
        }
        let args = Args(
            fields
                .as_object()
                .ok_or_else(|| Failure::arg("Expected a visit."))?,
        );
        if args
            .0
            .keys()
            .any(|key| !matches!(key.as_str(), "do" | "entity" | "track_delivery" | "service"))
        {
            return Err(Failure::arg(
                "Only a new visit can have a pending delivery.",
            ));
        }
        let entity = args.row("entity")?;
        let service: ServiceDraft = args.typed("service")?;
        if service.id.is_some() {
            return Err(Failure::arg("A new visit cannot carry a record ID."));
        }
        // Each typed client writes absent reminder dates slightly differently.
        // Normalize only this opt-in form. Never change a V1 retry digest.
        let mut draft = to_json(&service)?;
        if let Some(object) = draft.as_object_mut() {
            object.retain(|_, v| !v.is_null());
        }
        let visit = Self { entity, draft };
        *normalized = Some(visit.request());
        Ok(Some(visit))
    }

    fn request(&self) -> Json {
        json!({"do":"save_service","track_delivery":true,"entity":self.entity.to_text(),"service":self.draft})
    }
}

#[derive(Serialize)]
pub(crate) struct ServiceDelivery {
    pending: Option<PendingVisit>,
}

#[derive(Serialize)]
struct PendingVisit {
    delivery: String,
    entity: RowId,
    access_revision: String,
    service: Json,
    #[serde(flatten)]
    result: Outcome,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Outcome {
    Uncertain,
    Committed { receipt: Receipt },
    Refused { reason: String },
}

#[derive(Serialize)]
struct Receipt {
    id: RowId,
    entry: String,
}

#[derive(Serialize)]
pub(crate) struct ServiceAcknowledged {
    acknowledged: bool,
}

fn changed() -> Failure {
    Failure::new(
        Code::RecordChanged,
        "Reopen the visit and check the previous save.",
    )
}

fn unreadable() -> Failure {
    Failure::new(Code::Storage, "The pending visit could not be verified.")
}

impl Commands {
    /// Validate the stored result before adding the replay flag. The
    /// request digest alone cannot prove the returned row or Undo target.
    pub(crate) fn check_service_receipt(
        &self,
        name: &str,
        delivery: &str,
        request: &Json,
        reply: &Json,
    ) -> Result<(), Failure> {
        match reply.get("ok") {
            Some(Json::Bool(false))
                if reply["error"].is_string() && reply["message"].is_string() =>
            {
                return Ok(())
            }
            Some(Json::Bool(true)) => {}
            None if request.get("do").is_none() => {}
            _ => return Err(unreadable()),
        }
        if reply.get("error").is_some()
            || reply.get("edit_revision").is_some_and(|v| {
                !v.as_str().is_some_and(|s| {
                    s.len() == 64
                        && s.bytes()
                            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                })
            })
        {
            return Err(unreadable());
        }
        let args = fields(request);
        let (by, _) = self.visit_author()?;
        let store = self.device.store();
        let target = if name == "remove_service" {
            &args["service"]
        } else {
            &args["service"]["id"]
        };
        let row = |v: &Json| {
            v.as_str()
                .and_then(|id| RowId::parse(id).ok())
                .ok_or_else(unreadable)
        };
        let (id, entry) = if target.is_null() && name == "save_service" {
            let saved = store
                .saved_visit(&by, &row(&args["entity"])?, delivery)?
                .ok_or_else(unreadable)?;
            (saved.id, saved.entry)
        } else {
            let id = row(target)?;
            let entry = store.saved_service_edit(&by, &id, delivery)?;
            (id, entry)
        };
        if reply["id"] != id.to_text()
            || reply.get("entry") != Some(&json!(entry.map(|e| e.to_text())))
        {
            return Err(unreadable());
        }
        Ok(())
    }

    pub(crate) fn visit_author(&self) -> Result<(RowId, &homefellow_core::DeviceAccess), Failure> {
        let by = self.author()?;
        let admitted = self.device.store().admitted_access()?;
        if admitted.actor() != Some(&by) {
            return Err(changed());
        }
        Ok((by, admitted))
    }
}

impl ReviewService {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<ServiceDelivery, Failure> {
        let (by, admitted) = session.visit_author()?;
        let access = admitted.revision();
        if !matches!(
            session.device.status()?,
            homefellow_core::Status::Member { .. }
        ) {
            return Err(changed());
        }
        let Some((delivery, stored, reply)) = session
            .journal
            .pending_visit(&access, &self.entity.to_text())?
        else {
            return Ok(ServiceDelivery { pending: None });
        };
        let draft: Json = serde_json::from_str(&stored).map_err(|_| unreadable())?;
        let visit = Visit {
            entity: self.entity.clone(),
            draft,
        };
        // Refuse corrupt local records. The original digest also protects
        // against reconstructing a changed request after an update.
        session
            .journal
            .verify_visit(&delivery, &access, &visit.request())?;
        let result = match session
            .device
            .store()
            .saved_visit(&by, &self.entity, &delivery)?
        {
            Some(done) => Outcome::Committed {
                receipt: Receipt {
                    id: done.id,
                    entry: done.entry.ok_or_else(unreadable)?.to_text(),
                },
            },
            None if !session.journal.admitted_visit(&delivery, &access)?
                && !session.device.store().single_assignment()? =>
            {
                return Err(unreadable())
            }
            None => match reply {
                None => Outcome::Uncertain,
                Some(raw) => {
                    let answer: Json = serde_json::from_str(&raw).map_err(|_| unreadable())?;
                    let reason = answer
                        .get("error")
                        .and_then(Json::as_str)
                        .filter(|_| {
                            answer["ok"] == false
                                && answer["message"].is_string()
                                && answer.get("repeated").is_none_or(Json::is_boolean)
                        })
                        .ok_or_else(unreadable)?;
                    if matches!(reason, "panicked" | "storage") {
                        Outcome::Uncertain
                    } else {
                        Outcome::Refused {
                            reason: reason.to_owned(),
                        }
                    }
                }
            },
        };
        session.check_access(&Json::String(access.clone()))?;
        Ok(ServiceDelivery {
            pending: Some(PendingVisit {
                delivery,
                entity: self.entity,
                service: visit.draft,
                access_revision: access,
                result,
            }),
        })
    }
}

impl AcknowledgeService {
    pub(crate) fn execute(self, session: &mut Commands) -> Result<ServiceAcknowledged, Failure> {
        let prior = ReviewService {
            entity: self.entity,
        }
        .execute(session)?
        .pending
        .ok_or_else(changed)?;
        if prior.delivery != self.delivery || matches!(prior.result, Outcome::Uncertain) {
            return Err(changed());
        }
        session.journal.acknowledge_visit(
            &prior.access_revision,
            &prior.entity.to_text(),
            &self.delivery,
        )?;
        Ok(ServiceAcknowledged { acknowledged: true })
    }
}
