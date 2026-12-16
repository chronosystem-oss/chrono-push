/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use serde_json::Value;

use super::*;
use crate::jwt::decode_base64_url;

const AUDIENCE: &str = "https://fcm.googleapis.com";
const SUBJECT: &str = "mailto:ops@example.com";
const NOW: i64 = 1_800_000_000;

struct Parsed {
    header: Value,
    claims: Value,
    signing_input: String,
    signature: Vec<u8>,
    public_key: String,
}

fn parse(header_value: &str) -> Parsed {
    let rest = header_value
        .strip_prefix("vapid t=")
        .expect("the scheme is vapid");
    let (token, public_key) = rest
        .split_once(", k=")
        .expect("t and k are separated by a comma and a space");
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts.len(), 3);
    Parsed {
        header: serde_json::from_slice(&decode_base64_url(parts[0]).unwrap()).unwrap(),
        claims: serde_json::from_slice(&decode_base64_url(parts[1]).unwrap()).unwrap(),
        signing_input: format!("{}.{}", parts[0], parts[1]),
        signature: decode_base64_url(parts[2]).unwrap(),
        public_key: public_key.to_string(),
    }
}

#[test]
fn the_header_names_the_scheme_the_token_and_the_public_key() {
    let key = VapidKey::generate().unwrap();
    let header = vapid_header(&key, AUDIENCE, SUBJECT, NOW).unwrap();
    assert!(header.starts_with("vapid t="));
    let parsed = parse(&header);
    assert_eq!(parsed.public_key, key.public_key_base64url());
}

#[test]
fn the_jwt_has_the_es256_header_and_the_three_claims() {
    let key = VapidKey::generate().unwrap();
    let parsed = parse(&vapid_header(&key, AUDIENCE, SUBJECT, NOW).unwrap());
    assert_eq!(
        parsed.header,
        serde_json::json!({ "typ": "JWT", "alg": "ES256" })
    );
    assert_eq!(
        parsed.claims,
        serde_json::json!({ "aud": AUDIENCE, "exp": NOW + 43_200, "sub": SUBJECT })
    );
}

#[test]
fn the_expiry_is_within_12_hours() {
    let key = VapidKey::generate().unwrap();
    let parsed = parse(&vapid_header(&key, AUDIENCE, SUBJECT, NOW).unwrap());
    let exp = parsed.claims["exp"].as_i64().unwrap();
    assert!(exp > NOW && exp - NOW <= MAX_VAPID_LIFETIME_SECS);
    const { assert!(MAX_VAPID_LIFETIME_SECS <= 12 * 3600) };
}

#[test]
fn the_signature_is_64_bytes_and_verifies_with_the_public_key_only() {
    let key = VapidKey::generate().unwrap();
    let parsed = parse(&vapid_header(&key, AUDIENCE, SUBJECT, NOW).unwrap());
    assert_eq!(parsed.signature.len(), 64);
    let public = decode_base64_url(&parsed.public_key).unwrap();
    assert_eq!(public.len(), 65);
    let verifier = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &public);
    assert!(
        verifier
            .verify(parsed.signing_input.as_bytes(), &parsed.signature)
            .is_ok()
    );
    assert!(
        verifier
            .verify(b"another message", &parsed.signature)
            .is_err()
    );
    let other = VapidKey::generate().unwrap();
    let other_verifier = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, other.public_key());
    assert!(
        other_verifier
            .verify(parsed.signing_input.as_bytes(), &parsed.signature)
            .is_err()
    );
}

#[test]
fn an_audience_with_a_path_or_another_scheme_is_refused() {
    let key = VapidKey::generate().unwrap();
    for audience in [
        "http://fcm.googleapis.com",
        "https://",
        "https://fcm.googleapis.com/fcm/send",
        "fcm.googleapis.com",
        "https://a@b",
        "",
    ] {
        assert!(
            vapid_header(&key, audience, SUBJECT, NOW).is_err(),
            "{audience}"
        );
    }
}

#[test]
fn a_subject_must_be_a_mailto_or_https_uri() {
    let key = VapidKey::generate().unwrap();
    for subject in [
        "ops@example.com",
        "mailto:",
        "http://example.com",
        "https://",
        "mailto:a b@example.com",
        "",
    ] {
        assert!(
            vapid_header(&key, AUDIENCE, subject, NOW).is_err(),
            "{subject}"
        );
    }
    assert!(vapid_header(&key, AUDIENCE, "https://example.com/contact", NOW).is_ok());
}

#[test]
fn a_time_that_overflows_is_refused() {
    let key = VapidKey::generate().unwrap();
    assert!(vapid_header(&key, AUDIENCE, SUBJECT, i64::MAX).is_err());
}
