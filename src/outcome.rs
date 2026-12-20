/*
 * chrono-push
 * outcome.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! What a push service's answer means for the product (design 81 section 4).
//!
//! Classification reads only the status, `Retry-After` and, for APNs, the `reason` of the JSON body.

use std::time::Duration;

use crate::request::Response;

/// The longest response body that is read.
pub const MAX_BODY_BYTES: usize = 65_536;
#[cfg(any(feature = "apns", feature = "fcm"))]
const MAX_REASON_CHARS: usize = 64;
/// How long to wait after `QUOTA_EXCEEDED` when FCM gave no `Retry-After`.
#[cfg(feature = "fcm")]
const QUOTA_RETRY_AFTER: Duration = Duration::from_secs(60);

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
    /// The service refused our credentials (401 or 403 for Web Push, 403 for APNs, 401 for FCM). Retrying will not help until the key or token is fixed.
    KeyRejected,
    /// The request itself was refused. Do not retry the same request.
    Rejected {
        /// The HTTP status.
        status: u16,
        /// The APNs `reason` or the FCM `errorCode` (or `status`), when there is one.
        reason: Option<String>,
    },
}

impl Outcome {
    /// The outcome when no answer came back (connect error, timeout, reset). Same as a 5xx.
    #[must_use]
    pub fn transport_failure() -> Self {
        Self::Retry { after: None }
    }

    /// Whether the same request may be sent again later.
    #[must_use]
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
#[must_use]
pub fn classify_webpush(response: &Response) -> Outcome {
    match response.status {
        200..=299 => Outcome::Delivered,
        404 | 410 => Outcome::Expired("gone"),
        429 | 500..=599 => Outcome::Retry {
            after: retry_after(response),
        },
        401 | 403 => Outcome::KeyRejected,
        status => Outcome::Rejected { status, reason: None },
    }
}

/// The table for APNs (Apple's "Handling notification responses from APNs").
///
/// | Status and `reason` | Outcome |
/// |---|---|
/// | 2xx | `Delivered` |
/// | 410, or any status with `Unregistered` | `Expired("unregistered")` |
/// | 403 | `KeyRejected` (provider token or key) |
/// | 429, 5xx | `Retry` |
/// | anything else, including 400 `BadDeviceToken` | `Rejected` with the `reason` |
///
/// `BadDeviceToken` is also the answer to a token of the other environment (a sandbox token sent to
/// production), so it is `Rejected` and a wrong setting never deletes tokens. Delete the token only after
/// checking that the environment is right.
#[cfg(feature = "apns")]
#[must_use]
pub fn classify_apns(response: &Response) -> Outcome {
    let reason = read_reason(&response.body);
    match (response.status, reason.as_deref()) {
        (200..=299, _) => Outcome::Delivered,
        (410, _) | (_, Some("Unregistered")) => Outcome::Expired("unregistered"),
        (403, _) => Outcome::KeyRejected,
        (429 | 500..=599, _) => Outcome::Retry {
            after: retry_after(response),
        },
        (status, _) => Outcome::Rejected { status, reason },
    }
}

/// The table for FCM HTTP v1 (Firebase "Error codes").
///
/// The `errorCode` of the `FcmError` entry in `error.details` decides; without one the HTTP status decides.
///
/// | `errorCode` (status) | Outcome |
/// |---|---|
/// | 2xx | `Delivered` |
/// | `UNREGISTERED` (404) | `Expired("unregistered")` |
/// | `UNAVAILABLE` (503), `INTERNAL` (500) | `Retry` with `Retry-After` |
/// | `QUOTA_EXCEEDED` (429) | `Retry` with `Retry-After`, or 60 seconds when the answer has none |
/// | `THIRD_PARTY_AUTH_ERROR` (401), or a 401 | `KeyRejected` |
/// | `INVALID_ARGUMENT` (400), `SENDER_ID_MISMATCH` (403), `THIRD_PARTY_PERMISSION_DENIED` (403) | `Rejected` with the code |
/// | 429, 5xx without a code | `Retry` |
/// | anything else, including a bare 404 and a 403 without a code | `Rejected` |
///
/// Only a 401 is `KeyRejected`: the product drops its access token and fetches a new one. A 403 without a
/// code (for example the Firebase Cloud Messaging API is off for the project) would repeat after a new
/// token, so it is `Rejected` and an operator has to look at it.
///
/// A 404 without `UNREGISTERED` is `Rejected`, not `Expired`: it can mean a wrong project id, and the
/// token must not be deleted for that. `SENDER_ID_MISMATCH` is `Rejected` for the same reason: the token
/// belongs to another sender, but a wrong project in the product's own settings looks the same.
#[cfg(feature = "fcm")]
#[must_use]
pub fn classify_fcm(response: &Response) -> Outcome {
    let (code, status_text) = read_fcm_error(&response.body);
    let reason = code.clone().or(status_text);
    match (response.status, code.as_deref()) {
        (200..=299, _) => Outcome::Delivered,
        (_, Some("UNREGISTERED")) => Outcome::Expired("unregistered"),
        (_, Some("QUOTA_EXCEEDED")) => Outcome::Retry {
            after: Some(retry_after(response).unwrap_or(QUOTA_RETRY_AFTER)),
        },
        (_, Some("UNAVAILABLE" | "INTERNAL")) | (429 | 500..=599, _) => Outcome::Retry {
            after: retry_after(response),
        },
        (403, Some("SENDER_ID_MISMATCH" | "THIRD_PARTY_PERMISSION_DENIED")) => {
            Outcome::Rejected { status: 403, reason }
        }
        (_, Some("THIRD_PARTY_AUTH_ERROR")) | (401, _) => Outcome::KeyRejected,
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
    printable(value.get("reason")?.as_str()?)
}

/// The FCM `errorCode` of the `FcmError` entry and the `status` (for example `NOT_FOUND`) of an error body.
#[cfg(feature = "fcm")]
fn read_fcm_error(body: &[u8]) -> (Option<String>, Option<String>) {
    if body.len() > MAX_BODY_BYTES {
        return (None, None);
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return (None, None);
    };
    let error = value.get("error");
    let status = error
        .and_then(|error| error.get("status")?.as_str())
        .and_then(printable);
    let code = error
        .and_then(|error| error.get("details")?.as_array())
        .into_iter()
        .flatten()
        .filter(|detail| {
            detail
                .get("@type")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|kind| kind.ends_with(".FcmError"))
        })
        .find_map(|detail| printable(detail.get("errorCode")?.as_str()?));
    (code, status)
}

/// Letters, digits and underscores only, at most [`MAX_REASON_CHARS`] of them. The text of an answer is never passed on as is.
#[cfg(any(feature = "apns", feature = "fcm"))]
fn printable(text: &str) -> Option<String> {
    let printable = text
        .chars()
        .take(MAX_REASON_CHARS)
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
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
        Response::new(status, vec![], format!(r#"{{"reason":"{reason}"}}"#).into_bytes())
    }

    #[cfg(feature = "webpush")]
    #[test]
    fn the_table_of_web_push_answers() {
        for status in [200, 201, 202, 204] {
            assert_eq!(classify_webpush(&answer(status)), Outcome::Delivered, "{status}");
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
                Outcome::Rejected { status, reason: None },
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
        assert_eq!(classify_apns(&answer(410)), Outcome::Expired("unregistered"));
        assert_eq!(
            classify_apns(&apns_answer(400, "Unregistered")),
            Outcome::Expired("unregistered")
        );
        assert_eq!(
            classify_apns(&apns_answer(400, "BadDeviceToken")),
            Outcome::Rejected {
                status: 400,
                reason: Some("BadDeviceToken".to_string())
            }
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
            reason: Some(reason), ..
        } = classify_apns(&apns_answer(400, &long.replace('\n', "")))
        else {
            panic!("expected a rejection with a reason");
        };
        assert_eq!(reason.len(), MAX_REASON_CHARS);
        assert!(reason.chars().all(|c| c == 'A'));
    }

    #[cfg(feature = "fcm")]
    fn fcm_answer(status: u16, status_text: &str, code: Option<&str>) -> Response {
        let details = code.map_or_else(String::new, |code| {
            format!(
                r#","details":[{{"@type":"type.googleapis.com/google.rpc.BadRequest"}},{{"@type":"type.googleapis.com/google.firebase.fcm.v1.FcmError","errorCode":"{code}"}}]"#
            )
        });
        Response::new(
            status,
            vec![],
            format!(r#"{{"error":{{"code":{status},"message":"m","status":"{status_text}"{details}}}}}"#)
                .into_bytes(),
        )
    }

    #[cfg(feature = "fcm")]
    #[test]
    fn the_table_of_fcm_answers() {
        let rejected = |status: u16, reason: &str| Outcome::Rejected {
            status,
            reason: Some(reason.to_string()),
        };
        assert_eq!(classify_fcm(&answer(200)), Outcome::Delivered);
        assert_eq!(
            classify_fcm(&Response::new(
                200,
                vec![],
                br#"{"name":"projects/p/messages/1"}"#.to_vec()
            )),
            Outcome::Delivered
        );
        assert_eq!(
            classify_fcm(&fcm_answer(404, "NOT_FOUND", Some("UNREGISTERED"))),
            Outcome::Expired("unregistered")
        );
        for (status, text, code) in [(503, "UNAVAILABLE", "UNAVAILABLE"), (500, "INTERNAL", "INTERNAL")] {
            assert_eq!(
                classify_fcm(&fcm_answer(status, text, Some(code))),
                Outcome::Retry { after: None },
                "{code}"
            );
        }
        assert_eq!(
            classify_fcm(&fcm_answer(429, "RESOURCE_EXHAUSTED", Some("QUOTA_EXCEEDED"))),
            Outcome::Retry {
                after: Some(Duration::from_secs(60))
            }
        );
        assert_eq!(
            classify_fcm(&Response::new(
                429,
                vec![("Retry-After".into(), "7".into())],
                fcm_answer(429, "RESOURCE_EXHAUSTED", Some("QUOTA_EXCEEDED")).body
            )),
            Outcome::Retry {
                after: Some(Duration::from_secs(7))
            }
        );
        assert_eq!(
            classify_fcm(&fcm_answer(
                401,
                "UNAUTHENTICATED",
                Some("THIRD_PARTY_AUTH_ERROR")
            )),
            Outcome::KeyRejected
        );
        assert_eq!(
            classify_fcm(&fcm_answer(400, "INVALID_ARGUMENT", Some("INVALID_ARGUMENT"))),
            rejected(400, "INVALID_ARGUMENT")
        );
        assert_eq!(
            classify_fcm(&fcm_answer(403, "PERMISSION_DENIED", Some("SENDER_ID_MISMATCH"))),
            rejected(403, "SENDER_ID_MISMATCH")
        );
        assert_eq!(
            classify_fcm(&fcm_answer(
                403,
                "PERMISSION_DENIED",
                Some("THIRD_PARTY_PERMISSION_DENIED")
            )),
            rejected(403, "THIRD_PARTY_PERMISSION_DENIED")
        );
        assert_eq!(
            classify_fcm(&fcm_answer(400, "INVALID_ARGUMENT", Some("UNSPECIFIED_ERROR"))),
            rejected(400, "UNSPECIFIED_ERROR")
        );
    }

    #[cfg(feature = "fcm")]
    #[test]
    fn fcm_answers_without_an_error_code_are_read_by_status() {
        assert_eq!(classify_fcm(&answer(401)), Outcome::KeyRejected);
        assert_eq!(
            classify_fcm(&fcm_answer(403, "PERMISSION_DENIED", None)),
            Outcome::Rejected {
                status: 403,
                reason: Some("PERMISSION_DENIED".into())
            }
        );
        assert_eq!(
            classify_fcm(&answer(403)),
            Outcome::Rejected {
                status: 403,
                reason: None
            }
        );
        for status in [429, 500, 502, 503, 599] {
            assert_eq!(
                classify_fcm(&answer(status)),
                Outcome::Retry { after: None },
                "{status}"
            );
        }
        assert_eq!(
            classify_fcm(&Response::new(
                503,
                vec![("Retry-After".into(), "30".into())],
                vec![]
            )),
            Outcome::Retry {
                after: Some(Duration::from_secs(30))
            }
        );
        assert_eq!(
            classify_fcm(&fcm_answer(400, "INVALID_ARGUMENT", None)),
            Outcome::Rejected {
                status: 400,
                reason: Some("INVALID_ARGUMENT".into())
            }
        );
    }

    #[cfg(feature = "fcm")]
    #[test]
    fn a_404_without_unregistered_never_expires_the_token() {
        assert_eq!(
            classify_fcm(&answer(404)),
            Outcome::Rejected {
                status: 404,
                reason: None
            }
        );
        assert_eq!(
            classify_fcm(&fcm_answer(404, "NOT_FOUND", None)),
            Outcome::Rejected {
                status: 404,
                reason: Some("NOT_FOUND".into())
            }
        );
    }

    #[cfg(feature = "fcm")]
    #[test]
    fn a_bad_or_huge_fcm_body_gives_no_reason() {
        let rejected = |body: Vec<u8>| classify_fcm(&Response::new(400, vec![], body));
        let none = Outcome::Rejected {
            status: 400,
            reason: None,
        };
        for body in [
            b"not json".to_vec(),
            b"{}".to_vec(),
            br#"{"error":5}"#.to_vec(),
            br#"{"error":{"details":"x"}}"#.to_vec(),
            br#"{"error":{"details":[{"@type":"x.FcmError","errorCode":7}]}}"#.to_vec(),
            br#"{"error":{"details":[{"errorCode":"UNREGISTERED"}]}}"#.to_vec(),
            format!(r#"{{"error":{{"status":"{}"}}}}"#, "A".repeat(MAX_BODY_BYTES)).into_bytes(),
        ] {
            assert_eq!(rejected(body), none);
        }
        let long = format!(
            r#"{{"error":{{"details":[{{"@type":"t.FcmError","errorCode":"{}<script>"}}]}}}}"#,
            "A".repeat(200)
        );
        let Outcome::Rejected {
            reason: Some(reason), ..
        } = rejected(long.into_bytes())
        else {
            panic!("expected a rejection with a reason");
        };
        assert_eq!(reason.len(), MAX_REASON_CHARS);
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
