/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use super::*;

pub(super) fn answer(status: u16) -> Response {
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
            Outcome::Expired(ExpiredReason::Gone),
            "{status}"
        );
    }
    for status in [401, 403] {
        assert_eq!(
            classify_webpush(&answer(status)),
            Outcome::KeyRejected { status, reason: None },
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
        Outcome::Expired(ExpiredReason::Gone)
    );
}

#[cfg(feature = "apns")]
#[test]
fn the_table_of_apns_answers() {
    assert_eq!(classify_apns(&answer(200)), Outcome::Delivered);
    assert_eq!(
        classify_apns(&apns_answer(410, "Unregistered")),
        Outcome::Expired(ExpiredReason::Unregistered)
    );
    assert_eq!(
        classify_apns(&answer(410)),
        Outcome::Expired(ExpiredReason::Unregistered)
    );
    assert_eq!(
        classify_apns(&apns_answer(400, "Unregistered")),
        Outcome::Expired(ExpiredReason::Unregistered)
    );
    assert_eq!(
        classify_apns(&apns_answer(400, "BadDeviceToken")),
        Outcome::Rejected {
            status: 400,
            reason: Some(Reason::Apns(ApnsReason::BadDeviceToken))
        }
    );
    assert_eq!(
        classify_apns(&apns_answer(403, "InvalidProviderToken")),
        Outcome::KeyRejected {
            status: 403,
            reason: Some(Reason::Apns(ApnsReason::InvalidProviderToken))
        }
    );
    assert_eq!(
        classify_apns(&answer(403)),
        Outcome::KeyRejected {
            status: 403,
            reason: None
        }
    );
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
            reason: Some(Reason::Apns(ApnsReason::PayloadEmpty))
        }
    );
    assert_eq!(
        classify_apns(&apns_answer(413, "PayloadTooLarge")),
        Outcome::Rejected {
            status: 413,
            reason: Some(Reason::Apns(ApnsReason::PayloadTooLarge))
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
    assert_eq!(reason.to_string().len(), MAX_REASON_CHARS);
    assert!(reason.to_string().chars().all(|c| c == 'A'));
}

#[test]
fn a_failed_connection_is_a_retry() {
    let outcome = Outcome::transport_failure();
    assert_eq!(outcome, Outcome::Retry { after: None });
    assert!(outcome.is_retryable());
    assert!(
        !Outcome::KeyRejected {
            status: 403,
            reason: None
        }
        .is_retryable()
    );
    assert!(!Outcome::Expired(ExpiredReason::Gone).is_retryable());
}

#[cfg(feature = "apns")]
#[test]
fn only_provider_token_reasons_ask_for_a_new_provider_token() {
    for name in ["ExpiredProviderToken", "InvalidProviderToken"] {
        assert!(ApnsReason::from_name(name).is_provider_token(), "{name}");
    }
    for name in [
        "Forbidden",
        "BadEnvironmentKeyIdInToken",
        "UnrelatedKeyIdInToken",
        "BadCertificate",
        "MissingProviderToken",
        "TooManyProviderTokenUpdates",
    ] {
        assert!(!ApnsReason::from_name(name).is_provider_token(), "{name}");
    }
    assert_eq!(
        classify_apns(&apns_answer(403, "Forbidden")),
        Outcome::KeyRejected {
            status: 403,
            reason: Some(Reason::Apns(ApnsReason::Forbidden))
        }
    );
}
