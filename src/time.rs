/*
 * chrono-push
 * time.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! A point in time as unix seconds. The crate reads no clock: the product passes the time in.

use std::fmt;
use std::ops::{Add, Sub};

/// Seconds since 1970-01-01 00:00:00 UTC.
///
/// `UnixTime + i64` and `UnixTime - i64` move the time by seconds and stop at the ends of `i64`;
/// `UnixTime - UnixTime` is the distance in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnixTime(i64);

impl UnixTime {
    /// The time `secs` seconds after the epoch.
    #[must_use]
    pub const fn new(secs: i64) -> Self {
        Self(secs)
    }

    /// The seconds since the epoch.
    #[must_use]
    pub const fn as_secs(self) -> i64 {
        self.0
    }

    /// This time `secs` seconds later, or `None` when it does not fit.
    #[must_use]
    pub const fn checked_add_secs(self, secs: i64) -> Option<Self> {
        match self.0.checked_add(secs) {
            Some(total) => Some(Self(total)),
            None => None,
        }
    }
}

impl From<i64> for UnixTime {
    fn from(secs: i64) -> Self {
        Self(secs)
    }
}

impl fmt::Display for UnixTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Add<i64> for UnixTime {
    type Output = Self;

    fn add(self, secs: i64) -> Self {
        Self(self.0.saturating_add(secs))
    }
}

impl Sub<i64> for UnixTime {
    type Output = Self;

    fn sub(self, secs: i64) -> Self {
        Self(self.0.saturating_sub(secs))
    }
}

impl Sub for UnixTime {
    type Output = i64;

    fn sub(self, earlier: Self) -> i64 {
        self.0.saturating_sub(earlier.0)
    }
}

#[cfg(test)]
mod tests;
