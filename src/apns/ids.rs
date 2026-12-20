/*
 * chrono-push
 * ids.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The identifiers of the Apple developer account that go into the provider token.

use std::fmt;
use std::str::FromStr;

use crate::error::Error;

/// The longest key id or team id accepted. Apple's are 10 characters; the room is for a change on their side.
pub const MAX_IDENTIFIER_LEN: usize = 32;

fn check_identifier(value: &str) -> Result<(), Error> {
    if value.is_empty()
        || value.len() > MAX_IDENTIFIER_LEN
        || !value.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err(Error::InvalidKey(
            "APNs key id and team id are letters and digits",
        ));
    }
    Ok(())
}

macro_rules! identifier {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, PartialEq, Eq, Hash)]
        pub struct $name(String);

        impl $name {
            /// Checks the text once: 1 to [`MAX_IDENTIFIER_LEN`] letters and digits.
            ///
            /// # Errors
            ///
            /// [`Error::InvalidKey`] when the text is empty, too long or not letters and digits.
            pub fn new(value: &str) -> Result<Self, Error> {
                check_identifier(value)?;
                Ok(Self(value.to_string()))
            }

            /// The identifier as Apple shows it.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl FromStr for $name {
            type Err = Error;

            fn from_str(value: &str) -> Result<Self, Error> {
                Self::new(value)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }
    };
}

identifier! {
    /// The key identifier of the `.p8` key (the `kid` of the provider token). Not a secret.
    KeyId
}

identifier! {
    /// The team identifier of the developer account (the `iss` of the provider token). Not a secret.
    TeamId
}

#[cfg(test)]
mod tests;
