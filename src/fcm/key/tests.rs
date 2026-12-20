/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use serde_json::Value;

use super::*;
use crate::fcm::testing::{EMAIL, PROJECT, key, key_json, private_key_pem};

fn refused(value: &Value) -> bool {
    matches!(
        ServiceAccountKey::from_json(&value.to_string()),
        Err(Error::InvalidKey(_))
    )
}

#[test]
fn a_key_file_from_google_is_read() {
    let key = key();
    assert_eq!(key.client_email(), EMAIL);
    assert_eq!(key.project_id().as_str(), PROJECT);
}

#[test]
fn token_uri_may_be_left_out_but_never_point_elsewhere() {
    let mut value = key_json();
    value.as_object_mut().unwrap().remove("token_uri");
    assert!(ServiceAccountKey::from_json(&value.to_string()).is_ok());
    for uri in [
        "https://evil.example/token",
        "http://oauth2.googleapis.com/token",
        "https://oauth2.googleapis.com/token/",
        "https://oauth2.googleapis.com.evil.example/token",
        "",
    ] {
        let mut value = key_json();
        value["token_uri"] = uri.into();
        assert!(refused(&value), "{uri:?}");
    }
    let mut value = key_json();
    value["token_uri"] = 5.into();
    assert!(refused(&value));
}

#[test]
fn a_file_that_is_not_a_service_account_key_is_refused() {
    for text in ["", "not json", "[]", "\"text\"", "{}"] {
        assert!(
            matches!(ServiceAccountKey::from_json(text), Err(Error::InvalidKey(_))),
            "{text:?}"
        );
    }
    let mut value = key_json();
    value["type"] = "authorized_user".into();
    assert!(refused(&value));
}

#[test]
fn missing_or_unusable_fields_are_refused() {
    for field in ["client_email", "project_id", "private_key"] {
        let mut value = key_json();
        value.as_object_mut().unwrap().remove(field);
        assert!(refused(&value), "missing {field}");
        let mut value = key_json();
        value[field] = 7.into();
        assert!(refused(&value), "number in {field}");
    }
    for email in ["", "no-at-sign", "a b@example.com", "x@y\n.com"] {
        let mut value = key_json();
        value["client_email"] = email.into();
        assert!(refused(&value), "{email:?}");
    }
    for project in ["", "a/b", "a?b", "a b", "../x", "x\n", "demo.project"] {
        let mut value = key_json();
        value["project_id"] = project.into();
        assert!(refused(&value), "{project:?}");
    }
}

#[test]
fn a_private_key_that_is_not_an_rsa_pkcs8_pem_is_refused() {
    let ec = "-----BEGIN PRIVATE KEY-----\nMIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg\n-----END PRIVATE KEY-----\n";
    let truncated = private_key_pem().replace("-----END PRIVATE KEY-----", "");
    for text in [
        "",
        "garbage",
        ec,
        &truncated,
        "-----BEGIN PRIVATE KEY-----\n!!!\n-----END PRIVATE KEY-----",
    ] {
        let mut value = key_json();
        value["private_key"] = text.into();
        assert!(refused(&value), "{text:?}");
    }
}

#[test]
fn debug_shows_the_account_and_never_the_key() {
    let shown = format!("{:?}", key());
    assert!(shown.contains(EMAIL));
    assert!(shown.contains("[REDACTED]"));
    let body = private_key_pem().lines().nth(1).unwrap();
    assert!(!shown.contains(body));
}
