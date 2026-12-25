//! The knock, 7-frame wire format, and resumable file transfer over an iroh bidirectional stream.

use std::path::{Path, PathBuf};

use hmac::{Hmac, Mac};
use iroh::endpoint::{RecvStream, SendStream};
use iroh::EndpointId;
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};
use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

use crate::{NearError, NearReceived};

/// ALPN for side-by-side over iroh.
pub const ALPN: &[u8] = b"homefellow/near/2";

/// Maximum single frame payload (1 MiB).
pub const MAX_FRAME_BYTES: usize = 1 << 20;

/// File transfer chunk size (64 KiB).
pub const CHUNK_BYTES: usize = 64 * 1024;

/// Maximum offer label length in characters.
pub const MAX_LABEL_CHARS: usize = 64;

/// Domain prefix for the knock MAC.
const KNOCK_PREFIX: &[u8] = b"homefellow/v1/near/knock\n";

type HmacSha256 = Hmac<Sha256>;

/// Computes the 32-byte knock proving the dialer holds `secret` for this exact pair of endpoints.
pub fn knock_tag(secret: &[u8; 16], dialer: &EndpointId, listener: &EndpointId) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC takes any key size");
    mac.update(KNOCK_PREFIX);
    mac.update(dialer.as_bytes());
    mac.update(listener.as_bytes());
    mac.finalize().into_bytes().into()
}

/// Constant-time verification of a knock tag.
pub fn verify_knock(
    secret: &[u8; 16],
    dialer: &EndpointId,
    listener: &EndpointId,
    tag: &[u8],
) -> bool {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC takes any key size");
    mac.update(KNOCK_PREFIX);
    mac.update(dialer.as_bytes());
    mac.update(listener.as_bytes());
    mac.verify_slice(tag).is_ok()
}

/// One frame on the wire (matching SideBySide.swift's framing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Offer {
        total: u64,
        sha256: [u8; 32],
        label: String,
    },
    Ready {
        have: u64,
    },
    Data(Vec<u8>),
    End,
    Done,
    Refused(String),
    Say(String),
}

impl Frame {
    fn tag_and_payload(&self) -> (u8, Vec<u8>) {
        match self {
            Frame::Offer {
                total,
                sha256,
                label,
            } => (
                1,
                serde_json::to_vec(&json!({
                    "v": 1,
                    "total": total,
                    "sha256": hex::encode(sha256),
                    "label": label,
                }))
                .expect("offer JSON"),
            ),
            Frame::Ready { have } => (
                2,
                serde_json::to_vec(&json!({ "have": have })).expect("ready JSON"),
            ),
            Frame::Data(d) => (3, d.clone()),
            Frame::End => (4, Vec::new()),
            Frame::Done => (5, Vec::new()),
            Frame::Refused(why) => (
                6,
                serde_json::to_vec(&json!({ "why": why })).expect("refused JSON"),
            ),
            Frame::Say(json_text) => (7, json_text.as_bytes().to_vec()),
        }
    }

    fn decode(tag: u8, payload: Vec<u8>) -> Result<Self, NearError> {
        let parse_json =
            |p: &[u8]| serde_json::from_slice::<Json>(p).map_err(|_| NearError::refused("framing"));
        match tag {
            1 => {
                let j = parse_json(&payload)?;
                if j.get("v").and_then(Json::as_u64) != Some(1) {
                    return Err(NearError::refused("version"));
                }
                let total = j
                    .get("total")
                    .and_then(Json::as_u64)
                    .ok_or_else(|| NearError::refused("framing"))?;
                let sha_hex = j
                    .get("sha256")
                    .and_then(Json::as_str)
                    .ok_or_else(|| NearError::refused("framing"))?;
                let sha_vec = hex::decode(sha_hex).map_err(|_| NearError::refused("framing"))?;
                let sha256: [u8; 32] = sha_vec
                    .try_into()
                    .map_err(|_| NearError::refused("framing"))?;
                let label = j
                    .get("label")
                    .and_then(Json::as_str)
                    .unwrap_or("")
                    .to_owned();
                Ok(Frame::Offer {
                    total,
                    sha256,
                    label,
                })
            }
            2 => {
                let j = parse_json(&payload)?;
                let have = j
                    .get("have")
                    .and_then(Json::as_u64)
                    .ok_or_else(|| NearError::refused("framing"))?;
                Ok(Frame::Ready { have })
            }
            3 => Ok(Frame::Data(payload)),
            4 => {
                if payload.is_empty() {
                    Ok(Frame::End)
                } else {
                    Err(NearError::refused("framing"))
                }
            }
            5 => {
                if payload.is_empty() {
                    Ok(Frame::Done)
                } else {
                    Err(NearError::refused("framing"))
                }
            }
            6 => {
                let j = parse_json(&payload)?;
                let why = j.get("why").and_then(Json::as_str).unwrap_or("").to_owned();
                Ok(Frame::Refused(why))
            }
            7 => {
                let text = String::from_utf8(payload).map_err(|_| NearError::refused("framing"))?;
                let j: Json =
                    serde_json::from_str(&text).map_err(|_| NearError::refused("framing"))?;
                if !j.get("kind").and_then(Json::as_str).is_some() {
                    return Err(NearError::refused("framing"));
                }
                Ok(Frame::Say(text))
            }
            _ => Err(NearError::refused("framing")),
        }
    }

