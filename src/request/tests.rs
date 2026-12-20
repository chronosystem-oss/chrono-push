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
fn debug_hides_path_headers_and_body() {
    let request = Request {
        method: Method::Post,
        url: "https://fcm.googleapis.com/fcm/send/SECRET-ID".into(),
        headers: vec![("Authorization".into(), "vapid t=SECRET".into())],
        body: vec![1, 2, 3],
    };
    let shown = format!("{request:?}");
    assert!(shown.contains("https://fcm.googleapis.com/[REDACTED]"));
    assert!(shown.contains("Authorization"));
    assert!(!shown.contains("SECRET"));
    assert!(shown.contains("3 bytes"));
}

#[test]
fn header_lookup_ignores_case() {
    let response = Response::new(429, vec![("Retry-After".into(), "30".into())], vec![]);
    assert_eq!(response.header("retry-after"), Some("30"));
    assert_eq!(response.header("missing"), None);
}

#[test]
fn header_values_with_line_breaks_or_non_ascii_are_not_safe() {
    assert!(is_header_safe("bearer abc.def"));
    assert!(!is_header_safe(""));
    assert!(!is_header_safe("a\r\nX: y"));
    assert!(!is_header_safe("caf\u{e9}"));
}
