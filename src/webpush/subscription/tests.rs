/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use super::*;
use crate::jwt::base64_url;

const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const FCM: &str = "https://fcm.googleapis.com/fcm/send/abc";

#[test]
fn the_point_check_accepts_a_real_key_and_refuses_the_rest() {
    let real = crate::jwt::decode_base64_url(UA_PUBLIC).unwrap();
    assert_eq!(check_p256_point(&real), Ok(()));
    assert!(check_p256_point(&real[..64]).is_err());
    assert!(check_p256_point(&[]).is_err());
    let mut off_curve = vec![0_u8; 65];
    off_curve[0] = 0x04;
    assert_eq!(
        check_p256_point(&off_curve),
        Err(Error::InvalidKey("P-256 point is not on the curve"))
    );
    let mut compressed = real.clone();
    compressed[0] = 0x02;
    assert!(check_p256_point(&compressed).is_err());
}

#[test]
fn a_well_formed_subscription_is_accepted() {
    let subscription = Subscription::new(FCM, UA_PUBLIC, AUTH).unwrap();
    assert_eq!(subscription.p256dh().len(), 65);
    assert_eq!(subscription.auth().len(), 16);
    assert_eq!(subscription.endpoint().host(), "fcm.googleapis.com");
    assert!(Subscription::new(FCM, UA_PUBLIC, &format!("{AUTH}==")).is_ok());
}

#[test]
fn an_endpoint_outside_the_policy_is_refused_here_too() {
    assert!(matches!(
        Subscription::new("https://evil.example/x", UA_PUBLIC, AUTH),
        Err(Error::Policy(_))
    ));
    assert!(matches!(
        Subscription::new("http://fcm.googleapis.com/x", UA_PUBLIC, AUTH),
        Err(Error::Policy(_))
    ));
}

#[test]
fn bad_keys_are_refused() {
    let mut off_curve = decode_base64_url(UA_PUBLIC).unwrap();
    off_curve[64] ^= 1;
    let mut compressed = decode_base64_url(UA_PUBLIC).unwrap();
    compressed.truncate(33);
    compressed[0] = 0x02;
    let cases = [
        base64_url(&off_curve),
        base64_url(&compressed),
        base64_url(&[0x04; 65]),
        base64_url(&[0_u8; 65]),
        "***".to_string(),
        String::new(),
    ];
    for key in cases {
        assert!(Subscription::new(FCM, &key, AUTH).is_err(), "{key}");
    }
    assert!(Subscription::new(FCM, UA_PUBLIC, &base64_url(&[1; 15])).is_err());
    assert!(Subscription::new(FCM, UA_PUBLIC, &base64_url(&[1; 17])).is_err());
    assert!(Subscription::new(FCM, UA_PUBLIC, "").is_err());
}

#[test]
fn debug_hides_the_path_and_the_keys() {
    let subscription = Subscription::new(FCM, UA_PUBLIC, AUTH).unwrap();
    let shown = format!("{subscription:?}");
    assert!(!shown.contains("abc"));
    assert!(!shown.contains(UA_PUBLIC));
    assert!(!shown.contains(AUTH));
    assert_eq!(
        shown,
        "Subscription(host=fcm.googleapis.com, path=[REDACTED], keys=[REDACTED])"
    );
}
