/*
 * chrono-push
 * reason.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The names a push service gives for a refusal, read once into enums so a product matches on a type, not on text.

use std::fmt;

/// Why a subscription or device token is gone for good ([`crate::Outcome::Expired`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExpiredReason {
    /// Web Push: the endpoint answered 404 or 410.
    Gone,
    /// APNs and FCM: the token is no longer registered.
    Unregistered,
}

impl ExpiredReason {
    /// A stable short code: `gone` or `unregistered`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::Unregistered => "unregistered",
        }
    }
}

impl fmt::Display for ExpiredReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The `reason` of an APNs error body (Apple's "Handling notification responses from APNs").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ApnsReason {
    /// `BadCertificate`
    BadCertificate,
    /// `BadCertificateEnvironment`
    BadCertificateEnvironment,
    /// `BadCollapseId`
    BadCollapseId,
    /// `BadDeviceToken`: also the answer to a token of the other environment.
    BadDeviceToken,
    /// `BadEnvironmentKeyIdInToken`: the key in the provider token is not for this environment.
    BadEnvironmentKeyIdInToken,
    /// `BadExpirationDate`
    BadExpirationDate,
    /// `BadMessageId`
    BadMessageId,
    /// `BadPath`
    BadPath,
    /// `BadPriority`
    BadPriority,
    /// `BadTopic`
    BadTopic,
    /// `DeviceTokenNotForTopic`
    DeviceTokenNotForTopic,
    /// `DuplicateHeaders`
    DuplicateHeaders,
    /// `ExpiredProviderToken`
    ExpiredProviderToken,
    /// `ExpiredToken`: the device token has expired.
    ExpiredToken,
    /// `Forbidden`
    Forbidden,
    /// `IdleTimeout`
    IdleTimeout,
    /// `InternalServerError`
    InternalServerError,
    /// `InvalidProviderToken`
    InvalidProviderToken,
    /// `InvalidPushType`
    InvalidPushType,
    /// `MethodNotAllowed`
    MethodNotAllowed,
    /// `MissingDeviceToken`
    MissingDeviceToken,
    /// `MissingProviderToken`
    MissingProviderToken,
    /// `MissingTopic`
    MissingTopic,
    /// `PayloadEmpty`
    PayloadEmpty,
    /// `PayloadTooLarge`
    PayloadTooLarge,
    /// `ServiceUnavailable`
    ServiceUnavailable,
    /// `Shutdown`
    Shutdown,
    /// `TooManyProviderTokenUpdates`
    TooManyProviderTokenUpdates,
    /// `TooManyRequests`
    TooManyRequests,
    /// `TopicDisallowed`
    TopicDisallowed,
    /// `UnrelatedKeyIdInToken`: the key id in the provider token is not related to this team or topic.
    UnrelatedKeyIdInToken,
    /// `Unregistered`: the token is gone.
    Unregistered,
    /// A name Apple added after this list, cut to letters, digits and underscores. `from_name` never puts a listed name here.
    Other(String),
}

impl ApnsReason {
    /// Whether a new provider token fixes it: `ExpiredProviderToken` or `InvalidProviderToken`.
    #[must_use]
    pub fn is_provider_token(&self) -> bool {
        matches!(self, Self::ExpiredProviderToken | Self::InvalidProviderToken)
    }

    /// Reads the `reason` text. A name that is not in the list becomes [`ApnsReason::Other`].
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "BadCertificate" => Self::BadCertificate,
            "BadCertificateEnvironment" => Self::BadCertificateEnvironment,
            "BadCollapseId" => Self::BadCollapseId,
            "BadDeviceToken" => Self::BadDeviceToken,
            "BadEnvironmentKeyIdInToken" => Self::BadEnvironmentKeyIdInToken,
            "BadExpirationDate" => Self::BadExpirationDate,
            "BadMessageId" => Self::BadMessageId,
            "BadPath" => Self::BadPath,
            "BadPriority" => Self::BadPriority,
            "BadTopic" => Self::BadTopic,
            "DeviceTokenNotForTopic" => Self::DeviceTokenNotForTopic,
            "DuplicateHeaders" => Self::DuplicateHeaders,
            "ExpiredProviderToken" => Self::ExpiredProviderToken,
            "ExpiredToken" => Self::ExpiredToken,
            "Forbidden" => Self::Forbidden,
            "IdleTimeout" => Self::IdleTimeout,
            "InternalServerError" => Self::InternalServerError,
            "InvalidProviderToken" => Self::InvalidProviderToken,
            "InvalidPushType" => Self::InvalidPushType,
            "MethodNotAllowed" => Self::MethodNotAllowed,
            "MissingDeviceToken" => Self::MissingDeviceToken,
            "MissingProviderToken" => Self::MissingProviderToken,
            "MissingTopic" => Self::MissingTopic,
            "PayloadEmpty" => Self::PayloadEmpty,
            "PayloadTooLarge" => Self::PayloadTooLarge,
            "ServiceUnavailable" => Self::ServiceUnavailable,
            "Shutdown" => Self::Shutdown,
            "TooManyProviderTokenUpdates" => Self::TooManyProviderTokenUpdates,
            "TooManyRequests" => Self::TooManyRequests,
            "TopicDisallowed" => Self::TopicDisallowed,
            "UnrelatedKeyIdInToken" => Self::UnrelatedKeyIdInToken,
            "Unregistered" => Self::Unregistered,
            other => Self::Other(other.to_string()),
        }
    }

    /// The name as Apple writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::BadCertificate => "BadCertificate",
            Self::BadCertificateEnvironment => "BadCertificateEnvironment",
            Self::BadCollapseId => "BadCollapseId",
            Self::BadDeviceToken => "BadDeviceToken",
            Self::BadEnvironmentKeyIdInToken => "BadEnvironmentKeyIdInToken",
            Self::BadExpirationDate => "BadExpirationDate",
            Self::BadMessageId => "BadMessageId",
            Self::BadPath => "BadPath",
            Self::BadPriority => "BadPriority",
            Self::BadTopic => "BadTopic",
            Self::DeviceTokenNotForTopic => "DeviceTokenNotForTopic",
            Self::DuplicateHeaders => "DuplicateHeaders",
            Self::ExpiredProviderToken => "ExpiredProviderToken",
            Self::ExpiredToken => "ExpiredToken",
            Self::Forbidden => "Forbidden",
            Self::IdleTimeout => "IdleTimeout",
            Self::InternalServerError => "InternalServerError",
            Self::InvalidProviderToken => "InvalidProviderToken",
            Self::InvalidPushType => "InvalidPushType",
            Self::MethodNotAllowed => "MethodNotAllowed",
            Self::MissingDeviceToken => "MissingDeviceToken",
            Self::MissingProviderToken => "MissingProviderToken",
            Self::MissingTopic => "MissingTopic",
            Self::PayloadEmpty => "PayloadEmpty",
            Self::PayloadTooLarge => "PayloadTooLarge",
            Self::ServiceUnavailable => "ServiceUnavailable",
            Self::Shutdown => "Shutdown",
            Self::TooManyProviderTokenUpdates => "TooManyProviderTokenUpdates",
            Self::TooManyRequests => "TooManyRequests",
            Self::TopicDisallowed => "TopicDisallowed",
            Self::UnrelatedKeyIdInToken => "UnrelatedKeyIdInToken",
            Self::Unregistered => "Unregistered",
            Self::Other(name) => name,
        }
    }
}

impl fmt::Display for ApnsReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The `errorCode` of the `FcmError` entry of an FCM error body (Firebase "Error codes").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FcmErrorCode {
    /// `UNSPECIFIED_ERROR`
    UnspecifiedError,
    /// `INVALID_ARGUMENT`
    InvalidArgument,
    /// `UNREGISTERED`: the token is gone.
    Unregistered,
    /// `SENDER_ID_MISMATCH`
    SenderIdMismatch,
    /// `QUOTA_EXCEEDED`
    QuotaExceeded,
    /// `UNAVAILABLE`
    Unavailable,
    /// `INTERNAL`
    Internal,
    /// `THIRD_PARTY_AUTH_ERROR`
    ThirdPartyAuthError,
    /// `THIRD_PARTY_PERMISSION_DENIED`
    ThirdPartyPermissionDenied,
    /// A code Google added after this list, cut to letters, digits and underscores. `from_name` never puts a listed code here.
    Other(String),
}

impl FcmErrorCode {
    /// Reads the `errorCode` text. A code that is not in the list becomes [`FcmErrorCode::Other`].
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "UNSPECIFIED_ERROR" => Self::UnspecifiedError,
            "INVALID_ARGUMENT" => Self::InvalidArgument,
            "UNREGISTERED" => Self::Unregistered,
            "SENDER_ID_MISMATCH" => Self::SenderIdMismatch,
            "QUOTA_EXCEEDED" => Self::QuotaExceeded,
            "UNAVAILABLE" => Self::Unavailable,
            "INTERNAL" => Self::Internal,
            "THIRD_PARTY_AUTH_ERROR" => Self::ThirdPartyAuthError,
            "THIRD_PARTY_PERMISSION_DENIED" => Self::ThirdPartyPermissionDenied,
            other => Self::Other(other.to_string()),
        }
    }

    /// The code as Google writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::UnspecifiedError => "UNSPECIFIED_ERROR",
            Self::InvalidArgument => "INVALID_ARGUMENT",
            Self::Unregistered => "UNREGISTERED",
            Self::SenderIdMismatch => "SENDER_ID_MISMATCH",
            Self::QuotaExceeded => "QUOTA_EXCEEDED",
            Self::Unavailable => "UNAVAILABLE",
            Self::Internal => "INTERNAL",
            Self::ThirdPartyAuthError => "THIRD_PARTY_AUTH_ERROR",
            Self::ThirdPartyPermissionDenied => "THIRD_PARTY_PERMISSION_DENIED",
            Self::Other(code) => code,
        }
    }
}

impl fmt::Display for FcmErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a refused request was refused for ([`crate::Outcome::Rejected`]). `Display` gives the service's own name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The `reason` of an APNs body.
    Apns(ApnsReason),
    /// The `errorCode` of an FCM body.
    Fcm(FcmErrorCode),
    /// The `status` text of an FCM body (for example `PERMISSION_DENIED`) when it has no `errorCode`.
    Status(String),
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Apns(reason) => reason.fmt(f),
            Self::Fcm(code) => code.fmt(f),
            Self::Status(text) => f.write_str(text),
        }
    }
}

#[cfg(test)]
mod tests;
