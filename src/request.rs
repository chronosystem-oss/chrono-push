/*
 * chrono-push
 * request.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The request to send and the response to classify. Neither type does any I/O.

use std::fmt;

/// The HTTP method of a [`Request`]. Push services only take `POST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `POST`
    Post,
}

impl Method {
    /// The method name in upper case.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Post => "POST",
        }
    }
}

/// A request for the product's own HTTP client to send as is.
///
/// `Debug` shows the origin, the header names and the body size only: the path holds the
/// subscription id or the device token, and the headers hold credentials.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// The HTTP method.
    pub method: Method,
    /// The absolute `https` URL.
    pub url: String,
    /// Header names in lower case or canonical form, with values that are safe to put on the wire.
    pub headers: Vec<(String, String)>,
    /// The body bytes. Empty for none.
    pub body: Vec<u8>,
}

impl Request {
    /// The first header with this name, compared without regard to case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        find_header(&self.headers, name)
    }
}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        write!(
            f,
            "Request({} {}/[REDACTED], headers={:?}, body={} bytes)",
            self.method.as_str(),
            origin_of(&self.url),
            names,
            self.body.len()
        )
    }
}

/// What the push service answered, as read from the HTTP client.
#[derive(Clone, PartialEq, Eq)]
pub struct Response {
    /// The status code.
    pub status: u16,
    /// The response headers.
    pub headers: Vec<(String, String)>,
    /// The response body. Only the first 64 KiB are ever read.
    pub body: Vec<u8>,
}

impl Response {
    /// Builds a response from its parts.
    #[must_use]
    pub fn new(status: u16, headers: Vec<(String, String)>, body: Vec<u8>) -> Self {
        Self {
            status,
            headers,
            body,
        }
    }

    /// The first header with this name, compared without regard to case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        find_header(&self.headers, name)
    }
}

impl fmt::Debug for Response {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Response(status={}, body={} bytes)",
            self.status,
            self.body.len()
        )
    }
}

fn find_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn origin_of(url: &str) -> &str {
    let after_scheme = url.find("://").map_or(0, |at| at + 3);
    let end = url[after_scheme..]
        .find('/')
        .map_or(url.len(), |at| after_scheme + at);
    &url[..end]
}

/// A header value must be visible ASCII or a space, so it cannot split the request.
#[cfg(any(feature = "apns", feature = "fcm", test))]
pub(crate) fn is_header_safe(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

#[cfg(test)]
mod tests {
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
}
