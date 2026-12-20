/*
 * chrono-push
 * topic.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The `apns-topic`: the app's bundle id, with the suffix of the push type.

use std::fmt;
use std::str::FromStr;

use super::request::PushType;
use crate::error::Error;
use crate::request::is_header_safe;

/// An `apns-topic`. It is a header value, so it is checked once to be header-safe (visible ASCII or a space).
///
/// [`Topic::for_push_type`] adds the suffix of the push type (`.voip` for `VoIP`);
/// [`crate::apns::build_request`] checks that the topic of a notification ends with the suffix of its push type.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Topic(String);

impl Topic {
    /// A topic written out in full, for example `com.example.app` or `com.example.app.voip`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the text is empty or not header-safe.
    pub fn new(value: &str) -> Result<Self, Error> {
        if !is_header_safe(value) {
            return Err(Error::InvalidInput("apns-topic is empty or not header-safe"));
        }
        Ok(Self(value.to_string()))
    }

    /// The bundle id with the suffix of `push_type`. `Alert`, `Background` and `Mdm` have no suffix.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the bundle id is empty or not header-safe.
    pub fn for_push_type(bundle_id: &str, push_type: PushType) -> Result<Self, Error> {
        if bundle_id.is_empty() {
            return Err(Error::InvalidInput("apns-topic is empty or not header-safe"));
        }
        Self::new(&format!("{bundle_id}{}", push_type.topic_suffix().unwrap_or("")))
    }

    /// The topic text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Checks that the topic is the bundle id plus the suffix of `push_type`; a bare bundle id would make APNs drop or refuse the push.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the push type needs a suffix and the topic does not end with it, or the bundle id before it is empty.
    pub fn check_push_type(&self, push_type: PushType) -> Result<(), Error> {
        let Some(suffix) = push_type.topic_suffix() else {
            return Ok(());
        };
        if self.0.strip_suffix(suffix).is_none_or(str::is_empty) {
            return Err(Error::InvalidInput(
                "apns-topic must be the bundle id plus the suffix of the push type (for example .voip)",
            ));
        }
        Ok(())
    }
}

impl FromStr for Topic {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Error> {
        Self::new(value)
    }
}

impl fmt::Display for Topic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Topic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Topic({})", self.0)
    }
}

#[cfg(test)]
mod tests;
