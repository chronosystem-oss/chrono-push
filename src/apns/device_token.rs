/*
 * chrono-push
 * device_token.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The hex device token an app gives the server.

use std::fmt;
use std::str::FromStr;

use crate::error::Error;

/// The longest device token accepted, in hex digits.
pub const MAX_DEVICE_TOKEN_LEN: usize = 200;

/// A device token: 1 to 200 hex digits, so it cannot add path segments or a query to the request URL.
///
/// `Debug` hides it, like [`crate::Request`] does; `Display` writes it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct DeviceToken(String);

impl DeviceToken {
    /// Checks the text once.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the text is empty, longer than 200 bytes or not hex digits.
    pub fn new(value: &str) -> Result<Self, Error> {
        if value.is_empty()
            || value.len() > MAX_DEVICE_TOKEN_LEN
            || !value.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(Error::InvalidInput("device token must be 1 to 200 hex digits"));
        }
        Ok(Self(value.to_string()))
    }

    /// The hex text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for DeviceToken {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Error> {
        Self::new(value)
    }
}

impl fmt::Display for DeviceToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for DeviceToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceToken([REDACTED])")
    }
}

#[cfg(test)]
mod tests;
