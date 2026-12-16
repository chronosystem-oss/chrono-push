/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED, EcdsaKeyPair, KeyPair as _, UnparsedPublicKey,
};
use serde_json::Value;

use super::*;
use crate::jwt::decode_base64_url;

const NOW: i64 = 1_800_000_000;

struct Fixture {
    pem: String,
    public: Vec<u8>,
}

fn fixture() -> Fixture {
    let document =
        EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
            .unwrap();
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, document.as_ref()).unwrap();
    let encoded = STANDARD.encode(document.as_ref());
    let wrapped: Vec<&str> = encoded
        .as_bytes()
        .chunks(64)
        .map(|chunk| std::str::from_utf8(chunk).unwrap())
        .collect();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        wrapped.join("\n")
    );
    Fixture {
        pem,
        public: pair.public_key().as_ref().to_vec(),
    }
}

fn provider(fixture: &Fixture) -> ProviderToken {
    ProviderToken::new(
        ApnsKey::from_pem(&fixture.pem).unwrap(),
        "ABC123DEFG",
        "TEAM123456",
    )
    .unwrap()
}

fn parts(token: &str) -> (Value, Value, String, Vec<u8>) {
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts.len(), 3);
    let json =
        |part: &str| serde_json::from_slice::<Value>(&decode_base64_url(part).unwrap()).unwrap();
    (
        json(parts[0]),
        json(parts[1]),
        format!("{}.{}", parts[0], parts[1]),
        decode_base64_url(parts[2]).unwrap(),
    )
}

#[test]
fn a_p8_file_is_read_with_or_without_a_trailing_newline_and_crlf() {
    let fixture = fixture();
    assert!(ApnsKey::from_pem(&fixture.pem).is_ok());
    assert!(ApnsKey::from_pem(fixture.pem.trim_end()).is_ok());
    assert!(ApnsKey::from_pem(&fixture.pem.replace('\n', "\r\n")).is_ok());
}

#[test]
fn text_that_is_not_a_p8_key_is_refused() {
    let fixture = fixture();
    let without_end = fixture.pem.replace("-----END PRIVATE KEY-----", "");
    for text in [
        "",
        "not a key",
        "-----BEGIN PRIVATE KEY-----\n!!!!\n-----END PRIVATE KEY-----",
        "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----",
        without_end.as_str(),
    ] {
        assert!(
            matches!(ApnsKey::from_pem(text), Err(Error::InvalidKey(_))),
            "{text:?}"
        );
    }
    assert!(ApnsKey::from_pkcs8_der(b"junk").is_err());
}

#[test]
fn the_token_has_the_es256_header_with_the_key_id_and_the_team_claims() {
    let fixture = fixture();
    let mut token = provider(&fixture);
    let jwt = token.get(NOW).unwrap().to_string();
    let (header, claims, signing_input, signature) = parts(&jwt);
    assert_eq!(
        header,
        serde_json::json!({ "alg": "ES256", "kid": "ABC123DEFG" })
    );
    assert_eq!(
        claims,
        serde_json::json!({ "iss": "TEAM123456", "iat": NOW })
    );
    assert_eq!(signature.len(), 64);
    let verifier = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &fixture.public);
    assert!(
        verifier
            .verify(signing_input.as_bytes(), &signature)
            .is_ok()
    );
    assert!(verifier.verify(b"other", &signature).is_err());
}

#[test]
fn the_same_token_is_returned_for_20_minutes() {
    let mut token = provider(&fixture());
    let first = token.get(NOW).unwrap().to_string();
    for later in [NOW + 1, NOW + 600, NOW + REFRESH_AFTER_SECS] {
        assert_eq!(token.get(later).unwrap(), first, "{later}");
    }
    assert_eq!(token.issued_at(), Some(NOW));
}

#[test]
fn a_new_token_is_made_after_20_minutes_and_never_older_than_an_hour() {
    let mut token = provider(&fixture());
    let first = token.get(NOW).unwrap().to_string();
    let second = token.get(NOW + REFRESH_AFTER_SECS + 1).unwrap().to_string();
    assert_ne!(first, second);
    assert_eq!(token.issued_at(), Some(NOW + REFRESH_AFTER_SECS + 1));
    let (_, claims, _, _) = parts(&second);
    assert_eq!(claims["iat"], NOW + REFRESH_AFTER_SECS + 1);
    let much_later = token.get(NOW + 5 * MAX_TOKEN_AGE_SECS).unwrap().to_string();
    let (_, claims, _, _) = parts(&much_later);
    assert_eq!(claims["iat"], NOW + 5 * MAX_TOKEN_AGE_SECS);
    const { assert!(REFRESH_AFTER_SECS < MAX_TOKEN_AGE_SECS) };
}

#[test]
fn a_clock_that_went_backwards_makes_a_new_token() {
    let mut token = provider(&fixture());
    token.get(NOW).unwrap();
    token.get(NOW - 10).unwrap();
    assert_eq!(token.issued_at(), Some(NOW - 10));
}

#[test]
fn invalidate_forces_a_new_token() {
    let mut token = provider(&fixture());
    token.get(NOW).unwrap();
    token.invalidate();
    assert_eq!(token.issued_at(), None);
    token.get(NOW + 5).unwrap();
    assert_eq!(token.issued_at(), Some(NOW + 5));
}

#[test]
fn key_and_team_ids_must_be_letters_and_digits() {
    let fixture = fixture();
    for id in ["", "AB CD", "AB\"CD", "ab-cd", "caf\u{e9}"] {
        let key = ApnsKey::from_pem(&fixture.pem).unwrap();
        assert!(ProviderToken::new(key, id, "TEAM123456").is_err(), "{id:?}");
        let key = ApnsKey::from_pem(&fixture.pem).unwrap();
        assert!(ProviderToken::new(key, "ABC123DEFG", id).is_err(), "{id:?}");
    }
}

#[test]
fn debug_shows_neither_the_key_nor_the_token() {
    let fixture = fixture();
    let mut token = provider(&fixture);
    let jwt = token.get(NOW).unwrap().to_string();
    let shown = format!("{token:?} {:?}", ApnsKey::from_pem(&fixture.pem).unwrap());
    assert!(!shown.contains(&jwt));
    assert!(shown.contains("[REDACTED]"));
}
