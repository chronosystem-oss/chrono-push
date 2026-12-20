/*
 * chrono-push
 * request.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Putting encryption, VAPID and the Web Push headers together (RFC 8030).

use super::encrypt::encrypt;
use super::key::VapidKey;
use super::subscription::Subscription;
use super::vapid::vapid_header;
use crate::error::Error;
use crate::request::{Method, Request};
use crate::time::UnixTime;

/// The time to live when the product gives none: one day.
const DEFAULT_TTL_SECS: u32 = 24 * 60 * 60;
/// The longest `Topic` header value, in characters.
const MAX_TOPIC_LEN: usize = 32;

/// How soon the push service should deliver (RFC 8030 section 5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Urgency {
    /// Only on Wi-Fi while charging.
    VeryLow,
    /// On Wi-Fi or while charging.
    Low,
    /// Not on a low battery.
    #[default]
    Normal,
    /// Even on a low battery.
    High,
}

impl Urgency {
    /// The header value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VeryLow => "very-low",
            Self::Low => "low",
            Self::Normal => "normal",
            Self::High => "high",
        }
    }
}

/// The per-message headers and the padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// `TTL`: how long the push service keeps the message while the browser is offline. 0 drops it at once.
    pub ttl_secs: u32,
    /// `Urgency`.
    pub urgency: Urgency,
    /// `Topic`: a newer message with the same topic replaces an undelivered one. 1 to 32 characters of `A-Za-z0-9_-`.
    pub topic: Option<String>,
    /// Zero bytes added inside the encrypted body to hide the message length.
    pub padding: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            ttl_secs: DEFAULT_TTL_SECS,
            urgency: Urgency::Normal,
            topic: None,
            padding: 0,
        }
    }
}

/// Builds the `POST` for one subscription: the encrypted body, `Authorization`, `TTL`, `Urgency`, `Content-Encoding` and `Topic`.
///
/// * `vapid_subject` is a `mailto:` or `https:` URI the push service can contact.
/// * `now` is the current time; this crate never reads a clock.
///
/// # Errors
///
/// [`Error::InvalidInput`] when the topic, the VAPID subject or the time is not usable; [`Error::PayloadTooLarge`], [`Error::InvalidKey`] and [`Error::Crypto`] as [`encrypt`](crate::webpush::encrypt) returns them.
pub fn build_request(
    subscription: &Subscription,
    key: &VapidKey,
    vapid_subject: &str,
    message: &[u8],
    options: &Options,
    now: UnixTime,
) -> Result<Request, Error> {
    if let Some(topic) = &options.topic {
        check_topic(topic)?;
    }
    let authorization = vapid_header(key, &subscription.endpoint().origin(), vapid_subject, now)?;
    let body = encrypt(subscription, message, options.padding)?;
    let mut headers = vec![
        ("Authorization".to_string(), authorization),
        ("TTL".to_string(), options.ttl_secs.to_string()),
        ("Urgency".to_string(), options.urgency.as_str().to_string()),
        ("Content-Encoding".to_string(), "aes128gcm".to_string()),
        ("Content-Type".to_string(), "application/octet-stream".to_string()),
    ];
    if let Some(topic) = &options.topic {
        headers.push(("Topic".to_string(), topic.clone()));
    }
    Ok(Request {
        method: Method::Post,
        url: subscription.endpoint().url().to_string(),
        headers,
        body,
    })
}

fn check_topic(topic: &str) -> Result<(), Error> {
    let valid = (1..=MAX_TOPIC_LEN).contains(&topic.len())
        && topic
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidInput(
            "Topic must be 1 to 32 characters of A-Z a-z 0-9 - _",
        ))
    }
}

#[cfg(test)]
mod tests;
