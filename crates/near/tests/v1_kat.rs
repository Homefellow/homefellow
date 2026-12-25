//! Frozen v1.0 byte-level known-answer tests for `hfnear2:` pairing codes, pre-hello HMAC knock,
//! and the 7-frame wire format (`B7`).

use std::net::SocketAddr;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use homefellow_near::code::{NearCode, RelayChoice, CODE_PREFIX};
use homefellow_near::wire::{knock_tag, verify_knock, Frame, ALPN};
use iroh::SecretKey;

fn deterministic_endpoint(seed: u8) -> iroh::EndpointId {
    SecretKey::from_bytes(&[seed; 32]).public()
}

#[test]
fn hfnear2_payload_kat_and_forward_compat() {
    assert_eq!(CODE_PREFIX, "hfnear2:");
    assert_eq!(ALPN, b"homefellow/near/2");

    let key = deterministic_endpoint(0x11);
    let secret = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];
    let code = NearCode {
        key,
        secret,
        addrs: vec!["192.0.2.15:51820".parse::<SocketAddr>().unwrap()],
        relay: RelayChoice::Default,
    };

    let encoded = code.encode();
    assert_eq!(
        encoded,
        "hfnear2:eyJrIjoiMEVxeU1uUXJ0S3M2RTJpOVJoWGs1dEFpU3JjYUFXdXZoU0NqTXNsM2h6YyIsInMiOiJBQkVpTTBSVlpuZUltYXE3ek4zdV93IiwiYSI6WyIxOTIuMC4yLjE1OjUxODIwIl19"
    );
    assert_eq!(NearCode::parse(&encoded).unwrap(), code);

    // Whitespace insensitivity and tolerance of unknown future JSON fields inside the payload.
    let json_bytes = URL_SAFE_NO_PAD
        .decode(encoded.strip_prefix(CODE_PREFIX).unwrap())
        .unwrap();
    let mut obj: serde_json::Value = serde_json::from_slice(&json_bytes).unwrap();
    obj["v2_hint"] = serde_json::json!(["future"]);
    let future_encoded = format!(
        "  {CODE_PREFIX}{} \n",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&obj).unwrap())
    );
    assert_eq!(NearCode::parse(&future_encoded).unwrap(), code);
}

#[test]
fn pre_hello_hmac_knock_kat() {
    let secret = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];
    let dialer = deterministic_endpoint(0x22);
    let listener = deterministic_endpoint(0x33);

    let tag = knock_tag(&secret, &dialer, &listener);
    assert_eq!(
        hex::encode(tag),
        "9a48a992482a1df4f03ca44e1a6aa5733dbada480e863a8776e90b1a7722888e"
    );
    assert!(verify_knock(&secret, &dialer, &listener, &tag));

    // Bound to direction (dialer vs listener) and secret.
    assert!(!verify_knock(&secret, &listener, &dialer, &tag));
    let mut bad_tag = tag;
    bad_tag[0] ^= 0x01;
    assert!(!verify_knock(&secret, &dialer, &listener, &bad_tag));
}

#[test]
fn seven_frame_wire_encoding_kat() {
    let offer = Frame::Offer {
        total: 1024,
        sha256: [0xab; 32],
        label: "copy".into(),
    };
    let ready = Frame::Ready { have: 512 };
    let data = Frame::Data(vec![0xde, 0xad, 0xbe, 0xef]);
    let end = Frame::End;
    let done = Frame::Done;
    let refused = Frame::Refused("declined".into());
    let say = Frame::Say(r#"{"kind":"hello","v":1}"#.into());

    // Exact 5-byte header + payload checks for fixed/compact frames.
    assert_eq!(
        data.encode_wire().unwrap(),
        vec![3, 0, 0, 0, 4, 0xde, 0xad, 0xbe, 0xef]
    );
    assert_eq!(end.encode_wire().unwrap(), vec![4, 0, 0, 0, 0]);
    assert_eq!(done.encode_wire().unwrap(), vec![5, 0, 0, 0, 0]);
    assert_eq!(
        ready.encode_wire().unwrap(),
        [&[2, 0, 0, 0, 12][..], br#"{"have":512}"#].concat()
    );
    assert_eq!(
        refused.encode_wire().unwrap(),
        [&[6, 0, 0, 0, 18][..], br#"{"why":"declined"}"#].concat()
    );
    assert_eq!(
        say.encode_wire().unwrap(),
        [&[7, 0, 0, 0, 22][..], br#"{"kind":"hello","v":1}"#].concat()
    );

    // Every one of the 7 frame tags round-trips identically through encode_wire / decode_wire.
    for frame in [offer, ready, data, end, done, refused, say] {
        let wire = frame.encode_wire().unwrap();
        let decoded = Frame::decode_wire(&wire).unwrap();
        assert_eq!(decoded, frame);
    }

    // Unknown tag 8 and truncated frames must be refused.
    assert!(Frame::decode_wire(&[8, 0, 0, 0, 0]).is_err());
    assert!(Frame::decode_wire(&[3, 0, 0, 0, 4, 0xde]).is_err());
}
