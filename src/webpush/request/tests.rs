/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

use super::*;
use crate::webpush::MAX_PLAINTEXT_LEN;

const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH_SECRET: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const SUBJECT: &str = "mailto:ops@example.com";

fn subscription() -> Subscription {
    Subscription::new(
        "https://updates.push.services.mozilla.com/wpush/v2/abc",
        UA_PUBLIC,
        AUTH_SECRET,
    )
    .unwrap()
}

fn build(options: &Options) -> Result<Request, Error> {
    build_request(
        &subscription(),
        &VapidKey::generate().unwrap(),
        SUBJECT,
        b"hello",
        options,
        1_800_000_000,
    )
}

#[test]
fn the_request_has_the_endpoint_the_headers_and_an_encrypted_body() {
    let request = build(&Options::default()).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url,
        "https://updates.push.services.mozilla.com/wpush/v2/abc"
    );
    assert!(
        request
            .header("authorization")
            .unwrap()
            .starts_with("vapid t=")
    );
    assert_eq!(request.header("TTL"), Some("86400"));
    assert_eq!(request.header("Urgency"), Some("normal"));
    assert_eq!(request.header("Content-Encoding"), Some("aes128gcm"));
    assert_eq!(
        request.header("Content-Type"),
        Some("application/octet-stream")
    );
    assert_eq!(request.header("Topic"), None);
    assert_eq!(request.body.len(), crate::webpush::HEADER_LEN + 5 + 1 + 16);
    assert!(!request.body.windows(5).any(|window| window == b"hello"));
}

#[test]
fn ttl_urgency_and_topic_are_sent_as_given() {
    let options = Options {
        ttl_secs: 0,
        urgency: Urgency::High,
        topic: Some("job-42_a".into()),
        padding: 0,
    };
    let request = build(&options).unwrap();
    assert_eq!(request.header("TTL"), Some("0"));
    assert_eq!(request.header("Urgency"), Some("high"));
    assert_eq!(request.header("Topic"), Some("job-42_a"));
    let urgencies = [
        (Urgency::VeryLow, "very-low"),
        (Urgency::Low, "low"),
        (Urgency::Normal, "normal"),
        (Urgency::High, "high"),
    ];
    for (urgency, text) in urgencies {
        assert_eq!(urgency.as_str(), text);
    }
}

#[test]
fn a_bad_topic_is_refused() {
    let too_long = "a".repeat(33);
    for topic in [
        "",
        "a b",
        "a\r\nX: y",
        "ab+cd",
        too_long.as_str(),
        "caf\u{e9}",
    ] {
        let options = Options {
            topic: Some(topic.to_string()),
            ..Options::default()
        };
        assert!(
            matches!(build(&options), Err(Error::InvalidInput(_))),
            "{topic:?}"
        );
    }
    let longest = Options {
        topic: Some("a".repeat(32)),
        ..Options::default()
    };
    assert!(build(&longest).is_ok());
}

#[test]
fn padding_and_an_oversized_message_are_checked() {
    let padded = build(&Options {
        padding: 50,
        ..Options::default()
    })
    .unwrap();
    assert_eq!(
        padded.body.len(),
        crate::webpush::HEADER_LEN + 5 + 1 + 50 + 16
    );
    let key = VapidKey::generate().unwrap();
    let huge = vec![b'a'; MAX_PLAINTEXT_LEN + 1];
    let result = build_request(
        &subscription(),
        &key,
        SUBJECT,
        &huge,
        &Options::default(),
        1_800_000_000,
    );
    assert!(matches!(result, Err(Error::PayloadTooLarge { .. })));
}

#[test]
fn the_audience_of_the_vapid_token_is_the_origin_of_the_endpoint() {
    use crate::jwt::decode_base64_url;
    let request = build(&Options::default()).unwrap();
    let authorization = request.header("Authorization").unwrap();
    let token = authorization
        .strip_prefix("vapid t=")
        .unwrap()
        .split(',')
        .next()
        .unwrap();
    let claims: serde_json::Value =
        serde_json::from_slice(&decode_base64_url(token.split('.').nth(1).unwrap()).unwrap())
            .unwrap();
    assert_eq!(claims["aud"], "https://updates.push.services.mozilla.com");
}

#[test]
fn a_bad_subject_is_refused_before_anything_is_built() {
    let key = VapidKey::generate().unwrap();
    let result = build_request(
        &subscription(),
        &key,
        "ops@example.com",
        b"x",
        &Options::default(),
        1_800_000_000,
    );
    assert!(matches!(result, Err(Error::InvalidInput(_))));
}
