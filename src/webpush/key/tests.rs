/*
 * chrono-push
 * tests.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/20.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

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
