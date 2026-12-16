/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

use aws_lc_rs::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{self, ECDH_P256, PrivateKey, UnparsedPublicKey};

use super::*;
use crate::jwt::{base64_url, decode_base64_url};

// RFC 8291 appendix A
const PLAINTEXT: &[u8] = b"When I grow up, I want to be a watermelon";
const AS_PRIVATE: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
const UA_PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
const AUTH_SECRET: &str = "BTBZMqHH6r4Tts7J_aSIgg";
const SALT: &str = "DGv6ra1nlYgDCS1FRnbzlw";
const EXPECTED_BODY: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";

fn bytes(value: &str) -> Vec<u8> {
    decode_base64_url(value).unwrap()
}

fn salt() -> [u8; 16] {
    bytes(SALT).try_into().unwrap()
}

fn subscription() -> Subscription {
    Subscription::new(
        "https://fcm.googleapis.com/fcm/send/abc",
        UA_PUBLIC,
        AUTH_SECRET,
    )
    .unwrap()
}

/// The browser's side: derives the same keys from the user agent's private key and opens the record.
fn decrypt(body: &[u8]) -> Vec<u8> {
    let salt = &body[..16];
    assert_eq!(&body[16..20], &RECORD_SIZE.to_be_bytes());
    assert_eq!(body[20], 65);
    let sender_public = &body[21..86];
    let record = &body[86..];
    let ua_private = PrivateKey::from_private_key(&ECDH_P256, &bytes(UA_PRIVATE)).unwrap();
    let secret = agreement::agree(
        &ua_private,
        UnparsedPublicKey::new(&ECDH_P256, sender_public),
        (),
        |secret| Ok(secret.to_vec()),
    )
    .unwrap();
    let mut key_info = b"WebPush: info\0".to_vec();
    key_info.extend_from_slice(&bytes(UA_PUBLIC));
    key_info.extend_from_slice(sender_public);
    let mut ikm = [0_u8; 32];
    hkdf_sha256(&bytes(AUTH_SECRET), &secret, &key_info, &mut ikm).unwrap();
    let mut cek = [0_u8; 16];
    hkdf_sha256(salt, &ikm, b"Content-Encoding: aes128gcm\0", &mut cek).unwrap();
    let mut nonce = [0_u8; 12];
    hkdf_sha256(salt, &ikm, b"Content-Encoding: nonce\0", &mut nonce).unwrap();
    let key = LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &cek).unwrap());
    let mut buffer = record.to_vec();
    let opened = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::empty(),
            &mut buffer,
        )
        .unwrap();
    let end = opened
        .iter()
        .rposition(|byte| *byte != 0)
        .expect("the delimiter is missing");
    assert_eq!(
        opened[end], 0x02,
        "the last record must end with the 0x02 delimiter"
    );
    opened[..end].to_vec()
}

#[test]
fn the_rfc_8291_appendix_a_message_encrypts_to_the_published_body() {
    let sender = PrivateKey::from_private_key(&ECDH_P256, &bytes(AS_PRIVATE)).unwrap();
    let body = encrypt_with(
        &bytes(UA_PUBLIC),
        &bytes(AUTH_SECRET),
        PLAINTEXT,
        0,
        &sender,
        &salt(),
    )
    .unwrap();
    assert_eq!(base64_url(&body), EXPECTED_BODY);
    assert_eq!(body.len(), 144);
}

#[test]
fn the_published_body_decrypts_to_the_published_message() {
    assert_eq!(decrypt(&bytes(EXPECTED_BODY)), PLAINTEXT);
}

#[test]
fn a_random_encryption_opens_with_the_user_agent_key() {
    let body = encrypt(&subscription(), PLAINTEXT, 0).unwrap();
    assert_eq!(body.len(), HEADER_LEN + PLAINTEXT.len() + 1 + 16);
    assert_eq!(decrypt(&body), PLAINTEXT);
}

#[test]
fn every_call_uses_a_new_salt_and_sender_key() {
    let first = encrypt(&subscription(), PLAINTEXT, 0).unwrap();
    let second = encrypt(&subscription(), PLAINTEXT, 0).unwrap();
    assert_ne!(first[..16], second[..16]);
    assert_ne!(first[21..86], second[21..86]);
    assert_ne!(first[86..], second[86..]);
}

#[test]
fn padding_lengthens_the_body_and_is_stripped_on_opening() {
    let plain = encrypt(&subscription(), PLAINTEXT, 0).unwrap();
    let padded = encrypt(&subscription(), PLAINTEXT, 100).unwrap();
    assert_eq!(padded.len(), plain.len() + 100);
    assert_eq!(decrypt(&padded), PLAINTEXT);
}

#[test]
fn the_largest_message_fills_exactly_4096_bytes_and_one_more_byte_is_refused() {
    assert_eq!(MAX_PLAINTEXT_LEN, 3_993);
    let fits = vec![b'a'; MAX_PLAINTEXT_LEN];
    let body = encrypt(&subscription(), &fits, 0).unwrap();
    assert_eq!(body.len(), RECORD_SIZE as usize);
    assert_eq!(decrypt(&body), fits);
    let too_big = vec![b'a'; MAX_PLAINTEXT_LEN + 1];
    assert_eq!(
        encrypt(&subscription(), &too_big, 0),
        Err(Error::PayloadTooLarge {
            max: MAX_PLAINTEXT_LEN,
            actual: MAX_PLAINTEXT_LEN + 1
        })
    );
}

#[test]
fn padding_counts_toward_the_limit() {
    let body = vec![b'a'; MAX_PLAINTEXT_LEN - 10];
    assert!(encrypt(&subscription(), &body, 10).is_ok());
    assert!(matches!(
        encrypt(&subscription(), &body, 11),
        Err(Error::PayloadTooLarge { .. })
    ));
    assert!(matches!(
        encrypt(&subscription(), b"x", usize::MAX),
        Err(Error::PayloadTooLarge { .. })
    ));
}

#[test]
fn an_empty_message_is_allowed() {
    let body = encrypt(&subscription(), b"", 0).unwrap();
    assert_eq!(body.len(), HEADER_LEN + 1 + 16);
}
