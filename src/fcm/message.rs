/*
 * chrono-push
 * message.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The message of FCM HTTP v1 for one registration token.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::error::Error;

/// The largest data and notification text of a message, in bytes (FCM refuses more with `INVALID_ARGUMENT`).
pub const MAX_PAYLOAD_LEN: usize = 4_096;
/// The longest time FCM keeps a message for an offline device: four weeks, in seconds.
pub const MAX_TTL_SECS: u32 = 2_419_200;

/// `android.priority`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// `NORMAL`: delivered with consideration of the battery; may wait while the device dozes.
    Normal,
    /// `HIGH`: delivered at once and may wake the device. Use it for a call.
    High,
}

impl Priority {
    /// The JSON value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "NORMAL",
            Self::High => "HIGH",
        }
    }
}

/// The `notification` of a message: the system shows it without the app running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// The title.
    pub title: String,
    /// The text.
    pub body: String,
}

impl Notification {
    /// A notification with a title and a text.
    #[must_use]
    pub fn new(title: &str, body: &str) -> Self {
        Self {
            title: title.to_string(),
            body: body.to_string(),
        }
    }
}

/// One message: data for the app, or a notification for the system, or both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Message {
    /// `data`: string keys and values for the app. Not the reserved keys `from`, `message_type`, `gcm`, `google.*` and `gcm.*`.
    pub data: BTreeMap<String, String>,
    /// `notification`.
    pub notification: Option<Notification>,
    /// `android.priority`. Left out when `None`, so FCM chooses.
    pub priority: Option<Priority>,
    /// `android.ttl` in seconds, at most [`MAX_TTL_SECS`]. 0 means try once and do not store. Left out when `None`.
    pub ttl_secs: Option<u32>,
    /// `android.collapse_key`: a newer message with this key replaces an undelivered one.
    pub collapse_key: Option<String>,
    /// `android.notification.channel_id` (Android 8 and later): the notification channel the app created for this kind of notification.
    /// Only valid together with `notification`; not empty. Without it FCM uses the channel of the app manifest.
    pub channel_id: Option<String>,
}

impl Message {
    /// Data only, with the default priority.
    #[must_use]
    pub fn data<I: IntoIterator<Item = (String, String)>>(data: I) -> Self {
        Self {
            data: data.into_iter().collect(),
            ..Self::default()
        }
    }

    /// An incoming call: data only, priority `HIGH` and a time to live of 0, so a call that cannot reach the device is dropped and does not ring late.
    ///
    /// Android lowers the priority of high priority messages that do not end in a notification the user can
    /// see. The app must show a full-screen incoming call notification when this message arrives.
    #[must_use]
    pub fn call<I: IntoIterator<Item = (String, String)>>(data: I) -> Self {
        Self {
            priority: Some(Priority::High),
            ttl_secs: Some(0),
            ..Self::data(data)
        }
    }

    /// A notification only, with the default priority.
    #[must_use]
    pub fn notification(title: &str, body: &str) -> Self {
        Self {
            notification: Some(Notification::new(title, body)),
            ..Self::default()
        }
    }

    /// Sets the notification channel ([`Message::channel_id`]). The message needs a notification part, or building the request fails.
    #[must_use]
    pub fn channel_id(mut self, channel_id: &str) -> Self {
        self.channel_id = Some(channel_id.to_string());
        self
    }

    /// The JSON of the `message` object without its `token`, after the checks.
    pub(super) fn to_json(&self) -> Result<Map<String, Value>, Error> {
        if self.data.is_empty() && self.notification.is_none() {
            return Err(Error::InvalidInput("a message needs data or a notification"));
        }
        let mut size = 0;
        for (key, value) in &self.data {
            if !is_allowed_data_key(key) {
                return Err(Error::InvalidInput(
                    "a data key is empty or reserved (from, message_type, gcm, google.*, gcm.*)",
                ));
            }
            size += key.len() + value.len();
        }
        let mut message = Map::new();
        if !self.data.is_empty() {
            message.insert("data".to_string(), json!(self.data));
        }
        if let Some(notification) = &self.notification {
            if notification.title.is_empty() && notification.body.is_empty() {
                return Err(Error::InvalidInput("a notification needs a title or a body"));
            }
            size += notification.title.len() + notification.body.len();
            // An empty field is left out: Android would show an empty title line.
            let mut fields = Map::new();
            for (name, value) in [("title", &notification.title), ("body", &notification.body)] {
                if !value.is_empty() {
                    fields.insert(name.to_string(), Value::String(value.clone()));
                }
            }
            message.insert("notification".to_string(), Value::Object(fields));
        }
        if size > MAX_PAYLOAD_LEN {
            return Err(Error::PayloadTooLarge {
                max: MAX_PAYLOAD_LEN,
                actual: size,
            });
        }
        if let Some(android) = self.android()? {
            message.insert("android".to_string(), android);
        }
        Ok(message)
    }

    fn android(&self) -> Result<Option<Value>, Error> {
        let mut android = Map::new();
        if let Some(priority) = self.priority {
            android.insert("priority".to_string(), json!(priority.as_str()));
        }
        if let Some(ttl) = self.ttl_secs {
            if ttl > MAX_TTL_SECS {
                return Err(Error::InvalidInput("ttl is more than four weeks"));
            }
            android.insert("ttl".to_string(), json!(format!("{ttl}s")));
        }
        if let Some(key) = &self.collapse_key {
            if key.is_empty() {
                return Err(Error::InvalidInput("collapse_key is empty"));
            }
            android.insert("collapse_key".to_string(), json!(key));
        }
        if let Some(channel_id) = &self.channel_id {
            if channel_id.is_empty() {
                return Err(Error::InvalidInput("channel_id is empty"));
            }
            if self.notification.is_none() {
                return Err(Error::InvalidInput("channel_id needs a notification"));
            }
            android.insert("notification".to_string(), json!({ "channel_id": channel_id }));
        }
        Ok((!android.is_empty()).then_some(Value::Object(android)))
    }
}

fn is_allowed_data_key(key: &str) -> bool {
    !key.is_empty()
        && key != "from"
        && key != "message_type"
        && !key.starts_with("google.")
        && key != "gcm"
        && !key.starts_with("gcm.")
}

#[cfg(test)]
mod tests;
