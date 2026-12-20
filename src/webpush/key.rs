/*
 * chrono-push
 * key.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The application server's VAPID key pair.

use std::fmt;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _};
use zeroize::Zeroizing;

use crate::error::Error;
use crate::jwt::{base64_url, decode_base64_url};

/// The length of a P-256 private scalar, in bytes.
const P256_SCALAR_LEN: usize = 32;

/// An ES256 (P-256) signing key. The secret is held inside the crypto library and `Debug` never shows it.
pub struct VapidKey {
    pair: EcdsaKeyPair,
}

impl VapidKey {
    /// Makes a new key.
    ///
    /// # Errors
    ///
    /// [`Error::Crypto`] when the system cannot make a P-256 key.
    pub fn generate() -> Result<Self, Error> {
        let document = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
            .map_err(|_| Error::Crypto("P-256 key generation failed"))?;
        Self::from_pkcs8(document.as_ref())
    }

    /// Reads a key written by [`VapidKey::to_pkcs8`].
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when the bytes are not a P-256 PKCS#8 key or its secret and public key do not match.
    pub fn from_pkcs8(pkcs8: &[u8]) -> Result<Self, Error> {
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8)
            .map_err(|_| Error::InvalidKey("VAPID key is not a P-256 PKCS#8 key"))?;
        Ok(Self { pair })
    }

    /// Reads a PKCS#8 key and checks it against the recorded public key. Keys that do not carry their public key (the JDK writes these) are paired with it.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when the bytes are not a P-256 PKCS#8 key, the public key is not base64url, or the two do not match.
    pub fn from_pkcs8_with_public_key(pkcs8: &[u8], public_key_base64url: &str) -> Result<Self, Error> {
        let public = decode_base64_url(public_key_base64url)?;
        if let Ok(key) = Self::from_pkcs8(pkcs8) {
            return if key.public_key() == public {
                Ok(key)
            } else {
                Err(Error::InvalidKey("VAPID secret and public key do not match"))
            };
        }
        let scalar =
            ec_private_scalar(pkcs8).ok_or(Error::InvalidKey("VAPID key is not a P-256 PKCS#8 key"))?;
        let pair =
            EcdsaKeyPair::from_private_key_and_public_key(&ECDSA_P256_SHA256_FIXED_SIGNING, scalar, &public)
                .map_err(|_| Error::InvalidKey("VAPID secret and public key do not match"))?;
        Ok(Self { pair })
    }

    /// The key as PKCS#8 for the product's secret store. The bytes are wiped when dropped.
    ///
    /// # Errors
    ///
    /// [`Error::Crypto`] when the key cannot be encoded.
    pub fn to_pkcs8(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        let document = self
            .pair
            .to_pkcs8v1()
            .map_err(|_| Error::Crypto("PKCS#8 encoding failed"))?;
        Ok(Zeroizing::new(document.as_ref().to_vec()))
    }

    /// The 65-byte uncompressed public point.
    #[must_use]
    pub fn public_key(&self) -> &[u8] {
        self.pair.public_key().as_ref()
    }

    /// The public point as base64url without padding: the `applicationServerKey` a browser subscribes with.
    #[must_use]
    pub fn public_key_base64url(&self) -> String {
        base64_url(self.public_key())
    }

    pub(crate) fn pair(&self) -> &EcdsaKeyPair {
        &self.pair
    }
}

impl fmt::Debug for VapidKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VapidKey(public={}, private=[REDACTED])",
            self.public_key_base64url()
        )
    }
}

/// The 32-byte secret inside an `ECPrivateKey` (RFC 5915): the bytes after `INTEGER 1, OCTET STRING(32)`.
fn ec_private_scalar(pkcs8: &[u8]) -> Option<&[u8]> {
    const MARKER: [u8; 5] = [0x02, 0x01, 0x01, 0x04, 0x20];
    let start = pkcs8.windows(MARKER.len()).position(|window| window == MARKER)? + MARKER.len();
    pkcs8.get(start..start + P256_SCALAR_LEN)
}

#[cfg(test)]
mod tests;
