/*
 * chrono-push
 * environment.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Which APNs server a device token belongs to.

/// The server for a device token. A token from a development build only works on the sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// `api.push.apple.com`
    Production,
    /// `api.sandbox.push.apple.com`
    Sandbox,
}

impl Environment {
    /// The host name. Port 443 is used.
    #[must_use]
    pub fn host(self) -> &'static str {
        match self {
            Self::Production => "api.push.apple.com",
            Self::Sandbox => "api.sandbox.push.apple.com",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_environment_has_its_own_host() {
        assert_eq!(Environment::Production.host(), "api.push.apple.com");
        assert_eq!(Environment::Sandbox.host(), "api.sandbox.push.apple.com");
    }
}
