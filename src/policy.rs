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
mod tests;
