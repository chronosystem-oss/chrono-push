/*
 * chrono-push
 * error.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The error type shared by every module.

use std::fmt;

use crate::policy::PolicyError;

/// Why a request could not be built.
///
/// Messages never contain keys, tokens or endpoint paths.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A key, token or identifier could not be parsed or is not acceptable.
    InvalidKey(&'static str),
    /// An argument is outside what the protocol allows.
    InvalidInput(&'static str),
    /// The crypto library refused an operation.
    Crypto(&'static str),
    /// An answer of a service could not be used, for example a token response without an access token.
    InvalidResponse(&'static str),
    /// A body is larger than the push service accepts.
    PayloadTooLarge {
        /// The largest size that fits, in bytes.
        max: usize,
        /// The size that was given, in bytes.
        actual: usize,
    },
    /// The endpoint is not an allowed push service.
    Policy(PolicyError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey(what) => write!(f, "invalid key: {what}"),
            Self::InvalidInput(what) => write!(f, "invalid input: {what}"),
            Self::Crypto(what) => write!(f, "crypto failure: {what}"),
            Self::InvalidResponse(what) => write!(f, "invalid response: {what}"),
            Self::PayloadTooLarge { max, actual } => {
                write!(f, "payload is {actual} bytes; at most {max} fit")
            }
            Self::Policy(error) => write!(f, "endpoint rejected: {error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Policy(error) => Some(error),
            _ => None,
        }
    }
}

impl From<PolicyError> for Error {
    fn from(error: PolicyError) -> Self {
        Self::Policy(error)
    }
}
