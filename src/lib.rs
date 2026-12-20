/*
 * chrono-push
 * lib.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Sans-IO building blocks for sending push notifications.
//!
//! The crate makes the request (method, URL, headers, body) and classifies the answer. It opens no
//! connection and does not depend on an HTTP client or an async runtime, so a product can send through
//! its own egress rules.
//!
//! | Module | What it does |
//! |---|---|
//! | [`webpush`] | VAPID keys and tokens, `aes128gcm` encryption, the Web Push request (feature `webpush`) |
//! | [`apns`] | `.p8` keys, provider tokens, the APNs request (feature `apns`) |
//! | [`fcm`] | Google service account keys, access tokens, the FCM HTTP v1 request (feature `fcm`, off by default) |
//! | [`policy`] | Which push service hosts an endpoint may point at |
//! | [`outcome`] | What an answer means: delivered, expired, retry, key rejected, rejected |
//!
//! Time is always an argument (`now_unix`, in seconds). Secrets are wiped on drop and never appear in `Debug`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(
    not(any(feature = "webpush", feature = "apns", feature = "fcm")),
    allow(dead_code, unused_imports)
)]

// Used by the examples only; the library itself opens no connection.
#[cfg(feature = "reqwest")]
use {reqwest as _, tokio as _};

mod error;
mod jwt;
pub mod outcome;
#[cfg(any(feature = "apns", feature = "fcm"))]
mod pem;
pub mod policy;
mod reason;
mod request;
mod status;
mod time;

#[cfg(feature = "apns")]
pub mod apns;
#[cfg(feature = "fcm")]
pub mod fcm;
#[cfg(feature = "webpush")]
pub mod webpush;

pub use error::Error;
pub use outcome::Outcome;
pub use policy::PolicyError;
pub use reason::{ExpiredReason, Reason};
pub use request::{Method, Request, Response};
pub use time::UnixTime;
