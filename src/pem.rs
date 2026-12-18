/*
 * chrono-push
 * pem.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The PEM text of a PKCS#8 private key, shared by the `.p8` file of APNs and the service account key of Google.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use zeroize::Zeroizing;

/// Why a PEM text could not be turned into DER bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PemError {
    /// No complete `-----BEGIN PRIVATE KEY-----` block.
    NotABlock,
    /// The body of the block is not base64.
    NotBase64,
}

/// The DER bytes of the first `PRIVATE KEY` block. The base64 text in between is wiped when it is dropped.
pub(crate) fn pkcs8_pem_to_der(pem: &str) -> Result<Vec<u8>, PemError> {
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
        return Err(PemError::NotABlock);
    }
    STANDARD
        .decode(base64.as_bytes())
        .map_err(|_| PemError::NotBase64)
}
