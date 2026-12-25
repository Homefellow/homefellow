//! A local reference lets the visitor move between simulated devices.
//! Only the core issues and spends the signed invite. Its text, the device
//! keys and the mailbox address never appear in a link or QR image.
use crate::{
    args::Args,
    error::{Code, Failure},
    personal_kind, House,
};
use homefellow_core::{limits::Role, Person, Status};
use homefellow_protocol::{membership::INVITE_LIFETIME_MS, DeviceId, Moment, RowId};
use qrcode::{Color, EcLevel, QrCode, Version};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::Path};
use zeroize::Zeroizing;

const FILE: &str = "/tmp/local-invitations.json";
const USED: &str = "This invite has been used or has run out. Ask for a new one.";
const WRONG: &str = "That isn’t a Homefellow demo invite.";

#[derive(Serialize, Deserialize)]
struct LocalInvite {
    id: String,
    issuer: DeviceId,
    expires: i64,
    adult: bool,
    ticket: Zeroizing<String>,
}
fn storage<E: std::fmt::Display>(e: E) -> Failure {
    Failure::new(Code::Storage, e.to_string())
}
fn active() -> Result<Vec<LocalInvite>, Failure> {
    if !Path::new(FILE).is_file() {
        return Ok(vec![]);
    }
    let bytes = Zeroizing::new(fs::read(FILE).map_err(storage)?);
    let mut items: Vec<LocalInvite> = serde_json::from_slice(&bytes).map_err(storage)?;
    let now = Moment::now().as_millis();
    items.retain(|v| now < v.expires);
    Ok(items)
}
fn save(items: &[LocalInvite]) -> Result<(), Failure> {
    let bytes = Zeroizing::new(serde_json::to_vec(items).map_err(storage)?);
    fs::write(FILE, &*bytes).map_err(storage)
}

// Fixed 33 × 33 modules so a supported, explicitly chosen image of this
// example can be identified locally even without a BarcodeDetector.
pub(crate) fn matrix(text: String) -> Result<String, Failure> {
    let qr = QrCode::with_version(text, Version::Normal(4), EcLevel::M)
        .map_err(|_| Failure::arg("Couldn’t make a code for this invite."))?;
    Ok(qr
        .into_colors()
        .into_iter()
        .map(|m| if m == Color::Dark { '1' } else { '0' })
        .collect())
}
impl LocalInvite {
    fn matrix(&self) -> Result<String, Failure> {
        matrix(format!("HF-DEMO-1:{}", self.id))
    }
    fn summary(&self) -> Value {
        json!({"id":self.id,"adult":self.adult,"expires":self.expires})
    }
}

impl House {
    pub fn invitation(&mut self, i: usize, name: &str, a: &Args) -> Result<Value, Failure> {
        let source = self
            .devices
            .get_mut(i)
            .ok_or_else(|| Failure::arg("No such device"))?;
        if source.ops.device.role()? != Role::GrownUp
            || source.ops.device.store().on_family_screen()?
        {
            return Err(Failure::new(
                Code::NotOnAScreen,
                "Use a grown-up’s personal device for an invitation.",
            ));
        }
        source.ops.author()?;
        let mut items = active()?;
        let current = source
            .ops
            .device
            .members()?
            .ok_or_else(|| Failure::arg(USED))?;
        items.retain(|v| current.current_member(&v.issuer).is_ok_and(|m| m.adult));
        match name {
            "issue_invite_demo" => {
                if items.len() >= 32 {
                    return Err(Failure::arg(
                        "There are already 32 local invites waiting to be used.",
                    ));
                }
                let adult = a.flag("adult", false)?;
                let expires = Moment::now().as_millis() + INVITE_LIFETIME_MS;
                let ticket = source.ops.device.invite(adult)?.to_text();
                let entry = LocalInvite {
                    id: RowId::random().to_text(),
                    issuer: source.ops.device.device_id()?,
                    expires,
                    adult,
                    ticket,
                };
                let mut result = entry.summary();
                result["matrix"] = Value::String(entry.matrix()?);
                items.push(entry);
                save(&items)?;
                Ok(result)
            }
            "scan_invite_demo" => {
                let bits = a.text("matrix")?;
                if bits.len() != 33 * 33 || !bits.bytes().all(|b| matches!(b, b'0' | b'1')) {
                    return Err(Failure::arg(WRONG));
                }
                for item in items {
                    if item.matrix()? == bits {
                        return Ok(item.summary());
                    }
                }
                Err(Failure::arg(USED))
            }
            "inspect_invite_demo" | "accept_invite_demo" => {
                let id = a.row("id").map_err(|_| Failure::arg(WRONG))?.to_text();
                let pos = items
                    .iter()
                    .position(|item| item.id == id)
                    .ok_or_else(|| Failure::arg(USED))?;
                if name == "inspect_invite_demo" {
                    return Ok(items[pos].summary());
                }
                if self.devices.len() >= 32 {
                    return Err(Failure::arg("This local demo supports up to 32 devices."));
                }
                // The inviter chose the role. The new device says who it
                // belongs to only after it has a copy of the roster.
                if a.raw("person").is_some()
                    || a.raw("adult").is_some()
                    || a.flag("shared", false)?
                    || a.flag("hub", false)?
                {
                    return Err(Failure::arg("Choose a person after joining."));
                }
                let mut joining = self.next()?;
                joining.ops.device.setup_device_type(personal_kind(a)?)?;
                joining
                    .ops
                    .device
                    .join(&items[pos].ticket, &a.text("name")?, Person::Later)?;
                if !matches!(joining.ops.device.status()?, Status::Member { .. }) {
                    return Err(Failure::arg(USED));
                }
                let status = joining.status()?;
                self.devices.push(joining);
                items.remove(pos);
                // The mailbox already spent the invitation. Even if this
                // bookkeeping fails, the newly enrolled device must survive.
                let _ = save(&items);
                Ok(status)
            }
            _ => Err(Failure::arg(WRONG)),
        }
    }
}
