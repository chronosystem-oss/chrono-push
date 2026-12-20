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
fn seconds_move_the_time_and_stop_at_the_ends() {
    let now = UnixTime::new(1_800_000_000);
    assert_eq!((now + 60).as_secs(), 1_800_000_060);
    assert_eq!((now - 60).as_secs(), 1_799_999_940);
    assert_eq!(UnixTime::new(i64::MAX) + 1, UnixTime::new(i64::MAX));
    assert_eq!(UnixTime::new(i64::MIN) - 1, UnixTime::new(i64::MIN));
    assert_eq!(now.checked_add_secs(1), Some(now + 1));
    assert_eq!(UnixTime::new(i64::MAX).checked_add_secs(1), None);
}

#[test]
fn the_distance_between_two_times_is_in_seconds() {
    let first = UnixTime::new(100);
    let second = UnixTime::new(130);
    assert_eq!(second - first, 30);
    assert_eq!(first - second, -30);
    assert!(first < second);
    assert_eq!(UnixTime::from(7).to_string(), "7");
}
