/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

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
            Outcome::Expired(ExpiredReason::Gone),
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
    let rejected = |status: u16, code: FcmErrorCode| Outcome::Rejected {
        status,
        reason: Some(Reason::Fcm(code)),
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
        Outcome::Expired(ExpiredReason::Unregistered)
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
        rejected(400, FcmErrorCode::InvalidArgument)
    );
    assert_eq!(
        classify_fcm(&fcm_answer(403, "PERMISSION_DENIED", Some("SENDER_ID_MISMATCH"))),
        rejected(403, FcmErrorCode::SenderIdMismatch)
    );
    assert_eq!(
        classify_fcm(&fcm_answer(
            403,
            "PERMISSION_DENIED",
            Some("THIRD_PARTY_PERMISSION_DENIED")
        )),
        rejected(403, FcmErrorCode::ThirdPartyPermissionDenied)
    );
    assert_eq!(
        classify_fcm(&fcm_answer(400, "INVALID_ARGUMENT", Some("UNSPECIFIED_ERROR"))),
        rejected(400, FcmErrorCode::UnspecifiedError)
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
            reason: Some(Reason::Status("PERMISSION_DENIED".into()))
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
            reason: Some(Reason::Status("INVALID_ARGUMENT".into()))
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
            reason: Some(Reason::Status("NOT_FOUND".into()))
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
    assert_eq!(reason.to_string().len(), MAX_REASON_CHARS);
}

#[test]
fn a_failed_connection_is_a_retry() {
    let outcome = Outcome::transport_failure();
    assert_eq!(outcome, Outcome::Retry { after: None });
    assert!(outcome.is_retryable());
    assert!(!Outcome::KeyRejected.is_retryable());
    assert!(!Outcome::Expired(ExpiredReason::Gone).is_retryable());
}