    /// Encodes a single wire frame (`tag: u8 || len: u32-be || payload`), matching [`write_frame`].
    pub fn encode_wire(&self) -> Result<Vec<u8>, NearError> {
        let (tag, payload) = self.tag_and_payload();
        if payload.len() > MAX_FRAME_BYTES {
            return Err(NearError::refused("too_large"));
        }
        let mut out = Vec::with_capacity(5 + payload.len());
        out.push(tag);
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&payload);
        Ok(out)
    }

    /// Decodes a single wire frame from its exact wire bytes, matching [`read_frame`].
    pub fn decode_wire(bytes: &[u8]) -> Result<Self, NearError> {
        if bytes.len() < 5 {
            return Err(NearError::refused("framing"));
        }
        let tag = bytes[0];
        let len = u32::from_be_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]) as usize;
        if !(1..=7).contains(&tag) || len > MAX_FRAME_BYTES || bytes.len() != 5 + len {
            return Err(NearError::refused("framing"));
        }
        Self::decode(tag, bytes[5..].to_vec())
    }
}

pub async fn write_frame(send: &mut SendStream, frame: &Frame) -> Result<(), NearError> {
    let wire = frame.encode_wire()?;
    send.write_all(&wire)
        .await
        .map_err(|_| NearError::Cut { have: 0 })?;
    Ok(())
}

pub async fn read_frame(recv: &mut RecvStream) -> Result<Frame, NearError> {
    let mut header = [0u8; 5];
    recv.read_exact(&mut header)
        .await
        .map_err(|_| NearError::Cut { have: 0 })?;
    let tag = header[0];
    let len = u32::from_be_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if !(1..=7).contains(&tag) || len > MAX_FRAME_BYTES {
        return Err(NearError::refused("framing"));
    }
    let mut payload = vec![0u8; len];
    if len > 0 {
        recv.read_exact(&mut payload)
            .await
            .map_err(|_| NearError::Cut { have: 0 })?;
    }
    Frame::decode(tag, payload)
}

/// Sends one file from `path`, resuming from the offset the receiver already holds.
#[allow(clippy::too_many_arguments)]
pub async fn send_file<F>(
    send: &mut SendStream,
    recv: &mut RecvStream,
    path: &Path,
    total: u64,
    sha256: [u8; 32],
    label: &str,
    cut_after: Option<u64>,
    mut progress: F,
) -> Result<(), NearError>
where
    F: FnMut(u64, u64),
{
    write_frame(
        send,
        &Frame::Offer {
            total,
            sha256,
            label: label.to_owned(),
        },
    )
    .await?;
    let have = match read_frame(recv).await? {
        Frame::Ready { have } => have,
        Frame::Refused(why) => return Err(NearError::Refused { why }),
        _ => return Err(NearError::refused("version")),
    };
    if have > total {
        let _ = write_frame(send, &Frame::Refused("framing".into())).await;
        return Err(NearError::refused("framing"));
    }
    let mut at = have;
    progress(at, total);
    let mut file = fs::File::open(path).await.map_err(|e| NearError::Failed {
        message: e.to_string(),
    })?;
    file.seek(std::io::SeekFrom::Start(at))
        .await
        .map_err(|e| NearError::Failed {
            message: e.to_string(),
        })?;
    let mut buf = vec![0u8; CHUNK_BYTES];
    while at < total {
        if let Some(limit) = cut_after {
            if at >= limit {
                return Err(NearError::Cut { have: at });
            }
        }
        let want = ((total - at) as usize).min(CHUNK_BYTES);
        let n = file
            .read(&mut buf[..want])
            .await
            .map_err(|_| NearError::Damaged)?;
        if n == 0 {
            return Err(NearError::Damaged);
        }
        write_frame(send, &Frame::Data(buf[..n].to_vec()))
            .await
            .map_err(|_| NearError::Cut { have: at })?;
        at += n as u64;
        progress(at, total);
    }
    write_frame(send, &Frame::End)
        .await
        .map_err(|_| NearError::Cut { have: at })?;
    match read_frame(recv).await {
        Ok(Frame::Done) => Ok(()),
        Ok(Frame::Refused(why)) if why == "hash" => Err(NearError::Damaged),
        Ok(Frame::Refused(why)) => Err(NearError::Refused { why }),
        Ok(_) => Err(NearError::refused("framing")),
        Err(NearError::Cut { .. }) => Err(NearError::Cut { have: at }),
        Err(e) => Err(e),
    }
}

