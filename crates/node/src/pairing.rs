//! Joining side by side (docs/formats.md section 16): the hub shows an `hfnear2:` code, a grown-up's phone scans
//! it (Settings, then Devices, then Add a device side by side), both show the same six digits, and once the
//! grown-up says yes the phone hands over an invite sealed to the hub and a copy of the household, then the
//! photos the hub lacks.
//!
//! The hub plays the new device's part exactly as the phones do (`NearJoin.kt`, `SideBySide.swift`): `hello`,
//! `nonce`, `invite`, the copy, `owed`, `files`, each file, `all_here`. Whatever the phone says it is ("The
//! household's, shared" or someone's), the hub joins as the household's always-on home hub
//! (`Device::join_near_node`): no person, never a grown-up's. A grown-up's admission is refused and its keys
//! deleted ([`crate::member::refuse_grown_ups`]).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use homefellow_core::{CopyLimits, Device, Status, SyncError, SyncReport};
use homefellow_near::{EndpointOptions, NearLink, NearListener};
use homefellow_protocol::copy::{piece_from_text, piece_to_text, NEAR_NONCE_BYTES};
use homefellow_protocol::RowId;
use serde_json::{json, Value};

use crate::{NodeError, NodeResult};

/// What the conversation has reached, for the terminal or the console to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingEvent {
    /// The code to scan.
    Code(String),
    /// A phone with the code connected.
    Connected,
    /// The six digits both screens show ("481 205"): the grown-up checks them before saying yes.
    Digits(String),
    /// The household's copy arriving.
    Copy { have: u64, total: u64 },
    /// Joining and loading the copy.
    Loading,
    /// Photos and files arriving.
    Photos { done: usize, of: usize },
}

/// What joining side by side did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearJoined {
    /// It already belonged and was only refilled (no invite).
    pub refill: bool,
    /// The phone said it's the household's, shared (it joins as the household's home hub either way).
    pub shared: bool,
    /// Files that arrived over the same channel.
    pub files_taken: usize,
    /// What joining's first catching up did.
    pub report: SyncReport,
}

/// The six digits as both screens show them: "481 205".
pub fn format_digits(raw: &str) -> String {
    if raw.len() == 6 && raw.is_ascii() {
        format!("{} {}", &raw[..3], &raw[3..])
    } else {
        raw.to_owned()
    }
}

/// The most a sealed file carrying `bytes` may be on the wire, as the phones allow.
fn sealed_cap(bytes: u64) -> u64 {
    bytes.saturating_add(bytes / 64).saturating_add(1 << 20)
}

fn refused(why: &str) -> NodeError {
    NodeError::Pairing(why.to_owned())
}

fn say(link: &NearLink, message: Value) -> NodeResult<()> {
    Ok(link.send_say(&message.to_string())?)
}

fn heard(link: &NearLink, kind: &str) -> NodeResult<Value> {
    let text = link.recv_say(kind)?;
    serde_json::from_str(&text).map_err(|_| refused("framing"))
}

