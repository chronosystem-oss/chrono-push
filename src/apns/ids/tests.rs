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
fn an_identifier_is_letters_and_digits_up_to_the_limit() {
    for text in ["ABC123DEFG", "a", &"Z".repeat(MAX_IDENTIFIER_LEN)] {
        assert_eq!(KeyId::new(text).unwrap().as_str(), text);
        assert_eq!(text.parse::<TeamId>().unwrap().to_string(), text);
    }
    for text in [
        "",
        "AB CD",
        "AB\"CD",
        "ab-cd",
        "ABC 123",
        "ABC\n",
        "caf\u{e9}",
        &"Z".repeat(MAX_IDENTIFIER_LEN + 1),
    ] {
        assert!(matches!(KeyId::new(text), Err(Error::InvalidKey(_))), "{text:?}");
        assert!(matches!(TeamId::new(text), Err(Error::InvalidKey(_))), "{text:?}");
    }
}

#[test]
fn debug_shows_an_identifier_because_it_is_not_a_secret() {
    assert_eq!(
        format!("{:?}", KeyId::new("ABC123DEFG").unwrap()),
        "KeyId(ABC123DEFG)"
    );
    assert_eq!(
        format!("{:?}", TeamId::new("TEAM123456").unwrap()),
        "TeamId(TEAM123456)"
    );
}
