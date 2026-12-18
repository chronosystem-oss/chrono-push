/*
 * chrono-push
 * key.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/18.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! The service account key file of Google Cloud (`client_email`, `private_key`, `project_id`, `token_uri`).

use std::fmt;

use aws_lc_rs::signature::RsaKeyPair;
use serde_json::Value;
use zeroize::Zeroizing;

use crate::error::Error;
use crate::pem::pkcs8_pem_to_der;

/// The only token endpoint a key may point at.
pub const TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
/// The OAuth scope that allows sending messages.
pub const SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
/// How long a signed assertion is valid: Google accepts at most one hour after `iat`.
pub const ASSERTION_LIFETIME_SECS: i64 = 60 * 60;

const MAX_FIELD_LEN: usize = 256;

/// A Google service account key. `Debug` never shows the private key.
pub struct ServiceAccountKey {
    pub(super) pair: RsaKeyPair,
    client_email: String,
    project_id: String,
}

impl ServiceAccountKey {
    /// Reads the JSON file downloaded from the Google Cloud console.
    ///
    /// The `token_uri` must be [`TOKEN_URI`] when it is present, so a stolen key file cannot point the
    /// signed assertion at another host. The text of the private key is wiped once the key is loaded;
    /// the caller's own copy of `json` is the caller's to wipe.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidKey`] when the text is not a service account key, a field is missing or not usable,
    /// `token_uri` is not [`TOKEN_URI`], or `private_key` is not an RSA PKCS#8 key in PEM.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        let mut value: Value =
            serde_json::from_str(json).map_err(|_| Error::InvalidKey("service account key is not JSON"))?;
        let object = value
            .as_object_mut()
            .ok_or(Error::InvalidKey("service account key is not a JSON object"))?;
        if let Some(kind) = object.get("type")
            && kind.as_str() != Some("service_account")
        {
            return Err(Error::InvalidKey("key file is not of type service_account"));
        }
        if let Some(uri) = object.get("token_uri")
            && uri.as_str() != Some(TOKEN_URI)
        {
            return Err(Error::InvalidKey(
                "token_uri must be https://oauth2.googleapis.com/token",
            ));
        }
        let client_email = string_field(object, "client_email", "client_email is missing or too long")?;
        check_client_email(&client_email)?;
        let project_id = string_field(object, "project_id", "project_id is missing or too long")?;
        if !is_project_id(&project_id) {
            return Err(Error::InvalidKey("project_id is letters, digits and hyphens"));
        }
        let private_key = match object.get_mut("private_key").map(Value::take) {
            Some(Value::String(text)) => Zeroizing::new(text),
            _ => return Err(Error::InvalidKey("private_key is missing")),
        };
        let der = Zeroizing::new(
            pkcs8_pem_to_der(&private_key)
                .map_err(|_| Error::InvalidKey("private_key is not a PEM PRIVATE KEY block"))?,
        );
        let pair = RsaKeyPair::from_pkcs8(&der)
            .map_err(|_| Error::InvalidKey("private_key is not an RSA PKCS#8 key"))?;
        Ok(Self {
            pair,
            client_email,
            project_id,
        })
    }

    /// The `iss` of the assertion: the email address of the service account.
    #[must_use]
    pub fn client_email(&self) -> &str {
        &self.client_email
    }

    /// The Firebase project the key belongs to; it goes into the URL of [`crate::fcm::build_request`].
    #[must_use]
    pub fn project_id(&self) -> &str {
        &self.project_id
    }
}

impl fmt::Debug for ServiceAccountKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ServiceAccountKey(client_email={}, project_id={}, private_key=[REDACTED])",
            self.client_email, self.project_id
        )
    }
}

fn string_field(
    object: &serde_json::Map<String, Value>,
    name: &str,
    missing: &'static str,
) -> Result<String, Error> {
    let text = object.get(name).and_then(Value::as_str);
    text.filter(|text| !text.is_empty() && text.len() <= MAX_FIELD_LEN)
        .map(str::to_string)
        .ok_or(Error::InvalidKey(missing))
}

fn check_client_email(value: &str) -> Result<(), Error> {
    let usable = value.contains('@') && value.bytes().all(|byte| byte.is_ascii_graphic());
    if usable {
        Ok(())
    } else {
        Err(Error::InvalidKey("client_email is not an email address"))
    }
}

/// Letters, digits and hyphens: the id goes into the URL path, so it cannot add a segment or a query.
pub(super) fn is_project_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FIELD_LEN
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[cfg(test)]
mod tests;
