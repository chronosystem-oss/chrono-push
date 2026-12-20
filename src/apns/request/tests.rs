/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use super::*;
use crate::apns::Payload;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const JWT: &str = "aaa.bbb.ccc";

fn token() -> DeviceToken {
    DeviceToken::new(TOKEN).unwrap()
}

fn topic_of(text: &str) -> Topic {
    Topic::new(text).unwrap()
}

fn notification() -> Notification {
    let payload = Payload::new()
        .alert_loc_keys("t.key", "b.key")
        .badge(3)
        .to_vec()
        .unwrap();
    Notification {
        collapse_id: Some("a.1".into()),
        expiration: Expiration::At(UnixTime::new(86_405)),
        ..Notification::new(topic_of("app.ios"), payload)
    }
}

#[test]
fn the_request_carries_the_path_and_every_apns_header() {
    let request = build_request(&token(), Environment::Production, JWT, &notification()).unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url,
        format!("https://api.push.apple.com/3/device/{TOKEN}")
    );
    assert_eq!(request.header("authorization"), Some("bearer aaa.bbb.ccc"));
    assert_eq!(request.header("apns-topic"), Some("app.ios"));
    assert_eq!(request.header("apns-push-type"), Some("alert"));
    assert_eq!(request.header("apns-priority"), Some("10"));
    assert_eq!(request.header("apns-collapse-id"), Some("a.1"));
    assert_eq!(request.header("apns-expiration"), Some("86405"));
    assert_eq!(request.header("content-type"), Some("application/json"));
    assert_eq!(request.body, notification().payload);
}

#[test]
fn the_sandbox_has_its_own_host() {
    let request = build_request(&token(), Environment::Sandbox, JWT, &notification()).unwrap();
    assert_eq!(
        request.url,
        format!("https://api.sandbox.push.apple.com/3/device/{TOKEN}")
    );
}

#[test]
fn defaults_are_an_immediate_alert_that_is_not_stored_and_has_no_collapse_id() {
    let request = build_request(
        &token(),
        Environment::Production,
        JWT,
        &Notification::new(topic_of("app.ios"), b"{}".to_vec()),
    )
    .unwrap();
    assert_eq!(request.header("apns-expiration"), Some("0"));
    assert_eq!(request.header("apns-collapse-id"), None);
}

#[test]
fn push_types_and_priorities_have_their_header_values() {
    let types = [
        (PushType::Alert, "alert"),
        (PushType::Background, "background"),
        (PushType::Voip, "voip"),
        (PushType::Location, "location"),
        (PushType::Complication, "complication"),
        (PushType::FileProvider, "fileprovider"),
        (PushType::Mdm, "mdm"),
        (PushType::LiveActivity, "liveactivity"),
        (PushType::PushToTalk, "pushtotalk"),
    ];
    for (push_type, text) in types {
        assert_eq!(push_type.as_str(), text);
    }
    assert_eq!(
        [
            Priority::Immediate.as_str(),
            Priority::PowerConsidering.as_str(),
            Priority::Low.as_str()
        ],
        ["10", "5", "1"]
    );
}

#[test]
fn a_background_push_needs_priority_5() {
    let mut background = notification();
    background.push_type = PushType::Background;
    assert!(build_request(&token(), Environment::Production, JWT, &background).is_err());
    background.priority = Priority::PowerConsidering;
    let request = build_request(&token(), Environment::Production, JWT, &background).unwrap();
    assert_eq!(request.header("apns-push-type"), Some("background"));
    assert_eq!(request.header("apns-priority"), Some("5"));
}

#[test]
fn a_device_token_that_is_not_hex_cannot_reach_the_path() {
    let too_long = "a".repeat(201);
    for token in [
        "",
        "zz",
        "../../x",
        "abc/def",
        "abc?x=1",
        "abc def",
        "abc\r\nX: y",
        too_long.as_str(),
    ] {
        assert!(DeviceToken::new(token).is_err(), "{token:?}");
    }
    let longest = DeviceToken::new(&"a".repeat(200)).unwrap();
    assert!(build_request(&longest, Environment::Production, JWT, &notification()).is_ok());
}

#[test]
fn headers_that_could_split_the_request_are_refused() {
    assert!(Topic::new("").is_err());
    assert!(Topic::new("app\r\nX: y").is_err());
    let with_collapse = |id: &str| Notification {
        collapse_id: Some(id.into()),
        ..notification()
    };
    assert!(build_request(&token(), Environment::Production, JWT, &with_collapse("a\nb")).is_err());
    assert!(build_request(&token(), Environment::Production, JWT, &with_collapse("")).is_err());
    assert!(
        build_request(
            &token(),
            Environment::Production,
            JWT,
            &with_collapse(&"a".repeat(65))
        )
        .is_err()
    );
    assert!(
        build_request(
            &token(),
            Environment::Production,
            JWT,
            &with_collapse(&"a".repeat(64))
        )
        .is_ok()
    );
    for jwt in ["", "a b", "a\r\nb"] {
        assert!(
            build_request(&token(), Environment::Production, jwt, &notification()).is_err(),
            "{jwt:?}"
        );
    }
}

