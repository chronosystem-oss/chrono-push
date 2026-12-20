/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};
use serde_json::Value;

use super::*;
use crate::fcm::testing::{EMAIL, NOW, key, public_key};
use crate::jwt::decode_base64_url;

fn form_value<'a>(body: &'a str, name: &str) -> &'a str {
    body.split('&')
        .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
        .unwrap()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, vec![], body.as_bytes().to_vec())
}

fn token(expires_at: UnixTime) -> AccessToken {
    AccessToken {
        token: Zeroizing::new("ya29.abc".to_string()),
        expires_at,
        margin_secs: REFRESH_MARGIN_SECS,
    }
}

#[test]
fn the_token_request_is_a_form_post_to_google() {
    let request = build_token_request(&key(), NOW).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url, "https://oauth2.googleapis.com/token");
    assert_eq!(
        request.header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
    let body = String::from_utf8(request.body).unwrap();
    assert_eq!(
        form_value(&body, "grant_type"),
        "urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer"
    );
    assert_ne!(form_value(&body, "assertion"), "");
    assert_eq!(body.matches('&').count(), 1);
}

#[test]
fn the_assertion_has_the_rs256_header_the_claims_and_a_valid_signature() {
    let request = build_token_request(&key(), NOW).unwrap();
    let body = String::from_utf8(request.body).unwrap();
    let assertion = form_value(&body, "assertion");
    let parts: Vec<&str> = assertion.split('.').collect();
    assert_eq!(parts.len(), 3);
    let json = |part: &str| serde_json::from_slice::<Value>(&decode_base64_url(part).unwrap()).unwrap();
    assert_eq!(
        json(parts[0]),
        serde_json::json!({ "alg": "RS256", "typ": "JWT" })
    );
    let claims = json(parts[1]);
    assert_eq!(claims["iss"], EMAIL);
    assert_eq!(
        claims["scope"],
        "https://www.googleapis.com/auth/firebase.messaging"
    );
    assert_eq!(claims["aud"], "https://oauth2.googleapis.com/token");
    assert_eq!(claims["iat"], NOW.as_secs());
    assert_eq!(claims["exp"], (NOW + 3_600).as_secs());
    let signature = decode_base64_url(parts[2]).unwrap();
    assert_eq!(signature.len(), 256);
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public_key())
        .verify(signing_input.as_bytes(), &signature)
        .unwrap();
    let tampered = format!("{}.{}", parts[0], "e30");
    assert!(
        UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public_key())
            .verify(tampered.as_bytes(), &signature)
            .is_err()
    );
}

#[test]
fn the_assertion_never_outlives_one_hour() {
    for now in [UnixTime::new(0), NOW, UnixTime::new(i64::MAX - 10)] {
        let request = build_token_request(&key(), now).unwrap();
        let body = String::from_utf8(request.body).unwrap();
        let assertion = form_value(&body, "assertion");
        let claims: Value =
            serde_json::from_slice(&decode_base64_url(assertion.split('.').nth(1).unwrap()).unwrap())
                .unwrap();
        let (iat, exp) = (claims["iat"].as_i64().unwrap(), claims["exp"].as_i64().unwrap());
        assert!(exp - iat <= 3_600, "{now}");
    }
}

#[test]
fn debug_of_the_request_hides_the_assertion() {
    let request = build_token_request(&key(), NOW).unwrap();
    let body = String::from_utf8(request.body.clone()).unwrap();
    let shown = format!("{request:?}");
    assert!(!shown.contains(form_value(&body, "assertion")));
}

