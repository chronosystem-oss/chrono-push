/*
 * chrono-push
 * status.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The HTTP statuses the answer tables are written in.

/// The first status of a success (2xx).
pub(crate) const SUCCESS_FIRST: u16 = 200;
/// The last status of a success (2xx).
pub(crate) const SUCCESS_LAST: u16 = 299;
/// 401.
#[cfg(any(feature = "webpush", feature = "fcm"))]
pub(crate) const UNAUTHORIZED: u16 = 401;
/// 403.
pub(crate) const FORBIDDEN: u16 = 403;
/// 404.
#[cfg(feature = "webpush")]
pub(crate) const NOT_FOUND: u16 = 404;
/// 410.
#[cfg(any(feature = "webpush", feature = "apns"))]
pub(crate) const GONE: u16 = 410;
/// 429.
pub(crate) const TOO_MANY_REQUESTS: u16 = 429;
/// The first status of a server error (5xx).
pub(crate) const SERVER_ERROR_FIRST: u16 = 500;
/// The last status of a server error (5xx).
pub(crate) const SERVER_ERROR_LAST: u16 = 599;
