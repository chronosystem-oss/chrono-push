/*
 * chrono-push
 * apns_flow.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The public APNs API end to end: a provider token from a `.p8` key, a request, an answer.

#![cfg(feature = "apns")]

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono_push::apns::{
    self, ApnsKey, ApnsReason, DeviceToken, Environment, KeyId, Notification, Payload, ProviderToken, TeamId,
    Topic,
};
use chrono_push::{ExpiredReason, Outcome, Reason, Response, UnixTime};

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn p8() -> String {
    let document =
        EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(document.as_ref())
    )
}

#[test]
fn a_p8_key_a_provider_token_and_a_payload_make_a_request() {
    let mut provider = ProviderToken::new(
        ApnsKey::from_pem(&p8()).unwrap(),
        KeyId::new("ABC123DEFG").unwrap(),
        TeamId::new("TEAM123456").unwrap(),
    );
    let jwt = provider.get(UnixTime::new(1_800_000_000)).unwrap().to_string();
    let payload = Payload::new()
        .alert_loc_keys("t.key", "b.key")
        .badge(1)
        .to_vec()
        .unwrap();
    let request = apns::build_request(
        &DeviceToken::new(TOKEN).unwrap(),
        Environment::Production,
        &jwt,
        &Notification::new(Topic::new("app.ios").unwrap(), payload),
    )
    .unwrap();
    assert_eq!(
        request.url,
        format!("https://api.push.apple.com/3/device/{TOKEN}")
    );
    assert_eq!(
        request.header("authorization"),
        Some(format!("bearer {jwt}").as_str())
    );
}

#[test]
fn answers_are_classified_through_the_public_function() {
    let answer = |status: u16, reason: &str| {
        Response::new(status, vec![], format!(r#"{{"reason":"{reason}"}}"#).into_bytes())
    };
    assert_eq!(apns::classify(&answer(200, "")), Outcome::Delivered);
    assert_eq!(
        apns::classify(&answer(410, "Unregistered")),
        Outcome::Expired(ExpiredReason::Unregistered)
    );
    assert_eq!(
        apns::classify(&answer(400, "BadDeviceToken")),
        Outcome::Rejected {
            status: 400,
            reason: Some(Reason::Apns(ApnsReason::BadDeviceToken))
        }
    );
    assert_eq!(
        apns::classify(&answer(403, "InvalidProviderToken")),
        Outcome::KeyRejected {
            status: 403,
            reason: Some(Reason::Apns(ApnsReason::InvalidProviderToken))
        }
    );
}
