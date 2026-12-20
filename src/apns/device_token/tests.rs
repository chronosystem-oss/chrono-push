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
fn a_token_is_one_to_two_hundred_hex_digits() {
    for text in ["0", "aBcDeF0123456789", &"a".repeat(MAX_DEVICE_TOKEN_LEN)] {
        assert_eq!(DeviceToken::new(text).unwrap().as_str(), text);
        assert_eq!(text.parse::<DeviceToken>().unwrap().to_string(), text);
    }
    for text in [
        "",
        "xyz",
        "ab cd",
        "ab/../cd",
        "ab?x=1",
        "ab\n",
        &"a".repeat(MAX_DEVICE_TOKEN_LEN + 1),
    ] {
        assert!(
            matches!(DeviceToken::new(text), Err(Error::InvalidInput(_))),
            "{text:?}"
        );
    }
}

#[test]
fn debug_hides_the_token() {
    let token = DeviceToken::new("abcdef0123").unwrap();
    assert_eq!(format!("{token:?}"), "DeviceToken([REDACTED])");
    assert_eq!(token.to_string(), "abcdef0123");
}
