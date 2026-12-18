/*
 * chrono-push
 * payload.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The JSON body of a notification.

use serde_json::{Map, Value, json};

use crate::error::Error;

/// A builder for the `aps` dictionary and the app's own keys. Pass [`Payload::to_vec`] to [`crate::apns::Notification::new`].
///
/// Prefer localization keys ([`Payload::alert_loc_keys`]): the device then writes the text in its own language.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Payload {
    title: Option<String>,
    body: Option<String>,
    title_loc_key: Option<String>,
    body_loc_key: Option<String>,
    badge: Option<u32>,
    sound: Option<String>,
    thread_id: Option<String>,
    content_available: bool,
    custom: Vec<(String, Value)>,
}

impl Payload {
    /// An empty payload.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A title and body written out as text.
    #[must_use]
    pub fn alert_text(mut self, title: &str, body: &str) -> Self {
        self.title = Some(title.to_string());
        self.body = Some(body.to_string());
        self
    }

    /// A title and body the app looks up by key (`title-loc-key` and `loc-key`).
    #[must_use]
    pub fn alert_loc_keys(mut self, title_loc_key: &str, body_loc_key: &str) -> Self {
        self.title_loc_key = Some(title_loc_key.to_string());
        self.body_loc_key = Some(body_loc_key.to_string());
        self
    }

    /// The number on the app icon.
    #[must_use]
    pub fn badge(mut self, badge: u32) -> Self {
        self.badge = Some(badge);
        self
    }

    /// A sound file name, or `default`.
    #[must_use]
    pub fn sound(mut self, sound: &str) -> Self {
        self.sound = Some(sound.to_string());
        self
    }

    /// Groups notifications in the notification center.
    #[must_use]
    pub fn thread_id(mut self, thread_id: &str) -> Self {
        self.thread_id = Some(thread_id.to_string());
        self
    }

    /// `content-available: 1`, for a background push.
    #[must_use]
    pub fn content_available(mut self) -> Self {
        self.content_available = true;
        self
    }

    /// A key of the app's own, next to `aps`. The name `aps` is reserved and refused by [`Payload::to_vec`].
    #[must_use]
    pub fn custom(mut self, name: &str, value: Value) -> Self {
        self.custom.push((name.to_string(), value));
        self
    }

    /// The JSON bytes.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when a custom key is empty or reserved by APNs, or the payload is not valid JSON.
    pub fn to_vec(&self) -> Result<Vec<u8>, Error> {
        let mut aps = Map::new();
        let mut alert = Map::new();
        for (name, value) in [
            ("title", &self.title),
            ("body", &self.body),
            ("title-loc-key", &self.title_loc_key),
            ("loc-key", &self.body_loc_key),
        ] {
            if let Some(value) = value {
                alert.insert(name.to_string(), json!(value));
            }
        }
        if !alert.is_empty() {
            aps.insert("alert".into(), Value::Object(alert));
        }
        if let Some(badge) = self.badge {
            aps.insert("badge".into(), json!(badge));
        }
        if let Some(sound) = &self.sound {
            aps.insert("sound".into(), json!(sound));
        }
        if let Some(thread_id) = &self.thread_id {
            aps.insert("thread-id".into(), json!(thread_id));
        }
        if self.content_available {
            aps.insert("content-available".into(), json!(1));
        }
        let mut root = Map::new();
        root.insert("aps".into(), Value::Object(aps));
        for (name, value) in &self.custom {
            if name == "aps" || name.is_empty() {
                return Err(Error::InvalidInput("custom payload key is reserved or empty"));
            }
            root.insert(name.clone(), value.clone());
        }
        serde_json::to_vec(&Value::Object(root)).map_err(|_| Error::InvalidInput("payload is not valid JSON"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json_of(payload: &Payload) -> Value {
        serde_json::from_slice(&payload.to_vec().unwrap()).unwrap()
    }

    #[test]
    fn the_shape_ginai_sends_loc_keys_badge_sound_thread_and_custom_pairs() {
        let payload = Payload::new()
            .alert_loc_keys("t.key", "b.key")
            .badge(3)
            .sound("default")
            .thread_id("answers")
            .custom("k", json!("answer"))
            .custom("t", json!("th-1"));
        let value = json_of(&payload);
        assert_eq!(value["k"], "answer");
        assert_eq!(value["t"], "th-1");
        assert_eq!(value["aps"]["badge"], 3);
        assert_eq!(value["aps"]["sound"], "default");
        assert_eq!(value["aps"]["alert"]["loc-key"], "b.key");
        assert_eq!(value["aps"]["alert"]["title-loc-key"], "t.key");
        assert_eq!(value["aps"]["thread-id"], "answers");
        assert!(value["aps"]["alert"].get("body").is_none());
    }

    #[test]
    fn plain_text_alerts_and_background_pushes() {
        let text = json_of(&Payload::new().alert_text("Hi", "There"));
        assert_eq!(text["aps"]["alert"], json!({ "title": "Hi", "body": "There" }));
        let background = json_of(&Payload::new().content_available());
        assert_eq!(background, json!({ "aps": { "content-available": 1 } }));
        assert_eq!(json_of(&Payload::new()), json!({ "aps": {} }));
    }

    #[test]
    fn the_aps_key_cannot_be_replaced_by_custom_data() {
        assert!(Payload::new().custom("aps", json!({})).to_vec().is_err());
        assert!(Payload::new().custom("", json!(1)).to_vec().is_err());
    }
}
