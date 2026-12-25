//! The two endpoints run in the same WASI instance. Stand in for the
//! transport only. Both devices use Device's hello, nonce, admission,
//! copy and file APIs just as they would across the native channel.
use crate::{
    args::Args,
    error::{Code, Failure},
    personal_kind, House, Session,
};
use homefellow_core::{limits::Role, Device, DeviceType, Person, SaveOptions, Status, Who};
use homefellow_protocol::{copy::near_nonce, RowId};
use serde_json::{json, Value};
use std::{fs, path::Path};
use zeroize::Zeroizing;

const OVER: &str = "This pairing has ended. Start again with a new code.";

pub struct Nearby {
    id: RowId,
    sender: usize,
    receiver: usize,
    refill: bool,
    hello: Vec<u8>,
    secret: Zeroizing<Vec<u8>>,
    digits: Option<String>,
}

impl House {
    pub fn nearby(&mut self, i: usize, op: &str, a: &Args) -> Result<Value, Failure> {
        let source = &self.devices[i];
        if source.ops.device.role()? != Role::GrownUp
            || source.ops.device.store().on_family_screen()?
        {
            return Err(Failure::new(
                Code::NotOnAScreen,
                "Add a device from a grown-up’s phone.",
            ));
        }
        let by = source.ops.author()?;
        if matches!(op, "near_start_demo" | "near_refill_start_demo") {
            let secret = Zeroizing::new([near_nonce(), near_nonce()].concat());
            let refill = op == "near_refill_start_demo";
            let (receiver, hello) = if refill {
                let device = a.row("device")?;
                let receiver = self
                    .devices
                    .iter()
                    .position(|s| {
                        s.ops
                            .device
                            .device_id()
                            .is_ok_and(|id| RowId::from_bytes(*id.as_bytes()) == device)
                    })
                    .ok_or_else(|| Failure::arg(OVER))?;
                if receiver == i
                    || !matches!(
                        source.ops.device.copy_state()?,
                        homefellow_core::CopyState::Filled
                    )
                {
                    return Err(Failure::arg(
                        "Choose a different device with a complete copy.",
                    ));
                }
                let target = &mut self.devices[receiver];
                check_waiting(target)?;
                let hello = target.ops.device.near_hello(&a.text("name")?, &secret)?;
                // The invitation may just have been accepted. Catch the
                // sender up with that admission before comparing digits.
                let source = &mut self.devices[i];
                if !source.ops.device.near_check(&hello, &secret)?.belongs {
                    refresh_sender(source, &by)?;
                }
                (receiver, hello)
            } else {
                if self.devices.len() >= 32 {
                    return Err(Failure::arg("This local demo supports up to 32 devices."));
                }
                (
                    self.devices.len(),
                    self.next()?
                        .ops
                        .device
                        .near_hello(&a.text("name")?, &secret)?,
                )
            };
            let id = RowId::random();
            let code = format!("HF-NEAR-DEMO-1:{}", id.to_text());
            let matrix = crate::invitations::matrix(code.clone())?;
            self.near = Some(Nearby {
                id: id.clone(),
                sender: i,
                receiver,
                refill,
                hello,
                secret,
                digits: None,
            });
            return Ok(json!({"id":id,"code":code,"matrix":matrix}));
        }
        let id = a.row("id")?;
        if !self.near.as_ref().is_some_and(|p| {
            p.id == id && i == p.sender && (p.refill || p.receiver == self.devices.len())
        }) {
            return Err(Failure::arg(OVER));
        }
        if op == "near_scan_demo" {
            let near = self.near.as_mut().ok_or_else(|| Failure::arg(OVER))?;
            let expected = format!("HF-NEAR-DEMO-1:{}", id.to_text());
            if near.digits.is_some() {
                return Err(Failure::arg(OVER));
            }
            if a.opt_text("code")?.as_ref() != Some(&expected)
                && a.opt_text("matrix")? != Some(crate::invitations::matrix(expected)?)
            {
                return Err(Failure::arg("That isn’t this device’s pairing code."));
            }
            let check = source
                .ops
                .device
                .near_check(&near.hello, &near.secret)
                .map_err(|_| Failure::arg(OVER))?;
            if check.belongs != near.refill {
                return Err(Failure::arg(OVER));
            }
            let other = Device::near_confirmation(&near.hello, &near.secret, &check.nonce);
            near.digits = Some(check.confirmation.clone());
            return Ok(
                json!({"id":id,"name":check.name,"sender":check.confirmation,"receiver":other}),
            );
        }
        let near = self.near.take().ok_or_else(|| Failure::arg(OVER))?;
        if op == "near_cancel_demo" {
            return Ok(json!({}));
        }
        if near.refill != (op == "near_refill_confirm_demo") {
            return Err(Failure::arg(OVER));
        }
        if Some(a.text("confirmation")?) != near.digits || !a.flag("matches", false)? {
            return Err(Failure::arg("The numbers didn’t match. Start again."));
        }
        // A copy includes delivered positions. Flush the sender's pending
        // edits before taking it, including file rows for new pictures.
        refresh_sender(&mut self.devices[i], &by)?;
        if near.refill {
            let [source, target] = self
                .devices
                .get_disjoint_mut([i, near.receiver])
                .map_err(|_| Failure::arg(OVER))?;
            return refill(source, target, near);
        }
        let source = &self.devices[i];
        let name = a.text("name")?;
        let shared = a.flag("shared", false)?;
        let adult = a.required_flag("adult")?;
        let person = match a.opt_row("person")? {
            Some(id) if !shared => {
                let people = source.ops.device.store().home_lists()?.people;
                let p = people
                    .iter()
                    .find(|p| p.id == id && p.left.is_none() && p.lives_here != Some(false))
                    .ok_or_else(|| Failure::arg("Choose a person who lives here."))?;
                let grown = p.kind.as_deref() != Some("child");
                if grown != adult || (a.flag("own", false)? && id != by) {
                    return Err(Failure::arg("Check whose device this is."));
                }
                Person::Existing(id)
            }
            None if shared && !adult => Person::Nobody,
            None if !shared && a.flag("person_later", false)? => Person::Later,
            _ => return Err(Failure::arg("Choose whose device this is.")),
        };
        let mut joining = self.next()?;
        joining.ops.device.setup_device_type(if shared {
            DeviceType::Frame
        } else {
            personal_kind(a)?
        })?;
        let source = &mut self.devices[i];
        source
            .ops
            .device
            .near_check(&near.hello, &near.secret)
            .map_err(|_| Failure::arg(OVER))?;
        let path = Path::new("/tmp/local.nearcopy");
        let admission = source
            .ops
            .device
            .admit_near(&near.hello, &near.secret, adult, path)?;
        let handed = (|| -> Result<(), Failure> {
            let invite = admission
                .invite_sealed
                .as_deref()
                .ok_or_else(|| Failure::arg(OVER))?;
            if Device::copy_hash(path)? != (admission.copy.bytes, admission.copy.sha256) {
                return Err(Failure::arg("The household copy didn’t arrive intact."));
            }
            if shared {
                joining.ops.device.join_near_shared(invite, path, &name)?;
            } else {
                joining.ops.device.join_near(invite, path, &name, person)?;
            }
            Ok(())
        })();
        let _ = fs::remove_file(path);
        if !matches!(joining.ops.device.status()?, Status::Member { .. }) {
            let _ = source.ops.device.cancel_near();
            handed?;
            return Err(Failure::arg(OVER));
        }
        // After the membership is saved, keep the new device even if the
        // transfer is interrupted. Ordinary sync can carry remaining files.
        let mut status = joining.status()?;
        status["copy_loaded"] = json!(handed.is_ok());
        status["files_received"] = json!(transfer(source, &mut joining).unwrap_or_default());
        if shared {
            let device = RowId::from_bytes(*joining.ops.device.device_id()?.as_bytes());
            let saved = source.ops.device.store_mut().set_device_settings(
                &Who::person(by),
                &device,
                &homefellow_core::family_screen::DeviceSettingsChange {
                    shared: Some(true),
                    ..Default::default()
                },
                &SaveOptions::default(),
            );
            status["settings_saved"] = json!(saved.is_ok());
        }
        self.devices.push(joining);
        Ok(status)
    }
}

