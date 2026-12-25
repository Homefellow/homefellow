//! The household by copy (formats sections 15 and 16): side by side, backups, and a copy file read and written
//! in pieces for a carrier that moves bytes. Bytes in JSON are standard base64.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use homefellow_protocol::copy::{piece_from_text, piece_to_text};
use serde_json::{json, Value as Json};

use crate::args::{self, Args};
use crate::error::{Code, Failure};
use crate::session::Session;

/// The most bytes one `copy_read` hands back or one `copy_write` takes: well inside a command's limit as base64.
pub const MAX_PIECE: usize = 256 * 1024;

fn bytes_arg(a: &Args, name: &str, limit: usize) -> Result<Vec<u8>, Failure> {
    let text =
        a.0.get(name)
            .and_then(Json::as_str)
            .ok_or_else(|| Failure::arg(format!("missing base64 field {name:?}")))?;
    if text.len() > limit.div_ceil(3) * 4 + 4 {
        return Err(Failure::arg(format!(
            "{name:?} is longer than {limit} bytes"
        )));
    }
    piece_from_text(text).map_err(|_| Failure::arg(format!("{name:?} isn't base64")))
}

fn rows_arg(a: &Args, name: &str) -> Result<Vec<homefellow_protocol::RowId>, Failure> {
    let list =
        a.0.get(name)
            .and_then(Json::as_array)
            .ok_or_else(|| Failure::arg(format!("missing list field {name:?}")))?;
    if list.len() > 10_000 {
        return Err(Failure::arg(format!("{name:?} is too long")));
    }
    list.iter()
        .map(|v| {
            v.as_str()
                .and_then(|s| homefellow_protocol::RowId::parse(s).ok())
                .ok_or_else(|| Failure::arg(format!("{name:?} holds something that isn't an id")))
        })
        .collect()
}

fn path_arg(a: &Args) -> Result<PathBuf, Failure> {
    Ok(PathBuf::from(a.text("path")?))
}

fn file_failure(path: &std::path::Path, e: std::io::Error) -> Failure {
    Failure::new(Code::FileUnreadable, format!("{}: {e}", path.display()))
}

fn made(m: &homefellow_core::copy::CopyMade, path: &std::path::Path) -> Json {
    json!({"path": path.display().to_string(), "length": m.bytes, "sha256": m.sha256, "position": m.position, "records": m.records})
}

