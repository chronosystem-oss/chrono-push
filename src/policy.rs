/*
 * chrono-push
 * policy.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd.
 * SPDX-License-Identifier: MIT OR Apache-2.0
 */

//! Which push services an endpoint may point at (design 81 section 4).
//!
//! A browser hands over the endpoint, so it is untrusted input and a way to make the server call an
//! address of the attacker's choice. Call [`check_endpoint`] when a subscription is stored and again
//! before sending; [`crate::webpush::Subscription::new`] does both for you.

use std::fmt;

/// The longest endpoint accepted, in bytes.
pub const MAX_ENDPOINT_LEN: usize = 2_048;

const EXACT_HOSTS: [&str; 2] = ["fcm.googleapis.com", "updates.push.services.mozilla.com"];
const HOST_SUFFIXES: [&str; 2] = [".push.apple.com", ".notify.windows.com"];

/// Why an endpoint was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PolicyError {
    /// Longer than [`MAX_ENDPOINT_LEN`].
    TooLong,
    /// Not a plain absolute URL: spaces, control or non-ASCII bytes, a backslash, a fragment, a bad host or an empty path.
    Malformed,
    /// The scheme is not `https`.
    NotHttps,
    /// The authority carries `user:password@`.
    UserInfo,
    /// A port other than 443.
    Port,
    /// The host is an IP address, not a name.
    IpAddress,
    /// The host is not one of the allowed push services.
    HostNotAllowed,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLong => "endpoint is too long",
            Self::Malformed => "endpoint is not a plain absolute URL",
            Self::NotHttps => "endpoint is not https",
            Self::UserInfo => "endpoint has user information",
            Self::Port => "endpoint uses a port other than 443",
            Self::IpAddress => "endpoint host is an IP address",
            Self::HostNotAllowed => "endpoint host is not an allowed push service",
        })
    }
}

impl std::error::Error for PolicyError {}

/// An endpoint that passed the policy, in normal form (lower-case host, no explicit port).
#[derive(Clone, PartialEq, Eq)]
pub struct Endpoint {
    host: String,
    url: String,
}

impl Endpoint {
    /// The normal-form URL to send to.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The lower-case host name.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// `https://host`, the audience of a VAPID token. The port is always 443 so it is never written.
    #[must_use]
    pub fn origin(&self) -> String {
        format!("https://{}", self.host)
    }
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Endpoint(https://{}/[REDACTED])", self.host)
    }
}

/// Whether a lower-case host name is on the allow list. The suffixes need at least one label in front.
#[must_use]
pub fn is_allowed_host(host: &str) -> bool {
    EXACT_HOSTS.contains(&host)
        || HOST_SUFFIXES
            .iter()
            .any(|suffix| host.len() > suffix.len() && host.ends_with(suffix))
}

/// Checks an endpoint and returns it in normal form. No DNS lookup is made.
///
/// # Errors
///
/// [`PolicyError`] when the endpoint is not a URL, is longer than the limit, is not `https`, uses a port other than 443, carries user information, names an IP address or points at a host outside the allowed push services.
pub fn check_endpoint(endpoint: &str) -> Result<Endpoint, PolicyError> {
    if endpoint.len() > MAX_ENDPOINT_LEN {
        return Err(PolicyError::TooLong);
    }
    if !endpoint.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) || endpoint.contains('\\') {
        return Err(PolicyError::Malformed);
    }
    let (scheme, rest) = endpoint.split_once("://").ok_or(PolicyError::Malformed)?;
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(PolicyError::NotHttps);
    }
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(authority_end);
    if tail.contains('#') || !tail.starts_with('/') {
        return Err(PolicyError::Malformed);
    }
    if authority.contains('@') {
        return Err(PolicyError::UserInfo);
    }
    if authority.starts_with('[') {
        return Err(PolicyError::IpAddress);
    }
    let host = match authority.rsplit_once(':') {
        Some((host, "443")) => host,
        Some(_) => return Err(PolicyError::Port),
        None => authority,
    };
    let host = host.to_ascii_lowercase();
    check_host_name(&host)?;
    if !is_allowed_host(&host) {
        return Err(PolicyError::HostNotAllowed);
    }
    let url = format!("https://{host}{tail}");
    Ok(Endpoint { host, url })
}

