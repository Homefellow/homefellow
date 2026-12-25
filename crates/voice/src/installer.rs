//! Verified on-device voice asset installer (SHA-256 check + safe `.tar.bz2` unpacking).
//!
//! Used identically by iOS, macOS, and Android through UniFFI so mobile apps never need
//! separate `bzip2`/`tar` libraries or hand-rolled path-traversal checks.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use bzip2::read::BzDecoder;
use sha2::{Digest, Sha256};
use tar::{Archive, EntryType};

use crate::engine::VoiceError;

/// Marker filename written beside an installed asset (`<id>.installed`) holding its verified SHA-256.
pub fn marker_path(dest_dir: &Path, model_id: &str) -> PathBuf {
    dest_dir.join(format!("{model_id}.installed"))
}

/// Returns whether `model_id` is installed in `dest_dir` with matching `expected_sha256`.
pub fn is_asset_installed(dest_dir: &Path, model_id: &str, expected_sha256: &str) -> bool {
    let marker = marker_path(dest_dir, model_id);
    let Ok(recorded) = fs::read_to_string(&marker) else {
        return false;
    };
    let mut lines = recorded.lines().map(str::trim);
    if lines.next() != Some(expected_sha256) {
        return false;
    }
    let dir_target = dest_dir.join(model_id);
    if dir_target.is_dir() {
        return true;
    }
    // Single-file assets (e.g. `silero_vad_v5.onnx`) store their filename on line 2 of the marker.
    if let Some(file_name) = lines.next().filter(|s| !s.is_empty()) {
        return dest_dir.join(file_name).is_file();
    }
    false
}

/// Computes the lowercase hex SHA-256 digest of a file on disk using streaming I/O.
pub fn sha256_file(path: &Path) -> Result<String, VoiceError> {
    let mut file = File::open(path)
        .map_err(|e| VoiceError::EngineFailed(format!("cannot open {}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            VoiceError::EngineFailed(format!("cannot read {}: {e}", path.display()))
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn validate_safe_id(model_id: &str) -> Result<(), VoiceError> {
    let valid = !model_id.is_empty()
        && model_id.len() <= 100
        && model_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !model_id.starts_with('.');
    if valid {
        Ok(())
    } else {
        Err(VoiceError::EngineFailed(format!(
            "invalid voice model id {model_id:?}"
        )))
    }
}

fn sanitize_archive_rel_path(raw: &Path) -> Result<PathBuf, VoiceError> {
    let mut clean = PathBuf::new();
    for comp in raw.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(VoiceError::EngineFailed(format!(
                    "unsafe archive entry path: {}",
                    raw.display()
                )));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(VoiceError::EngineFailed("empty archive entry path".into()));
    }
    Ok(clean)
}

/// Verifies `downloaded_path` against `expected_sha256` and installs it atomically into `dest_dir`.
///
/// - For single `.onnx` / `.ort` files: moves the file to `dest_dir/<file_name>` and returns that path.
/// - For `.tar.bz2` archives: extracts safely (rejecting path traversal and symlinks), flattens a
///   single top-level archive folder if present so files live directly under `dest_dir/<model_id>/`,
///   deletes `downloaded_path` once installed, and returns `dest_dir/<model_id>`.
pub fn install_voice_asset(
    downloaded_path: &Path,
    model_id: &str,
    expected_sha256: &str,
    dest_dir: &Path,
) -> Result<PathBuf, VoiceError> {
    validate_safe_id(model_id)?;
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(VoiceError::EngineFailed("invalid expected sha256".into()));
    }

    let actual = sha256_file(downloaded_path)?;
    if actual != expected {
        let _ = fs::remove_file(downloaded_path);
        return Err(VoiceError::EngineFailed(format!(
            "checksum mismatch for {model_id}: expected {expected}, got {actual}"
        )));
    }

    fs::create_dir_all(dest_dir).map_err(|e| {
        VoiceError::EngineFailed(format!("cannot create {}: {e}", dest_dir.display()))
    })?;

    let file_name = downloaded_path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| VoiceError::EngineFailed("missing downloaded filename".into()))?;

    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".tar.bz2") {
        install_tar_bz2(downloaded_path, model_id, &expected, dest_dir)
    } else if lower.ends_with(".onnx") || lower.ends_with(".ort") {
        let target = dest_dir.join(file_name);
        if target != downloaded_path && fs::rename(downloaded_path, &target).is_err() {
            fs::copy(downloaded_path, &target).map_err(|e| {
                VoiceError::EngineFailed(format!("cannot copy asset to {}: {e}", target.display()))
            })?;
            let _ = fs::remove_file(downloaded_path);
        }
        let marker = marker_path(dest_dir, model_id);
        fs::write(&marker, format!("{expected}\n{file_name}\n"))
            .map_err(|e| VoiceError::EngineFailed(format!("cannot write marker: {e}")))?;
        Ok(target)
    } else {
        Err(VoiceError::EngineFailed(format!(
            "unsupported voice asset format: {file_name}"
        )))
    }
}

