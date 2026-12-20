/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use super::*;

fn json_of(payload: &Payload) -> Value {
    serde_json::from_slice(&payload.to_vec().unwrap()).unwrap()
}

#[test]
fn a_product_payload_with_loc_keys_badge_sound_thread_and_custom_pairs() {
    let payload = Payload::new()
        .alert_loc_keys("t.key", "b.key")
        .badge(3)
        .sound("default")
        .thread_id("answers")
        .custom("k", json!("answer"))
        .custom("t", json!("th-1"));
    let value = json_of(&payload);
    assert_eq!(value["k"], "answer");
    assert_eq!(value["t"], "th-1");
    assert_eq!(value["aps"]["badge"], 3);
    assert_eq!(value["aps"]["sound"], "default");
    assert_eq!(value["aps"]["alert"]["loc-key"], "b.key");
    assert_eq!(value["aps"]["alert"]["title-loc-key"], "t.key");
    assert_eq!(value["aps"]["thread-id"], "answers");
    assert!(value["aps"]["alert"].get("body").is_none());
}

#[test]
fn plain_text_alerts_and_background_pushes() {
    let text = json_of(&Payload::new().alert_text("Hi", "There"));
    assert_eq!(text["aps"]["alert"], json!({ "title": "Hi", "body": "There" }));
    let background = json_of(&Payload::new().content_available());
    assert_eq!(background, json!({ "aps": { "content-available": 1 } }));
    assert_eq!(json_of(&Payload::new()), json!({ "aps": {} }));
}

#[test]
fn the_aps_key_cannot_be_replaced_by_custom_data() {
    assert!(Payload::new().custom("aps", json!({})).to_vec().is_err());
    assert!(Payload::new().custom("", json!(1)).to_vec().is_err());
}
