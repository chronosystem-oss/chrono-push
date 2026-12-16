/*
 * chrono-push
 * outcome.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

//! What a push service's answer means for the product (design 81 section 4).
//!
//! Classification reads only the status, `Retry-After` and, for APNs, the `reason` of the JSON body.

use std::time::Duration;

use crate::request::Response;

/// The longest response body that is read.
pub const MAX_BODY_BYTES: usize = 65_536;
#[cfg(feature = "apns")]
const MAX_REASON_CHARS: usize = 64;

/// The meaning of one answer. The product decides what to do: delete the row, queue a retry, alert an operator.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// Accepted by the push service (2xx).
    Delivered,
    /// The subscription or device token is gone for good. Delete it. The text is a stable short code.
    Expired(&'static str),
    /// Try again later: 429 or 5xx, or the connection failed. `after` is the `Retry-After` delay if there was one.
    Retry {
        /// The delay the service asked for, when it sent `Retry-After` in seconds.
        after: Option<Duration>,
    },
    /// The service refused our credentials (401 or 403 for Web Push, 403 for APNs). Retrying will not help until the key or token is fixed.
    KeyRejected,
    /// The request itself was refused. Do not retry the same request.
    Rejected {
        /// The HTTP status.
        status: u16,
        /// The APNs `reason`, when there is one.
        reason: Option<String>,
    },
}

impl Outcome {
    /// The outcome when no answer came back (connect error, timeout, reset). Same as a 5xx.
    pub fn transport_failure() -> Self {
        Self::Retry { after: None }
    }

    /// Whether the same request may be sent again later.
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Retry { .. })
    }
}

/// The table for Web Push (RFC 8030 section 7.1).
///
/// | Status | Outcome |
/// |---|---|
/// | 2xx | `Delivered` |
/// | 404, 410 | `Expired("gone")` |
/// | 429, 5xx | `Retry` with `Retry-After` |
/// | 401, 403 | `KeyRejected` (the VAPID key) |
/// | anything else | `Rejected` |
#[cfg(feature = "webpush")]
pub fn classify_webpush(response: &Response) -> Outcome {
    match response.status {
        200..=299 => Outcome::Delivered,
        404 | 410 => Outcome::Expired("gone"),
        429 | 500..=599 => Outcome::Retry {
            after: retry_after(response),
        },
        401 | 403 => Outcome::KeyRejected,
        status => Outcome::Rejected {
            status,
            reason: None,
        },
    }
}

/// The table for APNs (Apple's "Handling notification responses from APNs").
///
/// | Status and `reason` | Outcome |
/// |---|---|
/// | 2xx | `Delivered` |
/// | 410, or any status with `Unregistered` | `Expired("unregistered")` |
/// | 400 `BadDeviceToken` | `Expired("bad_device_token")` |
/// | 403 | `KeyRejected` (provider token or key) |
/// | 429, 5xx | `Retry` |
/// | anything else | `Rejected` with the `reason` |
#[cfg(feature = "apns")]
pub fn classify_apns(response: &Response) -> Outcome {
    let reason = read_reason(&response.body);
    match (response.status, reason.as_deref()) {
        (200..=299, _) => Outcome::Delivered,
        (410, _) | (_, Some("Unregistered")) => Outcome::Expired("unregistered"),
        (400, Some("BadDeviceToken")) => Outcome::Expired("bad_device_token"),
        (403, _) => Outcome::KeyRejected,
        (429 | 500..=599, _) => Outcome::Retry {
            after: retry_after(response),
        },
        (status, _) => Outcome::Rejected { status, reason },
    }
}

/// `Retry-After` in delta-seconds. The HTTP-date form is not read: push services send seconds.
fn retry_after(response: &Response) -> Option<Duration> {
    response
        .header("retry-after")?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}

/// The `reason` of an APNs error body, cut to a short printable string.
#[cfg(feature = "apns")]
fn read_reason(body: &[u8]) -> Option<String> {
    if body.len() > MAX_BODY_BYTES {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let reason = value.get("reason")?.as_str()?;
    let printable = reason
        .chars()
        .take(MAX_REASON_CHARS)
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>();
    (!printable.is_empty()).then_some(printable)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16) -> Response {
        Response::new(status, vec![], vec![])
    }

    #[cfg(feature = "webpush")]
    fn with_retry_after(status: u16, value: &str) -> Response {
        Response::new(status, vec![("Retry-After".into(), value.into())], vec![])
    }

    #[cfg(feature = "apns")]
    fn apns_answer(status: u16, reason: &str) -> Response {
        Response::new(
            status,
            vec![],
            format!(r#"{{"reason":"{reason}"}}"#).into_bytes(),
        )
    }

    #[cfg(feature = "webpush")]
    #[test]
    fn the_table_of_web_push_answers() {
        for status in [200, 201, 202, 204] {
            assert_eq!(
                classify_webpush(&answer(status)),
                Outcome::Delivered,
                "{status}"
            );
        }
        for status in [404, 410] {
            assert_eq!(
                classify_webpush(&answer(status)),
                Outcome::Expired("gone"),
                "{status}"
            );
        }
        for status in [401, 403] {
            assert_eq!(
                classify_webpush(&answer(status)),
                Outcome::KeyRejected,
                "{status}"
            );
        }
        for status in [429, 500, 502, 503, 599] {
            assert_eq!(
                classify_webpush(&answer(status)),
                Outcome::Retry { after: None },
                "{status}"
            );
        }
        for status in [301, 400, 405, 406, 413, 415, 422] {
            assert_eq!(
                classify_webpush(&answer(status)),
                Outcome::Rejected {
                    status,
                    reason: None
                },
                "{status}"
            );
        }
    }

    #[cfg(feature = "webpush")]
    #[test]
    fn retry_after_in_seconds_is_read_and_anything_else_is_ignored() {
        assert_eq!(
            classify_webpush(&with_retry_after(429, "30")),
            Outcome::Retry {
                after: Some(Duration::from_secs(30))
            }
        );
        assert_eq!(
            classify_webpush(&with_retry_after(503, " 120 ")),
            Outcome::Retry {
                after: Some(Duration::from_secs(120))
            }
        );
        assert_eq!(
            classify_webpush(&with_retry_after(503, "Wed, 21 Oct 2026 07:28:00 GMT")),
            Outcome::Retry { after: None }
        );
        assert_eq!(
            classify_webpush(&with_retry_after(503, "-5")),
            Outcome::Retry { after: None }
        );
        assert_eq!(
            classify_webpush(&with_retry_after(404, "30")),
            Outcome::Expired("gone")
        );
    }

    #[cfg(feature = "apns")]
    #[test]
    fn the_table_of_apns_answers() {
        assert_eq!(classify_apns(&answer(200)), Outcome::Delivered);
        assert_eq!(
            classify_apns(&apns_answer(410, "Unregistered")),
            Outcome::Expired("unregistered")
        );
        assert_eq!(
            classify_apns(&answer(410)),
            Outcome::Expired("unregistered")
        );
        assert_eq!(
            classify_apns(&apns_answer(400, "Unregistered")),
            Outcome::Expired("unregistered")
        );
        assert_eq!(
            classify_apns(&apns_answer(400, "BadDeviceToken")),
            Outcome::Expired("bad_device_token")
        );
        assert_eq!(
            classify_apns(&apns_answer(403, "InvalidProviderToken")),
            Outcome::KeyRejected
        );
        assert_eq!(classify_apns(&answer(403)), Outcome::KeyRejected);
        assert_eq!(
            classify_apns(&apns_answer(429, "TooManyRequests")),
            Outcome::Retry { after: None }
        );
        assert_eq!(
            classify_apns(&apns_answer(503, "ServiceUnavailable")),
            Outcome::Retry { after: None }
        );
        assert_eq!(classify_apns(&answer(500)), Outcome::Retry { after: None });
        assert_eq!(
            classify_apns(&apns_answer(400, "PayloadEmpty")),
            Outcome::Rejected {
                status: 400,
                reason: Some("PayloadEmpty".into())
            }
        );
        assert_eq!(
            classify_apns(&apns_answer(413, "PayloadTooLarge")),
            Outcome::Rejected {
                status: 413,
                reason: Some("PayloadTooLarge".into())
            }
        );
        assert_eq!(
            classify_apns(&answer(404)),
            Outcome::Rejected {
                status: 404,
                reason: None
            }
        );
    }

    #[cfg(feature = "apns")]
    #[test]
    fn a_bad_or_huge_apns_body_gives_no_reason() {
        let rejected = |body: Vec<u8>| classify_apns(&Response::new(400, vec![], body));
        assert_eq!(
            rejected(b"not json".to_vec()),
            Outcome::Rejected {
                status: 400,
                reason: None
            }
        );
        assert_eq!(
            rejected(b"{}".to_vec()),
            Outcome::Rejected {
                status: 400,
                reason: None
            }
        );
        assert_eq!(
            rejected(br#"{"reason":7}"#.to_vec()),
            Outcome::Rejected {
                status: 400,
                reason: None
            }
        );
        let huge = format!(r#"{{"reason":"{}"}}"#, "A".repeat(MAX_BODY_BYTES));
        assert_eq!(
            rejected(huge.into_bytes()),
            Outcome::Rejected {
                status: 400,
                reason: None
            }
        );
    }

    #[cfg(feature = "apns")]
    #[test]
    fn an_apns_reason_is_cut_to_short_letters_and_digits() {
        let long = format!("{}\n<script>", "A".repeat(200));
        let Outcome::Rejected {
            reason: Some(reason),
            ..
        } = classify_apns(&apns_answer(400, &long.replace('\n', "")))
        else {
            panic!("expected a rejection with a reason");
        };
        assert_eq!(reason.len(), MAX_REASON_CHARS);
        assert!(reason.chars().all(|c| c == 'A'));
    }

    #[test]
    fn a_failed_connection_is_a_retry() {
        let outcome = Outcome::transport_failure();
        assert_eq!(outcome, Outcome::Retry { after: None });
        assert!(outcome.is_retryable());
        assert!(!Outcome::KeyRejected.is_retryable());
        assert!(!Outcome::Expired("gone").is_retryable());
    }
}