fn install_tar_bz2(
    archive_path: &Path,
    model_id: &str,
    expected_sha256: &str,
    dest_dir: &Path,
) -> Result<PathBuf, VoiceError> {
    let staging = dest_dir.join(format!(".staging-{model_id}"));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging)
        .map_err(|e| VoiceError::EngineFailed(format!("cannot create staging dir: {e}")))?;

    let unpack_result = (|| -> Result<(), VoiceError> {
        let file = File::open(archive_path)
            .map_err(|e| VoiceError::EngineFailed(format!("cannot open archive: {e}")))?;
        let decoder = BzDecoder::new(file);
        let mut archive = Archive::new(decoder);

        let entries = archive
            .entries()
            .map_err(|e| VoiceError::EngineFailed(format!("cannot read tar entries: {e}")))?;
        for entry_res in entries {
            let mut entry = entry_res
                .map_err(|e| VoiceError::EngineFailed(format!("corrupt tar entry: {e}")))?;
            let kind = entry.header().entry_type();
            if matches!(kind, EntryType::Symlink | EntryType::Link) {
                return Err(VoiceError::EngineFailed(
                    "archive contains unsupported symlink or hardlink".into(),
                ));
            }
            if !matches!(kind, EntryType::Regular | EntryType::Directory) {
                continue;
            }
            let raw_path = entry
                .path()
                .map_err(|e| VoiceError::EngineFailed(format!("invalid tar entry path: {e}")))?;
            let rel = sanitize_archive_rel_path(&raw_path)?;
            let out_path = staging.join(&rel);
            if kind == EntryType::Directory {
                fs::create_dir_all(&out_path).map_err(|e| {
                    VoiceError::EngineFailed(format!(
                        "cannot create dir {}: {e}",
                        out_path.display()
                    ))
                })?;
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent).map_err(|e| {
                        VoiceError::EngineFailed(format!(
                            "cannot create parent dir {}: {e}",
                            parent.display()
                        ))
                    })?;
                }
                let mut out_file = File::create(&out_path).map_err(|e| {
                    VoiceError::EngineFailed(format!("cannot create {}: {e}", out_path.display()))
                })?;
                io::copy(&mut entry, &mut out_file).map_err(|e| {
                    VoiceError::EngineFailed(format!("cannot write {}: {e}", out_path.display()))
                })?;
            }
        }
        Ok(())
    })();

    if let Err(err) = unpack_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }

    // If the tarball extracted into a single top-level directory (like `sherpa-onnx-pocket-tts-int8-.../`),
    // promote that inner directory directly to `dest_dir/<model_id>` so paths are stable across releases.
    let mut top_entries: Vec<PathBuf> = fs::read_dir(&staging)
        .map_err(|e| VoiceError::EngineFailed(format!("cannot read staging dir: {e}")))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();

    let source_dir = if top_entries.len() == 1 && top_entries[0].is_dir() {
        top_entries.remove(0)
    } else {
        staging.clone()
    };

    let final_dir = dest_dir.join(model_id);
    if final_dir.exists() {
        let _ = fs::remove_dir_all(&final_dir);
    }
    fs::rename(&source_dir, &final_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&staging);
        VoiceError::EngineFailed(format!("cannot finalize {}: {e}", final_dir.display()))
    })?;
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }

    let marker = marker_path(dest_dir, model_id);
    fs::write(&marker, format!("{expected_sha256}\n"))
        .map_err(|e| VoiceError::EngineFailed(format!("cannot write marker: {e}")))?;

    // Remove the temporary downloaded archive once cleanly installed to save mobile disk space.
    let _ = fs::remove_file(archive_path);
    Ok(final_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bzip2::write::BzEncoder;
    use bzip2::Compression;

    #[test]
    fn installs_single_onnx_and_rejects_bad_checksum() {
        let dir = std::env::temp_dir().join(format!("hf-voice-inst-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let dl = dir.join("silero_vad_v5.onnx");
        fs::write(&dl, b"fake-onnx-bytes").unwrap();
        let digest = sha256_file(&dl).unwrap();

        let dest = dir.join("installed");
        let installed = install_voice_asset(&dl, "silero-vad-v5", &digest, &dest).unwrap();
        assert_eq!(installed, dest.join("silero_vad_v5.onnx"));
        assert!(is_asset_installed(&dest, "silero-vad-v5", &digest));

        // Bad checksum must fail and remove the bad download.
        let bad = dir.join("bad.onnx");
        fs::write(&bad, b"tampered").unwrap();
        let err = install_voice_asset(&bad, "silero-vad-v5", &"0".repeat(64), &dest);
        assert!(err.is_err());
        assert!(!bad.exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn installs_tar_bz2_and_flattens_top_directory() {
        let dir = std::env::temp_dir().join(format!("hf-voice-tar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let archive_path = dir.join("pocket-tts.tar.bz2");
        {
            let file = File::create(&archive_path).unwrap();
            let enc = BzEncoder::new(file, Compression::fast());
            let mut builder = tar::Builder::new(enc);
            let payload = b"hello-weights";
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(
                    &mut header,
                    "sherpa-onnx-pocket-tts/lm_main.int8.onnx",
                    &payload[..],
                )
                .unwrap();
            builder.finish().unwrap();
        }

        let digest = sha256_file(&archive_path).unwrap();
        let dest = dir.join("voice-models");
        let installed =
            install_voice_asset(&archive_path, "pocket-tts-int8", &digest, &dest).unwrap();
        assert_eq!(installed, dest.join("pocket-tts-int8"));
        assert!(installed.join("lm_main.int8.onnx").is_file());
        assert!(is_asset_installed(&dest, "pocket-tts-int8", &digest));
        assert!(
            !archive_path.exists(),
            "archive should be cleaned up after install"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_path_traversal_entries() {
        assert!(sanitize_archive_rel_path(Path::new("../evil.onnx")).is_err());
        assert!(sanitize_archive_rel_path(Path::new("/etc/passwd")).is_err());
        assert_eq!(
            sanitize_archive_rel_path(Path::new("./model/tokens.txt")).unwrap(),
            PathBuf::from("model/tokens.txt")
        );
    }
}
