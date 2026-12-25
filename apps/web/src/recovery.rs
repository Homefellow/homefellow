// Only a backup previously exported by this household in this profile can return.
// There is no user-supplied key, path or address.
// The real recovery phrase is consumed only inside the household's WASI sandbox.
use crate::{
    error::{Code, Failure},
    session::Session,
};
use homefellow_core::{limits::Role, Status};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub const ATTACHED: &str = "/tmp/selected.hfbackup";
const REJECT: &str = "Choose an unchanged demo backup saved from this household in this browser.";

fn storage(e: std::io::Error) -> Failure {
    Failure::new(Code::Storage, e.to_string())
}

// Record just a fingerprint of encrypted exports in the existing demo image.
// Check it before asking the native reader to inspect a file from the picker.
fn receipt(path: &Path) -> Result<String, Failure> {
    let mut file = fs::File::open(path).map_err(storage)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(storage)?;
    Ok(format!("/tmp/export-{:x}.demo", hash.finalize()))
}

// The profile stores metadata outside the original V1 file. An old empty
// export marker still authorizes that attachment, with unknown coverage.
#[derive(Serialize, Deserialize)]
struct Generation {
    fingerprint: String,
    list_version: u64,
    key_number: u32,
    ready: bool,
}

fn generation(path: &Path) -> Result<Option<Generation>, Failure> {
    let fingerprint = receipt(path)?;
    let marker = if path == Path::new(ATTACHED) {
        Path::new(&fingerprint).to_path_buf()
    } else {
        path.with_extension("coverage")
    };
    Ok(fs::read(marker)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Generation>(&bytes).ok())
        .filter(|item| item.fingerprint == fingerprint))
}

impl Session {
    fn backup_summary(&self, path: &Path) -> Result<Value, Failure> {
        if !path.is_file() {
            return Ok(Value::Null);
        }
        let item = self.ops.device.backup_info(path)?;
        Ok(
            json!({"at":item.made_at.to_text(),"current":item.current_key,
            "maker_belongs":item.maker_belongs,"signed":item.recovery_signed,
            "position":item.position,"ready":generation(path)?.map(|g|g.ready),
            "size":fs::metadata(path).map_err(storage)?.len()}),
        )
    }

    pub fn check_attachment(&self) -> Result<Value, Failure> {
        let path = Path::new(ATTACHED);
        if !path.is_file() || !Path::new(&receipt(path)?).is_file() {
            return Err(Failure::arg(REJECT));
        }
        let info = self.backup_summary(path)?;
        if info["current"] != true {
            return Err(Failure::arg(
                "This backup uses the previous recovery code. Choose a newer backup.",
            ));
        }
        if info["maker_belongs"] != true {
            return Err(Failure::arg(
                "The device that made this backup was removed.",
            ));
        }
        if info["signed"] != true {
            return Err(Failure::arg(REJECT));
        }
        Ok(info)
    }

    fn prepare_backup(&mut self, file: &Path, export: bool, daily: bool) -> Result<Value, Failure> {
        // WASI calls run synchronously. Only a verified, non-regressing file
        // can take a local slot. A separate download never occupies one.
        let temp = Path::new("/tmp/prepared.hfbackup");
        let (made, coverage) = self.ops.device.write_backup_with_coverage(temp)?;
        let fingerprint = receipt(temp)?;
        if fingerprint != format!("/tmp/export-{}.demo", made.sha256) {
            return Err(Failure::new(Code::Storage, "Could not verify this backup."));
        }
        let mut ready = coverage.ready() && (!daily || coverage.recovery_signed);
        if file.is_file() {
            let old = self.ops.device.backup_info(file)?;
            ready &= old.this_household && made.position >= old.position;
            if let Some(previous) = generation(file)? {
                ready &= coverage.list_version >= previous.list_version
                    && coverage.key_number >= previous.key_number;
            }
        }
        if !ready && !export {
            let _ = fs::remove_file(temp);
            return Err(Failure::arg(
                "Let this device catch up before replacing the saved backup.",
            ));
        }
        let generation = Generation {
            fingerprint,
            list_version: coverage.list_version,
            key_number: coverage.key_number,
            ready,
        };
        let marker = serde_json::to_vec(&generation)
            .map_err(|_| Failure::new(Code::Storage, "Could not record backup coverage."))?;
        if export {
            fs::write(&generation.fingerprint, &marker).map_err(storage)?;
        }
        if ready {
            fs::write(file.with_extension("coverage"), marker).map_err(storage)?;
            fs::rename(temp, file).map_err(storage)?;
        }
        crate::args::to_json(&homefellow_commands::backup::PreparedBackup::new(
            made.position,
            &coverage,
            ready,
        ))
    }

