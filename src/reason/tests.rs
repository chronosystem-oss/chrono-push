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
fn every_apns_name_reads_back_to_itself() {
    for name in [
        "BadCertificate",
        "BadCertificateEnvironment",
        "BadCollapseId",
        "BadDeviceToken",
        "BadEnvironmentKeyIdInToken",
        "BadExpirationDate",
        "BadMessageId",
        "BadPath",
        "BadPriority",
        "BadTopic",
        "DeviceTokenNotForTopic",
        "DuplicateHeaders",
        "ExpiredProviderToken",
        "ExpiredToken",
        "Forbidden",
        "IdleTimeout",
        "InternalServerError",
        "InvalidProviderToken",
        "InvalidPushType",
        "MethodNotAllowed",
        "MissingDeviceToken",
        "MissingProviderToken",
        "MissingTopic",
        "PayloadEmpty",
        "PayloadTooLarge",
        "ServiceUnavailable",
        "Shutdown",
        "TooManyProviderTokenUpdates",
        "TooManyRequests",
        "TopicDisallowed",
        "UnrelatedKeyIdInToken",
        "Unregistered",
    ] {
        let reason = ApnsReason::from_name(name);
        assert!(!matches!(reason, ApnsReason::Other(_)), "{name}");
        assert_eq!(reason.as_str(), name);
        assert_eq!(reason.to_string(), name);
    }
}

#[test]
fn every_fcm_code_reads_back_to_itself() {
    for name in [
        "UNSPECIFIED_ERROR",
        "INVALID_ARGUMENT",
        "UNREGISTERED",
        "SENDER_ID_MISMATCH",
        "QUOTA_EXCEEDED",
        "UNAVAILABLE",
        "INTERNAL",
        "THIRD_PARTY_AUTH_ERROR",
        "THIRD_PARTY_PERMISSION_DENIED",
    ] {
        let code = FcmErrorCode::from_name(name);
        assert!(!matches!(code, FcmErrorCode::Other(_)), "{name}");
        assert_eq!(code.as_str(), name);
    }
}

#[test]
fn a_name_that_is_not_in_the_list_is_kept_as_other() {
    assert_eq!(
        ApnsReason::from_name("NewAppleReason"),
        ApnsReason::Other("NewAppleReason".to_string())
    );
    assert_eq!(
        ApnsReason::from_name("NewAppleReason").to_string(),
        "NewAppleReason"
    );
    assert_eq!(
        FcmErrorCode::from_name("NEW_CODE"),
        FcmErrorCode::Other("NEW_CODE".to_string())
    );
    assert_eq!(Reason::Status("NOT_FOUND".into()).to_string(), "NOT_FOUND");
    assert_eq!(Reason::Fcm(FcmErrorCode::Internal).to_string(), "INTERNAL");
    assert_eq!(Reason::Apns(ApnsReason::BadTopic).to_string(), "BadTopic");
}

#[test]
fn an_expired_reason_has_a_stable_short_code() {
    assert_eq!(ExpiredReason::Gone.to_string(), "gone");
    assert_eq!(ExpiredReason::Unregistered.as_str(), "unregistered");
}
