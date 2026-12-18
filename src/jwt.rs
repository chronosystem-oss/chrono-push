/*
 * chrono-push
 * jwt.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! JWT signing: ES256 for VAPID and the APNs provider token, RS256 for the Google service account assertion.

use aws_lc_rs::rand::SystemRandom;
#[cfg(any(feature = "webpush", feature = "apns"))]
use aws_lc_rs::signature::EcdsaKeyPair;
#[cfg(feature = "fcm")]
use aws_lc_rs::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

use crate::error::Error;

pub(crate) fn base64_url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Accepts the padded form too, because some browsers still send it.
#[cfg(any(feature = "webpush", test))]
pub(crate) fn decode_base64_url(value: &str) -> Result<Vec<u8>, Error> {
    URL_SAFE_NO_PAD
        .decode(value.trim_end_matches('='))
        .map_err(|_| Error::InvalidInput("value is not base64url"))
}

/// `base64url(header).base64url(claims).base64url(r || s)` with the fixed-size P-256 signature.
#[cfg(any(feature = "webpush", feature = "apns"))]
pub(crate) fn sign_es256(pair: &EcdsaKeyPair, header: &Value, claims: &Value) -> Result<String, Error> {
    let signing_input = format!(
        "{}.{}",
        base64_url(header.to_string().as_bytes()),
        base64_url(claims.to_string().as_bytes())
    );
    let signature = pair
        .sign(&SystemRandom::new(), signing_input.as_bytes())
        .map_err(|_| Error::Crypto("ES256 signing failed"))?;
    Ok(format!("{signing_input}.{}", base64_url(signature.as_ref())))
}

/// `base64url(header).base64url(claims).base64url(signature)` with RSASSA-PKCS1-v1_5 and SHA-256.
#[cfg(feature = "fcm")]
pub(crate) fn sign_rs256(pair: &RsaKeyPair, header: &Value, claims: &Value) -> Result<String, Error> {
    let signing_input = format!(
        "{}.{}",
        base64_url(header.to_string().as_bytes()),
        base64_url(claims.to_string().as_bytes())
    );
    let mut signature = vec![0; pair.public_modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        signing_input.as_bytes(),
        &mut signature,
    )
    .map_err(|_| Error::Crypto("RS256 signing failed"))?;
    Ok(format!("{signing_input}.{}", base64_url(&signature)))
}