    pub fn recovery(&mut self, name: &str) -> Result<Value, Failure> {
        // Carrying on is a decision about this copy, not access to
        // backups or recovery keys. It must also work before a newly
        // enrolled member has received the roster to identify themselves.
        let role = self.ops.device.role()?;
        if !matches!(self.ops.device.status()?, Status::Member { .. })
            || self.ops.device.store().on_family_screen()?
            || !matches!(role, Role::GrownUp | Role::Child)
            || (name != "carry_on_without_copy"
                && (role != Role::GrownUp || self.ops.device.person()?.is_none()))
        {
            return Err(Failure::new(
                Code::NotOnAScreen,
                "Only a current grown-up can manage recovery.",
            ));
        }
        let backup = Path::new("/tmp/demo.hfbackup");
        let daily = Path::new("/tmp/daily.hfbackup");
        match name {
            "recovery_info" => {
                let kept = self.ops.device.recovery_words()?.is_some();
                let version = self.ops.device.members()?.map(|members| members.version);
                let current = self.ops.device.recovery_made()?;
                let cause = self.ops.device.recovery_words_change()?;
                Ok(json!({
                    "has_code":self.ops.device.has_recovery_code()?,
                    "backup_wanted":self.ops.device.backup_wanted()?,
                    "version":version,
                    "kept":kept,
                    "pending":self.ops.device.recovery_key_pending()?,
                    "waiting":self.ops.device.recovery_waiting()?,
                    "changed":self.ops.device.recovery_words_changed()?,
                    "cause":cause.map(|c|json!({"removed":c.removed,"name":c.name})),
                    "made":current.map(|made|json!({"at":made.at.to_text(),"by":made.device_name,"person":made.by.and_then(|p|p.name)})),
                    "backup":self.backup_summary(backup)?,
                    "daily":self.backup_summary(daily)?
                }))
            }
            "backup_demo" | "backup_daily_demo" | "export_backup_demo" => {
                let file = if name == "backup_daily_demo" {
                    daily
                } else {
                    backup
                };
                if name == "export_backup_demo" && self.ops.device.recovery_words()?.is_none() {
                    return Err(Failure::arg(
                        "Wait for the recovery code before saving a file.",
                    ));
                }
                self.prepare_backup(
                    file,
                    name == "export_backup_demo",
                    name == "backup_daily_demo",
                )
            }
            "preview_backup_demo" => self.check_attachment(),
            "load_demo" | "load_daily_demo" | "load_file_demo" => {
                let file = match name {
                    "load_file_demo" => {
                        self.check_attachment()?;
                        Path::new(ATTACHED)
                    }
                    "load_daily_demo" => daily,
                    _ => backup,
                };
                let loaded = self.ops.device.load_backup(file, None)?;
                Ok(json!({"added":loaded.added}))
            }
            "carry_on_without_copy" => {
                if !self.ops.device.waiting_for_copy()? {
                    return Err(Failure::arg("This device isn't waiting for a copy."));
                }
                self.ops.device.carry_on_without_copy()?;
                self.interrupt_private_turn()?;
                self.status()
            }
            "new_recovery_demo" => {
                drop(self.ops.device.set_recovery()?);
                Ok(json!({"made":true}))
            }
            "recovery_shown_demo" => {
                self.ops.device.recovery_shown()?;
                self.ops.device.recovery_change_seen()?;
                Ok(json!({"kept":self.ops.device.recovery_words()?.is_some()}))
            }
            "recovery_change_seen_demo" => {
                self.ops.device.recovery_change_seen()?;
                Ok(json!({"changed":self.ops.device.recovery_words_changed()?}))
            }
            _ => Err(Failure::arg("Unexpected recovery action")),
        }
    }
}
