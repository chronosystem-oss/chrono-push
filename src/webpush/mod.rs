/*
 * chrono-push
 * mod.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Web Push: VAPID keys and tokens (RFC 8292), `aes128gcm` encryption (RFC 8291) and the request to send.

mod encrypt;
mod key;
mod request;
mod subscription;
mod vapid;

pub use encrypt::{HEADER_LEN, MAX_PLAINTEXT_LEN, RECORD_SIZE, encrypt};
pub use key::VapidKey;
pub use request::{Options, Urgency, build_request};
pub use subscription::{Subscription, check_p256_point};
pub use vapid::{MAX_VAPID_LIFETIME_SECS, vapid_header};

pub use crate::outcome::classify_webpush as classify;
