//! Files (photos): add one from a file the app wrote, set a person's or animal's picture to one, send what's
//! waiting, fetch what this device doesn't hold, and where a held file is. A photo goes in by its path, not as
//! JSON, so a command stays small. The list, with each command's fields and reply, is in docs/ffi.md.

use std::io::Read;
use std::path::PathBuf;

use homefellow_core::{FileProblem, SyncError, MAX_FILE_BYTES};
use homefellow_protocol::RowId;
use serde_json::{json, Value as Json};

use crate::args::{done, Args};
use crate::error::{file_problem_code, Code, Failure};
use crate::Commands;

/// The bytes of the file at the command's `path`, at most the core's limit for a file.
fn read_path(a: &Args) -> Result<Vec<u8>, Failure> {
    let path = PathBuf::from(a.text("path")?);
    let file = std::fs::File::open(&path).map_err(|e| {
        Failure::new(
            Code::FileUnreadable,
            format!("can't open {}: {e}", path.display()),
        )
    })?;
    let mut bytes = Vec::new();
    // One byte past the limit is enough to know it's too large, whatever the file says its size is.
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| {
            Failure::new(
                Code::FileUnreadable,
                format!("can't read {}: {e}", path.display()),
            )
        })?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(SyncError::File(FileProblem::TooLarge {
            limit: MAX_FILE_BYTES,
        })
        .into());
    }
    Ok(bytes)
}

/// Each file that failed, with its problem's code.
fn failed(list: &[(RowId, FileProblem)]) -> Json {
    list.iter().map(|(id, p)| json!({"file": id.to_text(), "error": file_problem_code(p).as_str(), "message": p.to_string()})).collect()
}

fn ids(list: &[RowId]) -> Vec<String> {
    list.iter().map(RowId::to_text).collect()
}

impl Commands {
    /// Runs one of the files' commands, or says it isn't one.
    pub fn file_command(&mut self, name: &str, a: &Args) -> Option<Result<Json, Failure>> {
        Some(match name {
            "add_file" => self.add_file(a),
            "set_photo" => self.set_photo(a),
            "send_files" => self.send_files(),
            "fetch_files" => self.fetch_files(),
            "fetch_file" => self.fetch_file(a),
            "file_path" => self.file_path(a),
            _ => return None,
        })
    }

    fn add_file(&mut self, a: &Args) -> Result<Json, Failure> {
        let bytes = read_path(a)?;
        let kind = a.opt_text("kind")?.unwrap_or_else(|| "photo".into());
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&self.device.add_file(&by, &bytes, &kind, &opts)?))
    }

    /// Keeps the photo and makes it `entity`'s picture, in one entry. The reply's `id` is the entity.
    fn set_photo(&mut self, a: &Args) -> Result<Json, Failure> {
        let entity = a.row("entity")?;
        let revision = a.revision("revision")?;
        let bytes = read_path(a)?;
        let (by, opts) = (self.author()?, self.save_options());
        Ok(done(&self.device.set_photo_if(
            &by,
            &entity,
            &bytes,
            revision.as_deref(),
            &opts,
        )?))
    }

    fn send_files(&mut self) -> Result<Json, Failure> {
        let sent = self.device.send_files()?;
        Ok(
            json!({"sent": ids(&sent.sent), "waiting": ids(&sent.waiting), "failed": failed(&sent.failed)}),
        )
    }

    fn fetch_files(&mut self) -> Result<Json, Failure> {
        let got = self.device.fetch_files()?;
        Ok(
            json!({"fetched": ids(&got.fetched), "waiting": ids(&got.waiting), "failed": failed(&got.failed)}),
        )
    }

    fn fetch_file(&mut self, a: &Args) -> Result<Json, Failure> {
        let id = a.row("file")?;
        let path = self.device.fetch_file(&id)?;
        Ok(json!({"file": id.to_text(), "path": path.to_string_lossy()}))
    }

    /// Where a file this device holds is, or null.
    fn file_path(&self, a: &Args) -> Result<Json, Failure> {
        let id = a.row("file")?;
        Ok(
            json!({"file": id.to_text(), "path": self.device.file_path(&id).map(|p| p.to_string_lossy().into_owned())}),
        )
    }
}
