//! The pairing code (`hfnear2:<payload>`) and QR matrix generation (docs/formats.md section 16).

use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use iroh::{EndpointAddr, EndpointId, RelayUrl};
use serde::{Deserialize, Serialize};

use crate::NearError;

/// Homefellow's public iroh relay (services/relay/iroh-relay.toml).
pub const DEFAULT_RELAY_URL: &str = "https://relay.homefellow.org";

/// Prefix for iroh-based side-by-side codes.
pub const CODE_PREFIX: &str = "hfnear2:";

/// Maximum decoded JSON payload size inside a code.
pub const MAX_CODE_JSON_BYTES: usize = 1024;

/// Maximum direct IP:port hints carried inside a code.
pub const MAX_CODE_ADDRS: usize = 6;

/// Which relay a pairing code names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayChoice {
    /// Homefellow's default relay (`DEFAULT_RELAY_URL`), omitted on the wire.
    Default,
    /// A custom relay URL (`https://...` or `http://...` in local tests).
    Custom(String),
    /// Direct only, no relay (written `"none"`, used by loopback tests).
    Disabled,
}

impl RelayChoice {
    pub fn url(&self) -> Option<&str> {
        match self {
            Self::Default => Some(DEFAULT_RELAY_URL),
            Self::Custom(u) => Some(u.as_str()),
            Self::Disabled => None,
        }
    }

    pub fn from_option(opt: Option<&str>) -> Result<Self, NearError> {
        match opt.map(str::trim) {
            None | Some("") => Ok(Self::Default),
            Some("none") | Some("off") => Ok(Self::Disabled),
            Some(u) if u == DEFAULT_RELAY_URL => Ok(Self::Default),
            Some(u) => {
                parse_relay_url(u)?;
                Ok(Self::Custom(u.to_owned()))
            }
        }
    }
}

pub fn parse_relay_url(text: &str) -> Result<RelayUrl, NearError> {
    let t = text.trim();
    if !(t.starts_with("https://") || t.starts_with("http://")) {
        return Err(NearError::InvalidCode);
    }
    let url = RelayUrl::from_str(t).map_err(|_| NearError::InvalidCode)?;
    if url.scheme() == "http" {
        let loopback = matches!(
            url.host_str(),
            Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
        );
        if !loopback {
            return Err(NearError::InvalidCode);
        }
    }
    Ok(url)
}

/// Decoded contents of an `hfnear2:` pairing code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearCode {
    /// Ephemeral iroh endpoint public key for this pairing session.
    pub key: EndpointId,
    /// 16-byte one-time pairing secret (for the knock, `hello.secret_hash`, and 6-digit confirmation).
    pub secret: [u8; 16],
    /// Direct `ip:port` hints tried first on the local network.
    pub addrs: Vec<SocketAddr>,
    /// Relay fallback.
    pub relay: RelayChoice,
}

#[derive(Serialize, Deserialize)]
struct WireCode {
    k: String,
    s: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    a: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    r: Option<String>,
}

impl NearCode {
    pub fn encode(&self) -> String {
        let r = match &self.relay {
            RelayChoice::Default => None,
            RelayChoice::Custom(u) => Some(u.clone()),
            RelayChoice::Disabled => Some("none".to_owned()),
        };
        let wire = WireCode {
            k: URL_SAFE_NO_PAD.encode(self.key.as_bytes()),
            s: URL_SAFE_NO_PAD.encode(self.secret),
            a: self
                .addrs
                .iter()
                .take(MAX_CODE_ADDRS)
                .map(ToString::to_string)
                .collect(),
            r,
        };
        let json = serde_json::to_vec(&wire).expect("WireCode serializes");
        format!("{CODE_PREFIX}{}", URL_SAFE_NO_PAD.encode(json))
    }

