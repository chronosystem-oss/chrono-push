/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use super::*;

#[test]
fn a_topic_is_visible_ascii() {
    assert_eq!(Topic::new("app.ios").unwrap().as_str(), "app.ios");
    assert_eq!("app.ios".parse::<Topic>().unwrap().to_string(), "app.ios");
    for text in ["", "app\r\nX: y", "app\u{e9}", "app\x7f"] {
        assert!(
            matches!(Topic::new(text), Err(Error::InvalidInput(_))),
            "{text:?}"
        );
    }
    assert_eq!(format!("{:?}", Topic::new("app.ios").unwrap()), "Topic(app.ios)");
}

#[test]
fn the_suffix_of_a_push_type_is_added_and_checked() {
    let cases = [
        (PushType::Alert, ""),
        (PushType::Background, ""),
        (PushType::Mdm, ""),
        (PushType::Voip, ".voip"),
        (PushType::Location, ".location-query"),
        (PushType::Complication, ".complication"),
        (PushType::FileProvider, ".pushkit.fileprovider"),
        (PushType::LiveActivity, ".push-type.liveactivity"),
        (PushType::PushToTalk, ".voip-ptt"),
    ];
    for (push_type, suffix) in cases {
        let topic = Topic::for_push_type("app.ios", push_type).unwrap();
        assert_eq!(topic.as_str(), format!("app.ios{suffix}"));
        assert_eq!(topic.check_push_type(push_type), Ok(()), "{push_type:?}");
        let bare = Topic::new("app.ios").unwrap();
        assert_eq!(
            bare.check_push_type(push_type).is_ok(),
            suffix.is_empty(),
            "{push_type:?}"
        );
        let empty_bundle = Topic::new(suffix).ok();
        if let Some(topic) = empty_bundle.filter(|_| !suffix.is_empty()) {
            assert!(topic.check_push_type(push_type).is_err(), "{push_type:?}");
        }
    }
    assert!(Topic::for_push_type("", PushType::Voip).is_err());
}