/// Receives one file into `temp_dir`, resuming any partial file matching the offered SHA-256.
pub async fn receive_file<F>(
    send: &mut SendStream,
    recv: &mut RecvStream,
    temp_dir: &Path,
    max_total: u64,
    mut progress: F,
) -> Result<NearReceived, NearError>
where
    F: FnMut(u64, u64, &str),
{
    let (total, sha256, label) = match read_frame(recv).await? {
        Frame::Offer {
            total,
            sha256,
            label,
        } => (total, sha256, label),
        Frame::Refused(why) => return Err(NearError::Refused { why }),
        _ => {
            let _ = write_frame(send, &Frame::Refused("version".into())).await;
            return Err(NearError::refused("version"));
        }
    };
    if total > max_total || label.chars().count() > MAX_LABEL_CHARS {
        let _ = write_frame(send, &Frame::Refused("too_large".into())).await;
        return Err(NearError::refused("too_large"));
    }
    fs::create_dir_all(temp_dir)
        .await
        .map_err(|e| NearError::Failed {
            message: e.to_string(),
        })?;
    let hex_sha = hex::encode(sha256);
    let part = partial_path(temp_dir, &hex_sha);
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&part)
        .await
        .map_err(|e| NearError::Failed {
            message: e.to_string(),
        })?;
    let mut have = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    if have > total {
        file.set_len(0).await.map_err(|e| NearError::Failed {
            message: e.to_string(),
        })?;
        have = 0;
    }
    file.seek(std::io::SeekFrom::End(0))
        .await
        .map_err(|e| NearError::Failed {
            message: e.to_string(),
        })?;
    progress(have, total, &label);
    write_frame(send, &Frame::Ready { have })
        .await
        .map_err(|e| match e {
            NearError::Cut { .. } => NearError::Cut { have },
            other => other,
        })?;
    loop {
        match read_frame(recv).await {
            Ok(Frame::Data(chunk)) => {
                let next = have
                    .checked_add(chunk.len() as u64)
                    .ok_or(NearError::Damaged)?;
                if next > total {
                    return Err(NearError::Damaged);
                }
                file.write_all(&chunk)
                    .await
                    .map_err(|e| NearError::Failed {
                        message: e.to_string(),
                    })?;
                have = next;
                progress(have, total, &label);
            }
            Ok(Frame::End) => break,
            Ok(Frame::Refused(why)) => return Err(NearError::Refused { why }),
            Ok(_) => return Err(NearError::refused("framing")),
            Err(NearError::Cut { .. }) => return Err(NearError::Cut { have }),
            Err(e) => return Err(e),
        }
    }
    file.sync_all().await.map_err(|e| NearError::Failed {
        message: e.to_string(),
    })?;
    drop(file);
    let actual_sha = hash_file(&part).await?;
    if have != total || actual_sha != sha256 {
        let _ = fs::remove_file(&part).await;
        let _ = write_frame(send, &Frame::Refused("hash".into())).await;
        return Err(NearError::Damaged);
    }
    let whole = temp_dir.join(format!("near-{hex_sha}.whole"));
    let _ = fs::remove_file(&whole).await;
    fs::rename(&part, &whole)
        .await
        .map_err(|e| NearError::Failed {
            message: e.to_string(),
        })?;
    if let Err(e) = write_frame(send, &Frame::Done).await {
        let _ = fs::remove_file(&whole).await;
        return Err(match e {
            NearError::Cut { .. } => NearError::Cut { have },
            other => other,
        });
    }
    Ok(NearReceived {
        path: whole.display().to_string(),
        label,
        sha256: hex_sha,
    })
}

pub fn partial_path(temp_dir: &Path, sha256_hex: &str) -> PathBuf {
    temp_dir.join(format!("near-{sha256_hex}.part"))
}

pub async fn hash_file(path: &Path) -> Result<[u8; 32], NearError> {
    let mut f = fs::File::open(path).await.map_err(|e| NearError::Failed {
        message: e.to_string(),
    })?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf).await.map_err(|e| NearError::Failed {
            message: e.to_string(),
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}

/// Removes temporary `near-*.part` / `near-*.whole` files older than `older_than_secs` (0 = all).
pub fn clean_temp(temp_dir: &Path, older_than_secs: u64) {
    let Ok(entries) = std::fs::read_dir(temp_dir) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if !(s.starts_with("near-") && (s.ends_with(".part") || s.ends_with(".whole"))) {
            continue;
        }
        if older_than_secs > 0 {
            let Ok(meta) = entry.metadata() else { continue };
            let Ok(modified) = meta.modified() else {
                continue;
            };
            if now
                .duration_since(modified)
                .map(|d| d.as_secs() < older_than_secs)
                .unwrap_or(true)
            {
                continue;
            }
        }
        let _ = std::fs::remove_file(entry.path());
    }
}
