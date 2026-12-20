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

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn built(message: &Message) -> Value {
    Value::Object(message.to_json().unwrap())
}

#[test]
fn a_call_is_data_with_high_priority_and_no_storage() {
    let message = Message::call(pairs(&[("type", "call"), ("caller", "Aiko")]));
    assert_eq!(
        built(&message),
        json!({
            "data": { "type": "call", "caller": "Aiko" },
            "android": { "priority": "HIGH", "ttl": "0s" }
        })
    );
}

#[test]
fn a_plain_data_message_has_no_android_block() {
    assert_eq!(
        built(&Message::data(pairs(&[("k", "v")]))),
        json!({ "data": { "k": "v" } })
    );
}

#[test]
fn a_notification_and_every_android_option_are_written() {
    let message = Message {
        notification: Some(Notification::new("Title", "Body")),
        priority: Some(Priority::Normal),
        ttl_secs: Some(MAX_TTL_SECS),
        collapse_key: Some("chat-1".into()),
        ..Message::data(pairs(&[("k", "v")]))
    };
    assert_eq!(
        built(&message),
        json!({
            "data": { "k": "v" },
            "notification": { "title": "Title", "body": "Body" },
            "android": { "priority": "NORMAL", "ttl": "2419200s", "collapse_key": "chat-1" }
        })
    );
    assert_eq!(Priority::High.as_str(), "HIGH");
}

#[test]
fn a_message_needs_data_or_a_notification() {
    assert!(Message::default().to_json().is_err());
    assert!(Message::notification("", "").to_json().is_err());
    assert!(Message::notification("t", "").to_json().is_ok());
    assert!(Message::notification("", "b").to_json().is_ok());
}

#[test]
fn reserved_and_empty_data_keys_are_refused() {
    for key in [
        "",
        "from",
        "message_type",
        "google.a",
        "google.",
        "gcm.notification.title",
        "gcm",
        "gcm.other",
    ] {
        let message = Message::data(pairs(&[(key, "v")]));
        assert!(
            matches!(message.to_json(), Err(Error::InvalidInput(_))),
            "{key:?}"
        );
    }
    for key in ["fromage", "message", "googleapis", "gcmx", "type"] {
        assert!(Message::data(pairs(&[(key, "v")])).to_json().is_ok(), "{key:?}");
    }
}

#[test]
fn ttl_is_limited_to_four_weeks_and_the_collapse_key_may_not_be_empty() {
    let over = Message {
        ttl_secs: Some(MAX_TTL_SECS + 1),
        ..Message::data(pairs(&[("k", "v")]))
    };
    assert!(matches!(over.to_json(), Err(Error::InvalidInput(_))));
    let empty_key = Message {
        collapse_key: Some(String::new()),
        ..Message::data(pairs(&[("k", "v")]))
    };
    assert!(matches!(empty_key.to_json(), Err(Error::InvalidInput(_))));
}

#[test]
fn data_and_notification_are_limited_to_4096_bytes() {
    let at_limit = Message::data(pairs(&[("k", &"a".repeat(MAX_PAYLOAD_LEN - 1))]));
    assert!(at_limit.to_json().is_ok());
    let over = Message::data(pairs(&[("k", &"a".repeat(MAX_PAYLOAD_LEN))]));
    assert_eq!(
        over.to_json(),
        Err(Error::PayloadTooLarge {
            max: MAX_PAYLOAD_LEN,
            actual: MAX_PAYLOAD_LEN + 1
        })
    );
    let notification = Message::notification(&"t".repeat(MAX_PAYLOAD_LEN), "b");
    assert!(matches!(
        notification.to_json(),
        Err(Error::PayloadTooLarge { .. })
    ));
}

#[test]
fn text_is_escaped_in_the_json() {
    let message = Message::data(pairs(&[("k", "line\n\"quote\" \u{3042}")]));
    assert_eq!(built(&message)["data"]["k"], "line\n\"quote\" \u{3042}");
}

#[test]
fn a_channel_id_goes_into_android_notification() {
    let message = Message::notification("Title", "Body").channel_id("calls");
    assert_eq!(message.channel_id.as_deref(), Some("calls"));
    assert_eq!(
        built(&message),
        json!({
            "notification": { "title": "Title", "body": "Body" },
            "android": { "notification": { "channel_id": "calls" } }
        })
    );
    let with_others = Message {
        priority: Some(Priority::High),
        ..Message::data(pairs(&[("k", "v")]))
    };
    let both = Message {
        notification: Some(Notification::new("T", "B")),
        ..with_others
    }
    .channel_id("chat");
    assert_eq!(
        built(&both)["android"],
        json!({ "priority": "HIGH", "notification": { "channel_id": "chat" } })
    );
    assert!(built(&Message::notification("T", "B"))["android"].is_null());
}

#[test]
fn a_channel_id_needs_a_notification_and_may_not_be_empty() {
    let data_only = Message::data(pairs(&[("k", "v")])).channel_id("calls");
    assert!(matches!(data_only.to_json(), Err(Error::InvalidInput(_))));
    let empty = Message::notification("T", "B").channel_id("");
    assert!(matches!(empty.to_json(), Err(Error::InvalidInput(_))));
}

#[test]
fn an_empty_title_or_body_is_left_out() {
    let only_body = Message::notification("", "text").to_json().ok();
    assert_eq!(
        only_body.and_then(|json| json.get("notification").cloned()),
        Some(serde_json::json!({ "body": "text" }))
    );
    let only_title = Message::notification("title", "").to_json().ok();
    assert_eq!(
        only_title.and_then(|json| json.get("notification").cloned()),
        Some(serde_json::json!({ "title": "title" }))
    );
}
