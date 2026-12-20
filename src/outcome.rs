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

#[cfg(feature = "apns")]
use crate::reason::ApnsReason;
#[cfg(feature = "fcm")]
use crate::reason::FcmErrorCode;
use crate::reason::{ExpiredReason, Reason};
use crate::request::Response;
#[cfg(any(feature = "webpush", feature = "apns"))]
use crate::status::GONE;
#[cfg(feature = "webpush")]
use crate::status::NOT_FOUND;
#[cfg(any(feature = "webpush", feature = "fcm"))]
use crate::status::UNAUTHORIZED;
use crate::status::{
    FORBIDDEN, SERVER_ERROR_FIRST, SERVER_ERROR_LAST, SUCCESS_FIRST, SUCCESS_LAST, TOO_MANY_REQUESTS,
};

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
    /// The subscription or device token is gone for good. Delete it.
    Expired(ExpiredReason),
    /// Try again later: 429 or 5xx, or the connection failed. `after` is the `Retry-After` delay if there was one.
    Retry {
        /// The delay the service asked for, when it sent `Retry-After` in seconds.
        after: Option<Duration>,
    },
    /// The service refused our credentials (401 or 403 for Web Push, 403 for APNs, 401 for FCM). Retrying will not help until the key or token is fixed.
    ///
    /// For APNs, make a new provider token only when [`crate::reason::ApnsReason::is_provider_token`] says so; other 403
    /// reasons (`Forbidden`, `BadEnvironmentKeyIdInToken`, ...) repeat with a new token, and making tokens
    /// too often gives `TooManyProviderTokenUpdates`.
    KeyRejected {
        /// The HTTP status.
        status: u16,
        /// The APNs `reason` or the FCM `errorCode` (or `status`), when there is one.
        reason: Option<Reason>,
    },
    /// The request itself was refused. Do not retry the same request.
    Rejected {
        /// The HTTP status.
        status: u16,
        /// The APNs `reason` or the FCM `errorCode` (or `status`), when there is one.
        reason: Option<Reason>,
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
/// | 404, 410 | `Expired(Gone)` |
/// | 429, 5xx | `Retry` with `Retry-After` |
/// | 401, 403 | `KeyRejected` (the VAPID key) |
/// | anything else | `Rejected` |
#[cfg(feature = "webpush")]
#[must_use]
pub fn classify_webpush(response: &Response) -> Outcome {
    match response.status {
        SUCCESS_FIRST..=SUCCESS_LAST => Outcome::Delivered,
        NOT_FOUND | GONE => Outcome::Expired(ExpiredReason::Gone),
        TOO_MANY_REQUESTS | SERVER_ERROR_FIRST..=SERVER_ERROR_LAST => Outcome::Retry {
            after: retry_after(response),
        },
        status @ (UNAUTHORIZED | FORBIDDEN) => Outcome::KeyRejected { status, reason: None },
        status => Outcome::Rejected { status, reason: None },
    }
}

/// The table for APNs (Apple's "Handling notification responses from APNs").
///
/// | Status and `reason` | Outcome |
/// |---|---|
/// | 2xx | `Delivered` |
/// | 410, or any status with `Unregistered` | `Expired(Unregistered)` |
/// | 403 | `KeyRejected` with the `reason` (provider token or key) |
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
    match (response.status, &reason) {
        (SUCCESS_FIRST..=SUCCESS_LAST, _) => Outcome::Delivered,
        (GONE, _) | (_, Some(ApnsReason::Unregistered)) => Outcome::Expired(ExpiredReason::Unregistered),
        (FORBIDDEN, _) => Outcome::KeyRejected {
            status: FORBIDDEN,
            reason: reason.map(Reason::Apns),
        },
        (TOO_MANY_REQUESTS | SERVER_ERROR_FIRST..=SERVER_ERROR_LAST, _) => Outcome::Retry {
            after: retry_after(response),
        },
        (status, _) => Outcome::Rejected {
            status,
            reason: reason.map(Reason::Apns),
        },
    }
}

/// The table for FCM HTTP v1 (Firebase "Error codes").
///
/// The `errorCode` of the `FcmError` entry in `error.details` decides; without one the HTTP status decides.
///
/// | `errorCode` (status) | Outcome |
/// |---|---|
/// | 2xx | `Delivered` |
/// | `UNREGISTERED` (404) | `Expired(Unregistered)` |
/// | `UNAVAILABLE` (503), `INTERNAL` (500) | `Retry` with `Retry-After` |
/// | `QUOTA_EXCEEDED` (429) | `Retry` with `Retry-After`, or 60 seconds when the answer has none |
/// | `THIRD_PARTY_AUTH_ERROR` (401), or a 401 | `KeyRejected` with the code |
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
    let reason = code
        .clone()
        .map(Reason::Fcm)
        .or_else(|| status_text.map(Reason::Status));
    match (response.status, code) {
        (SUCCESS_FIRST..=SUCCESS_LAST, _) => Outcome::Delivered,
        (_, Some(FcmErrorCode::Unregistered)) => Outcome::Expired(ExpiredReason::Unregistered),
        (_, Some(FcmErrorCode::QuotaExceeded)) => Outcome::Retry {
            after: Some(retry_after(response).unwrap_or(QUOTA_RETRY_AFTER)),
        },
        (_, Some(FcmErrorCode::Unavailable | FcmErrorCode::Internal))
        | (TOO_MANY_REQUESTS | SERVER_ERROR_FIRST..=SERVER_ERROR_LAST, _) => Outcome::Retry {
            after: retry_after(response),
        },
        (FORBIDDEN, Some(FcmErrorCode::SenderIdMismatch | FcmErrorCode::ThirdPartyPermissionDenied)) => {
            Outcome::Rejected {
                status: FORBIDDEN,
                reason,
            }
        }
        (status, Some(FcmErrorCode::ThirdPartyAuthError)) | (status @ UNAUTHORIZED, _) => {
            Outcome::KeyRejected { status, reason }
        }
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
fn read_reason(body: &[u8]) -> Option<ApnsReason> {
    if body.len() > MAX_BODY_BYTES {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    printable(value.get("reason")?.as_str()?).map(|name| ApnsReason::from_name(&name))
}

/// The FCM `errorCode` of the `FcmError` entry and the `status` (for example `NOT_FOUND`) of an error body.
#[cfg(feature = "fcm")]
fn read_fcm_error(body: &[u8]) -> (Option<FcmErrorCode>, Option<String>) {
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
        .find_map(|detail| printable(detail.get("errorCode")?.as_str()?))
        .map(|name| FcmErrorCode::from_name(&name));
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

#[cfg(all(test, feature = "fcm"))]
mod fcm_tests;
#[cfg(test)]
mod tests;