#[test]
fn the_body_is_limited_to_4096_bytes_and_may_not_be_empty() {
    let at_limit = Notification::new(topic_of("app.ios"), vec![b' '; MAX_PAYLOAD_LEN]);
    assert!(build_request(&token(), Environment::Production, JWT, &at_limit).is_ok());
    let over = Notification::new(topic_of("app.ios"), vec![b' '; MAX_PAYLOAD_LEN + 1]);
    assert_eq!(
        build_request(&token(), Environment::Production, JWT, &over),
        Err(Error::PayloadTooLarge {
            max: MAX_PAYLOAD_LEN,
            actual: MAX_PAYLOAD_LEN + 1
        })
    );
    let empty = Notification::new(topic_of("app.ios"), vec![]);
    assert!(build_request(&token(), Environment::Production, JWT, &empty).is_err());
}

#[test]
fn debug_hides_the_device_token_and_the_provider_token() {
    let request = build_request(&token(), Environment::Production, JWT, &notification()).unwrap();
    let shown = format!("{request:?}");
    assert!(!shown.contains(TOKEN));
    assert!(!shown.contains(JWT));
}

fn typed(push_type: PushType, topic: &str, payload: usize) -> Notification {
    Notification {
        push_type,
        priority: if push_type == PushType::Background {
            Priority::PowerConsidering
        } else {
            Priority::Immediate
        },
        ..Notification::new(topic_of(topic), vec![b' '; payload])
    }
}

#[test]
fn each_push_type_needs_its_topic_suffix() {
    let cases = [
        (PushType::Voip, ".voip"),
        (PushType::Location, ".location-query"),
        (PushType::Complication, ".complication"),
        (PushType::FileProvider, ".pushkit.fileprovider"),
        (PushType::LiveActivity, ".push-type.liveactivity"),
        (PushType::PushToTalk, ".voip-ptt"),
    ];
    for (push_type, suffix) in cases {
        assert_eq!(push_type.topic_suffix(), Some(suffix));
        let build = |topic: &str| {
            build_request(
                &token(),
                Environment::Production,
                JWT,
                &typed(push_type, topic, 2),
            )
        };
        let request = build(&format!("com.example.app{suffix}")).unwrap();
        assert_eq!(
            request.header("apns-topic"),
            Some(format!("com.example.app{suffix}").as_str())
        );
        assert!(
            matches!(build("com.example.app"), Err(Error::InvalidInput(_))),
            "{push_type:?} with a bare bundle id"
        );
        assert!(
            matches!(build(suffix), Err(Error::InvalidInput(_))),
            "{push_type:?} with no bundle id"
        );
    }
}

#[test]
fn alert_background_and_mdm_topics_have_no_suffix_rule() {
    for push_type in [PushType::Alert, PushType::Background, PushType::Mdm] {
        assert_eq!(push_type.topic_suffix(), None);
        let request = build_request(
            &token(),
            Environment::Production,
            JWT,
            &typed(push_type, "com.example.app", 2),
        );
        assert!(request.is_ok(), "{push_type:?}");
    }
}

#[test]
fn a_voip_push_may_carry_5120_bytes_and_the_others_4096() {
    let voip = |size| typed(PushType::Voip, "com.example.app.voip", size);
    assert!(
        build_request(
            &token(),
            Environment::Production,
            JWT,
            &voip(MAX_VOIP_PAYLOAD_LEN)
        )
        .is_ok()
    );
    assert_eq!(
        build_request(
            &token(),
            Environment::Production,
            JWT,
            &voip(MAX_VOIP_PAYLOAD_LEN + 1)
        ),
        Err(Error::PayloadTooLarge {
            max: MAX_VOIP_PAYLOAD_LEN,
            actual: MAX_VOIP_PAYLOAD_LEN + 1
        })
    );
    assert_eq!(MAX_VOIP_PAYLOAD_LEN, 5_120);
    let alert = typed(PushType::Alert, "com.example.app", MAX_PAYLOAD_LEN + 1);
    assert_eq!(
        build_request(&token(), Environment::Production, JWT, &alert),
        Err(Error::PayloadTooLarge {
            max: MAX_PAYLOAD_LEN,
            actual: MAX_PAYLOAD_LEN + 1
        })
    );
    let alert_at_voip_size = typed(PushType::Alert, "com.example.app", MAX_VOIP_PAYLOAD_LEN);
    assert!(build_request(&token(), Environment::Production, JWT, &alert_at_voip_size).is_err());
}

#[test]
fn an_expiration_before_1970_is_refused() {
    let early = Notification {
        expiration: Expiration::At(UnixTime::new(-1)),
        ..notification()
    };
    assert!(matches!(
        build_request(&token(), Environment::Production, JWT, &early),
        Err(Error::InvalidInput(_))
    ));
}
