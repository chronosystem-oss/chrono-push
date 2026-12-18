/*
 * chrono-push
 * mod.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! APNs: token-based authentication with a `.p8` key (HTTP/2 API, `/3/device/<token>`) and the request to send.

mod environment;
mod key;
mod payload;
mod request;

pub use environment::Environment;
pub use key::{ApnsKey, MAX_TOKEN_AGE_SECS, ProviderToken, REFRESH_AFTER_SECS};
pub use payload::Payload;
pub use request::{
    Expiration, MAX_PAYLOAD_LEN, MAX_VOIP_PAYLOAD_LEN, Notification, Priority, PushType, build_request,
};

pub use crate::outcome::classify_apns as classify;
