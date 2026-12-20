/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use serde_json::{Value, json};

use super::*;
use crate::fcm::testing::NOW;
use crate::fcm::{Message, ProjectId, RegistrationToken, parse_token_response};
use crate::request::Response;

const REGISTRATION: &str = "fA1b2C3d4E5:APA91bH-x_Y.z";

fn project() -> ProjectId {
    ProjectId::new("demo-project-1").unwrap()
}

fn registration(text: &str) -> RegistrationToken {
    RegistrationToken::new(text).unwrap()
}

fn access_token() -> AccessToken {
    let answer = Response::new(
        200,
        vec![],
        br#"{"access_token":"ya29.token","expires_in":3600,"token_type":"Bearer"}"#.to_vec(),
    );
    parse_token_response(&answer, NOW).unwrap()
}

fn message() -> Message {
    Message::call([("type".to_string(), "call".to_string())])
}

#[test]
fn the_request_carries_the_url_the_bearer_token_and_the_message() {
    let request = build_request(
        &project(),
        &access_token(),
        &registration(REGISTRATION),
        &message(),
    )
    .unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url,
        "https://fcm.googleapis.com/v1/projects/demo-project-1/messages:send"
    );
    assert_eq!(request.header("authorization"), Some("Bearer ya29.token"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(
        body,
        json!({
            "message": {
                "token": REGISTRATION,
                "data": { "type": "call" },
                "android": { "priority": "HIGH", "ttl": "0s" }
            }
        })
    );
}

#[test]
fn a_registration_token_with_quotes_is_usable() {
    assert!(build_request(&project(), &access_token(), &registration("a\"b\\c"), &message()).is_ok());
}

#[test]
fn a_registration_token_with_quotes_stays_inside_the_json_string() {
    let request = build_request(&project(), &access_token(), &registration("a\"b\\c"), &message()).unwrap();
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["message"]["token"], "a\"b\\c");
}

#[test]
fn a_bad_message_is_not_turned_into_a_request() {
    assert!(
        build_request(
            &project(),
            &access_token(),
            &registration(REGISTRATION),
            &Message::default()
        )
        .is_err()
    );
}

#[test]
fn debug_hides_the_path_the_token_and_the_body() {
    let request = build_request(
        &project(),
        &access_token(),
        &registration(REGISTRATION),
        &message(),
    )
    .unwrap();
    let shown = format!("{request:?}");
    assert!(!shown.contains("demo-project-1"));
    assert!(!shown.contains("ya29"));
    assert!(!shown.contains(REGISTRATION));
}
