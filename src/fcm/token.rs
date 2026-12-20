/*
 * chrono-push
 * token.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! OAuth 2.0 for a service account: the JWT assertion, the token request and the access token.

use std::fmt;

use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::key::{ASSERTION_LIFETIME_SECS, SCOPE, ServiceAccountKey, TOKEN_URI};
use crate::error::Error;
use crate::jwt::sign_rs256;
use crate::request::{Method, Request, Response, is_header_safe};
use crate::status::{SUCCESS_FIRST, SUCCESS_LAST};
use crate::time::UnixTime;

/// A token is fetched again this long before it expires, or half of its life when that is shorter.
pub const REFRESH_MARGIN_SECS: i64 = 5 * 60;

const HEX: &[u8; 16] = b"0123456789ABCDEF";
const GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";

/// An OAuth 2.0 access token for the FCM API. `Debug` never shows it.
pub struct AccessToken {
    token: Zeroizing<String>,
    expires_at: UnixTime,
    margin_secs: i64,
}

impl AccessToken {
    /// The token to put after `Bearer `.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.token
    }

    /// When the token expires.
    #[must_use]
    pub fn expires_at(&self) -> UnixTime {
        self.expires_at
    }

    /// Whether the token is still good for sending, that is more than [`REFRESH_MARGIN_SECS`] from its end
    /// (half of its life when it lives less than twice that, so a short token is not stale from the start).
    #[must_use]
    pub fn is_fresh(&self, now: UnixTime) -> bool {
        now < self.expires_at - self.margin_secs
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AccessToken(expires_at={}, token=[REDACTED])", self.expires_at)
    }
}

/// Keeps the current [`AccessToken`] so the product fetches a new one only when it is about to expire.
///
/// Keep one per service account behind the product's own lock.
#[derive(Debug, Default)]
pub struct TokenCache {
    current: Option<AccessToken>,
}

impl TokenCache {
    /// An empty cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The token when it is still fresh at `now`; `None` means: send [`build_token_request`] and [`TokenCache::store`] the answer.
    #[must_use]
    pub fn fresh(&self, now: UnixTime) -> Option<&AccessToken> {
        self.current.as_ref().filter(|token| token.is_fresh(now))
    }

    /// Keeps a token from [`parse_token_response`] and returns it.
    pub fn store(&mut self, token: AccessToken) -> &AccessToken {
        self.current.insert(token)
    }

    /// Forgets the token, for example after the API answered `KeyRejected` for it.
    pub fn invalidate(&mut self) {
        self.current = None;
    }
}

/// The request that exchanges a signed assertion for an access token with the scope
/// [`SCOPE`]. The assertion is valid for [`ASSERTION_LIFETIME_SECS`] from `now`.
///
/// The signed assertion is in `Request::body`, which is a plain `Vec<u8>` and is not wiped when dropped.
/// It is good for one hour, so do not log the request, and drop it once it is sent.
///
/// # Errors
///
/// [`Error::Crypto`] when the assertion cannot be signed.
pub fn build_token_request(key: &ServiceAccountKey, now: UnixTime) -> Result<Request, Error> {
    let header = json!({ "alg": "RS256", "typ": "JWT" });
    let claims = json!({
        "iss": key.client_email(),
        "scope": SCOPE,
        "aud": TOKEN_URI,
        "iat": now.as_secs(),
        "exp": (now + ASSERTION_LIFETIME_SECS).as_secs(),
    });
    let assertion = Zeroizing::new(sign_rs256(&key.pair, &header, &claims)?);
    let body = Zeroizing::new(format!(
        "grant_type={}&assertion={}",
        form_encode(GRANT_TYPE),
        form_encode(&assertion)
    ));
    Ok(Request {
        method: Method::Post,
        url: TOKEN_URI.to_string(),
        headers: vec![(
            "content-type".to_string(),
            "application/x-www-form-urlencoded".to_string(),
        )],
        body: body.as_bytes().to_vec(),
    })
}

/// Reads the answer of the token endpoint.
///
/// The product decides what to do with a refusal from the status of the answer: 429 and 5xx are worth
/// a retry; 400 (`invalid_grant`: a wrong key, a revoked key or a clock that is off) and 401 need an operator.
///
/// # Errors
///
/// [`Error::InvalidResponse`] when the status is not 2xx, the body is not the JSON of a Bearer token with a
/// positive `expires_in`, or the token cannot be used in a header.
pub fn parse_token_response(response: &Response, now: UnixTime) -> Result<AccessToken, Error> {
    if !(SUCCESS_FIRST..=SUCCESS_LAST).contains(&response.status) {
        return Err(Error::InvalidResponse("the token endpoint refused the request"));
    }
    if response.body.len() > crate::outcome::MAX_BODY_BYTES {
        return Err(Error::InvalidResponse("the token response is too large"));
    }
    let mut value: Value = serde_json::from_slice(&response.body)
        .map_err(|_| Error::InvalidResponse("the token response is not JSON"))?;
    let token = match value.get_mut("access_token").map(Value::take) {
        Some(Value::String(text)) => Zeroizing::new(text),
        _ => return Err(Error::InvalidResponse("the token response has no access_token")),
    };
    if token.contains(' ') || !is_header_safe(&token) {
        return Err(Error::InvalidResponse(
            "the access_token cannot be used in a header",
        ));
    }
    let token_type = value.get("token_type").and_then(Value::as_str);
    if token_type.is_some_and(|kind| !kind.eq_ignore_ascii_case("bearer")) {
        return Err(Error::InvalidResponse("the token_type is not Bearer"));
    }
    let expires_in = value
        .get("expires_in")
        .and_then(Value::as_i64)
        .filter(|seconds| *seconds > 0)
        .ok_or(Error::InvalidResponse(
            "the token response has no positive expires_in",
        ))?;
    Ok(AccessToken {
        token,
        expires_at: now + expires_in,
        margin_secs: REFRESH_MARGIN_SECS.min(expires_in / 2),
    })
}

/// `application/x-www-form-urlencoded`: everything but the unreserved characters is `%XX`.
fn form_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    out
}

#[cfg(test)]
mod tests;
