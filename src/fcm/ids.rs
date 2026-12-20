/*
 * chrono-push
 * ids.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The Firebase project id and the registration token of an Android app instance.

use std::fmt;
use std::str::FromStr;

use crate::error::Error;

/// The longest project id accepted, in bytes.
pub const MAX_PROJECT_ID_LEN: usize = 256;
/// The longest registration token accepted, in bytes.
pub const MAX_REGISTRATION_TOKEN_LEN: usize = 4_096;

/// A Firebase project id: 1 to 256 letters, digits and hyphens, so it cannot add path segments to the request URL. Not a secret.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct ProjectId(String);

impl ProjectId {
    /// Checks the text once.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the text is empty, longer than 256 bytes or not letters, digits and hyphens.
    pub fn new(value: &str) -> Result<Self, Error> {
        let usable = !value.is_empty()
            && value.len() <= MAX_PROJECT_ID_LEN
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if !usable {
            return Err(Error::InvalidInput("project id is letters, digits and hyphens"));
        }
        Ok(Self(value.to_string()))
    }

    /// The project id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ProjectId {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Error> {
        Self::new(value)
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ProjectId({})", self.0)
    }
}

/// The registration token the Android app gives the server: 1 to 4096 printable ASCII characters.
///
/// `Debug` hides it; `Display` writes it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RegistrationToken(String);

impl RegistrationToken {
    /// Checks the text once.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the text is empty, longer than 4096 bytes or not printable ASCII.
    pub fn new(value: &str) -> Result<Self, Error> {
        if value.is_empty()
            || value.len() > MAX_REGISTRATION_TOKEN_LEN
            || !value.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(Error::InvalidInput(
                "registration token is empty or not printable ASCII",
            ));
        }
        Ok(Self(value.to_string()))
    }

    /// The token text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for RegistrationToken {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Error> {
        Self::new(value)
    }
}

impl fmt::Display for RegistrationToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for RegistrationToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RegistrationToken([REDACTED])")
    }
}

#[cfg(test)]
mod tests;
