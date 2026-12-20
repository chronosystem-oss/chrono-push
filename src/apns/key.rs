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
use serde_json::json;
use zeroize::Zeroizing;

use super::ids::{KeyId, TeamId};
use crate::error::Error;
use crate::jwt::sign_es256;
use crate::pem::{PemError, pkcs8_pem_to_der};
use crate::time::UnixTime;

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
    key_id: KeyId,
    team_id: TeamId,
    current: Option<Issued>,
}

struct Issued {
    jwt: String,
    issued_at: UnixTime,
}

impl ProviderToken {
    /// `key_id` is the key identifier and `team_id` the team identifier from the Apple developer account.
    #[must_use]
    pub fn new(key: ApnsKey, key_id: KeyId, team_id: TeamId) -> Self {
        Self {
            key,
            key_id,
            team_id,
            current: None,
        }
    }

    /// The token to put after `bearer `. The same token comes back for 20 minutes; after that a new one is made.
    ///
    /// # Errors
    ///
    /// [`Error::Crypto`] when a new token cannot be signed.
    pub fn get(&mut self, now: UnixTime) -> Result<&str, Error> {
        let fresh = self
            .current
            .as_ref()
            .is_some_and(|issued| (0..=REFRESH_AFTER_SECS).contains(&(now - issued.issued_at)));
        if !fresh {
            self.current = Some(self.issue(now)?);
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

    /// When the current token was made.
    #[must_use]
    pub fn issued_at(&self) -> Option<UnixTime> {
        self.current.as_ref().map(|issued| issued.issued_at)
    }

    fn issue(&self, now: UnixTime) -> Result<Issued, Error> {
        let header = json!({ "alg": "ES256", "kid": self.key_id.as_str() });
        let claims = json!({ "iss": self.team_id.as_str(), "iat": now.as_secs() });
        Ok(Issued {
            jwt: sign_es256(&self.key.pair, &header, &claims)?,
            issued_at: now,
        })
    }
}

impl fmt::Debug for ProviderToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ProviderToken(key_id={}, issued_at={:?}, token=[REDACTED])",
            self.key_id,
            self.issued_at().map(UnixTime::as_secs)
        )
    }
}

fn pem_to_der(pem: &str) -> Result<Vec<u8>, Error> {
    pkcs8_pem_to_der(pem).map_err(|error| match error {
        PemError::NotABlock => Error::InvalidKey("APNs key is not a PEM PRIVATE KEY block"),
        PemError::NotBase64 => Error::InvalidKey("APNs key PEM is not base64"),
    })
}

#[cfg(test)]
mod tests;
