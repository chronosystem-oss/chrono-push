/*
 * chrono-push
 * encrypt.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! RFC 8291 message encryption with the `aes128gcm` content coding of RFC 8188, one record.

use aws_lc_rs::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{self, ECDH_P256, PrivateKey, UnparsedPublicKey};
use aws_lc_rs::hkdf;
use aws_lc_rs::rand;
use zeroize::Zeroizing;

use super::subscription::{P256_POINT_LEN, Subscription};
use crate::error::Error;

/// The record size written into the header. Push services accept bodies up to this size.
pub const RECORD_SIZE: u32 = 4_096;
/// The header in front of the cipher text: salt 16, record size 4, key id length 1, sender public key 65.
pub const HEADER_LEN: usize = SALT_LEN + 4 + 1 + P256_POINT_LEN;
const TAG_LEN: usize = 16;
const SALT_LEN: usize = 16;
const WEBPUSH_INFO: &[u8] = b"WebPush: info\0";
const DELIMITER_LEN: usize = 1;
/// The most message plus padding bytes that still fit in one 4096-byte body (3993).
pub const MAX_PLAINTEXT_LEN: usize = RECORD_SIZE as usize - HEADER_LEN - TAG_LEN - DELIMITER_LEN;

/// Encrypts `plaintext` for one subscription and returns the whole request body: header and cipher text.
///
/// `padding` adds that many zero bytes inside the cipher text so the length does not give the message away.
/// A fresh sender key and salt are used for every call.
///
/// # Errors
///
/// [`Error::PayloadTooLarge`] when `plaintext` and `padding` do not fit in one record; [`Error::InvalidKey`] when the subscription's key cannot be used; [`Error::Crypto`] when a key or random bytes cannot be made.
pub fn encrypt(subscription: &Subscription, plaintext: &[u8], padding: usize) -> Result<Vec<u8>, Error> {
    let sender =
        PrivateKey::generate(&ECDH_P256).map_err(|_| Error::Crypto("P-256 key generation failed"))?;
    let mut salt = [0_u8; SALT_LEN];
    rand::fill(&mut salt).map_err(|_| Error::Crypto("random bytes are unavailable"))?;
    encrypt_with(
        subscription.p256dh(),
        subscription.auth(),
        plaintext,
        padding,
        &sender,
        &salt,
    )
}

/// The deterministic core. The sender key and the salt are passed in so the RFC 8291 appendix A values can be checked.
pub(crate) fn encrypt_with(
    ua_public: &[u8],
    auth_secret: &[u8],
    plaintext: &[u8],
    padding: usize,
    sender: &PrivateKey,
    salt: &[u8; SALT_LEN],
) -> Result<Vec<u8>, Error> {
    let actual = plaintext.len().saturating_add(padding);
    if actual > MAX_PLAINTEXT_LEN {
        return Err(Error::PayloadTooLarge {
            max: MAX_PLAINTEXT_LEN,
            actual,
        });
    }
    let sender_public = sender
        .compute_public_key()
        .map_err(|_| Error::Crypto("P-256 public key failed"))?;
    let sender_public = sender_public.as_ref();
    let shared_secret = agreement::agree(
        sender,
        UnparsedPublicKey::new(&ECDH_P256, ua_public),
        Error::InvalidKey("P-256 point is not usable"),
        |secret| Ok(Zeroizing::new(secret.to_vec())),
    )?;

    // RFC 8291 section 3.4: IKM = HKDF(auth_secret, ecdh_secret, "WebPush: info" 0x00 ua_public as_public, 32)
    let mut key_info = Vec::with_capacity(WEBPUSH_INFO.len() + 2 * P256_POINT_LEN);
    key_info.extend_from_slice(WEBPUSH_INFO);
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(sender_public);
    let mut ikm = Zeroizing::new([0_u8; 32]);
    hkdf_sha256(auth_secret, &shared_secret, &key_info, ikm.as_mut())?;

    // RFC 8188 section 2.2 and 2.3
    let mut cek = Zeroizing::new([0_u8; 16]);
    hkdf_sha256(salt, ikm.as_ref(), b"Content-Encoding: aes128gcm\0", cek.as_mut())?;
    let mut nonce = [0_u8; 12];
    hkdf_sha256(salt, ikm.as_ref(), b"Content-Encoding: nonce\0", &mut nonce)?;

    let mut record = Vec::with_capacity(plaintext.len() + padding + DELIMITER_LEN + TAG_LEN);
    record.extend_from_slice(plaintext);
    // 0x02 marks the last record; zeros after it are the padding
    record.push(0x02);
    record.resize(record.len() + padding, 0);
    let key = LessSafeKey::new(
        UnboundKey::new(&AES_128_GCM, cek.as_ref()).map_err(|_| Error::Crypto("AES key is invalid"))?,
    );
    key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut record)
        .map_err(|_| Error::Crypto("AES-GCM encryption failed"))?;

    let mut body = Vec::with_capacity(HEADER_LEN + record.len());
    body.extend_from_slice(salt);
    body.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    body.push(u8::try_from(sender_public.len()).map_err(|_| Error::Crypto("sender key is too long"))?);
    body.extend_from_slice(sender_public);
    body.extend_from_slice(&record);
    Ok(body)
}

struct OutputLen(usize);

impl hkdf::KeyType for OutputLen {
    fn len(&self) -> usize {
        self.0
    }
}

fn hkdf_sha256(salt: &[u8], ikm: &[u8], info: &[u8], out: &mut [u8]) -> Result<(), Error> {
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(ikm);
    let info = [info];
    prk.expand(&info, OutputLen(out.len()))
        .and_then(|okm| okm.fill(out))
        .map_err(|_| Error::Crypto("HKDF failed"))
}

#[cfg(test)]
mod tests;
