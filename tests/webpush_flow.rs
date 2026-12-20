/*
 * chrono-push
 * webpush_flow.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The public Web Push API end to end: build a request, read it back as a push service would, classify the answer.

#![cfg(feature = "webpush")]

use chrono_push::webpush::{self, Options, Subscription, Urgency, VapidKey};
use chrono_push::{Error, ExpiredReason, Outcome, Response, UnixTime};

const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";

#[test]
fn a_request_for_each_allowed_service_goes_to_that_service_with_a_vapid_header() {
    let key = VapidKey::generate().unwrap();
    for endpoint in [
        "https://fcm.googleapis.com/fcm/send/a",
        "https://updates.push.services.mozilla.com/wpush/v2/a",
        "https://web.push.apple.com/a",
        "https://wns2-par02p.notify.windows.com/w/?token=a",
    ] {
        let subscription = Subscription::new(endpoint, UA_PUBLIC, AUTH).unwrap();
        let options = Options {
            urgency: Urgency::Low,
            ..Options::default()
        };
        let request = webpush::build_request(
            &subscription,
            &key,
            "mailto:ops@example.com",
            b"{\"title\":\"done\"}",
            &options,
            UnixTime::new(1_800_000_000),
        )
        .unwrap();
        assert_eq!(request.url, endpoint);
        assert!(
            request
                .header("Authorization")
                .unwrap()
                .ends_with(&format!(", k={}", key.public_key_base64url()))
        );
        assert_eq!(request.header("Urgency"), Some("low"));
    }
}

#[test]
fn an_endpoint_that_the_policy_refuses_never_becomes_a_subscription() {
    for endpoint in [
        "http://fcm.googleapis.com/x",
        "https://fcm.googleapis.com:8443/x",
        "https://127.0.0.1/x",
        "https://evilfcm.googleapis.com.example/x",
    ] {
        assert!(
            matches!(
                Subscription::new(endpoint, UA_PUBLIC, AUTH),
                Err(Error::Policy(_))
            ),
            "{endpoint}"
        );
    }
}

#[test]
fn answers_are_classified_through_the_public_function() {
    let answer = |status: u16| Response::new(status, vec![], vec![]);
    assert_eq!(webpush::classify(&answer(201)), Outcome::Delivered);
    assert_eq!(
        webpush::classify(&answer(410)),
        Outcome::Expired(ExpiredReason::Gone)
    );
    assert_eq!(
        webpush::classify(&answer(403)),
        Outcome::KeyRejected {
            status: 403,
            reason: None
        }
    );
}