fn refresh_sender(source: &mut Session, by: &RowId) -> Result<(), Failure> {
    let sync = source.ops.device.sync()?;
    source.interrupt_private_turn()?;
    if sync.stopped.is_some()
        || !matches!(source.ops.device.status()?, Status::Member { .. })
        || source.ops.device.role()? != Role::GrownUp
        || source.ops.device.store().on_family_screen()?
        || source.ops.author()? != *by
    {
        return Err(Failure::arg("Check the grown-up’s device before pairing."));
    }
    Ok(())
}

fn check_waiting(target: &Session) -> Result<(), Failure> {
    if !matches!(target.ops.device.status()?, Status::Member { .. })
        || !target.ops.device.waiting_for_copy()?
        || !matches!(target.ops.device.role()?, Role::GrownUp | Role::Child)
        || target.ops.device.store().on_family_screen()?
    {
        return Err(Failure::arg(
            "Choose a personal device still waiting for a copy.",
        ));
    }
    Ok(())
}

// Recheck after the sender has collected membership changes. Never downgrade
// a refill to an invitation, replace keys or let this flow reassign a person.
fn refill(source: &mut Session, target: &mut Session, near: Nearby) -> Result<Value, Failure> {
    check_waiting(target)?;
    let check = source
        .ops
        .device
        .near_check(&near.hello, &near.secret)
        .map_err(|_| Failure::arg(OVER))?;
    if !check.belongs
        || check.device != target.ops.device.device_id()?
        || !matches!(
            source.ops.device.copy_state()?,
            homefellow_core::CopyState::Filled
        )
    {
        return Err(Failure::arg(OVER));
    }
    // A copy from a newer membership list cannot be authenticated yet.
    // Collect just on this receiver. That can also deliver the answer to
    // its outstanding request. Don't claim a side-by-side transfer then.
    if source.ops.device.members()?.map(|m| m.version)
        > target.ops.device.members()?.map(|m| m.version)
    {
        target.ops.device.sync()?;
        target.interrupt_private_turn()?;
        if matches!(target.ops.device.status()?, Status::Member { .. })
            && matches!(
                target.ops.device.copy_state()?,
                homefellow_core::CopyState::Filled
            )
        {
            let mut status = target.status()?;
            status["copy_loaded"] = json!(true);
            status["via"] = json!("mailbox");
            return Ok(status);
        }
        check_waiting(target)?;
    }
    let path = Path::new("/tmp/local.nearcopy");
    let admission = source
        .ops
        .device
        .admit_near(&near.hello, &near.secret, false, path)?;
    if admission.invite_sealed.is_some()
        || Device::copy_hash(path).ok() != Some((admission.copy.bytes, admission.copy.sha256))
    {
        let _ = fs::remove_file(path);
        let _ = source.ops.device.cancel_near();
        return Err(Failure::arg("The household copy didn’t arrive intact."));
    }
    target.ops.device.load_near(path)?;
    target.interrupt_private_turn()?;
    let sent = transfer(source, target).unwrap_or_default();
    let mut status = target.status()?;
    status["via"] = json!("nearby");
    status["copy_loaded"] = json!(status["copy_state"] == "filled");
    status["files_received"] = json!(sent);
    Ok(status)
}

fn transfer(from: &mut Session, to: &mut Session) -> Result<usize, Failure> {
    let owed = to.ops.device.files_owed()?;
    let sent = from.ops.device.near_files(&owed, Path::new("/tmp"))?;
    let mut received = 0;
    for f in sent.files {
        if to.ops.device.take_near_file(&f.path).is_ok() {
            received += 1;
        }
        let _ = fs::remove_file(f.path);
    }
    if !sent.not_held.is_empty() {
        to.ops.device.near_files_not_held(&sent.not_held)?;
    }
    Ok(received)
}