impl Session {
    pub(crate) fn copy_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "near_hello" => self.near_hello(a),
            "near_check" => self.near_check(a),
            "near_confirmation" => self.near_confirmation(a),
            "missing_files" => self
                .ops
                .device
                .missing_files()
                .map(|f| json!({"files": f.iter().map(|r| r.to_text()).collect::<Vec<_>>()}))
                .map_err(Failure::from),
            "copy_limits" => {
                let l = homefellow_core::CopyLimits::get();
                Ok(json!({"copy_bytes": l.copy_bytes, "file_bytes": l.file_bytes}))
            }
            "copy_hash" => path_arg(a)
                .and_then(|p| homefellow_core::Device::copy_hash(&p).map_err(Failure::from))
                .map(|(length, sha256)| json!({"length": length, "sha256": sha256})),
            "near_joined" => a
                .device("device")
                .and_then(|d| self.ops.device.near_joined(d).map_err(Failure::from))
                .map(|joined| json!({"joined": joined})),
            "near_am_i_in" => self
                .ops
                .device
                .near_am_i_in()
                .map(|joined| json!({"joined": joined}))
                .map_err(Failure::from),
            "set_key_sync" => a.required_flag("on").and_then(|on| {
                self.ops
                    .device
                    .set_key_sync(on)
                    .map(|_| json!({"on": on}))
                    .map_err(Failure::from)
            }),
            "admit_near" => self.admit_near(a),
            "cancel_near" => self.cancel_near(),
            "near_files" => self.near_files(a),
            "files_owed" => self
                .ops
                .device
                .files_owed()
                .map(|f| json!({"files": f.iter().map(|r| r.to_text()).collect::<Vec<_>>()}))
                .map_err(Failure::from),
            "take_near_file" => self.take_near_file(a),
            "near_files_not_held" => self.near_files_not_held(a),
            "backup_info" => self.backup_info(a),
            "carry_on_without_copy" => self.carry_on_without_copy(),
            "set_wake" => self.set_wake(a),
            "recovery_change_seen" => self
                .ops
                .device
                .recovery_change_seen()
                .map(|_| json!({"seen": true}))
                .map_err(Failure::from),
            "kept_households" => self.kept_households(),
            "recovery_made" => self.recovery_made(),
            "join_near" => self.join_near(a),
            "load_near" => self.load_near(a),
            "write_backup" => self.write_backup(a),
            "load_backup" => self.load_backup(a),
            "copy_read" => copy_read(a),
            "copy_write" => copy_write(a),
            _ => return None,
        })
    }

    /// On a new device (or one to refill): the hello to send first inside the channel.
    fn near_hello(&mut self, a: &Args) -> Result<Json, Failure> {
        let secret = bytes_arg(a, "secret", 256)?;
        let hello = self.ops.device.near_hello(&a.text("name")?, &secret)?;
        Ok(
            json!({"hello": piece_to_text(&hello), "device": self.ops.device.device_id()?.to_text()}),
        )
    }

    /// On the member device: whom the hello is from, to show before admitting it.
    fn near_check(&mut self, a: &Args) -> Result<Json, Failure> {
        let hello = bytes_arg(a, "hello", homefellow_protocol::copy::MAX_NEAR_HELLO)?;
        let secret = bytes_arg(a, "secret", 256)?;
        let c = self.ops.device.near_check(&hello, &secret)?;
        // The nonce goes to the new device now; both show the digits from then on.
        Ok(
            json!({"device": c.device.to_text(), "name": c.name, "belongs": c.belongs, "confirmation": c.confirmation, "nonce": piece_to_text(&c.nonce)}),
        )
    }

    /// On the new device, once the member device's nonce came: the six digits to show.
    fn near_confirmation(&mut self, a: &Args) -> Result<Json, Failure> {
        let hello = bytes_arg(a, "hello", homefellow_protocol::copy::MAX_NEAR_HELLO)?;
        let secret = bytes_arg(a, "secret", 256)?;
        let nonce: [u8; homefellow_protocol::copy::NEAR_NONCE_BYTES] = bytes_arg(a, "nonce", 64)?
            .try_into()
            .map_err(|_| Failure::arg("\"nonce\" is 16 bytes"))?;
        Ok(
            json!({"confirmation": homefellow_core::Device::near_confirmation(&hello, &secret, &nonce)}),
        )
    }

    /// On the member device, once the person said yes: admits it (unless it belongs) and writes its copy to `path`.
    fn admit_near(&mut self, a: &Args) -> Result<Json, Failure> {
        let hello = bytes_arg(a, "hello", homefellow_protocol::copy::MAX_NEAR_HELLO)?;
        let secret = bytes_arg(a, "secret", 256)?;
        let path = path_arg(a)?;
        let admitted =
            self.ops
                .device
                .admit_near(&hello, &secret, a.required_flag("adult")?, &path)?;
        let mut out = made(&admitted.copy, &path);
        out["invite_sealed"] = json!(admitted.invite_sealed.as_deref().map(piece_to_text));
        Ok(out)
    }

    /// On the new device: joins with what was handed over and loads the copy at `path` (deleted afterwards).
    fn join_near(&mut self, a: &Args) -> Result<Json, Failure> {
        let invite = bytes_arg(a, "invite_sealed", 4096)?;
        let path = path_arg(a)?;
        self.setup_device_type(a)?;
        // The household's, shared: no person.
        if a.flag("shared", false)? {
            let device_name = a
                .opt_text("device_name")?
                .unwrap_or_else(|| "Shared device".to_owned());
            let report = self
                .ops
                .device
                .join_near_shared(&invite, &path, &device_name)?;
            let mut out = self.status()?;
            out["events"] = report.events.iter().map(args::event).collect();
            out["sync_stopped"] = json!(report.stopped.as_ref().map(args::stop));
            return Ok(out);
        }
        // Neither given: joined first, "Which one are you?" after.
        let (person, name) = Self::person_or_later(a)?;
        let device_name = a
            .opt_text("device_name")?
            .unwrap_or_else(|| format!("{}'s device", name.as_deref().unwrap_or("someone")));
        let report = self
            .ops
            .device
            .join_near(&invite, &path, &device_name, person)?;
        let mut out = self.status()?;
        out["events"] = report.events.iter().map(args::event).collect();
        out["sync_stopped"] = json!(report.stopped.as_ref().map(args::stop));
        Ok(out)
    }

    /// On a device that belongs: loads a refill copy at `path` (deleted afterwards), then syncs.
    fn load_near(&mut self, a: &Args) -> Result<Json, Failure> {
        let report = self.ops.device.load_near(&path_arg(a)?)?;
        let mut out = self.status()?;
        out["events"] = report.events.iter().map(args::event).collect();
        out["sync_stopped"] = json!(report.stopped.as_ref().map(args::stop));
        Ok(out)
    }

    /// The side-by-side transfer failed: the invite made for it is cancelled.
    fn cancel_near(&mut self) -> Result<Json, Failure> {
        self.ops.device.cancel_near()?;
        Ok(json!({"cancelled": true}))
    }

    /// On the member device: the files the new one is owed, sealed into `dir`, and those not held here.
    fn near_files(&mut self, a: &Args) -> Result<Json, Failure> {
        let files = rows_arg(a, "files")?;
        let dir = PathBuf::from(a.text("dir")?);
        let got = self.ops.device.near_files(&files, &dir)?;
        let files: Vec<Json> = got
            .files
            .iter()
            .map(|f| json!({"file": f.file.to_text(), "path": f.path.display().to_string(), "length": f.bytes, "sha256": f.sha256}))
            .collect();
        Ok(
            json!({"files": files, "not_held": got.not_held.iter().map(|r| r.to_text()).collect::<Vec<_>>()}),
        )
    }

    /// On the new device: one file that arrived (deleted afterwards).
    fn take_near_file(&mut self, a: &Args) -> Result<Json, Failure> {
        let id = self.ops.device.take_near_file(&path_arg(a)?)?;
        Ok(json!({"file": id.to_text(), "files_owed": self.ops.device.files_owed()?.len()}))
    }

    /// On the new device: files the member device doesn't hold.
    fn near_files_not_held(&mut self, a: &Args) -> Result<Json, Failure> {
        self.ops
            .device
            .near_files_not_held(&rows_arg(a, "files")?)?;
        Ok(json!({"files_owed": self.ops.device.files_owed()?.len()}))
    }

    /// A backup's header without opening it: who made it, when, whether its maker still belongs, whether it's sealed
    /// to the household's current recovery words (`current_key` false: written before they were made, and loading
    /// it is refused), and whether it carries a valid recovery-key signature.
    fn backup_info(&mut self, a: &Args) -> Result<Json, Failure> {
        let i = self.ops.device.backup_info(&path_arg(a)?)?;
        Ok(json!({
            "made_by": i.made_by.to_text(),
            "made_at": i.made_at.to_text(),
            "position": i.position,
            "maker_belongs": i.maker_belongs,
            "this_household": i.this_household,
            "current_key": i.current_key,
            "recovery_signed": i.recovery_signed,
        }))
    }

    /// How to wake this device: an `https://` address at a wake relay, or empty to clear it.
    fn set_wake(&mut self, a: &Args) -> Result<Json, Failure> {
        let address = match a.0.get("address") {
            Some(Json::String(s)) => s.clone(),
            None | Some(Json::Null) => String::new(),
            Some(_) => return Err(Failure::arg("\"address\" must be text")),
        };
        let report = self.ops.device.set_wake(&address)?;
        let mut out = self.status()?;
        out["events"] = report.events.iter().map(args::event).collect();
        Ok(out)
    }

    /// The households whose recovery keys this device's secure storage holds, newest first: "Bring back the
    /// Riveras?", told apart by when and on which device each key was set.
    fn kept_households(&mut self) -> Result<Json, Failure> {
        let list: Vec<Json> = self
            .ops
            .device
            .kept_households()?
            .iter()
            .map(|k| {
                json!({
                    "household": k.household.to_text(),
                    "name": k.name,
                    "mailbox": k.mailbox,
                    "set_at": k.set_at.map(|m| m.to_text()),
                    "set_by": k.set_by,
                })
            })
            .collect();
        Ok(json!({"households": list}))
    }

    /// Who made the household's current recovery code, and when: "Sam made it on November 23.", on every device,
    /// joined before or after it was made. `made` is null when there is no code, or this device hasn't read the
    /// change that made it.
    fn recovery_made(&mut self) -> Result<Json, Failure> {
        let made = self.ops.device.recovery_made()?.map(|m| {
            json!({
                "device": m.device.to_text(),
                "device_name": m.device_name,
                "by": m.by.map(|w| json!({"entity": w.entity.to_text(), "name": w.name, "colour": w.colour})),
                "at": m.at.to_text(),
                "on": m.on.map(|d| d.to_text()),
            })
        });
        Ok(json!({ "made": made }))
    }

    /// The person says to carry on without a copy.
    fn carry_on_without_copy(&mut self) -> Result<Json, Failure> {
        let report = self.ops.device.carry_on_without_copy()?;
        let mut out = self.status()?;
        out["events"] = report.events.iter().map(args::event).collect();
        out["sync_stopped"] = json!(report.stopped.as_ref().map(args::stop));
        Ok(out)
    }

    /// Writes a backup, sealed to the recovery key, to `path`.
    fn write_backup(&mut self, a: &Args) -> Result<Json, Failure> {
        let path = path_arg(a)?;
        let (file, coverage) = self.ops.device.write_backup_with_coverage(&path)?;
        args::to_json(&homefellow_commands::backup::BackupReceipt::new(
            &path, file, coverage,
        ))
    }

    /// Loads a backup from `path`, with `words` or the recovery key kept here.
    fn load_backup(&mut self, a: &Args) -> Result<Json, Failure> {
        let words = a.opt_text("words")?;
        let loaded = self
            .ops
            .device
            .load_backup(&path_arg(a)?, words.as_deref())?;
        let mut out = self.status()?;
        out["position"] = json!(loaded.position);
        out["added"] = json!(loaded.added);
        Ok(out)
    }
}