    pub fn parse(text: &str) -> Result<Self, NearError> {
        // Bound input size before allocating the whitespace-stripped string.
        const MAX_ENCODED_LEN: usize = CODE_PREFIX.len() + MAX_CODE_JSON_BYTES * 2;
        if text.len() > MAX_ENCODED_LEN * 4 {
            return Err(NearError::InvalidCode);
        }
        let mut trimmed = String::with_capacity(text.len().min(MAX_ENCODED_LEN));
        for c in text.chars() {
            if !c.is_whitespace() {
                if trimmed.len() + c.len_utf8() > MAX_ENCODED_LEN {
                    return Err(NearError::InvalidCode);
                }
                trimmed.push(c);
            }
        }
        let rest = trimmed
            .strip_prefix(CODE_PREFIX)
            .ok_or(NearError::InvalidCode)?;
        if rest.is_empty() || rest.len() > MAX_CODE_JSON_BYTES * 2 {
            return Err(NearError::InvalidCode);
        }
        let raw = URL_SAFE_NO_PAD
            .decode(rest)
            .map_err(|_| NearError::InvalidCode)?;
        if raw.len() > MAX_CODE_JSON_BYTES {
            return Err(NearError::InvalidCode);
        }
        let wire: WireCode = serde_json::from_slice(&raw).map_err(|_| NearError::InvalidCode)?;
        let key_bytes: [u8; 32] = URL_SAFE_NO_PAD
            .decode(&wire.k)
            .map_err(|_| NearError::InvalidCode)?
            .try_into()
            .map_err(|_| NearError::InvalidCode)?;
        let key = EndpointId::from_bytes(&key_bytes).map_err(|_| NearError::InvalidCode)?;
        let secret: [u8; 16] = URL_SAFE_NO_PAD
            .decode(&wire.s)
            .map_err(|_| NearError::InvalidCode)?
            .try_into()
            .map_err(|_| NearError::InvalidCode)?;
        let addrs: Vec<SocketAddr> = wire
            .a
            .iter()
            .take(MAX_CODE_ADDRS)
            .filter_map(|s| s.parse::<SocketAddr>().ok())
            .collect();
        let relay = RelayChoice::from_option(wire.r.as_deref())?;
        Ok(Self {
            key,
            secret,
            addrs,
            relay,
        })
    }

    /// Builds an iroh [`EndpointAddr`] carrying the key, direct hints, and relay URL.
    pub fn endpoint_addr(&self, relay_only: bool) -> Result<EndpointAddr, NearError> {
        let mut addr = EndpointAddr::new(self.key);
        if let Some(url) = self.relay.url() {
            addr = addr.with_relay_url(parse_relay_url(url)?);
        }
        if !relay_only {
            for &sa in &self.addrs {
                addr = addr.with_ip_addr(sa);
            }
        }
        Ok(addr)
    }
}

/// Filters socket addresses down to those another device on the LAN (or internet) can actually dial.
/// When `allow_loopback` is true (unit tests), loopback addresses are kept instead of LAN ones.
pub fn useful_addrs(
    addrs: impl IntoIterator<Item = SocketAddr>,
    allow_loopback: bool,
) -> Vec<SocketAddr> {
    let mut out: Vec<SocketAddr> = addrs
        .into_iter()
        .filter(|sa| {
            if allow_loopback {
                return sa.ip().is_loopback();
            }
            match sa.ip() {
                IpAddr::V4(v4) => {
                    !v4.is_loopback()
                        && !v4.is_unspecified()
                        && !v4.is_multicast()
                        && !v4.is_link_local()
                        && !v4.is_broadcast()
                }
                IpAddr::V6(v6) => {
                    let seg0 = v6.segments()[0];
                    let is_link_local = (seg0 & 0xffc0) == 0xfe80;
                    !v6.is_loopback()
                        && !v6.is_unspecified()
                        && !v6.is_multicast()
                        && !is_link_local
                }
            }
        })
        .collect();
    // Prefer IPv4 LAN addresses first (smaller & most reliable across home Wi-Fi), then IPv6.
    out.sort_by_key(|sa| if sa.is_ipv4() { 0u8 } else { 1u8 });
    out.dedup();
    out.truncate(MAX_CODE_ADDRS);
    out
}

/// Square QR matrix: `size * size` booleans, row-major (`true` = dark module).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub size: u32,
    pub modules: Vec<bool>,
}

/// Encodes `text` as a QR matrix (medium error correction, crisp for camera scanning).
pub fn qr_matrix(text: &str) -> Result<QrMatrix, NearError> {
    let qr = qrcode::QrCode::with_error_correction_level(text.as_bytes(), qrcode::EcLevel::M)
        .map_err(|e| NearError::Failed {
            message: format!("QR encoding failed: {e}"),
        })?;
    let size = qr.width() as u32;
    let modules = qr
        .into_colors()
        .into_iter()
        .map(|c| c == qrcode::Color::Dark)
        .collect();
    Ok(QrMatrix { size, modules })
}
