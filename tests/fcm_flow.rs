/*
 * chrono-push
 * fcm_flow.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The public FCM API end to end: a key file, a token request, a token answer, a message, an answer.

#![cfg(feature = "fcm")]

use aws_lc_rs::encoding::AsDer as _;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::RsaKeyPair;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono_push::fcm::{self, Message, RegistrationToken, ServiceAccountKey, TokenCache};
use chrono_push::{Error, ExpiredReason, Outcome, Response, UnixTime};

const NOW: UnixTime = UnixTime::new(1_800_000_000);

fn key_file() -> String {
    let pair = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
    let der = pair.as_der().unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    );
    serde_json::json!({
        "type": "service_account",
        "project_id": "demo-project-1",
        "private_key": pem,
        "client_email": "push@demo-project-1.iam.gserviceaccount.com",
        "token_uri": "https://oauth2.googleapis.com/token",
    })
    .to_string()
}

#[test]
fn a_key_file_a_token_and_a_call_make_a_request_and_an_answer_is_classified() {
    let key = ServiceAccountKey::from_json(&key_file()).unwrap();
    let mut cache = TokenCache::new();
    assert!(cache.fresh(NOW).is_none());

    let token_request = fcm::build_token_request(&key, NOW).unwrap();
    assert_eq!(token_request.url, fcm::TOKEN_URI);
    let answer = Response::new(
        200,
        vec![],
        br#"{"access_token":"ya29.flow","expires_in":3599,"token_type":"Bearer"}"#.to_vec(),
    );
    let token = cache.store(fcm::parse_token_response(&answer, NOW).unwrap());

    let message = Message::call([("type".to_string(), "call".to_string())]);
    let request = fcm::build_request(
        key.project_id(),
        token,
        &RegistrationToken::new("registration-token").unwrap(),
        &message,
    )
    .unwrap();
    assert_eq!(
        request.url,
        "https://fcm.googleapis.com/v1/projects/demo-project-1/messages:send"
    );
    assert_eq!(request.header("authorization"), Some("Bearer ya29.flow"));
    assert!(cache.fresh(NOW + 3_000).is_some());
    assert!(cache.fresh(NOW + 3_400).is_none());

    let sent = Response::new(
        200,
        vec![],
        br#"{"name":"projects/demo-project-1/messages/1"}"#.to_vec(),
    );
    assert_eq!(fcm::classify(&sent), Outcome::Delivered);
    let gone = Response::new(
        404,
        vec![],
        br#"{"error":{"code":404,"status":"NOT_FOUND","details":[{"@type":"type.googleapis.com/google.firebase.fcm.v1.FcmError","errorCode":"UNREGISTERED"}]}}"#.to_vec(),
    );
    assert_eq!(
        fcm::classify(&gone),
        Outcome::Expired(ExpiredReason::Unregistered)
    );
}

#[test]
fn a_key_that_points_at_another_host_is_refused() {
    let mut value: serde_json::Value = serde_json::from_str(&key_file()).unwrap();
    value["token_uri"] = "https://evil.example/token".into();
    assert!(matches!(
        ServiceAccountKey::from_json(&value.to_string()),
        Err(Error::InvalidKey(_))
    ));
}