/// Up to `max` bytes of the file at `path` from `offset`: for a carrier that sends a copy in pieces and resumes
/// where it was cut.
fn copy_read(a: &Args) -> Result<Json, Failure> {
    let path = path_arg(a)?;
    let offset = a.int("offset", 0, i64::MAX)? as u64;
    let max = if a.0.contains_key("max") {
        a.int("max", 1, MAX_PIECE as i64)? as usize
    } else {
        MAX_PIECE
    };
    let mut f = std::fs::File::open(&path).map_err(|e| file_failure(&path, e))?;
    let size = f.metadata().map_err(|e| file_failure(&path, e))?.len();
    f.seek(SeekFrom::Start(offset.min(size)))
        .map_err(|e| file_failure(&path, e))?;
    let mut buf = Vec::with_capacity(max);
    f.take(max as u64)
        .read_to_end(&mut buf)
        .map_err(|e| file_failure(&path, e))?;
    let next = offset.min(size) + buf.len() as u64;
    Ok(json!({"bytes": piece_to_text(&buf), "next": next, "size": size, "done": next >= size}))
}

/// Writes `bytes` into the file at `path` at `offset`, which must be where the file ends (0 starts it afresh):
/// for a carrier receiving a copy in pieces. Says the file's size now.
fn copy_write(a: &Args) -> Result<Json, Failure> {
    let path = path_arg(a)?;
    let offset = a.int("offset", 0, i64::MAX)? as u64;
    let bytes = bytes_arg(a, "bytes", MAX_PIECE)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(offset == 0)
        .open(&path)
        .map_err(|e| file_failure(&path, e))?;
    let size = f.metadata().map_err(|e| file_failure(&path, e))?.len();
    if offset != size {
        return Err(Failure::arg(format!(
            "\"offset\" must be where the file ends: {size}"
        )));
    }
    f.seek(SeekFrom::End(0))
        .map_err(|e| file_failure(&path, e))?;
    f.write_all(&bytes).map_err(|e| file_failure(&path, e))?;
    f.sync_all().map_err(|e| file_failure(&path, e))?;
    Ok(json!({"size": size + bytes.len() as u64}))
}
