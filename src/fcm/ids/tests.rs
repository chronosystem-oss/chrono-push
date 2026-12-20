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
fn a_project_id_cannot_change_the_path() {
    for project in [
        "",
        "a/b",
        "a?b=1",
        "a#b",
        "a b",
        "..",
        "a%2fb",
        "a:b",
        &"a".repeat(MAX_PROJECT_ID_LEN + 1),
    ] {
        assert!(
            matches!(ProjectId::new(project), Err(Error::InvalidInput(_))),
            "{project:?}"
        );
    }
    for project in ["demo-project-1", "A", &"a".repeat(MAX_PROJECT_ID_LEN)] {
        assert_eq!(project.parse::<ProjectId>().unwrap().as_str(), project);
    }
    assert_eq!(
        format!("{:?}", ProjectId::new("demo-1").unwrap()),
        "ProjectId(demo-1)"
    );
}

#[test]
fn a_registration_token_must_be_printable_ascii() {
    let too_long = "a".repeat(MAX_REGISTRATION_TOKEN_LEN + 1);
    for token in ["", "a b", "a\nb", "caf\u{e9}", too_long.as_str()] {
        assert!(
            matches!(RegistrationToken::new(token), Err(Error::InvalidInput(_))),
            "{token:?}"
        );
    }
    let quoted = RegistrationToken::new("a\"b\\c").unwrap();
    assert_eq!(quoted.to_string(), "a\"b\\c");
    assert_eq!(format!("{quoted:?}"), "RegistrationToken([REDACTED])");
    assert!(RegistrationToken::new(&"a".repeat(MAX_REGISTRATION_TOKEN_LEN)).is_ok());
}