/// A text field, never JSON's null read as "null".
fn text_field(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Starts listening and shows the code with `on`, waits up to `wait` for a phone to scan it, then joins
/// ([`converse`]).
pub fn join_near(
    device: &mut Device,
    device_name: &str,
    endpoint: EndpointOptions,
    wait: Duration,
    temp_dir: &Path,
    on: &mut dyn FnMut(PairingEvent),
) -> NodeResult<NearJoined> {
    crate::member::refuse_grown_ups(device)?;
    let listener = NearListener::start(endpoint)?;
    on(PairingEvent::Code(listener.code_text()));
    let link = listener.accept(wait)?;
    let result = converse(device, device_name, &listener.secret(), &link, temp_dir, on);
    link.close();
    listener.stop();
    result
}

/// The new device's half of the conversation on an open channel, with the code's one-time `secret`.
pub fn converse(
    device: &mut Device,
    device_name: &str,
    secret: &[u8; 16],
    link: &NearLink,
    temp_dir: &Path,
    on: &mut dyn FnMut(PairingEvent),
) -> NodeResult<NearJoined> {
    on(PairingEvent::Connected);
    crate::keystore::make_private_dir(temp_dir)?;
    homefellow_near::clean_temp(temp_dir, 24 * 60 * 60);
    let result = converse_inner(device, device_name, secret, link, temp_dir, on);
    homefellow_near::clean_temp(temp_dir, 0);
    result
}

fn converse_inner(
    device: &mut Device,
    device_name: &str,
    secret: &[u8; 16],
    link: &NearLink,
    temp_dir: &Path,
    on: &mut dyn FnMut(PairingEvent),
) -> NodeResult<NearJoined> {
    let hello = device.near_hello(device_name, secret)?;
    say(
        link,
        json!({"kind": "hello", "hello": piece_to_text(&hello)}),
    )?;

    let nonce_msg = heard(link, "nonce")?;
    let nonce: [u8; NEAR_NONCE_BYTES] = text_field(&nonce_msg, "nonce")
        .and_then(|n| piece_from_text(&n).ok())
        .and_then(|n| n.try_into().ok())
        .ok_or_else(|| refused("framing"))?;
    let digits = Device::near_confirmation(&hello, secret, &nonce);
    on(PairingEvent::Digits(format_digits(&digits)));

    let invite_msg = heard(link, "invite")?;
    let invite_sealed = match text_field(&invite_msg, "invite_sealed") {
        Some(t) => Some(piece_from_text(&t).map_err(|_| refused("framing"))?),
        None => None,
    };
    let shared = invite_msg
        .get("shared")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let name = text_field(&invite_msg, "name").unwrap_or_else(|| device_name.to_owned());

    let limits = CopyLimits::get();
    let copy = link.receive_file(temp_dir, sealed_cap(limits.copy_bytes), |have, total, _| {
        on(PairingEvent::Copy { have, total })
    })?;
    on(PairingEvent::Loading);
    let copy_path = PathBuf::from(&copy.path);
    let joined = match &invite_sealed {
        Some(sealed) => device.join_near_node(sealed, &copy_path, &name),
        None => device.load_near(&copy_path),
    };
    let _ = std::fs::remove_file(&copy_path);
    let report = match joined {
        Ok(r) => r,
        Err(SyncError::GrownUpsDevice) => {
            log_line!(
                "error",
                "let in as a grown-up's device: deleted this hub's keys and copy of the household"
            );
            let _ = say(
                link,
                json!({"kind": "failed", "why": "A home hub can't be a grown-up's device."}),
            );
            return Err(NodeError::GrownUpsDevice);
        }
        Err(e) => {
            // Joined all the same if the mailbox let it in: the copy comes another way.
            let already_in = invite_sealed.is_some() && device.near_am_i_in().unwrap_or(false);
            if !already_in {
                let _ = say(
                    link,
                    json!({"kind": "failed", "why": "Couldn't load the household."}),
                );
                return Err(e.into());
            }
            SyncReport::default()
        }
    };
    if let Err(e) = crate::member::refuse_grown_ups(device) {
        let _ = say(
            link,
            json!({"kind": "failed", "why": "A home hub can't be a grown-up's device."}),
        );
        return Err(e);
    }

    // Photos follow over the same channel; any trouble here doesn't undo joining (they come from the mailbox).
    let files_taken = match take_files(device, link, temp_dir, invite_sealed.is_none(), on) {
        Ok(n) => n,
        Err(e) => {
            log_line!(
                "warn",
                "photos side by side stopped: {e}; they'll come from the mailbox"
            );
            0
        }
    };
    Ok(NearJoined {
        refill: invite_sealed.is_none(),
        shared,
        files_taken,
        report,
    })
}

fn take_files(
    device: &mut Device,
    link: &NearLink,
    temp_dir: &Path,
    refill: bool,
    on: &mut dyn FnMut(PairingEvent),
) -> NodeResult<usize> {
    let owed = if refill {
        device.missing_files()?
    } else {
        device.files_owed()?
    };
    let owed_text: Vec<String> = owed.iter().map(RowId::to_text).collect();
    say(link, json!({"kind": "owed", "files": owed_text}))?;
    let files_msg = heard(link, "files")?;
    let count = files_msg
        .get("count")
        .and_then(Value::as_u64)
        .map_or(0, |c| usize::try_from(c).unwrap_or(usize::MAX))
        .min(owed.len());
    let not_held: Vec<RowId> = files_msg
        .get("not_held")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|s| RowId::parse(s).ok())
        .filter(|id| owed.contains(id))
        .collect();
    if !not_held.is_empty() {
        device.near_files_not_held(&not_held)?;
    }
    let file_cap = sealed_cap(CopyLimits::get().file_bytes);
    let mut taken = 0;
    for i in 0..count {
        let f = link.receive_file(temp_dir, file_cap, |_, _, _| {})?;
        let path = PathBuf::from(&f.path);
        match device.take_near_file(&path) {
            Ok(_) => taken += 1,
            Err(e) => log_line!("warn", "a file side by side didn't check out: {e}"),
        }
        let _ = std::fs::remove_file(&path);
        on(PairingEvent::Photos {
            done: i + 1,
            of: count,
        });
    }
    say(link, json!({"kind": "all_here"}))?;
    Ok(taken)
}

