/*
 * chrono-push
 * subscription.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! A browser's push subscription.

use std::fmt;

use aws_lc_rs::agreement::{self, ECDH_P256, UnparsedPublicKey};

use crate::error::Error;
use crate::jwt::decode_base64_url;
use crate::policy::{Endpoint, check_endpoint};

/// The length of an uncompressed P-256 point: the tag byte and two 32-byte coordinates.
pub(super) const P256_POINT_LEN: usize = 65;
/// The first byte of an uncompressed P-256 point.
const UNCOMPRESSED_POINT_TAG: u8 = 0x04;
/// The length of the auth secret the browser makes, in bytes.
const AUTH_SECRET_LEN: usize = 16;

/// A subscription whose endpoint passed the policy and whose keys are well formed.
///
/// `Debug` shows the host only: the path identifies the browser and the keys decrypt its messages.
#[derive(Clone, PartialEq, Eq)]
pub struct Subscription {
    endpoint: Endpoint,
    p256dh: Vec<u8>,
    auth: Vec<u8>,
}

impl Subscription {
    /// Checks the endpoint against [`crate::policy`] and decodes the keys as `PushSubscription.toJSON()` gives them (base64url).
    ///
    /// The public key must be a point on P-256 and the auth secret 16 bytes.
    ///
    /// # Errors
    ///
    /// [`Error::Policy`] when the endpoint fails [`crate::policy::check_endpoint`]; [`Error::InvalidKey`] when `p256dh` is not a P-256 point or `auth` is not 16 bytes of base64url.
    pub fn new(endpoint: &str, p256dh_base64url: &str, auth_base64url: &str) -> Result<Self, Error> {
        let endpoint = check_endpoint(endpoint)?;
        let p256dh = decode_base64_url(p256dh_base64url)?;
        let auth = decode_base64_url(auth_base64url)?;
        check_p256_point(&p256dh)?;
        if auth.len() != AUTH_SECRET_LEN {
            return Err(Error::InvalidKey("Web Push auth secret must be 16 bytes"));
        }
        Ok(Self {
            endpoint,
            p256dh,
            auth,
        })
    }

    /// The endpoint in normal form.
    #[must_use]
    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    /// The browser's 65-byte public point.
    #[must_use]
    pub fn p256dh(&self) -> &[u8] {
        &self.p256dh
    }

    /// The browser's 16-byte auth secret.
    #[must_use]
    pub fn auth(&self) -> &[u8] {
        &self.auth
    }
}

impl fmt::Debug for Subscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Subscription(host={}, path=[REDACTED], keys=[REDACTED])",
            self.endpoint.host()
        )
    }
}

/// Checks that `point` is a 65-byte uncompressed P-256 point that is on the curve: what a browser's `p256dh` must be.
///
/// [`Subscription::new`] runs this on the key it is given. Call it to refuse a key before an endpoint is known. The crypto library has no direct check, so a key agreement with a throw-away key stands in.
///
/// # Errors
///
/// [`Error::InvalidKey`] when `point` is not 65 bytes, not uncompressed or not on the curve.
pub fn check_p256_point(point: &[u8]) -> Result<(), Error> {
    if point.len() != P256_POINT_LEN || point[0] != UNCOMPRESSED_POINT_TAG {
        return Err(Error::InvalidKey(
            "P-256 point is not 65 bytes of uncompressed form",
        ));
    }
    let probe = agreement::PrivateKey::generate(&ECDH_P256)
        .map_err(|_| Error::Crypto("P-256 key generation failed"))?;
    agreement::agree(&probe, UnparsedPublicKey::new(&ECDH_P256, point), (), |_| Ok(()))
        .map_err(|()| Error::InvalidKey("P-256 point is not on the curve"))
}

#[cfg(test)]
mod tests;
