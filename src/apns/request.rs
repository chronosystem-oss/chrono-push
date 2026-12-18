/*
 * chrono-push
 * request.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The `POST /3/device/<token>` request.

use super::environment::Environment;
use crate::error::Error;
use crate::request::{Method, Request, is_header_safe};

/// The largest body this crate builds, in bytes. APNs takes 5120 for `VoIP`; the design keeps one limit.
pub const MAX_PAYLOAD_LEN: usize = 4_096;
const MAX_COLLAPSE_ID_LEN: usize = 64;
const MAX_DEVICE_TOKEN_LEN: usize = 200;

/// `apns-push-type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushType {
    /// A visible notification.
    Alert,
    /// A silent update. Needs [`Priority::PowerConsidering`].
    Background,
    /// A `VoIP` call.
    Voip,
    /// A location update.
    Location,
    /// A watch complication update.
    Complication,
    /// A File Provider change.
    FileProvider,
    /// A device-management command.
    Mdm,
    /// A Live Activity update.
    LiveActivity,
    /// A push-to-talk message.
    PushToTalk,
}

impl PushType {
    /// The header value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Alert => "alert",
            Self::Background => "background",
            Self::Voip => "voip",
            Self::Location => "location",
            Self::Complication => "complication",
            Self::FileProvider => "fileprovider",
            Self::Mdm => "mdm",
            Self::LiveActivity => "liveactivity",
            Self::PushToTalk => "pushtotalk",
        }
    }
}

/// `apns-priority`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// 10: send now.
    Immediate,
    /// 5: send when the device is not saving power.
    PowerConsidering,
    /// 1: send with the lowest priority.
    Low,
}

impl Priority {
    /// The header value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Immediate => "10",
            Self::PowerConsidering => "5",
            Self::Low => "1",
        }
    }
}

/// `apns-expiration`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiration {
    /// 0: try once and do not store.
    Immediately,
    /// Keep trying until this time (unix seconds).
    At(u64),
}

/// One notification: the headers and the JSON body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// `apns-topic`: the app's bundle id (with a suffix for some push types).
    pub topic: String,
    /// `apns-push-type`.
    pub push_type: PushType,
    /// `apns-priority`.
    pub priority: Priority,
    /// `apns-expiration`.
    pub expiration: Expiration,
    /// `apns-collapse-id`: a newer notification with this id replaces an undelivered one. At most 64 bytes.
    pub collapse_id: Option<String>,
    /// The JSON body, for example from [`crate::apns::Payload::to_vec`].
    pub payload: Vec<u8>,
}

impl Notification {
    /// An immediate alert that is not stored when the device is offline. Change the fields for anything else.
    #[must_use]
    pub fn new(topic: &str, payload: Vec<u8>) -> Self {
        Self {
            topic: topic.to_string(),
            push_type: PushType::Alert,
            priority: Priority::Immediate,
            expiration: Expiration::Immediately,
            collapse_id: None,
            payload,
        }
    }
}

/// Builds the request for one device.
///
/// * `device_token` is the hex token the app gave the server.
/// * `provider_token` comes from [`crate::apns::ProviderToken::get`].
///
/// # Errors
///
/// [`Error::InvalidInput`] when the device token, topic or provider token is not usable in the request, the payload is empty, or a background push does not use priority 5; [`Error::PayloadTooLarge`] when the payload is over 4096 bytes.
pub fn build_request(
    device_token: &str,
    environment: Environment,
    provider_token: &str,
    notification: &Notification,
) -> Result<Request, Error> {
    check_device_token(device_token)?;
    if provider_token.is_empty() || !is_header_safe(provider_token) || provider_token.contains(' ') {
        return Err(Error::InvalidInput("provider token is not usable in a header"));
    }
    if !is_header_safe(&notification.topic) {
        return Err(Error::InvalidInput("apns-topic is empty or not header-safe"));
    }
    if notification.push_type == PushType::Background && notification.priority != Priority::PowerConsidering {
        return Err(Error::InvalidInput("a background push must use priority 5"));
    }
    if let Some(collapse_id) = &notification.collapse_id
        && (collapse_id.len() > MAX_COLLAPSE_ID_LEN || !is_header_safe(collapse_id))
    {
        return Err(Error::InvalidInput(
            "apns-collapse-id is empty, longer than 64 bytes or not header-safe",
        ));
    }
    if notification.payload.len() > MAX_PAYLOAD_LEN {
        return Err(Error::PayloadTooLarge {
            max: MAX_PAYLOAD_LEN,
            actual: notification.payload.len(),
        });
    }
    if notification.payload.is_empty() {
        return Err(Error::InvalidInput("payload is empty"));
    }
    let expiration = match notification.expiration {
        Expiration::Immediately => 0,
        Expiration::At(at) => at,
    };
    let mut headers = vec![
        ("authorization".to_string(), format!("bearer {provider_token}")),
        ("apns-topic".to_string(), notification.topic.clone()),
        (
            "apns-push-type".to_string(),
            notification.push_type.as_str().to_string(),
        ),
        (
            "apns-priority".to_string(),
            notification.priority.as_str().to_string(),
        ),
        ("apns-expiration".to_string(), expiration.to_string()),
        ("content-type".to_string(), "application/json".to_string()),
    ];
    if let Some(collapse_id) = &notification.collapse_id {
        headers.push(("apns-collapse-id".to_string(), collapse_id.clone()));
    }
    Ok(Request {
        method: Method::Post,
        url: format!("https://{}/3/device/{device_token}", environment.host()),
        headers,
        body: notification.payload.clone(),
    })
}

/// Hex only, so the token cannot add path segments or a query.
fn check_device_token(token: &str) -> Result<(), Error> {
    if token.is_empty()
        || token.len() > MAX_DEVICE_TOKEN_LEN
        || !token.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(Error::InvalidInput("device token must be 1 to 200 hex digits"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
