/*
 * chrono-push
 * mod.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! FCM (Android): a Google service account key, the OAuth 2.0 access token made from it, and the HTTP v1 `messages:send` request.
//!
//! The exchange is sans-IO like the rest of the crate. [`build_token_request`] gives the request for
//! `https://oauth2.googleapis.com/token`; the product sends it and hands the answer to
//! [`parse_token_response`]; [`TokenCache`] tells when the token must be fetched again.

mod ids;
mod key;
mod message;
mod request;
mod token;

#[cfg(test)]
mod testing;

pub use ids::{MAX_PROJECT_ID_LEN, MAX_REGISTRATION_TOKEN_LEN, ProjectId, RegistrationToken};
pub use key::{ASSERTION_LIFETIME_SECS, SCOPE, ServiceAccountKey, TOKEN_URI};
pub use message::{MAX_PAYLOAD_LEN, MAX_TTL_SECS, Message, Notification, Priority};
pub use request::build_request;
pub use token::{AccessToken, REFRESH_MARGIN_SECS, TokenCache, build_token_request, parse_token_response};

pub use crate::outcome::classify_fcm as classify;
pub use crate::reason::FcmErrorCode;
