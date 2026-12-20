/*
 * chrono-push
 * vapid.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The `Authorization` header of RFC 8292 (VAPID).

use serde_json::json;

use super::key::VapidKey;
use crate::error::Error;
use crate::jwt::sign_es256;
use crate::time::UnixTime;

/// A token may not be valid for more than 24 hours (RFC 8292 section 2); this crate keeps it to 12.
pub const MAX_VAPID_LIFETIME_SECS: i64 = 12 * 60 * 60;
/// The longest `sub` claim accepted, in bytes.
const MAX_SUBJECT_LEN: usize = 512;

/// Builds `vapid t=<JWT>, k=<public key>`.
///
/// * `audience` is the push service's origin, `https://host`: use [`crate::policy::Endpoint::origin`].
/// * `subject` is how the push service can reach the operator: a `mailto:` or `https:` URI.
/// * `now` is the current time. The token expires 12 hours later.
///
/// # Errors
///
/// [`Error::InvalidInput`] when `audience` is not an `https` origin, `subject` is not a `mailto:` or `https:` URI, or `now` is out of range; [`Error::Crypto`] when the token cannot be signed.
pub fn vapid_header(key: &VapidKey, audience: &str, subject: &str, now: UnixTime) -> Result<String, Error> {
    check_audience(audience)?;
    check_subject(subject)?;
    let expires_at = now
        .checked_add_secs(MAX_VAPID_LIFETIME_SECS)
        .ok_or(Error::InvalidInput("time is out of range"))?;
    let header = json!({ "typ": "JWT", "alg": "ES256" });
    let claims = json!({ "aud": audience, "exp": expires_at.as_secs(), "sub": subject });
    let token = sign_es256(key.pair(), &header, &claims)?;
    Ok(format!("vapid t={token}, k={}", key.public_key_base64url()))
}

fn check_audience(audience: &str) -> Result<(), Error> {
    let host = audience
        .strip_prefix("https://")
        .ok_or(Error::InvalidInput("VAPID audience must be an https origin"))?;
    if host.is_empty()
        || host
            .bytes()
            .any(|byte| matches!(byte, b'/' | b'?' | b'#' | b'@') || !(0x21..=0x7e).contains(&byte))
    {
        return Err(Error::InvalidInput(
            "VAPID audience must be an origin without a path",
        ));
    }
    Ok(())
}

fn check_subject(subject: &str) -> Result<(), Error> {
    let scheme_ok = subject
        .strip_prefix("mailto:")
        .is_some_and(|rest| !rest.is_empty())
        || subject
            .strip_prefix("https://")
            .is_some_and(|rest| !rest.is_empty());
    if !scheme_ok
        || subject.len() > MAX_SUBJECT_LEN
        || !subject.bytes().all(|byte| (0x21..=0x7e).contains(&byte))
    {
        return Err(Error::InvalidInput(
            "VAPID subject must be a mailto: or https: URI",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
