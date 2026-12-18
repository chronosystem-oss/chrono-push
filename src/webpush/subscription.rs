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
        if auth.len() != 16 {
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
    if point.len() != 65 || point[0] != 0x04 {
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
mod tests {
    use super::*;
    use crate::jwt::base64_url;

    const UA_PUBLIC: &str =
        "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
    const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
    const FCM: &str = "https://fcm.googleapis.com/fcm/send/abc";

    #[test]
    fn the_point_check_accepts_a_real_key_and_refuses_the_rest() {
        let real = crate::jwt::decode_base64_url(UA_PUBLIC).unwrap();
        assert_eq!(check_p256_point(&real), Ok(()));
        assert!(check_p256_point(&real[..64]).is_err());
        assert!(check_p256_point(&[]).is_err());
        let mut off_curve = vec![0_u8; 65];
        off_curve[0] = 0x04;
        assert_eq!(
            check_p256_point(&off_curve),
            Err(Error::InvalidKey("P-256 point is not on the curve"))
        );
        let mut compressed = real.clone();
        compressed[0] = 0x02;
        assert!(check_p256_point(&compressed).is_err());
    }

    #[test]
    fn a_well_formed_subscription_is_accepted() {
        let subscription = Subscription::new(FCM, UA_PUBLIC, AUTH).unwrap();
        assert_eq!(subscription.p256dh().len(), 65);
        assert_eq!(subscription.auth().len(), 16);
        assert_eq!(subscription.endpoint().host(), "fcm.googleapis.com");
        assert!(Subscription::new(FCM, UA_PUBLIC, &format!("{AUTH}==")).is_ok());
    }

    #[test]
    fn an_endpoint_outside_the_policy_is_refused_here_too() {
        assert!(matches!(
            Subscription::new("https://evil.example/x", UA_PUBLIC, AUTH),
            Err(Error::Policy(_))
        ));
        assert!(matches!(
            Subscription::new("http://fcm.googleapis.com/x", UA_PUBLIC, AUTH),
            Err(Error::Policy(_))
        ));
    }

    #[test]
    fn bad_keys_are_refused() {
        let mut off_curve = decode_base64_url(UA_PUBLIC).unwrap();
        off_curve[64] ^= 1;
        let mut compressed = decode_base64_url(UA_PUBLIC).unwrap();
        compressed.truncate(33);
        compressed[0] = 0x02;
        let cases = [
            base64_url(&off_curve),
            base64_url(&compressed),
            base64_url(&[0x04; 65]),
            base64_url(&[0_u8; 65]),
            "***".to_string(),
            String::new(),
        ];
        for key in cases {
            assert!(Subscription::new(FCM, &key, AUTH).is_err(), "{key}");
        }
        assert!(Subscription::new(FCM, UA_PUBLIC, &base64_url(&[1; 15])).is_err());
        assert!(Subscription::new(FCM, UA_PUBLIC, &base64_url(&[1; 17])).is_err());
        assert!(Subscription::new(FCM, UA_PUBLIC, "").is_err());
    }

    #[test]
    fn debug_hides_the_path_and_the_keys() {
        let subscription = Subscription::new(FCM, UA_PUBLIC, AUTH).unwrap();
        let shown = format!("{subscription:?}");
        assert!(!shown.contains("abc"));
        assert!(!shown.contains(UA_PUBLIC));
        assert!(!shown.contains(AUTH));
        assert_eq!(
            shown,
            "Subscription(host=fcm.googleapis.com, path=[REDACTED], keys=[REDACTED])"
        );
    }
}
