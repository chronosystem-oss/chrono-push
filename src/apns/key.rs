/*
 * chrono-push
 * key.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The `.p8` signing key and the provider token made from it.

use std::fmt;

use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;
use zeroize::Zeroizing;

use crate::error::Error;
use crate::jwt::sign_es256;

/// A provider token is rebuilt once it is older than this: APNs refuses a new token more often than every 20 minutes.
pub const REFRESH_AFTER_SECS: i64 = 20 * 60;
/// APNs refuses a token older than this. [`ProviderToken`] never hands one out past [`REFRESH_AFTER_SECS`], so it stays far below.
pub const MAX_TOKEN_AGE_SECS: i64 = 60 * 60;

/// The ES256 key Apple gives as an `AuthKey_XXXXXXXXXX.p8` file. `Debug` never shows it.
pub struct ApnsKey {
    pair: EcdsaKeyPair,
}

impl ApnsKey {
    /// Reads the text of a `.p8` file (`-----BEGIN PRIVATE KEY-----` and base64).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when the text is not a P-256 PKCS#8 key in PEM; [`Error::Crypto`] when the key cannot be loaded.
    pub fn from_pem(pem: &str) -> Result<Self, Error> {
        let der = Zeroizing::new(pem_to_der(pem)?);
        Self::from_pkcs8_der(&der)
    }

    /// Reads the DER bytes of the PKCS#8 key.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when the bytes are not a P-256 PKCS#8 key; [`Error::Crypto`] when the key cannot be loaded.
    pub fn from_pkcs8_der(der: &[u8]) -> Result<Self, Error> {
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, der)
            .map_err(|_| Error::InvalidKey("APNs key is not a P-256 PKCS#8 key"))?;
        Ok(Self { pair })
    }
}

impl fmt::Debug for ApnsKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApnsKey([REDACTED])")
    }
}

/// An ES256 provider token that is made again every 20 minutes.
///
/// Keep one per key behind the product's own lock and call [`ProviderToken::get`] for every send. The clock is an argument.
pub struct ProviderToken {
    key: ApnsKey,
    key_id: String,
    team_id: String,
    current: Option<Issued>,
}

struct Issued {
    jwt: String,
    issued_at: i64,
}

impl ProviderToken {
    /// `key_id` is the 10-character key identifier and `team_id` the 10-character team identifier from the Apple developer account.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when `key_id` or `team_id` is not a 10-character identifier.
    pub fn new(key: ApnsKey, key_id: &str, team_id: &str) -> Result<Self, Error> {
        check_identifier(key_id)?;
        check_identifier(team_id)?;
        Ok(Self {
            key,
            key_id: key_id.to_string(),
            team_id: team_id.to_string(),
            current: None,
        })
    }

    /// The token to put after `bearer `. The same token comes back for 20 minutes; after that a new one is made.
    ///
    /// # Errors
    ///
    /// [`Error::Crypto`] when a new token cannot be signed.
    pub fn get(&mut self, now_unix: i64) -> Result<&str, Error> {
        let fresh = self
            .current
            .as_ref()
            .is_some_and(|issued| (0..=REFRESH_AFTER_SECS).contains(&(now_unix - issued.issued_at)));
        if !fresh {
            self.current = Some(self.issue(now_unix)?);
        }
        self.current
            .as_ref()
            .map(|issued| issued.jwt.as_str())
            .ok_or(Error::Crypto("provider token is missing"))
    }

    /// Forgets the token so the next [`ProviderToken::get`] makes a new one. APNs refuses new tokens more often than every 20 minutes, so do not call this on every 403.
    pub fn invalidate(&mut self) {
        self.current = None;
    }

    /// When the current token was made, in unix seconds.
    #[must_use]
    pub fn issued_at(&self) -> Option<i64> {
        self.current.as_ref().map(|issued| issued.issued_at)
    }

    fn issue(&self, now_unix: i64) -> Result<Issued, Error> {
        let header = json!({ "alg": "ES256", "kid": self.key_id });
        let claims = json!({ "iss": self.team_id, "iat": now_unix });
        Ok(Issued {
            jwt: sign_es256(&self.key.pair, &header, &claims)?,
            issued_at: now_unix,
        })
    }
}

impl fmt::Debug for ProviderToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ProviderToken(key_id={}, issued_at={:?}, token=[REDACTED])",
            self.key_id,
            self.issued_at()
        )
    }
}

fn check_identifier(value: &str) -> Result<(), Error> {
    if value.is_empty() || value.len() > 32 || !value.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(Error::InvalidKey(
            "APNs key id and team id are letters and digits",
        ));
    }
    Ok(())
}

fn pem_to_der(pem: &str) -> Result<Vec<u8>, Error> {
    const BEGIN: &str = "-----BEGIN PRIVATE KEY-----";
    const END: &str = "-----END PRIVATE KEY-----";
    let mut base64 = Zeroizing::new(String::new());
    let (mut inside, mut closed) = (false, false);
    for line in pem.lines().map(str::trim) {
        if line == BEGIN {
            inside = true;
        } else if line == END {
            closed = inside;
            break;
        } else if inside {
            base64.push_str(line);
        }
    }
    if !closed {
        return Err(Error::InvalidKey("APNs key is not a PEM PRIVATE KEY block"));
    }
    STANDARD
        .decode(base64.as_bytes())
        .map_err(|_| Error::InvalidKey("APNs key PEM is not base64"))
}

#[cfg(test)]
mod tests;
