//! UniFFI surface for side-by-side pairing over iroh (`homefellow-near`), shared by Swift and Kotlin.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use homefellow_near::{EndpointOptions, NearCode, RelayChoice};

#[derive(Debug, uniffi::Error)]
pub enum NearError {
    InvalidCode,
    NotFound,
    NoOneCame,
    WrongCode,
    Cut { have: u64 },
    Damaged,
    Refused { why: String },
    Declined,
    OtherSide { why: String },
    Failed { reason: String },
}

impl std::fmt::Display for NearError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for NearError {}

impl From<homefellow_near::NearError> for NearError {
    fn from(e: homefellow_near::NearError) -> Self {
        match e {
            homefellow_near::NearError::InvalidCode => Self::InvalidCode,
            homefellow_near::NearError::NotFound => Self::NotFound,
            homefellow_near::NearError::NoOneCame => Self::NoOneCame,
            homefellow_near::NearError::WrongCode => Self::WrongCode,
            homefellow_near::NearError::Cut { have } => Self::Cut { have },
            homefellow_near::NearError::Damaged => Self::Damaged,
            homefellow_near::NearError::Refused { why } => Self::Refused { why },
            homefellow_near::NearError::Declined => Self::Declined,
            homefellow_near::NearError::OtherSide { why } => Self::OtherSide { why },
            homefellow_near::NearError::Failed { message } => Self::Failed { reason: message },
        }
    }
}

/// Decoded pieces of an `hfnear2:` pairing code.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NearParsedCode {
    pub text: String,
    pub secret: Vec<u8>,
}

/// A received, SHA-256-verified file written to disk.
#[derive(Debug, Clone, uniffi::Record)]
pub struct NearReceivedFile {
    pub path: String,
    pub label: String,
    pub sha256: String,
}

/// Square QR code matrix (`size * size`, row-major, `true` = dark).
#[derive(Debug, Clone, uniffi::Record)]
pub struct QrMatrix {
    pub size: u32,
    pub modules: Vec<bool>,
}

/// Progress updates during file send/receive.
#[uniffi::export(callback_interface)]
pub trait NearProgress: Send + Sync {
    fn on_progress(&self, have: u64, total: u64, label: String);
}

/// A listener showing a pairing code and waiting for a member device.
#[derive(uniffi::Object)]
pub struct NearListener {
    inner: homefellow_near::NearListener,
}

#[uniffi::export]
impl NearListener {
    pub fn code(&self) -> String {
        self.inner.code_text()
    }

    pub fn secret(&self) -> Vec<u8> {
        self.inner.secret().to_vec()
    }

    pub fn accept(&self, timeout_secs: u32) -> Result<Arc<NearLink>, NearError> {
        let link = self
            .inner
            .accept(Duration::from_secs(u64::from(timeout_secs)))?;
        Ok(Arc::new(NearLink { inner: link }))
    }

    pub fn stop(&self) {
        self.inner.stop();
    }
}

/// An open, authenticated pairing channel between two devices.
#[derive(uniffi::Object)]
pub struct NearLink {
    inner: homefellow_near::NearLink,
}

#[uniffi::export]
impl NearLink {
    pub fn send_say(&self, json: String) -> Result<(), NearError> {
        self.inner.send_say(&json).map_err(NearError::from)
    }

    pub fn recv_say(&self, expected_kind: String) -> Result<String, NearError> {
        self.inner.recv_say(&expected_kind).map_err(NearError::from)
    }

    pub fn send_file(
        &self,
        path: String,
        total: u64,
        sha256_hex: String,
        label: String,
        progress: Option<Box<dyn NearProgress>>,
    ) -> Result<(), NearError> {
        let file_path = Path::new(&path);
        let actual_size = std::fs::metadata(file_path)
            .map_err(|e| NearError::Failed {
                reason: e.to_string(),
            })?
            .len();
        let total = if total == 0 {
            actual_size
        } else if total != actual_size {
            return Err(NearError::Damaged);
        } else {
            actual_size
        };
        let lbl = label.clone();
        self.inner
            .send_file(file_path, total, &sha256_hex, &label, None, |have, tot| {
                if let Some(p) = &progress {
                    p.on_progress(have, tot, lbl.clone());
                }
            })
            .map_err(NearError::from)
    }

    pub fn receive_file(
        &self,
        temp_dir: String,
        max_total: u64,
        progress: Option<Box<dyn NearProgress>>,
    ) -> Result<NearReceivedFile, NearError> {
        let rec = self
            .inner
            .receive_file(Path::new(&temp_dir), max_total, |have, tot, lbl| {
                if let Some(p) = &progress {
                    p.on_progress(have, tot, lbl.to_owned());
                }
            })?;
        Ok(NearReceivedFile {
            path: rec.path,
            label: rec.label,
            sha256: rec.sha256,
        })
    }

    pub fn transport_kind(&self) -> String {
        self.inner.transport_kind()
    }

    pub fn finish(&self) {
        self.inner.close();
    }
}

/// Parses an `hfnear2:` code and returns its normalized text and 16-byte secret.
#[uniffi::export]
pub fn near_parse_code(text: String) -> Result<NearParsedCode, NearError> {
    let parsed = NearCode::parse(&text)?;
    Ok(NearParsedCode {
        text: parsed.encode(),
        secret: parsed.secret.to_vec(),
    })
}

/// Encodes `text` into a QR matrix for rendering natively on any platform.
#[uniffi::export]
pub fn near_qr_matrix(text: String) -> Result<QrMatrix, NearError> {
    let m = homefellow_near::qr_matrix(&text)?;
    Ok(QrMatrix {
        size: m.size,
        modules: m.modules,
    })
}

/// Starts listening for a side-by-side connection over iroh. Pass `relay_url = None` for
/// Homefellow's default relay (`https://relay.homefellow.org`), `"none"` for direct-only loopback tests.
#[uniffi::export]
pub fn near_start_listener(
    relay_url: Option<String>,
    loopback_only: bool,
    relay_only: bool,
) -> Result<Arc<NearListener>, NearError> {
    let relay = RelayChoice::from_option(relay_url.as_deref())?;
    let inner = homefellow_near::NearListener::start(EndpointOptions {
        relay,
        loopback_only,
        relay_only,
        relay_tls: None,
    })?;
    Ok(Arc::new(NearListener { inner }))
}

/// Connects to a device showing an `hfnear2:` code over iroh (direct LAN when possible, relay fallback).
#[uniffi::export]
pub fn near_connect(
    code: String,
    timeout_secs: u32,
    relay_only: bool,
) -> Result<Arc<NearLink>, NearError> {
    let inner = homefellow_near::connect(
        &code,
        Duration::from_secs(u64::from(timeout_secs)),
        relay_only,
    )?;
    Ok(Arc::new(NearLink { inner }))
}

/// Cleans temporary side-by-side files in `temp_dir` older than `older_than_secs` (0 removes all).
#[uniffi::export]
pub fn near_clean_temp(temp_dir: String, older_than_secs: u64) {
    homefellow_near::clean_temp(Path::new(&temp_dir), older_than_secs);
}