/// Whether the device can join side by side now: not yet in a household (or restored, or removed), or one that
/// belongs and wants a refill.
pub fn can_pair(device: &Device) -> NodeResult<bool> {
    Ok(match device.status()? {
        Status::NotSetUp | Status::NeedsInvite | Status::Removed { .. } => true,
        Status::Member { adult, .. } => adult != Some(true),
    })
}

/// The code as a QR code for a terminal: black on white whatever the terminal's colours, two rows of modules
/// per line, with a quiet zone.
pub fn qr_for_terminal(text: &str) -> NodeResult<String> {
    let m = homefellow_near::qr_matrix(text)?;
    let quiet = 2i64;
    let size = m.size as i64;
    let dark = |x: i64, y: i64| -> bool {
        x >= 0 && y >= 0 && x < size && y < size && m.modules[(y * size + x) as usize]
    };
    let mut out = String::new();
    let mut y = -quiet;
    while y < size + quiet {
        for x in -quiet..size + quiet {
            // The upper half block in the top module's colour over the bottom module's.
            let fg = if dark(x, y) { 30 } else { 97 };
            let bg = if dark(x, y + 1) { 40 } else { 107 };
            let _ = write!(out, "\x1b[{fg};{bg}m\u{2580}");
        }
        out.push_str("\x1b[0m\n");
        y += 2;
    }
    Ok(out)
}

/// The code as an SVG image, for the console: black on white, with a quiet zone, no script.
pub fn qr_svg(text: &str) -> NodeResult<String> {
    let m = homefellow_near::qr_matrix(text)?;
    let quiet = 4;
    let total = m.size + 2 * quiet;
    let mut path = String::new();
    for y in 0..m.size {
        for x in 0..m.size {
            if m.modules[(y * m.size + x) as usize] {
                let _ = write!(path, "M{} {}h1v1h-1z", x + quiet, y + quiet);
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" width=\"288\" \
         height=\"288\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"Code to scan\">\
         <rect width=\"{total}\" height=\"{total}\" fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\"/></svg>"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_shown_in_two_groups() {
        assert_eq!(format_digits("481205"), "481 205");
        assert_eq!(format_digits("12"), "12");
    }

    #[test]
    fn codes_render_for_a_terminal_and_a_page() {
        let code = "hfnear2:eyJrIjoiYWJjIn0";
        let t = qr_for_terminal(code).unwrap();
        assert!(t.lines().count() > 10);
        assert!(t.contains('\u{2580}'));
        let svg = qr_svg(code).unwrap();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("h1v1h-1z"));
        assert!(!svg.contains("<script"));
    }

    #[test]
    fn the_caps_leave_room_for_sealing() {
        assert!(sealed_cap(1000) > 1000 + (1 << 20) - 1);
        assert_eq!(sealed_cap(u64::MAX), u64::MAX);
    }
}
