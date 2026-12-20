/*
 * chrono-push
 * testing.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! A service account key made once per test run: a 2048-bit RSA key takes long to generate.

use std::sync::OnceLock;

use aws_lc_rs::encoding::AsDer as _;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{KeyPair as _, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::ServiceAccountKey;
use crate::time::UnixTime;

pub(super) const NOW: UnixTime = UnixTime::new(1_800_000_000);
pub(super) const EMAIL: &str = "push@demo-project-1.iam.gserviceaccount.com";
pub(super) const PROJECT: &str = "demo-project-1";

struct Fixture {
    pem: String,
    public: Vec<u8>,
}

fn fixture() -> &'static Fixture {
    static FIXTURE: OnceLock<Fixture> = OnceLock::new();
    FIXTURE.get_or_init(|| {
        let pair = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
        let der = pair.as_der().unwrap();
        let encoded = STANDARD.encode(der.as_ref());
        let lines: Vec<&str> = encoded
            .as_bytes()
            .chunks(64)
            .map(|chunk| std::str::from_utf8(chunk).unwrap())
            .collect();
        Fixture {
            pem: format!(
                "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
                lines.join("\n")
            ),
            public: pair.public_key().as_ref().to_vec(),
        }
    })
}

/// The key file as Google writes it.
pub(super) fn key_json() -> Value {
    json!({
        "type": "service_account",
        "project_id": PROJECT,
        "private_key_id": "0123456789abcdef",
        "private_key": fixture().pem,
        "client_email": EMAIL,
        "client_id": "123456789012345678901",
        "token_uri": "https://oauth2.googleapis.com/token",
    })
}

pub(super) fn key() -> ServiceAccountKey {
    ServiceAccountKey::from_json(&key_json().to_string()).unwrap()
}

/// The `RSAPublicKey` DER of the test key, to verify signatures.
pub(super) fn public_key() -> &'static [u8] {
    &fixture().public
}

pub(super) fn private_key_pem() -> &'static str {
    &fixture().pem
}