fn check_host_name(host: &str) -> Result<(), PolicyError> {
    if host.is_empty()
        || host.len() > 253
        || !host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.')
    {
        return Err(PolicyError::Malformed);
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels
        .iter()
        .any(|label| label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-'))
    {
        return Err(PolicyError::Malformed);
    }
    // 127.1, 2130706433 and 0x7f.1 are all read as IPv4 when the last label is numeric
    let last = labels.last().copied().unwrap_or_default();
    if last.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(PolicyError::IpAddress);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FCM: &str = "https://fcm.googleapis.com/fcm/send/abc";

    #[test]
    fn every_allowed_service_passes_and_is_put_in_normal_form() {
        let ok = [
            FCM,
            "https://updates.push.services.mozilla.com/wpush/v2/xyz",
            "https://web.push.apple.com/QbX",
            "https://wns2-par02p.notify.windows.com/w/?token=abc",
            "HTTPS://FCM.GoogleAPIs.com:443/fcm/send/abc",
        ];
        for endpoint in ok {
            assert!(check_endpoint(endpoint).is_ok(), "{endpoint}");
        }
        let normal = check_endpoint("HTTPS://FCM.GoogleAPIs.com:443/fcm/send/abc").unwrap();
        assert_eq!(normal.url(), FCM);
        assert_eq!(normal.origin(), "https://fcm.googleapis.com");
    }

    #[test]
    fn http_and_other_schemes_are_refused() {
        assert_eq!(
            check_endpoint("http://fcm.googleapis.com/x"),
            Err(PolicyError::NotHttps)
        );
        assert_eq!(
            check_endpoint("ftp://fcm.googleapis.com/x"),
            Err(PolicyError::NotHttps)
        );
        assert_eq!(
            check_endpoint("//fcm.googleapis.com/x"),
            Err(PolicyError::Malformed)
        );
        assert_eq!(
            check_endpoint("fcm.googleapis.com/x"),
            Err(PolicyError::Malformed)
        );
    }

    #[test]
    fn ports_other_than_443_are_refused() {
        assert_eq!(
            check_endpoint("https://fcm.googleapis.com:8443/x"),
            Err(PolicyError::Port)
        );
        assert_eq!(
            check_endpoint("https://fcm.googleapis.com:80/x"),
            Err(PolicyError::Port)
        );
        assert_eq!(
            check_endpoint("https://fcm.googleapis.com:/x"),
            Err(PolicyError::Port)
        );
        assert!(check_endpoint("https://fcm.googleapis.com:443/x").is_ok());
    }

    #[test]
    fn user_information_is_refused() {
        assert_eq!(
            check_endpoint("https://user:pw@fcm.googleapis.com/x"),
            Err(PolicyError::UserInfo)
        );
        assert_eq!(
            check_endpoint("https://fcm.googleapis.com@evil.example/x"),
            Err(PolicyError::UserInfo)
        );
        assert_eq!(
            check_endpoint("https://evil.example@fcm.googleapis.com/x"),
            Err(PolicyError::UserInfo)
        );
    }

    #[test]
    fn ip_addresses_are_refused() {
        for endpoint in [
            "https://127.0.0.1/x",
            "https://10.0.0.1:443/x",
            "https://2130706433/x",
            "https://0x7f.1/x",
            "https://[::1]/x",
            "https://[2001:db8::1]:443/x",
            "https://[::ffff:127.0.0.1]/x",
        ] {
            assert_eq!(
                check_endpoint(endpoint),
                Err(PolicyError::IpAddress),
                "{endpoint}"
            );
        }
    }

    #[test]
    fn hosts_that_are_not_on_the_list_are_refused() {
        for endpoint in [
            "https://example.com/x",
            "https://googleapis.com/x",
            "https://evil.googleapis.com/x",
            "https://push.services.mozilla.com/x",
            "https://push.apple.com/x",
            "https://notify.windows.com/x",
        ] {
            assert_eq!(
                check_endpoint(endpoint),
                Err(PolicyError::HostNotAllowed),
                "{endpoint}"
            );
        }
    }

    #[test]
    fn suffix_look_alikes_are_refused() {
        for endpoint in [
            "https://evilfcm.googleapis.com.example/x",
            "https://fcm.googleapis.com.example/x",
            "https://fcm.googleapis.com.evil.example/x",
            "https://evilfcm.googleapis.com/x",
            "https://xfcm.googleapis.com/x",
            "https://web.push.apple.com.evil.example/x",
            "https://webpush.apple.com/x",
            "https://evil-push.apple.com/x",
            "https://x.notify.windows.com.evil.example/x",
            "https://updates.push.services.mozilla.com.evil.example/x",
        ] {
            assert_eq!(
                check_endpoint(endpoint),
                Err(PolicyError::HostNotAllowed),
                "{endpoint}"
            );
        }
    }

    #[test]
    fn a_trailing_dot_or_an_empty_label_is_refused() {
        for endpoint in [
            "https://fcm.googleapis.com./x",
            "https://.fcm.googleapis.com/x",
            "https://a..push.apple.com/x",
            "https://.push.apple.com/x",
        ] {
            assert_eq!(
                check_endpoint(endpoint),
                Err(PolicyError::Malformed),
                "{endpoint}"
            );
        }
    }

    #[test]
    fn spaces_controls_backslashes_fragments_and_encoded_hosts_are_refused() {
        for endpoint in [
            " https://fcm.googleapis.com/x",
            "https://fcm.googleapis.com/x ",
            "https://fcm.googleapis.com/x\ny",
            "https://fcm.googleapis.com\\@evil.example/x",
            "https://fcm.googleapis.com/x#frag",
            "https://fcm.googleapis.com",
            "https://fcm.googleapis.com?x=1",
            "https://fcm.googleapis%2ecom/x",
            "https://fcm.googleapis.com\u{3002}evil.example/x",
            "https://fcm.googleapis.com/caf\u{e9}",
            "",
        ] {
            assert_eq!(
                check_endpoint(endpoint),
                Err(PolicyError::Malformed),
                "{endpoint:?}"
            );
        }
    }

    #[test]
    fn a_long_endpoint_is_refused_at_the_limit() {
        let path = "a".repeat(MAX_ENDPOINT_LEN - "https://fcm.googleapis.com/".len());
        assert!(check_endpoint(&format!("https://fcm.googleapis.com/{path}")).is_ok());
        assert_eq!(
            check_endpoint(&format!("https://fcm.googleapis.com/{path}a")),
            Err(PolicyError::TooLong)
        );
    }

    #[test]
    fn debug_hides_the_path() {
        let shown = format!(
            "{:?}",
            check_endpoint("https://fcm.googleapis.com/fcm/send/SECRET").unwrap()
        );
        assert!(!shown.contains("SECRET"));
        assert!(shown.contains("fcm.googleapis.com"));
    }
}