#[test]
fn a_token_response_is_read() {
    let parsed = parse_token_response(
        &answer(
            200,
            r#"{"access_token":"ya29.abc-DEF_1","expires_in":3599,"token_type":"Bearer"}"#,
        ),
        NOW,
    )
    .unwrap();
    assert_eq!(parsed.as_str(), "ya29.abc-DEF_1");
    assert_eq!(parsed.expires_at(), NOW + 3_599);
    let lower = parse_token_response(
        &answer(
            200,
            r#"{"access_token":"t","expires_in":10,"token_type":"bearer"}"#,
        ),
        NOW,
    );
    assert!(lower.is_ok());
    let no_type = parse_token_response(&answer(200, r#"{"access_token":"t","expires_in":10}"#), NOW);
    assert!(no_type.is_ok());
}

#[test]
fn a_bad_token_response_is_refused() {
    let bodies = [
        (
            400,
            r#"{"error":"invalid_grant","error_description":"Invalid JWT Signature."}"#,
        ),
        (503, ""),
        (200, "not json"),
        (200, "{}"),
        (200, r#"{"access_token":5,"expires_in":3600}"#),
        (200, r#"{"access_token":"","expires_in":3600}"#),
        (200, r#"{"access_token":"a b","expires_in":3600}"#),
        (200, r#"{"access_token":"a\r\nX: y","expires_in":3600}"#),
        (200, r#"{"access_token":"t"}"#),
        (200, r#"{"access_token":"t","expires_in":0}"#),
        (200, r#"{"access_token":"t","expires_in":-5}"#),
        (200, r#"{"access_token":"t","expires_in":"3600"}"#),
        (
            200,
            r#"{"access_token":"t","expires_in":3600,"token_type":"MAC"}"#,
        ),
    ];
    for (status, body) in bodies {
        assert!(
            matches!(
                parse_token_response(&answer(status, body), NOW),
                Err(Error::InvalidResponse(_))
            ),
            "{status} {body}"
        );
    }
    let huge = format!(
        r#"{{"access_token":"t","expires_in":3600,"pad":"{}"}}"#,
        "a".repeat(crate::outcome::MAX_BODY_BYTES)
    );
    assert!(parse_token_response(&answer(200, &huge), NOW).is_err());
}

#[test]
fn a_huge_expires_in_does_not_overflow() {
    let parsed = parse_token_response(
        &answer(200, r#"{"access_token":"t","expires_in":9223372036854775807}"#),
        NOW,
    )
    .unwrap();
    assert_eq!(parsed.expires_at(), UnixTime::new(i64::MAX));
}

#[test]
fn a_token_is_fresh_until_five_minutes_before_its_end() {
    let token = token(NOW + 3_600);
    assert!(token.is_fresh(NOW));
    assert!(token.is_fresh(NOW + 3_600 - REFRESH_MARGIN_SECS - 1));
    assert!(!token.is_fresh(NOW + 3_600 - REFRESH_MARGIN_SECS));
    assert!(!token.is_fresh(NOW + 3_600));
    assert!(!token.is_fresh(NOW + 7_200));
}

#[test]
fn a_short_token_is_refreshed_at_half_of_its_life() {
    let short = parse_token_response(&answer(200, r#"{"access_token":"t","expires_in":100}"#), NOW).unwrap();
    assert!(short.is_fresh(NOW));
    assert!(short.is_fresh(NOW + 49));
    assert!(!short.is_fresh(NOW + 50));
    let long = parse_token_response(&answer(200, r#"{"access_token":"t","expires_in":3600}"#), NOW).unwrap();
    assert!(long.is_fresh(NOW + 3_600 - REFRESH_MARGIN_SECS - 1));
    assert!(!long.is_fresh(NOW + 3_600 - REFRESH_MARGIN_SECS));
}

#[test]
fn the_cache_hands_out_a_fresh_token_and_forgets_on_invalidate() {
    let mut cache = TokenCache::new();
    assert!(cache.fresh(NOW).is_none());
    assert_eq!(cache.store(token(NOW + 3_600)).as_str(), "ya29.abc");
    assert!(cache.fresh(NOW + 60).is_some());
    assert!(cache.fresh(NOW + 3_600).is_none());
    assert!(cache.fresh(NOW + 60).is_some());
    cache.invalidate();
    assert!(cache.fresh(NOW + 60).is_none());
}

#[test]
fn debug_hides_the_access_token() {
    let shown = format!("{:?}", token(NOW));
    assert!(shown.contains("[REDACTED]"));
    assert!(!shown.contains("ya29"));
    let mut cache = TokenCache::new();
    cache.store(token(NOW));
    assert!(!format!("{cache:?}").contains("ya29"));
}

#[test]
fn form_encoding_keeps_only_unreserved_characters() {
    assert_eq!(form_encode("aZ09-._~"), "aZ09-._~");
    assert_eq!(form_encode("a b&c=d+e/f:g"), "a%20b%26c%3Dd%2Be%2Ff%3Ag");
    assert_eq!(form_encode("\u{e9}"), "%C3%A9");
}
