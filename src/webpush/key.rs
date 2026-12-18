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
    pkcs8.get(start..start + 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generated_key_has_a_65_byte_public_point_and_survives_a_pkcs8_round_trip() {
        let key = VapidKey::generate().unwrap();
        assert_eq!(key.public_key().len(), 65);
        assert_eq!(key.public_key()[0], 0x04);
        let pkcs8 = key.to_pkcs8().unwrap();
        let again = VapidKey::from_pkcs8(&pkcs8).unwrap();
        assert_eq!(again.public_key(), key.public_key());
        assert_eq!(key.public_key_base64url().len(), 87);
    }

    #[test]
    fn garbage_is_not_a_key() {
        assert!(matches!(
            VapidKey::from_pkcs8(b"not a key"),
            Err(Error::InvalidKey(_))
        ));
        assert!(matches!(
            VapidKey::from_pkcs8_with_public_key(b"not a key", "AAAA"),
            Err(Error::InvalidKey(_))
        ));
    }

    /// PKCS#8 v1 around an `ECPrivateKey` that has no public key, as the JDK writes it.
    fn legacy_pkcs8(scalar: &[u8]) -> Vec<u8> {
        let mut der = vec![0x30, 0x41, 0x02, 0x01, 0x00, 0x30, 0x13];
        der.extend_from_slice(&[0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]);
        der.extend_from_slice(&[0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07]);
        der.extend_from_slice(&[0x04, 0x27, 0x30, 0x25, 0x02, 0x01, 0x01, 0x04, 0x20]);
        der.extend_from_slice(scalar);
        der
    }

    #[test]
    fn a_pkcs8_without_the_public_key_is_paired_with_the_recorded_one() {
        let key = VapidKey::generate().unwrap();
        let pkcs8 = key.to_pkcs8().unwrap();
        let scalar = ec_private_scalar(&pkcs8).unwrap().to_vec();
        let legacy = legacy_pkcs8(&scalar);
        let paired = VapidKey::from_pkcs8_with_public_key(&legacy, &key.public_key_base64url()).unwrap();
        assert_eq!(paired.public_key(), key.public_key());
        let other = VapidKey::generate().unwrap().public_key_base64url();
        assert!(VapidKey::from_pkcs8_with_public_key(&legacy, &other).is_err());
    }

    #[test]
    fn debug_never_prints_the_secret() {
        let key = VapidKey::generate().unwrap();
        let shown = format!("{key:?}");
        assert!(shown.contains("[REDACTED]"));
        assert!(shown.contains(&key.public_key_base64url()));
    }
}
