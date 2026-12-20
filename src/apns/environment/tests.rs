/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

use super::*;

#[test]
fn each_environment_has_its_own_host() {
    assert_eq!(Environment::Production.host(), "api.push.apple.com");
    assert_eq!(Environment::Sandbox.host(), "api.sandbox.push.apple.com");
}
