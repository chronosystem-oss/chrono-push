/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use super::*;

const FCM: &str = "https://fcm.googleapis.com/fcm/send/abc";

#[test]
fn every_allowed_service_passes_and_is_put_in_normal_form() {
    let ok = [
        FCM,
        "https://updates.push.services.mozilla.com/wpush/v2/xyz",
        "https://web.push.apple.com/QbX",
        "https://wns2-par02p.notify.windows.com/w/?token=abc",
        "HTTPS://FCM.GoogleAPIs.com:443/fcm/send/abc",
    ];
    for endpoint in ok {
        assert!(check_endpoint(endpoint).is_ok(), "{endpoint}");
    }
    let normal = check_endpoint("HTTPS://FCM.GoogleAPIs.com:443/fcm/send/abc").unwrap();
    assert_eq!(normal.url(), FCM);
    assert_eq!(normal.origin(), "https://fcm.googleapis.com");
}

#[test]
fn http_and_other_schemes_are_refused() {
    assert_eq!(
        check_endpoint("http://fcm.googleapis.com/x"),
        Err(PolicyError::NotHttps)
    );
    assert_eq!(
        check_endpoint("ftp://fcm.googleapis.com/x"),
        Err(PolicyError::NotHttps)
    );
    assert_eq!(
        check_endpoint("//fcm.googleapis.com/x"),
        Err(PolicyError::Malformed)
    );
    assert_eq!(
        check_endpoint("fcm.googleapis.com/x"),
        Err(PolicyError::Malformed)
    );
}

#[test]
fn ports_other_than_443_are_refused() {
    assert_eq!(
        check_endpoint("https://fcm.googleapis.com:8443/x"),
        Err(PolicyError::Port)
    );
    assert_eq!(
        check_endpoint("https://fcm.googleapis.com:80/x"),
        Err(PolicyError::Port)
    );
    assert_eq!(
        check_endpoint("https://fcm.googleapis.com:/x"),
        Err(PolicyError::Port)
    );
    assert!(check_endpoint("https://fcm.googleapis.com:443/x").is_ok());
}

#[test]
fn user_information_is_refused() {
    assert_eq!(
        check_endpoint("https://user:pw@fcm.googleapis.com/x"),
        Err(PolicyError::UserInfo)
    );
    assert_eq!(
        check_endpoint("https://fcm.googleapis.com@evil.example/x"),
        Err(PolicyError::UserInfo)
    );
    assert_eq!(
        check_endpoint("https://evil.example@fcm.googleapis.com/x"),
        Err(PolicyError::UserInfo)
    );
}

#[test]
fn ip_addresses_are_refused() {
    for endpoint in [
        "https://127.0.0.1/x",
        "https://10.0.0.1:443/x",
        "https://2130706433/x",
        "https://0x7f.1/x",
        "https://[::1]/x",
        "https://[2001:db8::1]:443/x",
        "https://[::ffff:127.0.0.1]/x",
    ] {
        assert_eq!(
            check_endpoint(endpoint),
            Err(PolicyError::IpAddress),
            "{endpoint}"
        );
    }
}

#[test]
fn hosts_that_are_not_on_the_list_are_refused() {
    for endpoint in [
        "https://example.com/x",
        "https://googleapis.com/x",
        "https://evil.googleapis.com/x",
        "https://push.services.mozilla.com/x",
        "https://push.apple.com/x",
        "https://notify.windows.com/x",
    ] {
        assert_eq!(
            check_endpoint(endpoint),
            Err(PolicyError::HostNotAllowed),
            "{endpoint}"
        );
    }
}

#[test]
fn suffix_look_alikes_are_refused() {
    for endpoint in [
        "https://evilfcm.googleapis.com.example/x",
        "https://fcm.googleapis.com.example/x",
        "https://fcm.googleapis.com.evil.example/x",
        "https://evilfcm.googleapis.com/x",
        "https://xfcm.googleapis.com/x",
        "https://web.push.apple.com.evil.example/x",
        "https://webpush.apple.com/x",
        "https://evil-push.apple.com/x",
        "https://x.notify.windows.com.evil.example/x",
        "https://updates.push.services.mozilla.com.evil.example/x",
    ] {
        assert_eq!(
            check_endpoint(endpoint),
            Err(PolicyError::HostNotAllowed),
            "{endpoint}"
        );
    }
}

#[test]
fn a_trailing_dot_or_an_empty_label_is_refused() {
    for endpoint in [
        "https://fcm.googleapis.com./x",
        "https://.fcm.googleapis.com/x",
        "https://a..push.apple.com/x",
        "https://.push.apple.com/x",
    ] {
        assert_eq!(
            check_endpoint(endpoint),
            Err(PolicyError::Malformed),
            "{endpoint}"
        );
    }
}

#[test]
fn spaces_controls_backslashes_fragments_and_encoded_hosts_are_refused() {
    for endpoint in [
        " https://fcm.googleapis.com/x",
        "https://fcm.googleapis.com/x ",
        "https://fcm.googleapis.com/x\ny",
        "https://fcm.googleapis.com\\@evil.example/x",
        "https://fcm.googleapis.com/x#frag",
        "https://fcm.googleapis.com",
        "https://fcm.googleapis.com?x=1",
        "https://fcm.googleapis%2ecom/x",
        "https://fcm.googleapis.com\u{3002}evil.example/x",
        "https://fcm.googleapis.com/caf\u{e9}",
        "",
    ] {
        assert_eq!(
            check_endpoint(endpoint),
            Err(PolicyError::Malformed),
            "{endpoint:?}"
        );
    }
}

#[test]
fn a_long_endpoint_is_refused_at_the_limit() {
    let path = "a".repeat(MAX_ENDPOINT_LEN - "https://fcm.googleapis.com/".len());
    assert!(check_endpoint(&format!("https://fcm.googleapis.com/{path}")).is_ok());
    assert_eq!(
        check_endpoint(&format!("https://fcm.googleapis.com/{path}a")),
        Err(PolicyError::TooLong)
    );
}

#[test]
fn debug_hides_the_path() {
    let shown = format!(
        "{:?}",
        check_endpoint("https://fcm.googleapis.com/fcm/send/SECRET").unwrap()
    );
    assert!(!shown.contains("SECRET"));
    assert!(shown.contains("fcm.googleapis.com"));
}
